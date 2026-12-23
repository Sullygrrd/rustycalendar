//! Lecture et écriture iCalendar (RFC 5545), limitées à ce dont RustyCalendar a besoin.
//!
//! Les lignes non modifiées sont réécrites telles quelles : une modification depuis
//! RustyCalendar ne touche que les propriétés changées (titre, dates…) et garde le reste
//! (alarmes, participants, propriétés propres à Nextcloud).

use std::collections::HashSet;
use std::str::FromStr;

use chrono::{
    DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, SecondsFormat, TimeZone, Utc,
};
use serde::{Deserialize, Serialize};

use super::CalError;

// ---------------------------------------------------------------------------
// Structure : composants et propriétés
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Property {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
    /// Ligne d'origine (dépliée), réécrite à l'identique si la propriété n'a pas changé.
    raw: Option<String>,
}

impl Property {
    pub fn new(name: &str, value: impl Into<String>) -> Self {
        Property {
            name: name.to_string(),
            params: Vec::new(),
            value: value.into(),
            raw: None,
        }
    }

    pub fn with_param(mut self, name: &str, value: &str) -> Self {
        self.params.push((name.to_string(), value.to_string()));
        self
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn to_line(&self) -> String {
        if let Some(raw) = &self.raw {
            return raw.clone();
        }
        let mut line = self.name.clone();
        for (name, value) in &self.params {
            line.push(';');
            line.push_str(name);
            line.push('=');
            if value.contains([':', ';', ',']) {
                line.push('"');
                line.push_str(value);
                line.push('"');
            } else {
                line.push_str(value);
            }
        }
        line.push(':');
        line.push_str(&self.value);
        line
    }
}

#[derive(Debug, Clone)]
pub struct Component {
    pub name: String,
    pub props: Vec<Property>,
    pub children: Vec<Component>,
}

impl Component {
    pub fn new(name: &str) -> Self {
        Component {
            name: name.to_string(),
            props: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn prop(&self, name: &str) -> Option<&Property> {
        self.props.iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn props_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Property> + 'a {
        self.props
            .iter()
            .filter(move |p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn text(&self, name: &str) -> Option<String> {
        self.prop(name)
            .map(|p| unescape_text(&p.value))
            .filter(|s| !s.trim().is_empty())
    }

    pub fn remove(&mut self, name: &str) {
        self.props.retain(|p| !p.name.eq_ignore_ascii_case(name));
    }

    /// Remplace toutes les propriétés `name` par `prop`, à la place de la première.
    pub fn set(&mut self, prop: Property) {
        match self
            .props
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(&prop.name))
        {
            Some(index) => {
                let name = prop.name.clone();
                self.props[index] = prop;
                let mut seen = false;
                self.props.retain(|p| {
                    if p.name.eq_ignore_ascii_case(&name) {
                        let keep = !seen;
                        seen = true;
                        keep
                    } else {
                        true
                    }
                });
            }
            None => self.props.push(prop),
        }
    }

    pub fn set_text(&mut self, name: &str, value: Option<&str>) {
        match value.map(str::trim).filter(|v| !v.is_empty()) {
            Some(v) => self.set(Property::new(name, escape_text(v))),
            None => self.remove(name),
        }
    }
}

// ---------------------------------------------------------------------------
// Lecture et écriture du texte iCalendar
// ---------------------------------------------------------------------------

/// Découpe `NOM;PARAM=val;PARAM="v:a;l":valeur` en ses morceaux.
fn parse_line(line: &str) -> Option<Property> {
    let mut chars = line.char_indices().peekable();
    let mut name_end = None;
    while let Some(&(i, c)) = chars.peek() {
        if c == ';' || c == ':' {
            name_end = Some(i);
            break;
        }
        chars.next();
    }
    let name_end = name_end?;
    let name = line[..name_end].trim().to_ascii_uppercase();
    if name.is_empty() {
        return None;
    }

    let mut params = Vec::new();
    let mut rest = &line[name_end..];
    loop {
        if let Some(value) = rest.strip_prefix(':') {
            return Some(Property {
                name,
                params,
                value: value.to_string(),
                raw: Some(line.to_string()),
            });
        }
        rest = rest.strip_prefix(';')?;
        let eq = rest.find('=')?;
        let pname = rest[..eq].trim().to_ascii_uppercase();
        rest = &rest[eq + 1..];
        // Valeur : une ou plusieurs parties séparées par des virgules, chacune éventuellement entre guillemets.
        let mut value = String::new();
        loop {
            if let Some(quoted) = rest.strip_prefix('"') {
                let close = quoted.find('"')?;
                value.push_str(&quoted[..close]);
                rest = &quoted[close + 1..];
            } else {
                let end = rest.find([';', ':', ',']).unwrap_or(rest.len());
                value.push_str(&rest[..end]);
                rest = &rest[end..];
            }
            if let Some(next) = rest.strip_prefix(',') {
                value.push(',');
                rest = next;
            } else {
                break;
            }
        }
        params.push((pname, value));
    }
}

/// Lit un objet iCalendar et renvoie le composant VCALENDAR.
pub fn parse(text: &str) -> Result<Component, CalError> {
    // Dépliage : une ligne qui commence par une espace ou une tabulation continue la précédente.
    let mut lines: Vec<String> = Vec::new();
    for physical in text.split('\n') {
        let physical = physical.strip_suffix('\r').unwrap_or(physical);
        if let Some(cont) = physical
            .strip_prefix(' ')
            .or_else(|| physical.strip_prefix('\t'))
            && let Some(last) = lines.last_mut() {
                last.push_str(cont);
                continue;
            }
        if !physical.trim().is_empty() {
            lines.push(physical.to_string());
        }
    }

    let mut stack: Vec<Component> = Vec::new();
    let mut root: Option<Component> = None;
    for line in &lines {
        let Some(prop) = parse_line(line) else {
            continue; // ligne illisible : ignorée plutôt que de rejeter tout l'objet
        };
        match prop.name.as_str() {
            "BEGIN" => stack.push(Component::new(&prop.value.trim().to_ascii_uppercase())),
            "END" => {
                let Some(done) = stack.pop() else {
                    return Err(CalError::invalid("iCalendar mal formé (END sans BEGIN)"));
                };
                match stack.last_mut() {
                    Some(parent) => parent.children.push(done),
                    None => {
                        if root.is_none() {
                            root = Some(done);
                        }
                    }
                }
            }
            _ => {
                if let Some(current) = stack.last_mut() {
                    current.props.push(prop);
                }
            }
        }
    }
    match root {
        Some(c) if c.name == "VCALENDAR" => Ok(c),
        _ => Err(CalError::invalid("iCalendar mal formé (VCALENDAR absent)")),
    }
}

fn fold(line: &str, out: &mut String) {
    // Lignes de 75 octets au plus, coupées entre deux caractères UTF-8.
    let mut start = 0;
    let mut limit = 75;
    let bytes = line.len();
    while bytes - start > limit {
        let mut cut = start + limit;
        while !line.is_char_boundary(cut) {
            cut -= 1;
        }
        out.push_str(&line[start..cut]);
        out.push_str("\r\n ");
        start = cut;
        limit = 74;
    }
    out.push_str(&line[start..]);
    out.push_str("\r\n");
}

fn write_component(c: &Component, out: &mut String) {
    fold(&format!("BEGIN:{}", c.name), out);
    for p in &c.props {
        fold(&p.to_line(), out);
    }
    for child in &c.children {
        write_component(child, out);
    }
    fold(&format!("END:{}", c.name), out);
}

pub fn serialize(c: &Component) -> String {
    let mut out = String::new();
    write_component(c, &mut out);
    out
}

pub fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

pub fn unescape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Sépare une liste de valeurs TEXT (CATEGORIES) sur les virgules non échappées.
fn split_text_list(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in s.chars() {
        if escaped {
            current.push('\\');
            current.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == ',' {
            parts.push(unescape_text(&current));
            current.clear();
        } else {
            current.push(ch);
        }
    }
    parts.push(unescape_text(&current));
    parts
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

// ---------------------------------------------------------------------------
// Dates et durées
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IcalTime {
    Date(NaiveDate),
    Utc(DateTime<Utc>),
    Zoned(NaiveDateTime, chrono_tz::Tz),
    /// Heure « flottante » (sans fuseau) : interprétée dans le fuseau de l'ordinateur.
    Floating(NaiveDateTime),
}

/// Quelques noms de fuseaux Windows (Outlook, Exchange) vers leur équivalent IANA.
fn windows_zone(name: &str) -> Option<&'static str> {
    Some(match name {
        "Romance Standard Time" => "Europe/Paris",
        "W. Europe Standard Time" => "Europe/Berlin",
        "Central Europe Standard Time" => "Europe/Budapest",
        "Central European Standard Time" => "Europe/Warsaw",
        "GMT Standard Time" => "Europe/London",
        "Eastern Standard Time" => "America/Toronto",
        "Central Standard Time" => "America/Chicago",
        "Mountain Standard Time" => "America/Denver",
        "Pacific Standard Time" => "America/Los_Angeles",
        "UTC" | "Coordinated Universal Time" => "UTC",
        _ => return None,
    })
}

pub fn parse_tzid(tzid: &str) -> Option<chrono_tz::Tz> {
    let tzid = tzid.trim().trim_matches('"');
    if let Ok(tz) = chrono_tz::Tz::from_str(tzid.trim_start_matches('/')) {
        return Some(tz);
    }
    if let Some(iana) = windows_zone(tzid) {
        return chrono_tz::Tz::from_str(iana).ok();
    }
    // Préfixes du type « /mozilla.org/20050126_1/Europe/Paris » : on essaie les derniers segments.
    let segments: Vec<&str> = tzid.split('/').filter(|s| !s.is_empty()).collect();
    for take in [3usize, 2, 1] {
        if segments.len() >= take {
            let candidate = segments[segments.len() - take..].join("/");
            if let Ok(tz) = chrono_tz::Tz::from_str(&candidate) {
                return Some(tz);
            }
        }
    }
    None
}

fn parse_naive_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..8)?, "%Y%m%d").ok()
}

fn parse_naive_datetime(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s.get(..15)?, "%Y%m%dT%H%M%S").ok()
}

/// Lit une valeur de date (DATE ou DATE-TIME) avec son éventuel TZID.
pub fn parse_time_value(value: &str, tzid: Option<&str>, value_type: Option<&str>) -> Option<IcalTime> {
    let v = value.trim();
    let is_date = value_type.is_some_and(|t| t.eq_ignore_ascii_case("DATE")) || v.len() == 8;
    if is_date {
        return parse_naive_date(v).map(IcalTime::Date);
    }
    let ndt = parse_naive_datetime(v)?;
    if v.ends_with('Z') || v.ends_with('z') {
        return Some(IcalTime::Utc(Utc.from_utc_datetime(&ndt)));
    }
    match tzid.and_then(parse_tzid) {
        Some(tz) => Some(IcalTime::Zoned(ndt, tz)),
        None => Some(IcalTime::Floating(ndt)),
    }
}

pub fn parse_time(prop: &Property) -> Option<IcalTime> {
    parse_time_value(&prop.value, prop.param("TZID"), prop.param("VALUE"))
}

fn resolve<T: TimeZone>(tz: &T, ndt: &NaiveDateTime) -> DateTime<Utc> {
    match tz.from_local_datetime(ndt) {
        chrono::LocalResult::Single(dt) => dt.with_timezone(&Utc),
        chrono::LocalResult::Ambiguous(first, _) => first.with_timezone(&Utc),
        // Heure inexistante (passage à l'heure d'été) : on avance d'une heure.
        chrono::LocalResult::None => match tz.from_local_datetime(&(*ndt + Duration::hours(1))) {
            chrono::LocalResult::Single(dt) | chrono::LocalResult::Ambiguous(dt, _) => {
                dt.with_timezone(&Utc)
            }
            chrono::LocalResult::None => Utc.from_utc_datetime(ndt),
        },
    }
}

impl IcalTime {
    pub fn is_date(&self) -> bool {
        matches!(self, IcalTime::Date(_))
    }

