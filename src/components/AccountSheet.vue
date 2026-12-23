<template>
  <div class="backdrop" @mousedown.self="emit('close')">
    <form class="sheet" role="dialog" aria-modal="true" aria-labelledby="acc-title" @submit.prevent="submit()">
      <h2 id="acc-title">{{ account ? (isFeed ? 'Abonnement ICS' : 'Compte CalDAV') : 'Ajouter un compte' }}</h2>

      <div v-if="!account" class="seg" role="radiogroup" aria-label="Type de compte">
        <button type="button" role="radio" :aria-checked="mode === 'caldav'" :class="{ on: mode === 'caldav' }" @click="mode = 'caldav'">Compte CalDAV</button>
        <button type="button" role="radio" :aria-checked="mode === 'ics'" :class="{ on: mode === 'ics' }" @click="mode = 'ics'">Abonnement ICS</button>
      </div>

      <template v-if="step === 'form'">
        <div v-if="isFeed" class="group">
          <div class="field">
            <label for="a-url">Lien du calendrier</label>
            <input
              id="a-url"
              ref="firstInput"
              v-model="url"
              type="url"
              inputmode="url"
              autocomplete="url"
              spellcheck="false"
              required
              placeholder="https://exemple.fr/calendrier.ics"
            />
          </div>
        </div>
        <div v-else class="group">
          <div class="field">
            <label for="a-url">Adresse du serveur</label>
            <input
              id="a-url"
              ref="firstInput"
              v-model="url"
              type="url"
              inputmode="url"
              autocomplete="url"
              spellcheck="false"
              required
              placeholder="https://cloud.exemple.fr/remote.php/dav"
            />
          </div>
          <div class="field">
            <label for="a-user">Identifiant</label>
            <input id="a-user" v-model="username" type="text" autocomplete="username" spellcheck="false" required />
          </div>
          <div class="field">
            <label for="a-pass">Mot de passe</label>
            <input id="a-pass" ref="passInput" v-model="password" type="password" autocomplete="current-password" required />
          </div>
        </div>
        <template v-if="isFeed">
          <p class="hint">Collez le lien d’un calendrier au format <code>.ics</code> (<code>webcal://</code> fonctionne aussi). Pour Google Agenda : calendrier › Partager avec d’autres personnes › « Adresse iCal secrète » (calendrier public uniquement). Le calendrier est en lecture seule et se rafraîchit tout seul.</p>
        </template>
        <template v-else>
          <p class="hint">
            Nextcloud : l’adresse est celle de votre Nextcloud suivie de <code>/remote.php/dav</code>. Avec la validation en deux
            étapes, créez un mot de passe d’application dans Paramètres personnels › Sécurité.
          </p>
          <p class="hint">Le mot de passe est rangé dans le Gestionnaire d’identification Windows, jamais dans l’app.</p>
        </template>
      </template>

      <template v-else>
        <p class="hint">{{ found.length }} {{ found.length > 1 ? 'calendriers trouvés' : 'calendrier trouvé' }} pour {{ username }}. Cochez ceux à afficher.</p>
        <div class="group list">
          <label v-for="c in found" :key="c.url" class="cal">
            <input v-model="enabled" type="checkbox" :value="c.url" />
            <span class="box" :style="{ '--box': c.color ?? 'var(--fg2)' }" aria-hidden="true" />
            <span class="name truncate">{{ c.name }}</span>
            <span class="tags">{{ tagsOf(c) }}</span>
          </label>
        </div>
      </template>

      <p v-if="error" class="error" role="alert">{{ error }}</p>

      <div class="actions">
        <button v-if="step === 'pick'" type="button" class="btn back" :disabled="busy" @click="step = 'form'">Retour</button>
        <button type="button" class="btn" :disabled="busy" @click="emit('close')">Annuler</button>
        <button v-if="step === 'form'" type="submit" class="btn-primary" :disabled="busy || !canConnect">{{ busy ? (isFeed ? 'Chargement…' : 'Connexion…') : (isFeed ? (account ? 'Mettre à jour le lien' : 'Ajouter le calendrier') : 'Se connecter') }}</button>
        <button v-else type="submit" class="btn-primary" :disabled="busy || enabled.length === 0">
          {{ busy ? 'Synchronisation…' : account ? 'Enregistrer' : 'Ajouter le compte' }}
        </button>
      </div>
    </form>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import type { Account, CalendarInfo } from '../calendars';
import { addFeed, discover, errorMessage, saveAccount } from '../caldav';

const props = defineProps<{ account?: Account | null }>();
const emit = defineEmits<{ close: []; toast: [message: string] }>();

const step = ref<'form' | 'pick'>('form');
const url = ref(props.account?.url ?? '');
const username = ref(props.account?.username ?? '');
const mode = ref<'caldav' | 'ics'>(props.account?.kind === 'ics' ? 'ics' : 'caldav');

// Un compte ICS, ou un nouvel abonnement choisi, n'utilise ni identifiant ni mot de passe.
const isFeed = computed(() => mode.value === 'ics' || props.account?.kind === 'ics');
// Le mot de passe ne vit que dans ce formulaire, puis part vers Rust. Il n'est jamais relu.
const password = ref('');
const found = ref<CalendarInfo[]>([]);
const enabled = ref<string[]>([]);
const busy = ref(false);
const error = ref('');

const canConnect = computed(() =>
  isFeed.value ? url.value.trim() !== '' : url.value.trim() !== '' && username.value.trim() !== '' && password.value !== ''
);

function submit() {
  if (isFeed.value) void feedSubmit();
  else if (step.value === 'form') void connect();
  else void save();
}

async function feedSubmit() {
  if (busy.value || !canConnect.value) return;
  busy.value = true;
  error.value = '';
  try {
    const saved = await addFeed(url.value, props.account?.id);
    emit('toast', `${saved.label} : calendrier synchronisé (lecture seule)`);
    emit('close');
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}

function tagsOf(c: CalendarInfo): string {
  const parts = [];
  if (c.components.includes('VEVENT')) parts.push('événements');
  if (c.components.includes('VTODO')) parts.push('tâches');
  let s = parts.join(', ');
  if (!c.writable) s += s ? ' · lecture seule' : 'lecture seule';
  return s;
}

async function connect() {
  if (!canConnect.value || busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    found.value = await discover(url.value.trim(), username.value.trim(), password.value);
    // Compte existant : on garde les choix précédents ; nouveaux calendriers cochés.
    const previous = props.account?.calendars ?? [];
    enabled.value = found.value
      .filter((c) => {
        const p = previous.find((x) => x.url === c.url);
        return p ? p.enabled : true;
      })
      .map((c) => c.url);
    step.value = 'pick';
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}

async function save() {
  if (busy.value || enabled.value.length === 0) return;
  busy.value = true;
  error.value = '';
  try {
    const saved = await saveAccount({
      id: props.account?.id,
      url: url.value,
      username: username.value,
      password: password.value,
      calendars: found.value,
      enabled: enabled.value
    });
    password.value = '';
    const n = enabled.value.length;
    emit(
      'toast',
      saved.error
        ? `Compte enregistré, synchronisation impossible : ${saved.error.message}`
        : `${saved.label} : ${n} ${n > 1 ? 'calendriers synchronisés' : 'calendrier synchronisé'}`
    );
    emit('close');
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}

const firstInput = ref<HTMLInputElement | null>(null);
const passInput = ref<HTMLInputElement | null>(null);
const onKey = (e: KeyboardEvent) => e.key === 'Escape' && !busy.value && emit('close');
onMounted(() => {
  // Abonnement ICS ou nouveau compte : directement sur l'adresse. Compte existant avec mot de passe refusé : au mot de passe.
  void nextTick(() => (isFeed.value || !props.account ? firstInput.value : passInput.value)?.focus());
  window.addEventListener('keydown', onKey);
});
onBeforeUnmount(() => {
  password.value = '';
  window.removeEventListener('keydown', onKey);
});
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
  padding-top: 64px;
}

.sheet {
  width: 420px;
  max-height: calc(100vh - 80px);
  overflow-y: auto;
  background: var(--sheet);
  border-radius: 12px;
  box-shadow: 0 0 0 0.5px rgba(0, 0, 0, 0.15), 0 20px 48px rgba(0, 0, 0, 0.22);
  padding: 14px 16px 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

h2 {
  text-align: center;
  font-size: 13px;
  font-weight: 600;
}

.group {
  background: var(--card);
  border-radius: 10px;
  overflow: hidden;
}

.group > * + * {
  border-top: 1px solid var(--sep);
}

.field {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 12px;
  min-height: 40px;
}

.field label {
  flex: none;
  width: 118px;
  font-size: 12.5px;
}

.field input {
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  font-size: 13px;
  padding: 10px 0;
  outline-offset: 2px;
}

::placeholder {
  color: var(--fg2);
}

.hint {
  font-size: 11.5px;
  line-height: 16px;
  color: var(--fg2);
  padding: 0 4px;
}

.hint code {
  font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
  font-size: 11px;
  color: var(--fg);
}

.list {
  max-height: 260px;
  overflow-y: auto;
}

.cal {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 0 12px;
  min-height: 36px;
  font-size: 13px;
}

.cal input {
  position: absolute;
  opacity: 0;
  width: 1px;
  height: 1px;
}

.box {
  flex: none;
  width: 14px;
  height: 14px;
  border-radius: 4px;
  border: 1.5px solid var(--box);
}

.cal input:checked + .box {
  background: var(--box);
  box-shadow: inset 0 0 0 2px var(--card);
}

.cal input:focus-visible + .box {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.name {
  flex: 1;
  min-width: 0;
}

.tags {
  flex: none;
  font-size: 11px;
  color: var(--fg2);
}

.error {
  font-size: 12px;
  line-height: 16px;
  color: var(--today);
  padding: 0 4px;
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.actions .back {
  margin-right: auto;
}

.seg {
  display: flex;
  gap: 4px;
  padding: 3px;
  background: var(--card);
  border-radius: 9px;
}

.seg button {
  flex: 1;
  padding: 6px 8px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--fg2);
  font-size: 12.5px;
  font-family: inherit;
  cursor: pointer;
}

.seg button.on {
  background: var(--seg-on, rgba(255, 255, 255, 0.12));
  color: var(--fg);
  font-weight: 600;
}

.seg button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}
</style>
