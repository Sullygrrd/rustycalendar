<template>
  <div class="backdrop" @mousedown.self="emit('close')">
    <form class="sheet" role="dialog" aria-modal="true" aria-labelledby="sheet-title" @submit.prevent="submit">
      <h2 id="sheet-title">{{ heading }}</h2>
      <div v-if="!existing" class="segmented wide" role="group" aria-label="Type d'entrée">
        <button type="button" :aria-pressed="kind === 'event'" @click="kind = 'event'">Événement</button>
        <button type="button" :aria-pressed="kind === 'task'" @click="kind = 'task'">Tâche</button>
      </div>

      <!-- Calendrier : « Sur cet appareil » ou un calendrier CalDAV (phase 3) -->
      <div v-if="calendarOptions.length > 1 || existing?.remote" class="group">
        <div class="row">
          <label for="f-cal">Calendrier</label>
          <select id="f-cal" v-model="target" :disabled="!!existing">
            <option v-for="o in calendarOptions" :key="o.value" :value="o.value">{{ o.label }}</option>
          </select>
        </div>
      </div>

      <div class="group">
        <input ref="titleInput" v-model="title" type="text" class="title" required aria-label="Titre (obligatoire)" :placeholder="kind === 'event' ? 'Ex : Réunion équipe' : 'Ex : Préparer le projet'" />
        <input v-if="kind === 'event'" v-model="location" type="text" class="plain" aria-label="Lieu" placeholder="Lieu (optionnel)" />
      </div>

      <div v-if="kind === 'event'" class="group">
        <div class="row">
          <label for="f-allday">Toute la journée</label>
          <input id="f-allday" v-model="allDay" type="checkbox" class="switch" role="switch" />
        </div>
        <div class="row">
          <label for="f-start">Début</label>
          <input v-if="allDay" id="f-start" v-model="startDay" type="date" required />
          <input v-else id="f-start" v-model="start" type="datetime-local" required />
        </div>
        <div class="row">
          <label for="f-end">Fin</label>
          <input v-if="allDay" id="f-end" v-model="endDay" type="date" :min="startDay" />
          <input v-else id="f-end" v-model="end" type="datetime-local" :min="start" />
        </div>
      </div>

      <div v-else class="group">
        <div v-if="isRemote" class="row">
          <label for="f-hasdue">Échéance</label>
          <input id="f-hasdue" v-model="hasDue" type="checkbox" class="switch" role="switch" />
        </div>
        <div v-if="hasDue || !isRemote" class="row">
          <label for="f-due">{{ isRemote ? 'Date' : 'Échéance' }}</label>
          <input id="f-due" v-model="due" type="datetime-local" required />
        </div>
        <div class="row">
          <span id="l-prio">Priorité</span>
          <div class="segmented small" role="group" aria-labelledby="l-prio">
            <button v-for="p in PRIORITIES" :key="p" type="button" :aria-pressed="priority === p" @click="priority = p">{{ PRIORITY_LABEL[p] }}</button>
          </div>
        </div>
        <div class="row">
          <label for="f-status">Statut</label>
          <select id="f-status" v-model="status">
            <option v-for="(label, value) in STATUS_LABEL" :key="value" :value="value">{{ label }}</option>
          </select>
        </div>
        <div class="row">
          <label for="f-type">Type</label>
          <select id="f-type" v-model="taskType">
            <option v-for="(label, value) in TASK_TYPE_LABEL" :key="value" :value="value">{{ label }}</option>
          </select>
        </div>
      </div>

      <div class="group">
        <textarea v-model="description" rows="3" aria-label="Description" placeholder="Description (optionnel)" />
      </div>

      <p v-if="error" class="error" role="alert">{{ error }}</p>

      <div class="actions">
        <button type="button" class="btn" @click="emit('close')">Annuler</button>
        <button type="submit" class="btn-primary" :disabled="!canSubmit || busy">{{ submitLabel }}</button>
      </div>
    </form>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import type { Event, Priorite, RemoteRef, Task, TaskStatus, TaskType } from '../types';
