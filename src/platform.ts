// Accès à Tauri, protégé pour que le front reste utilisable dans un navigateur (npm run dev)

import { invoke } from '@tauri-apps/api/core';
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event';

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T | undefined> {
  if (!isTauri()) return undefined;
  return invoke<T>(command, args);
}

export async function broadcast(event: string, payload?: unknown): Promise<void> {
  if (!isTauri()) return;
  await emit(event, payload);
}

export async function onEvent<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<T>(event, (e) => handler(e.payload));
}
