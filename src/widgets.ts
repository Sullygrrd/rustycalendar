// Widgets de bureau (phase 2) : liste, positions, ouverture des fenêtres, démarrage avec Windows

import { reactive } from 'vue';
import { availableMonitors, currentMonitor, getAllWindows, getCurrentWindow } from '@tauri-apps/api/window';
import { PhysicalPosition, PhysicalSize } from '@tauri-apps/api/dpi';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { call, isTauri } from './platform';
import { snapRect, type Rect } from './snap';


export type WidgetKind = 'today-s' | 'today-m' | 'month' | 'tasks' | 'events';

export interface WidgetEntry {
  id: string;
  kind: WidgetKind;
  /** Position en pixels logiques (coin haut gauche). */
  x: number;
  y: number;
  /** Taille en pixels logiques, quand l'utilisateur l'a changée (phase 4). */
  w?: number;
  h?: number;
}

export const WIDGET_SIZES: Record<WidgetKind, [number, number]> = {
  'today-s': [170, 170],
  'today-m': [360, 170],
  month: [360, 380],
  tasks: [360, 170],
  events: [360, 190]
};

export const WIDGET_KINDS = Object.keys(WIDGET_SIZES) as WidgetKind[];

/** Petit et Moyen sont deux tailles du même widget Aujourd'hui. */
export type WidgetFamily = 'today' | 'month' | 'tasks' | 'events';
export const familyOf = (kind: WidgetKind): WidgetFamily => (kind === 'today-s' || kind === 'today-m' ? 'today' : kind);

/** Bornes d'étirement, en pixels logiques (mêmes valeurs que widget_limits dans lib.rs). */
export const WIDGET_LIMITS: Record<WidgetFamily, { min: [number, number]; max: [number, number] }> = {
  today: { min: [150, 150], max: [520, 520] },
  month: { min: [300, 330], max: [600, 640] },
  tasks: { min: [220, 150], max: [520, 640] },
  events: { min: [220, 120], max: [520, 640] }
};

/** Tailles toutes faites du menu clic droit. */
export const WIDGET_PRESETS: Record<WidgetFamily, { label: string; size: [number, number] }[]> = {
  today: [
    { label: 'Petit', size: [170, 170] },
    { label: 'Moyen', size: [360, 170] },
    { label: 'Grand', size: [360, 360] }
  ],
  month: [
    { label: 'Petit', size: [300, 330] },
    { label: 'Moyen', size: [360, 380] },
    { label: 'Grand', size: [480, 520] }
  ],
  tasks: [
    { label: 'Petit', size: [220, 170] },
    { label: 'Moyen', size: [360, 170] },
    { label: 'Grand', size: [360, 380] }
  ],
  events: [
    { label: 'Petit', size: [240, 150] },
    { label: 'Moyen', size: [360, 190] },
    { label: 'Grand', size: [360, 320] }
  ]
};

const KEY = 'rustycalendar_widgets';
const AUTOSTART_KEY = 'rustycalendar_autostart';
const OPTS_KEY = 'rustycalendar_widget_opts';
const LABEL_PREFIX = 'widget-';

function readList(): WidgetEntry[] {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(raw)
      ? raw.filter((w): w is WidgetEntry => w && typeof w.id === 'string' && WIDGET_KINDS.includes(w.kind))
      : [];
  } catch {
    return [];
  }
}

export const widgets = reactive({ list: readList() });

function saveList(): void {
  localStorage.setItem(KEY, JSON.stringify(widgets.list));
}

window.addEventListener('storage', (e) => {
  if (e.key === KEY) widgets.list = readList();
});

// ---------- Options des widgets (phase 5) ----------

/** Options des widgets, mémorisées par widget dans le navigateur de la fenêtre concernée. */
export interface MonthOpts {
  /** Liste CalDAV (ou « local ») affichée par le widget Tâches (null : toutes). */
  taskCategory: string | null;
  /**
   * Widget Mois : false = grille du mois en cours ; true = 5 semaines glissantes
   * toujours centrées sur la semaine en cours (peut déborder sur les mois voisins).
   */
  slideToWeek: boolean;
  /**
   * Échelle de la taille du texte (1 = normale). Multiplicateur appliqué aux polices
   * du widget via la variable CSS `--fs` ; borné à [0.8 ; 1.4] par l'interface.
   */
  fontScale: number;
}