import { addDays, dayKey, toInputValue } from '../dates';
import { addEvent, addTask, findEvent, findTask, updateEvent, updateTask } from '../store';
import { writableCalendars } from '../calendars';
import { errorMessage, eventInput, saveRemote, taskInput } from '../caldav';
import { PRIORITY_LABEL, STATUS_LABEL, TASK_TYPE_LABEL } from '../labels';

const props = defineProps<{
  day: Date;
  edit?: { kind: 'event' | 'task'; id: string } | null;
  /** Type proposé à l'ouverture (clic droit d'un widget : « Nouvelle tâche… »). */
  kind?: 'event' | 'task';
  /** Heure de début proposée (double-clic dans la grille de la vue Jour). */
  at?: Date | null;
}>();
const emit = defineEmits<{ close: []; added: [message: string, day: Date] }>();

const PRIORITIES: Priorite[] = ['basse', 'moyenne', 'haute'];
const LOCAL = 'local';
const LAST_CALENDAR_KEY = 'rustycalendar_sheet_calendar';
const at = (hours: number) => toInputValue(new Date(props.day.getFullYear(), props.day.getMonth(), props.day.getDate(), hours));
const atPlus = (minutes: number) => (props.at ? toInputValue(new Date(props.at.getTime() + minutes * 60_000)) : '');

// Entrée modifiée (Q9). Absente : création.
const existing: Event | Task | null = props.edit
  ? ((props.edit.kind === 'event' ? findEvent(props.edit.id) : findTask(props.edit.id)) ?? null)
  : null;
const existingEvent = props.edit?.kind === 'event' ? (existing as Event | null) : null;
const existingTask = props.edit?.kind === 'task' ? (existing as Task | null) : null;

const kind = ref<'event' | 'task'>(props.edit?.kind ?? props.kind ?? 'event');
const title = ref(existing?.title ?? '');
const location = ref(existingEvent?.location ?? '');
const description = ref(existing?.description ?? '');
const allDay = ref(!!existingEvent?.allDay);
const start = ref(existingEvent ? toInputValue(existingEvent.startDate) : props.at ? atPlus(0) : at(9));
const end = ref(existingEvent ? toInputValue(existingEvent.endDate) : props.at ? atPlus(60) : at(10));
const startDay = ref(existingEvent ? dayKey(existingEvent.startDate) : dayKey(props.day));
// Fin affichée = dernier jour inclus ; stockée exclusive (lendemain à minuit).
const endDay = ref(existingEvent?.allDay ? dayKey(addDays(existingEvent.endDate, -1)) : dayKey(props.day));
const hasDue = ref(existingTask ? existingTask.dueDate !== null : true);
const due = ref(existingTask?.dueDate ? toInputValue(existingTask.dueDate) : props.at ? atPlus(0) : at(18));
const priority = ref<Priorite>(existingTask?.priority ?? 'basse');
const status = ref<TaskStatus>(existingTask?.status ?? 'en-cours');
const taskType = ref<TaskType>(existingTask?.type ?? 'personnel');

const remoteKey = (r: { accountId: string; calendarUrl: string }) => `${r.accountId}|${r.calendarUrl}`;

const calendarOptions = computed(() => {
  if (existing) {
    return [{ value: existing.remote ? remoteKey(existing.remote) : LOCAL, label: existing.remote?.calendarName ?? 'Sur cet appareil' }];
  }
  return [
    { value: LOCAL, label: 'Sur cet appareil' },
    ...writableCalendars(kind.value).map(({ account, calendar }) => ({
      value: remoteKey({ accountId: account.id, calendarUrl: calendar.url }),
      label: `${calendar.name} (${account.label})`
    }))
  ];
});

function initialTarget(): string {
  if (existing) return existing.remote ? remoteKey(existing.remote) : LOCAL;
  const last = localStorage.getItem(LAST_CALENDAR_KEY);
  return calendarOptions.value.some((o) => o.value === last) ? (last as string) : LOCAL;
}
const target = ref(initialTarget());
// Un calendrier sans tâches (ou sans événements) n'est plus proposé : retour à « Sur cet appareil ».
watch(calendarOptions, (opts) => {
  if (!opts.some((o) => o.value === target.value)) target.value = LOCAL;
});

