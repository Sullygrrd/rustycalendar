<template>
  <div
    class="widget"
    :class="{ live: !preview }"
    :style="preview ? { width: size[0] + 'px', height: size[1] + 'px' } : undefined"
    @pointerdown="onPointerDown"
    @contextmenu.prevent="openMenu"
  >
    <!-- Bords et coins pour étirer le widget (phase 4) -->
    <template v-if="live">
      <div v-for="g in GRIPS" :key="g.dir" class="grip" :class="g.cls" aria-hidden="true" @pointerdown.stop.prevent="startResize(g.dir)" />
    </template>

    <!-- Aujourd'hui, petit -->
    <div v-if="layout === 'today-s'" class="pad col">
      <div class="weekday">{{ weekday }}</div>
      <div class="big">{{ now.getDate() }}</div>
      <template v-if="nextEvents.length">
        <button
          v-for="(e, i) in nextEvents"
          :key="e.id"
          type="button"
          class="next t-row"
          :class="['t-' + e.color, { first: i === 0 }]"
          :data-entry="e.id"
          @click="openEntry(e.id)"
        >
          <span class="dot" />
          <span class="next-text">
            <span class="next-title">{{ e.title }}</span>
            <span class="sub">{{ e.time }}</span>
          </span>
        </button>
        <div class="sub small">{{ othersLabel }}</div>
      </template>
      <div v-else class="sub empty-line">Rien de prévu aujourd'hui</div>
    </div>

    <!-- Aujourd'hui, moyen -->
    <div v-else-if="layout === 'today-m'" class="pad row">
      <div class="date-col">
        <div class="weekday">{{ weekday }}</div>
        <div class="big">{{ now.getDate() }}</div>
        <div class="sub">{{ monthYear }}</div>
        <div class="sub small push">{{ tasksSummary }}</div>
      </div>
      <div class="events">
        <button
          v-for="e in todayEvents"
          :key="e.id"
          type="button"
          class="ev"
          :class="['t-' + e.color, { past: e.past }]"
          :data-entry="e.id"
          @click="openEntry(e.id)"
        >
          <span class="dot" />
          <span class="ev-text">
            <span class="ev-title truncate">{{ e.title }}</span>
            <span class="sub truncate">{{ e.sub }}</span>
          </span>
        </button>
        <p v-if="todayEvents.length === 0" class="sub">Aucun événement aujourd'hui</p>
      </div>
    </div>

    <!-- Mois -->
    <div v-else-if="layout === 'month'" class="pad col month">
      <div class="month-head">
        <span class="mh-title">
          <span class="weekday">{{ monthName }}</span>
          <span class="sub">{{ now.getFullYear() }}</span>
        </span>
        <!-- Bouton : afficher / masquer les événements à venir sous le calendrier -->
        <button
          type="button"
          class="up-toggle"
          :aria-pressed="opts.showUpcoming"
          :aria-label="opts.showUpcoming ? 'Masquer les événements à venir' : 'Afficher les événements à venir'"
          :title="opts.showUpcoming ? 'Masquer les événements à venir' : 'Afficher les événements à venir'"
          @click.stop="setMonthOpt(props.widgetId, 'showUpcoming', !opts.showUpcoming)"
        >
          <svg v-if="opts.showUpcoming" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M2.5 4.5L6 8l3.5-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <svg v-else width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M2.5 7.5L6 4l3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>
      </div>
      <div class="mgrid letters" aria-hidden="true">
        <span v-for="(l, i) in WEEKDAYS_LETTER" :key="i">{{ l }}</span>
      </div>
      <!-- Calendrier étiré quand la liste des événements à venir est masquée -->
      <div class="mgrid days" :class="{ grow: !opts.showUpcoming }" :style="{ gridAutoRows: opts.showUpcoming ? rowHeight + 'px' : '1fr' }">
        <component
          :is="d.inMonth ? 'button' : 'span'"
          v-for="d in monthDays"
          :key="d.key"
          :type="d.inMonth ? 'button' : undefined"
          class="mday"
          :aria-label="d.inMonth ? d.aria : undefined"
          :data-day="d.inMonth ? d.key : undefined"
          @click="d.inMonth && clickDay(d, $event)"
          @dblclick="d.inMonth && doubleDay(d.date)"
        >
          <span class="mnum" :class="{ today: d.today, weekend: d.weekend }">{{ d.inMonth ? d.date.getDate() : '' }}</span>
          <span class="mdot" :class="{ on: d.busy && !d.today }" />
        </component>
      </div>
      <div v-if="opts.showUpcoming" class="upcoming" :class="{ top: opts.upcomingTop }">
        <button v-for="u in upcoming" :key="u.id" type="button" class="up" :class="'t-' + u.color" :data-entry="u.id" @click="openEntry(u.id)">
          <span class="dot" />
          <span class="up-title truncate">{{ u.title }}</span>
          <span class="sub">{{ u.when }}</span>
        </button>
        <p v-if="upcoming.length === 0" class="sub">Rien à venir</p>
      </div>
    </div>

    <!-- Événements à venir -->
    <div v-else-if="layout === 'events'" class="pad col">
      <div class="tasks-head">
        <span class="tasks-title">Événements <span class="sub">à venir</span></span>
        <!-- Menu déroulant : filtrer les événements par liste CalDAV, mémorisé pour ce widget -->
        <select
          class="ev-cat"
          :value="opts.eventCategory ?? 'all'"
          aria-label="Liste d'événements à afficher"
          @change="setEventCategory(props.widgetId, ($event.target as HTMLSelectElement).value === 'all' ? null : ($event.target as HTMLSelectElement).value)"
        >
          <option value="all">Tous</option>
          <option v-for="c in eventCategories" :key="c.value" :value="c.value">{{ c.label }}</option>
        </select>
        <span class="sub">{{ eventsUpcoming.length }}</span>
      </div>
      <div class="evlist">
        <button v-for="u in eventsUpcoming" :key="u.id" type="button" class="up" :class="'t-' + u.color" :data-entry="u.id" @click="openEntry(u.id)">
          <span class="dot" />
          <span class="up-title truncate">{{ u.title }}</span>
          <span class="sub">{{ u.when }}</span>
        </button>
      </div>
      <p v-if="eventsUpcoming.length === 0" class="sub">{{ eventsEmpty }}</p>
    </div>

    <!-- Tâches à venir -->
    <div v-else class="pad col tasks">
      <div class="tasks-head">
        <span class="tasks-title">{{ tasksTitle }} <span class="sub">à venir</span></span>
        <!-- Menu déroulant : filtrer les tâches par liste CalDAV, mémorisé pour ce widget -->
        <select
          class="ev-cat"
          :value="opts.taskCategory ?? 'all'"
          aria-label="Liste de tâches à afficher"
          @change="setTaskCategory(props.widgetId, ($event.target as HTMLSelectElement).value === 'all' ? null : ($event.target as HTMLSelectElement).value)"
        >
          <option value="all">Tous</option>
          <option v-for="c in taskCategories" :key="c.value" :value="c.value">{{ c.label }}</option>
        </select>
        <span class="sub">{{ tasksRemaining }} à faire</span>
      </div>
      <div v-for="t in shownTasks" :key="t.id" class="task" :class="'t-' + t.color" :data-entry="t.id">
        <button
          type="button"
          class="check"
          :class="{ done: t.done }"
          :aria-pressed="t.done"
          :aria-label="(t.done ? 'Marquer comme non terminée : ' : 'Marquer comme terminée : ') + t.title"
          @click="toggle(t.id)"
        >
          <svg v-if="t.done" width="9" height="9" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 5.2l2 2L8 3" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </button>
        <button type="button" class="task-title truncate" :class="{ done: t.done }" :aria-label="`Afficher la tâche ${t.title}`" @click="openEntry(t.id)">
          <span class="marks">{{ t.marks }}</span> {{ t.title }}
        </button>
        <span class="task-when">{{ t.when }}</span>
      </div>
      <p v-if="shownTasks.length === 0" class="sub">Aucune tâche à venir</p>
      <div v-if="hiddenTasks > 0" class="sub small push">+{{ hiddenTasks }} {{ hiddenTasks > 1 ? 'autres tâches' : 'autre tâche' }}</div>
    </div>

    <!-- Bulle : événements du jour sélectionné dans le calendrier du widget Mois -->
    <div v-if="bubble" class="bubble-layer" @pointerdown.stop @click.self="bubble = null">
      <div class="bubble" :style="{ left: bubble.x + 'px', top: bubble.y + 'px', width: bubble.w + 'px' }">
        <div class="bubble-head">
          <span class="bubble-title">{{ cap(DAYS[bubble.date.getDay()]) }} {{ bubble.date.getDate() }} {{ MONTHS[bubble.date.getMonth()] }}</span>
          <button type="button" class="bubble-close" aria-label="Fermer la bulle" @click="bubble = null">
            <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
              <path d="M2 2l6 6M8 2l-6 6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
            </svg>
          </button>
        </div>
        <div class="bubble-list">
          <button
            v-for="e in bubbleEvents"
            :key="e.id"
            type="button"
            class="up"
            :class="'t-' + e.color"
            :data-entry="e.id"
            @click="openEntry(e.id); bubble = null"
          >
            <span class="dot" />
            <span class="up-title truncate">{{ e.title }}</span>
            <span class="sub">{{ e.time }}</span>
          </button>
          <p v-if="bubbleEvents.length === 0" class="sub">Rien de prévu ce jour-là</p>
        </div>
        <button type="button" class="bubble-foot" @click="openDay(bubble.date); bubble = null">Tout voir dans l'app</button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { getCurrentWindow, type Window } from '@tauri-apps/api/window';
