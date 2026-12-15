// Légendes et cartes des vidéos d'installation, aux couleurs et polices de Tresse
// (docs/visual-style.md : graphite et or, Bricolage Grotesque, JetBrains Mono), rendues en PNG
// 1920x1080 par Chromium puis incrustées par ffmpeg (montage.sh). ffmpeg seul ne sait pas choisir
// la graisse d'une police variable.
//
//   node video/commun/legendes.ts <plan.json> <dossier de sortie>
//
// plan.json : [{ "nom": "l1", "type": "legende", "numero": 1, "titre": "...", "detail": "..." },
//              { "nom": "debut", "type": "carte", "titre": "...", "sous_titre": "...", "note": "..." }]
// Légende : fond transparent, bloc en bas de l'écran au-dessus de la barre des tâches.
// Outil facultatif, hors dépendances du projet : playwright-core et un Chromium installés à part
// (mêmes variables que apps/tresse-desktop/ui/scripts/captures-apercu.ts).
import { mkdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

interface Legende {
  nom: string;
  type: 'legende';
  numero?: number;
  titre: string;
  detail?: string;
  /** Côté de l'écran : en bas à gauche par défaut, à droite si un geste se passe à gauche. */
  position?: 'bas-gauche' | 'bas-droite';
}
interface Carte {
  nom: string;
  type: 'carte';
  titre: string;
  sous_titre: string;
  note?: string;
  /** Affiche du README : bouton lecture (cercle et triangle équilatéral) sous le sous-titre. */
  lecture?: boolean;
}
type Element = Legende | Carte;

interface Page {
  setContent(html: string, options: { waitUntil: 'load' }): Promise<unknown>;
  evaluate(script: string): Promise<unknown>;
  screenshot(options: { path: string; omitBackground: boolean }): Promise<unknown>;
  close(): Promise<void>;
}
interface Browser {
  newPage(options: { viewport: { width: number; height: number } }): Promise<Page>;
  close(): Promise<void>;
}

const [plan, sortie] = process.argv.slice(2);
if (!plan || !sortie) {
  console.error('[x] usage : node video/commun/legendes.ts <plan.json> <dossier de sortie>');
  process.exit(2);
}
const racine = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const modules = join(racine, 'apps/tresse-desktop/ui/node_modules');
const enBase64 = (chemin: string): string => readFileSync(chemin).toString('base64');
const bricolage = enBase64(join(modules, '@fontsource-variable/bricolage-grotesque/files/bricolage-grotesque-latin-wght-normal.woff2'));
const mono = enBase64(join(modules, '@fontsource/jetbrains-mono/files/jetbrains-mono-latin-400-normal.woff2'));
const logo = enBase64(join(racine, 'docs/identite/logo/tresse-symbole-sombre.svg'));

/** Texte inséré dans la page : jamais de HTML venant du plan. */
const echapper = (texte: string): string =>
  texte.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');

const STYLE = `
@font-face { font-family: "Bricolage"; src: url(data:font/woff2;base64,${bricolage}) format("woff2"); font-weight: 200 800; }
@font-face { font-family: "Mono"; src: url(data:font/woff2;base64,${mono}) format("woff2"); }
* { margin: 0; box-sizing: border-box; }
html, body { width: 1920px; height: 1080px; background: transparent; font-family: "Bricolage", sans-serif; }
.legende { position: absolute; bottom: 76px; display: flex; gap: 22px; align-items: center;
  max-width: 1500px; padding: 22px 34px 22px 22px; background: rgb(34 40 49 / 0.95); border-radius: 14px;
  border-left: 8px solid #FFD369; box-shadow: 0 10px 34px rgb(0 0 0 / 0.35); }
.numero { flex: none; width: 64px; height: 64px; border-radius: 50%; background: #FFD369; color: #222831;
  display: grid; place-items: center; font-size: 34px; font-weight: 800; }
.titre { color: #EEEEEE; font-size: 40px; font-weight: 700; letter-spacing: -0.01em; line-height: 1.15; }
.detail { color: #C3C8CF; font-size: 27px; font-weight: 400; line-height: 1.3; margin-top: 6px; }
.bas-gauche { left: 48px; } .bas-droite { right: 48px; }
code { font-family: "Mono", monospace; font-size: 0.9em; color: #FFD369; }
.carte { width: 1920px; height: 1080px; background: #1D2229; display: flex; flex-direction: column;
  align-items: center; justify-content: center; text-align: center; }
.carte img { width: 220px; height: 220px; }
.filet { width: 120px; height: 8px; border-radius: 4px; background: #FFD369; margin: 48px 0 40px; }
.carte h1 { color: #EEEEEE; font-size: 88px; font-weight: 800; letter-spacing: -0.02em; }
.carte p { color: #C3C8CF; font-size: 42px; font-weight: 500; margin-top: 22px; }
.lecture { width: 132px; height: 132px; border-radius: 50%; background: #FFD369; margin-top: 46px;
  display: grid; place-items: center; }
.lecture svg { width: 56px; height: 56px; margin-left: 10px; }
.carte small { position: absolute; bottom: 70px; color: #9CA2AB; font-size: 26px; }`;

// Triangle équilatéral pointant à droite (côté 56, hauteur 48,5), centré dans le cercle.
const LECTURE = `<div class="lecture"><svg viewBox="0 0 56 56" aria-hidden="true">
  <polygon points="3.75,0 52.25,28 3.75,56" fill="#222831"/></svg></div>`;

/** `texte` entre accents graves -> code (chemins, touches). */
const enrichir = (texte: string): string => echapper(texte).replace(/`([^`]+)`/g, '<code>$1</code>');

function html(element: Element): string {
  if (element.type === 'carte') {
    return `<div class="carte"><img alt="" src="data:image/svg+xml;base64,${logo}"><div class="filet"></div>
      <h1>${enrichir(element.titre)}</h1><p>${enrichir(element.sous_titre)}</p>
      ${element.lecture ? LECTURE : ''}
      ${element.note ? `<small>${enrichir(element.note)}</small>` : ''}</div>`;
  }
  const numero = element.numero === undefined ? '' : `<div class="numero">${element.numero}</div>`;
  const detail = element.detail ? `<div class="detail">${enrichir(element.detail)}</div>` : '';
  return `<div class="legende ${element.position ?? 'bas-gauche'}">${numero}<div><div class="titre">${enrichir(element.titre)}</div>${detail}</div></div>`;
}

const elements = JSON.parse(readFileSync(plan, 'utf8')) as Element[];
mkdirSync(sortie, { recursive: true });
const require = createRequire(process.env['PLAYWRIGHT_CORE'] ?? '/usr/lib/node_modules/@playwright/cli/node_modules/');
const { chromium } = require('playwright-core') as { chromium: { launch(o: { executablePath: string }): Promise<Browser> } };
const navigateur = await chromium.launch({ executablePath: process.env['CHROMIUM'] ?? '/usr/bin/chromium' });
try {
  const page = await navigateur.newPage({ viewport: { width: 1920, height: 1080 } });
  for (const element of elements) {
    await page.setContent(`<!doctype html><meta charset="utf-8"><style>${STYLE}</style>${html(element)}`, { waitUntil: 'load' });
    await page.evaluate('document.fonts.ready');
    await page.screenshot({ path: join(sortie, `${element.nom}.png`), omitBackground: element.type === 'legende' });
  }
  await page.close();
} finally {
  await navigateur.close();
}
console.log(`[+] ${elements.length} images dans ${sortie}`);