const isRemote = computed(() => target.value !== LOCAL);

const heading = computed(() => {
  if (!existing) return 'Nouvelle entrée';
  return kind.value === 'event' ? 'Modifier l’événement' : 'Modifier la tâche';
});

const busy = ref(false);
const error = ref('');
const submitLabel = computed(() => (busy.value ? 'Enregistrement…' : existing ? 'Enregistrer' : 'Ajouter'));

// Fin avant le début : on recale la fin une heure après (ou le même jour).
watch(start, (value) => {
  if (end.value && value && end.value < value) {
    const d = new Date(value);
    d.setHours(d.getHours() + 1);
    end.value = toInputValue(d);
  }
});
watch(startDay, (value) => {
  if (value && endDay.value < value) endDay.value = value;
});
watch(allDay, (on) => {
  if (on) {
    startDay.value = start.value.slice(0, 10) || startDay.value;
    endDay.value = (end.value.slice(0, 10) || startDay.value) < startDay.value ? startDay.value : end.value.slice(0, 10);
  } else {
    start.value = `${startDay.value}T09:00`;
    end.value = `${startDay.value}T10:00`;
  }
});

const canSubmit = computed(() => {
  if (title.value.trim() === '') return false;
  if (kind.value === 'event') return allDay.value ? startDay.value !== '' : start.value !== '';
  return !(hasDue.value || !isRemote.value) || due.value !== '';
});

function localDay(value: string): Date {
  const [y, m, d] = value.split('-').map(Number);
  return new Date(y, m - 1, d);
}

function buildEvent(): Omit<Event, 'id'> {
  let startDate: Date;
  let endDate: Date;
  if (allDay.value) {
    startDate = localDay(startDay.value);
    const last = endDay.value ? localDay(endDay.value) : startDate;
    endDate = addDays(last < startDate ? startDate : last, 1);
  } else {
    startDate = new Date(start.value);
    endDate = end.value ? new Date(end.value) : startDate;
    if (endDate < startDate) endDate = startDate;
  }
  return {
    title: title.value.trim(),
    description: description.value.trim() || undefined,
    startDate,
    endDate,
    location: location.value.trim() || undefined,
    // Comme avant la refonte, un nouvel événement local est « personnel », priorité moyenne.
    // Un nouvel événement distant n'impose ni catégorie ni priorité au serveur.
    priority: existingEvent ? existingEvent.priority : isRemote.value ? undefined : 'moyenne',
    type: existingEvent ? existingEvent.type : isRemote.value ? 'autre' : 'personnel',
    allDay: allDay.value || undefined,
    remote: existingEvent?.remote
  };
}

function buildTask(): Omit<Task, 'id'> {
  return {
    title: title.value.trim(),
    description: description.value.trim() || undefined,
    dueDate: hasDue.value || !isRemote.value ? new Date(due.value) : null,
    priority: priority.value,
    status: status.value,
    type: taskType.value,
    remote: existingTask?.remote
  };
}

function parseTarget(): { accountId: string; calendarUrl: string } {
  const i = target.value.indexOf('|');
  return { accountId: target.value.slice(0, i), calendarUrl: target.value.slice(i + 1) };
}

