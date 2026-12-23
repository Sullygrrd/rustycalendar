// Stockage des événements et des tâches (localStorage), partagé par l'app et les widgets.
//
// Corrige les bugs B3 à B10 de l'ancienne couche (mock-data.ts) :
// - un seul tableau complet en mémoire, toujours sauvegardé en entier (B3) ;
// - données de démonstration réellement écrites au premier lancement (B4) ;
// - dates relues comme des objets Date (B5) ;
// - valeurs normalisées sur types.ts : priorité, statut, type de tâche (B9) ;
// - la coche d'une tâche change son statut et se sauvegarde (B10).

import { reactive } from 'vue';
import type { Event, EventType, Priorite, Task, TaskStatus, TaskType } from './types';
import { generateMockEvents, generateMockTasks } from './mock-data';
import { addDays, dayKey, startOfDay } from './dates';
import { broadcast, onEvent } from './platform';
import { readJson, writeJson } from './vault';
import { CAL_KEYS, cal, loadCalendars, remoteEvents, remoteTasks } from './calendars';
import { toggleRemoteTask } from './caldav';

const KEYS = {
  events: 'rustycalendar_events',
  tasks: 'rustycalendar_tasks',
  date: 'rustycalendar_date'
} as const;

/** Entrées locales (localStorage). Les entrées CalDAV vivent à part (calendars.ts) et ne sont jamais
 *  écrites dans rustycalendar_events ni rustycalendar_tasks. */
export const store = reactive({
  events: [] as Event[],
  tasks: [] as Task[]
});

// ---------- Normalisation des données relues ----------

function toDate(value: unknown): Date | null {
  const d = new Date(value as string);
  return Number.isNaN(d.getTime()) ? null : d;
}

function normPriority(value: unknown, fallback: Priorite = 'moyenne'): Priorite {
  const v = String(value ?? '').toLowerCase();
  return v === 'basse' || v === 'moyenne' || v === 'haute' ? v : fallback;
}

function normStatus(value: unknown): TaskStatus {
  const v = String(value ?? '').toLowerCase();
  if (v.startsWith('termin')) return 'termine';
  if (v.startsWith('report')) return 'reporte';
  return 'en-cours';
}

function normTaskType(value: unknown): TaskType {
  const v = String(value ?? '').toLowerCase();
  if (v === 'travail' || v === 'personnel' || v === 'autre') return v;
  if (v === 'sante' || v === 'santé') return 'sante';
  return 'autre';
}

function normEventType(value: unknown): EventType {
  const v = String(value ?? '').toLowerCase();
  if (v === 'personnel' || v === 'professionnel' || v === 'autre') return v;
  if (v === 'sante' || v === 'santé') return 'santé';
  return 'autre';
}

const text = (value: unknown): string | undefined => {
  const s = typeof value === 'string' ? value.trim() : '';
  return s ? s : undefined;
};

function parseEvents(raw: unknown): Event[] {
  if (!Array.isArray(raw)) return [];
  const out: Event[] = [];
  for (const r of raw as Record<string, unknown>[]) {
    const start = toDate(r.startDate);
    if (!start) continue;
    const end = toDate(r.endDate) ?? start;
    out.push({
      id: String(r.id ?? newId('evt')),
      title: String(r.title ?? ''),
      description: text(r.description),
      startDate: start,
      endDate: end < start ? start : end,
      location: text(r.location),
      priority: normPriority(r.priority),
      type: normEventType(r.type),
      allDay: r.allDay === true ? true : undefined
    });
  }
  return out;
}

function parseTasks(raw: unknown): Task[] {
  if (!Array.isArray(raw)) return [];
  const out: Task[] = [];
  for (const r of raw as Record<string, unknown>[]) {
    const due = toDate(r.dueDate);
    // Les tâches sans échéance valide sont conservées avec dueDate null (elles restent visibles,
    // par exemple dans le widget Tâches et le groupe « Sans échéance » de l'app).
    out.push({
      id: String(r.id ?? newId('tsk')),
      title: String(r.title ?? ''),
      description: text(r.description),
      dueDate: due,
      priority: normPriority(r.priority),
      status: normStatus(r.status),
      type: normTaskType(r.type)
    });
  }
  return out;
}

// ---------- Chargement et sauvegarde ----------

/** Relit tout le stockage (chiffré si le coffre Windows est disponible). Au tout premier
 *  lancement, écrit les données de démonstration. */
export async function loadAll(): Promise<void> {
  const calP = loadCalendars();
  const rawEvents = await readJson<unknown>(KEYS.events, 'events', null);
  const rawTasks = await readJson<unknown>(KEYS.tasks, 'tasks', null);
  await calP;
  if (rawEvents === null && rawTasks === null) {
    store.events = generateMockEvents();
    store.tasks = generateMockTasks();
    persist(false);
    return;
  }
  store.events = parseEvents(rawEvents);
  store.tasks = parseTasks(rawTasks);
}

/** Sauvegarde les événements et tâches (chiffrés), puis notifie les autres fenêtres. */
export function persist(notify = true): void {
  void (async () => {
    try {
      await writeJson(KEYS.events, store.events, 'events');
      await writeJson(KEYS.tasks, store.tasks, 'tasks');
      localStorage.setItem(KEYS.date, new Date().toISOString());
      if (notify) await broadcast('data-changed');
    } catch (e) {
      console.error('Écriture du stockage locale impossible', e);
    }
  })();
}

let syncStarted = false;

