<template>
  <div class="period">
    <h1>{{ boldPart }}<span v-if="view !== 'year'" class="light">{{ ' ' + cursor.getFullYear() }}</span></h1>
    <div class="nav">
      <button
        type="button"
        class="nav-btn"
        :disabled="prevDisabled"
        :aria-label="LABELS[view][0]"
        @click="emit('prev')"
      >
        <svg width="8" height="12" viewBox="0 0 8 12" aria-hidden="true">
          <path d="M6 1L1.5 6 6 11" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
      <button type="button" class="nav-btn today" @click="emit('today')">Aujourd'hui</button>
      <button type="button" class="nav-btn" :aria-label="LABELS[view][1]" @click="emit('next')">
        <svg width="8" height="12" viewBox="0 0 8 12" aria-hidden="true">
          <path d="M2 1l4.5 5L2 11" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { ViewMode } from '../types';
import { cap, DAYS, isToday, MONTHS } from '../dates';

const props = defineProps<{ view: ViewMode; cursor: Date }>();
const emit = defineEmits<{ prev: []; next: []; today: [] }>();

const LABELS: Record<ViewMode, [string, string]> = {
  day: ['Jour précédent', 'Jour suivant'],
  month: ['Mois précédent', 'Mois suivant'],
  year: ['Année précédente', 'Année suivante'],
  // Vues Rappels : pas de navigation période (la liste n'est pas datée).
  reminders: ['', '']
};

const boldPart = computed(() => {
  const d = props.cursor;
  if (props.view === 'year') return String(d.getFullYear());
  return props.view === 'month' ? cap(MONTHS[d.getMonth()]) : `${cap(DAYS[d.getDay()])} ${d.getDate()} ${MONTHS[d.getMonth()]}`;
});

// Comme avant la refonte : en vue Jour, on ne recule pas avant aujourd'hui.
const prevDisabled = computed(() => props.view === 'day' && isToday(props.cursor));
</script>

<style scoped>
.period {
  height: 56px;
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 16px 0 18px;
  border-bottom: 1px solid var(--sep);
}

h1 {
  font-size: 26px;
  line-height: 32px;
  font-weight: 700;
  letter-spacing: -0.01em;
  white-space: nowrap;
}

.light {
  font-weight: 400;
}

.nav {
  display: flex;
  gap: 6px;
}

.nav-btn {
  height: 26px;
  min-width: 28px;
  border-radius: 6px;
  background: var(--btn);
  border: 1px solid var(--btn-line);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.nav-btn:disabled {
  color: var(--disabled);
}

.nav-btn.today {
  padding: 0 10px;
  font-size: 12.5px;
  font-weight: 500;
}
</style>
