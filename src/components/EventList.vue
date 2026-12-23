<template>
  <div class="events">
    <div v-if="allDay.length" class="allday" role="group" aria-label="Événements sur la journée entière">
      <span class="ad-label">journée</span>
      <div class="ad-list">
        <button
          v-for="a in allDay"
          :key="a.id"
          type="button"
          class="ad-chip"
          :class="'t-' + a.color"
          :aria-label="a.aria"
          @click="emit('open-detail', { kind: 'event', id: a.id, anchor: rectOf($event) })"
        >
          <span class="truncate">{{ a.title }}</span>
        </button>
      </div>
    </div>
    <div ref="scroller" class="timeline" aria-label="Événements du jour">
      <div class="canvas" :style="{ height: HOUR * 24 + TOP * 2 + 'px' }" @dblclick="onCanvasDouble">
        <div v-for="h in hours" :key="h.hour" class="hour" :style="{ top: h.top + 'px' }">
          <span class="label">{{ h.label }}</span>
          <span class="rule" />
        </div>

        <button
          v-for="b in blocks"
          :key="b.id"
          type="button"
          class="block"
          :class="'t-' + b.color"
          :style="b.style"
          :aria-label="b.aria"
          @click="emit('open-detail', { kind: 'event', id: b.id, anchor: rectOf($event) })"
        >
          <span class="b-title truncate">{{ b.title }}</span>
          <span v-if="b.showSub" class="b-sub truncate">{{ b.sub }}</span>
        </button>

        <div v-if="nowTop !== null" class="now" :style="{ top: nowTop + 'px' }" aria-hidden="true">
          <span class="label">{{ nowLabel }}</span>
          <span class="now-dot" />
          <span class="now-rule" />
        </div>
      </div>
      <p v-if="blocks.length === 0 && allDay.length === 0" class="empty">Aucun événement ce jour</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import type { ColorKey, DetailTarget } from '../types';
import { fmtTime, isToday, minutesOfDay } from '../dates';
import { eventsOn } from '../store';
import { colorOfEvent, timeRange } from '../labels';

const props = defineProps<{ day: Date }>();
const emit = defineEmits<{ 'open-detail': [target: DetailTarget]; 'new-at': [at: Date] }>();

const HOUR = 38;
const TOP = 8;
const yOf = (minutes: number) => TOP + (minutes / 60) * HOUR;

// Heure courante, rafraîchie chaque minute pour la ligne rouge.
const now = ref(new Date());
const timer = window.setInterval(() => (now.value = new Date()), 60_000);
onBeforeUnmount(() => window.clearInterval(timer));

const nowTop = computed(() => (isToday(props.day) ? yOf(minutesOfDay(now.value)) : null));
const nowLabel = computed(() => fmtTime(now.value));

const hours = computed(() =>
  Array.from({ length: 25 }, (_, hour) => {
    const top = yOf(hour * 60);
    const hidden = nowTop.value !== null && Math.abs(top - nowTop.value) < 14;
    return { hour, top, label: hidden ? '' : `${hour}:00` };
  })
);

interface Block {
  id: string;
  title: string;
  sub: string;
  showSub: boolean;
  color: ColorKey;
  aria: string;
  style: Record<string, string>;
}

// Journées entières : bandeau au-dessus de la grille horaire.
const allDay = computed(() =>
  eventsOn(props.day)
    .filter((e) => e.allDay)
    .map((e) => ({ id: e.id, title: e.title || 'Sans titre', color: colorOfEvent(e), aria: `${e.title}, toute la journée` }))
);

const timed = () => eventsOn(props.day).filter((e) => !e.allDay);

