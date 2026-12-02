// Adresses collées dans la fenêtre "Ajouter" : une par ligne (ou séparées par des espaces, qu'une
// adresse ne contient jamais telle quelle). Le backend reste seul juge de leur validité.

/** Adresses traitées en une fois (au-delà : à ajouter en plusieurs fois). */
export const MAX_ADDRESSES = 200;

/** Taille du texte accepté dans la zone de saisie (200 adresses longues). */
export const MAX_TEXT = 400_000;

export interface ParsedAddresses {
  /** Adresses distinctes, dans l'ordre de saisie, `MAX_ADDRESSES` au plus. */
  addresses: string[];
  /** Adresses au-delà de la limite, ignorées. */
  dropped: number;
}

/** Découpe le texte saisi : blancs retirés, doublons ignorés, nombre borné. O(n) en longueur. */
export function parseAddresses(text: string): ParsedAddresses {
  const unique = new Set<string>();
  for (const word of text.slice(0, MAX_TEXT).split(/\s+/)) {
    if (word !== '') unique.add(word);
  }
  const all = [...unique];
  return { addresses: all.slice(0, MAX_ADDRESSES), dropped: Math.max(0, all.length - MAX_ADDRESSES) };
}
