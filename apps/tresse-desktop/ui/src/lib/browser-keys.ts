// Raccourcis du navigateur intégré qui n'ont pas de sens dans une application. Sous Windows,
// WebView2 les traite si la page ne les retient pas (constaté dans Windows 11, recette 0.2.0) :
// F5 rechargeait l'interface (recherche et sélection perdues), Ctrl+P ouvrait l'impression.
// Neutralisés : recharger (F5, Ctrl+R), imprimer (Ctrl+P), enregistrer la page (Ctrl+S), code
// source (Ctrl+U), rechercher dans la page (Ctrl+F, F3, Ctrl+G), page précédente ou suivante
// (Alt+flèches, touches du clavier). Les raccourcis de Tresse (Ctrl+F de la fenêtre principale,
// Ctrl+N, Ctrl+A...) restent : leurs gestionnaires reçoivent toujours la touche.

/** Ce qu'il faut d'un événement clavier pour le reconnaître. */
export interface Keystroke {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
}

const ALONE = new Set(['f3', 'f5', 'browserback', 'browserforward', 'browserrefresh', 'browsersearch']);
const WITH_CTRL = new Set(['f', 'g', 'p', 'r', 's', 'u']);

/** Vrai pour un raccourci du navigateur à neutraliser. */
export function isBrowserShortcut(stroke: Keystroke): boolean {
  const key = stroke.key.toLowerCase();
  if (ALONE.has(key)) return true;
  if (stroke.altKey && (key === 'arrowleft' || key === 'arrowright')) return true;
  return (stroke.ctrlKey || stroke.metaKey) && !stroke.altKey && WITH_CTRL.has(key);
}

/**
 * Retient ces raccourcis dans la fenêtre (phase de capture : avant tout autre gestionnaire, qui
 * reçoit quand même la touche). Renvoie la fonction qui retire l'écoute.
 */
export function holdBrowserShortcuts(target: Pick<Window, 'addEventListener' | 'removeEventListener'>): () => void {
  const hold = (event: KeyboardEvent): void => {
    if (isBrowserShortcut(event)) event.preventDefault();
  };
  target.addEventListener('keydown', hold, { capture: true });
  return () => target.removeEventListener('keydown', hold, { capture: true });
}
