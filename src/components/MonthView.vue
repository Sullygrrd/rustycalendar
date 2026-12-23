<template>
  <div class="month">
    <div class="weekdays" aria-hidden="true">
      <span v-for="w in WEEKDAYS_SHORT" :key="w">{{ w }}</span>
    </div>
    <div ref="gridEl" class="grid" role="grid" :aria-label="gridLabel">
      <div
        v-for="(c, i) in cells"
        :key="c.key"
        class="cell"
        role="gridcell"
        :class="{ weekend: c.weekend, sel: c.selected, out: !c.inMonth, last: i % 7 === 6 }"
      >
        <button
          type="button"
          class="cell-bg"
          :aria-label="`Sélectionner le ${c.label} ${c.monthName} (double-clic : nouvelle entrée)`"
          @click="emit('select', c.date)"
          @dblclick="emit('new-entry', c.date)"
        />
        <div class="content">
          <div class="num-row">
            <button
              type="button"
              class="num"
              :class="{ today: c.today, first: c.date.getDate() === 1 }"
              :aria-label="`${c.fullLabel}, ouvrir la vue Jour`"
              :aria-current="c.today ? 'date' : undefined"
              @click="emit('open-day', c.date)"
            >{{ c.label }}</button>
          </div>
          <button
            v-for="line in c.lines"
            :key="line.id"
            type="button"
            class="line"
            :class="['t-' + line.color, { done: line.done, allday: line.allDay }]"
            :aria-label="line.aria"
            @click="emit('open-detail', { kind: line.kind, id: line.id, anchor: rectOf($event) })"
          >
            <span :class="line.kind === 'event' ? 'dot' : 'ring'" />
            <span v-if="line.kind === 'task'" class="marks">{{ line.marks }}</span>
            <span class="title truncate">{{ line.title }}</span>
            <span v-if="line.time && showTime" class="time">{{ line.time }}</span>
          </button>
          <button v-if="c.more > 0" type="button" class="more" @click="emit('open-day', c.date)">+{{ c.more }} de plus</button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import type { ColorKey, DetailTarget } from '../types';
import { cap, DAYS, dayKey, fmtTime, isToday, monthGrid, MONTHS, MONTHS_SHORT, sameDay, WEEKDAYS_SHORT } from '../dates';
import { eventsOn, priorityMarks, tasksOn } from '../store';
import { colorOfEvent, colorOfTask, PRIORITY_LABEL } from '../labels';

const props = defineProps<{ cursor: Date; selected: Date }>();
const emit = defineEmits<{
  select: [date: Date];
  'open-day': [date: Date];
  'open-detail': [target: DetailTarget];
  'new-entry': [date: Date];
}>();

interface Line {
  kind: 'event' | 'task';
  allDay: boolean;
  id: string;
  title: string;
  time: string;
  marks: string;
  color: ColorKey;
  done: boolean;
  aria: string;
}

// Nombre de lignes qui tiennent dans une case et largeur des colonnes, mesurés sur la grille.
const gridEl = ref<HTMLElement | null>(null);
const capacity = ref(3);
const showTime = ref(false);
let observer: ResizeObserver | null = null;

onMounted(() => {
  observer = new ResizeObserver(([entry]) => {
    const { width, height } = entry.contentRect;
    capacity.value = Math.max(1, Math.floor((height / 6 - 28) / 16));
    showTime.value = width / 7 >= 120;
  });
  if (gridEl.value) observer.observe(gridEl.value);
});
onBeforeUnmount(() => observer?.disconnect());

const gridLabel = computed(() => `${cap(MONTHS[props.cursor.getMonth()])} ${props.cursor.getFullYear()}`);

