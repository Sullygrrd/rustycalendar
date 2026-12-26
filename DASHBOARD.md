# 📊 Tableau de bord — RustyCalendar

> **Document de référence pour les IA et nouveaux développeurs.**
> Ce fichier décrit l'intégralité du projet : ce qui est implémenté, comment, où le lire dans le code.
> Dernière mise à jour : 2026-12-26 — version de l'app : **0.2.5** (commit `f1e5288`).

---

## 1. Le projet en 30 secondes

**RustyCalendar** = application de bureau Windows de **calendriers et tâches**, synchronisée via **CalDAV** (Nextcloud et compatibles), avec des **widgets de bureau autonomes**.

- **Stack** : Tauri 2 (Rust backend) + Vue 3 + TypeScript + Vite (frontend).
- **UI** : 100 % en français, thème clair/sombre/auto, style inspiré de l'app Rappels d'Apple.
- **Licence** : MIT — © 2026 Sullyvan GERARD — dépôt : `Sullygrrd/rustycalendar`.
- **Principe clé** : *toutes les requêtes réseau CalDAV passent par Rust* (la webview ne peut pas faire de PROPFIND/REPORT à un autre domaine). Les données locales vivent dans le localStorage du profil WebView, chiffrées (voir §7).

---

## 2. Architecture globale

```
┌─────────────────────────────── Webview (Vue 3) ──────────────────────────────┐
│  App.vue (routeur interne : app principale OU widget selon le label fenêtre) │
│  store.ts (état réactif local) ─ calendars.ts (comptes + cache CalDAV)       │
│  caldav.ts (façade invoke → Rust) ─ widgets.ts / snap.ts (bureau)            │
│  vault.ts (chiffrement AES-256-GCM du localStorage)                           │
└───────────────┬───────────────────────────────────────────────────────────────┘
                │ invoke / events (Tauri IPC)
┌───────────────┴─────────────── Rust (src-tauri/src) ─────────────────────────┐
│  lib.rs : fenêtre principale, tray, widgets, autostart                        │
│  caldav/ : client HTTP WebDAV, parseur iCalendar, coffre de mots de passe,    │
│            flux ICS publics                                                    │
│  vault.rs : clé AES-256-GCM dans le Gestionnaire d'identification Windows      │
└───────────────────────────────────────────────────────────────────────────────┘
```

### Fenêtres
- **`main`** : la fenêtre principale (900×650, min 760×560), **créée cachée** (`visible: false` dans `tauri.conf.json`), affichée au setup sauf si l'app a été lancée par Windows au login (`--autostart` → seuls les widgets s'ouvrent).
- **`widget-<id>`** : une fenêtre webview par widget de bureau (`decorations: false`, `transparent`, `skip_taskbar`, `always_on_bottom`). Le front sait qu'il est un widget grâce au label de sa fenêtre (`src/widgets.ts → currentWidget()`).
- **Tray** : icône zone de notification (menu « Ouvrir / Quitter »). Fermer la fenêtre principale ne quitte pas l'app si des widgets sont posés → elle est juste cachée (`on_window_event` dans `lib.rs`).

### Capabilities (`src-tauri/capabilities/`)
- `default.json` : pour `main` + `widget-*` (core, opener, drag/resize de fenêtre, menu).
- `updater.json` : plugin updater, **fenêtre `main` uniquement**.

---

## 3. Arborescence

