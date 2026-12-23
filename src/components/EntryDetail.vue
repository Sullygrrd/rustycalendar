<template>
  <div class="backdrop" @mousedown.self="emit('close')">
    <div
      v-if="info"
      ref="card"
      class="card"
      :class="'t-' + info.color"
      role="dialog"
      :aria-label="info.title"
      :style="{ left: pos.left + 'px', top: pos.top + 'px' }"
    >
      <div class="head">
        <span :class="info.isTask ? 'ring' : 'dot'" />
        <h2>{{ info.title }}</h2>
      </div>
      <button type="button" class="close" aria-label="Fermer" @click="emit('close')">
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M1.5 1.5l7 7M8.5 1.5l-7 7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
      </button>
      <p class="when">{{ info.when1 }}<template v-if="info.when2"><br />{{ info.when2 }}</template></p>

      <button
        v-if="info.isTask"
        type="button"
        class="toggle"
        :aria-pressed="info.done"
        :disabled="!info.editable"
        @click="toggleTask(target.id)"
      >
        <span class="check" :class="{ done: info.done }">
          <svg v-if="info.done" width="9" height="9" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 5.2l2 2L8 3" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </span>
        {{ info.done ? 'Terminée' : 'Marquer comme terminée' }}
      </button>

      <dl>
        <template v-for="r in info.rows" :key="r.label">
          <dt>{{ r.label }}</dt>
          <dd>{{ r.value }}</dd>
        </template>
      </dl>
      <p v-if="info.description" class="desc">{{ info.description }}</p>

      <!-- Modifier, Supprimer (Q9) -->
      <p v-if="info.lock" class="lock">{{ info.lock }}</p>
      <div v-else-if="confirming" class="confirm" role="alertdialog" aria-label="Confirmer la suppression">
        <p>{{ confirmText }}</p>
        <div class="actions">
          <button type="button" class="btn" :disabled="busy" @click="confirming = false">Annuler</button>
          <button type="button" class="btn danger" :disabled="busy" @click="remove">{{ busy ? 'Suppression…' : 'Supprimer' }}</button>
        </div>
      </div>
      <div v-else class="actions">
        <button type="button" class="btn" @click="emit('edit', { kind: target.kind, id: target.id })">Modifier</button>
        <button type="button" class="btn danger-text" @click="confirming = true">Supprimer</button>
      </div>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import type { DetailTarget } from '../types';
import { addDays, fmtLongDate, fmtTime, sameDay } from '../dates';
import { deleteEvent, deleteTask, findEvent, findTask, priorityMarks, toggleTask } from '../store';
import { deleteRemote, errorMessage } from '../caldav';
import { colorOfEvent, colorOfTask, EVENT_TYPE_LABEL, PRIORITY_LABEL, STATUS_LABEL, TASK_TYPE_LABEL } from '../labels';

const props = defineProps<{ target: DetailTarget }>();
const emit = defineEmits<{
  close: [];
  edit: [target: { kind: 'event' | 'task'; id: string }];
  toast: [message: string];
}>();

const confirming = ref(!!props.target.confirm);
const busy = ref(false);
const error = ref('');

const LOCAL = 'Sur cet appareil';

function lockOf(remote?: { editable: boolean; recurring: boolean }): string {
  if (!remote || remote.editable) return '';
  return remote.recurring
    ? 'Série récurrente : à modifier ou supprimer depuis le serveur (Nextcloud).'
    : 'Calendrier en lecture seule.';
}