const MONTH_OPTS_DEFAULT: MonthOpts = { taskCategory: null, slideToWeek: false, fontScale: 1 };

function readOpts(): Record<string, MonthOpts> {
  try {
    const raw = JSON.parse(localStorage.getItem(OPTS_KEY) ?? '{}');
    return raw && typeof raw === 'object' ? raw : {};
  } catch {
    return {};
  }
}

export const monthOpts = reactive<Record<string, MonthOpts>>(readOpts());

window.addEventListener('storage', (e) => {
  if (e.key === OPTS_KEY) Object.assign(monthOpts, readOpts());
});

export function getMonthOpts(id: string | null): MonthOpts {
  if (!id) return { ...MONTH_OPTS_DEFAULT };
  return monthOpts[id] ?? { ...MONTH_OPTS_DEFAULT };
}

export function setMonthOpt(id: string | null, key: keyof MonthOpts, value: boolean): void {
  if (!id) return;
  monthOpts[id] = { ...getMonthOpts(id), [key]: value };
  localStorage.setItem(OPTS_KEY, JSON.stringify(monthOpts));
}

// ---------- Liste d'événements partagée entre les widgets ----------

/**
 * Liste CalDAV (ou « local ») affichée par les widgets Événements à venir ET Mois
 * (null : toutes). Partagée entre les fenêtres via la clé dédiée + événement storage.
 */
const EVENT_CAT_KEY = 'rustycalendar_widget_event_cat';

function readEventCat(): string | null {
  try {
    const raw = JSON.parse(localStorage.getItem(EVENT_CAT_KEY) ?? 'null');
    return typeof raw === 'string' ? raw : null;
  } catch {
    return null;
  }
}

export const eventCat = reactive<{ value: string | null }>({ value: readEventCat() });

window.addEventListener('storage', (e) => {
  if (e.key === EVENT_CAT_KEY) eventCat.value = readEventCat();
});

/** Mémorise la liste choisie dans le menu déroulant du widget Événements (partagée avec le widget Mois). */
export function setEventCategory(category: string | null): void {
  eventCat.value = category;
  localStorage.setItem(EVENT_CAT_KEY, JSON.stringify(category));
}

/** Widget Tâches : mémorise la liste choisie dans son menu déroulant. */
export function setTaskCategory(id: string | null, category: string | null): void {
  if (!id) return;
  monthOpts[id] = { ...getMonthOpts(id), taskCategory: category };
  localStorage.setItem(OPTS_KEY, JSON.stringify(monthOpts));
}

/** Échelle de la taille du texte d'un widget (bornée à [0.8 ; 1.4]). */
export function setFontScale(id: string | null, scale: number): void {
  if (!id) return;
  const clamped = Math.min(1.4, Math.max(0.8, scale));
  monthOpts[id] = { ...getMonthOpts(id), fontScale: clamped };
  localStorage.setItem(OPTS_KEY, JSON.stringify(monthOpts));
}

// ---------- Démarrage avec Windows (activé par défaut) ----------

export function autostartWanted(): boolean {
  return localStorage.getItem(AUTOSTART_KEY) !== 'false';
}

export async function setAutostartWanted(enabled: boolean): Promise<void> {
  localStorage.setItem(AUTOSTART_KEY, String(enabled));
  if (!enabled || widgets.list.length > 0) await call('set_autostart', { enabled });
}

// ---------- Fenêtres ----------

function defaultPosition(kind: WidgetKind): { x: number; y: number } {
  const [w] = WIDGET_SIZES[kind];
  const s = window.screen as Screen & { availLeft?: number; availTop?: number };
  const step = (widgets.list.length % 5) * 32;
  return {
    x: (s.availLeft ?? 0) + s.availWidth - w - 24 - step,
    y: (s.availTop ?? 0) + 24 + step
  };
}

async function openWindow(entry: WidgetEntry): Promise<void> {
  await call('open_widget', {
    id: entry.id,
    kind: entry.kind,
    x: entry.x,
    y: entry.y,
    width: entry.w ?? null,
    height: entry.h ?? null
  });
}

/** Ajoute un widget sur le bureau (depuis la galerie de l'app). La liste CalDAV affichée se choisit dans le menu déroulant du widget. */
export async function addWidget(kind: WidgetKind): Promise<void> {
  const entry: WidgetEntry = {
    id: crypto.randomUUID().slice(0, 8),
    kind,
    ...defaultPosition(kind)
  };
  widgets.list.push(entry);
  saveList();
  await openWindow(entry);
  if (autostartWanted()) await call('set_autostart', { enabled: true });
}