```
rustycalendar/
├─ src/                          # Frontend (Vue 3 + TS)
│  ├─ main.ts / App.vue          # Point d'entrée + routeur app/widget
│  ├─ store.ts                   # État local (événements/tâches) + persistance
│  ├─ calendars.ts               # Comptes CalDAV, cache distant, conversion RemoteItem
│  ├─ caldav.ts                  # Façade sync/écriture CalDAV (invoke → Rust)
│  ├─ vault.ts                   # Chiffrement AES-256-GCM du localStorage
│  ├─ widgets.ts                 # Gestion des widgets (liste, positions, presets)
│  ├─ snap.ts                    # Aimantation des widgets (calcul pur, testable)
│  ├─ types.ts                   # Types partagés (Event, Task, RemoteRef…)
│  ├─ dates.ts / labels.ts       # Dates FR (semaine lundi), libellés UI
│  ├─ categories.ts / theme.ts   # Catégories, thème clair/sombre/auto
│  ├─ updates.ts / notify.ts     # Mises à jour auto, notifications
│  ├─ platform.ts / mock-data.ts # Helpers Tauri, données de démo 1er lancement
│  ├─ styles.css / app.css       # Styles globaux + thème
│  └─ components/                # 15 composants Vue (voir §5)
├─ src-tauri/                    # Backend Rust
│  ├─ src/main.rs                # main() → lib::run()
│  ├─ src/lib.rs                 # Setup, tray, widgets, commandes Tauri
│  ├─ src/vault.rs               # Clé de chiffrement (Gestionnaire d'identification)
│  ├─ src/caldav/
│  │  ├─ mod.rs                  # Commandes Tauri CalDAV + erreurs typées CalError
│  │  ├─ client.rs               # HTTP WebDAV (PROPFIND/REPORT/PUT/DELETE), découverte
│  │  ├─ ical.rs                 # Parseur/serializeur iCalendar (RFC 5545) minimal
│  │  ├─ secret.rs               # Mots de passe via keyring + cache mémoire
│  │  ├─ feed.rs                 # Abonnements ICS sans compte (ETag/Last-Modified)
│  │  └─ live_tests.rs           # Tests d'intégration contre un vrai serveur (optionnels)
│  ├─ tauri.conf.json            # Config Tauri (fenêtres, CSP, updater, bundle)
│  └─ capabilities/              # Permissions par fenêtre
├─ .github/workflows/release.yml # CI : build Windows + signature + Release GitHub
├─ README.md                     # Guide utilisateur
├─ CHANGELOG.md                  # Historique des versions (= corps des releases)
└─ _sauvegarde_avant_*/          # ⚠️ Snapshots historiques AVANT refonte (voir §10)
```

---

## 4. Les commandes Tauri (interface Rust ↔ Vue)

Déclarées dans `lib.rs → invoke_handler` :

| Commande | Rôle |
|---|---|
| `open_widget(id, kind, x, y, w?, h?)` | Crée/montre une fenêtre widget (tailles et bornes par type, validée côté Rust). Asynchrone (Windows). |
| `show_main(view?, date?, entry?, action?)` | Montre la fenêtre principale et émet l'événement `navigate` pour l'amener sur une vue/date/fiche. |
| `set_autostart(enabled)` / `is_autostart_enabled` | Lancement avec Windows (désactivé en mode debug). |
| `caldav_discover(url, user, mdp)` | Découverte des calendriers CalDAV (PROPFIND) + vérification auth. |
| `caldav_save_password(account_id, mdp)` | Range le mot de passe dans le Gestionnaire d'identification Windows. |
| `caldav_forget_account(account_id)` | Supprime le mot de passe du coffre. |
| `caldav_sync(...)` | Synchronise un compte (REPORT caldav-data, ETag, récurrences via `rrule`). |
| `caldav_save_item(input)` | Crée/modifie un événement ou tâche sur le serveur (PUT). |
| `caldav_delete_item(...)` | Supprime un élément (DELETE). |
| `ics_feed_fetch(url)` | Récupère un flux ICS public avec cache ETag/Last-Modified. |
| `vault_key(tag)` | Retourne la clé AES-256-GCM du stockage local (générée une fois, dans le coffre Windows « RustyCalendar Vault »). |

Erreurs CalDAV normalisées : `{ code, message }` avec codes `auth`, `insecure`, `invalid`, `not_found`, `not_caldav`, `conflict`, `recurring`, `keyring`, `unknown` (`caldav/mod.rs → CalError`).

---

## 5. Frontend — ce qui est fait et comment