import { LogicalSize } from '@tauri-apps/api/dpi';
import { Menu } from '@tauri-apps/api/menu';
import type { ColorKey } from '../types';
import { addDays, cap, DAYS, dayKey, fmtTime, isToday, monthGrid, MONTHS, MONTHS_SHORT, sameDay, WEEKDAYS_LETTER, WEEKDAYS_SHORT } from '../dates';
import { allEvents, allTasks, eventsOn, findEvent, findTask, priorityMarks, tasksOn, toggleTask, upcomingTasks } from '../store';
import { colorOfEvent, colorOfTask, timeRange } from '../labels';
import { categoryLabel, categoryOptions, matchesCategory } from '../categories';
import { call, isTauri } from '../platform';
import { familyOf, getMonthOpts, removeWidget, setEventCategory, setMonthOpt, setTaskCategory, settleWidget, WIDGET_PRESETS, WIDGET_SIZES, type WidgetKind } from '../widgets';

const props = withDefaults(
  defineProps<{ kind: WidgetKind; widgetId?: string | null; preview?: boolean }>(),
  {
    widgetId: null,
    preview: false
  }
);

const kind = ref<WidgetKind>(props.kind);
const size = computed(() => WIDGET_SIZES[kind.value]);
const live = computed(() => !props.preview && isTauri());