/** Retire un widget : depuis la galerie (fenêtre principale) ou depuis son menu clic droit. */
export async function removeWidget(id: string): Promise<void> {
  widgets.list = widgets.list.filter((w) => w.id !== id);
  saveList();
  if (!isTauri()) return;
  const label = LABEL_PREFIX + id;
  if (getCurrentWindow().label === label) {
    await getCurrentWindow().close();
  } else {
    const win = await WebviewWindow.getByLabel(label);
    await win?.close();
  }
}

/** Rouvre tous les widgets enregistrés (au lancement de l'app). */
export async function restoreWidgets(): Promise<void> {
  for (const entry of widgets.list) {
    try {
      await openWindow(entry);
    } catch (err) {
      console.error(`Widget ${entry.id} non rouvert`, err);
    }
  }
}

export function updateWidget(id: string, changes: Partial<Omit<WidgetEntry, 'id'>>): void {
  widgets.list = readList();
  const entry = widgets.list.find((w) => w.id === id);
  if (!entry) return;
  Object.assign(entry, changes);
  saveList();
}

/**
 * Dans une fenêtre widget : son identifiant et son type.
 * Dans un navigateur, `?widget=month` affiche un aperçu du widget (utile en développement).
 */
export function currentWidget(): { id: string | null; kind: WidgetKind } | null {
  const param = new URLSearchParams(window.location.search).get('widget');
  if (param && WIDGET_KINDS.includes(param as WidgetKind)) return { id: null, kind: param as WidgetKind };
  if (!isTauri()) return null;
  const label = getCurrentWindow().label;
  if (!label.startsWith(LABEL_PREFIX)) return null;
  const id = label.slice(LABEL_PREFIX.length);
  const entry = readList().find((w) => w.id === id);
  return { id, kind: entry?.kind ?? 'month' };
}

// ---------- Aimantation (phase 4) ----------

/**
 * Dans une fenêtre widget, après un déplacement ou un étirement : aimante, puis enregistre
 * la position et la taille. Renvoie true si la fenêtre a bougé (pour ignorer les événements qu'on provoque).
 */
export async function settleWidget(id: string, kind: WidgetKind, mode: 'move' | 'resize'): Promise<boolean> {
  const win = getCurrentWindow();
  const scale = await win.scaleFactor();
  const pos = await win.outerPosition();
  const size = await win.outerSize();
  const r: Rect = { x: pos.x, y: pos.y, w: size.width, h: size.height };

  const cx = r.x + r.w / 2;
  const cy = r.y + r.h / 2;
  const monitors = await availableMonitors();
  const monitor =
    monitors.find((m) => cx >= m.position.x && cx < m.position.x + m.size.width && cy >= m.position.y && cy < m.position.y + m.size.height) ??
    (await currentMonitor());

  let target = r;
  if (monitor) {
    const area: Rect = {
      x: monitor.workArea.position.x,
      y: monitor.workArea.position.y,
      w: monitor.workArea.size.width,
      h: monitor.workArea.size.height
    };
    const others: Rect[] = [];
    for (const w of await getAllWindows()) {
      if (!w.label.startsWith(LABEL_PREFIX) || w.label === win.label || !(await w.isVisible())) continue;
      const [p, s] = await Promise.all([w.outerPosition(), w.outerSize()]);
      others.push({ x: p.x, y: p.y, w: s.width, h: s.height });
    }
    const { min } = WIDGET_LIMITS[familyOf(kind)];
    target = snapRect(r, area, others, mode, 16 * scale, 8 * scale, [min[0] * scale, min[1] * scale]);
  }

  const moved = target.x !== r.x || target.y !== r.y;
  const resized = target.w !== r.w || target.h !== r.h;
  if (resized) await win.setSize(new PhysicalSize(target.w, target.h));
  if (moved) await win.setPosition(new PhysicalPosition(target.x, target.y));

  updateWidget(id, {
    x: Math.round(target.x / scale),
    y: Math.round(target.y / scale),
    w: Math.round(target.w / scale),
    h: Math.round(target.h / scale)
  });
  return moved || resized;
}