    /// Instant UTC. Une date seule vaut minuit dans le fuseau de l'ordinateur.
    pub fn to_utc(self) -> DateTime<Utc> {
        match self {
            IcalTime::Date(d) => resolve(&Local, &d.and_time(NaiveTime::MIN)),
            IcalTime::Utc(dt) => dt,
            IcalTime::Zoned(ndt, tz) => resolve(&tz, &ndt),
            IcalTime::Floating(ndt) => resolve(&Local, &ndt),
        }
    }

    /// Forme envoyée à l'interface : « 2026-12-20 » pour une date, RFC 3339 en UTC sinon.
    pub fn to_api(self) -> String {
        match self {
            IcalTime::Date(d) => d.format("%Y-%m-%d").to_string(),
            other => other.to_utc().to_rfc3339_opts(SecondsFormat::Secs, true),
        }
    }

    /// Clé stable d'une occurrence (RECURRENCE-ID, EXDATE).
    pub fn key(&self) -> String {
        match self {
            IcalTime::Date(d) => d.format("%Y%m%d").to_string(),
            other => other.to_utc().format("%Y%m%dT%H%M%SZ").to_string(),
        }
    }

    pub fn add(&self, d: Duration) -> IcalTime {
        match self {
            IcalTime::Date(date) => {
                IcalTime::Date(*date + Duration::days(d.num_days().max(0)))
            }
            other => IcalTime::Utc(other.to_utc() + d),
        }
    }
}

/// Durée iCalendar : P1D, PT1H30M, -PT15M, P1W, P1DT2H…
pub fn parse_duration(s: &str) -> Option<Duration> {
    let s = s.trim();
    let (negative, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let s = s.strip_prefix('P')?;
    let mut total = Duration::zero();
    let mut number = String::new();
    let mut in_time = false;
    for ch in s.chars() {
        match ch {
            'T' => in_time = true,
            '0'..='9' => number.push(ch),
            unit => {
                let n: i64 = number.parse().ok()?;
                number.clear();
                total += match (unit, in_time) {
                    ('W', _) => Duration::weeks(n),
                    ('D', _) => Duration::days(n),
                    ('H', true) => Duration::hours(n),
                    ('M', true) => Duration::minutes(n),
                    ('S', true) => Duration::seconds(n),
                    _ => return None,
                };
            }
        }
    }
    Some(if negative { -total } else { total })
}

/// Lit une date envoyée par l'interface : « 2026-12-20 » ou RFC 3339.
pub fn parse_api_time(s: &str) -> Option<IcalTime> {
    let s = s.trim();
    if s.len() == 10 {
        return NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().map(IcalTime::Date);
    }
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| IcalTime::Utc(dt.with_timezone(&Utc)))
}

fn same_time(a: Option<&IcalTime>, b: Option<&IcalTime>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(IcalTime::Date(x)), Some(IcalTime::Date(y))) => x == y,
        (Some(x), Some(y)) if !x.is_date() && !y.is_date() => x.to_utc() == y.to_utc(),
        _ => false,
    }
}

