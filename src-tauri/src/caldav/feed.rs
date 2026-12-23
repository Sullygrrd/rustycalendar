//! Abonnements iCalendar publics (flux `.ics`, sans authentification).
//!
//! Utile quand l'utilisateur n'a pas de compte CalDAV : calendrier de fac, Google Agenda
//! (adresse iCal secrète d'un calendrier public)… L'abonnement est en lecture seule ;
//! la requête est mise en cache côté serveur via ETag / Last-Modified.

use std::collections::BTreeSet;

use reqwest::{header, Url};
use serde::Serialize;
use tauri::State;

use super::{client, ical, CalError, CalDavState};

/// Normalise une adresse de flux : `webcal://` devient `https://`, un schéma manquant
/// est complété, et seules les adresses HTTPS sont acceptées.
pub fn feed_url(raw: &str) -> Result<Url, CalError> {
    let s = raw.trim().trim_start_matches("webcal://").trim_start_matches("WEBD+CAL://");
    let url = if s.contains("://") {
        Url::parse(s).map_err(|_| CalError::invalid("Adresse du flux illisible"))?
    } else {
        Url::parse(&format!("https://{s}"))
            .map_err(|_| CalError::invalid("Adresse du flux illisible"))?
    };
    client::check_url(&url)?;
    Ok(url)
}

/// Résultat d'un rafraîchissement de flux, renvoyé au front.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedResult {
    /// `false` quand le serveur a répondu 304 : la copie locale est toujours à jour.
    changed: bool,
    /// Nom du calendrier lu dans X-WR-CALNAME, sinon None.
    name: Option<String>,
    etag: Option<String>,
    last_modified: Option<String>,
    /// Composants présents dans le flux (VEVENT, VTODO) : sert au filtrage du front.
    components: Vec<String>,
    items: Vec<ical::RemoteItem>,
}

/// Télécharge un flux iCalendar, en conditionne la requête par l'ETag ou la date
/// déjà connus, puis en extrait les événements et tâches de la fenêtre demandée.
#[tauri::command]
pub async fn ics_feed_fetch(
    state: State<'_, CalDavState>,
    url: String,
    known_etag: Option<String>,
    known_last_modified: Option<String>,
    start: String,
    end: String,
) -> Result<FeedResult, CalError> {
    let target = feed_url(&url)?;
    let (ws, we) = super::parse_window(&start, &end)?;

    let mut extra: Vec<(header::HeaderName, String)> = Vec::new();
    if let Some(etag) = known_etag.filter(|e| !e.is_empty()) {
        extra.push((header::IF_NONE_MATCH, etag));
    } else if let Some(lm) = known_last_modified.filter(|s| !s.is_empty()) {
        extra.push((header::IF_MODIFIED_SINCE, lm));
    }

    let resp = state.client()?.public_get(&target, &extra).await?;
    let unchanged = FeedResult { changed: false, name: None, etag: None, last_modified: None, components: Vec::new(), items: Vec::new() };
    if resp.status == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(unchanged);
    }
    if !resp.status.is_success() {
        return Err(CalError::from_status(resp.status));
    }

    let calendar = ical::parse(&resp.body)?;
    let name = calendar.text("X-WR-CALNAME");

    let mut components: BTreeSet<String> = BTreeSet::new();
    for child in &calendar.children {
        if child.name == "VEVENT" || child.name == "VTODO" {
            components.insert(child.name.clone());
        }
    }

    let etag = resp.etag;
    let last_modified = resp.last_modified.filter(|s| !s.is_empty());
    let items = ical::items_from_resource(&resp.body, &url, etag.as_deref().unwrap_or_default(), ws, we);

    Ok(FeedResult {
        changed: true,
        name,
        etag,
        last_modified,
        components: components.into_iter().collect(),
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_feed_adresses() {
        let webcal = feed_url("webcal://cal.exemple.fr/planning.ics").unwrap();
        assert_eq!(webcal.scheme(), "https");
        assert_eq!(webcal.path(), "/planning.ics");

        let bare = feed_url("cal.exemple.fr/planning.ics").unwrap();
        assert_eq!(bare.scheme(), "https");

        // Les flux http ne passent pas, sauf sur cette machine.
        assert!(feed_url("http://cal.exemple.fr/a.ics").is_err());
        assert!(feed_url("https://").is_err());
    }
}