### App.vue (328 l.)
Routeur double personnalité :
- **Mode widget** : si la fenêtre courante est `widget-*` → rend `DesktopWidget` avec le type lu depuis le label.
- **Mode app** : shell = `AppSidebar` (collapsible) + `UpdateBanner` + `AppToolbar` + vue active (`MonthView` / `YearView` / `RemindersView` / jour) + sheets modaux (`EntrySheet`, `EntryDetail`, `AccountSheet`, `WidgetGallery`) + `AppToast`.
- Écoute l'événement `navigate` émis par `show_main` (deep-link depuis les widgets).

### Store & données
| Fichier | Rôle |
|---|---|
| `types.ts` | `Event`, `Task` (id, titre, dates, priorité `basse/moyenne/haute`, statut, type, `allDay`, `remote?: RemoteRef`). `RemoteRef` = lien vers l'entrée serveur (uid, href, etag, occurrence, editable, valeurs brutes). |
| `store.ts` | État réactif `store.events/tasks` (entrées **locales** uniquement). Persiste via `vault.ts` (chiffré). API : `addEvent/addTask/updateEvent/updateTask/deleteEvent/deleteTask/toggleTask`, requêtes (`eventsOn`, `tasksOn`, `undatedTasks`, `upcomingTasks`, `upcomingEvents`). `startSync()` relance la sync quand une autre fenêtre modifie les données (broadcast). Les entrées CalDAV ne sont **jamais** écrites ici (elles vivent dans `calendars.ts`). |
| `calendars.ts` | Comptes (`rustycalendar_caldav_accounts`), cache hors-ligne des calendriers distants (`rustycalendar_caldav_cache`), visibilité de la section « Cet appareil ». Convertit les `RemoteItem` reçus de Rust en `Event`/`Task` avec `remote`. **Aucune requête réseau ici** — lecture seule du stockage, partagée avec les widgets. |
| `caldav.ts` | Façade réseau : `discover`, `saveAccount`, `addFeed`, `removeAccount`, `syncAll` (fenêtre glissante, sync auto **toutes les 15 min**), `saveRemote`, `deleteRemote`, `toggleRemoteTask`. Convertit `Event/Task` → `ItemInput` pour Rust. Erreurs → `CalErr {code, message}`. |
| `vault.ts` | `writeJson/readJson` : sérialise + chiffre (AES-256-GCM, IV 12 octets, préfixe `enc1:`), clé via `vault_key` (Rust). Migration automatique : les valeurs en clair existantes sont lues puis ré-écrites chiffrées. En `vite dev` hors Tauri → clair (pour ne pas casser le dev). |