fn time_property(name: &str, t: &IcalTime) -> Property {
    match t {
        IcalTime::Date(d) => Property::new(name, d.format("%Y%m%d").to_string()).with_param("VALUE", "DATE"),
        // Les dates partent en UTC (PRD, phase 3).
        other => Property::new(name, other.to_utc().format("%Y%m%dT%H%M%SZ").to_string()),
    }
}

fn now_stamp() -> String {
    Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

// ---------------------------------------------------------------------------
// Correspondance des champs
// ---------------------------------------------------------------------------

fn priority_label(p: u8) -> Option<&'static str> {
    match p {
        1..=4 => Some("haute"),
        5 => Some("moyenne"),
        6..=9 => Some("basse"),
        _ => None,
    }
}

fn priority_value(label: &str) -> Option<u8> {
    match label {
        "haute" => Some(1),
        "moyenne" => Some(5),
        "basse" => Some(9),
        _ => None,
    }
}

fn fold_accents(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'û' | 'ù' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Catégorie neutre d'une étiquette CATEGORIES : work, personal, health, ou None.
fn category_of(label: &str) -> Option<&'static str> {
    match fold_accents(label).as_str() {
        "travail" | "work" | "professionnel" | "pro" | "business" | "bureau" => Some("work"),
        "personnel" | "personal" | "perso" | "prive" | "private" | "famille" | "family" => {
            Some("personal")
        }
        "sante" | "health" | "medical" | "medecin" => Some("health"),
        _ => None,
    }
}

fn category_label(category: &str) -> Option<&'static str> {
    match category {
        "work" => Some("Travail"),
        "personal" => Some("Personnel"),
        "health" => Some("Santé"),
        _ => None,
    }
}

fn categories(c: &Component) -> Vec<String> {
    c.props_named("CATEGORIES")
        .flat_map(|p| split_text_list(&p.value))
        .collect()
}

