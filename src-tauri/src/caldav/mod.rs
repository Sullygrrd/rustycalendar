//! Calendriers CalDAV (phase 3) : comptes, synchronisation et écriture.
//!
//! Le mot de passe passe une fois du front vers Rust (`caldav_discover`, `caldav_save_password`),
//! puis reste dans le Gestionnaire d'identification Windows. Les autres commandes le relisent
//! elles-mêmes à partir de l'identifiant du compte.

mod client;
pub mod feed;
mod ical;
mod secret;

use chrono::{DateTime, Utc};
use reqwest::{StatusCode, Url};
use serde::Serialize;
use tauri::State;

use client::{same_etag, CalendarInfo, Client, Credentials};
use ical::{ItemInput, RemoteItem};

// ---------------------------------------------------------------------------
// Erreurs renvoyées au front : { code, message }
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct CalError {
    pub code: &'static str,
    pub message: String,
}

impl CalError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        CalError { code, message: message.into() }
    }
    pub fn auth() -> Self {
        Self::new("auth", "Identifiant ou mot de passe refusé")
    }
    pub fn insecure() -> Self {
        Self::new(
            "insecure",
            "Connexion non chiffrée refusée : utilise une adresse en https://",
        )
    }
    pub fn invalid(message: &str) -> Self {
        Self::new("invalid", message)
    }
    pub fn not_found() -> Self {
        Self::new("not_found", "Élément introuvable sur le serveur")
    }
    pub fn not_caldav() -> Self {
        Self::new("not_caldav", "Aucun calendrier CalDAV trouvé à cette adresse")
    }
    pub fn conflict() -> Self {
        Self::new("conflict", "Modifié ailleurs entre-temps")
    }
    pub fn recurring() -> Self {
        Self::new(
            "recurring",
            "Les séries récurrentes ne se modifient pas depuis RustyCalendar",
        )
    }
    pub fn readonly() -> Self {
        Self::new("readonly", "Le serveur refuse l'écriture dans ce calendrier")
    }
    pub fn network(detail: &str) -> Self {
        Self::new("network", format!("Serveur injoignable ({detail})"))
    }
    pub fn server(status: u16) -> Self {
        Self::new("server", format!("Erreur du serveur (HTTP {status})"))
    }
    pub fn keyring(detail: &str) -> Self {
        Self::new(
            "keyring",
            format!("Gestionnaire d'identification Windows indisponible ({detail})"),
        )
    }
    pub fn no_password() -> Self {
        Self::new("no_password", "Mot de passe introuvable : saisis-le à nouveau")
    }

    pub fn from_status(status: StatusCode) -> Self {
        match status.as_u16() {
            401 => Self::auth(),
            403 => Self::readonly(),
            404 | 410 => Self::not_found(),
            412 => Self::conflict(),
            405 | 501 => Self::not_caldav(),
            s => Self::server(s),
        }
    }

    pub fn from_reqwest(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            return Self::new("network", "Le serveur ne répond pas (délai dépassé)");
        }
        let mut chain = String::new();
        let mut source: Option<&dyn std::error::Error> = Some(&e);
        while let Some(s) = source {
            chain.push_str(&s.to_string().to_lowercase());
            chain.push(' ');
            source = s.source();
        }
        if chain.contains("certificate") || chain.contains("certificat") || chain.contains("tls") {
            return Self::new(
                "tls",
                "Certificat du serveur refusé : vérifie l'adresse ou le certificat HTTPS",
            );
        }
        if e.is_connect() || e.is_request() {
            return Self::new("network", "Serveur injoignable : vérifie l'adresse et la connexion");
        }
        Self::network(&e.to_string())
    }
}

// ---------------------------------------------------------------------------
// État partagé
// ---------------------------------------------------------------------------

pub struct CalDavState {
    client: Option<Client>,
}

impl CalDavState {
    pub fn new() -> Self {
        CalDavState { client: Client::new().ok() }
    }

    fn client(&self) -> Result<&Client, CalError> {
        self.client
            .as_ref()
            .ok_or_else(|| CalError::network("client HTTP non initialisé"))
    }
}

