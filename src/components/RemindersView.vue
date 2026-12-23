<template>
  <!-- Vue Rappels : inspirée de l'app Rappels d'Apple, adaptée à une interface PC.
       Accueil : mosaïque de listes intelligentes + sections par source (cet appareil, comptes CalDAV),
       avec sections repliables. Clic sur une liste ou une mosaïque : écran liste dédié. -->
  <section class="reminders" aria-label="Rappels">
    <!-- ---------- Accueil ---------- -->
    <template v-if="!selection">
      <header class="home-head">
        <h2>Rappels</h2>
        <p class="count">{{ countLabel }}</p>
      </header>

      <!-- Mosaïque des listes intelligentes, personnalisable :
           masquer une liste via sa croix, la retrouver via le bouton « + » -->
      <div class="tiles">
        <div v-for="t in tiles" :key="t.key" class="tile-wrap">
          <button type="button" class="tile" :style="{ background: t.bg }" @click="select({ kind: 'smart', key: t.key, label: t.label })">
            <span class="tile-top">
            <!-- Icônes selon la liste -->
            <svg v-if="t.key === 'today'" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.8" aria-hidden="true">
              <rect x="3.5" y="5" width="17" height="15.5" rx="3" />
              <path d="M3.5 10h17M8 5v2.5M16 5v2.5" stroke-linecap="round" />
            </svg>
            <svg v-else-if="t.key === 'scheduled'" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.8" aria-hidden="true">
              <rect x="3.5" y="5" width="17" height="15.5" rx="3" />
              <path d="M7 12h2.5M11.5 12h2.5M16 12h2.5M7 16h2.5M11.5 16h2.5M16 16h2.5" stroke-linecap="round" />
            </svg>
            <svg v-else-if="t.key === 'all'" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.8" aria-hidden="true">
              <path d="M4 13.5 6.5 6.5h11L20 13.5v5a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5z" stroke-linejoin="round" />
              <path d="M4 13.5h5l1.5 2h3l1.5-2h5" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
            <svg v-else-if="t.key === 'urgent'" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.8" aria-hidden="true">
              <circle cx="12" cy="13.5" r="8" />
              <path d="M12 9.5v4.5l3 2M5.5 4.5 4 6M18.5 4.5 20 6" stroke-linecap="round" />
            </svg>
            <svg v-else-if="t.key === 'done'" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2.2" aria-hidden="true">
              <path d="M5 13l4.5 4.5L19 6.5" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
            <svg v-else width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.8" aria-hidden="true">
              <rect x="3.5" y="5" width="17" height="15.5" rx="3" />
              <path d="M8 14h8" stroke-linecap="round" />
            </svg>
              <span class="tile-count">{{ t.count }}</span>
            </span>
            <span class="tile-label">{{ t.label }}</span>
          </button>
          <button type="button" class="tile-hide" :aria-label="`Masquer « ${t.label} »`" title="Masquer cette liste" @click="hideTile(t.key)">
            <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M1.5 1.5 8.5 8.5M8.5 1.5 1.5 8.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
          </button>
        </div>
        <div class="tile-wrap add-wrap">
          <button type="button" class="tile tile-add" :aria-expanded="addOpen" aria-label="Ajouter une liste masquée" @click="addOpen = !addOpen">
            <span class="tile-top">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 5v14M5 12h14" stroke-linecap="round" /></svg>
            </span>
            <span class="tile-label">Ajouter une liste</span>
          </button>
          <div v-if="addOpen" class="add-menu" role="menu" aria-label="Listes masquées">
            <p v-if="hiddenTiles.length === 0" class="add-empty">Toutes les listes sont affichées.</p>
            <button v-for="h in hiddenTiles" :key="h.key" type="button" role="menuitem" @click="showTile(h.key)">{{ labelOf(h) }}</button>
          </div>
        </div>
      </div>

      <!-- Sections par source : cet appareil puis comptes CalDAV, repliables -->
      <section v-for="src in sources" :key="src.key" class="source">
        <button type="button" class="src-head" :aria-expanded="isOpen(src.key)" @click="toggleSource(src.key)">
          <h3>{{ src.title }}</h3>
          <svg class="chev" :class="{ open: isOpen(src.key) }" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
            <path d="M4 6l4 4 4-4" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>
        <div v-if="isOpen(src.key)" class="src-body">
          <button
            v-for="l in src.lists"
            :key="l.key"
            type="button"
            class="list-row"
            @click="select({ kind: 'source', key: l.key, label: l.name })"
          >
            <span class="list-icon" aria-hidden="true">
              <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
                <path d="M4.5 3.5h8M4.5 7h8M4.5 10.5h8" />
                <circle cx="2" cy="3.5" r="0.9" fill="currentColor" stroke="none" />
                <circle cx="2" cy="7" r="0.9" fill="currentColor" stroke="none" />
                <circle cx="2" cy="10.5" r="0.9" fill="currentColor" stroke="none" />
              </svg>
            </span>
            <span class="list-name">{{ l.name }}</span>
            <span class="list-count">{{ l.count }}</span>
            <svg class="chev-right" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
              <path d="M6 4l4 4-4 4" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
          </button>
        </div>
      </section>

    </template>

    <!-- ---------- Écran liste (mosaïque ou section sélectionnés) ---------- -->
    <template v-else>
      <header class="list-head">
        <button type="button" class="back" aria-label="Retour aux rappels" @click="selection = null">
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
            <path d="M10 3.5 5.5 8l4.5 4.5" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>
        <h2>{{ selection.label }}</h2>
        <span class="count">{{ selectedTasks.length }}</span>
      </header>
      <p v-if="selectedTasks.length === 0" class="empty">Aucune tâche dans cette liste</p>
      <div v-for="t in selectedTasks" :key="t.id" class="task" :class="'t-' + colorOfTask(t)">
        <button
          type="button"
          class="check"
          :class="{ done: t.status === 'termine' }"
          :aria-pressed="t.status === 'termine'"
          :aria-label="(t.status === 'termine' ? 'Marquer comme non terminée : ' : 'Marquer comme terminée : ') + t.title"
          @click="toggleTask(t.id)"
        >
          <svg v-if="t.status === 'termine'" width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M2 5.2l2 2L8 3" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>
        <div class="body">
          <button type="button" class="title" :class="{ done: t.status === 'termine' }" @click="openTask(t, $event)">
            <span class="marks">{{ priorityMarks(t.priority) }}</span> {{ t.title || 'Sans titre' }}
          </button>
          <p v-if="t.dueDate || t.description" class="desc">
            <span v-if="t.dueDate">{{ fmtDay(t.dueDate) }}</span>
            <span v-if="t.dueDate && t.description"> · </span>
            <span v-if="t.description">{{ t.description }}</span>
          </p>
        </div>
      </div>
    </template>
  </section>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue';
