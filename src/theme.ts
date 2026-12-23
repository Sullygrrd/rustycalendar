// Apparence : Système (suit Windows), Clair ou Sombre. Le choix est partagé avec les widgets.

import { computed, ref, watchEffect } from 'vue';

export type ThemePref = 'system' | 'light' | 'dark';

const KEY = 'rustycalendar_theme';
const ORDER: ThemePref[] = ['system', 'light', 'dark'];
export const THEME_LABEL: Record<ThemePref, string> = { system: 'Système', light: 'Clair', dark: 'Sombre' };

function readPref(): ThemePref {
  const v = localStorage.getItem(KEY);
  return v === 'light' || v === 'dark' || v === 'system' ? v : 'system';
}

const media = window.matchMedia('(prefers-color-scheme: dark)');
const systemDark = ref(media.matches);
media.addEventListener('change', (e) => (systemDark.value = e.matches));

export const themePref = ref<ThemePref>(readPref());
export const isDark = computed(() => themePref.value === 'dark' || (themePref.value === 'system' && systemDark.value));

/** Système → Clair → Sombre → Système. */
export function cycleTheme(): void {
  themePref.value = ORDER[(ORDER.indexOf(themePref.value) + 1) % ORDER.length];
  localStorage.setItem(KEY, themePref.value);
}

export const nextThemeLabel = computed(() => THEME_LABEL[ORDER[(ORDER.indexOf(themePref.value) + 1) % ORDER.length]]);

let started = false;

export function startTheme(): void {
  if (started) return;
  started = true;
  watchEffect(() => {
    document.documentElement.dataset.theme = isDark.value ? 'dark' : 'light';
  });
  window.addEventListener('storage', (e) => {
    if (e.key === KEY) themePref.value = readPref();
  });
}
