// Fenêtre "Liens de la page" (UI-14), comme IDM-REA : les fichiers sont cochés d'office, pas les
// pages, les images décoratives ni les pages vidéo ; filtre par mots ou extensions (".zip .pdf").
// Nature, catégorie et nom de fichier viennent du backend (`classifyLink`).
import { plainText } from '#lib/format.ts';
import type { Category, ClassifyResult, LinkItem, LinkKind } from '#lib/types.ts';

/** Liens examinés au plus (une page en contient rarement autant). */
export const MAX_LINKS = 2000;

export interface LinkRow {
  /** Rang dans la liste reçue (clé stable). */
  index: number;
  /** Adresse. */
  url: string;
  /** Nom affiché, nettoyé. */
  name: string;
  kind: LinkKind;
  category: Category;
  /** Adresse et nom en minuscules, pour le filtre. */
  search: string;
}

const DOWNLOADABLE: ReadonlySet<Category> = new Set<Category>(['videos', 'music', 'documents', 'archives', 'programs']);

/** Coché d'office : un fichier d'une catégorie téléchargeable. */
export function isDownloadable(row: Pick<LinkRow, 'kind' | 'category'>): boolean {
  return row.kind === 'file' && DOWNLOADABLE.has(row.category);
}

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return plainText(url, 120);
  }
}

/** Nom affiché : nom du fichier s'il est reconnu, sinon texte du lien, sinon nom brut ou site. */
export function linkName(link: LinkItem, result: ClassifyResult): string {
  if (result.kind === 'file' && result.category !== 'other' && result.fileName) return result.fileName;
  const text = plainText(link.text, 200);
  if (text !== '') return text;
  return result.fileName ?? hostOf(link.url);
}

export function toRow(link: LinkItem, index: number, result: ClassifyResult): LinkRow {
  const name = linkName(link, result);
  return {
    index,
    url: link.url,
    name,
    kind: result.kind,
    category: result.category,
    search: `${link.url}\n${name}`.toLowerCase(),
  };
}

/** Mots ou extensions séparés par des espaces ; un lien correspond s'il contient l'un d'eux. */
export function filterWords(filter: string): string[] {
  return filter
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word !== '');
}

export function matchesFilter(row: LinkRow, words: readonly string[]): boolean {
  return words.length === 0 || words.some((word) => row.search.includes(word));
}