import type { DetailTarget, Task } from '../types';
import { addDays, cap, fmtTime, sameDay, startOfDay } from '../dates';
import { allTasks, priorityMarks, toggleTask, upcomingEvents } from '../store';
import { colorOfTask } from '../labels';
import { cal } from '../calendars';

const emit = defineEmits<{ 'open-detail': [target: DetailTarget] }>();

const today = startOfDay(new Date());
const tomorrow = addDays(today, 1);

const countLabel = computed(() => {
  const tasks = allTasks();
  const events = upcomingEvents();
  const todo = tasks.filter((t) => t.status !== 'termine').length;
  const parts: string[] = [];
  if (todo > 0) parts.push(`${todo} ${todo > 1 ? 'tâches' : 'tâche'} à faire`);
  if (events.length > 0) parts.push(`${events.length} ${events.length > 1 ? 'événements' : 'événement'} à venir`);
  return parts.length ? parts.join(' · ') : 'Rien de prévu';
});

// ---------- Listes intelligentes (mosaïque) ----------

type SmartKey = 'today' | 'scheduled' | 'all' | 'urgent' | 'done' | 'undated';

interface Tile {
  key: SmartKey;
  label: string;
  bg: string;
  count: number;
}

function smartTasks(key: SmartKey): Task[] {
  const tasks = allTasks();
  const todo = tasks.filter((t) => t.status !== 'termine');
  switch (key) {
    case 'today':
      return todo.filter((t) => t.dueDate !== null && sameDay(startOfDay(t.dueDate), today));
    case 'scheduled':
      return todo.filter((t) => t.dueDate !== null);
    case 'all':
      return todo;
    case 'urgent':
      return todo.filter((t) => t.priority === 'haute');
    case 'done':
      return tasks.filter((t) => t.status === 'termine');
    case 'undated':
      return todo.filter((t) => t.dueDate === null);
  }
}

const ALL_SMART_KEYS: SmartKey[] = ['today', 'scheduled', 'all', 'urgent', 'done', 'undated'];

