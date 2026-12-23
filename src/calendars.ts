// Comptes CalDAV et copie locale des calendriers (phase 3).
//
// Ce module ne fait aucune requête : il lit et écrit le localStorage et convertit les entrées
// reçues de Rust en événements et tâches. Les widgets l'utilisent pour afficher les calendriers
// distants hors ligne ; seule la fenêtre principale synchronise (voir caldav.ts).
// Le mot de passe n'est jamais ici : il vit dans le Gestionnaire d'identification Windows.

import { computed, reactive } from 'vue';
import type { Event, EventType, Priorite, RemoteCategory, RemoteRef, Task, TaskStatus, TaskType } from './types';
import { broadcast } from './platform';

export const CAL_KEYS = {
  accounts: 'rustycalendar_caldav_accounts',
  cache: 'rustycalendar_caldav_cache',
  localVisible: 'rustycalendar_local_visible'
} as const;

/** Entrée telle que Rust la renvoie (src-tauri/src/caldav/ical.rs, RemoteItem). */
export interface RemoteItem {
  kind: 'event' | 'task';
  uid: string;
  href: string;
  etag: string;
  occurrence: string;
  recurring: boolean;
  title: string;
  description: string | null;
  location: string | null;
  allDay: boolean;
  start: string | null;
  end: string | null;
  due: string | null;
  priority: Priorite | null;
  status: TaskStatus | null;
  category: RemoteCategory;
}

/** Calendrier trouvé sur le serveur (Rust : CalendarInfo). */
export interface CalendarInfo {
  url: string;
  name: string;
  color: string | null;
  components: string[];
  writable: boolean;
  ctag: string | null;
}

export interface RemoteCalendar {
  url: string;
  name: string;
  color: string | null;
  components: string[];
  writable: boolean;
  enabled: boolean;
}

export type AccountKind = 'caldav' | 'ics';

export interface Account {
  id: string;
  url: string;
  username: string;
  label: string;
  /** 'ics' : abonnement public (flux .ics), sans mot de passe ; absent = CalDAV. */
  kind?: AccountKind;
  calendars: RemoteCalendar[];
  syncedAt: string | null;
  error: { code: string; message: string } | null;
}

interface CacheEntry {
  ctag: string | null;
  items: RemoteItem[];
  /** Pour les abonnements ICS : conditionne la prochaine requête. */
  etag?: string | null;
  lastModified?: string | null;
}

export const cal = reactive({
  localVisible: true,
  accounts: [] as Account[],
  cache: {} as Record<string, CacheEntry>
});

export const cacheKey = (accountId: string, calendarUrl: string): string => `${accountId}|${calendarUrl}`;

// ---------- Lecture et écriture du stockage ----------

function readJson<T>(key: string, fallback: T): T {
  const raw = localStorage.getItem(key);
  if (raw === null) return fallback;
  try {
    return JSON.parse(raw) as T;
  } catch {
    console.error(`Lecture impossible de ${key}, valeur ignorée`);
    return fallback;
  }
}

export function loadCalendars(): void {
  cal.localVisible = localStorage.getItem(CAL_KEYS.localVisible) !== '0';
  const accounts = readJson<Account[]>(CAL_KEYS.accounts, []);
  cal.accounts = Array.isArray(accounts) ? accounts.filter((a) => a && a.id && Array.isArray(a.calendars)) : [];
  const cache = readJson<Record<string, CacheEntry>>(CAL_KEYS.cache, {});
  cal.cache = cache && typeof cache === 'object' ? cache : {};
  installColors();
}

export function saveCalendars(notify = true): void {
  localStorage.setItem(CAL_KEYS.localVisible, cal.localVisible ? '1' : '0');
  localStorage.setItem(CAL_KEYS.accounts, JSON.stringify(cal.accounts));
  try {
    localStorage.setItem(CAL_KEYS.cache, JSON.stringify(cal.cache));
  } catch (e) {
    // Stockage plein : la copie hors ligne est perdue, les données restent sur le serveur.
    console.error('Copie locale des calendriers trop volumineuse', e);
    localStorage.removeItem(CAL_KEYS.cache);
  }
  installColors();
  if (notify) void broadcast('data-changed');
}

// ---------- Couleurs des calendriers ----------

/** Code court et stable pour un calendrier, utilisé comme nom de classe CSS. */
export function calendarCode(accountId: string, calendarUrl: string): string {
  let h = 5381;
  for (const ch of cacheKey(accountId, calendarUrl)) h = ((h * 33) ^ ch.charCodeAt(0)) >>> 0;
  return h.toString(36);
}

const HEX = /^#[0-9A-Fa-f]{6}$/;