async function submit() {
  if (!canSubmit.value || busy.value) return;
  error.value = '';
  const isEvent = kind.value === 'event';
  const entry = isEvent ? buildEvent() : buildTask();
  const name = entry.title;
  const when = isEvent ? (entry as Omit<Event, 'id'>).startDate : ((entry as Omit<Task, 'id'>).dueDate ?? props.day);
  const message = existing
    ? isEvent
      ? `Événement « ${name} » modifié`
      : `Tâche « ${name} » modifiée`
    : isEvent
      ? `Événement « ${name} » ajouté`
      : `Tâche « ${name} » ajoutée`;

  // Calendrier proposé par défaut la prochaine fois : le dernier utilisé avec succès.
  const remember = () => existing || localStorage.setItem(LAST_CALENDAR_KEY, target.value);

  // Entrée locale : enregistrement immédiat dans le localStorage.
  if (!isRemote.value) {
    if (existing) {
      if (isEvent) updateEvent(existing.id, entry as Omit<Event, 'id'>);
      else updateTask(existing.id, entry as Omit<Task, 'id'>);
    } else if (isEvent) addEvent(entry as Omit<Event, 'id'>);
    else addTask(entry as Omit<Task, 'id'>);
    remember();
    emit('added', message, when);
    return;
  }

  // Entrée CalDAV : écrite tout de suite sur le serveur (pas de file d'attente hors ligne).
  busy.value = true;
  try {
    const ref: RemoteRef | null = existing?.remote ?? null;
    const input = isEvent ? eventInput(entry as Omit<Event, 'id'>) : taskInput(entry as Omit<Task, 'id'>);
    await saveRemote(ref ?? parseTarget(), ref, input);
    remember();
    emit('added', message, when);
  } catch (e) {
    // Conflit : la version du serveur est déjà rechargée et un message affiché.
    if ((e as { code?: string }).code === 'conflict') emit('close');
    else error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}

const titleInput = ref<HTMLInputElement | null>(null);
const onKey = (e: KeyboardEvent) => e.key === 'Escape' && emit('close');
onMounted(() => {
  titleInput.value?.focus();
  window.addEventListener('keydown', onKey);
});
onBeforeUnmount(() => window.removeEventListener('keydown', onKey));
</script>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 30;
  background: var(--backdrop);
  display: flex;
  justify-content: center;
  align-items: flex-start;
  padding-top: 64px;
}

.sheet {
  width: 400px;
  max-height: calc(100vh - 80px);
  overflow-y: auto;
  background: var(--sheet);
  border-radius: 12px;
  box-shadow: 0 0 0 0.5px rgba(0, 0, 0, 0.15), 0 20px 48px rgba(0, 0, 0, 0.22);
  padding: 14px 16px 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

h2 {
  text-align: center;
  font-size: 13px;
  font-weight: 600;
}

.segmented.wide {
  background: var(--seg2);
}

.segmented.wide button {
  flex: 1;
}

.segmented.small {
  background: var(--field);
  border-radius: 7px;
}

.segmented.small button {
  min-width: 0;
  height: 22px;
  padding: 0 9px;
  font-size: 12px;
}

.group {
  background: var(--card);
  border-radius: 10px;
  overflow: hidden;
}

.group > * + * {
  border-top: 1px solid var(--sep);
}

input.title,
input.plain,
textarea {
  display: block;
  width: 100%;
  border: 0;
  background: transparent;
  padding: 10px 12px;
  outline-offset: -2px;
}

input.title {
  font-size: 15px;
  font-weight: 500;
}

textarea {
  resize: none;
}

::placeholder {
  color: var(--fg2);
}

.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 0 8px 0 12px;
  min-height: 40px;
}

.row input,
.row select {
  font-size: 12.5px;
  background: var(--field);
  border: 0;
  border-radius: 6px;
  padding: 4px 8px;
}

.row select {
  max-width: 250px;
}

.row select:disabled {
  opacity: 1;
  color: var(--fg2);
}

/* Interrupteur façon macOS */
.row input.switch {
  appearance: none;
  flex: none;
  width: 34px;
  height: 20px;
  padding: 0;
  border-radius: 10px;
  background: var(--seg);
  position: relative;
  transition: background 0.15s;
}

.row input.switch::after {
  content: '';
  position: absolute;
  top: 2px;
  left: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
  transition: transform 0.15s;
}

.row input.switch:checked {
  background: var(--switch-on, #34c759);
}

.row input.switch:checked::after {
  transform: translateX(14px);
}

.error {
  font-size: 12px;
  line-height: 16px;
  color: var(--today);
  padding: 0 4px;
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