const info = computed(() => {
  if (props.target.kind === 'event') {
    const e = findEvent(props.target.id);
    if (!e) return null;
    const rows = [] as { label: string; value: string }[];
    rows.push({ label: 'Calendrier', value: e.remote?.calendarName ?? LOCAL });
    if (e.location) rows.push({ label: 'Lieu', value: e.location });
    if (!e.remote || e.type !== 'autre') rows.push({ label: 'Type', value: EVENT_TYPE_LABEL[e.type] });
    if (!e.remote || e.priority) rows.push({ label: 'Priorité', value: PRIORITY_LABEL[e.priority ?? 'moyenne'] });
    if (e.remote?.recurring) rows.push({ label: 'Répétition', value: 'Série récurrente' });

    let when1 = fmtLongDate(e.startDate);
    let when2 = '';
    if (e.allDay) {
      const last = addDays(e.endDate, -1);
      if (sameDay(last, e.startDate) || last < e.startDate) when2 = 'Toute la journée';
      else {
        when1 = `Du ${fmtLongDate(e.startDate)}`;
        when2 = `au ${fmtLongDate(last)}`;
      }
    } else if (sameDay(e.startDate, e.endDate)) {
      when2 = `de ${fmtTime(e.startDate)} à ${fmtTime(e.endDate)}`;
    } else {
      when2 = `de ${fmtTime(e.startDate)} au ${fmtLongDate(e.endDate).toLowerCase()} à ${fmtTime(e.endDate)}`;
    }
    return {
      isTask: false,
      done: false,
      editable: !e.remote || e.remote.editable,
      lock: lockOf(e.remote),
      remoteName: e.remote?.calendarName ?? '',
      color: colorOfEvent(e),
      title: e.title || 'Sans titre',
      when1,
      when2,
      rows,
      description: e.description
    };
  }
  const t = findTask(props.target.id);
  if (!t) return null;
  const dateOnly = !!t.remote?.raw.due && t.remote.raw.due.length === 10;
  return {
    isTask: true,
    done: t.status === 'termine',
    editable: !t.remote || t.remote.editable,
    lock: lockOf(t.remote),
    remoteName: t.remote?.calendarName ?? '',
    color: colorOfTask(t),
    title: t.title || 'Sans titre',
    when1: t.dueDate ? fmtLongDate(t.dueDate) : 'Sans échéance',
    when2: t.dueDate && !dateOnly ? `Échéance à ${fmtTime(t.dueDate)}` : '',
    rows: [
      { label: 'Calendrier', value: t.remote?.calendarName ?? LOCAL },
      { label: 'Statut', value: STATUS_LABEL[t.status] },
      { label: 'Priorité', value: `${priorityMarks(t.priority)} ${PRIORITY_LABEL[t.priority]}` },
      { label: 'Type', value: TASK_TYPE_LABEL[t.type] }
    ],
    description: t.description
  };
});

const confirmText = computed(() => {
  if (!info.value) return '';
  const ask = info.value.isTask ? 'Supprimer cette tâche ?' : 'Supprimer cet événement ?';
  if (!info.value.remoteName) return ask;
  return `${ask} ${info.value.isTask ? 'Elle' : 'Il'} disparaît aussi du calendrier « ${info.value.remoteName} ».`;
});

async function remove() {
  const { kind, id } = props.target;
  const entry = kind === 'event' ? findEvent(id) : findTask(id);
  if (!entry) return emit('close');
  const label = kind === 'event' ? `Événement « ${entry.title} » supprimé` : `Tâche « ${entry.title} » supprimée`;
  if (!entry.remote) {
    if (kind === 'event') deleteEvent(id);
    else deleteTask(id);
    emit('toast', label);
    emit('close');
    return;
  }
  busy.value = true;
  error.value = '';
  try {
    await deleteRemote(entry.remote);
    emit('toast', label);
    emit('close');
  } catch (e) {
    // Conflit : la version du serveur est rechargée et un message s'affiche déjà.
    if ((e as { code?: string }).code === 'conflict') emit('close');
    else error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}

// La fiche se place à droite de l'élément cliqué, ou à gauche si la place manque.
const WIDTH = 264;
const card = ref<HTMLElement | null>(null);
const pos = reactive({ left: 0, top: 0 });

function place() {
  const h = card.value?.offsetHeight ?? 240;
  const a = props.target.anchor;
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  let left = (vw - WIDTH) / 2;
  let top = (vh - h) / 2;
  if (a) {
    left = a.right + 8 + WIDTH <= vw - 12 ? a.right + 8 : a.left - 8 - WIDTH;
    top = a.top - 8;
  }
  pos.left = Math.round(Math.max(12, Math.min(left, vw - WIDTH - 12)));
  pos.top = Math.round(Math.max(12, Math.min(top, vh - h - 12)));
}

const onKey = (e: KeyboardEvent) => e.key === 'Escape' && emit('close');
onMounted(() => {
  place();
  nextTick(place);
  window.addEventListener('keydown', onKey);
});
onBeforeUnmount(() => window.removeEventListener('keydown', onKey));
watch(
  () => props.target,
  () => {
    confirming.value = !!props.target.confirm;
    error.value = '';
    nextTick(place);
  }
);
watch([confirming, error], () => nextTick(place));
// L'élément a été supprimé ailleurs (autre fenêtre, synchronisation) : on ferme.
watch(info, (v) => v || emit('close'));
</script>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 20;
}

