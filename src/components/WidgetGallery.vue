<template>
  <div class="backdrop" @mousedown.self="emit('close')">
    <div class="gallery" role="dialog" aria-modal="true" aria-labelledby="gal-title">
      <div>
        <h2 id="gal-title">Widgets de bureau</h2>
        <p class="hint">Un widget ajouté s'ouvre sur le bureau Windows. Faites-le glisser pour le placer ; étirez ses bords pour changer sa taille ; clic droit pour le retirer. Les widgets « Tâches » et « Événements à venir » peuvent s'ajouter plusieurs fois, chacun avec sa propre liste : le menu déroulant dans le widget choisit la liste affichée parmi celles réellement présentes dans vos comptes CalDAV.</p>
        <p v-if="!tauri" class="hint warn">Les widgets ne s'ouvrent que dans l'application (npm run tauri dev), pas dans un navigateur.</p>
      </div>

      <div class="grid">
        <div v-for="g in items" :key="g.key" class="card">
          <div class="stage">
            <div class="frame" :style="{ width: g.w * g.scale + 'px', height: g.h * g.scale + 'px' }">
              <div class="scaled" :style="{ transform: `scale(${g.scale})` }">
                <DesktopWidget :kind="g.kind" preview />
              </div>
            </div>
          </div>
          <div class="meta">
            <div>
              <div class="name">{{ g.name }}<span v-if="g.count > 1" class="count">×{{ g.count }}</span></div>
              <div class="size">{{ g.size }}</div>
            </div>
            <button
              type="button"
              class="pill"
              :class="{ added: g.added }"
              :aria-pressed="g.added"
              :disabled="!tauri || busy"
              @click="toggle(g, g.added)"
            >{{ g.added ? 'Ajouté' : 'Ajouter' }}</button>
          </div>
        </div>
      </div>

      <div class="footer">
        <label class="auto">
          <input type="checkbox" :checked="autostart" :disabled="!tauri" @change="setAutostart(($event.target as HTMLInputElement).checked)" />
          Lancer RustyCalendar au démarrage de Windows
        </label>
        <button type="button" class="btn-primary" @click="emit('close')">Terminé</button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import DesktopWidget from './DesktopWidget.vue';
import { isTauri } from '../platform';
import { addWidget, autostartWanted, removeWidget, setAutostartWanted, widgets, WIDGET_SIZES, type WidgetKind } from '../widgets';

const emit = defineEmits<{ close: []; toast: [message: string] }>();

const tauri = isTauri();
const busy = ref(false);
const autostart = ref(autostartWanted());

interface CatalogItem {
  key: string;
  kind: WidgetKind;
  name: string;
  size: string;
  scale: number;
}

const CATALOG: CatalogItem[] = [
  { key: 'today-s', kind: 'today-s', name: "Aujourd'hui", size: 'Petit, 170 × 170', scale: 0.68 },
  { key: 'today-m', kind: 'today-m', name: "Aujourd'hui", size: 'Moyen, 360 × 170', scale: 0.62 },
  { key: 'month', kind: 'month', name: 'Mois', size: 'Grand, 360 × 380', scale: 0.31 },
  { key: 'tasks', kind: 'tasks', name: 'Tâches', size: 'Moyen, 360 × 170', scale: 0.62 },
  { key: 'events', kind: 'events', name: 'Événements à venir', size: 'Moyen, 360 × 190', scale: 0.62 }
];

const items = computed(() =>
  CATALOG.map((c) => {
    const count = widgets.list.filter((w) => w.kind === c.kind).length;
    // Les widgets « Tâches » et « Événements à venir » acceptent plusieurs instances sur le bureau :
    // le bouton « Ajouter » crée toujours une nouvelle instance, dont la liste CalDAV affichée se
    // choisit dans le menu déroulant du widget (retirer au cas par cas via le clic droit).
    const added = c.kind !== 'tasks' && c.kind !== 'events' && count > 0;
    return { ...c, w: WIDGET_SIZES[c.kind][0], h: WIDGET_SIZES[c.kind][1], count, added };
  })
);

async function toggle(item: CatalogItem, added: boolean) {
  busy.value = true;
  try {
    if (added) {
      for (const w of widgets.list.filter((x) => x.kind === item.kind)) await removeWidget(w.id);
      emit('toast', `Widget « ${item.name} » retiré du bureau`);
    } else {
      await addWidget(item.kind);
      emit('toast', `Widget « ${item.name} » ajouté au bureau`);
    }
  } catch (err) {
    console.error(err);
    emit('toast', "Le widget n'a pas pu s'ouvrir");
  } finally {
    busy.value = false;
  }
}

async function setAutostart(value: boolean) {
  autostart.value = value;
  try {
    await setAutostartWanted(value);
  } catch (err) {
    console.error(err);
    emit('toast', "Le démarrage avec Windows n'a pas pu être modifié");
  }
}

const onKey = (e: KeyboardEvent) => e.key === 'Escape' && emit('close');
onMounted(() => window.addEventListener('keydown', onKey));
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
  padding-top: 44px;
}

.gallery {
  width: 560px;
  max-height: calc(100vh - 60px);
  overflow-y: auto;
  background: var(--sheet);
  border-radius: 12px;
  box-shadow: 0 0 0 0.5px rgba(0, 0, 0, 0.15), 0 20px 48px rgba(0, 0, 0, 0.22);
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

h2 {
  font-size: 15px;
  line-height: 20px;
  font-weight: 600;
}

.hint {
  margin-top: 2px;
  font-size: 12px;
  line-height: 16px;
  color: var(--fg2);
}

.hint.warn {
  color: var(--c-sante-text);
}

.grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.card {
  background: var(--card);
  border-radius: 10px;
  padding: 8px 8px 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.stage {
  height: 126px;
  border-radius: 7px;
  background: #9db4cc;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

:root[data-theme='dark'] .stage {
  background: #2a3646;
}

.frame {
  position: relative;
  overflow: hidden;
}

.scaled {
  position: absolute;
  left: 0;
  top: 0;
  transform-origin: 0 0;
  pointer-events: none;
}

.meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 4px;
}

.name {
  font-size: 13px;
  line-height: 17px;
  font-weight: 600;
}

/* Badge du nombre d'instances du widget déjà sur le bureau. */
.count {
  margin-left: 6px;
  font-size: 11px;
  font-weight: 600;
  color: var(--accent, #3b82f6);
}

.size {
  font-size: 11.5px;
  line-height: 15px;
  color: var(--fg2);
}

.pill {
  flex: none;
  height: 26px;
  padding: 0 12px;
  border-radius: 13px;
  font-size: 12px;
  font-weight: 600;
  color: #fff;
  background: var(--accent);
}

.pill.added {
  color: var(--fg2);
  background: transparent;
  border: 1px solid var(--btn-line);
}

.pill:disabled {
  opacity: 0.5;
}

.footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 0 2px;
}

.auto {
  display: flex;
  gap: 8px;
  align-items: center;
  font-size: 12.5px;
}

.auto input {
  width: 15px;
  height: 15px;
  accent-color: var(--accent);
}
</style>