// Taille réelle du widget : la fenêtre en direct, la taille d'origine en aperçu (galerie).
const vw = ref(props.preview ? size.value[0] : window.innerWidth);
const vh = ref(props.preview ? size.value[1] : window.innerHeight);
const onWindowResize = () => {
  if (props.preview) return;
  vw.value = window.innerWidth;
  vh.value = window.innerHeight;
};
window.addEventListener('resize', onWindowResize);

// Le widget Aujourd'hui passe en mise en page Moyen au-delà de 300 px de large.
const layout = computed<WidgetKind>(() => (familyOf(kind.value) === 'today' ? (vw.value >= 300 ? 'today-m' : 'today-s') : kind.value));
const fit = (space: number, row: number, min = 1, max = 12) => Math.max(min, Math.min(max, Math.floor(space / row)));

// Heure courante, rafraîchie chaque minute (« prochain événement », changement de jour).
const now = ref(new Date());
const timer = window.setInterval(() => (now.value = new Date()), 60_000);

const weekday = computed(() => DAYS[now.value.getDay()].toUpperCase());
const monthYear = computed(() => `${MONTHS[now.value.getMonth()]} ${now.value.getFullYear()}`);
const monthName = computed(() => MONTHS[now.value.getMonth()].toUpperCase());

// ---------- Aujourd'hui ----------
const eventsToday = computed(() => eventsOn(now.value));
// Prochain événement : un événement à heure fixe d'abord, sinon une journée entière.
const upcomingToday = computed(() => {
  const future = eventsToday.value.filter((x) => x.endDate > now.value);
  return [...future.filter((x) => !x.allDay), ...future.filter((x) => x.allDay)];
});
// Petit : 1 prochain événement à 170 px de haut, un de plus par tranche de 39 px.
const smallCount = computed(() => fit(vh.value - 28 - 13 - 38 - 20, 39));
const nextEvents = computed(() =>
  upcomingToday.value.slice(0, smallCount.value).map((e) => ({ id: e.id, title: e.title, color: colorOfEvent(e), time: timeRange(e) }))
);
const othersLabel = computed(() => {
  const n = upcomingToday.value.length - nextEvents.value.length;
  if (n <= 0) return nextEvents.value.length > 1 ? 'Rien d’autre aujourd’hui' : 'Dernier événement du jour';
  return n > 1 ? `+${n} autres événements` : '+1 autre événement';
});
// Autant de lignes que la hauteur permet (3 à 170 px) ; on retire d'abord les événements passés.
const mediumCount = computed(() => fit(vh.value - 30 + 8, 39));
const todayEvents = computed(() => {
  const list = [...eventsToday.value];
  while (list.length > mediumCount.value) {
    const past = list.findIndex((e) => e.endDate <= now.value);
    if (past < 0) break;
    list.splice(past, 1);
  }
  return list.slice(0, mediumCount.value).map((e) => ({
    id: e.id,
    title: e.title,
    color: colorOfEvent(e),
    past: e.endDate <= now.value,
    sub: `${timeRange(e)}${e.endDate <= now.value ? ' · passé' : e.location ? ' · ' + e.location : ''}`
  }));
});