const cells = computed(() =>
  monthGrid(props.cursor).map((date) => {
    const lines: Line[] = [
      ...eventsOn(date).map((e) => ({
        kind: 'event' as const,
        allDay: !!e.allDay,
        id: e.id,
        title: e.title,
        time: e.allDay ? '' : fmtTime(e.startDate),
        marks: '',
        color: colorOfEvent(e),
        done: false,
        aria: e.allDay ? `${e.title}, toute la journée` : `${e.title}, ${fmtTime(e.startDate)}`
      })),
      ...tasksOn(date).map((t) => ({
        kind: 'task' as const,
        allDay: false,
        id: t.id,
        title: t.title,
        time: '',
        marks: priorityMarks(t.priority),
        color: colorOfTask(t),
        done: t.status === 'termine',
        aria: `Tâche ${t.title}, priorité ${PRIORITY_LABEL[t.priority].toLowerCase()}${t.status === 'termine' ? ', terminée' : ''}`
      }))
    ];
    const shown = lines.length > capacity.value ? lines.slice(0, capacity.value - 1) : lines;
    const dow = date.getDay();
    return {
      date,
      key: dayKey(date),
      label: date.getDate() === 1 ? `1 ${MONTHS_SHORT[date.getMonth()]}` : String(date.getDate()),
      monthName: MONTHS[date.getMonth()],
      fullLabel: `${cap(DAYS[dow])} ${date.getDate()} ${MONTHS[date.getMonth()]}`,
      inMonth: date.getMonth() === props.cursor.getMonth(),
      weekend: dow === 0 || dow === 6,
      today: isToday(date),
      selected: sameDay(date, props.selected),
      lines: shown,
      more: lines.length - shown.length
    };
  })
);

function rectOf(e: MouseEvent): DetailTarget['anchor'] {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
}
</script>

<style scoped>
.month {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.weekdays {
  height: 24px;
  flex: none;
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  border-bottom: 1px solid var(--sep);
  font-size: 11px;
  line-height: 24px;
  color: var(--fg2);
  text-align: right;
}

.weekdays span {
  padding-right: 9px;
}

.grid {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  grid-template-rows: repeat(6, minmax(0, 1fr));
}

.cell {
  position: relative;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  padding: 3px 4px 2px;
  border-bottom: 1px solid var(--sep);
  border-right: 1px solid var(--sep);
  background: var(--bg);
}

.cell.last {
  border-right: 0;
}

.cell.weekend {
  background: var(--weekend);
}

.cell.sel {
  background: var(--sel);
}

.cell-bg {
  position: absolute;
  inset: 0;
  cursor: default;
}

.content {
  position: relative;
  z-index: 1;
  pointer-events: none;
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.content button {
  pointer-events: auto;
}

.num-row {
  display: flex;
  justify-content: flex-end;
  margin-bottom: 1px;
}

.num {
  height: 22px;
  min-width: 22px;
  padding: 0 5px;
  border-radius: 11px;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  text-align: center;
}

.cell.out .num {
  color: var(--out);
}

.num.first {
  font-weight: 600;
}

.num.today {
  background: var(--today);
  color: #fff;
  font-weight: 600;
}

.line {
  display: flex;
  align-items: center;
  gap: 4px;
  height: 15px;
  padding: 0 3px;
  border-radius: 4px;
  font-size: 11px;
  line-height: 15px;
  width: 100%;
  min-width: 0;
}

.line:hover {
  background: var(--hover);
}

/* Journée entière : barre teintée, sans point */
.line.allday {
  background: var(--tt);
  color: var(--tx);
  font-weight: 500;
}

.line.allday .dot {
  display: none;
}

.cell.out .line.allday .title {
  color: var(--tx);
  opacity: 0.6;
}

.dot,
.ring {
  flex: none;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--tc);
}

.ring {
  width: 8px;
  height: 8px;
  background: transparent;
  border: 1.5px solid var(--tc);
}

.line.done .ring {
  background: var(--tc);
}

.marks {
  flex: none;
  font-weight: 700;
  color: var(--tx);
}

.title {
  flex: 1;
  min-width: 0;
}

.cell.out .title,
.line.done .title,
.line.done .marks {
  color: var(--fg2);
}

.line.done .title {
  text-decoration: line-through;
}

.time {
  flex: none;
  color: var(--fg2);
  font-variant-numeric: tabular-nums;
}

.more {
  font-size: 11px;
  line-height: 15px;
  font-weight: 500;
  color: var(--fg2);
  padding: 0 3px;
}
</style>
