// Sélection de la liste par groupe (menu "Sélectionner", NEW-26) : logique pure, testée à part.
import { matchesStatusFilter } from '#lib/labels.ts';
import type { DownloadSnapshot } from '#lib/types.ts';

/** Groupes proposés par le menu, dans l'ordre d'affichage. */
export const GROUPS = ['active', 'paused', 'failed', 'completed', 'missing'] as const;
export type Group = (typeof GROUPS)[number];

export const GROUP_LABELS: Record<Group, string> = {
  active: 'En cours',
  paused: 'En pause',
  failed: 'En échec',
  completed: 'Terminés',
  missing: 'Fichiers absents',
};

/** La ligne fait-elle partie du groupe ? `missing` : terminés dont le fichier a disparu. */
export function inGroup(download: DownloadSnapshot, group: Group, missing: ReadonlySet<string>): boolean {
  switch (group) {
    case 'active':
      return matchesStatusFilter(download.status, 'active');
    case 'paused':
      return download.status === 'paused';
    case 'failed':
      return download.status === 'failed';
    case 'completed':
      return download.status === 'completed';
    case 'missing':
      return missing.has(download.id);
  }
}

/** Identifiants des lignes affichées qui font partie du groupe, dans l'ordre de la liste. */
export function groupIds(items: readonly DownloadSnapshot[], group: Group, missing: ReadonlySet<string>): string[] {
  return items.filter((d) => inGroup(d, group, missing)).map((d) => d.id);
}

/** Lignes affichées non choisies : l'inverse de la sélection, limité à ce qui est affiché. */
export function invertedIds(items: readonly DownloadSnapshot[], selection: ReadonlySet<string>): string[] {
  return items.filter((d) => !selection.has(d.id)).map((d) => d.id);
}

/** "3 sélectionnés sur 12", "1 sélectionné sur 4", sinon "12 éléments". */
export function selectionLabel(chosen: number, shown: number): string {
  if (chosen > 0) return `${chosen} ${chosen > 1 ? 'sélectionnés' : 'sélectionné'} sur ${shown}`;
  return `${shown} ${shown > 1 ? 'éléments' : 'élément'}`;
}
