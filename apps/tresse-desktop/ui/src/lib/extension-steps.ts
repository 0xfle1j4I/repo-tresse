// Étapes d'ajout de l'extension (Réglages > Navigateur) : courtes, touches comprises, selon la
// famille du navigateur et le sélecteur de fichiers du système.
import type { ExtensionSetup, InstalledBrowser, Platform } from '#lib/types.ts';

/** Étapes à suivre dans le navigateur, une phrase chacune. */
export function extensionSteps(item: InstalledBrowser, result: ExtensionSetup, platform: Platform | undefined): string[] {
  const page = result.extensionsPage;
  const files = result.package ?? "l'extension (absente de cette installation de Tresse)";
  const windows = platform === 'windows';
  // Sélecteur de fichier. Windows : le champ "Nom du fichier" a déjà le focus ; Ctrl+L viserait la
  // barre d'adresse, où Entrée ouvre le fichier dans une autre application (recette Windows 11).
  // GTK et KDE : Ctrl+L ouvre la saisie d'un chemin.
  const pick = result.package
    ? windows
      ? 'Collez le chemin dans "Nom du fichier" : Ctrl+V, Entrée.'
      : 'Collez le chemin : Ctrl+L, Ctrl+V, Entrée.'
    : `Choisissez ${files}.`;
  // Sélecteur de dossier de Windows : Entrée ouvre le dossier, qu'il reste à choisir.
  const folder = windows ? 'Ctrl+L, Ctrl+V, Entrée, puis "Sélectionner un dossier".' : 'Ctrl+L, Ctrl+V, Entrée.';
  // Libellé du bouton dans la page d'extensions, tel que le navigateur l'écrit en français.
  const unpacked = item.id === 'edge' ? `"Charger l'extension décompressée"` : `"Charger l'extension non empaquetée"`;
  switch (item.family) {
    case 'chromium':
      return [
        result.pageOpened
          ? 'Activez le "Mode développeur" (en haut à droite).'
          : `Barre d'adresse : Ctrl+V (${page}), Entrée, puis "Mode développeur".`,
        result.package ? `${unpacked}, puis "Copier le chemin" ci-dessous et ${folder}` : `${unpacked} : ${files}.`,
        'L\'icône Tresse du navigateur affiche "Relié à Tresse".',
      ];
    case 'firefox':
      return [
        '"Charger un module complémentaire temporaire..."',
        pick,
        'À refaire après chaque redémarrage de Firefox (extension non signée).',
      ];
    case 'libreWolf':
      return [
        'about:config : "xpinstall.signatures.required" sur false.',
        'Engrenage > "Installer un module depuis un fichier..."',
        pick,
        'Autorisez Tresse sur tous les sites si demandé.',
      ];
  }
}
