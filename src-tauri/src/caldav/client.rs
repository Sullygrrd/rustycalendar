//! Client WebDAV/CalDAV : découverte des calendriers, lecture, écriture.
//!
//! Les redirections sont suivies à la main : reqwest transformerait un PROPFIND redirigé en GET.

use std::time::Duration;

use reqwest::{header, Method, StatusCode, Url};
use serde::Serialize;

use super::CalError;

const NS_DAV: &str = "DAV:";
const NS_CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
const NS_CS: &str = "http://calendarserver.org/ns/";
const NS_APPLE: &str = "http://apple.com/ns/ical/";

pub struct Credentials<'a> {
    pub username: &'a str,
    pub password: &'a str,
}

pub struct Response {
    pub status: StatusCode,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub body: String,
    pub url: Url,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarInfo {
    pub url: String,
    pub name: String,
    pub color: Option<String>,
    pub components: Vec<String>,
    pub writable: bool,
    pub ctag: Option<String>,
}

/// Une propriété lue dans une réponse multistatus.
#[derive(Debug, Default, Clone)]
struct Prop {
    ns: String,
    name: String,
    /// Texte de l'élément et de ses descendants, tel quel.
    text: String,
    /// Éléments descendants, sous la forme « espace|nom ».
    descendants: Vec<String>,
    hrefs: Vec<String>,
    /// Attributs name="…" des éléments <comp> (composants acceptés).
    comps: Vec<String>,
}

#[derive(Debug, Default, Clone)]
struct DavResponse {
    href: String,
    status: Option<u16>,
    props: Vec<Prop>,
}

impl DavResponse {
    fn prop(&self, ns: &str, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.ns == ns && p.name == name)
    }

    fn has_type(&self, ns: &str, name: &str) -> bool {
        let key = format!("{ns}|{name}");
        self.prop(NS_DAV, "resourcetype")
            .is_some_and(|p| p.descendants.contains(&key))
    }
}

/// Seules les adresses HTTPS sont acceptées, sauf un serveur de test sur cette machine.
pub fn check_url(url: &Url) -> Result<(), CalError> {
    match url.scheme() {
        "https" => Ok(()),
        "http" => {
            let host = url
                .host_str()
                .unwrap_or_default()
                .trim_start_matches('[')
                .trim_end_matches(']');
            let local = host.eq_ignore_ascii_case("localhost")
                || host
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback());
            if local {
                Ok(())
            } else {
                Err(CalError::insecure())
            }
        }
        _ => Err(CalError::invalid("L'adresse doit commencer par https://")),
    }
}

