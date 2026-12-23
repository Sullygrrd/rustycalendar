<template>
  <div class="toolbar">
    <div class="side">
      <button type="button" class="icon-btn" aria-label="Afficher ou masquer la barre latérale" @click="emit('toggle-sidebar')">
        <svg width="18" height="14" viewBox="0 0 18 14" aria-hidden="true">
          <rect x="1" y="1" width="16" height="12" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.3" />
          <path d="M6.5 1.5v11" stroke="currentColor" stroke-width="1.3" />
        </svg>
      </button>
    </div>

    <div class="segmented" role="group" aria-label="Affichage">
      <button type="button" :aria-pressed="view === 'day'" @click="emit('set-view', 'day')">Jour</button>
      <button type="button" :aria-pressed="view === 'month'" @click="emit('set-view', 'month')">Mois</button>
      <button type="button" :aria-pressed="view === 'year'" @click="emit('set-view', 'year')">Année</button>
      <button type="button" :aria-pressed="view === 'reminders'" @click="emit('set-view', 'reminders')">Rappels</button>
    </div>

    <div class="side end">
      <button type="button" class="icon-btn" :aria-label="themeAria" :title="themeAria" @click="cycleTheme">
        <svg v-if="themePref === 'light'" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="8" cy="8" r="3" fill="none" stroke="currentColor" stroke-width="1.4" />
          <path d="M8 1.2v1.8M8 13v1.8M1.2 8h1.8M13 8h1.8M3.2 3.2l1.3 1.3M11.5 11.5l1.3 1.3M3.2 12.8l1.3-1.3M11.5 4.5l1.3-1.3" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
        </svg>
        <svg v-else-if="themePref === 'dark'" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <path d="M13.2 10.1A5.6 5.6 0 0 1 5.9 2.8a5.6 5.6 0 1 0 7.3 7.3z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" />
        </svg>
        <svg v-else width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4" />
          <path d="M8 2a6 6 0 0 1 0 12z" fill="currentColor" />
        </svg>
      </button>
      <button type="button" class="icon-btn" aria-label="Widgets de bureau" title="Widgets de bureau" @click="emit('open-gallery')">
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <rect x="1.5" y="1.5" width="5.5" height="5.5" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.3" />
          <rect x="9" y="1.5" width="5.5" height="5.5" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.3" />
          <rect x="1.5" y="9" width="5.5" height="5.5" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.3" />
          <rect x="9" y="9" width="5.5" height="5.5" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.3" />
        </svg>
      </button>
      <button type="button" class="icon-btn" aria-label="Nouvelle entrée" title="Nouvelle entrée" @click="emit('new-entry')">
        <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
          <path d="M7 1.5v11M1.5 7h11" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
        </svg>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { ViewMode } from '../types';
import { cycleTheme, nextThemeLabel, themePref, THEME_LABEL } from '../theme';

defineProps<{ view: ViewMode }>();
const emit = defineEmits<{
  'toggle-sidebar': [];
  'set-view': [view: ViewMode];
  'new-entry': [];
  'open-gallery': [];
}>();

const themeAria = computed(
  () => `Apparence : ${THEME_LABEL[themePref.value]} (cliquer pour ${nextThemeLabel.value.toLowerCase()})`
);
</script>

<style scoped>
.toolbar {
  height: 52px;
  flex: none;
  display: flex;
  align-items: center;
  padding: 0 12px;
  border-bottom: 1px solid var(--sep);
}

.side {
  flex: 1;
  display: flex;
  gap: 2px;
}

.side.end {
  justify-content: flex-end;
}
</style>
