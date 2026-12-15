// Adresses déjà dans la liste (NEW-27) : reprendre au lieu d'ajouter un doublon.
import { countLabel } from '#lib/format.ts';
import type { DownloadSnapshot, FoundDownload, StartMode } from '#lib/types.ts';

export interface AddPlan {
  /** Adresses à ajouter, dans l'ordre (nouvelles, ou déjà téléchargées : nouvelle copie). */
  add: string[];
  /** Inachevés de ces adresses, en pause ou en échec : à relancer (démarrage "Tout de suite"). */
  resume: DownloadSnapshot[];
  /** Inachevés de ces adresses laissés tels quels (en file, en cours ; ou ajout "En pause"). */
  keep: DownloadSnapshot[];
  /** Adresses déjà téléchargées, ajoutées à nouveau. */
  copies: number;
}

/** Répartit les adresses saisies selon ce que `findByAddress` a trouvé. O(adresses + trouvés). */
export function planAdditions(addresses: readonly string[], found: readonly FoundDownload[], mode: StartMode): AddPlan {
  const byUrl = new Map(found.map((f) => [f.url, f.download]));
  const plan: AddPlan = { add: [], resume: [], keep: [], copies: 0 };
  for (const url of addresses) {
    const existing = byUrl.get(url);
    if (!existing || existing.status === 'completed') {
      plan.add.push(url);
      if (existing) plan.copies += 1;
    } else if (mode === 'now' && (existing.status === 'paused' || existing.status === 'failed')) {
      plan.resume.push(existing);
    } else {
      plan.keep.push(existing);
    }
  }
  return plan;
}

/** Ligne d'information sous les adresses ; vide s'il n'y a rien de déjà connu. */
export function duplicateNote(plan: AddPlan): string {
  const parts: string[] = [];
  if (plan.resume.length > 0) parts.push(`${countLabel(plan.resume.length, 'en pause ou en échec', 'en pause ou en échec')} : reprise au lieu d'un doublon`);
  if (plan.keep.length > 0) parts.push(`${countLabel(plan.keep.length, 'déjà dans la liste', 'déjà dans la liste')} : pas de doublon`);
  if (plan.copies > 0) parts.push(`${countLabel(plan.copies, 'déjà téléchargée', 'déjà téléchargées')} : nouvelle copie`);
  return parts.join(' ; ');
}
