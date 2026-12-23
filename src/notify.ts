// Messages courts (toasts) émis hors des composants, par exemple après une synchronisation.

import { reactive } from 'vue';

export const toastBus = reactive({ message: '', seq: 0 });

export function notify(message: string): void {
  toastBus.message = message;
  toastBus.seq++;
}