fn category(c: &Component) -> &'static str {
    categories(c)
        .iter()
        .find_map(|label| category_of(label))
        .unwrap_or("other")
}

const RC_STATUS: &str = "X-RUSTYCALENDAR-STATUS";

fn task_status(c: &Component) -> Option<&'static str> {
    let status = c
        .prop("STATUS")
        .map(|p| p.value.trim().to_ascii_uppercase())
        .unwrap_or_default();
    match status.as_str() {
        "CANCELLED" => None,
        "COMPLETED" => Some("termine"),
        _ => {
            let reporte = c
                .prop(RC_STATUS)
                .is_some_and(|p| p.value.trim().eq_ignore_ascii_case("REPORTE"));
            Some(if reporte { "reporte" } else { "en-cours" })
        }
    }
}

fn is_cancelled(c: &Component) -> bool {
    c.prop("STATUS")
        .is_some_and(|p| p.value.trim().eq_ignore_ascii_case("CANCELLED"))
}

fn priority(c: &Component) -> Option<&'static str> {
    c.prop("PRIORITY")
        .and_then(|p| p.value.trim().parse::<u8>().ok())
        .and_then(priority_label)
}

// ---------------------------------------------------------------------------
// Entrées envoyées à l'interface
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteItem {
    /// "event" ou "task"
    pub kind: &'static str,
    pub uid: String,
    pub href: String,
    pub etag: String,
    /// Clé de l'occurrence pour une série, vide sinon.
    pub occurrence: String,
    pub recurring: bool,
    pub title: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub all_day: bool,
    pub start: Option<String>,
    pub end: Option<String>,
    pub due: Option<String>,
    pub priority: Option<String>,
    pub status: Option<String>,
    /// work, personal, health ou other
    pub category: String,
}

/// Ce que l'interface envoie pour créer ou modifier une entrée.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemInput {
    pub kind: String,
    pub title: String,
    pub description: Option<String>,
    pub location: Option<String>,
    #[serde(default)]
    pub all_day: bool,
    pub start: Option<String>,
    pub end: Option<String>,
    pub due: Option<String>,
    pub priority: Option<String>,
    pub status: Option<String>,
    #[serde(default = "other")]
    pub category: String,
}

fn other() -> String {
    "other".into()
}

struct EventTimes {
    start: IcalTime,
    end: IcalTime,
}

fn event_times(c: &Component) -> Option<EventTimes> {
    let start = parse_time(c.prop("DTSTART")?)?;
    let end = c
        .prop("DTEND")
        .and_then(parse_time)
        .or_else(|| {
            c.prop("DURATION")
                .and_then(|p| parse_duration(&p.value))
                .map(|d| start.add(d))
        })
        .unwrap_or_else(|| match start {
            // Sans fin : une date dure un jour, une heure précise dure zéro minute (RFC 5545).
            IcalTime::Date(d) => IcalTime::Date(d + Duration::days(1)),
            other => other,
        });
    Some(EventTimes { start, end })
}

fn base_item(c: &Component, kind: &'static str, href: &str, etag: &str) -> RemoteItem {
    RemoteItem {
        kind,
        uid: c.text("UID").unwrap_or_default(),
        href: href.to_string(),
        etag: etag.to_string(),
        occurrence: String::new(),
        recurring: false,
        title: c.text("SUMMARY").unwrap_or_else(|| "(Sans titre)".to_string()),
        description: c.text("DESCRIPTION"),
        location: c.text("LOCATION"),
        all_day: false,
        start: None,
        end: None,
        due: None,
        priority: priority(c).map(str::to_string),
        status: None,
        category: category(c).to_string(),
    }
}

fn event_item(c: &Component, href: &str, etag: &str, times: &EventTimes) -> RemoteItem {
    let mut item = base_item(c, "event", href, etag);
    item.all_day = times.start.is_date();
    item.start = Some(times.start.to_api());
    let end = match (&times.start, &times.end) {
        // Fin en date seule pour un début en date seule, même si le serveur a mélangé les deux.
        (IcalTime::Date(_), IcalTime::Date(_)) => times.end,
        (IcalTime::Date(s), _) => IcalTime::Date(*s + Duration::days(1)),
        (_, e) => *e,
    };
    item.end = Some(end.to_api());
    item
}

fn task_item(c: &Component, href: &str, etag: &str) -> Option<RemoteItem> {
    let status = task_status(c)?;
    let mut item = base_item(c, "task", href, etag);
    item.status = Some(status.to_string());
    if let Some(due) = c.prop("DUE").and_then(parse_time) {
        item.all_day = due.is_date();
        item.due = Some(due.to_api());
    }
    item.recurring = c.prop("RRULE").is_some();
    Some(item)
}

fn overlaps(start: DateTime<Utc>, end: DateTime<Utc>, ws: DateTime<Utc>, we: DateTime<Utc>) -> bool {
    start < we && (end > ws || (end == start && start >= ws))
}

