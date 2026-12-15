// Apparence appliquée à cette fenêtre (police, zoom, densité) ; les autres fenêtres la reprennent
// quand Réglages l'enregistre (événement `storage`).
import { untrack } from 'svelte';
import { type Appearance, DEFAULT_APPEARANCE, fontStack, parseAppearance, STORAGE_KEY } from '#lib/appearance.ts';
import { isTauri } from '#lib/api/transport.ts';

class AppearanceState {
  current = $state<Appearance>({ ...DEFAULT_APPEARANCE });
}

export const appearance = new AppearanceState();

/** Préférence enregistrée (défauts si le stockage est indisponible). */
export function loadAppearance(): Appearance {
  try {
    return parseAppearance(localStorage.getItem(STORAGE_KEY));
  } catch {
    return { ...DEFAULT_APPEARANCE };
  }
}

/** Enregistre la préférence ; faux si le stockage la refuse (plein, désactivé). */
export function saveAppearance(value: Appearance): boolean {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

export function applyAppearance(value: Appearance): void {
  const root = document.documentElement;
  const stack = fontStack(value);
  if (stack) root.style.setProperty('--font-sans', stack);
  else root.style.removeProperty('--font-sans');
  if (value.density === 'compacte') root.dataset['densite'] = 'compacte';
  else delete root.dataset['densite'];
  // Lu sans dépendance : appelée depuis un $effect, la fonction ne doit pas s'y réabonner.
  const zoomChanged = untrack(() => appearance.current.size) !== value.size;
  appearance.current = { ...value };
  if (zoomChanged || value.size !== 100) void zoom(value.size / 100);
}

/** Zoom de la WebView (Tauri) : tout grandit ensemble, mesures du JavaScript comprises. */
async function zoom(factor: number): Promise<void> {
  if (!isTauri()) return;
  try {
    const { getCurrentWebview } = await import('@tauri-apps/api/webview');
    await getCurrentWebview().setZoom(factor);
  } catch {
    // Zoom refusé (permission absente) : la fenêtre garde sa taille de texte.
  }
}

/** Au démarrage de chaque fenêtre : applique la préférence et suit ses changements. */
export function followAppearance(): () => void {
  applyAppearance(loadAppearance());
  const onStorage = (event: StorageEvent): void => {
    if (event.key === STORAGE_KEY) applyAppearance(parseAppearance(event.newValue));
  };
  window.addEventListener('storage', onStorage);
  return () => window.removeEventListener('storage', onStorage);
}
