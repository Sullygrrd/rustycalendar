<template>
  <div ref="root" class="year" :style="{ '--row': rowH + 'px', '--num': numSize + 'px' }" aria-label="Vue Année">
    <section v-for="m in months" :key="m.index" class="month" :aria-label="m.label">
      <button type="button" class="m-title" :class="{ current: m.current }" :aria-label="`Ouvrir ${m.label} en vue Mois`" @click="emit('open-month', m.first)">
        {{ m.name }}
      </button>
      <div class="letters" aria-hidden="true">
        <span v-for="(l, i) in WEEKDAYS_LETTER" :key="i">{{ l }}</span>
      </div>
      <div class="days">
        <template v-for="d in m.days" :key="d.key">
          <button
            v-if="d.inMonth"
            type="button"
            class="day"
            :class="{ today: d.today, selected: d.selected, weekend: d.weekend }"
            :aria-label="d.aria"
            @click="onClick(d.date)"
            @dblclick="onDouble(d.date)"
          >
            <span class="num">{{ d.date.getDate() }}</span>
            <span class="dot" :class="{ on: d.busy }" aria-hidden="true" />
          </button>
          <span v-else class="day" aria-hidden="true" />
        </template>
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { addDays, cap, DAYS, dayKey, isToday, monthGrid, MONTHS, sameDay, WEEKDAYS_LETTER } from '../dates';
import { allEvents, allTasks } from '../store';

const props = defineProps<{ cursor: Date; selected: Date }>();
const emit = defineEmits<{ 'open-day': [date: Date]; 'open-month': [date: Date]; 'new-entry': [date: Date] }>();

const year = computed(() => props.cursor.getFullYear());

// Jours qui ont au moins une entrée : un seul passage sur les données (Q17 : un point sous le numéro).
const busy = computed(() => {
  const keys = new Set<string>();
  const y = year.value;
  const from = new Date(y, 0, 1);
  const to = new Date(y + 1, 0, 1);
  for (const e of allEvents()) {
    if (e.endDate < from || e.startDate >= to) continue;
    if (!e.allDay) keys.add(dayKey(e.startDate));
    else for (let d = e.startDate; d < e.endDate; d = addDays(d, 1)) keys.add(dayKey(d));
  }
  for (const t of allTasks()) if (t.dueDate && t.dueDate.getFullYear() === y) keys.add(dayKey(t.dueDate));
  return keys;
});

const months = computed(() =>
  MONTHS.map((name, index) => {
    const first = new Date(year.value, index, 1);
    return {
      index,
      first,
      name: cap(name),
      label: `${cap(name)} ${year.value}`,
      current: new Date().getFullYear() === year.value && new Date().getMonth() === index,
      // Toujours six semaines : les douze mois ont la même hauteur.
      days: monthGrid(first).map((date) => ({
        date,
        key: dayKey(date),
        inMonth: date.getMonth() === index,
        today: isToday(date),
        selected: sameDay(date, props.selected) && !isToday(date),
        weekend: date.getDay() === 0 || date.getDay() === 6,
        busy: busy.value.has(dayKey(date)),
        aria: `${cap(DAYS[date.getDay()])} ${date.getDate()} ${name}${busy.value.has(dayKey(date)) ? ', entrées prévues' : ''}`
      }))
    };
  })
);

// Clic : vue Jour (Q18). Double-clic : création. Le clic attend un instant pour laisser passer un double-clic.
let clickTimer = 0;
function onClick(date: Date) {
  window.clearTimeout(clickTimer);
  clickTimer = window.setTimeout(() => emit('open-day', date), 230);
}
function onDouble(date: Date) {
  window.clearTimeout(clickTimer);
  emit('new-entry', date);
}

// Taille des lignes : les douze mois tiennent sans défilement, de 760 × 560 à l'écran entier.
const root = ref<HTMLElement | null>(null);
const rowH = ref(20);
const numSize = ref(11.5);
let observer: ResizeObserver | null = null;
onMounted(() => {
  observer = new ResizeObserver(([entry]) => {
    const { height, width } = entry.contentRect;
    const monthH = (height - 2 * 14) / 3; // 3 rangs, 2 écarts
    const byHeight = (monthH - 22 - 16 - 6) / 6; // titre, initiales, marges
    const byWidth = (width - 3 * 20) / 4 / 7; // 4 colonnes, 3 écarts
    rowH.value = Math.max(14, Math.min(34, Math.floor(Math.min(byHeight, byWidth * 0.9))));
    numSize.value = rowH.value >= 24 ? 12.5 : rowH.value >= 18 ? 11.5 : 10.5;
  });
  if (root.value) observer.observe(root.value);
});
onBeforeUnmount(() => {
  observer?.disconnect();
  window.clearTimeout(clickTimer);
});
</script>

<style scoped>
.year {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  grid-template-rows: repeat(3, minmax(0, 1fr));
  gap: 14px 20px;
  padding: 10px 20px 16px;
  overflow: hidden;
}

.month {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.m-title {
  align-self: flex-start;
  height: 22px;
  padding: 0 4px;
  margin-left: -4px;
  border-radius: 5px;
  font-size: 14px;
  font-weight: 600;
  color: var(--fg);
}

.m-title.current {
  color: var(--today);
}

.m-title:hover {
  background: var(--hover);
}

.letters,
.days {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
}

.letters {
  height: 16px;
  margin-top: 2px;
  font-size: 9.5px;
  line-height: 16px;
  text-align: center;
  color: var(--fg2);
}

.days {
  margin-top: 2px;
  grid-auto-rows: var(--row);
}

.day {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  min-width: 0;
}

.num {
  width: calc(var(--row) - 2px);
  height: calc(var(--row) - 2px);
  max-width: 100%;
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--num);
  font-variant-numeric: tabular-nums;
  color: var(--fg);
}

.day.weekend .num {
  color: var(--fg2);
}

button.day:hover .num {
  background: var(--hover);
}

.day.selected .num {
  box-shadow: inset 0 0 0 1.5px var(--accent);
}

.day.today .num {
  background: var(--today);
  color: #fff;
  font-weight: 600;
}

.dot {
  position: absolute;
  bottom: max(1px, calc(var(--row) * 0.06));
  width: 3.5px;
  height: 3.5px;
  border-radius: 50%;
  background: transparent;
}

.dot.on {
  background: var(--fg2);
}

.day.today .dot.on {
  background: transparent;
}
</style>
