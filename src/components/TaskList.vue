<template>
  <section class="tasks" aria-label="Tâches du jour">
    <header>
      <h2>Tâches</h2>
      <p class="count">{{ countLabel }}</p>
    </header>

    <template v-for="g in groups" :key="g.key">
      <h3 v-if="g.title" class="group-title">{{ g.title }}</h3>
      <div v-for="t in g.tasks" :key="t.id" class="task" :class="'t-' + colorOfTask(t)">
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
          <button type="button" class="title" :class="{ done: t.status === 'termine' }" @click="open(t.id, $event)">
            <span class="marks">{{ priorityMarks(t.priority) }}</span> {{ t.title || 'Sans titre' }}
          </button>
          <p v-if="t.description" class="desc">{{ t.description }}</p>
        </div>
      </div>
      <p v-if="g.key === 'day' && tasks.length === 0" class="empty" :class="{ compact: undated.length > 0 }">Aucune tâche pour ce jour</p>
    </template>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { DetailTarget } from '../types';
import { priorityMarks, tasksOn, toggleTask, undatedTasks } from '../store';
import { colorOfTask } from '../labels';

const props = defineProps<{ day: Date }>();
const emit = defineEmits<{ 'open-detail': [target: DetailTarget] }>();

const tasks = computed(() => tasksOn(props.day));
// Tâches CalDAV sans échéance : visibles chaque jour, en bas du panneau (Q11).
const undated = computed(() => undatedTasks());
const groups = computed(() => [
  { key: 'day', title: '', tasks: tasks.value },
  ...(undated.value.length ? [{ key: 'undated', title: 'Sans échéance', tasks: undated.value }] : [])
]);

const countLabel = computed(() => {
  const total = tasks.value.length;
  if (total === 0) return 'Rien de prévu';
  const done = tasks.value.filter((t) => t.status === 'termine').length;
  return `${done} sur ${total} ${done > 1 ? 'terminées' : 'terminée'}`;
});

function open(id: string, e: MouseEvent) {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  emit('open-detail', { kind: 'task', id, anchor: { left: r.left, top: r.top, right: r.right, bottom: r.bottom } });
}
</script>

<style scoped>
.tasks {
  width: 260px;
  flex: none;
  border-left: 1px solid var(--sep);
  padding: 14px 10px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  overflow-y: auto;
}

header {
  padding: 0 6px 6px;
}

h2 {
  font-size: 15px;
  line-height: 20px;
  font-weight: 600;
}

.count {
  font-size: 11.5px;
  color: var(--fg2);
}

.task {
  display: flex;
  gap: 9px;
  align-items: flex-start;
  padding: 6px;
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

.body {
  flex: 1;
  min-width: 0;
}

.title {
  display: block;
  width: 100%;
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

.desc {
  margin-top: 1px;
  font-size: 11.5px;
  line-height: 15px;
  color: var(--fg2);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.empty {
  margin-top: 40px;
  text-align: center;
  color: var(--fg2);
}

.empty.compact {
  margin: 10px 0 6px;
}

.group-title {
  margin: 14px 6px 2px;
  padding-top: 10px;
  border-top: 1px solid var(--sep);
  font-size: 11px;
  font-weight: 600;
  color: var(--fg2);
}
</style>
