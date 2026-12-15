// Installation des outils vidéo au premier usage (yt-dlp, Deno, FFmpeg) : progression tirée des
// événements toolsProgress, montrée pendant l'analyse d'une vidéo.
import type { BackendEvent } from '#lib/types.ts';

type ToolsEvent = Extract<BackendEvent, { type: 'toolsProgress' }>;

/** Composant des outils vidéo en cours de téléchargement. */
export type ToolsProgress = Omit<ToolsEvent, 'type'>;

/** Progression suivante : effacée quand le dernier composant est complet. */
export function nextTools(event: ToolsEvent): ToolsProgress | null {
  const { component, index, count, downloaded, total } = event;
  const finished = index >= count && total !== undefined && downloaded >= total;
  return finished ? null : total === undefined ? { component, index, count, downloaded } : { component, index, count, downloaded, total };
}