impl Default for CalDavState {
    fn default() -> Self {
        Self::new()
    }
}

fn check_account_id(id: &str) -> Result<(), CalError> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(CalError::invalid("Identifiant de compte invalide"))
    }
}

async fn password_of(account_id: &str) -> Result<String, CalError> {
    check_account_id(account_id)?;
    let id = account_id.to_string();
    tauri::async_runtime::spawn_blocking(move || secret::get(&id))
        .await
        .map_err(|e| CalError::keyring(&e.to_string()))?
}

fn parse_window(start: &str, end: &str) -> Result<(DateTime<Utc>, DateTime<Utc>), CalError> {
    let parse = |s: &str| {
        DateTime::parse_from_rfc3339(s)
            .map(|d| d.with_timezone(&Utc))
            .map_err(|_| CalError::invalid("Fenêtre de synchronisation illisible"))
    };
    Ok((parse(start)?, parse(end)?))
}

fn ical_utc(d: &DateTime<Utc>) -> String {
    d.format("%Y%m%dT%H%M%SZ").to_string()
}

/// L'élément doit appartenir au calendrier indiqué : évite d'écrire ailleurs sur le serveur.
fn item_url(calendar: &Url, href: &str) -> Result<Url, CalError> {
    let url = calendar
        .join(href)
        .map_err(|_| CalError::invalid("Adresse de l'élément illisible"))?;
    if url.origin() != calendar.origin() || !url.path().starts_with(calendar.path()) {
        return Err(CalError::invalid("L'élément n'appartient pas à ce calendrier"));
    }
    Ok(url)
}

fn new_uid() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let mut h = RandomState::new().build_hasher();
    h.write_u128(nanos);
    format!("rc-{nanos:x}-{:016x}", h.finish())
}

// ---------------------------------------------------------------------------
// Commandes
// ---------------------------------------------------------------------------

/// Teste l'adresse et les identifiants, et liste les calendriers. Rien n'est enregistré.
#[tauri::command]
pub async fn caldav_discover(
    state: State<'_, CalDavState>,
    url: String,
    username: String,
    password: String,
) -> Result<Vec<CalendarInfo>, CalError> {
    let start = client::parse_url(&url)?;
    let creds = Credentials { username: username.trim(), password: &password };
    state.client()?.discover(&start, &creds).await
}

/// Range le mot de passe dans le Gestionnaire d'identification Windows.
#[tauri::command]
pub async fn caldav_save_password(account_id: String, password: String) -> Result<(), CalError> {
    check_account_id(&account_id)?;
    tauri::async_runtime::spawn_blocking(move || secret::save(&account_id, &password))
        .await
        .map_err(|e| CalError::keyring(&e.to_string()))?
}

/// Oublie le mot de passe du compte. Rien n'est supprimé sur le serveur.
#[tauri::command]
pub async fn caldav_forget_account(account_id: String) -> Result<(), CalError> {
    check_account_id(&account_id)?;
    tauri::async_runtime::spawn_blocking(move || secret::forget(&account_id))
        .await
        .map_err(|e| CalError::keyring(&e.to_string()))?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    ctag: Option<String>,
    changed: bool,
    items: Vec<RemoteItem>,
}

/// Recharge un calendrier si son getctag a changé (ou si `known_ctag` est vide).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn caldav_sync(
    state: State<'_, CalDavState>,
    account_id: String,
    username: String,
    calendar_url: String,
    components: Vec<String>,
    known_ctag: Option<String>,
    start: String,
    end: String,
) -> Result<SyncResult, CalError> {
    let password = password_of(&account_id).await?;
    let creds = Credentials { username: &username, password: &password };
    sync_calendar(state.client()?, &creds, &calendar_url, &components, known_ctag, &start, &end).await
}