// ---------- Tâches ----------
// Résumé du jour (widget Aujourd'hui Moyen) et liste « à venir » (widget Tâches).
const tasksToday = computed(() => tasksOn(now.value));
const tasksDone = computed(() => tasksToday.value.filter((t) => t.status === 'termine').length);
const tasksSummary = computed(() => {
  const n = tasksToday.value.length;
  if (n === 0) return 'Aucune tâche';
  return `${n} ${n > 1 ? 'tâches' : 'tâche'}, ${tasksDone.value} ${tasksDone.value > 1 ? 'terminées' : 'terminée'}`;
});
// Widget Tâches : pool complet des tâches à venir (CalDAV + appareil), puis filtré par la liste
// choisie dans le menu déroulant du widget (dérivé des listes réellement présentes).
const taskPool = computed(() => upcomingTasks());
const taskCategories = computed(() => categoryOptions(taskPool.value));
const tasksUpcoming = computed(() => taskPool.value.filter((t) => matchesCategory(t, opts.value.taskCategory)));
const tasksTitle = computed(() => {
  const sel = opts.value.taskCategory;
  if (!sel || sel === 'all') return 'Tâches';
  return `Tâches · ${categoryLabel(taskCategories.value, sel)}`;
});
const tasksRemaining = computed(() => tasksUpcoming.value.filter((t) => t.status !== 'termine').length);
// 3 tâches à 170 px de haut, une de plus par tranche de 32 px.
const tasksCountFit = computed(() => fit(vh.value - 28 - 25 - 22 + 8, 32));
const shownTasks = computed(() =>
  tasksUpcoming.value.slice(0, tasksCountFit.value).map((t) => ({
    id: t.id,
    title: t.title,
    color: colorOfTask(t),
    done: t.status === 'termine',
    marks: priorityMarks(t.priority),
    when: taskWhen(t.dueDate)
  }))
);
const hiddenTasks = computed(() => Math.max(0, tasksUpcoming.value.length - tasksCountFit.value));