/// Les occurrences d'une série, entre `ws` et `we`. None si la règle est illisible.
fn expand(master: &Component, start: &IcalTime, span: Duration, ws: DateTime<Utc>, we: DateTime<Utc>) -> Option<Vec<IcalTime>> {
    use rrule::{RRule, Tz as RTz, Unvalidated};

    let rule_text = master.prop("RRULE")?.value.clone();
    let mut until: Option<IcalTime> = None;
    let mut parts = Vec::new();
    for part in rule_text.split(';') {
        match part.split_once('=') {
            Some((k, v)) if k.eq_ignore_ascii_case("UNTIL") => {
                until = parse_time_value(v, None, None);
            }
            _ if !part.trim().is_empty() => parts.push(part.trim().to_string()),
            _ => {}
        }
    }
    let mut rule: RRule<Unvalidated> = parts.join(";").parse().ok()?;

    let (dtstart, tz) = match start {
        IcalTime::Date(d) => (RTz::UTC.from_utc_datetime(&d.and_time(NaiveTime::MIN)), RTz::UTC),
        IcalTime::Utc(dt) => (dt.with_timezone(&RTz::UTC), RTz::UTC),
        IcalTime::Zoned(_, z) => (start.to_utc().with_timezone(&RTz::Tz(*z)), RTz::Tz(*z)),
        IcalTime::Floating(_) => (start.to_utc().with_timezone(&RTz::LOCAL), RTz::LOCAL),
    };

    if let Some(u) = until {
        let u_utc = match (start, u) {
            (IcalTime::Date(_), IcalTime::Date(d)) => Utc.from_utc_datetime(&d.and_time(NaiveTime::MIN)),
            (_, IcalTime::Date(d)) => Utc.from_utc_datetime(&d.and_hms_opt(23, 59, 59)?),
            (_, other) => other.to_utc(),
        };
        if u_utc < dtstart.with_timezone(&Utc) {
            return Some(vec![*start]);
        }
        rule = rule.until(u_utc.with_timezone(&RTz::UTC));
    }

    let set = rule.build(dtstart).ok()?;
    let from = (ws - span - Duration::days(1)).with_timezone(&tz);
    let to = (we + Duration::days(1)).with_timezone(&tz);
    let result = set.after(from).before(to).all(1000);

    Some(
        result
            .dates
            .into_iter()
            .map(|dt| match start {
                IcalTime::Date(_) => IcalTime::Date(dt.with_timezone(&Utc).date_naive()),
                _ => IcalTime::Utc(dt.with_timezone(&Utc)),
            })
            .collect(),
    )
}

fn time_keys(c: &Component, name: &str) -> Vec<IcalTime> {
    c.props_named(name)
        .flat_map(|p| {
            if p.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("PERIOD")) {
                return Vec::new();
            }
            p.value
                .split(',')
                .filter_map(|v| parse_time_value(v, p.param("TZID"), p.param("VALUE")))
                .collect()
        })
        .collect()
}

/// Convertit une ressource iCalendar (un fichier .ics du serveur) en entrées pour l'interface.
/// Les séries sont dépliées sur la fenêtre `ws`..`we` ; chaque occurrence a sa clé (Q10).
pub fn items_from_resource(
    text: &str,
    href: &str,
    etag: &str,
    ws: DateTime<Utc>,
    we: DateTime<Utc>,
) -> Vec<RemoteItem> {
    let Ok(cal) = parse(text) else {
        return Vec::new();
    };
    let mut items = Vec::new();

    // Tâches : une seule entrée par tâche, même répétée.
    for c in cal.children.iter().filter(|c| c.name == "VTODO") {
        if c.prop("RECURRENCE-ID").is_some() {
            continue;
        }
        if let Some(item) = task_item(c, href, etag) {
            let keep = match (&item.status, c.prop("DUE").and_then(parse_time)) {
                (Some(s), Some(due)) if s == "termine" => {
                    let d = due.to_utc();
                    d >= ws && d < we
                }
                // Tâche terminée sans échéance : rien à afficher, on ne la garde pas.
                (Some(s), None) if s == "termine" => false,
                _ => true,
            };
            if keep {
                items.push(item);
            }
        }
    }

    // Événements : maître + exceptions (RECURRENCE-ID) regroupés par UID.
    let events: Vec<&Component> = cal.children.iter().filter(|c| c.name == "VEVENT").collect();
    let overrides: Vec<&Component> = events
        .iter()
        .copied()
        .filter(|c| c.prop("RECURRENCE-ID").is_some())
        .collect();

    for master in events.iter().copied().filter(|c| c.prop("RECURRENCE-ID").is_none()) {
        let Some(times) = event_times(master) else {
            continue;
        };
        let uid = master.text("UID").unwrap_or_default();
        let is_series = master.prop("RRULE").is_some() || master.prop("RDATE").is_some();

        if !is_series {
            if !is_cancelled(master) {
                items.push(event_item(master, href, etag, &times));
            }
            continue;
        }

        let span = match (times.start, times.end) {
            // Dates seules : on compte en jours, pour ne pas perdre une heure au passage à l'heure d'été.
            (IcalTime::Date(s), IcalTime::Date(e)) => e - s,
            (s, e) => e.to_utc() - s.to_utc(),
        };
        let mut starts = expand(master, &times.start, span, ws, we).unwrap_or_else(|| vec![times.start]);
        starts.extend(time_keys(master, "RDATE"));

        let mut excluded: HashSet<String> = time_keys(master, "EXDATE").iter().map(IcalTime::key).collect();
        let my_overrides: Vec<&Component> = overrides
            .iter()
            .copied()
            .filter(|o| o.text("UID").unwrap_or_default() == uid)
            .collect();
        for o in &my_overrides {
            if let Some(rid) = o.prop("RECURRENCE-ID").and_then(parse_time) {
                excluded.insert(rid.key());
            }
        }

        let mut seen = HashSet::new();
        for occ in starts {
            let key = occ.key();
            if excluded.contains(&key) || !seen.insert(key.clone()) {
                continue;
            }
            let occ_times = EventTimes { start: occ, end: occ.add(span) };
            if !overlaps(occ_times.start.to_utc(), occ_times.end.to_utc(), ws, we) || is_cancelled(master) {
                continue;
            }
            let mut item = event_item(master, href, etag, &occ_times);
            item.recurring = true;
            item.occurrence = key;
            items.push(item);
        }

        for o in my_overrides {
            let (Some(rid), Some(t)) = (o.prop("RECURRENCE-ID").and_then(parse_time), event_times(o)) else {
                continue;
            };
            if is_cancelled(o) || !overlaps(t.start.to_utc(), t.end.to_utc(), ws, we) {
                continue;
            }
            let mut item = event_item(o, href, etag, &t);
            item.recurring = true;
            item.occurrence = rid.key();
            items.push(item);
        }
    }

    items
}

