// Captures de contrôle de chaque écran de l'aperçu (npm run dev, backend simulé), dans les deux
// thèmes, aux tailles réelles des fenêtres (src-tauri/src/windows.rs). Sert à comparer avant / après
// un changement d'interface ; le rendu WebKitGTK réel se capture avec le test de bout en bout
// (TRESSE_E2E_CAPTURES).
//
// Outil facultatif, hors dépendances du projet : playwright-core et un Chromium installés à part.
//   node scripts/captures-apercu.ts <dossier> [adresse]        (défaut : http://127.0.0.1:5173 ;
//                                                               Node 23.6+ lit le TypeScript)
//   PLAYWRIGHT_CORE=<dossier node_modules qui le contient>      (défaut : paquet global @playwright/cli)
//   CHROMIUM=<binaire>                                          (défaut : /usr/bin/chromium)
import { mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';

const [out, base = 'http://127.0.0.1:5173'] = process.argv.slice(2);
if (!out) {
  console.error('[x] usage : node scripts/captures-apercu.ts <dossier> [adresse]');
  process.exit(2);
}
/** Ce que le script utilise de playwright-core (paquet hors projet, sans ses types). */
interface Page {
  goto(url: string, options: { waitUntil: 'networkidle' }): Promise<unknown>;
  waitForTimeout(ms: number): Promise<void>;
  screenshot(options: { path: string }): Promise<unknown>;
  close(): Promise<void>;
}
interface Browser {
  newPage(options: { viewport: { width: number; height: number }; colorScheme: 'dark' | 'light' }): Promise<Page>;
  close(): Promise<void>;
}
interface Playwright {
  chromium: { launch(options: { executablePath: string }): Promise<Browser> };
}

const require = createRequire(process.env['PLAYWRIGHT_CORE'] ?? '/usr/lib/node_modules/@playwright/cli/node_modules/');
const { chromium } = require('playwright-core') as Playwright;

// Identifiants des téléchargements de démonstration (src/lib/api/preview.ts).
const id = (n: number): string => `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`;
/** [nom, chemin, largeur, hauteur, attente en ms (courbe de vitesse, analyse vidéo)] */
const SCREENS: readonly (readonly [string, string, number, number, number])[] = [
  ['principale', '/', 1180, 740, 6500],
  ['ajouter', '/ajouter', 600, 520, 900],
  ['video', '/video', 680, 600, 2500],
  ['liens', '/liens', 640, 560, 900],
  ['suivi', `/suivi/${id(1)}`, 620, 520, 900],
  ['suivi-video', `/suivi/${id(2)}`, 620, 520, 900],
  ['suivi-essai', `/suivi/${id(4)}`, 620, 520, 900],
  ['termine', `/termine/${id(6)}`, 520, 300, 900],
  ['echec', `/echec/${id(5)}`, 560, 440, 900],
  ['capture', `/capture/${id(11)}`, 560, 440, 900],
  ['reglages', '/reglages', 760, 560, 900],
  ['apropos', '/apropos', 520, 560, 900],
];

mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ executablePath: process.env['CHROMIUM'] ?? '/usr/bin/chromium' });
try {
  for (const scheme of ['dark', 'light'] as const) {
    for (const [name, path, width, height, wait] of SCREENS) {
      const page = await browser.newPage({ viewport: { width, height }, colorScheme: scheme });
      await page.goto(base + path, { waitUntil: 'networkidle' });
      await page.waitForTimeout(wait);
      await page.screenshot({ path: `${out}/${scheme}-${name}.png` });
      await page.close();
    }
  }
} finally {
  await browser.close();
}
console.log(`[+] ${SCREENS.length * 2} captures dans ${out}`);
