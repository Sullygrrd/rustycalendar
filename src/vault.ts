// Chiffrement du stockage local (AES-256-GCM), clés conservées dans le Gestionnaire
// d'identification Windows via la commande Rust `vault_key` (src-tauri/src/vault.rs).
//
// Les données sensibles (tâches et événements CalDAV, comptes, copie hors ligne) ne sont
// plus écrites en clair : hors de ce compte Windows, le contenu du localStorage reste
// illisible. Les anciennes valeurs en clair sont lues telles quelles puis ré-écrites
// chiffrées au premier enregistrement (migration automatique, rien n'est perdu).
//
// Dans un navigateur simple (npm run vite dev, hors Tauri), la clé est indisponible :
// on retombe sur du clair pour ne pas casser le développement.

import { call, isTauri } from './platform';

/** Préfixe disant qu'une valeur est stockée chiffrée. */
const PREFIX = 'enc1:';
const IV_LEN = 12;

const keys = new Map<string, Promise<CryptoKey | null>>();

function hexToBytes(hex: string): Uint8Array<ArrayBuffer> | null {
  if (hex.length % 2 !== 0) return null;
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) {
    const byte = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
    if (Number.isNaN(byte)) return null;
    out[i] = byte;
  }
  return out;
}

function bytesToB64(bytes: Uint8Array): string {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) {
    s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(s);
}

function b64ToBytes(b64: string): Uint8Array<ArrayBuffer> {
  const s = atob(b64);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

/** Clé de chiffrement de l'étiquette `tag`, chargée une fois puis mise en cache mémoire. */
export function vaultKey(tag: string): Promise<CryptoKey | null> {
  let p = keys.get(tag);
  if (!p) {
    p = (async (): Promise<CryptoKey | null> => {
      if (!isTauri() || typeof crypto === 'undefined' || !crypto.subtle) return null;
      try {
        const hex = await call<string>('vault_key', { tag });
        if (!hex) return null;
        const bytes = hexToBytes(hex);
        if (!bytes || bytes.length !== 32) return null;
        return await crypto.subtle.importKey('raw', bytes as BufferSource, 'AES-GCM', false, ['encrypt', 'decrypt']);
      } catch (e) {
        console.warn(`Coffre indisponible pour « ${tag} », données écrites en clair`, e);
        return null;
      }
    })();
    keys.set(tag, p);
  }
  return p;
}

/** Écrit `value` (JSON) chiffré si le coffre est disponible, en clair sinon. */
export async function writeJson(key: string, value: unknown, tag: string): Promise<void> {
  const json = JSON.stringify(value);
  const k = await vaultKey(tag);
  if (!k) {
    localStorage.setItem(key, json);
    return;
  }
  const iv = crypto.getRandomValues(new Uint8Array(IV_LEN));
  const ct = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, k, new TextEncoder().encode(json)));
  const merged = new Uint8Array(IV_LEN + ct.length);
  merged.set(iv);
  merged.set(ct, IV_LEN);

  localStorage.setItem(key, PREFIX + bytesToB64(merged));
}

/** Lit la valeur de `key` : la déchiffre si besoin, renvoie `fallback` si lecture impossible. */
export async function readJson<T>(key: string, tag: string, fallback: T): Promise<T> {
  const raw = localStorage.getItem(key);
  if (raw === null) return fallback;
  if (!raw.startsWith(PREFIX)) {
    try {
      return JSON.parse(raw) as T;
    } catch {
      console.error(`Lecture impossible de ${key}, valeur ignorée`);
      return fallback;
    }
  }
  const k = await vaultKey(tag);
  if (!k) {
    console.error(`Données chiffrées « ${key} » mais coffre indisponible`);
    return fallback;
  }
  try {
    const merged = b64ToBytes(raw.slice(PREFIX.length));
    const plain = await crypto.subtle.decrypt(
      { name: 'AES-GCM', iv: merged.slice(0, IV_LEN) },
      k,
      merged.slice(IV_LEN)
    );
    return JSON.parse(new TextDecoder().decode(plain)) as T;
  } catch (e) {
    console.error(`Déchiffrement impossible de ${key}`, e);
    return fallback;
  }
}