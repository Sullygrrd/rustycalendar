// Synchronisation et écriture CalDAV (phase 3). Toutes les requêtes passent par Rust
// (src-tauri/src/caldav) : la webview ne peut pas appeler un autre domaine en PROPFIND ou REPORT.

import { reactive } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { Event, Priorite, RemoteRef, Task, TaskStatus } from './types';
import {
  apiDate,
  cacheKey,
  cal,
  categoryOfEvent,
  categoryOfTask,
  saveCalendars,
  type Account,
  type CalendarInfo,
  type RemoteCalendar,
  type RemoteItem
} from './calendars';
import { dayKey } from './dates';
import { isTauri } from './platform';
import { notify } from './notify';

export interface CalErr {
  code: string;
  message: string;
}

const SYNC_EVERY_MS = 15 * 60 * 1000;

export const syncState = reactive({ running: false });

function toCalErr(e: unknown): CalErr {
  if (e && typeof e === 'object' && 'code' in e && 'message' in e) {
    return { code: String((e as CalErr).code), message: String((e as CalErr).message) };
  }
  return { code: 'unknown', message: String(e) };
}

export function errorMessage(e: unknown): string {
  return toCalErr(e).message;
}

async function invokeCal<T>(command: string, args: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw { code: 'browser', message: 'Les calendriers CalDAV fonctionnent dans l’application de bureau.' } satisfies CalErr;
  }
  try {
    return await invoke<T>(command, args);
  } catch (e) {
    throw toCalErr(e);
  }
}

/** Fenêtre synchronisée : du 1er du mois, 3 mois en arrière, à 12 mois en avant (Q13). */
export function syncWindow(now = new Date()): { start: string; end: string } {
  const start = new Date(now.getFullYear(), now.getMonth() - 3, 1);
  const end = new Date(now.getFullYear(), now.getMonth() + 13, 1);
  return { start: start.toISOString(), end: end.toISOString() };
}

// ---------- Comptes ----------

export function discover(url: string, username: string, password: string): Promise<CalendarInfo[]> {
  return invokeCal<CalendarInfo[]>('caldav_discover', { url, username, password });
}

function labelOf(url: string, username: string): string {
  try {
    const host = new URL(url.includes('://') ? url : `https://${url}`).hostname;
    return `${username}@${host}`;
  } catch {
    return username;
  }
}

/** Ajoute un compte (ou met à jour son mot de passe et ses calendriers), puis le synchronise. */
export async function saveAccount(input: {
  id?: string;
  url: string;
  username: string;
  password: string;
  calendars: CalendarInfo[];
  enabled: string[];
}): Promise<Account> {
  const id = input.id ?? `acc-${Date.now().toString(36)}${Math.floor(Math.random() * 1e4).toString(36)}`;
  await invokeCal('caldav_save_password', { accountId: id, password: input.password });

  const previous = cal.accounts.find((a) => a.id === id);
  const calendars: RemoteCalendar[] = input.calendars.map((c) => ({
    url: c.url,
    name: c.name,
    color: c.color,
    components: c.components,
    writable: c.writable,
    enabled: input.enabled.includes(c.url)
  }));
  // Calendriers disparus du serveur : on oublie leur copie locale.
  for (const old of previous?.calendars ?? []) {
    if (!calendars.some((c) => c.url === old.url)) delete cal.cache[cacheKey(id, old.url)];
  }

  const account: Account = {
    id,
    url: input.url.trim(),
    username: input.username.trim(),
    label: labelOf(input.url, input.username.trim()),
    calendars,
    syncedAt: previous?.syncedAt ?? null,
    error: null
  };
  if (previous) Object.assign(previous, account);
  else cal.accounts.push(account);
  void saveCalendars();

  const stored = cal.accounts.find((a) => a.id === id) as Account;
  await syncAccount(stored, true);
  return stored;
}

/** Libellé lisible pour un abonnement ICS, déduit de l'adresse. */
function feedLabel(url: string): string {
  try {
    const u = new URL(url.includes('://') ? url : `https://${url}`);
    return u.hostname.replace(/^www\./, '');
  } catch {
    return url;
  }
}

/** Ajoute (ou remplace) un abonnement ICS : télécharge le flux, puis le synchronise. */
export async function addFeed(urlInput: string, id?: string): Promise<Account> {
  const url = urlInput.trim();
  const { start, end } = syncWindow();
  const result = await invokeCal<FeedResult>('ics_feed_fetch', {
    url,
    knownEtag: null,
    knownLastModified: null,
    start,
    end
  });
  if (result.components.length === 0) {
    throw { code: 'invalid', message: 'Ce flux ne contient ni événements ni tâches' } satisfies CalErr;
  }
  const accountId = id ?? `feed-${Date.now().toString(36)}${Math.floor(Math.random() * 1e4).toString(36)}`;
  const previous = cal.accounts.find((a) => a.id === accountId);
  const account: Account = {
    id: accountId,
    url,
    username: '',
    label: result.name?.trim() || feedLabel(url),
    kind: 'ics',
    calendars: [
      {
        url,
        name: result.name?.trim() || feedLabel(url),
        color: null,
        components: result.components,
        writable: false,
        enabled: true
      }
    ],
    syncedAt: new Date().toISOString(),
    error: null
  };
  if (previous) Object.assign(previous, account);
  else cal.accounts.push(account);
  const key = cacheKey(accountId, url);
  delete cal.cache[key];
  cal.cache[key] = Object.assign({ items: result.items, etag: result.etag, lastModified: result.lastModified, ctag: result.etag }, { window: start });
  void saveCalendars();
  return account;
}

