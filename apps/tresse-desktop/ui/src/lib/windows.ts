// Gestes communs des fenêtres secondaires : fermer, suivre un téléchargement lancé seul, options
// vidéo par défaut tirées des réglages.
import { api, toApiError } from '#lib/api/client.ts';
import { app } from '#lib/stores/app.svelte.ts';
import type { DownloadSnapshot, MediaOptions, Settings, StartMode } from '#lib/types.ts';

/** Options vidéo des réglages, pour les lots (pas de fenêtre de choix par élément, UI-04). */
export function mediaDefaults(settings: Settings | null): MediaOptions {
  return {
    quality: settings?.mediaQuality ?? 'best',
    compatibility: settings?.mediaCompatibility ?? 'compatible',
    subtitles: settings?.mediaSubtitles ?? 'none',
  };
}

/**
 * Comme IDM-REA : un téléchargement lancé seul ouvre sa fenêtre de suivi (réglage
 * `showProgressWindow`) ; un lot n'en ouvre aucune (UI-04). Déjà terminé (capture finie pendant
 * que la fenêtre de capture attendait) : la fin a été annoncée avant l'ouverture du suivi, qui ne
 * serait donc jamais remplacé ; la fenêtre "Terminé" s'ouvre directement (réglage
 * `showCompletedWindow`).
 */
export async function trackAlone(added: readonly DownloadSnapshot[], mode: StartMode): Promise<void> {
  const [only] = added;
  if (added.length !== 1 || !only || mode !== 'now') return;
  const done = only.status === 'completed';
  const wanted = done ? app.settings?.showCompletedWindow : app.settings?.showProgressWindow;
  if (!wanted) return;
  try {
    await api.openWindow({ kind: done ? 'termine' : 'suivi', id: only.id });
  } catch {
    // Sans conséquence : le téléchargement est ajouté et visible dans la fenêtre principale.
  }
}

/** Ferme la fenêtre qui appelle ; en cas d'échec, le dit dans la fenêtre (restée ouverte). */
export async function closeWindow(): Promise<void> {
  try {
    await api.closeWindow();
  } catch (error) {
    app.problem = toApiError(error).message;
  }
}
