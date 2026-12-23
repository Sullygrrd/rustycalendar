<template>
  <div class="toast-zone" role="status" aria-live="polite">
    <div v-if="message" class="toast">
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
        <circle cx="8" cy="8" r="7.5" fill="#2e9e4a" />
        <path d="M4.8 8.3l2.1 2.1 4.3-4.6" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
      {{ message }}
    </div>
  </div>
</template>

<script setup lang="ts">
defineProps<{ message: string | null }>();
</script>

<style scoped>
.toast-zone {
  position: fixed;
  left: 50%;
  bottom: 22px;
  transform: translateX(-50%);
  z-index: 40;
  pointer-events: none;
}

.toast {
  display: flex;
  align-items: center;
  gap: 8px;
  background: var(--toast);
  color: #fff;
  border-radius: 20px;
  padding: 8px 16px 8px 12px;
  font-size: 13px;
  white-space: nowrap;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
}
</style>