/** Retire le compte : mot de passe et copie locale effacés, rien n'est touché sur le serveur. */
export async function removeAccount(id: string): Promise<void> {
  // Les abonnements ICS n'ont aucun mot de passe rangé.
  if (cal.accounts.find((a) => a.id === id)?.kind !== 'ics') {
    try {
      await invokeCal('caldav_forget_account', { accountId: id });
    } catch (e) {
      if (toCalErr(e).code !== 'browser') notify(`Mot de passe non effacé : ${errorMessage(e)}`);
    }
  }
  cal.accounts = cal.accounts.filter((a) => a.id !== id);
  for (const key of Object.keys(cal.cache)) if (key.startsWith(`${id}|`)) delete cal.cache[key];
  void saveCalendars();
}

export function setCalendarEnabled(accountId: string, url: string, enabled: boolean): void {
  const account = cal.accounts.find((a) => a.id === accountId);
  const calendar = account?.calendars.find((c) => c.url === url);
  if (!account || !calendar) return;
  calendar.enabled = enabled;
  void saveCalendars();
  if (enabled && !cal.cache[cacheKey(accountId, url)]) void syncCalendar(account, calendar, true).then(() => saveCalendars());
}

export function setLocalVisible(visible: boolean): void {
  cal.localVisible = visible;
  void saveCalendars();
}

// ---------- Lecture ----------

interface SyncResult {
  ctag: string | null;
  changed: boolean;
  items: RemoteItem[];
}

interface FeedResult {
  changed: boolean;
  name: string | null;
  etag: string | null;
  lastModified: string | null;
  components: string[];
  items: RemoteItem[];
}

interface CacheWindow {
  window?: string;
}

async function syncCalendar(account: Account, calendar: RemoteCalendar, force: boolean): Promise<void> {
  const key = cacheKey(account.id, calendar.url);
  const cached = cal.cache[key] as (typeof cal.cache)[string] & CacheWindow | undefined;
  const { start, end } = syncWindow();
  // La fenêtre avance chaque mois : on recharge alors même si le calendrier n'a pas changé.
  const fresh = force || cached?.window !== start;
  if (account.kind === 'ics') {
    const known = fresh ? null : cached;
    const result = await invokeCal<FeedResult>('ics_feed_fetch', {
      url: calendar.url,
      knownEtag: known?.etag ?? null,
      knownLastModified: known?.lastModified ?? null,
      start,
      end
    });
    if (result.changed || !cached) {
      cal.cache[key] = Object.assign(
        { items: result.items, etag: result.etag, lastModified: result.lastModified, ctag: result.etag },
        { window: start }
      );
    }
    return;
  }
  const known = !fresh ? cached?.ctag ?? null : null;
  const result = await invokeCal<SyncResult>('caldav_sync', {
    accountId: account.id,
    username: account.username,
    calendarUrl: calendar.url,
    components: calendar.components,
    knownCtag: known,
    start,
    end
  });
  if (result.changed || !cached) {
    cal.cache[key] = Object.assign({ ctag: result.ctag, items: result.items }, { window: start });
  }
}

async function syncAccount(account: Account, force = false): Promise<void> {
  try {
    for (const calendar of account.calendars) {
      if (calendar.enabled) await syncCalendar(account, calendar, force);
    }
    account.syncedAt = new Date().toISOString();
    account.error = null;
  } catch (e) {
    account.error = toCalErr(e);
  }
  void saveCalendars();
}

let running: Promise<void> | null = null;

/** Synchronise tous les comptes : au lancement, toutes les 15 minutes et via « Actualiser ». */
export function syncAll(force = false): Promise<void> {
  if (running) return running;
  syncState.running = true;
  running = (async () => {
    for (const account of cal.accounts) await syncAccount(account, force);
  })().finally(() => {
    running = null;
    syncState.running = false;
  });
  return running;
}

let autoStarted = false;

export function startAutoSync(): void {
  if (autoStarted || !isTauri()) return;
  autoStarted = true;
  void syncAll();
  window.setInterval(() => void syncAll(), SYNC_EVERY_MS);
  window.addEventListener('online', () => void syncAll());
}

// ---------- Écriture ----------

export interface ItemInput {
  kind: 'event' | 'task';
  title: string;
  description: string | null;
  location: string | null;
  allDay: boolean;
  start: string | null;
  end: string | null;
  due: string | null;
  priority: Priorite | null;
  status: TaskStatus | null;
  category: string;
}

interface SavedItem {
  href: string;
  etag: string;
  items: RemoteItem[];
}

