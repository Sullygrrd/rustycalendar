<template>
  <!-- Bandeau de mise à jour disponible, affiché au-dessus de la barre d'outils -->
  <div class="update-banner">
    <div class="info">
      <svg class="icon" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
        <circle cx="8" cy="8" r="7.5" fill="none" stroke="currentColor" stroke-width="1.4" />
        <path d="M8 4.5v4.5M8 11.6l-.02.02" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
      </svg>
      <span v-if="installing" class="text">
        Mise à jour {{ version }} — téléchargement… {{ progress }} %
      </span>
      <span v-else class="text">
        Une mise à jour est disponible : {{ version }}
      </span>
    </div>
    <div class="actions">
      <button
        v-if="!installing"
        type="button"
        class="btn install"
        @click="$emit('install')"
      >
        Installer
      </button>
      <button
        v-if="!installing"
        type="button"
        class="btn later"
        @click="$emit('dismiss')"
      >
        Plus tard
      </button>
      <span v-else class="progress-bar"><span class="fill" :style="{ width: progress + '%' }" /></span>
    </div>
  </div>
</template>

<script setup lang="ts">
defineProps<{ version: string; installing: boolean; progress: number }>();
defineEmits<{ install: []; dismiss: [] }>();
</script>

<style scoped>
.update-banner {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 16px;
  background: var(--accent-soft, #eaf3fd);
  border-bottom: 1px solid var(--border, #d7dee8);
  font-size: 13px;
  flex: none;
}

.info {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex: 1;
  color: var(--fg, #222);
}

.icon {
  flex: none;
  color: #3d7fd4;
}

.text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}

.btn {
  border: none;
  border-radius: 14px;
  padding: 5px 14px;
  font-size: 12.5px;
  cursor: pointer;
}

.install {
  background: #3d7fd4;
  color: #fff;
}

.install:hover {
  background: #3571bf;
}

.later {
  background: transparent;
  color: var(--fg2, #666);
}

.later:hover {
  background: rgba(0, 0, 0, 0.06);
}

.progress-bar {
  width: 120px;
  height: 6px;
  border-radius: 3px;
  background: rgba(0, 0, 0, 0.1);
  overflow: hidden;
}

.fill {
  display: block;
  height: 100%;
  background: #3d7fd4;
  transition: width 0.3s ease;
}
</style>