pub fn parse_url(s: &str) -> Result<Url, CalError> {
    let s = s.trim();
    let with_scheme = if s.contains("://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    let url = Url::parse(&with_scheme).map_err(|_| CalError::invalid("Adresse du serveur illisible"))?;
    check_url(&url)?;
    Ok(url)
}

fn origin_well_known(url: &Url) -> Url {
    let mut u = url.clone();
    u.set_path("/.well-known/caldav");
    u.set_query(None);
    u
}

fn dir_url(url: &Url) -> Url {
    let mut u = url.clone();
    if !u.path().ends_with('/') {
        let path = format!("{}/", u.path());
        u.set_path(&path);
    }
    u
}

pub struct Client {
    http: reqwest::Client,
}

impl Client {
    pub fn new() -> Result<Self, CalError> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!("RustyCalendar/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| CalError::network(&e.to_string()))?;
        Ok(Client { http })
    }

    pub async fn request(
        &self,
        method: &str,
        url: &Url,
        creds: Option<&Credentials<'_>>,
        depth: Option<&str>,
        extra: &[(header::HeaderName, String)],
        body: Option<String>,
    ) -> Result<Response, CalError> {
        let mut url = url.clone();
        let mut method = Method::from_bytes(method.as_bytes()).map_err(|_| CalError::invalid("Méthode HTTP"))?;
        let mut body = body;
        for _ in 0..6 {
            check_url(&url)?;
            let mut req = self.http.request(method.clone(), url.clone());
            if let Some(c) = creds {
                req = req.basic_auth(c.username, Some(c.password));
            }
            if let Some(d) = depth {
                req = req.header("Depth", d);
            }
            for (name, value) in extra {
                req = req.header(name.clone(), value.as_str());
            }
            if let Some(b) = &body {
                let content_type = if method.as_str() == "PUT" {
                    "text/calendar; charset=utf-8"
                } else {
                    "application/xml; charset=utf-8"
                };
                req = req.header(header::CONTENT_TYPE, content_type).body(b.clone());
            }
            let resp = req.send().await.map_err(CalError::from_reqwest)?;
            let status = resp.status();
            if status.is_redirection() && status != StatusCode::NOT_MODIFIED {
                let location = resp
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| CalError::server(status.as_u16()))?;
                url = url
                    .join(location)
                    .map_err(|_| CalError::invalid("Redirection illisible"))?;
                if status == StatusCode::SEE_OTHER {
                    method = Method::GET;
                    body = None;
                }
                continue;
            }
            let etag = resp
                .headers()
                .get(header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let last_modified = resp
                .headers()
                .get(header::LAST_MODIFIED)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let body = resp.text().await.map_err(CalError::from_reqwest)?;
            if status == StatusCode::UNAUTHORIZED {
                return Err(CalError::auth());
            }
            return Ok(Response { status, etag, last_modified, body, url });
        }
        Err(CalError::invalid("Trop de redirections"))
    }

    async fn propfind(
        &self,
        url: &Url,
        creds: &Credentials<'_>,
        depth: &str,
        body: &str,
    ) -> Result<(Url, Vec<DavResponse>), CalError> {
        let resp = self
            .request("PROPFIND", url, Some(creds), Some(depth), &[], Some(body.to_string()))
            .await?;
        if resp.status != StatusCode::MULTI_STATUS {
            return Err(CalError::from_status(resp.status));
        }
        let responses = parse_multistatus(&resp.body)?;
        Ok((resp.url, responses))
    }

    /// Trouve les calendriers derrière une adresse : un calendrier, une racine CalDAV
    /// (Nextcloud : https://serveur/remote.php/dav) ou juste le nom du serveur.
    pub async fn discover(&self, start: &Url, creds: &Credentials<'_>) -> Result<Vec<CalendarInfo>, CalError> {
        let mut principal: Option<Url> = None;
        let mut home: Option<Url> = None;
        let mut first_error: Option<CalError> = None;

        match self.propfind(start, creds, "0", DISCOVERY_BODY).await {
            Ok((final_url, responses)) => {
                if let Some(r) = responses.first() {
                    if r.has_type(NS_CALDAV, "calendar") {
                        return Ok(vec![calendar_info(&final_url, r)]);
                    }
                    principal = href_of(&final_url, r, NS_DAV, "current-user-principal");
                    home = href_of(&final_url, r, NS_CALDAV, "calendar-home-set");
                    if principal.is_none() && home.is_none() && r.has_type(NS_DAV, "collection") {
                        // Peut-être déjà le dossier des calendriers : on le liste plus bas.
                        home = Some(dir_url(&final_url));
                    }
                }
            }
            Err(e) if e.code == "auth" => return Err(e),
            Err(e) => first_error = Some(e),
        }

        if principal.is_none() && home.is_none() {
            let well_known = origin_well_known(start);
            match self.propfind(&well_known, creds, "0", DISCOVERY_BODY).await {
                Ok((final_url, responses)) => {
                    if let Some(r) = responses.first() {
                        principal = href_of(&final_url, r, NS_DAV, "current-user-principal");
                        home = href_of(&final_url, r, NS_CALDAV, "calendar-home-set");
                    }
                }
                Err(e) if e.code == "auth" => return Err(e),
                Err(e) => {
                    if first_error.is_none() {
                        first_error = Some(e);
                    }
                }
            }
        }

        if home.is_none()
            && let Some(p) = &principal {
                let (final_url, responses) = self.propfind(p, creds, "0", HOME_BODY).await?;
                if let Some(r) = responses.first() {
                    home = href_of(&final_url, r, NS_CALDAV, "calendar-home-set");
                }
            }

        let Some(home) = home else {
            return Err(first_error.unwrap_or_else(CalError::not_caldav));
        };

        let (final_url, responses) = self.propfind(&home, creds, "1", CALENDARS_BODY).await?;
        let calendars: Vec<CalendarInfo> = responses
            .iter()
            .filter(|r| r.has_type(NS_CALDAV, "calendar"))
            .map(|r| {
                let url = final_url.join(&r.href).unwrap_or_else(|_| final_url.clone());
                calendar_info(&url, r)
            })
            .filter(|c| c.components.iter().any(|k| k == "VEVENT" || k == "VTODO"))
            .collect();
        if calendars.is_empty() {
            return Err(CalError::not_caldav());
        }
        Ok(calendars)
    }

    /// Étiquette de version du calendrier (getctag, ou sync-token à défaut).
    pub async fn ctag(&self, calendar: &Url, creds: &Credentials<'_>) -> Result<Option<String>, CalError> {
        let (_, responses) = self.propfind(calendar, creds, "0", CTAG_BODY).await?;
        Ok(responses.first().and_then(|r| {
            r.prop(NS_CS, "getctag")
                .or_else(|| r.prop(NS_DAV, "sync-token"))
                .map(|p| p.text.trim().to_string())
                .filter(|s| !s.is_empty())
        }))
    }

    /// Lit les ressources (href, etag, données iCalendar) d'un composant, sur une fenêtre de temps.
    pub async fn fetch(
        &self,
        calendar: &Url,
        creds: &Credentials<'_>,
        component: &str,
        range: Option<(&str, &str)>,
    ) -> Result<Vec<(Url, String, String)>, CalError> {
        let time_range = range
            .map(|(s, e)| format!(r#"<c:time-range start="{s}" end="{e}"/>"#))
            .unwrap_or_default();
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:prop><d:getetag/><c:calendar-data/></d:prop>
  <c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="{component}">{time_range}</c:comp-filter></c:comp-filter></c:filter>
</c:calendar-query>"#
        );
        let resp = self
            .request("REPORT", calendar, Some(creds), Some("1"), &[], Some(body))
            .await?;
        if resp.status != StatusCode::MULTI_STATUS {
            return Err(CalError::from_status(resp.status));
        }
        let mut out = Vec::new();
        for r in parse_multistatus(&resp.body)? {
            let (Some(etag), Some(data)) = (r.prop(NS_DAV, "getetag"), r.prop(NS_CALDAV, "calendar-data")) else {
                continue;
            };
            let Ok(url) = resp.url.join(&r.href) else { continue };
            out.push((url, etag.text.trim().to_string(), data.text.clone()));
        }
        Ok(out)
    }

    pub async fn get(&self, url: &Url, creds: &Credentials<'_>) -> Result<(String, String), CalError> {
        let resp = self.request("GET", url, Some(creds), None, &[], None).await?;
        if !resp.status.is_success() {
            return Err(CalError::from_status(resp.status));
        }
        let etag = resp.etag.ok_or_else(|| CalError::invalid("Le serveur n'a pas renvoyé d'ETag"))?;
        Ok((etag, resp.body))
    }

    /// GET sans authentification : flux iCalendar publics (abonnements ICS).
    pub async fn public_get(
        &self,
        url: &Url,
        extra: &[(header::HeaderName, String)],
    ) -> Result<Response, CalError> {
        self.request("GET", url, None, None, extra, None).await
    }

    /// PUT avec précondition : `If-None-Match: *` pour une création, `If-Match` pour une modification.
    pub async fn put(
        &self,
        url: &Url,
        creds: &Credentials<'_>,
        body: String,
        if_match: Option<&str>,
    ) -> Result<(), CalError> {
        let cond = match if_match {
            Some(etag) => (header::IF_MATCH, etag.to_string()),
            None => (header::IF_NONE_MATCH, "*".to_string()),
        };
        let resp = self.request("PUT", url, Some(creds), None, &[cond], Some(body)).await?;
        match resp.status {
            s if s.is_success() => Ok(()),
            StatusCode::PRECONDITION_FAILED => Err(CalError::conflict()),
            s => Err(CalError::from_status(s)),
        }
    }

    pub async fn delete(&self, url: &Url, creds: &Credentials<'_>, etag: &str) -> Result<(), CalError> {
        let resp = self
            .request("DELETE", url, Some(creds), None, &[(header::IF_MATCH, etag.to_string())], None)
            .await?;
        match resp.status {
            s if s.is_success() => Ok(()),
            // Déjà supprimé ailleurs : le résultat voulu est atteint.
            StatusCode::NOT_FOUND | StatusCode::GONE => Ok(()),
            StatusCode::PRECONDITION_FAILED => Err(CalError::conflict()),
            s => Err(CalError::from_status(s)),
        }
    }
}

pub fn same_etag(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim().trim_start_matches("W/").trim_matches('"').to_string();
    norm(a) == norm(b)
}

const DISCOVERY_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:x="http://apple.com/ns/ical/">
  <d:prop>
    <d:resourcetype/><d:current-user-principal/><c:calendar-home-set/>
    <d:displayname/><x:calendar-color/><c:supported-calendar-component-set/>
    <d:current-user-privilege-set/><cs:getctag/>
  </d:prop>
</d:propfind>"#;

const HOME_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>"#;

const CALENDARS_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:x="http://apple.com/ns/ical/">
  <d:prop>
    <d:resourcetype/><d:displayname/><x:calendar-color/><c:supported-calendar-component-set/>
    <d:current-user-privilege-set/><cs:getctag/>
  </d:prop>
</d:propfind>"#;

const CTAG_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/"><d:prop><cs:getctag/><d:sync-token/></d:prop></d:propfind>"#;

fn href_of(base: &Url, r: &DavResponse, ns: &str, name: &str) -> Option<Url> {
    let href = r.prop(ns, name)?.hrefs.first()?;
    base.join(href).ok()
}

fn normalize_color(raw: &str) -> Option<String> {
    let s = raw.trim();
    let hex = s.strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", hex[..6].to_ascii_uppercase()))
}

fn calendar_info(url: &Url, r: &DavResponse) -> CalendarInfo {
    let name = r
        .prop(NS_DAV, "displayname")
        .map(|p| p.text.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            url.path_segments()
                .and_then(|mut s| s.rfind(|x| !x.is_empty()).map(str::to_string))
                .unwrap_or_else(|| "Calendrier".to_string())
        });
    let mut components: Vec<String> = r
        .prop(NS_CALDAV, "supported-calendar-component-set")
        .map(|p| p.comps.iter().map(|c| c.to_ascii_uppercase()).collect())
        .unwrap_or_default();
    if components.is_empty() {
        components = vec!["VEVENT".into(), "VTODO".into()];
    }
    let writable = match r.prop(NS_DAV, "current-user-privilege-set") {
        Some(p) => ["write", "write-content", "all", "bind"]
            .iter()
            .any(|w| p.descendants.contains(&format!("{NS_DAV}|{w}"))),
        None => true,
    };
    CalendarInfo {
        url: dir_url(url).to_string(),
        name,
        color: r.prop(NS_APPLE, "calendar-color").and_then(|p| normalize_color(&p.text)),
        components,
        writable,
        ctag: r
            .prop(NS_CS, "getctag")
            .map(|p| p.text.trim().to_string())
            .filter(|s| !s.is_empty()),
    }
}

fn parse_multistatus(body: &str) -> Result<Vec<DavResponse>, CalError> {
    let doc = roxmltree::Document::parse(body)
        .map_err(|_| CalError::invalid("Réponse XML du serveur illisible"))?;
    let is = |n: &roxmltree::Node, ns: &str, name: &str| {
        n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(ns)
    };
    let mut out = Vec::new();
    for resp in doc.descendants().filter(|n| is(n, NS_DAV, "response")) {
        let mut r = DavResponse::default();
        for child in resp.children().filter(|n| n.is_element()) {
            if is(&child, NS_DAV, "href") {
                r.href = child.text().unwrap_or_default().trim().to_string();
            } else if is(&child, NS_DAV, "status") {
                r.status = parse_status(child.text().unwrap_or_default());
            } else if is(&child, NS_DAV, "propstat") {
                let ok = child
                    .children()
                    .find(|n| is(n, NS_DAV, "status"))
                    .and_then(|n| parse_status(n.text().unwrap_or_default()))
                    .is_none_or(|s| (200..300).contains(&s));
                if !ok {
                    continue;
                }
                for prop in child.children().filter(|n| is(n, NS_DAV, "prop")) {
                    for p in prop.children().filter(|n| n.is_element()) {
                        let mut entry = Prop {
                            ns: p.tag_name().namespace().unwrap_or_default().to_string(),
                            name: p.tag_name().name().to_string(),
                            ..Default::default()
                        };
                        for d in p.descendants() {
                            if d.is_text() {
                                entry.text.push_str(d.text().unwrap_or_default());
                            } else if d.is_element() && d != p {
                                let ns = d.tag_name().namespace().unwrap_or_default();
                                let name = d.tag_name().name();
                                entry.descendants.push(format!("{ns}|{name}"));
                                if ns == NS_DAV && name == "href" {
                                    entry.hrefs.push(d.text().unwrap_or_default().trim().to_string());
                                }
                                if name == "comp"
                                    && let Some(c) = d.attribute("name") {
                                        entry.comps.push(c.to_string());
                                    }
                            }
                        }
                        r.props.push(entry);
                    }
                }
            }
        }
        if !r.href.is_empty() {
            out.push(r);
        }
    }
    Ok(out)
}

fn parse_status(line: &str) -> Option<u16> {
    line.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nextcloud_calendar_listing() {
        let body = r##"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:s="http://sabredav.org/ns" xmlns:cal="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:x1="http://apple.com/ns/ical/">
 <d:response><d:href>/remote.php/dav/calendars/jules/</d:href>
  <d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
 </d:response>
 <d:response><d:href>/remote.php/dav/calendars/jules/personal/</d:href>
  <d:propstat><d:prop>
   <d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>
   <d:displayname>Personnel</d:displayname>
   <x1:calendar-color>#0082c9ff</x1:calendar-color>
   <cal:supported-calendar-component-set><cal:comp name="VEVENT"/><cal:comp name="VTODO"/></cal:supported-calendar-component-set>
   <d:current-user-privilege-set><d:privilege><d:write/></d:privilege><d:privilege><d:read/></d:privilege></d:current-user-privilege-set>
   <cs:getctag>http://sabre.io/ns/sync/42</cs:getctag>
  </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
 </d:response>
 <d:response><d:href>/remote.php/dav/calendars/jules/contact_birthdays/</d:href>
  <d:propstat><d:prop>
   <d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>
   <d:displayname>Anniversaires des contacts</d:displayname>
   <d:current-user-privilege-set><d:privilege><d:read/></d:privilege></d:current-user-privilege-set>
  </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
  <d:propstat><d:prop><x1:calendar-color/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>
 </d:response>
</d:multistatus>"##;
        let base = Url::parse("https://cloud.example.org/remote.php/dav/calendars/jules/").unwrap();
        let responses = parse_multistatus(body).unwrap();
        let cals: Vec<CalendarInfo> = responses
            .iter()
            .filter(|r| r.has_type(NS_CALDAV, "calendar"))
            .map(|r| calendar_info(&base.join(&r.href).unwrap(), r))
            .collect();
        assert_eq!(cals.len(), 2);
        assert_eq!(cals[0].name, "Personnel");
        assert_eq!(cals[0].color.as_deref(), Some("#0082C9"));
        assert_eq!(cals[0].components, vec!["VEVENT", "VTODO"]);
        assert!(cals[0].writable);
        assert_eq!(cals[0].ctag.as_deref(), Some("http://sabre.io/ns/sync/42"));
        assert_eq!(cals[0].url, "https://cloud.example.org/remote.php/dav/calendars/jules/personal/");
        assert!(!cals[1].writable, "le calendrier des anniversaires est en lecture seule");
        assert!(cals[1].color.is_none());
    }

    #[test]
    fn refuses_plain_http_except_localhost() {
        assert!(parse_url("http://cloud.example.org/remote.php/dav").is_err());
        assert!(parse_url("http://localhost:5232/").is_ok());
        assert!(parse_url("http://127.0.0.1:5232/").is_ok());
        assert_eq!(
            parse_url("cloud.example.org/remote.php/dav").unwrap().as_str(),
            "https://cloud.example.org/remote.php/dav"
        );
        assert!(same_etag("W/\"abc\"", "\"abc\""));
    }
}
