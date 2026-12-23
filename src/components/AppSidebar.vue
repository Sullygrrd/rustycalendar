<template>
  <aside class="sidebar" aria-label="Barre latérale">
    <div>
      <div class="mini-head">
        <span class="mini-title">{{ title }}</span>
        <div class="mini-nav">
          <button type="button" aria-label="Mois précédent" @click="emit('shift', -1)">
            <svg width="8" height="12" viewBox="0 0 8 12" aria-hidden="true"><path d="M6 1L1.5 6 6 11" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
          </button>
          <button type="button" aria-label="Mois suivant" @click="emit('shift', 1)">
            <svg width="8" height="12" viewBox="0 0 8 12" aria-hidden="true"><path d="M2 1l4.5 5L2 11" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
          </button>
        </div>
      </div>
      <div class="mini-grid letters" aria-hidden="true">
        <span v-for="(l, i) in WEEKDAYS_LETTER" :key="i">{{ l }}</span>
      </div>
      <div class="mini-grid">
        <button
          v-for="d in days"
          :key="d.key"
          type="button"
          class="mini-day"
          :class="{ out: !d.inMonth, today: d.today, sel: d.selected }"
          :aria-label="d.aria"
          :aria-current="d.today ? 'date' : undefined"
          @click="emit('pick', d.date)"
          @dblclick="emit('new-entry', d.date)"
        >{{ d.date.getDate() }}</button>
      </div>
    </div>

    <!-- Calendriers : local et CalDAV (phase 3) -->
    <section aria-labelledby="cal-title">
      <div class="sec-head">
        <h2 id="cal-title">Calendriers</h2>
        <button
          v-if="cal.accounts.length"
          type="button"
          class="mini-btn"
          :class="{ spin: syncState.running }"
          aria-label="Actualiser les calendriers"
          title="Actualiser"
          :disabled="syncState.running"
          @click="syncAll(true)"
        >
          <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M10.2 4.6A4.4 4.4 0 1 0 10.4 7" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /><path d="M10.6 1.6v3.2H7.4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </button>
      </div>
      <label class="cal-row">
        <input type="checkbox" :checked="cal.localVisible" @change="setLocalVisible(($event.target as HTMLInputElement).checked)" />
        <span class="box local" aria-hidden="true" />
        <span class="truncate">Sur cet appareil</span>
      </label>

      <div v-for="a in cal.accounts" :key="a.id" class="account">
        <div class="acc-head">
          <span class="acc-name truncate" :title="a.label">{{ a.label }}</span>
          <button
            type="button"
            class="mini-btn"
            :aria-label="`Options du compte ${a.label}`"
            :aria-expanded="menuFor === a.id"
            @click="toggleMenu(a.id)"
          >
            <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><circle cx="2.5" cy="6" r="1.1" fill="currentColor" /><circle cx="6" cy="6" r="1.1" fill="currentColor" /><circle cx="9.5" cy="6" r="1.1" fill="currentColor" /></svg>
          </button>
        </div>
        <div v-if="menuFor === a.id" class="menu" role="menu">
          <button type="button" role="menuitem" @click="refresh">Actualiser</button>
          <button v-if="a.kind === 'ics'" type="button" role="menuitem" @click="editAccount(a.id)">Modifier le lien…</button>
          <button v-else type="button" role="menuitem" @click="editAccount(a.id)">Mot de passe et calendriers…</button>
          <button type="button" role="menuitem" class="danger" @click="askRemove(a.id)">Supprimer le compte…</button>
        </div>
        <div v-if="confirmFor === a.id" class="confirm" role="alertdialog" aria-label="Supprimer le compte">
          <p>Retirer ce compte de RustyCalendar ? Rien n’est supprimé sur le serveur.</p>
          <div class="confirm-actions">
            <button type="button" class="link" @click="confirmFor = null">Annuler</button>
            <button type="button" class="link danger" @click="remove(a.id)">Retirer</button>
          </div>
        </div>
        <label v-for="c in a.calendars" :key="c.url" class="cal-row">
          <input type="checkbox" :checked="c.enabled" @change="setCalendarEnabled(a.id, c.url, ($event.target as HTMLInputElement).checked)" />
          <span class="box" :style="{ '--box': c.color ?? 'var(--fg2)' }" aria-hidden="true" />
          <span class="truncate" :title="c.name">{{ c.name }}</span>
        </label>
        <p class="acc-status" :class="{ err: a.error }" role="status">
          {{ statusOf(a) }}
          <button v-if="needsPassword(a)" type="button" class="link" @click="editAccount(a.id)">Saisir le mot de passe</button>
        </p>
      </div>

      <button type="button" class="add-acc" @click="emit('add-account')">
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M5 1v8M1 5h8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
        Ajouter un compte CalDAV ou un lien ICS
      </button>
    </section>

    <section>
      <h2>Types</h2>
      <ul class="legend">
        <li class="t-pro"><span class="dot" />Professionnel, travail</li>
        <li class="t-perso"><span class="dot" />Personnel</li>
        <li class="t-sante"><span class="dot" />Santé</li>
        <li class="t-autre"><span class="dot" />Autre</li>
      </ul>
    </section>

    <section>
      <h2>Priorité des tâches</h2>
      <ul class="legend">
        <li><span class="marks">!</span>Basse</li>
        <li><span class="marks">!!</span>Moyenne</li>
        <li><span class="marks">!!!</span>Haute</li>
      </ul>
    </section>

    <p class="storage">
      <svg width="13" height="13" viewBox="0 0 14 14" aria-hidden="true"><rect x="1.5" y="3" width="11" height="8" rx="2" fill="none" stroke="currentColor" stroke-width="1.2" /><circle cx="10" cy="7" r="0.9" fill="currentColor" /></svg>
      Entrées locales stockées sur cet appareil (localStorage)
    </p>
  </aside>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { cap, DAYS, dayKey, fmtTime, isToday, monthGrid, MONTHS, MONTHS_SHORT, sameDay, WEEKDAYS_LETTER } from '../dates';