async fn sync_calendar(
    client: &Client,
    creds: &Credentials<'_>,
    calendar_url: &str,
    components: &[String],
    known_ctag: Option<String>,
    start: &str,
    end: &str,
) -> Result<SyncResult, CalError> {
    let calendar = client::parse_url(calendar_url)?;
    let (ws, we) = parse_window(start, end)?;

    let ctag = client.ctag(&calendar, creds).await?;
    if ctag.is_some() && ctag == known_ctag {
        return Ok(SyncResult { ctag, changed: false, items: Vec::new() });
    }

    let mut items = Vec::new();
    let (s, e) = (ical_utc(&ws), ical_utc(&we));
    for component in ["VEVENT", "VTODO"] {
        if !components.iter().any(|c| c.eq_ignore_ascii_case(component)) {
            continue;
        }
        // Tâches : sans filtre de dates, pour garder celles qui n'ont pas d'échéance (Q11).
        let range = (component == "VEVENT").then_some((s.as_str(), e.as_str()));
        for (url, etag, data) in client.fetch(&calendar, creds, component, range).await? {
            items.extend(
                ical::items_from_resource(&data, url.as_str(), &etag, ws, we)
                    .into_iter()
                    .filter(|i| (i.kind == "event") == (component == "VEVENT")),
            );
        }
    }
    Ok(SyncResult { ctag, changed: true, items })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedItem {
    href: String,
    etag: String,
    items: Vec<RemoteItem>,
}

/// Crée (`href` vide) ou modifie une entrée. Renvoie la version enregistrée par le serveur.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn caldav_save_item(
    state: State<'_, CalDavState>,
    account_id: String,
    username: String,
    calendar_url: String,
    href: Option<String>,
    etag: Option<String>,
    item: ItemInput,
    start: String,
    end: String,
) -> Result<SavedItem, CalError> {
    let password = password_of(&account_id).await?;
    let creds = Credentials { username: &username, password: &password };
    save_item(state.client()?, &creds, &calendar_url, href, etag, &item, &start, &end).await
}

#[allow(clippy::too_many_arguments)]
async fn save_item(
    client: &Client,
    creds: &Credentials<'_>,
    calendar_url: &str,
    href: Option<String>,
    etag: Option<String>,
    item: &ItemInput,
    start: &str,
    end: &str,
) -> Result<SavedItem, CalError> {
    let calendar = client::parse_url(calendar_url)?;
    let (ws, we) = parse_window(start, end)?;

    let url = match href.as_deref().filter(|h| !h.is_empty()) {
        None => {
            let uid = new_uid();
            let url = item_url(&calendar, &format!("{uid}.ics"))?;
            let body = ical::build_new(item, &uid)?;
            client.put(&url, creds, body, None).await?;
            url
        }
        Some(h) => {
            let url = item_url(&calendar, h)?;
            let (current_etag, text) = client.get(&url, creds).await?;
            if let Some(known) = etag.as_deref()
                && !same_etag(known, &current_etag) {
                    return Err(CalError::conflict());
                }
            if let Some(body) = ical::patch(&text, item)? {
                client.put(&url, creds, body, Some(&current_etag)).await?;
            }
            url
        }
    };

    let (new_etag, text) = client.get(&url, creds).await?;
    let items = ical::items_from_resource(&text, url.as_str(), &new_etag, ws, we);
    Ok(SavedItem { href: url.to_string(), etag: new_etag, items })
}

#[tauri::command]
pub async fn caldav_delete_item(
    state: State<'_, CalDavState>,
    account_id: String,
    username: String,
    calendar_url: String,
    href: String,
    etag: String,
) -> Result<(), CalError> {
    let password = password_of(&account_id).await?;
    let creds = Credentials { username: &username, password: &password };
    delete_item(state.client()?, &creds, &calendar_url, &href, &etag).await
}

async fn delete_item(
    client: &Client,
    creds: &Credentials<'_>,
    calendar_url: &str,
    href: &str,
    etag: &str,
) -> Result<(), CalError> {
    let calendar = client::parse_url(calendar_url)?;
    let url = item_url(&calendar, href)?;
    client.delete(&url, creds, etag).await
}

#[cfg(test)]
mod live_tests;
