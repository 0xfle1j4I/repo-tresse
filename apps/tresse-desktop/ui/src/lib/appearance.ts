// Apparence choisie dans Réglages > Apparence : police, taille du texte, densité. Préférences de
// l'interface seule, gardées dans le stockage local de la WebView (partagé par toutes les fenêtres) :
// le contrat avec le service ne change pas. Le thème, lui, reste dans les réglages du service.

export type FontChoice = 'tresse' | 'systeme' | 'autre';
export type Density = 'confort' | 'compacte';
export const TEXT_SIZES = [90, 100, 110, 125] as const;
export type TextSize = (typeof TEXT_SIZES)[number];

export interface Appearance {
  font: FontChoice;
  /** Nom d'une police installée (choix "autre"). */
  customFont: string;
  /** Taille du texte, en pour cent (zoom de la fenêtre). */
  size: TextSize;
  density: Density;
}

export const DEFAULT_APPEARANCE: Readonly<Appearance> = { font: 'tresse', customFont: '', size: 100, density: 'confort' };
export const STORAGE_KEY = 'tresse.apparence';
/** Au-delà, la valeur enregistrée n'est pas lue (elle ne vient pas de Tresse). */
const MAX_STORED = 1000;

/** Nom de police utilisable tel quel en CSS : lettres, chiffres, espaces et tirets (1 à 64). */
export function cleanFontName(name: string): string | null {
  const trimmed = name.trim().replace(/\s+/g, ' ');
  return /^[\p{L}\p{N} -]{1,64}$/u.test(trimmed) ? trimmed : null;
}

/** Préférence enregistrée ; un champ absent ou invalide reprend sa valeur par défaut. */
export function parseAppearance(raw: string | null): Appearance {
  if (raw === null || raw.length > MAX_STORED) return { ...DEFAULT_APPEARANCE };
  let data: unknown;
  try {
    data = JSON.parse(raw);
  } catch {
    return { ...DEFAULT_APPEARANCE };
  }
  if (typeof data !== 'object' || data === null) return { ...DEFAULT_APPEARANCE };
  const fields = data as Record<string, unknown>;
  const customFont = typeof fields['customFont'] === 'string' ? (cleanFontName(fields['customFont']) ?? '') : '';
  const font: FontChoice = fields['font'] === 'systeme' ? 'systeme' : fields['font'] === 'autre' && customFont !== '' ? 'autre' : 'tresse';
  const size = TEXT_SIZES.find((s) => s === fields['size']) ?? DEFAULT_APPEARANCE.size;
  const density: Density = fields['density'] === 'compacte' ? 'compacte' : 'confort';
  return { font, customFont, size, density };
}

/** Pile de polices CSS du choix ; `null` : celle de Tresse (app.css). */
export function fontStack(appearance: Appearance): string | null {
  if (appearance.font === 'systeme') return "system-ui, 'Segoe UI', 'Noto Sans', Cantarell, sans-serif";
  if (appearance.font === 'autre') {
    const name = cleanFontName(appearance.customFont);
    if (name) return `"${name}", 'Bricolage Grotesque Variable', system-ui, sans-serif`;
  }
  return null;
}

export function sameAppearance(a: Appearance, b: Appearance): boolean {
  return a.font === b.font && a.customFont === b.customFont && a.size === b.size && a.density === b.density;
}