### Vues
| Composant | Lignes | Description |
|---|---|---|
| `MonthView.vue` | 340 | Grille mensuelle (semaine lundi), événements en pastilles, clic = sélection, double-clic = nouvelle entrée, `EventList` pour le jour sélectionné. |
| `YearView.vue` | 225 | Vue annuelle (mini-calendriers). |
| `RemindersView.vue` | 748 | **Vue Rappels façon Apple** : mosaïque de listes intelligentes (Aujourd'hui, Planifiées, Toutes, Urgentes, Terminées, Sans échéance) **personnalisables** (masquage au survol via croix, bouton « + Ajouter une liste », mémorisé sur l'appareil) + sections repliables par source (« Cet appareil » + comptes CalDAV/ICS) avec compteurs. |
| `EventList.vue` | 325 | Liste chronologique du jour : bandeau « journée entière » + timeline. |
| `TaskList.vue` | 170 | Tâches du jour groupées. |
| `PeriodHeader.vue` / `AppToolbar.vue` | 100/87 | Navigation période (précédent/suivant/aujourd'hui) + sélecteur de vue (Jour/Mois/Année/Rappels) + bouton galerie de widgets. |

### Fenêtres modales & divers
| Composant | Rôle |
|---|---|
| `EntrySheet.vue` (460) | Création/édition d'un événement ou d'une tâche : type, calendrier cible (« Cet appareil » ou un calendrier CalDAV), titre, dates, heure, journée entière, priorité, catégorie. |
| `EntryDetail.vue` (399) | Fiche d'une entrée (bulle ancrée près du clic) : infos, édition, suppression. |
| `AccountSheet.vue` (390) | Ajout/édition de compte : **choix du type** (« Compte CalDAV » ou « Abonnement ICS ») avec guide pas à pas (dont adresse iCal secrète de Google Agenda), découverte des listes, activation/désactivation par liste + choix des composants (événements et/ou tâches). |
| `AppSidebar.vue` (496) | Barre latérale : mini-calendrier, gestion des comptes CalDAV (sync manuelle, menu par compte : Actualiser / Modifier le lien… / Supprimer pour les flux ICS), visibilité « Cet appareil ». |
| `UpdateBanner.vue` (121) | Bandeau de mise à jour auto (version, bouton installer, barre de progression). |
| `AppToast.vue` (39) | Toast de confirmation. |
| `WidgetGallery.vue` (272) | Galerie : ajouter/retirer des widgets, presets de tailles, option « Lancer avec Windows ». |

### Widgets de bureau
| Fichier | Rôle |
|---|---|
| `DesktopWidget.vue` (1437) | **Le plus gros composant.** Rend le bon layout selon `kind` : `today-s` (prochain événement), `today-m` (événements + tâches du jour), `month` (calendrier, clic sur un jour = bulle ; pastilles colorées par entrée du jour via `dayEntries`, et lignes détaillées avec titre quand le widget fait >= 420 px de large (`detailed`/`cellRows`/`showCellTime`), calquées sur MonthView de l'app ; les jours ne montrent que les entrées de la liste choisie dans le widget Événements (`eventCat`); option `slideToWeek` : 5 semaines glissantes centrées sur la semaine en cours au lieu de la grille du mois (`dayInfo` + `sliding`)), `tasks` (tâches à venir + filtre liste CalDAV dynamique, **liste scrollable** via `.tasklist`), `events` (événements à venir + filtre catégorie dynamique, **liste scrollable** via `.evlist`). Les widgets `tasks` et `events` rendent toutes les entrées à venir et scrollent à la molette quand la liste déborde (barre de défilement masquée par CSS) ; ces zones sont exclues du glisser-déposer. Les dates hors année en cours portent l'année dans les libellés (`whenLabel` / `taskWhen` : « 25 déc. 2027 ») ; les événements d'une journée entière multi-jours affichent leur durée (« 11 nov. · 3 j », via `allDayLength`). Gère : glisser-déposer, **poignées d'étirement sur les 8 bords/corners** (phase 4, `startResize`), menu contextuel clic droit avec sous-menu **« Options »** regroupant toutes les options modifiables (liste à afficher → sous-menu des listes CalDAV/« Cet appareil », centrage sur la semaine en cours pour le widget Mois, taille du texte → 6 paliers via la variable CSS `--fs`, taille du widget), aimantation via `settleWidget`. Les listes du menu déroulant sont dérivées des comptes CalDAV réellement connectés (jamais codées en dur). Mode `preview` (galerie). |
| `widgets.ts` (331) | Registre persistant des widgets (`WidgetEntry {id, kind, x, y, w?, h?}`), presets/tailles/bornes (miroir de `widget_limits` dans lib.rs), options par widget (mois : `slideToWeek`, `fontScale` ; tâches : catégorie/liste sélectionnée), autostart souhaité, `restoreWidgets()` au lancement, `settleWidget()` (aimantation + persistance). La liste d'événements du menu déroulant du widget Événements (`eventCat` / `setEventCategory`) est **partagée avec le widget Mois** (clé dédiée + sync via l'événement storage). |
| `snap.ts` (92) | **Calcul pur, sans Tauri** : colle les widgets aux bords de la zone de travail et entre voisins (seuil 16 px, écart 8 px). Sépare `move` (glissement d'un bloc) et `resize` (chaque bord se colle seul). Testable unitairement. |

### Multi-fenêtre
- `platform.ts` : wrappers `call/invoke/broadcast/onEvent` + `isTauri()` (no-op en navigateur pour le dev).
- Chaque modification de données est **broadcastée** aux autres fenêtres → les widgets se rafraîchissent quand l'app principale sync ou édite.
- Les widgets lisent le cache CalDAV hors-ligne (`calendars.ts`) : ils fonctionnent sans réseau.

---

## 6. Backend Rust — ce qui est fait et comment

### `lib.rs` (236 l.)
Setup (tray, affichage conditionnel selon `--autostart`), gestionnaires de fenêtre (cache au close si widgets présents), les 11 commandes Tauri (§4). Types de widgets : tailles par défaut + bornes d'étirement par famille (`today-s`, `today-m`, `month`, `tasks`, `events`).

### `caldav/`
| Fichier | Rôle |
|---|---|
| `mod.rs` (388) | État partagé `CalDavState`, erreurs `CalError`, orchestration : découverte (PROPFIND sur DAV root → listes de calendriers), sync (REPORT `calendar-data` + `expand` pour les séries via crate `rrule`, ETag `getetag`, fuseaux via `chrono-tz`), écriture (PUT/DELETE). |
| `client.rs` (595) | Client WebDAV/CalDAV : **redirections suivies à la main** (reqwest transformerait un PROPFIND redirigé en GET), parsing des réponses `multistatus` (roxmltree), garde-fous : HTTPS obligatoire (`check_url`), détection « pas CalDAV », gestion 401/403/412 (conflit). |
| `ical.rs` (1333) | **Parseur/serializeur iCalendar fait maison, minimal mais fidèle** : lignes dépliées, propriétés conservées telles quelles si non modifiées (les edits RustyCalendar ne touchent que les champs édités → préserve alarmes, participants, props Nextcloud). Séries récurrentes : lecture/expansion supportées, **modification interdite** (erreur `recurring`). `ItemInput`/`RemoteItem` = DTOs vers le front. |
| `secret.rs` (63) | Mots de passe dans le Gestionnaire d'identification Windows (service « RustyCalendar CalDAV », username = id du compte) via crate `keyring`, + cache mémoire pendant la session. |
| `feed.rs` (114) | Abonnements ICS publics : normalisation d'URL (`webcal://` → `https://`, HTTPS obligatoire), fetch avec **cache ETag/Last-Modified** (rien re-téléchargé si inchangé). Lecture seule. |
| `live_tests.rs` (181) | Tests d'intégration contre un vrai serveur CalDAV (opt-in, hors CI). |

### `vault.rs` (65)
Génère une clé AES-256-GCM (getrandom) **une seule fois**, la stocke dans le Gestionnaire d'identification Windows (entrée « RustyCalendar Vault »). La commande `vault_key` retourne la clé en hex au front.

### Dépendances clés (`Cargo.toml`)
`tauri` 2, `reqwest`, `roxmltree` (XML DAV), `chrono` + `chrono-tz` (dates/fuseaux), `rrule` (récurrences), `keyring` (coffres), `getrandom`. Profil release optimisé (lto, strip, panic=abort).

---

## 7. Sécurité — décisions prises

1. **Chiffrement du stockage local** (0.2.5) : tâches/événements/contes/cache → AES-256-GCM dans le localStorage, clé dans le Gestionnaire d'identification Windows → illisible hors de ce compte Windows. Migration automatique des données en clair existantes.
2. **Mots de passe CalDAV** jamais en clair : uniquement dans le coffre Windows (`secret.rs`), transitent une fois par IPC (`caldav_discover`, `caldav_save_password`).
3. **CSP webview** (0.2.4) : `script-src 'self'`, `connect-src 'self' https://*` → anti-XSS + pas de chargement de ressources extérieures.
4. **HTTPS obligatoire** pour CalDAV et flux ICS (`check_url` côté Rust).
5. **Updates signées Ed25519** : seules les releases du dépôt officiel sont acceptées (pubkey dans `tauri.conf.json`).
6. **Capacités restreintes** : updater limité à la fenêtre principale ; permissions fenêtre minimales pour les widgets.

---

## 8. Mises à jour & CI/CD

- **App** : `tauri-plugin-updater` — au lancement, vérifie `latest.json` sur les Releases GitHub, propose l'install via `UpdateBanner` (progression + relance auto).
- **CI** (`.github/workflows/release.yml`) : déclenchée par tag `v*` → build Windows (`npm ci` + `tauri build`), signature (`TAURI_PRIVATE_KEY` en secret GitHub), Release auto avec les `.msi`/`.exe` + `latest.json`. **Le corps de la release est généré depuis la section du CHANGELOG.md.**
- **Procédure de release** : bump version dans `package.json` + `Cargo.toml` + `tauri.conf.json` → section `## [X.Y.Z]` dans CHANGELOG.md → commit → `git tag vX.Y.Z && git push origin vX.Y.Z`.

---

## 9. Démarrer en dev / tester

```bash
npm install
npm run tauri dev      # dev avec HMR (CalDAV et vault désactivés hors Tauri : fallback clair)
npm run tauri build    # build production
cargo test --manifest-path src-tauri/Cargo.toml   # tests unitaires Rust (12/12 verts à la 0.2.1)
```

- UI entièrement en français ; semaine commence le lundi (`dates.ts`).
- Tests front : `snap.ts` est un module pur (pas de Tauri) → testable sans fenêtre.
- `cargo clippy` tenu au vert (revue de code complète à la 0.2.1).

---

## 10. Limites connues & choix assumés

- **Séries récurrentes** : lisibles et expansion correctes, mais **non modifiables/supprimables depuis l'app** (erreur `recurring` renvoyée au front).
- **Widgets** : une seule instance par type possible à créer via la galerie ; plusieurs instances du même type coexistent (chacune sa propre config), mais `today-s`/`today-m` sont la même famille « Aujourd'hui ».
- **Autostart** : ignoré en mode debug (lancerait Vite absent au login) → tester avec un build.
- **`_sauvegarde_avant_caldav/`, `_sauvegarde_avant_phase4/`, `_sauvegarde_avant_refonte/`** : snapshots historiques du code avant les grandes phases (CalDAV, widgets phase 4, refonte). **Ne pas modifier, ne pas s'en servir comme référence** — le code actif est dans `src/` et `src-tauri/src/`.
- Historique git : commits en français, convention `type: description` (feat/fix/securité/Bump version).

---

## 11. Carte rapide « où chercher quoi »

| Je veux comprendre / changer… | Fichier |
|---|---|
| Les types de données | `src/types.ts` |
| Le stockage local + chiffrement | `src/vault.ts`, `src-tauri/src/vault.rs` |
| La sync CalDAV côté Rust | `src-tauri/src/caldav/` (mod, client, ical) |
| La sync côté JS | `src/caldav.ts` |
| Comptes CalDAV / cache hors-ligne | `src/calendars.ts` |
| Les widgets (logique) | `src/widgets.ts`, `src/snap.ts` |
| Les widgets (rendu/interactions) | `src/components/DesktopWidget.vue` |
| La vue Rappels | `src/components/RemindersView.vue` |
| Les modaux (entrée, compte) | `src/components/EntrySheet.vue`, `AccountSheet.vue` |
| Les commandes Tauri | `src-tauri/src/lib.rs` + `caldav/mod.rs` |
| Les permissions fenêtre | `src-tauri/capabilities/` |
| Config app (fenêtres, CSP, updater) | `src-tauri/tauri.conf.json` |
| Release / CI | `.github/workflows/release.yml`, `CHANGELOG.md` |
| Historique des décisions produit | `CHANGELOG.md` (0.1.0 → 0.2.5) |