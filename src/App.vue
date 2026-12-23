<template>
  <!-- Fenêtre widget (bureau Windows) -->
  <div v-if="widgetInfo" class="widget-root">
    <DesktopWidget
      :kind="widgetInfo.kind"
      :widget-id="widgetInfo.id"
      :preview="!widgetInfo.id"
    />
  </div>

  <!-- Application -->
  <div v-else class="shell">
    <AppSidebar
      v-if="sidebarOpen"
      :cursor="cursor"
      :selected="selected"
      @pick="pickDay"
      @shift="shiftMonth"
      @add-account="openAccount(null)"
      @edit-account="openAccount"
      @new-entry="(d) => openNew(d)"
    />

    <main class="main">
      <UpdateBanner
        v-if="update && !updateDismissed"
        :version="update.version"
        :installing="updateInstalling"
        :progress="updateProgress"
        @install="doInstall"
        @dismiss="updateDismissed = true"
      />
      <AppToolbar
        :view="view"
        @toggle-sidebar="sidebarOpen = !sidebarOpen"
        @set-view="setView"
        @new-entry="openSheet"
        @open-gallery="openGallery"
      />
      <PeriodHeader v-if="view !== 'reminders'" :view="view" :cursor="cursor" @prev="step(-1)" @next="step(1)" @today="goToday" />

      <MonthView
        v-if="view === 'month'"
        :cursor="cursor"
        :selected="selected"
        @select="(d) => (selected = d)"
        @open-day="openDay"
        @open-detail="(t) => (detail = t)"
        @new-entry="(d) => openNew(d)"
      />
      <YearView
        v-else-if="view === 'year'"
        :cursor="cursor"
        :selected="selected"
        @open-day="openDay"
        @open-month="openMonth"
        @new-entry="(d) => openNew(d)"
      />
      <RemindersView v-else-if="view === 'reminders'" @open-detail="(t) => (detail = t)" />
      <div v-else class="day">
        <EventList :day="cursor" @open-detail="(t) => (detail = t)" @new-at="(at) => openNew(at, at)" />
        <TaskList :day="cursor" @open-detail="(t) => (detail = t)" />
      </div>
    </main>

    <EntryDetail v-if="detail" :target="detail" @close="detail = null" @edit="openEdit" @toast="showToast" />
    <EntrySheet
      v-if="sheetOpen"
      :day="selected"
      :edit="sheetEdit"
      :kind="sheetKind"
      :at="sheetAt"
      @close="sheetOpen = false"
      @added="onAdded"
    />
    <AccountSheet v-if="accountSheet" :account="accountSheet.account" @close="accountSheet = null" @toast="showToast" />
    <WidgetGallery v-if="galleryOpen" @close="galleryOpen = false" @toast="showToast" />
    <AppToast :message="toast" />
  </div>
</template>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue';
import type { DetailTarget, ViewMode } from './types';
import { addDays, addMonths, isToday, startOfDay } from './dates';
import { findEvent, findTask, loadAll, startSync } from './store';
import { onEvent } from './platform';
import { cal, type Account } from './calendars';
import type { Update } from '@tauri-apps/plugin-updater';
import { startAutoSync } from './caldav';
import { findUpdate, installUpdate } from './updates';
import { toastBus } from './notify';
import UpdateBanner from './components/UpdateBanner.vue';
import { currentWidget, restoreWidgets } from './widgets';
import AppSidebar from './components/AppSidebar.vue';
import AppToolbar from './components/AppToolbar.vue';
import PeriodHeader from './components/PeriodHeader.vue';
import MonthView from './components/MonthView.vue';
import EventList from './components/EventList.vue';
import TaskList from './components/TaskList.vue';
import EntryDetail from './components/EntryDetail.vue';
import EntrySheet from './components/EntrySheet.vue';
import WidgetGallery from './components/WidgetGallery.vue';
import DesktopWidget from './components/DesktopWidget.vue';
import AppToast from './components/AppToast.vue';
import AccountSheet from './components/AccountSheet.vue';
import YearView from './components/YearView.vue';
import RemindersView from './components/RemindersView.vue';

void loadAll();
startSync();

const widgetInfo = currentWidget();
if (widgetInfo) document.documentElement.classList.add('widget-mode');

// ---------- État de l'interface ----------
const view = ref<ViewMode>('day'); // Comme avant la refonte, l'app s'ouvre sur aujourd'hui
const cursor = ref(startOfDay(new Date()));
const selected = ref(startOfDay(new Date()));
const sidebarOpen = ref(true);
const detail = ref<DetailTarget | null>(null);
const sheetOpen = ref(false);
const sheetEdit = ref<{ kind: 'event' | 'task'; id: string } | null>(null);
const sheetKind = ref<'event' | 'task'>('event');
const sheetAt = ref<Date | null>(null);
const accountSheet = ref<{ account: Account | null } | null>(null);
const galleryOpen = ref(false);
const toast = ref<string | null>(null);

// ---------- Mise à jour de l'application ----------
// shallowRef : Update est une classe (champs privés), un ref profond la déformerait.
const update = shallowRef<Update | null>(null);
const updateDismissed = ref(false);
const updateInstalling = ref(false);
const updateProgress = ref(0);

