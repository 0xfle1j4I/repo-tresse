// Construction de l'extension, sans bundler (ADR-0010) : liste des sites vidéo générée depuis le
// fichier partagé avec l'application, compilation par tsc (modules, puis script de page), fichiers
// statiques copiés. Résultat : extension/dist, à charger dans le navigateur.

import { spawnSync } from "node:child_process";
import { cpSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// 1. Liste des sites vidéo (T3.6), régénérée seulement si elle a changé.
const sharedFile = join(root, "..", "crates", "tresse-service", "data", "sites-video.json");
const shared = JSON.parse(readFileSync(sharedFile, "utf8")) as { sites: string[] };
const sites =
  "// Généré par `npm run build` depuis crates/tresse-service/data/sites-video.json. Ne pas modifier.\n\n" +
  "/** Sites dont la page entière est confiée à l'application (liste partagée, T3.6). */\n" +
  `export const MEDIA_SITES: readonly string[] = ${JSON.stringify(shared.sites, null, 2)};\n`;
const target = join(root, "src", "sites.ts");
if (!existsSync(target) || readFileSync(target, "utf8") !== sites) writeFileSync(target, sites);

// 2. Compilation : modules (service worker, fenêtres), puis script de page (script classique).
rmSync(join(root, "dist"), { recursive: true, force: true });
const tsc = join(root, "node_modules", "typescript", "bin", "tsc");
for (const project of ["tsconfig.json", "tsconfig.content.json"]) {
  const result = spawnSync(process.execPath, [tsc, "-p", join(root, project)], { stdio: "inherit" });
  if (result.status !== 0) process.exit(result.status ?? 1);
}

// 3. Manifeste, pages, styles et icônes.
cpSync(join(root, "static"), join(root, "dist"), { recursive: true });
console.log("[+] extension construite dans extension/dist");

// 4. Variante Firefox et LibreWolf (dist-firefox, puis tresse-firefox.xpi) : mêmes fichiers, manifeste
// adapté (script d'arrière-plan au lieu du service worker, identifiant Gecko au lieu de la clé).
const firefox = join(root, "dist-firefox");
rmSync(firefox, { recursive: true, force: true });
cpSync(join(root, "dist"), firefox, { recursive: true });
const manifest = JSON.parse(readFileSync(join(firefox, "manifest.json"), "utf8")) as Record<string, unknown>;
delete manifest["key"];
delete manifest["minimum_chrome_version"];
delete manifest["options_page"];
manifest["background"] = { scripts: ["background.js"], type: "module" };
manifest["options_ui"] = { page: "options.html", open_in_tab: true };
manifest["browser_specific_settings"] = {
  gecko: { id: "tresse@app.tresse", strict_min_version: "128.0" },
};
writeFileSync(join(firefox, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");
const xpi = join(root, "tresse-firefox.xpi");
rmSync(xpi, { force: true });
const zipped = spawnSync("zip", ["-q", "-r", "-X", xpi, "."], { cwd: firefox, stdio: "inherit" });
console.log(
  zipped.status === 0
    ? "[+] variante Firefox : extension/dist-firefox et extension/tresse-firefox.xpi"
    : "[!] variante Firefox : extension/dist-firefox (zip absent, pas de .xpi)",
);