/** Recharge les données quand une autre fenêtre (app ou widget) les modifie. */
export function startSync(): void {
  if (syncStarted) return;
  syncStarted = true;
  const watched: string[] = [KEYS.events, KEYS.tasks, ...Object.values(CAL_KEYS)];
  window.addEventListener('storage', (e) => {
    if (e.key && watched.includes(e.key)) void loadAll();
  });
  void onEvent('data-changed', () => void loadAll());
}

// ---------- Lecture ----------

/** Entrées locales (si « Sur cet appareil » est coché) et entrées des calendriers distants cochés. */
export function allEvents(): Event[] {
  return cal.localVisible ? [...store.events, ...remoteEvents.value] : remoteEvents.value;
}

export function allTasks(): Task[] {
  return cal.localVisible ? [...store.tasks, ...remoteTasks.value] : remoteTasks.value;
}

export const findEvent = (id: string): Event | undefined => allEvents().find((e) => e.id === id);
export const findTask = (id: string): Task | undefined => allTasks().find((t) => t.id === id);

/** Événements du jour : journées entières d'abord (sur chaque jour couvert), puis par heure de début. */
export function eventsOn(day: Date): Event[] {
  const key = dayKey(day);
  const from = startOfDay(day);
  const to = addDays(day, 1);
  return allEvents()
    .filter((e) => (e.allDay ? e.startDate < to && e.endDate > from : dayKey(e.startDate) === key))
    .sort((a, b) => Number(!a.allDay) - Number(!b.allDay) || a.startDate.getTime() - b.startDate.getTime());
}

const PRIO_RANK: Record<Priorite, number> = { haute: 3, moyenne: 2, basse: 1 };

/** Tâches du jour : non terminées d'abord, puis par priorité décroissante. */
export function tasksOn(day: Date): Task[] {
  const key = dayKey(day);
  return allTasks()
    .filter((t) => t.dueDate !== null && dayKey(t.dueDate) === key)
    .sort(
      (a, b) =>
        Number(a.status === 'termine') - Number(b.status === 'termine') ||
        PRIO_RANK[b.priority] - PRIO_RANK[a.priority] ||
        (a.dueDate?.getTime() ?? 0) - (b.dueDate?.getTime() ?? 0)
    );
}

/** Tâches CalDAV sans échéance et pas encore terminées (groupe « Sans échéance », Q11). */
export function undatedTasks(): Task[] {
  return allTasks()
    .filter((t) => t.dueDate === null && t.status !== 'termine')
    .sort((a, b) => PRIO_RANK[b.priority] - PRIO_RANK[a.priority] || a.title.localeCompare(b.title, 'fr'));
}

/** Tâches à venir : d'aujourd'hui en avant (échéance datée, terminées en dernier), puis les tâches sans échéance.
 *  `type` restreint la liste à une catégorie de tâche (widget Tâches par catégorie). */
export function upcomingTasks(type?: TaskType): Task[] {
  const today = startOfDay(new Date());
  const dated = allTasks()
    .filter((t) => (!type || t.type === type) && t.dueDate !== null && t.dueDate.getTime() >= today.getTime())
    .sort(
      (a, b) =>
        Number(a.status === 'termine') - Number(b.status === 'termine') ||
        (a.dueDate?.getTime() ?? 0) - (b.dueDate?.getTime() ?? 0) ||
        PRIO_RANK[b.priority] - PRIO_RANK[a.priority]
    );
  const undated = allTasks()
    .filter((t) => (!type || t.type === type) && t.dueDate === null && t.status !== 'termine')
    .sort((a, b) => PRIO_RANK[b.priority] - PRIO_RANK[a.priority] || a.title.localeCompare(b.title, 'fr'));
  return [...dated, ...undated];
}

/** Événements à venir, triés par début : alimentent la vue Rappels de l'app. */
export function upcomingEvents(): Event[] {
  const now = new Date();
  return allEvents()
    .filter((e) => e.endDate > now)
    .sort((a, b) => a.startDate.getTime() - b.startDate.getTime());
}

export const priorityMarks = (p: Priorite): string => '!'.repeat(PRIO_RANK[p]);

// ---------- Écriture ----------

function newId(prefix: string): string {
  return `${prefix}-${Date.now()}-${Math.floor(Math.random() * 1000)}`;
}

export function addEvent(input: Omit<Event, 'id'>): Event {
  const event: Event = { ...input, id: newId('evt') };
  store.events.push(event);
  persist();
  return event;
}

export function addTask(input: Omit<Task, 'id'>): Task {
  const task: Task = { ...input, id: newId('tsk') };
  store.tasks.push(task);
  persist();
  return task;
}

export function updateEvent(id: string, updates: Partial<Event>): void {
  const event = store.events.find((e) => e.id === id);
  if (!event) return console.warn(`Événement "${id}" non trouvé pour mise à jour`);
  Object.assign(event, updates);
  persist();
}

export function updateTask(id: string, updates: Partial<Task>): void {
  const task = store.tasks.find((t) => t.id === id);
  if (!task) return console.warn(`Tâche "${id}" non trouvée pour mise à jour`);
  Object.assign(task, updates);
  persist();
}

export function deleteEvent(id: string): void {
  store.events = store.events.filter((e) => e.id !== id);
  persist();
}

export function deleteTask(id: string): void {
  store.tasks = store.tasks.filter((t) => t.id !== id);
  persist();
}

/** Coche ou décoche une tâche, locale ou distante (écrite tout de suite sur le serveur). */
export function toggleTask(id: string): void {
  const task = findTask(id);
  if (!task) return;
  if (task.remote) {
    void toggleRemoteTask(task);
    return;
  }
  updateTask(id, { status: task.status === 'termine' ? 'en-cours' : 'termine' });
}