/** Date envoyée à Rust ; la valeur du serveur est renvoyée telle quelle si l'utilisateur n'y a pas touché. */
function dateOut(d: Date | null, allDay: boolean, raw: string | null): string | null {
  if (!d) return null;
  if (raw && (raw.length === 10) === allDay && apiDate(raw).getTime() === d.getTime()) return raw;
  return allDay ? dayKey(d) : d.toISOString();
}

export function eventInput(e: Omit<Event, 'id'>): ItemInput {
  const raw = e.remote?.raw;
  const allDay = !!e.allDay;
  return {
    kind: 'event',
    title: e.title,
    description: e.description ?? null,
    location: e.location ?? null,
    allDay,
    start: dateOut(e.startDate, allDay, raw?.start ?? null),
    end: dateOut(e.endDate, allDay, raw?.end ?? null),
    due: null,
    priority: e.priority ?? raw?.priority ?? null,
    status: null,
    // Type inchangé : même catégorie, Rust ne réécrit pas CATEGORIES.
    category: categoryOfEvent(e.type)
  };
}

export function taskInput(t: Omit<Task, 'id'>): ItemInput {
  const raw = t.remote?.raw;
  // Priorité absente sur le serveur et non modifiée : on n'écrit rien.
  const priority = raw && raw.priority === null && t.priority === 'basse' ? null : t.priority;
  // Échéance « date seule » sur le serveur : on la garde ainsi tant qu'aucune heure n'est choisie.
  const dateOnly = !!raw?.due && raw.due.length === 10 && !!t.dueDate && t.dueDate.getHours() === 0 && t.dueDate.getMinutes() === 0;
  return {
    kind: 'task',
    title: t.title,
    description: t.description ?? null,
    location: null,
    allDay: dateOnly,
    start: null,
    end: null,
    due: dateOut(t.dueDate, dateOnly, raw?.due ?? null),
    priority,
    status: t.status,
    category: categoryOfTask(t.type)
  };
}

function findAccount(accountId: string): Account {
  const account = cal.accounts.find((a) => a.id === accountId);
  if (!account) throw { code: 'not_found', message: 'Compte CalDAV introuvable' } satisfies CalErr;
  return account;
}

async function resyncAfterConflict(account: Account, calendarUrl: string): Promise<void> {
  const calendar = account.calendars.find((c) => c.url === calendarUrl);
  try {
    if (calendar) await syncCalendar(account, calendar, true);
  } catch {
    // Le message de conflit reste le plus utile ; la prochaine synchronisation réessaiera.
  }
  void saveCalendars();
  notify('Modifié ailleurs entre-temps : la version du serveur est conservée');
}

/** Crée (sans `existing`) ou modifie une entrée distante. Lève une CalErr ; en cas de conflit,
 *  la version du serveur est déjà rechargée et un message affiché. */
export async function saveRemote(
  target: { accountId: string; calendarUrl: string },
  existing: RemoteRef | null,
  input: ItemInput
): Promise<void> {
  const account = findAccount(target.accountId);
  const { start, end } = syncWindow();
  try {
    const saved = await invokeCal<SavedItem>('caldav_save_item', {
      accountId: account.id,
      username: account.username,
      calendarUrl: target.calendarUrl,
      href: existing?.href ?? null,
      etag: existing?.etag ?? null,
      item: input,
      start,
      end
    });
    const key = cacheKey(account.id, target.calendarUrl);
    const entry = cal.cache[key] ?? { ctag: null, items: [] };
    entry.items = entry.items.filter((i) => i.href !== saved.href && i.href !== existing?.href).concat(saved.items);
    cal.cache[key] = entry;
    void saveCalendars();
  } catch (e) {
    const err = toCalErr(e);
    if (err.code === 'conflict') await resyncAfterConflict(account, target.calendarUrl);
    throw err;
  }
}

export async function deleteRemote(ref: RemoteRef): Promise<void> {
  const account = findAccount(ref.accountId);
  try {
    await invokeCal('caldav_delete_item', {
      accountId: account.id,
      username: account.username,
      calendarUrl: ref.calendarUrl,
      href: ref.href,
      etag: ref.etag
    });
    const entry = cal.cache[cacheKey(account.id, ref.calendarUrl)];
    if (entry) entry.items = entry.items.filter((i) => i.href !== ref.href);
    void saveCalendars();
  } catch (e) {
    const err = toCalErr(e);
    if (err.code === 'conflict') await resyncAfterConflict(account, ref.calendarUrl);
    throw err;
  }
}

/** Coche ou décoche une tâche distante ; l'erreur éventuelle s'affiche en toast. */
export async function toggleRemoteTask(task: Task): Promise<void> {
  if (!task.remote) return;
  if (!task.remote.editable) {
    notify(task.remote.recurring ? 'Tâche répétée : à modifier depuis le serveur' : 'Calendrier en lecture seule');
    return;
  }
  const status: TaskStatus = task.status === 'termine' ? 'en-cours' : 'termine';
  try {
    await saveRemote(task.remote, task.remote, taskInput({ ...task, status }));
  } catch (e) {
    if (toCalErr(e).code !== 'conflict') notify(errorMessage(e));
  }
}
