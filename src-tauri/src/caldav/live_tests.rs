//! Tests contre un vrai serveur CalDAV. Ignorés sans les variables d'environnement :
//!
//! ```text
//! RC_CALDAV_URL=http://localhost:5232/ RC_CALDAV_USER=jules RC_CALDAV_PASS=secret \
//!   cargo test caldav::live_tests -- --nocapture --test-threads=1
//! ```
//!
//! Le compte doit avoir au moins un calendrier qui accepte événements et tâches.

use super::*;

struct Env {
    url: String,
    user: String,
    pass: String,
}

fn env() -> Option<Env> {
    Some(Env {
        url: std::env::var("RC_CALDAV_URL").ok()?,
        user: std::env::var("RC_CALDAV_USER").ok()?,
        pass: std::env::var("RC_CALDAV_PASS").ok()?,
    })
}

const WS: &str = "2026-09-01T00:00:00Z";
const WE: &str = "2027-12-31T00:00:00Z";

fn event(title: &str, start: &str, end: &str) -> ItemInput {
    ItemInput {
        kind: "event".into(),
        title: title.into(),
        description: Some("Créé par les tests".into()),
        location: None,
        all_day: start.len() == 10,
        start: Some(start.into()),
        end: Some(end.into()),
        due: None,
        priority: Some("moyenne".into()),
        status: None,
        category: "personal".into(),
    }
}