interface TileDef {
  key: SmartKey;
  label: string;
  bg: string;
  list: (todo: Task[], tasks: Task[]) => Task[];
}

/** Listes disponibles : la mosaïque affiche celles qui ne sont pas masquées. */
const TILE_DEFS: TileDef[] = [
  { key: 'today', label: 'Aujourd\u2019hui', bg: 'linear-gradient(135deg, #6cb2ee, #3d7fd4)', list: (todo) => todo.filter((t) => t.dueDate !== null && sameDay(startOfDay(t.dueDate!), today)) },
  { key: 'scheduled', label: 'Planifi\u00e9es', bg: 'linear-gradient(135deg, #e08a8a, #c26767)', list: (todo) => todo.filter((t) => t.dueDate !== null) },
  { key: 'all', label: 'Toutes', bg: 'linear-gradient(135deg, #55555a, #3a3a3e)', list: (todo) => todo },
  { key: 'urgent', label: 'Urgentes', bg: 'linear-gradient(135deg, #e58aa2, #d16884)', list: (todo) => todo.filter((t) => t.priority === 'haute') },
  { key: 'done', label: 'Termin\u00e9es', bg: 'linear-gradient(135deg, #9a9ea6, #7c8088)', list: (_todo, tasks) => tasks.filter((t) => t.status === 'termine') },
  { key: 'undated', label: 'Sans \u00e9ch\u00e9ance', bg: 'linear-gradient(135deg, #e2b269, #c98f3e)', list: (todo) => todo.filter((t) => t.dueDate === null) }
];

// Les listes masquées sont mémorisées sur cet appareil (localStorage).
const HIDDEN_KEY = 'rustycalendar_reminder_hidden_tiles';

function readHidden(): SmartKey[] {
  try {
    const raw = JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? '[]');
    if (!Array.isArray(raw)) return [];
    return raw.filter((k): k is SmartKey => ALL_SMART_KEYS.includes(k));
  } catch {
    return [];
  }
}

const hidden = ref<SmartKey[]>(readHidden());
const addOpen = ref(false);

const saveHidden = (): void => localStorage.setItem(HIDDEN_KEY, JSON.stringify(hidden.value));

function hideTile(key: SmartKey): void {
  if (!hidden.value.includes(key)) hidden.value.push(key);
  saveHidden();
  addOpen.value = false;
}

function showTile(key: SmartKey): void {
  hidden.value = hidden.value.filter((k) => k !== key);
  saveHidden();
  addOpen.value = false;
}

// Le menu se referme au clic en dehors ou sur Échap, comme un vrai menu.
function closeAddOutside(event: Event): void {
  const target = event.target as Element | null;
  if (!target?.closest('.add-wrap')) addOpen.value = false;
}

function closeAddOnKey(event: KeyboardEvent): void {
  if (event.key === 'Escape') addOpen.value = false;
}

onMounted(() => {
  document.addEventListener('pointerdown', closeAddOutside);
  document.addEventListener('keydown', closeAddOnKey);
});

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', closeAddOutside);
  document.removeEventListener('keydown', closeAddOnKey);
});

const labelOf = (key: SmartKey): string => TILE_DEFS.find((d) => d.key === key)?.label ?? key;
const hiddenTiles = computed<SmartKey[]>(() => ALL_SMART_KEYS.filter((k) => hidden.value.includes(k)));

const tiles = computed<Tile[]>(() => {
  const tasks = allTasks();
  const todo = tasks.filter((t) => t.status !== 'termine');
  return TILE_DEFS.filter((d) => !hidden.value.includes(d.key)).map((d) => ({
    key: d.key,
    label: d.label,
    bg: d.bg,
    count: d.list(todo, tasks).length
  }));
});

// ---------- Sections par source ----------

interface SourceList {
  key: string;
  name: string;
  tasks: Task[];
  count: number;
}

interface Source {
  key: string;
  title: string;
  lists: SourceList[];
}

/** « Cet appareil » puis chaque compte CalDAV ; une ligne par calendrier de tâches. */
const sources = computed<Source[]>(() => {
  const all = allTasks();
  const openCount = (ts: Task[]) => ts.filter((t) => t.status !== 'termine').length;
  const out: Source[] = [];
  const local = all.filter((t) => !t.remote);
  if (cal.localVisible) {
    out.push({ key: 'local', title: 'Cet appareil', lists: [{ key: 'local', name: 'Toutes les t\u00e2ches', tasks: local, count: openCount(local) }] });
  }
  for (const a of cal.accounts) {
    const lists: SourceList[] = a.calendars
      .filter((c) => c.enabled && c.components.includes('VTODO'))
      .map((c) => {
        const tasks = all.filter((t) => t.remote && t.remote.accountId === a.id && t.remote.calendarUrl === c.url);
        return { key: `${a.id}|${c.url}`, name: c.name, tasks, count: openCount(tasks) };
      });
    if (lists.length) out.push({ key: a.id, title: a.label, lists });
  }
  return out;
});

