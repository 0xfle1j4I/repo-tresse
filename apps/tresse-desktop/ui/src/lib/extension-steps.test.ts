import { describe, expect, it } from 'vitest';
import { extensionSteps } from './extension-steps';
import type { ExtensionSetup, InstalledBrowser } from './types';

const browser = (id: string, family: InstalledBrowser['family']): InstalledBrowser => ({
  id,
  name: id,
  family,
  extensionsPage: family === 'chromium' ? `${id}://extensions` : 'about:debugging#/runtime/this-firefox',
  hostDeclared: true,
});
const opened = (pkg?: string): ExtensionSetup => ({
  extensionsPage: 'edge://extensions',
  pageOpened: true,
  ...(pkg === undefined ? {} : { package: pkg }),
});

describe('extensionSteps', () => {
  it('Firefox sous Windows : collé dans "Nom du fichier", sans Ctrl+L', () => {
    const [, pick] = extensionSteps(browser('firefox', 'firefox'), opened('C:\\T\\manifest.json'), 'windows');
    expect(pick).toBe('Collez le chemin dans "Nom du fichier" : Ctrl+V, Entrée.');
  });
  it('Firefox sous Linux : Ctrl+L ouvre la saisie du chemin', () => {
    const [, pick] = extensionSteps(browser('firefox', 'firefox'), opened('/usr/share/x/manifest.json'), 'linux');
    expect(pick).toBe('Collez le chemin : Ctrl+L, Ctrl+V, Entrée.');
  });
  it('Edge sous Windows : son libellé, puis "Sélectionner un dossier"', () => {
    const [, load] = extensionSteps(browser('edge', 'chromium'), opened('C:\\T\\chromium'), 'windows');
    expect(load).toBe(
      `"Charger l'extension décompressée", puis "Copier le chemin" ci-dessous et Ctrl+L, Ctrl+V, Entrée, puis "Sélectionner un dossier".`,
    );
  });
  it('Chrome sous Linux : le sélecteur GTK choisit le dossier à Entrée', () => {
    const [, load] = extensionSteps(browser('chrome', 'chromium'), opened('/usr/share/x/chromium'), 'linux');
    expect(load).toBe(`"Charger l'extension non empaquetée", puis "Copier le chemin" ci-dessous et Ctrl+L, Ctrl+V, Entrée.`);
  });
  it('page non ouverte : son adresse à coller ; extension absente : dite telle quelle', () => {
    const steps = extensionSteps(browser('chrome', 'chromium'), { extensionsPage: 'chrome://extensions', pageOpened: false }, 'windows');
    expect(steps[0]).toBe(`Barre d'adresse : Ctrl+V (chrome://extensions), Entrée, puis "Mode développeur".`);
    expect(steps[1]).toContain("absente de cette installation de Tresse");
  });
});