.card {
  position: fixed;
  width: 264px;
  background: var(--pop);
  border-radius: 12px;
  box-shadow: 0 0 0 0.5px rgba(0, 0, 0, 0.12), 0 12px 32px rgba(0, 0, 0, 0.16);
  padding: 14px 16px 14px;
}

.head {
  display: flex;
  gap: 9px;
  align-items: flex-start;
  padding-right: 22px;
}

.dot,
.ring {
  flex: none;
  margin-top: 5px;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--tc);
}

.ring {
  background: transparent;
  border: 1.5px solid var(--tc);
}

h2 {
  font-size: 15px;
  line-height: 20px;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.close {
  position: absolute;
  top: 10px;
  right: 10px;
  width: 24px;
  height: 24px;
  border-radius: 12px;
  color: var(--fg2);
  display: flex;
  align-items: center;
  justify-content: center;
}

.close:hover {
  background: var(--hover);
}

.when {
  margin: 6px 0 0 19px;
  font-size: 12px;
  line-height: 16px;
  color: var(--fg2);
}

.toggle {
  margin-top: 12px;
  width: 100%;
  display: flex;
  gap: 8px;
  align-items: center;
  padding: 7px 10px;
  border-radius: 7px;
  background: var(--fill);
  font-size: 12.5px;
}

.toggle:disabled {
  opacity: 0.6;
}

.check {
  flex: none;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  border: 1.5px solid var(--tc);
  display: flex;
  align-items: center;
  justify-content: center;
}

.check.done {
  background: var(--tc);
}

dl {
  margin-top: 12px;
  padding-top: 10px;
  border-top: 1px solid var(--sep);
  display: grid;
  grid-template-columns: 72px 1fr;
  row-gap: 6px;
  font-size: 12.5px;
  line-height: 17px;
}

dt {
  color: var(--fg2);
}

dd {
  overflow-wrap: anywhere;
}

.desc {
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--sep);
  font-size: 12.5px;
  line-height: 18px;
  white-space: pre-line;
  overflow-wrap: anywhere;
  max-height: 160px;
  overflow-y: auto;
}

.actions {
  margin-top: 12px;
  display: flex;
  gap: 8px;
  justify-content: flex-end;
}

.confirm {
  margin-top: 12px;
  padding-top: 10px;
  border-top: 1px solid var(--sep);
  font-size: 12.5px;
  line-height: 17px;
}

.confirm .actions {
  margin-top: 8px;
}

.btn.danger {
  background: var(--today);
  color: #fff;
}

.danger-text {
  color: var(--today);
}

.lock {
  margin-top: 12px;
  padding-top: 10px;
  border-top: 1px solid var(--sep);
  font-size: 11.5px;
  line-height: 15px;
  color: var(--fg2);
}

.error {
  margin-top: 8px;
  font-size: 12px;
  line-height: 16px;
  color: var(--today);
}
</style>