/** Échéance d'une tâche, sans l'heure : « auj. », « demain », « ven. », « 25 déc. » ou « Sans échéance ». */
function taskWhen(d: Date | null): string {
  if (!d) return 'Sans échéance';
  if (sameDay(d, now.value)) return 'auj.';
  if (sameDay(d, addDays(now.value, 1))) return 'demain';
  if (d < addDays(now.value, 7)) return WEEKDAYS_SHORT[d.getDay()];
  return `${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
}

// ---------- Mois ----------
// Options du widget Mois (afficher les événements à venir, les placer au-dessus).
const opts = computed(() => getMonthOpts(props.widgetId));
const busyDays = computed(() => {
  const keys = new Set<string>();
  for (const e of allEvents()) {
    if (!e.allDay) keys.add(dayKey(e.startDate));
    else for (let d = e.startDate; d < e.endDate; d = addDays(d, 1)) keys.add(dayKey(d));
  }
  allTasks().forEach((t) => t.dueDate && keys.add(dayKey(t.dueDate)));
  return keys;
});
const monthDays = computed(() => {
  const all = monthGrid(now.value);
  // Masque la dernière semaine si elle n'appartient qu'au mois suivant.
  const days = all[35].getMonth() !== now.value.getMonth() ? all.slice(0, 35) : all;
  return days.map((date) => ({
    date,
    key: dayKey(date),
    inMonth: date.getMonth() === now.value.getMonth(),
    today: isToday(date),
    weekend: date.getDay() === 0 || date.getDay() === 6,
    busy: date.getMonth() === now.value.getMonth() && busyDays.value.has(dayKey(date)),
    aria: `${cap(DAYS[date.getDay()])} ${date.getDate()} ${MONTHS[date.getMonth()]}, afficher les événements du jour`
  }));
});
// Hauteur des lignes proportionnelle à la largeur ; les prochains événements remplissent le reste.
const rowHeight = computed(() => {
  const base = monthDays.value.length > 35 ? 33 : 40;
  return Math.round(base * Math.min(1.4, Math.max(0.85, vw.value / 360)));
});
const upcomingCount = computed(() => {
  if (!opts.value.showUpcoming) return 0;
  const used = 30 + 15 + 20 + 6 + (monthDays.value.length / 7) * rowHeight.value + 10;
  return fit(vh.value - used + 7, 24, 0, 8);
});

function whenLabel(d: Date, allDay = false): string {
  const time = allDay ? '' : ` ${fmtTime(d)}`;
  if (sameDay(d, now.value) || (allDay && d < now.value)) return `auj.${time}`;
  if (sameDay(d, addDays(now.value, 1))) return `demain${time}`;
  if (d < addDays(now.value, 7)) return `${DAYS[d.getDay()].slice(0, 3)}.${time}`;
  return `${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
}
// Événements à venir triés par début (bruts) : alimentent le widget Mois et le widget Événements.
const upcomingSorted = computed(() =>
  allEvents().filter((e) => e.endDate > now.value).sort((a, b) => a.startDate.getTime() - b.startDate.getTime())
);
const sortedUpcoming = computed(() =>
  upcomingSorted.value.map((e) => ({ id: e.id, title: e.title, color: colorOfEvent(e) as ColorKey, when: whenLabel(e.startDate, e.allDay) }))
);
const upcoming = computed(() => sortedUpcoming.value.slice(0, upcomingCount.value));
// Catégories proposées par le menu déroulant du widget Événements : dérivées du contenu réel du
// widget (les listes CalDAV de l'utilisateur et « Cet appareil »), jamais codées en dur.
const eventCategories = computed(() => categoryOptions(upcomingSorted.value));
// Le widget Événements remplit toute la hauteur disponible.
const eventsCountFit = computed(() => fit(vh.value - 30 + 7, 24, 0, 20));
// Widget Événements : filtré par la liste choisie dans son menu déroulant (par widget).
const eventsUpcoming = computed(() =>
  upcomingSorted.value
    .filter((e) => matchesCategory(e, opts.value.eventCategory))
    .slice(0, eventsCountFit.value)
    .map((e) => ({ id: e.id, title: e.title, color: colorOfEvent(e) as ColorKey, when: whenLabel(e.startDate, e.allDay) }))
);
// Message du widget Événements quand la liste est vide (adapté à la liste choisie).
const eventsEmpty = computed(() => {
  const sel = opts.value.eventCategory;
  return sel && sel !== 'all' ? `Aucun événement « ${categoryLabel(eventCategories.value, sel)} » à venir` : 'Rien à venir';
});

// ---------- Actions ----------
function openApp(args: Record<string, unknown>) {
  if (live.value) void call('show_main', args);
}
function entryDay(id: string): string | null {
  const e = findEvent(id);
  const t = e ? null : findTask(id);
  const d = e?.startDate ?? t?.dueDate ?? null;
  return d ? dayKey(d) : null;
}
// Clic sur une entrée : l'app s'ouvre sur sa fiche complète (Q15).
const openEntry = (id: string) => openApp({ entry: id, date: entryDay(id), action: 'show' });
const openDay = (date: Date) => openApp({ view: 'day', date: dayKey(date) });
function toggle(id: string) {
  if (!props.preview) toggleTask(id);
}

// Widget Mois : clic = bulle des événements du jour ; double-clic = nouvelle entrée ce jour-là.
let dayTimer = 0;
function clickDay(d: { date: Date; key: string }, e: MouseEvent) {
  window.clearTimeout(dayTimer);
  // L'élément cliqué est capturé tout de suite : une fois la diffusion de l'événement terminée,
  // e.currentTarget est remis à null (les objets d'événement sont recyclés par Chromium).
  const el = e.currentTarget as HTMLElement;
  dayTimer = window.setTimeout(() => {
    // Nouveau clic sur le même jour : referme la bulle.
    if (bubble.value?.key === d.key) {
      bubble.value = null;
      return;
    }
    showBubble(d, el);
  }, 230);
}
function doubleDay(date: Date) {
  window.clearTimeout(dayTimer);
  openApp({ date: dayKey(date), action: 'new-event' });
}

// ---------- Bulle des événements du jour (clic sur un jour du widget Mois) ----------
const bubble = ref<{ date: Date; key: string; x: number; y: number; w: number } | null>(null);
const bubbleEvents = computed(() =>
  bubble.value
    ? eventsOn(bubble.value.date).map((e) => ({ id: e.id, title: e.title, color: colorOfEvent(e), time: timeRange(e) }))
    : []
);
// Place la bulle près du jour cliqué, toujours à l'intérieur de la fenêtre du widget.
function showBubble(d: { date: Date; key: string }, el: HTMLElement) {
  const r = el.getBoundingClientRect();
  const w = Math.min(260, Math.max(170, vw.value - 24));
  const h = 40 + Math.min(eventsOn(d.date).length, 5) * 33 + 34;
  let x = r.left + r.width / 2 - w / 2;
  let y = r.bottom + 8;
  if (y + h > vh.value - 8) y = r.top - h - 8;
  x = Math.max(8, Math.min(x, vw.value - w - 8));
  y = Math.max(8, y);
  bubble.value = { date: d.date, key: d.key, x, y, w };
}

// ---------- Déplacer, étirer ----------
type ResizeDirection = Parameters<Window['startResizeDragging']>[0];
const GRIPS: { dir: ResizeDirection; cls: string }[] = [
  { dir: 'North', cls: 'n' },
  { dir: 'South', cls: 's' },
  { dir: 'East', cls: 'e' },
  { dir: 'West', cls: 'w' },
  { dir: 'NorthEast', cls: 'ne' },
  { dir: 'NorthWest', cls: 'nw' },
  { dir: 'SouthEast', cls: 'se' },
  { dir: 'SouthWest', cls: 'sw' }
];

// La fenêtre n'est étirable que pendant un geste sur un bord : étirable en permanence,
// Windows l'agrandirait (ancrage) quand on la pose contre un bord de l'écran.
let resizable = false;
async function startResize(dir: ResizeDirection) {
  if (!live.value) return;
  const win = getCurrentWindow();
  if (!resizable) {
    await win.setResizable(true);
    resizable = true;
  }
  await win.startResizeDragging(dir);
}

// Glisser le widget pour le déplacer ; un simple clic sur le fond ouvre l'app en vue Jour.
let press: { x: number; y: number; dragging: boolean } | null = null;
function onPointerDown(e: PointerEvent) {
  if (!live.value || e.button !== 0 || (e.target as HTMLElement).closest('button, select, .grip')) return;
  press = { x: e.clientX, y: e.clientY, dragging: false };
  window.addEventListener('pointermove', onPointerMove);
  window.addEventListener('pointerup', onPointerUp, { once: true });
}
async function onPointerMove(e: PointerEvent) {
  if (!press || press.dragging) return;
  if (Math.hypot(e.clientX - press.x, e.clientY - press.y) > 4) {
    press.dragging = true;
    const win = getCurrentWindow();
    if (resizable) {
      await win.setResizable(false);
      resizable = false;
    }
    void win.startDragging();
  }
}
function onPointerUp() {
  window.removeEventListener('pointermove', onPointerMove);
  if (press && !press.dragging) openDay(now.value);
  press = null;
}

async function applyPreset(w: number, h: number) {
  if (!props.widgetId) return;
  await getCurrentWindow().setSize(new LogicalSize(w, h));
}

// ---------- Menu clic droit natif (Windows) ----------
type MenuEntry = NonNullable<NonNullable<Parameters<typeof Menu.new>[0]>['items']>[number];

function entryItems(id: string): MenuEntry[] {
  const event = findEvent(id);
  const task = event ? undefined : findTask(id);
  const entry = event ?? task;
  if (!entry) return [];
  const editable = !entry.remote || entry.remote.editable;
  const date = entryDay(id);
  const items: MenuEntry[] = [
    { text: 'Afficher', action: () => openApp({ entry: id, date, action: 'show' }) },
    { text: 'Modifier…', enabled: editable, action: () => openApp({ entry: id, date, action: 'edit' }) },
    { text: 'Supprimer…', enabled: editable, action: () => openApp({ entry: id, date, action: 'delete' }) }
  ];
  if (task) {
    items.push({
      text: task.status === 'termine' ? 'Marquer comme non terminée' : 'Marquer comme terminée',
      enabled: editable,
      action: () => toggleTask(id)
    });
  }
  items.push({ item: 'Separator' });
  return items;
}

async function openMenu(e: MouseEvent) {
  if (!live.value || !props.widgetId) return;
  const id = props.widgetId;
  const target = e.target as HTMLElement;
  const entryId = target.closest<HTMLElement>('[data-entry]')?.dataset.entry;
  // Widget Mois : clic droit sur un jour = création ce jour-là.
  const day = target.closest<HTMLElement>('[data-day]')?.dataset.day ?? dayKey(now.value);

  const presets = WIDGET_PRESETS[familyOf(kind.value)];
  // Options du widget Mois (afficher / placer au-dessus les événements à venir).
  const monthOptsItems: MenuEntry[] =
    familyOf(kind.value) === 'month'
      ? [
          { text: 'Afficher les événements à venir', checked: opts.value.showUpcoming, action: () => setMonthOpt(id, 'showUpcoming', !opts.value.showUpcoming) },
          { text: 'Placer les événements à venir au-dessus', enabled: opts.value.showUpcoming, checked: opts.value.upcomingTop, action: () => setMonthOpt(id, 'upcomingTop', !opts.value.upcomingTop) },
          { item: 'Separator' }
        ]
      : [];

  const items: MenuEntry[] = [
    ...(entryId ? entryItems(entryId) : []),
    { text: 'Nouvel événement…', action: () => openApp({ date: day, action: 'new-event' }) },
    { text: 'Nouvelle tâche…', action: () => openApp({ date: day, action: 'new-task' }) },
    ...monthOptsItems,
    { item: 'Separator' },
    { text: 'Ouvrir RustyCalendar', action: () => openApp({}) },
    {
      text: 'Taille',
      items: presets.map((p) => ({
        text: p.label,
        checked: Math.abs(vw.value - p.size[0]) <= 2 && Math.abs(vh.value - p.size[1]) <= 2,
        action: () => void applyPreset(p.size[0], p.size[1])
      }))
    },
    { item: 'Separator' },
    { text: 'Retirer le widget', action: () => void removeWidget(id) }
  ];
  const menu = await Menu.new({ items });
  await menu.popup();
}

// ---------- Aimantation et mémorisation (position et taille) ----------
// Windows gère le geste ; on attend qu'il se calme, puis on aimante et on enregistre.
const unlisteners: (() => void)[] = [];
let settleTimer = 0;
let resizedDuring = false;
let ignoreUntil = 0;
function schedule(resized: boolean) {
  if (Date.now() < ignoreUntil) return;
  resizedDuring ||= resized;
  window.clearTimeout(settleTimer);
  settleTimer = window.setTimeout(async () => {
    if (!props.widgetId) return;
    const mode = resizedDuring ? 'resize' : 'move';
    resizedDuring = false;
    ignoreUntil = Date.now() + 10_000; // nos propres setPosition/setSize ne relancent rien
    try {
      await settleWidget(props.widgetId, kind.value, mode);
    } finally {
      ignoreUntil = Date.now() + 300;
    }
  }, 450);
}

onMounted(async () => {
  if (!live.value || !props.widgetId) return;
  const win = getCurrentWindow();
  unlisteners.push(await win.onMoved(() => schedule(false)));
  unlisteners.push(await win.onResized(() => schedule(true)));
});
onBeforeUnmount(() => {
  window.clearInterval(timer);
  window.clearTimeout(settleTimer);
  window.clearTimeout(dayTimer);
  window.removeEventListener('resize', onWindowResize);
  unlisteners.forEach((u) => u());
});
</script>

<style scoped>
.widget {
  position: relative;
  overflow: hidden;
  border-radius: 22px;
  background: var(--widget-bg);
  color: var(--fg);
  box-shadow: 0 0 0 0.5px var(--widget-ring), 0 10px 30px rgba(0, 0, 0, 0.18);
  user-select: none;
  --fg2: var(--widget-fg2);
}

/* Dans sa fenêtre, le widget occupe toute la surface ; l'ombre portée serait coupée. */
.widget.live {
  width: 100vw;
  height: 100vh;
  box-shadow: inset 0 0 0 0.5px var(--widget-ring);
  cursor: default;
}

.pad {
  height: 100%;
  padding: 14px 16px;
}

.col {
  display: flex;
  flex-direction: column;
}

.row {
  display: flex;
  gap: 16px;
}

.weekday {
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.04em;
  color: var(--widget-red);
}

.big {
  font-size: 36px;
  line-height: 38px;
  font-weight: 600;
  letter-spacing: -0.02em;
}

.sub {
  font-size: 11.5px;
  line-height: 15px;
  color: var(--fg2);
}

.small {
  font-size: 11px;
  line-height: 14px;
}

.push {
  margin-top: auto;
}

.dot {
  flex: none;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--tc);
}