// Sections repliables (ouvertes par défaut).
const closed = reactive<Record<string, boolean>>({});
const isOpen = (key: string): boolean => closed[key] !== true;
const toggleSource = (key: string): void => {
  closed[key] = !closed[key];
};

// ---------- Sélection d'une liste ----------

interface Selection {
  kind: 'smart' | 'source';
  key: string;
  label: string;
}

const selection = ref<Selection | null>(null);
const select = (s: Selection): void => {
  selection.value = s;
};

const PRIO_RANK: Record<string, number> = { haute: 3, moyenne: 2, basse: 1 };

function sortTasks(list: Task[], doneLast: boolean): Task[] {
  return [...list].sort((a, b) => {
    const da = a.status === 'termine' ? 1 : 0;
    const db = b.status === 'termine' ? 1 : 0;
    if (doneLast && da !== db) return da - db;
    if (a.dueDate && b.dueDate) return a.dueDate.getTime() - b.dueDate.getTime();
    if (!a.dueDate && b.dueDate) return 1;
    if (a.dueDate && !b.dueDate) return -1;
    return PRIO_RANK[b.priority] - PRIO_RANK[a.priority] || a.title.localeCompare(b.title, 'fr');
  });
}

const selectedTasks = computed<Task[]>(() => {
  const sel = selection.value;
  if (!sel) return [];
  if (sel.kind === 'smart') return sortTasks(smartTasks(sel.key as SmartKey), sel.key === 'done');
  for (const s of sources.value) {
    for (const l of s.lists) {
      if (l.key === sel.key) return sortTasks(l.tasks, false);
    }
  }
  return [];
});

/** « 20 déc. » ou « demain 14 h 30 » pour la sous-ligne d'une tâche. */
function fmtDay(d: Date): string {
  const t = fmtTime(d);
  if (sameDay(startOfDay(d), today)) return `aujourd\u2019hui${t}`;
  if (sameDay(startOfDay(d), tomorrow)) return `demain${t}`;
  return cap(d.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' }));
}

// ---------- Actions ----------

/** Fiche de détail ancrée à côté de la ligne cliquée. */
function anchorOf(e: MouseEvent) {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
}

function openTask(t: Task, e: MouseEvent) {
  emit('open-detail', { kind: 'task', id: t.id, anchor: anchorOf(e) });
}

</script>

<style scoped>
.reminders {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 16px 24px 40px;
}

.home-head,
.list-head {
  max-width: 860px;
  margin: 0 auto;
}

.home-head {
  padding-bottom: 10px;
}

.list-head {
  display: flex;
  gap: 10px;
  align-items: center;
  padding-bottom: 10px;
}

h2 {
  font-size: 22px;
  line-height: 28px;
  font-weight: 700;
  color: var(--accent, #3b82f6);
}

.list-head h2 {
  flex: 1;
  min-width: 0;
  color: var(--fg);
}

.count {
  margin-top: 2px;
  font-size: 12px;
  color: var(--fg2);
}

.list-head .count {
  margin-top: 0;
  font-size: 15px;
  font-weight: 600;
}

/* ---------- Mosaïque ---------- */

.tiles {
  max-width: 860px;
  margin: 0 auto 18px;
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
}

.tile {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  height: 92px;
  padding: 10px 12px;
  border-radius: 16px;
  color: #fff;
  text-align: left;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.12);
  transition: transform 0.12s ease, box-shadow 0.12s ease;
}

.tile:hover {
  transform: translateY(-1px);
  box-shadow: 0 3px 8px rgba(0, 0, 0, 0.18);
}

.tile-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
}

.tile-count {
  font-size: 22px;
  line-height: 24px;
  font-weight: 700;
}

.tile-label {
  font-size: 14px;
  line-height: 18px;
  font-weight: 600;
}

/* Masquage/ajout de listes */

.tile-wrap {
  position: relative;
}

.tile-wrap .tile {
  width: 100%;
}

