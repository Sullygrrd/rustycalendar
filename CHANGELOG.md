# Changelog

Toutes les modifications notables de RustyCalendar sont documentées dans ce fichier.
Le texte de la release GitHub est généré automatiquement depuis la section de la version publiée.

## [0.2.5] - 2026-12-24

### 🔒 Sécurité
- **Chiffrement du stockage local** : tâches, événements, comptes CalDAV et copie hors ligne ne sont plus écrits en clair dans le profil Windows. Ils sont chiffrés en AES-256-GCM avec une clé générée une seule fois et rangée dans le Gestionnaire d'identification Windows (entrée « RustyCalendar Vault ») — illisible hors de ce compte Windows.
- **Migration automatique** : les données existantes sont lues normalement puis ré-écrites chiffrées au premier enregistrement ; rien n'est perdu.

## [0.2.4] - 2026-12-24

### 🔒 Sécurité
- **CSP webview activée** : la fenêtre ne peut plus charger de scripts ou ressources venant de l'extérieur — protection anti-XSS de base.

### 🔧 Améliorations
- Le menu « + Ajouter une liste » des Rappels se referme au clic en dehors ou sur la touche Échap.

## [0.2.3] - 2026-12-23

### ✨ Nouveautés
- **Personnalisation des sections Rappels** : chaque liste de la mosaïque (Aujourd'hui, Planifiées, Toutes, Urgentes, Terminées, Sans échéance) peut être masquée via une croix au survol, et retrouvée via le bouton « Ajouter une liste ».
- Le choix des listes affichées est mémorisé sur l'appareil.

### 🔧 Améliorations
- Suppression de la légende « Types » de la barre latérale.

## [0.2.2] - 2026-12-23

### ✨ Nouveautés
- **Abonnements ICS sans compte** : ajoute un calendrier simplement via son lien `.ics` (lecture seule), sans mot de passe ni configuration d'authentification. Idéal pour les calendriers de fac et Google Agenda (via l'« Adresse iCal secrète » d'un calendrier partagé).
- **Rafraîchissement malin des liens** : les flux ICS sont rechargés avec ETag/Last-Modified — rien n'est re-téléchargé si le calendrier n'a pas changé.
- **Sélecteur de type de compte** dans la fenêtre d'ajout : « Compte CalDAV » ou « Abonnement ICS », avec un guide pas à pas pour trouver le lien Google Agenda.

### 🔧 Améliorations
- Les comptes ICS ont un menu adapté (Actualiser / Modifier le lien… / Supprimer) sans demande de mot de passe.
- Modification du lien d'un abonnement existant directement depuis l'application.

## [0.2.1] - 2026-12-23

### 🎨 Icône
- **Nouvelle icône de l'application** : tuile calendrier métallique « MON 17 », présente dans tous les formats (fenêtre, barre des tâches, zone de notification, exe).

### 🔧 Nettoyage
- Suppression du code mort restant du template Tauri (commandes `greet` et `init_app` inutilisées, styles CSS `#greet-input`).

## [0.2.0] - 2026-12-23

### ✨ Nouveautés
- **Widget « Tâches à venir » repensé** : affiche désormais toutes les tâches à venir, pas seulement celles du jour — les tâches sans heure définie apparaissent enfin dans la liste.
- **Nouveau widget « Événements à venir »** : widget séparé reprenant la logique des événements affichés sous le calendrier du widget mois.
- **Menu déroulant de catégories** : le widget événements permet de filtrer par catégorie (Travail, Maison, etc.) — les catégories sont déduites dynamiquement du CalDAV connecté, rien n'est codé en dur.
- **Widgets multiples** : possibilité de placer plusieurs instances de widgets sur le bureau, y compris des widgets événements avec différentes catégories.
- **Bulle d'information sur le widget mois** : clic sur un jour du calendrier pour afficher les événements de ce jour.
- **Gestion des rappels/tâches** : vue réorganisée sur le modèle de l'app Rappels d'Apple.

### 🔧 Améliorations
- **Mises à jour automatiques** : au lancement, l'app vérifie les nouvelles versions sur GitHub Releases et propose l'installation via un bandeau (avec barre de progression).
- Retrait de la section « Événements à venir » de la vue Rappels (désormais disponible dans son widget dédié).

### 🐛 Corrections
- Correction de l'absence des tâches sans heure dans les widgets.

## [0.1.0] - 2026-12-23

### ✨ Nouveautés
- Première version publique de RustyCalendar.
- Agenda mensuel avec synchronisation CalDAV (tâches et événements).
- Widgets Windows : mois, tâches à venir, événements à venir.
- Galerie de widgets multiples sur le bureau.
- Configuration des comptes CalDAV depuis l'application.