.next {
  margin-top: 6px;
  display: flex;
  gap: 7px;
  align-items: flex-start;
  min-width: 0;
  text-align: left;
}

.next.first {
  margin-top: auto;
}

.next .dot {
  margin-top: 5px;
}

.next-text {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.next-title {
  font-size: 13px;
  line-height: 16px;
  font-weight: 600;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.next + .small {
  margin-top: 6px;
}

.empty-line {
  margin-top: auto;
}

.date-col {
  width: 96px;
  flex: none;
  display: flex;
  flex-direction: column;
}

.events {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-top: 2px;
}

.ev {
  display: flex;
  gap: 8px;
  align-items: flex-start;
  min-width: 0;
}

.ev .dot {
  margin-top: 5px;
}

.ev-text {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.ev-title {
  font-size: 13px;
  line-height: 16px;
  font-weight: 600;
}

.ev.past .ev-title {
  color: var(--fg2);
}

.month {
  padding: 16px 16px 14px;
}

.month-head {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  padding: 0 4px;
}

.mgrid {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
}

.letters {
  margin-top: 8px;
  text-align: center;
  font-size: 10px;
  font-weight: 600;
  color: var(--fg2);
}

.days {
  margin-top: 6px;
}

.mday {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1px;
}

.mnum {
  width: 26px;
  height: 24px;
  line-height: 24px;
  text-align: center;
  border-radius: 12px;
  font-size: 13.5px;
  font-variant-numeric: tabular-nums;
}

.mnum.weekend {
  color: var(--fg2);
}

.mnum.today {
  background: var(--today);
  color: #fff;
  font-weight: 700;
}

.mdot {
  width: 4px;
  height: 4px;
  border-radius: 50%;
}

.mdot.on {
  background: var(--fg2);
}

.upcoming {
  margin-top: auto;
  border-top: 1px solid var(--widget-ring);
  padding: 10px 4px 0;
  display: flex;
  flex-direction: column;
  gap: 7px;
}

/* Événements à venir placés au-dessus du calendrier (option du widget Mois). */
.upcoming.top {
  order: -1;
  margin-top: 0;
  margin-bottom: 4px;
  border-top: 0;
  border-bottom: 1px solid var(--widget-ring);
  padding: 0 4px 8px;
}

/* Titre du mois et bouton d'affichage des événements à venir. */
.mh-title {
  display: flex;
  gap: 6px;
  align-items: baseline;
  min-width: 0;
}

.up-toggle {
  flex: none;
  width: 24px;
  height: 22px;
  border-radius: 7px;
  border: 1px solid var(--widget-ring);
  color: var(--fg2);
  display: flex;
  align-items: center;
  justify-content: center;
}

.up-toggle:hover {
  color: var(--fg);
  background: rgba(127, 127, 127, 0.14);
}

/* Calendrier étiré quand la liste des événements à venir est masquée. */
.days.grow {
  flex: 1;
  min-height: 0;
}

/* Bulle des événements du jour (clic sur un jour du widget Mois). */
.bubble-layer {
  position: absolute;
  inset: 0;
  z-index: 30;
}

.bubble {
  position: absolute;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 9px;
  border-radius: 12px;
  border: 1px solid var(--widget-ring);
  background: var(--widget-bg);
  box-shadow: 0 10px 26px rgba(0, 0, 0, 0.28);
}

.bubble-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.bubble-title {
  font-size: 12.5px;
  font-weight: 700;
}

.bubble-close {
  flex: none;
  width: 20px;
  height: 20px;
  border-radius: 6px;
  color: var(--fg2);
  display: flex;
  align-items: center;
  justify-content: center;
}

.bubble-close:hover {
  color: var(--fg);
  background: rgba(127, 127, 127, 0.14);
}

.bubble-list {
  display: flex;
  flex-direction: column;
  gap: 7px;
  max-height: 180px;
  overflow-y: auto;
}

.bubble-foot {
  margin-top: 2px;
  padding: 6px 8px;
  border-radius: 8px;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--widget-red);
  background: rgba(127, 127, 127, 0.1);
  text-align: center;
}

.bubble-foot:hover {
  background: rgba(127, 127, 127, 0.18);
}

/* Échéance d'une tâche dans le widget Tâches. */
.task-when {
  flex: none;
  font-size: 10.5px;
  color: var(--fg2);
}

/* Liste du widget Événements à venir. */
.evlist {
  display: flex;
  flex-direction: column;
  gap: 7px;
  margin-top: 8px;
}

.up {
  display: flex;
  gap: 8px;
  align-items: center;
  min-width: 0;
}

.up-title {
  flex: 1;
  min-width: 0;
  font-size: 12.5px;
  font-weight: 600;
}

.tasks {
  gap: 8px;
}

.tasks-head {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
}

.tasks-title {
  font-size: 13px;
  font-weight: 700;
}

/* Menu déroulant du widget Événements : filtrer les catégories, style sobre cohérent avec les widgets. */
.ev-cat {
  flex: none;
  margin-left: auto;
  max-width: 112px;
  height: 22px;
  padding: 0 2px 0 4px;
  font-size: 10.5px;
  line-height: 20px;
  color: var(--fg2);
  background: transparent;
  border: 1px solid var(--widget-ring);
  border-radius: 7px;
  cursor: pointer;
}

.ev-cat:hover,
.ev-cat:focus {
  color: var(--fg);
}

.tasks-title .sub {
  font-weight: 400;
}

.task {
  display: flex;
  gap: 9px;
  align-items: center;
  min-height: 24px;
}

.check {
  flex: none;
  width: 17px;
  height: 17px;
  border-radius: 50%;
  border: 1.5px solid var(--tc);
  display: flex;
  align-items: center;
  justify-content: center;
}

.check.done {
  background: var(--tc);
}

.task-title {
  flex: 1;
  min-width: 0;
  font-size: 13px;
  text-align: left;
  border-radius: 4px;
}

.task-title:hover {
  text-decoration: underline;
  text-decoration-color: var(--fg2);
  text-underline-offset: 2px;
}

/* Bords et coins étirables (6 px), invisibles */
.grip {
  position: absolute;
  z-index: 10;
}

.grip.n,
.grip.s {
  left: 14px;
  right: 14px;
  height: 6px;
  cursor: ns-resize;
}

.grip.e,
.grip.w {
  top: 14px;
  bottom: 14px;
  width: 6px;
  cursor: ew-resize;
}

.grip.n {
  top: 0;
}

.grip.s {
  bottom: 0;
}

.grip.e {
  right: 0;
}

.grip.w {
  left: 0;
}

.grip.ne,
.grip.nw,
.grip.se,
.grip.sw {
  width: 14px;
  height: 14px;
}

.grip.ne {
  top: 0;
  right: 0;
  cursor: nesw-resize;
}

.grip.sw {
  bottom: 0;
  left: 0;
  cursor: nesw-resize;
}

.grip.nw {
  top: 0;
  left: 0;
  cursor: nwse-resize;
}

.grip.se {
  bottom: 0;
  right: 0;
  cursor: nwse-resize;
}

.marks {
  font-weight: 700;
  color: var(--tx);
}

.task-title.done,
.task-title.done .marks {
  color: var(--fg2);
}

.task-title.done {
  text-decoration: line-through;
}
</style>
