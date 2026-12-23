// Mises à jour automatiques de l'application depuis les Releases GitHub.
// La clé publique de signature est dans src-tauri/tauri.conf.json ; le manifeste
// latest.json est généré à chaque Release par la CI (tauri-action).

import { check, type Update } from '@tauri-apps/plugin-updater';
import { isTauri } from './platform';

/**
 * Cherche une mise à jour disponible. Renvoie null s'il n'y en a pas,
 * ou si la vérification échoue (hors connexion, pas une Release publiée…).
 * Le silence en cas d'échec est volontaire : pas de bruit pour un utilisateur hors ligne.
 */
export async function findUpdate(): Promise<Update | null> {
  if (!isTauri()) return null;
  try {
    return await check();
  } catch {
    return null;
  }
}

/**
 * Télécharge puis installe la mise à jour (l'installateur remplace l'app
 * et relance RustyCalendar automatiquement). onProgress reçoit un pourcentage.
 */
export async function installUpdate(update: Update, onProgress: (pct: number) => void): Promise<void> {
  let downloaded = 0;
  let total = 0;
  await update.downloadAndInstall((event) => {
    switch (event.event) {
      case 'Started':
        total = event.data.contentLength ?? 0;
        break;
      case 'Progress':
        downloaded += event.data.chunkLength;
        onProgress(total > 0 ? Math.min(100, Math.round((downloaded / total) * 100)) : 0);
        break;
      default:
        break;
    }
  });
}