.tile-hide {
  position: absolute;
  top: 6px;
  right: 6px;
  width: 18px;
  height: 18px;
  display: none;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  background: rgba(0, 0, 0, 0.25);
  color: #fff;
  opacity: 0;
  transition: opacity 0.12s ease, background 0.12s ease;
}

.tile-wrap:hover .tile-hide,
.tile-hide:focus-visible {
  display: flex;
  opacity: 1;
}

.tile-hide:hover {
  background: rgba(0, 0, 0, 0.45);
}

.tile-add {
  height: 92px;
  border: 1.5px dashed var(--line, rgba(255, 255, 255, 0.25));
  background: transparent;
  color: var(--fg2, #9ca3af);
  box-shadow: none;
}

.tile-add:hover {
  border-color: var(--accent, #3b82f6);
  color: var(--accent, #3b82f6);
  box-shadow: none;
}

.add-wrap .add-menu {
  position: absolute;
  top: calc(92px + 4px);
  left: 0;
  right: 0;
  z-index: 30;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 6px;
  border-radius: 12px;
  background: var(--panel, #1f2126);
  border: 1px solid var(--line, rgba(255, 255, 255, 0.12));
  box-shadow: 0 8px 20px rgba(0, 0, 0, 0.35);
}

.add-menu button {
  display: flex;
  align-items: center;
  padding: 7px 10px;
  border-radius: 8px;
  font-size: 13px;
  font-weight: 600;
  color: var(--fg, inherit);
  text-align: left;
}

.add-menu button:hover {
  background: var(--line, rgba(255, 255, 255, 0.08));
}

.add-menu .add-empty {
  padding: 6px 10px;
  font-size: 12px;
  color: var(--fg2, #9ca3af);
}

/* ---------- Sections ---------- */

.source {
  max-width: 860px;
  margin: 0 auto 6px;
}

.src-head {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 4px;
  border-radius: 8px;
}

.src-head h3 {
  font-size: 17px;
  line-height: 22px;
  font-weight: 700;
}

.chev {
  flex: none;
  color: var(--fg2);
  transition: transform 0.15s ease;
}

.chev.open {
  transform: rotate(180deg);
}

.src-body {
  margin-bottom: 6px;
}

.list-row {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 8px;
  border-radius: 10px;
}

.list-row:hover {
  background: var(--line);
}

.list-icon {
  flex: none;
  width: 26px;
  height: 26px;
  border-radius: 8px;
  background: var(--accent-soft, rgba(59, 130, 246, 0.18));
  color: var(--accent, #3b82f6);
  display: flex;
  align-items: center;
  justify-content: center;
}

.list-name {
  flex: 1;
  min-width: 0;
  font-size: 14px;
  line-height: 18px;
  text-align: left;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.list-count {
  flex: none;
  font-size: 13px;
  color: var(--fg2);
}

.chev-right {
  flex: none;
  color: var(--fg2);
}

/* ---------- Lignes de tâches ---------- */

.task {
  max-width: 860px;
  margin: 0 auto;
  display: flex;
  gap: 10px;
  align-items: flex-start;
  padding: 7px 8px;
  border-radius: 8px;
}

.task:hover {
  background: var(--line);
}

.check {
  flex: none;
  margin-top: 1px;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  border: 1.5px solid var(--tc);
  display: flex;
  align-items: center;
  justify-content: center;
}

.check.done {
  background: var(--tc);
}

.dot {
  flex: none;
  margin-top: 5px;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--tc);
}

.body {
  flex: 1;
  min-width: 0;
}

.title {
  display: block;
  width: 100%;
  text-align: left;
  font-size: 13px;
  line-height: 18px;
}

.marks {
  font-weight: 700;
  color: var(--tx);
}

.title.done,
.title.done .marks {
  color: var(--fg2);
}

.title.done {
  text-decoration: line-through;
}

.title.allDay {
  font-weight: 600;
}

.desc {
  margin-top: 1px;
  font-size: 11.5px;
  line-height: 15px;
  color: var(--fg2);
}

.back {
  flex: none;
  width: 32px;
  height: 32px;
  border-radius: 50%;
  border: 1px solid var(--line);
  color: var(--fg2);
  display: flex;
  align-items: center;
  justify-content: center;
}

.back:hover {
  color: var(--fg);
  background: var(--line);
}

.empty {
  max-width: 860px;
  margin: 60px auto 0;
  text-align: center;
  color: var(--fg2);
}
</style>