// ---------------------------------------------------------------------------
// Écriture
// ---------------------------------------------------------------------------

fn apply_category(c: &mut Component, wanted: &str) {
    if category(c) == wanted {
        return;
    }
    // On garde les étiquettes inconnues de RustyCalendar et on remplace les nôtres.
    let mut labels: Vec<String> = categories(c)
        .into_iter()
        .filter(|l| category_of(l).is_none())
        .collect();
    if let Some(label) = category_label(wanted) {
        labels.insert(0, label.to_string());
    }
    c.remove("CATEGORIES");
    if !labels.is_empty() {
        let value = labels.iter().map(|l| escape_text(l)).collect::<Vec<_>>().join(",");
        c.props.push(Property::new("CATEGORIES", value));
    }
}

fn apply_status(c: &mut Component, wanted: &str) {
    match wanted {
        "termine" => {
            c.set(Property::new("STATUS", "COMPLETED"));
            c.set(Property::new("PERCENT-COMPLETE", "100"));
            c.set(Property::new("COMPLETED", now_stamp()));
            c.remove(RC_STATUS);
        }
        "reporte" => {
            c.set(Property::new("STATUS", "NEEDS-ACTION"));
            c.remove("COMPLETED");
            c.remove("PERCENT-COMPLETE");
            c.set(Property::new(RC_STATUS, "REPORTE"));
        }
        _ => {
            let in_process = c
                .prop("STATUS")
                .is_some_and(|p| p.value.trim().eq_ignore_ascii_case("IN-PROCESS"));
            if !in_process {
                c.set(Property::new("STATUS", "NEEDS-ACTION"));
            }
            c.remove("COMPLETED");
            c.remove("PERCENT-COMPLETE");
            c.remove(RC_STATUS);
        }
    }
}

fn input_time(s: &Option<String>) -> Result<Option<IcalTime>, CalError> {
    match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(v) => parse_api_time(v)
            .map(Some)
            .ok_or_else(|| CalError::invalid(&format!("Date illisible : {v}"))),
    }
}

/// Applique les champs de `input` au composant ; renvoie true si quelque chose a changé.
fn apply_input(c: &mut Component, input: &ItemInput) -> Result<bool, CalError> {
    let before = serialize_props(c);

    if c.text("SUMMARY").unwrap_or_default() != input.title.trim() {
        c.set_text("SUMMARY", Some(input.title.as_str()));
    }
    if c.text("DESCRIPTION") != input.description.clone().filter(|d| !d.trim().is_empty()) {
        c.set_text("DESCRIPTION", input.description.as_deref());
    }
    if c.text("LOCATION") != input.location.clone().filter(|d| !d.trim().is_empty()) {
        c.set_text("LOCATION", input.location.as_deref());
    }

    if c.name == "VEVENT" {
        let mut start = input_time(&input.start)?.ok_or_else(|| CalError::invalid("Début manquant"))?;
        let mut end = input_time(&input.end)?.unwrap_or(start);
        if input.all_day {
            // Journée entière : dates seules, fin exclusive (au moins le lendemain du début).
            let day = |t: IcalTime| match t {
                IcalTime::Date(d) => d,
                other => other.to_utc().with_timezone(&Local).date_naive(),
            };
            let first = day(start);
            let mut after = day(end);
            if after <= first {
                after = first + Duration::days(1);
            }
            start = IcalTime::Date(first);
            end = IcalTime::Date(after);
        }
        let current = event_times(c);
        let same = current.as_ref().is_some_and(|t| {
            same_time(Some(&t.start), Some(&start)) && same_time(Some(&t.end), Some(&end))
        });
        if !same {
            c.remove("DTSTART");
            c.remove("DTEND");
            c.remove("DURATION");
            c.props.push(time_property("DTSTART", &start));
            c.props.push(time_property("DTEND", &end));
        }
    } else {
        let due = input_time(&input.due)?;
        let current = c.prop("DUE").and_then(parse_time);
        if !same_time(current.as_ref(), due.as_ref()) {
            c.remove("DUE");
            if let Some(d) = due {
                // RFC 5545 : DUE ne peut pas précéder DTSTART ; on retire un début devenu incohérent.
                if let Some(s) = c.prop("DTSTART").and_then(parse_time)
                    && (s.to_utc() > d.to_utc() || s.is_date() != d.is_date()) {
                        c.remove("DTSTART");
                    }
                c.props.push(time_property("DUE", &d));
            }
        }
        if let Some(status) = input.status.as_deref()
            && task_status(c) != Some(status) {
                apply_status(c, status);
            }
    }

    if priority(c) != input.priority.as_deref() {
        match input.priority.as_deref().and_then(priority_value) {
            Some(p) => c.set(Property::new("PRIORITY", p.to_string())),
            None => c.remove("PRIORITY"),
        }
    }
    apply_category(c, &input.category);

    Ok(serialize_props(c) != before)
}

fn serialize_props(c: &Component) -> Vec<String> {
    c.props.iter().map(Property::to_line).collect()
}