#[test]
fn full_round_trip() {
    let Some(env) = env() else {
        eprintln!("RC_CALDAV_URL absent : test ignoré");
        return;
    };
    tauri::async_runtime::block_on(async {
        let client = Client::new().unwrap();
        let creds = Credentials { username: &env.user, password: &env.pass };
        let start = client::parse_url(&env.url).unwrap();

        // 1. Mauvais mot de passe, puis découverte.
        let bad = Credentials { username: &env.user, password: "faux" };
        let err = client.discover(&start, &bad).await.unwrap_err();
        assert_eq!(err.code, "auth", "{err:?}");
        assert_eq!(err.message, "Identifiant ou mot de passe refusé");

        let calendars = client.discover(&start, &creds).await.unwrap();
        println!("calendriers : {calendars:#?}");
        let cal = calendars
            .iter()
            .find(|c| c.writable && c.components.iter().any(|k| k == "VEVENT") && c.components.iter().any(|k| k == "VTODO"))
            .expect("un calendrier événements + tâches");
        let comps = cal.components.clone();

        // 2. Création d'un événement, lecture.
        let saved = save_item(&client, &creds, &cal.url, None, None, &event("Test RustyCalendar", "2026-12-21T09:00:00.000Z", "2026-12-21T10:30:00.000Z"), WS, WE)
            .await
            .unwrap();
        assert_eq!(saved.items.len(), 1);
        assert_eq!(saved.items[0].title, "Test RustyCalendar");
        assert_eq!(saved.items[0].start.as_deref(), Some("2026-12-21T09:00:00Z"));

        let first = sync_calendar(&client, &creds, &cal.url, &comps, None, WS, WE).await.unwrap();
        assert!(first.changed);
        assert!(first.items.iter().any(|i| i.href == saved.href && i.title == "Test RustyCalendar"));

        // getctag inchangé : rien à recharger.
        let again = sync_calendar(&client, &creds, &cal.url, &comps, first.ctag.clone(), WS, WE).await.unwrap();
        assert!(!again.changed && again.items.is_empty(), "ctag : {:?}", first.ctag);

        // 3. Modification depuis RustyCalendar.
        let mut renamed = event("Test renommé", "2026-12-21T09:00:00.000Z", "2026-12-21T11:00:00.000Z");
        renamed.location = Some("Salle 2".into());
        let updated = save_item(&client, &creds, &cal.url, Some(saved.href.clone()), Some(saved.etag.clone()), &renamed, WS, WE)
            .await
            .unwrap();
        assert_ne!(updated.etag, saved.etag);
        assert_eq!(updated.items[0].title, "Test renommé");
        assert_eq!(updated.items[0].location.as_deref(), Some("Salle 2"));
        assert_eq!(updated.items[0].end.as_deref(), Some("2026-12-21T11:00:00Z"));
        let after = sync_calendar(&client, &creds, &cal.url, &comps, first.ctag.clone(), WS, WE).await.unwrap();
        assert!(after.changed, "le ctag doit changer après une écriture");

        // 4. Conflit : quelqu'un modifie l'événement ailleurs, RustyCalendar a l'ancien ETag.
        let url = Url::parse(&updated.href).unwrap();
        let (etag_now, text) = client.get(&url, &creds).await.unwrap();
        let elsewhere = text.replace("SUMMARY:Test renommé", "SUMMARY:Changé sur le serveur");
        client.put(&url, &creds, elsewhere, Some(&etag_now)).await.unwrap();
        let conflict = save_item(&client, &creds, &cal.url, Some(updated.href.clone()), Some(updated.etag.clone()), &event("Ma version", "2026-12-21T09:00:00Z", "2026-12-21T11:00:00Z"), WS, WE)
            .await
            .unwrap_err();
        assert_eq!(conflict.code, "conflict");
        let (_, kept) = client.get(&url, &creds).await.unwrap();
        assert!(kept.contains("Changé sur le serveur"), "la version du serveur gagne");
        let stale_delete = delete_item(&client, &creds, &cal.url, &updated.href, &updated.etag).await.unwrap_err();
        assert_eq!(stale_delete.code, "conflict");

        // 5. Suppression avec le bon ETag.
        let (etag_now, _) = client.get(&url, &creds).await.unwrap();
        delete_item(&client, &creds, &cal.url, &updated.href, &etag_now).await.unwrap();
        let gone = sync_calendar(&client, &creds, &cal.url, &comps, None, WS, WE).await.unwrap();
        assert!(!gone.items.iter().any(|i| i.href == updated.href));

        // 6. Tâches : création, report, terminée, sans échéance.
        let task = ItemInput {
            kind: "task".into(),
            title: "Tâche de test".into(),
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
        let t = save_item(&client, &creds, &cal.url, None, None, &task, WS, WE).await.unwrap();
        assert_eq!(t.items[0].status.as_deref(), Some("en-cours"));
        let mut reporte = task.clone();
        reporte.status = Some("reporte".into());
        let t2 = save_item(&client, &creds, &cal.url, Some(t.href.clone()), Some(t.etag.clone()), &reporte, WS, WE).await.unwrap();
        assert_eq!(t2.items[0].status.as_deref(), Some("reporte"));
        let mut done = task.clone();
        done.status = Some("termine".into());
        let t3 = save_item(&client, &creds, &cal.url, Some(t2.href.clone()), Some(t2.etag.clone()), &done, WS, WE).await.unwrap();
        assert_eq!(t3.items[0].status.as_deref(), Some("termine"));

        let mut no_due = task.clone();
        no_due.title = "Sans échéance".into();
        no_due.due = None;
        let t4 = save_item(&client, &creds, &cal.url, None, None, &no_due, WS, WE).await.unwrap();
        let tasks = sync_calendar(&client, &creds, &cal.url, &comps, None, WS, WE).await.unwrap();
        assert!(tasks.items.iter().any(|i| i.kind == "task" && i.title == "Sans échéance" && i.due.is_none()));
        assert!(tasks.items.iter().any(|i| i.kind == "task" && i.status.as_deref() == Some("termine")));

        // 7. Série récurrente créée ailleurs : occurrences visibles, modification refusée.
        let series_url = Url::parse(&cal.url).unwrap().join("serie-test.ics").unwrap();
        let series = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//FR\r\nBEGIN:VEVENT\r\nUID:serie-test\r\nDTSTAMP:20261201T000000Z\r\nDTSTART;TZID=Europe/Paris:20261207T180000\r\nDTEND;TZID=Europe/Paris:20261207T190000\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\nSUMMARY:Sport\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let _ = client.put(&series_url, &creds, series.into(), None).await;
        let synced = sync_calendar(&client, &creds, &cal.url, &comps, None, WS, WE).await.unwrap();
        let sport: Vec<_> = synced.items.iter().filter(|i| i.title == "Sport").collect();
        assert_eq!(sport.len(), 4, "{sport:#?}");
        assert!(sport.iter().all(|i| i.recurring && !i.occurrence.is_empty()));
        let refused = save_item(&client, &creds, &cal.url, Some(sport[0].href.clone()), Some(sport[0].etag.clone()), &event("Sport", "2026-12-07T17:00:00Z", "2026-12-07T18:00:00Z"), WS, WE)
            .await
            .unwrap_err();
        assert_eq!(refused.code, "recurring");

        // Ménage.
        for (href, etag) in [(t3.href, t3.etag), (t4.href, t4.etag), (sport[0].href.clone(), sport[0].etag.clone())] {
            delete_item(&client, &creds, &cal.url, &href, &etag).await.unwrap();
        }

        // 8. HTTP refusé hors localhost, élément hors du calendrier refusé.
        assert_eq!(client::parse_url("http://example.org/dav").unwrap_err().code, "insecure");
        let outside = delete_item(&client, &creds, &cal.url, "/autre/chose.ics", "\"x\"").await.unwrap_err();
        assert_eq!(outside.code, "invalid");
    });
}

#[test]
fn password_cache_without_system_vault() {
    secret::set_for_tests("acc-test", "abc");
    assert_eq!(secret::get("acc-test").unwrap(), "abc");
}
