// Libellés et couleurs des types, priorités et statuts

import type { ColorKey, Event, EventType, Priorite, RemoteRef, Task, TaskStatus, TaskType } from './types';
import { calendarCode, calendarColor } from './calendars';
import { fmtTime, MONTHS_SHORT, sameDay } from './dates';

const EVENT_COLOR: Record<EventType, ColorKey> = { professionnel: 'pro', personnel: 'perso', santé: 'sante', autre: 'autre' };
const TASK_COLOR: Record<TaskType, ColorKey> = { travail: 'pro', personnel: 'perso', sante: 'sante', autre: 'autre' };

/** Une entrée distante prend la couleur de son calendrier ; sans couleur, celle de son type. */
function calendarTone(r?: RemoteRef): ColorKey | null {
  if (!r || !calendarColor(r.accountId, r.calendarUrl)) return null;
  return `cal c-${calendarCode(r.accountId, r.calendarUrl)}`;
}

export const colorOfEvent = (e: Event): ColorKey => calendarTone(e.remote) ?? EVENT_COLOR[e.type];
export const colorOfTask = (t: Task): ColorKey => calendarTone(t.remote) ?? TASK_COLOR[t.type];

/** « 9:00 à 10:30 », « 22:00 à 21 déc. 2:00 » sur deux jours, ou « Toute la journée ». */
export function timeRange(e: Event): string {
  if (e.allDay) return 'Toute la journée';
  const end = sameDay(e.startDate, e.endDate)
    ? fmtTime(e.endDate)
    : `${e.endDate.getDate()} ${MONTHS_SHORT[e.endDate.getMonth()]} ${fmtTime(e.endDate)}`;
  return `${fmtTime(e.startDate)} à ${end}`;
}

export const EVENT_TYPE_LABEL: Record<EventType, string> = {
  professionnel: 'Professionnel',
  personnel: 'Personnel',
  santé: 'Santé',
  autre: 'Autre'
};

export const TASK_TYPE_LABEL: Record<TaskType, string> = {
  travail: 'Travail',
  personnel: 'Personnel',
  sante: 'Santé',
  autre: 'Autre'
};

export const PRIORITY_LABEL: Record<Priorite, string> = { basse: 'Basse', moyenne: 'Moyenne', haute: 'Haute' };

export const STATUS_LABEL: Record<TaskStatus, string> = { 'en-cours': 'En cours', termine: 'Terminé', reporte: 'Reporté' };
