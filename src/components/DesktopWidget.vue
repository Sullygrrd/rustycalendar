<template>
  <div
    class="widget"
    :class="{ live: !preview }"
    :style="rootStyle"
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
      </div>
      <div class="mgrid letters" aria-hidden="true">
        <span v-for="(l, i) in WEEKDAYS_LETTER" :key="i">{{ l }}</span>
      </div>
      <!-- Calendrier qui s'étire pour remplir l'espace disponible -->
      <div class="mgrid days">
        <component
          :is="d.inMonth || sliding ? 'div' : 'span'"
          v-for="d in monthDays"
          :key="d.key"
          class="mday"
          :class="{ detailed, out: !d.inMonth }"
        >
          <!-- Fond cliquable : bulle des événements du jour / nouvelle entrée au double-clic -->
          <button
            v-if="d.inMonth || sliding"
            type="button"
            class="mday-bg"
            :aria-label="d.aria"
            :data-day="d.key"
            @click="clickDay(d, $event)"
            @dblclick="doubleDay(d.date)"
          />
          <div v-if="d.inMonth || sliding" class="mday-body">
            <span class="mnum" :class="{ today: d.today, weekend: d.weekend }">{{ d.date.getDate() }}</span>
            <!-- Widget grand : les événements du jour s'affichent en lignes, comme dans l'app -->
            <template v-if="detailed">
              <span
                v-for="en in d.entries.slice(0, cellRows)"
                :key="en.id"
                class="mline"
                :class="['t-' + en.color, { done: en.done, allday: en.allDay }]"
                :data-entry="en.id"
                @click.stop="openEntry(en.id)"
              >
                <span :class="en.kind === 'task' ? 'ring' : 'dot'" />
                <span v-if="en.kind === 'task'" class="marks">{{ en.marks }}</span>
                <span class="mline-title truncate">{{ en.title }}</span>
                <span v-if="en.time && showCellTime" class="mline-time">{{ en.time }}</span>
              </span>
              <span v-if="d.entries.length > cellRows" class="mmore">+{{ d.entries.length - cellRows }}</span>
            </template>
            <!-- Widget petit : uniquement des pastilles de couleur -->
            <span v-else class="mdots">
              <span v-for="en in d.entries.slice(0, 5)" :key="en.id" class="mdot" :class="'t-' + en.color" />
            </span>
          </div>
        </component>
      </div>
    </div>

    <!-- Événements à venir -->
    <div v-else-if="layout === 'events'" class="pad col">
      <div class="tasks-head">
        <span class="tasks-title">Événements <span class="sub">à venir</span></span>
        <!-- Menu déroulant centré -->
        <span class="head-mid">
          <!-- Menu déroulant : filtrer les événements par liste CalDAV, partagé avec le widget Mois -->
          <select
            class="ev-cat"
            :value="eventCat.value ?? 'all'"
            aria-label="Liste d'événements à afficher"
            @change="setEventCategory(($event.target as HTMLSelectElement).value === 'all' ? null : ($event.target as HTMLSelectElement).value)"
          >
            <option value="all">Tous</option>
            <option v-for="c in eventCategories" :key="c.value" :value="c.value">{{ c.label }}</option>
          </select>
        </span>
        <span class="sub head-right">{{ eventsUpcoming.length }}</span>
      </div>
      <!-- Liste scrollable : tous les événements à venir sont affichés, la molette parcourt la liste. -->
      <div class="evlist" :class="{ scrollable: eventsUpcoming.length > 1 }">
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
        <!-- Menu déroulant centré -->
        <span class="head-mid">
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
        </span>
        <span class="sub head-right">{{ tasksRemaining }} à faire</span>
      </div>
      <!-- Liste scrollable : toutes les tâches à venir sont affichées, la molette parcourt la liste. -->
      <div class="tasklist" :class="{ scrollable: shownTasks.length > 1 }">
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
      </div>
      <p v-if="shownTasks.length === 0" class="sub">Aucune tâche à venir</p>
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
import type { ColorKey, Event } from '../types';
import { addDays, cap, DAYS, dayKey, fmtTime, isToday, monthGrid, MONTHS, MONTHS_SHORT, sameDay, WEEKDAYS_LETTER, WEEKDAYS_SHORT } from '../dates';
import { allEvents, allTasks, eventsOn, findEvent, findTask, priorityMarks, tasksOn, toggleTask, upcomingTasks } from '../store';
import { colorOfEvent, colorOfTask, timeRange } from '../labels';
import { categoryLabel, categoryOptions, matchesCategory } from '../categories';
import { call, isTauri } from '../platform';
import { eventCat, familyOf, getMonthOpts, removeWidget, setEventCategory, setFontScale, setMonthOpt, setTaskCategory, settleWidget, WIDGET_PRESETS, WIDGET_SIZES, type WidgetKind } from '../widgets';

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
// Toutes les tâches à venir sont rendues : le conteneur .tasklist scrolle pour afficher le surplus.
const shownTasks = computed(() =>
  tasksUpcoming.value.map((t) => ({
    id: t.id,
    title: t.title,
    color: colorOfTask(t),
    done: t.status === 'termine',
    marks: priorityMarks(t.priority),
    when: taskWhen(t.dueDate)
  }))
);

