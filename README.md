# RustyCalendar 📅

**RustyCalendar** est une application de bureau Windows pour gérer vos **calendriers et tâches**, construite avec [Tauri 2](https://tauri.app) (Rust + WebView) et [Vue 3](https://vuejs.org). Elle s'appuie sur le protocole **CalDAV** pour se synchroniser avec vos calendriers en ligne — idéal pour Nextcloud, mais compatible avec tout serveur CalDAV.

<!-- TODO : ajouter ici une capture d'écran de l'application (vue Jour ou Mois) -->

## ✨ Fonctionnalités

### 📆 Vue calendrier
- **Jour** : événements et tâches du jour, avec horaires et lieux
- **Mois** et **Année** : navigation rapide entre les périodes
- Création et modification d'entrées directement depuis le calendrier

### ⏰ Vue Rappels
Inspirée des listes de l'app Rappels d'Apple, avec une mosaïque de listes intelligentes :
- **Aujourd'hui**, **Planifiées**, **Toutes**, **Urgentes**, **Terminées**, **Sans échéance**
- Sections repliables par source : « Cet appareil » + chaque compte CalDAV, avec une ligne par liste et compteur

### 🔗 Comptes CalDAV
- Connexion à plusieurs comptes (Nextcloud, etc.) avec identifiant + mot de passe (token d'application)
- Chaque liste est activable ou non, avec choix des composants synchronisés (événements et/ou tâches)
- Synchronisation automatique en arrière-plan et manuelle depuis la barre latérale
- Les tâches et événements créés dans l'app sont enregistrés sur le serveur CalDAV

### 🖥️ Widgets de bureau
Des widgets autonomes qui se placent librement sur le bureau Windows (glisser-déposer, redimensionnement, aimantation aux bords, clic droit pour le menu contextuel) :

| Widget | Description |
|---|---|
| **Aujourd'hui (Petit)** | Le prochain événement de la journée |
| **Aujourd'hui (Moyen)** | Les événements et tâches du jour |
| **Mois** | Calendrier du mois avec événements à venir en bas *(activable/désactivable, plaçable au-dessus du calendrier)* — un clic sur un jour ouvre une bulle avec les événements de ce jour-là |
| **Tâches** | Les tâches à venir, filtrables par liste CalDAV via un menu déroulant |
| **Événements à venir** | Les événements à venir, idem avec menu déroulant |

Les menus déroulants des widgets Tâches et Événements sont **dynamiques** : ils proposent les listes réellement présentes dans vos comptes CalDAV (ex. Travail, Maison…), jamais des catégories codées en dur. Plusieurs widgets du même type peuvent coexister sur le bureau, chacun affichant sa propre liste.

<!-- TODO : ajouter ici une capture d'écran des widgets sur le bureau -->

### 🎨 Confort
- Thème clair / sombre / automatique
- Lancement avec Windows (option activable dans la galerie de widgets)
- Interface en français

## 📦 Installation

### Utilisateurs Windows (recommandé)
1. Téléchargez l'installateur dans la [dernière release](https://github.com/Sullygrrd/rustycalendar/releases/latest).
2. Lancez `RustyCalendar_Setup.exe` (ou le `.msi` pour un déploiement en entreprise).
3. L'application se lance ; ajoutez votre compte CalDAV depuis la barre latérale.

### Depuis les sources
Prérequis : [Node.js](https://nodejs.org) (≥ 18), [Rust](https://rustup.rs) et les dépendances Windows de Tauri ([voir le guide](https://tauri.app/start/prerequisites/#windows)).

```bash
git clone https://github.com/Sullygrrd/rustycalendar.git
cd rustycalendar
npm install
npm run tauri dev     # développement avec rechargement à chaud
npm run tauri build   # build de production (.msi + .exe dans src-tauri/target/release/bundle/)
```

## ⚙️ Première configuration

1. Ouvrez RustyCalendar, puis la barre latérale → section **Calendriers**.
2. Cliquez pour ajouter un compte : adresse du serveur (ex. `https://cloud.exemple.com/nextcloud`), identifiant et mot de passe (un *token d'application* est recommandé).
3. Cochez les listes que vous voulez synchroniser — les tâches comme les événements apparaissent ensuite dans la vue Rappels, le calendrier et les widgets.

### 🔄 Mises à jour automatiques
RustyCalendar vérifie les nouvelles versions au lancement (application installée uniquement) et propose de les installer depuis un bandeau en haut de la fenêtre, avec barre de progression. L'installation remplace l'app et la relance automatiquement.

Les mises à jour sont publiées sur les **Releases GitHub** et signées avec une clé Ed25519 : seules les paquets publiés sur le dépôt officiel sont acceptés.

## 🛠️ Technologies

- **Front-end** : Vue 3 + TypeScript + Vite
- **Back-end** : Rust (Tauri 2) — requêtes CalDAV, stockage local, windows multiples
- **Format** : iCal / VCALENDAR pour les échanges CalDAV (support des séries récurrentes via `rrule`)
- **Mises à jour** : `tauri-plugin-updater` + GitHub Actions (`tauri-action`) pour publier une Release signée sur chaque tag `v*`

### Publier une nouvelle version
1. Modifier la version dans `package.json`, `src-tauri/Cargo.toml` et `src-tauri/tauri.conf.json`.
2. Mettre à jour [`CHANGELOG.md`](CHANGELOG.md) : ajouter une section `## [X.Y.Z] - date` résumant les nouveautés, améliorations et corrections — ce texte devient le corps de la Release GitHub.
3. Pousser le commit, puis créer et pousser un tag : `git tag v0.2.0 && git push origin v0.2.0`.
4. La CI ([`.github/workflows/release.yml`](.github/workflows/release.yml)) build l'app Windows, signe les artefacts et publie la Release avec `latest.json` — les apps déjà installées se mettent à jour d'elles-mêmes.

> La clé privée de signature doit être ajoutée dans **Settings → Secrets and variables → Actions** du dépôt, sous le nom `TAURI_PRIVATE_KEY` (contenu du fichier `src-tauri/keys/rustycalendar.key`, sans mot de passe). Cette clé ne doit jamais être versée dans le dépôt.

## 📄 Licence

Distribué sous licence [MIT](LICENSE). © 2026 Sullyvan GERARD.

---

*Fait avec ❤️ et beaucoup de café. Les captures d'écran arrivent bientôt.*