/// Nouveau fichier .ics pour une entrée créée dans RustyCalendar.
pub fn build_new(input: &ItemInput, uid: &str) -> Result<String, CalError> {
    let kind = match input.kind.as_str() {
        "event" => "VEVENT",
        "task" => "VTODO",
        other => return Err(CalError::invalid(&format!("Type d'entrée inconnu : {other}"))),
    };
    let mut cal = Component::new("VCALENDAR");
    cal.props.push(Property::new("VERSION", "2.0"));
    cal.props.push(Property::new("PRODID", "-//RustyCalendar//RustyCalendar//FR"));
    cal.props.push(Property::new("CALSCALE", "GREGORIAN"));

    let mut c = Component::new(kind);
    let stamp = now_stamp();
    c.props.push(Property::new("UID", escape_text(uid)));
    c.props.push(Property::new("DTSTAMP", stamp.clone()));
    c.props.push(Property::new("CREATED", stamp.clone()));
    c.props.push(Property::new("LAST-MODIFIED", stamp));
    if kind == "VTODO" {
        c.props.push(Property::new("STATUS", "NEEDS-ACTION"));
    }
    apply_input(&mut c, input)?;
    cal.children.push(c);
    Ok(serialize(&cal))
}

/// Modifie le fichier .ics existant. Seules les propriétés changées sont réécrites.
/// Renvoie None quand rien n'a changé (aucune requête à envoyer).
pub fn patch(text: &str, input: &ItemInput) -> Result<Option<String>, CalError> {
    let mut cal = parse(text)?;
    let kind = if input.kind == "event" { "VEVENT" } else { "VTODO" };
    let count = cal.children.iter().filter(|c| c.name == kind).count();
    let index = cal
        .children
        .iter()
        .position(|c| c.name == kind)
        .ok_or_else(CalError::not_found)?;

    let c = &mut cal.children[index];
    let recurring = count > 1
        || c.prop("RRULE").is_some()
        || c.prop("RDATE").is_some()
        || c.prop("RECURRENCE-ID").is_some();
    if recurring {
        return Err(CalError::recurring());
    }

    if !apply_input(c, input)? {
        return Ok(None);
    }
    let stamp = now_stamp();
    c.set(Property::new("DTSTAMP", stamp.clone()));
    c.set(Property::new("LAST-MODIFIED", stamp));
    let sequence = c
        .prop("SEQUENCE")
        .and_then(|p| p.value.trim().parse::<u32>().ok())
        .unwrap_or(0);
    c.set(Property::new("SEQUENCE", (sequence + 1).to_string()));
    Ok(Some(serialize(&cal)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> (DateTime<Utc>, DateTime<Utc>) {
        (
            Utc.with_ymd_and_hms(2026, 9, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2027, 12, 31, 0, 0, 0).unwrap(),
        )
    }

    const NEXTCLOUD_EVENT: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Nextcloud calendar v4\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Paris\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:abc-123\r\nDTSTAMP:20261201T100000Z\r\nDTSTART;TZID=Europe/Paris:20261220T090000\r\nDTEND;TZID=Europe/Paris:20261220T103000\r\nSUMMARY:Réunion\\, équipe\r\nDESCRIPTION:Ligne 1\\nLigne 2 avec un texte assez long pour être replié sur plusi\r\n eurs lignes par le serveur\r\nCATEGORIES:Travail,Projet X\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn reads_a_nextcloud_event() {
        let (ws, we) = window();
        let items = items_from_resource(NEXTCLOUD_EVENT, "/e.ics", "\"1\"", ws, we);
        assert_eq!(items.len(), 1);
        let e = &items[0];
        assert_eq!(e.title, "Réunion, équipe");
        assert_eq!(e.start.as_deref(), Some("2026-12-20T08:00:00Z"));
        assert_eq!(e.end.as_deref(), Some("2026-12-20T09:30:00Z"));
        assert!(e.description.as_deref().unwrap().contains("plusieurs lignes"));
        assert_eq!(e.category, "work");
        assert!(!e.all_day && !e.recurring);
    }

    #[test]
    fn patch_keeps_untouched_lines() {
        let input = ItemInput {
            kind: "event".into(),
            title: "Réunion, équipe".into(),
            description: Some("Ligne 1\nLigne 2 avec un texte assez long pour être replié sur plusieurs lignes par le serveur".into()),
            location: Some("Salle B".into()),
            all_day: false,
            start: Some("2026-12-20T08:00:00.000Z".into()),
            end: Some("2026-12-20T09:30:00.000Z".into()),
            due: None,
            priority: None,
            status: None,
            category: "work".into(),
        };
        let out = patch(NEXTCLOUD_EVENT, &input).unwrap().expect("le lieu a changé");
        assert!(out.contains("LOCATION:Salle B"));
        assert!(out.contains("DTSTART;TZID=Europe/Paris:20261220T090000"), "début non modifié, gardé tel quel");
        assert!(out.contains("CATEGORIES:Travail,Projet X"));
        assert!(out.contains("BEGIN:VALARM"));
        assert!(out.contains("SEQUENCE:1"));
        for line in out.split("\r\n") {
            assert!(line.len() <= 75, "ligne trop longue : {line}");
        }

        // Rien de changé : pas de réécriture.
        let mut same = input.clone();
        same.location = None;
        assert!(patch(NEXTCLOUD_EVENT, &same).unwrap().is_none());
    }

    #[test]
    fn expands_a_weekly_series_with_exceptions() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:serie\r\nDTSTART;TZID=Europe/Paris:20261207T180000\r\nDURATION:PT1H\r\nRRULE:FREQ=WEEKLY;UNTIL=20261231T225959Z\r\nEXDATE;TZID=Europe/Paris:20261214T180000\r\nSUMMARY:Sport\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:serie\r\nRECURRENCE-ID;TZID=Europe/Paris:20261221T180000\r\nDTSTART;TZID=Europe/Paris:20261221T190000\r\nDTEND;TZID=Europe/Paris:20261221T200000\r\nSUMMARY:Sport (décalé)\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let (ws, we) = window();
        let items = items_from_resource(text, "/s.ics", "e", ws, we);
        let mut starts: Vec<_> = items.iter().map(|i| (i.start.clone().unwrap(), i.title.clone())).collect();
        starts.sort();
        assert_eq!(
            starts,
            vec![
                ("2026-12-07T17:00:00Z".to_string(), "Sport".to_string()),
                ("2026-12-21T18:00:00Z".to_string(), "Sport (décalé)".to_string()),
                ("2026-12-28T17:00:00Z".to_string(), "Sport".to_string()),
            ]
        );
        assert!(items.iter().all(|i| i.recurring));
        assert!(patch(text, &ItemInput {
            kind: "event".into(), title: "x".into(), description: None, location: None, all_day: false,
            start: Some("2026-12-07T17:00:00Z".into()), end: None, due: None, priority: None, status: None,
            category: "other".into()
        }).is_err());
    }

    #[test]
    fn all_day_and_yearly_dates() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:anniv\r\nDTSTART;VALUE=DATE:19990103\r\nRRULE:FREQ=YEARLY\r\nSUMMARY:Anniversaire\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let (ws, we) = window();
        let items = items_from_resource(text, "/a.ics", "e", ws, we);
        let starts: Vec<_> = items.iter().map(|i| i.start.clone().unwrap()).collect();
        assert_eq!(starts, vec!["2027-01-03".to_string()]);
        assert!(items[0].all_day);
        assert_eq!(items[0].end.as_deref(), Some("2027-01-04"));
        assert_eq!(items[0].occurrence, "20270103");
    }

    #[test]
    fn tasks_round_trip() {
        let input = ItemInput {
            kind: "task".into(),
            title: "Rendre le rapport".into(),
            description: None,
            location: None,
            all_day: false,
            start: None,
            end: None,
            due: Some("2026-12-22T17:00:00Z".into()),
            priority: Some("haute".into()),
            status: Some("en-cours".into()),
            category: "work".into(),
        };
        let text = build_new(&input, "t-1").unwrap();
        let (ws, we) = window();
        let items = items_from_resource(&text, "/t.ics", "e", ws, we);
        assert_eq!(items.len(), 1);
        let t = &items[0];
        assert_eq!(t.kind, "task");
        assert_eq!(t.priority.as_deref(), Some("haute"));
        assert_eq!(t.status.as_deref(), Some("en-cours"));
        assert_eq!(t.due.as_deref(), Some("2026-12-22T17:00:00Z"));
        assert_eq!(t.category, "work");

        let mut done = input.clone();
        done.status = Some("reporte".into());
        let patched = patch(&text, &done).unwrap().unwrap();
        assert!(patched.contains("X-RUSTYCALENDAR-STATUS:REPORTE"));
        let items = items_from_resource(&patched, "/t.ics", "e", ws, we);
        assert_eq!(items[0].status.as_deref(), Some("reporte"));

        done.status = Some("termine".into());
        let patched = patch(&patched, &done).unwrap().unwrap();
        assert!(patched.contains("STATUS:COMPLETED") && !patched.contains("X-RUSTYCALENDAR"));
    }

    #[test]
    fn task_without_due_date_is_kept() {
        let text = "BEGIN:VCALENDAR\nBEGIN:VTODO\nUID:x\nSUMMARY:Sans date\nEND:VTODO\nEND:VCALENDAR\n";
        let (ws, we) = window();
        let items = items_from_resource(text, "/x.ics", "e", ws, we);
        assert_eq!(items.len(), 1);
        assert!(items[0].due.is_none());
        assert_eq!(items[0].status.as_deref(), Some("en-cours"));
    }

    /// Noms des champs échangés avec le front (src/calendars.ts RemoteItem, src/caldav.ts ItemInput).
    #[test]
    fn json_contract_with_the_front() {
        let input: ItemInput = serde_json::from_str(
            r#"{"kind":"event","title":"Salon","description":null,"location":null,"allDay":true,
                "start":"2026-12-20","end":"2026-12-22","due":null,"priority":null,"status":null,"category":"other"}"#,
        )
        .unwrap();
        assert!(input.all_day);
        let text = build_new(&input, "u-1").unwrap();
        assert!(text.contains("DTSTART;VALUE=DATE:20261220") && text.contains("DTEND;VALUE=DATE:20261222"));
        assert!(!text.contains("CATEGORIES") && !text.contains("PRIORITY"));
        let (ws, we) = window();
        let item = &items_from_resource(&text, "/u-1.ics", "\"1\"", ws, we)[0];
        let json = serde_json::to_value(item).unwrap();
        let mut keys: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "allDay", "category", "description", "due", "end", "etag", "href", "kind", "location",
                "occurrence", "priority", "recurring", "start", "status", "title", "uid"
            ]
        );
        assert_eq!(json["start"], "2026-12-20");
        assert_eq!(json["end"], "2026-12-22");
        assert_eq!(json["allDay"], true);
    }

    #[test]
    fn durations_and_params() {
        assert_eq!(parse_duration("PT1H30M"), Some(Duration::minutes(90)));
        assert_eq!(parse_duration("-PT15M"), Some(Duration::minutes(-15)));
        assert_eq!(parse_duration("P1W"), Some(Duration::days(7)));
        assert_eq!(parse_duration("P1DT2H"), Some(Duration::hours(26)));
        let p = parse_line("ATTENDEE;CN=\"Dupont; Jean\";ROLE=REQ-PARTICIPANT:mailto:j@example.org").unwrap();
        assert_eq!(p.param("CN"), Some("Dupont; Jean"));
        assert_eq!(p.value, "mailto:j@example.org");
        assert!(parse_tzid("/mozilla.org/20050126_1/Europe/Paris").is_some());
        assert!(parse_tzid("Romance Standard Time").is_some());
    }
}