import { cal, type Account } from '../calendars';
import { removeAccount, setCalendarEnabled, setLocalVisible, syncAll, syncState } from '../caldav';

const props = defineProps<{ cursor: Date; selected: Date }>();
const emit = defineEmits<{
  pick: [date: Date];
  shift: [months: number];
  'add-account': [];
  'edit-account': [id: string];
  'new-entry': [date: Date];
}>();

// ---------- Comptes CalDAV ----------
const menuFor = ref<string | null>(null);
const confirmFor = ref<string | null>(null);

function toggleMenu(id: string) {
  confirmFor.value = null;
  menuFor.value = menuFor.value === id ? null : id;
}

function refresh() {
  menuFor.value = null;
  void syncAll(true);
}

function editAccount(id: string) {
  menuFor.value = null;
  emit('edit-account', id);
}

function askRemove(id: string) {
  menuFor.value = null;
  confirmFor.value = id;
}

function remove(id: string) {
  confirmFor.value = null;
  void removeAccount(id);
}

// Les abonnements ICS n'ont pas de mot de passe : rien à demander.
const needsPassword = (a: Account) => a.kind !== 'ics' && (a.error?.code === 'auth' || a.error?.code === 'no_password');

function statusOf(a: Account): string {
  if (a.error) return a.error.message;
  if (syncState.running && !a.syncedAt) return 'Synchronisation…';
  if (!a.syncedAt) return 'Pas encore synchronisé';
  const d = new Date(a.syncedAt);
  return isToday(d) ? `Synchronisé à ${fmtTime(d)}` : `Synchronisé le ${d.getDate()} ${MONTHS_SHORT[d.getMonth()]} à ${fmtTime(d)}`;
}

// Fermer le menu d'un compte en cliquant ailleurs.
const onDocClick = (e: MouseEvent) => {
  if (!(e.target as HTMLElement).closest('.account')) menuFor.value = null;
};
onMounted(() => document.addEventListener('mousedown', onDocClick));
onBeforeUnmount(() => document.removeEventListener('mousedown', onDocClick));

const title = computed(() => `${cap(MONTHS[props.cursor.getMonth()])} ${props.cursor.getFullYear()}`);

const days = computed(() =>
  monthGrid(props.cursor).map((date) => ({
    date,
    key: dayKey(date),
    inMonth: date.getMonth() === props.cursor.getMonth(),
    today: isToday(date),
    selected: sameDay(date, props.selected) && !isToday(date),
    aria: `${cap(DAYS[date.getDay()])} ${date.getDate()} ${MONTHS[date.getMonth()]} ${date.getFullYear()}`
  }))
);
</script>

<style scoped>
.sidebar {
  width: 200px;
  flex: none;
  background: var(--side);
  border-right: 1px solid var(--sep);
  padding: 16px 14px 14px;
  display: flex;
  flex-direction: column;
  gap: 20px;
  overflow-y: auto;
}