/** Échéance d'une tâche, sans l'heure : « auj. », « demain », « ven. », « 25 déc. » ou « Sans échéance ». */
function taskWhen(d: Date | null): string {
  if (!d) return 'Sans échéance';
  if (sameDay(d, now.value)) return 'auj.';
  if (sameDay(d, addDays(now.value, 1))) return 'demain';
  if (d < addDays(now.value, 7)) return WEEKDAYS_SHORT[d.getDay()];
  const base = `${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
  // Hors de l'année en cours, l'année est ajoutée (ex. « 25 déc. 2027 »).
  return d.getFullYear() !== now.value.getFullYear() ? `${base} ${d.getFullYear()}` : base;
}

// ---------- Mois ----------
// Options du widget (liste des tâches, mode glissant, taille du texte).
const opts = computed(() => getMonthOpts(props.widgetId));
// Échelle de la taille du texte, appliquée via la variable CSS --fs (voir les calc() du style).
const fontScale = computed(() => opts.value.fontScale);
const rootStyle = computed<Record<string, string>>(() => ({
  '--fs': String(fontScale.value),
  ...(props.preview ? { width: `${size.value[0]}px`, height: `${size.value[1]}px` } : {})
}));
interface DayEntry {
  id: string;
  title: string;
  color: ColorKey;
  kind: 'event' | 'task';
  allDay: boolean;
  time: string;
  marks: string;
  done: boolean;
  /** Référence CalDAV (absente : entrée locale), pour le filtre de liste partagé. */
  remote?: Event['remote'];
}

// Entrées d'un jour (événements, journées entières multi-jours comprises, et tâches à échéance),
// indexées par jour : alimentent les pastilles et les lignes du widget Mois.
const dayEntries = computed(() => {
  const map = new Map<string, DayEntry[]>();
  const push = (key: string, entry: DayEntry) => {
    // Liste choisie dans le widget Événements partagée avec le widget Mois (« Tous » = tout).
    if (!matchesCategory(entry, eventCat.value)) return;
    const list = map.get(key);
    if (list) list.push(entry);
    else map.set(key, [entry]);
  };
  for (const e of allEvents()) {
    const base = {
      id: e.id,
      title: e.title,
      color: colorOfEvent(e),
      kind: 'event' as const,
      time: e.allDay ? '' : fmtTime(e.startDate),
      marks: '',
      done: false,
      remote: e.remote
    };
    if (e.allDay) {
      for (let d = e.startDate; d < e.endDate; d = addDays(d, 1)) push(dayKey(d), { ...base, allDay: true });
    } else {
      push(dayKey(e.startDate), { ...base, allDay: false });
    }
  }
  for (const t of allTasks()) {
    if (!t.dueDate) continue;
    push(dayKey(t.dueDate), {
      id: t.id,
      title: t.title,
      color: colorOfTask(t),
      kind: 'task',
      allDay: false,
      time: '',
      marks: priorityMarks(t.priority),
      done: t.status === 'termine',
      remote: t.remote
    });
  }
  return map;
});
function dayInfo(date: Date) {
  return {
    date,
    key: dayKey(date),
    inMonth: date.getMonth() === now.value.getMonth(),
    today: isToday(date),
    weekend: date.getDay() === 0 || date.getDay() === 6,
    entries: dayEntries.value.get(dayKey(date)) ?? [],
    aria: `${cap(DAYS[date.getDay()])} ${date.getDate()} ${MONTHS[date.getMonth()]}, afficher les événements du jour`
  };
}
// Option « glissant » : 5 semaines toujours centrées sur la semaine en cours.
const sliding = computed(() => opts.value.slideToWeek);
const monthDays = computed(() => {
  if (sliding.value) {
    // 5 semaines glissantes : la semaine en cours (lundi → dimanche) au centre,
    // les deux semaines avant et après — peut déborder sur les mois voisins.
    const monday = addDays(now.value, -((now.value.getDay() + 6) % 7));
    return Array.from({ length: 35 }, (_, i) => dayInfo(addDays(monday, -14 + i)));
  }
  const all = monthGrid(now.value);
  // Masque la dernière semaine si elle n'appartient qu'au mois suivant.
  const days = all[35].getMonth() !== now.value.getMonth() ? all.slice(0, 35) : all;
  return days.map(dayInfo);
});
// Hauteur des lignes proportionnelle à la largeur ; les prochains événements remplissent le reste.
const rowHeight = computed(() => {
  const base = monthDays.value.length > 35 ? 33 : 40;
  return Math.round(base * Math.min(1.4, Math.max(0.85, vw.value / 360)));
});
// Widget Mois grand (>= 420 px de large) : les lignes d'événements remplacent les pastilles.
const detailed = computed(() => vw.value >= 420);
// Nombre de lignes d'événements qui tiennent sous le numéro dans une case.
const cellRows = computed(() => Math.max(1, Math.floor((rowHeight.value - (detailed.value ? 18 : 24) - 4) / 14)));
// L'heure n'apparaît que sur les cases très larges (comme dans l'app).
const showCellTime = computed(() => vw.value / 7 >= 90);

/** Durée en jours d'un événement d'une journée entière (endDate = minuit du lendemain, exclusif). */
function allDayLength(e: Event): number {
  return Math.max(1, Math.round((e.endDate.getTime() - e.startDate.getTime()) / 86_400_000));
}

function whenLabel(e: Event): string {
  const d = e.startDate;
  const time = e.allDay ? '' : ` ${fmtTime(d)}`;
  // Événement sur plusieurs jours : la durée est indiquée (ex. « 11 nov. · 3 j »).
  const dur = e.allDay ? allDayLength(e) : 1;
  const suffix = dur > 1 ? ` · ${dur} j` : '';
  if (sameDay(d, now.value) || (e.allDay && d < now.value)) return `auj.${time}${suffix}`;
  if (sameDay(d, addDays(now.value, 1))) return `demain${time}${suffix}`;
  if (d < addDays(now.value, 7)) return `${DAYS[d.getDay()].slice(0, 3)}.${time}${suffix}`;
  const base = `${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
  // Hors de l'année en cours, l'année est ajoutée (ex. « 25 déc. 2027 »).
  const dated = d.getFullYear() !== now.value.getFullYear() ? `${base} ${d.getFullYear()}` : base;
  return `${dated}${suffix}`;
}
// Événements à venir triés par début (bruts) : alimentent le widget Mois et le widget Événements.
const upcomingSorted = computed(() =>
  allEvents().filter((e) => e.endDate > now.value).sort((a, b) => a.startDate.getTime() - b.startDate.getTime())
);
// Catégories proposées par le menu déroulant du widget Événements : dérivées du contenu réel du
// widget (les listes CalDAV de l'utilisateur et « Cet appareil »), jamais codées en dur.
const eventCategories = computed(() => categoryOptions(upcomingSorted.value));
// Widget Événements : filtré par la liste choisie dans son menu déroulant (par widget).
// La liste complète est rendue : le conteneur .evlist scrolle pour afficher le surplus.
const eventsUpcoming = computed(() =>
  upcomingSorted.value
    .filter((e) => matchesCategory(e, eventCat.value))
    .map((e) => ({ id: e.id, title: e.title, color: colorOfEvent(e) as ColorKey, when: whenLabel(e) }))
);
// Message du widget Événements quand la liste est vide (adapté à la liste choisie).
const eventsEmpty = computed(() => {
  const sel = eventCat.value;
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
  if (!live.value || e.button !== 0 || (e.target as HTMLElement).closest('button, select, .grip, .evlist, .tasklist')) return;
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

  // Sous-menu « Liste à afficher » : sources réellement présentes dans les entrées du widget.
  const listItems: MenuEntry[] = (() => {
    if (kind.value === 'month' || kind.value === 'events') {
      // Filtre partagé entre le widget Événements et le widget Mois.
      const current = eventCat.value;
      return [
        { text: 'Tous', checked: !current, action: () => setEventCategory(null) },
        ...eventCategories.value.map((c) => ({
          text: c.label,
          checked: current === c.value,
          action: () => setEventCategory(c.value)
        }))
      ];
    }
    if (kind.value === 'tasks') {
      const current = opts.value.taskCategory;
      return [
        { text: 'Tous', checked: !current, action: () => setTaskCategory(id, null) },
        ...taskCategories.value.map((c) => ({
          text: c.label,
          checked: current === c.value,
          action: () => setTaskCategory(id, c.value)
        }))
      ];
    }
    return [];
  })();

  // Menu « Options » : toutes les options modifiables de ce widget.
  const optionsItems: MenuEntry[] = [
    ...(listItems.length ? [{ text: 'Liste à afficher', items: listItems }] : []),
    ...(kind.value === 'month'
      ? [{ text: 'Centrer le calendrier sur la semaine en cours', checked: opts.value.slideToWeek, action: () => setMonthOpt(id, 'slideToWeek', !opts.value.slideToWeek) }]
      : []),
    {
      text: 'Taille du texte',
      items: [
        { text: 'Très petite', value: 0.8 },
        { text: 'Petite', value: 0.9 },
        { text: 'Normale', value: 1 },
        { text: 'Grande', value: 1.1 },
        { text: 'Très grande', value: 1.25 },
        { text: 'Énorme', value: 1.4 }
      ].map((o) => ({
        text: o.text,
        checked: Math.abs(fontScale.value - o.value) < 0.01,
        action: () => setFontScale(id, o.value)
      }))
    },
    {
      text: 'Taille',
      items: WIDGET_PRESETS[familyOf(kind.value)].map((p) => ({
        text: p.label,
        checked: Math.abs(vw.value - p.size[0]) <= 2 && Math.abs(vh.value - p.size[1]) <= 2,
        action: () => void applyPreset(p.size[0], p.size[1])
      }))
    }
  ];

  const items: MenuEntry[] = [
    ...(entryId ? entryItems(entryId) : []),
    { text: 'Nouvel événement…', action: () => openApp({ date: day, action: 'new-event' }) },
    { text: 'Nouvelle tâche…', action: () => openApp({ date: day, action: 'new-task' }) },
    { item: 'Separator' },
    { text: 'Options', items: optionsItems },
    { item: 'Separator' },
    { text: 'Ouvrir RustyCalendar', action: () => openApp({}) },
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
  /* Échelle de la taille du texte (réglable dans le menu Options), par défaut normale. */
  --fs: 1;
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
  font-size: calc(11px * var(--fs));
  font-weight: 700;
  letter-spacing: 0.04em;
  color: var(--widget-red);
}

.big {
  font-size: calc(36px * var(--fs));
  line-height: calc(38px * var(--fs));
  font-weight: 600;
  letter-spacing: -0.02em;
}

.sub {
  font-size: calc(11.5px * var(--fs));
  line-height: calc(15px * var(--fs));
  color: var(--fg2);
}

.small {
  font-size: calc(11px * var(--fs));
  line-height: calc(14px * var(--fs));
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
  font-size: calc(13px * var(--fs));
  line-height: calc(16px * var(--fs));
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
  font-size: calc(13px * var(--fs));
  line-height: calc(16px * var(--fs));
  font-weight: 600;
}

.ev.past .ev-title {
  color: var(--fg2);
}

.month {
  padding: 16px 16px 14px;
}

/* En-tête : le nom du mois est centré. */
.month-head {
  display: flex;
  justify-content: center;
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
  font-size: calc(10px * var(--fs));
  font-weight: 600;
  color: var(--fg2);
}

/* Grille du calendrier : s'étire pour remplir l'espace disponible. */
.days {
  margin-top: 6px;
  flex: 1;
  min-height: 0;
  grid-auto-rows: 1fr;
}

.mday {
  position: relative;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1px;
}

/* Fond cliquable de la case (bulle / nouvelle entrée). */
.mday-bg {
  position: absolute;
  inset: 0;
  cursor: default;
  border-radius: 10px;
}

.mday-bg:hover {
  background: rgba(127, 127, 127, 0.08);
}

/* Contenu de la case : le numéro et les pastilles/lignes ; les clics traversent vers le fond. */
.mday-body {
  position: relative;
  z-index: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 1px;
  min-width: 0;
  width: 100%;
  pointer-events: none;
}

.mnum {
  width: calc(26px * var(--fs));
  height: calc(24px * var(--fs));
  line-height: calc(24px * var(--fs));
  text-align: center;
  border-radius: 12px;
  font-size: calc(13.5px * var(--fs));
  font-variant-numeric: tabular-nums;
}

.mnum.weekend {
  color: var(--fg2);
}

/* Mode glissant : les jours hors du mois en cours sont clairement estompés,
   pour bien voir où le mois en cours commence et où le suivant commence. */
.mday.out .mnum {
  color: color-mix(in srgb, var(--fg2) 45%, transparent);
  font-weight: 400;
}

.mday.out .mdot,
.mday.out .mline .dot,
.mday.out .mline .ring {
  opacity: 0.45;
}

.mnum.today {
  background: var(--today);
  color: #fff;
  font-weight: 700;
}

/* Pastilles de couleur (widget petit) : une par entrée du jour, à la couleur de l'app. */
.mdots {
  display: flex;
  gap: 3px;
  margin-top: 1px;
}

.mdot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--tc);
}

/* Lignes d'événements (widget grand), calquées sur la vue Mois de l'app. */
.mline {
  pointer-events: auto;
  display: flex;
  align-items: center;
  gap: 3px;
  height: calc(14px * var(--fs));
  padding: 0 3px;
  border-radius: 4px;
  font-size: calc(10.5px * var(--fs));
  line-height: calc(14px * var(--fs));
  width: 100%;
  min-width: 0;
  cursor: pointer;
}

.mline:hover {
  background: rgba(127, 127, 127, 0.12);
}

/* Journée entière : barre teintée, sans point. */
.mline.allday {
  background: var(--tt);
  color: var(--tx);
  font-weight: 500;
}

.mline.allday .dot {
  display: none;
}

.mline .dot {
  width: 5px;
  height: 5px;
}

.ring {
  flex: none;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: transparent;
  border: 1.5px solid var(--tc);
}

.mline.done .ring {
  background: var(--tc);
}

.mline.done .mline-title,
.mline.done .marks {
  color: var(--fg2);
}

.mline.done .mline-title {
  text-decoration: line-through;
}

.mline-title {
  flex: 1;
  min-width: 0;
}

.mline-time {
  flex: none;
  color: var(--fg2);
  font-variant-numeric: tabular-nums;
}

/* Mode glissant : lignes d'événements hors-mois atténuées (texte, heures, « +N »). */
.mday.out .mline-title,
.mday.out .mline-time,
.mday.out .mmore {
  color: color-mix(in srgb, var(--fg2) 45%, transparent);
}

.mday.out .mline.allday {
  background: color-mix(in srgb, var(--tt) 45%, transparent);
  color: color-mix(in srgb, var(--tx) 55%, transparent);
}

.mmore {
  font-size: calc(9.5px * var(--fs));
  line-height: calc(12px * var(--fs));
  font-weight: 500;
  color: var(--fg2);
  padding: 0 3px;
}

/* Case détaillée : numéro plus compact pour laisser la place aux lignes. */
.mday.detailed .mnum {
  width: auto;
  height: calc(16px * var(--fs));
  line-height: calc(16px * var(--fs));
  font-size: calc(11px * var(--fs));
  border-radius: 8px;
  padding: 0 4px;
}

/* Titre du mois (centré dans l'en-tête). */
.mh-title {
  display: flex;
  gap: 6px;
  align-items: baseline;
  min-width: 0;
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
  font-size: calc(12.5px * var(--fs));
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
  font-size: calc(11.5px * var(--fs));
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
  font-size: calc(10.5px * var(--fs));
  color: var(--fg2);
}

/* Liste du widget Événements à venir : remplit la hauteur restante et scrolle quand elle déborde. */
.evlist {
  display: flex;
  flex-direction: column;
  gap: 7px;
  margin-top: 8px;
  min-height: 0;
}

.evlist.scrollable {
  flex: 1;
  overflow-y: auto;
  /* Défilement à la molette conservé, barre masquée pour rester sobre. */
  scrollbar-width: none;
}

.evlist.scrollable::-webkit-scrollbar {
  width: 0;
  display: none;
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
  font-size: calc(12.5px * var(--fs));
  font-weight: 600;
}

/* Liste du widget Tâches : remplit la hauteur restante et scrolle quand elle déborde. */
.tasklist {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-height: 0;
}

.tasklist.scrollable {
  flex: 1;
  overflow-y: auto;
  /* Défilement à la molette conservé, barre masquée pour rester sobre. */
  scrollbar-width: none;
}

.tasklist.scrollable::-webkit-scrollbar {
  width: 0;
  display: none;
}

/* En-tête des widgets Événements/Tâches : titre à gauche, menu déroulant centré, compteur à droite. */
.tasks-head {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: baseline;
  gap: 8px;
}

.head-mid {
  display: flex;
  align-items: baseline;
  justify-self: center;
  min-width: 0;
}

.head-right {
  justify-self: end;
}

.tasks-title {
  font-size: calc(13px * var(--fs));
  font-weight: 700;
}

/* Menu déroulant du widget Événements : filtrer les catégories, style sobre cohérent avec les widgets. */
.ev-cat {
  flex: none;
  max-width: 112px;
  height: calc(22px * var(--fs));
  padding: 0 2px 0 4px;
  font-size: calc(10.5px * var(--fs));
  line-height: calc(20px * var(--fs));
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
  min-height: calc(24px * var(--fs));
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
  font-size: calc(13px * var(--fs));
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
