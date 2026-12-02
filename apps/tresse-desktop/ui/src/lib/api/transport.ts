import type { BackendEvent } from '#lib/types.ts';

/** Moyen de parler au backend : Tauri en vrai, simulateur de prévisualisation dans un navigateur. */
export interface Transport {
  call<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  subscribe(onEvent: (event: BackendEvent) => void): Promise<void>;
}

/** Vrai dans la WebView de Tauri (le pont IPC est injecté avant le chargement de la page). */
export function isTauri(): boolean {
  return typeof globalThis === 'object' && '__TAURI_INTERNALS__' in globalThis;
}