.mini-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
  padding-left: 2px;
}

.mini-title {
  font-size: 12.5px;
  font-weight: 600;
}

.mini-nav {
  display: flex;
  gap: 2px;
}

.mini-nav button {
  width: 22px;
  height: 22px;
  border-radius: 5px;
  color: var(--fg2);
  display: flex;
  align-items: center;
  justify-content: center;
}

.mini-nav button:hover {
  background: var(--hover);
}

.mini-grid {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  row-gap: 1px;
}

.letters {
  text-align: center;
  font-size: 10px;
  font-weight: 600;
  color: var(--fg2);
  margin-bottom: 2px;
}

.mini-day {
  width: 22px;
  height: 22px;
  margin: 0 auto;
  border-radius: 11px;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  text-align: center;
}

.mini-day.out {
  color: var(--fg2);
}

.mini-day.sel {
  background: var(--minisel);
  font-weight: 600;
}

.mini-day.today {
  background: var(--today);
  color: #fff;
  font-weight: 600;
}

h2 {
  margin: 0 0 6px 2px;
  font-size: 11px;
  font-weight: 600;
  color: var(--fg2);
}

.legend {
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 12.5px;
  padding-left: 2px;
}

.legend li {
  display: flex;
  align-items: center;
  gap: 8px;
}

.dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: var(--tc);
}

.marks {
  width: 24px;
  font-weight: 700;
  color: var(--icon);
}

.sec-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 4px;
}

.sec-head h2 {
  margin-bottom: 0;
}

.mini-btn {
  width: 20px;
  height: 20px;
  border-radius: 5px;
  color: var(--fg2);
  display: flex;
  align-items: center;
  justify-content: center;
  flex: none;
}

.mini-btn:hover {
  background: var(--hover);
}

.mini-btn.spin svg {
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.cal-row {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 24px;
  padding: 0 2px;
  font-size: 12.5px;
  border-radius: 5px;
  min-width: 0;
}

.cal-row input {
  position: absolute;
  opacity: 0;
  width: 1px;
  height: 1px;
}

.box {
  --box: var(--accent);
  flex: none;
  width: 13px;
  height: 13px;
  border-radius: 4px;
  border: 1.5px solid var(--box);
}

.box.local {
  --box: var(--fg2);
}

.cal-row input:checked + .box {
  background: var(--box);
  box-shadow: inset 0 0 0 2px var(--side);
}

.cal-row input:focus-visible + .box {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.account {
  position: relative;
  margin-top: 8px;
}

.acc-head {
  display: flex;
  align-items: center;
  gap: 4px;
  padding-left: 2px;
}

.acc-name {
  flex: 1;
  min-width: 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--fg2);
}

.acc-status {
  padding: 1px 2px 0 23px;
  font-size: 10.5px;
  line-height: 14px;
  color: var(--fg2);
  overflow-wrap: anywhere;
}

.acc-status.err {
  color: var(--today);
}

.link {
  color: var(--accent);
  font-size: inherit;
  text-decoration: underline;
  text-underline-offset: 2px;
}

.link.danger,
.menu .danger {
  color: var(--today);
}

.menu {
  position: absolute;
  z-index: 5;
  right: 0;
  top: 22px;
  width: 190px;
  padding: 4px;
  border-radius: 8px;
  background: var(--pop);
  box-shadow: 0 0 0 0.5px rgba(0, 0, 0, 0.15), 0 8px 24px rgba(0, 0, 0, 0.18);
  display: flex;
  flex-direction: column;
}

.menu button {
  text-align: left;
  padding: 5px 8px;
  border-radius: 5px;
  font-size: 12.5px;
}

.menu button:hover {
  background: var(--accent);
  color: #fff;
}

.confirm {
  margin: 4px 0;
  padding: 8px;
  border-radius: 8px;
  background: var(--card);
  font-size: 11.5px;
  line-height: 15px;
}

.confirm-actions {
  display: flex;
  justify-content: flex-end;
  gap: 12px;
  margin-top: 6px;
}

.add-acc {
  margin-top: 8px;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 3px 2px;
  font-size: 12px;
  color: var(--fg2);
  border-radius: 5px;
}

.add-acc:hover {
  color: var(--fg);
}

.storage {
  margin-top: auto;
  display: flex;
  gap: 7px;
  align-items: flex-start;
  font-size: 11px;
  line-height: 14px;
  color: var(--fg2);
  padding-left: 2px;
}

.storage svg {
  flex: none;
  margin-top: 1px;
}
</style>