async function doInstall() {
  if (!update.value) return;
  updateInstalling.value = true;
  updateProgress.value = 0;
  try {
    // L'installateur remplace l'app et relance RustyCalendar tout seul.
    await installUpdate(update.value, (p) => (updateProgress.value = p));
  } catch (e) {
    updateInstalling.value = false;
    showToast(`Échec de la mise à jour : ${e instanceof Error ? e.message : String(e)}`);
  }
}

let toastTimer = 0;
function showToast(message: string) {
  toast.value = message;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => (toast.value = null), message.length > 60 ? 5000 : 3000);
}
// Messages venus de la synchronisation CalDAV (conflit, erreur d'écriture…).
watch(
  () => toastBus.seq,
  () => showToast(toastBus.message)
);

function setView(next: ViewMode) {
  if (next === 'day') cursor.value = selected.value;
  view.value = next;
  detail.value = null;
}

function step(direction: number) {
  if (view.value === 'year') {
    cursor.value = addMonths(cursor.value, direction * 12);
    return;
  }
  if (view.value === 'month') {
    cursor.value = addMonths(cursor.value, direction);
    return;
  }
  // Comme avant la refonte : pas de jour précédent quand on est sur aujourd'hui.
  if (direction < 0 && isToday(cursor.value)) return;
  cursor.value = addDays(cursor.value, direction);
  selected.value = cursor.value;
}

function goToday() {
  cursor.value = startOfDay(new Date());
  selected.value = cursor.value;
}

function shiftMonth(months: number) {
  const next = addMonths(cursor.value, months);
  cursor.value = next;
  if (view.value === 'day') selected.value = next;
}

function pickDay(date: Date) {
  selected.value = date;
  cursor.value = date;
}

function openDay(date: Date) {
  selected.value = date;
  cursor.value = date;
  view.value = 'day';
  detail.value = null;
}

function openSheet() {
  detail.value = null;
  galleryOpen.value = false;
  sheetEdit.value = null;
  sheetKind.value = 'event';
  sheetAt.value = null;
  sheetOpen.value = true;
}

/** Création sur un jour donné (double-clic, clic droit d'un widget), éventuellement à une heure précise. */
function openNew(day: Date, at: Date | null = null, kind: 'event' | 'task' = 'event') {
  selected.value = startOfDay(day);
  if (view.value === 'day') cursor.value = selected.value;
  detail.value = null;
  galleryOpen.value = false;
  accountSheet.value = null;
  sheetEdit.value = null;
  sheetKind.value = kind;
  sheetAt.value = at;
  sheetOpen.value = true;
}

function openMonth(date: Date) {
  cursor.value = date;
  view.value = 'month';
  detail.value = null;
}

function openEdit(target: { kind: 'event' | 'task'; id: string }) {
  detail.value = null;
  galleryOpen.value = false;
  sheetEdit.value = target;
  sheetOpen.value = true;
}

function openAccount(id: string | null) {
  detail.value = null;
  sheetOpen.value = false;
  galleryOpen.value = false;
  accountSheet.value = { account: id ? (cal.accounts.find((a) => a.id === id) ?? null) : null };
}

function openGallery() {
  detail.value = null;
  sheetOpen.value = false;
  galleryOpen.value = true;
}

function onAdded(message: string, day: Date) {
  sheetOpen.value = false;
  selected.value = startOfDay(day);
  cursor.value = selected.value;
  showToast(message);
}

// ---------- Ordres venus d'un widget (Rust : commande show_main) ----------
interface NavigatePayload {
  view: string | null;
  date: string | null;
  entry: string | null;
  /** show (défaut), new-event, new-task, edit, delete */
  action: string | null;
}

function parseDay(value: string | null): Date | null {
  if (!value) return null;
  const [y, m, d] = value.split('-').map(Number);
  return y && m && d ? new Date(y, m - 1, d) : null;
}

let unlisten: (() => void) | null = null;
onMounted(async () => {
  if (widgetInfo) return;
  unlisten = await onEvent<NavigatePayload>('navigate', (p) => {
    const day = parseDay(p.date);
    // Clic droit d'un widget : « Nouvel événement… », « Nouvelle tâche… »
    if (p.action === 'new-event' || p.action === 'new-task') {
      openNew(day ?? startOfDay(new Date()), null, p.action === 'new-task' ? 'task' : 'event');
      return;
    }
    if (day) openDay(day);
    else if (p.view === 'day') openDay(startOfDay(new Date()));
    if (!p.entry) return;
    const kind = findEvent(p.entry) ? 'event' : findTask(p.entry) ? 'task' : null;
    if (!kind) return;
    accountSheet.value = null;
    sheetOpen.value = false;
    if (p.action === 'edit') openEdit({ kind, id: p.entry });
    else detail.value = { kind, id: p.entry, confirm: p.action === 'delete' };
  });
  // Calendriers CalDAV : au lancement, puis toutes les 15 minutes (fenêtre principale seulement).
  startAutoSync();
  await restoreWidgets();
  // Mises à jour : vérification silencieuse au lancement (pas en mode dev).
  if (!import.meta.env.DEV) void findUpdate().then((u) => (update.value = u));
});
onBeforeUnmount(() => unlisten?.());
</script>

<style scoped>
.shell {
  height: 100%;
  display: flex;
  overflow: hidden;
}

.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.day {
  flex: 1;
  min-height: 0;
  display: flex;
}

.widget-root {
  height: 100%;
}
</style>