/** Une règle .c-<code> { --cal: #RRGGBB } par calendrier coloré (app.css : .t-cal). */
function installColors(): void {
  let style = document.getElementById('rc-calendar-colors') as HTMLStyleElement | null;
  if (!style) {
    style = document.createElement('style');
    style.id = 'rc-calendar-colors';
    document.head.appendChild(style);
  }
  style.textContent = cal.accounts
    .flatMap((a) =>
      a.calendars.filter((c) => c.color && HEX.test(c.color)).map((c) => `.c-${calendarCode(a.id, c.url)}{--cal:${c.color}}`)
    )
    .join('\n');
}

// ---------- Conversion vers le modèle de l'app ----------

const EVENT_TYPE: Record<RemoteCategory, EventType> = { work: 'professionnel', personal: 'personnel', health: 'santé', other: 'autre' };
const TASK_TYPE: Record<RemoteCategory, TaskType> = { work: 'travail', personal: 'personnel', health: 'sante', other: 'autre' };

export function categoryOfEvent(t: EventType): RemoteCategory {
  return (Object.keys(EVENT_TYPE) as RemoteCategory[]).find((k) => EVENT_TYPE[k] === t) ?? 'other';
}
export function categoryOfTask(t: TaskType): RemoteCategory {
  return (Object.keys(TASK_TYPE) as RemoteCategory[]).find((k) => TASK_TYPE[k] === t) ?? 'other';
}

/** « 2026-12-20 » : minuit local ; sinon date RFC 3339. */
export function apiDate(value: string): Date {
  if (/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    const [y, m, d] = value.split('-').map(Number);
    return new Date(y, m - 1, d);
  }
  return new Date(value);
}

export function remoteId(accountId: string, calendarUrl: string, item: Pick<RemoteItem, 'uid' | 'href' | 'occurrence'>): string {
  return `cd:${calendarCode(accountId, calendarUrl)}:${item.uid || item.href}:${item.occurrence}`;
}

function refOf(a: Account, c: RemoteCalendar, item: RemoteItem): RemoteRef {
  return {
    accountId: a.id,
    calendarUrl: c.url,
    calendarName: c.name,
    href: item.href,
    etag: item.etag,
    uid: item.uid,
    occurrence: item.occurrence,
    recurring: item.recurring,
    editable: c.writable && !item.recurring,
    raw: {
      start: item.start,
      end: item.end,
      due: item.due,
      priority: item.priority,
      category: item.category
    }
  };
}

function visibleCalendars(): { a: Account; c: RemoteCalendar; items: RemoteItem[] }[] {
  const out = [];
  for (const a of cal.accounts) {
    for (const c of a.calendars) {
      if (!c.enabled) continue;
      out.push({ a, c, items: cal.cache[cacheKey(a.id, c.url)]?.items ?? [] });
    }
  }
  return out;
}

export const remoteEvents = computed<Event[]>(() =>
  visibleCalendars().flatMap(({ a, c, items }) =>
    items
      .filter((i) => i.kind === 'event' && i.start)
      .map((i) => {
        const start = apiDate(i.start as string);
        const end = i.end ? apiDate(i.end) : start;
        return {
          id: remoteId(a.id, c.url, i),
          title: i.title,
          description: i.description ?? undefined,
          startDate: start,
          endDate: end < start ? start : end,
          location: i.location ?? undefined,
          priority: i.priority ?? undefined,
          type: EVENT_TYPE[i.category] ?? 'autre',
          allDay: i.allDay,
          remote: refOf(a, c, i)
        } satisfies Event;
      })
  )
);

export const remoteTasks = computed<Task[]>(() =>
  visibleCalendars().flatMap(({ a, c, items }) =>
    items
      .filter((i) => i.kind === 'task')
      .map(
        (i) =>
          ({
            id: remoteId(a.id, c.url, i),
            title: i.title,
            description: i.description ?? undefined,
            dueDate: i.due ? apiDate(i.due) : null,
            // Sans priorité sur le serveur : affichée comme basse, sans être écrite tant qu'on n'y touche pas.
            priority: i.priority ?? 'basse',
            status: i.status ?? 'en-cours',
            type: TASK_TYPE[i.category] ?? 'autre',
            remote: refOf(a, c, i)
          }) satisfies Task
      )
  )
);

/** Calendriers où l'on peut créer une entrée du type demandé. */
export function writableCalendars(kind: 'event' | 'task'): { account: Account; calendar: RemoteCalendar }[] {
  const comp = kind === 'event' ? 'VEVENT' : 'VTODO';
  return cal.accounts.flatMap((account) =>
    account.calendars.filter((c) => c.enabled && c.writable && c.components.includes(comp)).map((calendar) => ({ account, calendar }))
  );
}

export function calendarColor(accountId: string, calendarUrl: string): string | null {
  const a = cal.accounts.find((x) => x.id === accountId);
  return a?.calendars.find((c) => c.url === calendarUrl)?.color ?? null;
}