// Les événements qui se chevauchent se partagent la largeur, en colonnes.
const blocks = computed<Block[]>(() => {
  const events = timed();
  const placed = events.map((e) => {
    const start = minutesOfDay(e.startDate);
    const sameDayEnd = e.endDate.toDateString() === e.startDate.toDateString();
    const end = Math.max(start + 20, sameDayEnd ? minutesOfDay(e.endDate) : 24 * 60);
    return { e, start, end, col: 0, cols: 1 };
  });
  let group: typeof placed = [];
  let groupEnd = -1;
  const flush = () => {
    const cols = Math.max(1, ...group.map((p) => p.col + 1));
    group.forEach((p) => (p.cols = cols));
    group = [];
  };
  for (const p of placed) {
    if (p.start >= groupEnd) {
      flush();
      groupEnd = -1;
    }
    const used = new Set(group.filter((q) => q.end > p.start).map((q) => q.col));
    while (used.has(p.col)) p.col++;
    group.push(p);
    groupEnd = Math.max(groupEnd, p.end);
  }
  flush();

  return placed.map(({ e, start, end, col, cols }) => {
    const top = yOf(start);
    const height = Math.max(18, ((end - start) / 60) * HOUR - 3);
    const time = timeRange(e);
    return {
      id: e.id,
      title: e.title || 'Sans titre',
      sub: time + (e.location ? ` · ${e.location}` : ''),
      showSub: height >= 32,
      color: colorOfEvent(e),
      aria: `${e.title}, ${time}`,
      style: {
        top: `${top}px`,
        height: `${height}px`,
        left: `calc(56px + (100% - 72px) * ${col / cols})`,
        width: `calc((100% - 72px) / ${cols} - 2px)`
      }
    };
  });
});

// À l'ouverture, on fait défiler jusqu'au premier événement (ou 7:30).
const scroller = ref<HTMLElement | null>(null);
function scrollToStart() {
  const first = timed()[0];
  const minutes = first ? Math.min(minutesOfDay(first.startDate) - 30, 7.5 * 60) : 7.5 * 60;
  scroller.value?.scrollTo({ top: Math.max(0, yOf(minutes) - TOP) });
}
onMounted(scrollToStart);
watch(
  () => props.day,
  () => nextTick(scrollToStart)
);

// Double-clic dans la grille, hors d'un événement : nouvelle entrée à l'heure cliquée, au quart d'heure près.
function onCanvasDouble(e: MouseEvent) {
  if ((e.target as HTMLElement).closest('.block')) return;
  const y = e.clientY - (e.currentTarget as HTMLElement).getBoundingClientRect().top;
  const minutes = Math.max(0, Math.min(23 * 60, Math.round((((y - TOP) / HOUR) * 60) / 15) * 15));
  emit('new-at', new Date(props.day.getFullYear(), props.day.getMonth(), props.day.getDate(), 0, minutes));
}

function rectOf(e: MouseEvent): DetailTarget['anchor'] {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
}
</script>

<style scoped>
.events {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.allday {
  flex: none;
  display: flex;
  gap: 8px;
  padding: 6px 12px 6px 0;
  border-bottom: 1px solid var(--sep);
  max-height: 76px;
  overflow-y: auto;
}

.ad-label {
  flex: none;
  width: 44px;
  text-align: right;
  font-size: 10.5px;
  line-height: 20px;
  color: var(--fg2);
}

.ad-list {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-left: 8px;
}

.ad-chip {
  display: flex;
  height: 20px;
  align-items: center;
  padding: 0 8px;
  border-radius: 5px;
  background: var(--tt);
  color: var(--tx);
  font-size: 12px;
  font-weight: 600;
  min-width: 0;
}

.timeline {
  flex: 1;
  min-height: 0;
  min-width: 0;
  position: relative;
  overflow-y: auto;
}

.canvas {
  position: relative;
}

.hour {
  position: absolute;
  left: 0;
  right: 0;
  height: 0;
}

.label {
  position: absolute;
  left: 0;
  width: 44px;
  top: -7px;
  text-align: right;
  font-size: 10.5px;
  line-height: 14px;
  color: var(--fg2);
  font-variant-numeric: tabular-nums;
}

.rule {
  position: absolute;
  left: 52px;
  right: 12px;
  top: 0;
  border-top: 1px solid var(--line);
}

.block {
  position: absolute;
  display: flex;
  flex-direction: column;
  padding: 3px 8px;
  border-radius: 6px;
  overflow: hidden;
  background: var(--tt);
  color: var(--tx);
}

.b-title {
  font-size: 12px;
  font-weight: 600;
  line-height: 15px;
}

.b-sub {
  font-size: 11px;
  line-height: 14px;
}

.now {
  position: absolute;
  left: 0;
  right: 12px;
  height: 0;
  pointer-events: none;
}

.now .label {
  color: var(--today);
  font-weight: 600;
}

.now-dot {
  position: absolute;
  left: 49px;
  top: -4px;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--today);
}

.now-rule {
  position: absolute;
  left: 53px;
  right: 0;
  top: -1px;
  border-top: 1.5px solid var(--today);
}

.empty {
  position: absolute;
  top: 40%;
  left: 52px;
  right: 12px;
  text-align: center;
  color: var(--fg2);
}
</style>
