// Tests de bout en bout de l'interface (T6.6, T6.7) : l'application installée, en mode simulation
// ("demo"), pilotée par WebKitWebDriver. Chaque fenêtre est analysée par axe-core (aucun problème
// grave ni critique accepté) et surveillée pour les violations de la CSP. Un second test lance le
// service réel (démarrage avec le système, T7.4) avec des dossiers de données et de configuration
// temporaires : rien n'est écrit dans la session de l'utilisateur.
//
// Prérequis : une session graphique X11, WebKitWebDriver (paquet webkit2gtk-driver), xclip,
// l'application installée, aucune autre instance lancée. Lancer :
//   TRESSE_E2E_AXE=<chemin de axe.min.js> deno test --allow-all apps/tresse-desktop/e2e/
// Variables : TRESSE_E2E_BINARY (défaut /usr/bin/tresse-desktop), TRESSE_E2E_AXE (obligatoire),
// TRESSE_E2E_PORT (défaut 4444), TRESSE_E2E_CAPTURES (dossier où enregistrer une capture PNG de
// chaque fenêtre analysée, facultatif).

import { CONTROL, type Element, Session } from "./webdriver.ts";

const binary = Deno.env.get("TRESSE_E2E_BINARY") ?? "/usr/bin/tresse-desktop";
const axePath = Deno.env.get("TRESSE_E2E_AXE");
const port = Deno.env.get("TRESSE_E2E_PORT") ?? "4444";
const base = `http://127.0.0.1:${port}`;
const captures = Deno.env.get("TRESSE_E2E_CAPTURES");

/** Violation d'accessibilité relevée par axe-core. */
type Violation = { id: string; impact: string | null; nodes: number; help: string };

/** Relevé d'une fenêtre : accessibilité et CSP. */
const report: { window: string; violations: Violation[]; csp: string[] }[] = [];

function check(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

/** Surveille les violations de CSP de la page courante (à poser dès son ouverture). */
async function watchCsp(session: Session): Promise<void> {
  await session.run(`
    if (!window.__csp) {
      window.__csp = [];
      document.addEventListener("securitypolicyviolation",
        (event) => window.__csp.push(event.violatedDirective + " " + event.blockedURI));
    }
    return true;`);
}

/** axe-core sur la page courante ; garde le relevé, échoue sur un problème grave ou critique. */
async function audit(session: Session, window: string): Promise<void> {
  check(axePath, "TRESSE_E2E_AXE manque (chemin de axe.min.js)");
  const loaded = await session.run<boolean>("return typeof window.axe === 'object'");
  if (!loaded) await session.run(`${await Deno.readTextFile(axePath)}; return true;`);
  const result = await session.runAsync<Violation[] | { error: string }>(`
    const done = arguments[arguments.length - 1];
    axe.run(document, { resultTypes: ["violations"] })
      .then((r) => done(r.violations.map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length, help: v.help }))))
      .catch((e) => done({ error: String(e) }));`);
  check(Array.isArray(result), `axe-core a échoué dans ${window} : ${JSON.stringify(result)}`);
  const csp = await session.run<string[]>("return window.__csp ?? []");
  report.push({ window, violations: result, csp });
  if (captures) {
    const name = window.replace(/[^a-z0-9-]+/gi, "-").toLowerCase();
    await Deno.writeFile(`${captures}/${name}.png`, await session.screenshot());
  }
  const serious = result.filter((v) => v.impact === "serious" || v.impact === "critical");
  check(serious.length === 0, `${window} : problèmes graves ${JSON.stringify(serious)}`);
  check(csp.length === 0, `${window} : violations de la CSP ${JSON.stringify(csp)}`);
}

/** Ouvre une fenêtre par la commande `open_window` depuis la fenêtre principale ; s'y place. */
async function open(session: Session, main: string, request: Record<string, unknown>): Promise<string> {
  await session.switchTo(main);
  const before = new Set(await session.windows());
  await session.runAsync(`
    const done = arguments[arguments.length - 1];
    window.__TAURI_INTERNALS__.invoke("open_window", { request: arguments[0] }).then(done, (e) => done(String(e)));`, request);
  const handle = await session.until(`fenêtre ${JSON.stringify(request)}`, async () =>
    (await session.windows()).find((h) => !before.has(h)));
  await session.switchTo(handle);
  await session.until("page chargée", () => session.run<boolean>("return document.readyState === 'complete' && !!document.querySelector('h1, main, nav')"));
  await watchCsp(session);
  return handle;
}

/** Ferme la fenêtre courante par Échap (événement clavier dans la page : la fenêtre se ferme
 * pendant l'appui, avant le relâchement que WebDriver enverrait) et revient à la principale. */
async function closeByEscape(session: Session, handle: string, main: string): Promise<void> {
  await session
    .run("window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })); return true;")
    .catch(() => {});
  await session.until("fenêtre fermée par Échap", async () => !(await session.windows()).includes(handle), 5_000);
  await session.switchTo(main);
}

/** Fenêtre ouverte par un bouton de simulation de la principale : attend `expected`, vérifie
 * `extra`, analyse, puis ferme par Échap. */
async function popup(
  session: Session,
  main: string,
  name: string,
  expected: string,
  window: string,
  extra?: () => Promise<void>,
): Promise<void> {
  await session.switchTo(main);
  const before = new Set(await session.windows());
  await session.click(await session.button(name));
  const handle = await session.until(`fenêtre ${name}`, async () =>
    (await session.windows()).find((h) => !before.has(h)));
  await session.switchTo(handle);
  await watchCsp(session);
  await session.until(`bouton ${expected}`, () => session.button(expected));
  if (extra) await extra();
  await audit(session, window);
  await closeByEscape(session, handle, main);
}

/** Nombre de téléchargements de la liste (demandé par la principale). */
async function total(session: Session, main: string): Promise<number> {
  await session.switchTo(main);
  return await session.runAsync<number>(`
    const done = arguments[arguments.length - 1];
    window.__TAURI_INTERNALS__.invoke("list_downloads", { request: {} }).then((page) => done(page.total), () => done(-1));`);
}

/** Revient à la fenêtre principale et ferme les autres (une étape ratée n'en gêne pas une autre). */
async function reset(session: Session, main: string): Promise<void> {
  for (const handle of await session.windows()) {
    if (handle === main) continue;
    await session.switchTo(handle);
    await session.closeWindow().catch(() => {});
  }
  await session.switchTo(main);
}

/** Identifiant d'un téléchargement de la démo qui a ce statut (demandé par la principale). */
async function downloadWith(session: Session, main: string, status: string): Promise<string> {
  await session.switchTo(main);
  const id = await session.runAsync<string | null>(`
    const done = arguments[arguments.length - 1];
    window.__TAURI_INTERNALS__.invoke("list_downloads", { request: {} })
      .then((page) => done((page.items.find((d) => d.status === arguments[0]) ?? {}).id ?? null), (e) => done("erreur " + e));`, status);
  check(id && !id.startsWith("erreur"), `aucun téléchargement "${status}" dans la démo (${id})`);
  return id;
}

Deno.test("interface de bout en bout (simulation, WebKitWebDriver)", async (t) => {
  const driver = new Deno.Command("WebKitWebDriver", {
    args: [`--port=${port}`],
    env: { TAURI_WEBVIEW_AUTOMATION: "true", TRESSE_SIMULATION: "demo" },
    stdout: "null",
    stderr: "null",
  }).spawn();
  await new Promise((resolve) => setTimeout(resolve, 1500));
  const session = await Session.start(base, binary);
  try {
    const main = (await session.windows())[0];
    await session.until("liste chargée", async () => (await session.findAll("[role=grid] [role=row]")).length > 1);
    await watchCsp(session);

    await t.step("UI-05 : filtres par état et par catégorie, avec compteurs", async () => {
      await reset(session, main);
      const all = (await session.findAll("[role=grid] [role=row]")).length - 1;
      await session.click(await session.button("Terminés"));
      const done = await session.until("filtre Terminés", async () => {
        const rows = (await session.findAll("[role=grid] [role=row]")).length - 1;
        return rows < all ? rows : 0;
      });
      const states = await session.run<string[]>(
        "return [...document.querySelectorAll('[role=grid] [role=row] .etat')].map((e) => e.textContent.trim())");
      check(states.every((s) => s.includes("Terminé")), `filtre Terminés : ${states}`);
      const badge = await session.run<string>(
        "return [...document.querySelectorAll('nav .filtre')].find((b) => b.textContent.includes('Terminés')).querySelector('.compte').textContent");
      check(Number(badge) === done, `compteur ${badge} pour ${done} lignes`);
      await session.click(await session.button("Tous"));
    });

    await t.step("UI-06 : recherche dans la liste (Ctrl+F)", async () => {
      await reset(session, main);
      await session.keys(CONTROL, "f");
      const focused = await session.run<boolean>("return document.activeElement?.type === 'search'");
      check(focused, "Ctrl+F ne place pas le curseur dans la recherche");
      const first = await session.run<string>("return document.querySelector('[role=grid] [role=row] .nom').textContent.trim()");
      const term = first.slice(0, 6);
      await session.type(await session.find("input[type=search]"), term);
      const names = await session.until("recherche appliquée", async () => {
        const list = await session.run<string[]>(
          "return [...document.querySelectorAll('[role=grid] [role=row] .nom')].map((e) => e.textContent.trim())");
        return list.every((n) => n.toLowerCase().includes(term.toLowerCase())) ? list : null;
      });
      check(names.length > 0, "la recherche ne garde rien");
      await session.run("const f = document.querySelector('input[type=search]'); f.value = ''; f.dispatchEvent(new Event('input', { bubbles: true })); return true;");
    });

    await t.step("fenêtre principale : accessibilité et CSP", async () => {
      await reset(session, main);
      // Lancement ordinaire (sans --demarrage) : la fenêtre s'affiche.
      const shown = await session.run<string>("return document.visibilityState");
      check(shown === "visible", `fenêtre principale : ${shown}`);
      await audit(session, "principale");
    });

    await t.step("UI-09 : Ctrl+N ouvre la fenêtre Ajouter", async () => {
      await reset(session, main);
      const before = new Set(await session.windows());
      await session.keys(CONTROL, "n");
      const handle = await session.until("fenêtre Ajouter", async () =>
        (await session.windows()).find((h) => !before.has(h)));
      await session.switchTo(handle);
      await session.until("page Ajouter", () => session.run<boolean>("return !!document.querySelector('h1')"));
      await watchCsp(session);
      const title = await session.run<string>("return document.querySelector('h1').textContent");
      check(title.includes("Ajouter"), `titre : ${title}`);
      await audit(session, "ajouter");
      await closeByEscape(session, handle, main);
    });

    await t.step("UI-10 : réglages par onglets", async () => {
      await reset(session, main);
      const handle = await open(session, main, { kind: "reglages" });
      const tabs = await session.findAll("[role=tab]");
      check(tabs.length === 5, `${tabs.length} onglets`);
      for (const tab of tabs) {
        await session.click(tab);
        await audit(session, `reglages (${await session.text(tab)})`);
      }
      await closeByEscape(session, handle, main);
    });

    await t.step("UI-01 : fenêtre de suivi", async () => {
      await reset(session, main);
      const id = await downloadWith(session, main, "downloading");
      const handle = await open(session, main, { kind: "suivi", id });
      await session.buttonSoon("Pause");
      await session.buttonSoon("Ouvrir le dossier");
      await audit(session, "suivi");
      await closeByEscape(session, handle, main);
    });

    await t.step("UI-02 : fenêtre Terminé", async () => {
      await reset(session, main);
      const done = await open(session, main, { kind: "termine", id: await downloadWith(session, main, "completed") });
      await session.buttonSoon("Ouvrir le dossier");
      const keep = await session.run<boolean>("return !!document.querySelector('input[type=checkbox]')");
      check(keep, "case \"Ne plus afficher\" absente");
      await audit(session, "termine");
      await closeByEscape(session, done, main);
    });

    await t.step("UI-03 : alerte d'échec", async () => {
      await reset(session, main);
      const failed = await open(session, main, { kind: "echec", id: await downloadWith(session, main, "failed") });
      await session.buttonSoon("Réessayer");
      await audit(session, "echec");
      await closeByEscape(session, failed, main);
    });

    await t.step("UI-12 : fenêtre de capture", async () => {
      await reset(session, main);
      await popup(session, main, "Simuler une capture", "Plus tard", "capture");
    });

    await t.step("UI-13 : fenêtre vidéo", async () => {
      await reset(session, main);
      await popup(session, main, "une vidéo", "Télécharger", "video", async () => {
        // Analyse simulée : qualités avec taille estimée, format compatible proposé.
        await session.until("qualités", async () => (await session.findAll("input[name=qualite]")).length > 3);
      });
    });

    await t.step("UI-14 : fenêtre des liens", async () => {
      await reset(session, main);
      await popup(session, main, "des liens", "Télécharger", "liens", async () => {
        await session.until("liens à cocher", async () => (await session.findAll("input[type=checkbox]")).length > 3);
      });
    });
    await t.step("UI-07 : un lien copié propose de le télécharger", async () => {
      await reset(session, main);
      const copy = async (text: string) => {
        const xclip = new Deno.Command("xclip", { args: ["-selection", "clipboard", "-i"], stdin: "piped" }).spawn();
        const writer = xclip.stdin.getWriter();
        await writer.write(new TextEncoder().encode(text));
        await writer.close();
        await xclip.status;
      };
      // Un texte quelconque ne propose rien.
      await copy("bonjour, rien à télécharger");
      await new Promise((resolve) => setTimeout(resolve, 1500));
      check((await session.findAll(".copie")).length === 0, "bandeau pour un texte sans lien");
      // Un lien de fichier : bandeau, puis Ajouter prérempli.
      const url = "https://miroir.exemple.org/pub/debian-13-amd64-netinst.iso";
      await copy(url);
      const banner = await session.until("bandeau du lien copié", async () => (await session.findAll(".copie"))[0]);
      const label = await session.text(banner);
      check(label.includes("debian-13-amd64-netinst.iso"), `bandeau : ${label}`);
      await audit(session, "principale (lien copié)");
      const before = new Set(await session.windows());
      await session.click(await session.find(".copie button"));
      const handle = await session.until("fenêtre Ajouter", async () =>
        (await session.windows()).find((h) => !before.has(h)));
      await session.switchTo(handle);
      const value = await session.until("adresse préremplie", () =>
        session.run<string>("const f = document.querySelector('textarea'); return f && f.value.includes('netinst') ? f.value : ''"));
      check(value.trim() === url, `champ : ${value}`);
      await closeByEscape(session, handle, main);
      check((await session.findAll(".copie")).length === 0, "le bandeau reste après Télécharger");
    });

    await t.step("UI-04 : un lot de liens n'ouvre pas une fenêtre par élément", async () => {
      await reset(session, main);
      const before = await total(session, main);
      const opened = new Set(await session.windows());
      await session.click(await session.button("des liens"));
      const handle = await session.until("fenêtre des liens", async () =>
        (await session.windows()).find((h) => !opened.has(h)));
      await session.switchTo(handle);
      await session.until("liens à cocher", async () => (await session.findAll("input[type=checkbox]")).length > 3);
      const chosen = await session.run<number>("return document.querySelectorAll('input[type=checkbox]:checked').length");
      check(chosen > 1, `${chosen} lien(s) coché(s) d'office`);
      await session.click(await session.button(`Télécharger (${chosen})`));
      await session.until("fenêtre des liens fermée", async () => !(await session.windows()).includes(handle));
      // Ni fenêtre de suivi par lien, ni autre fenêtre : la principale seule.
      await new Promise((resolve) => setTimeout(resolve, 2000));
      const windows = await session.windows();
      check(windows.length === 1 && windows[0] === main, `fenêtres ouvertes : ${windows.length}`);
      const after = await total(session, main);
      check(after === before + chosen, `liste : ${before} puis ${after} pour ${chosen} liens`);
    });
  } finally {
    await session.close().catch(() => {});
    driver.kill();
    await driver.status;
    console.log(JSON.stringify(report, null, 2));
  }
});

Deno.test("T7.4 : démarrage avec le système (service réel, dossiers temporaires)", async (t) => {
  const home = await Deno.makeTempDir({ prefix: "tresse-e2e-" });
  const entry = `${home}/config/autostart/tresse.desktop`;
  const present = () => Deno.stat(entry).then(() => true, () => false);
  const driver = new Deno.Command("WebKitWebDriver", {
    args: [`--port=${port}`],
    env: { TAURI_WEBVIEW_AUTOMATION: "true", TRESSE_DATA_DIR: `${home}/donnees`, XDG_CONFIG_HOME: `${home}/config` },
    stdout: "null",
    stderr: "null",
  }).spawn();
  await new Promise((resolve) => setTimeout(resolve, 1500));
  // Comme la session au démarrage : avec --demarrage.
  const session = await Session.start(base, binary, ["--demarrage"]);
  try {
    const main = (await session.windows())[0];
    await session.until("page principale", () => session.run<boolean>("return document.readyState === 'complete'"));

    await t.step("lancé par la session, Tresse reste dans la zone de notification", async () => {
      const shown = await session.run<string>("return document.visibilityState");
      check(shown === "hidden", `fenêtre principale : ${shown}`);
    });

    await t.step("la case des réglages crée puis retire l'entrée de session", async () => {
      const handle = await open(session, main, { kind: "reglages" });
      const toggle = async (expected: boolean) => {
        const label = await session.until("case Démarrer avec le système", () =>
          session.run<Element | null>(
            "return [...document.querySelectorAll('label')].find((l) => l.textContent.includes('Démarrer avec le système')) ?? null",
          ));
        await session.click(label);
        const checked = await session.run<boolean>(
          "return [...document.querySelectorAll('label')].find((l) => l.textContent.includes('Démarrer avec le système')).querySelector('input').checked",
        );
        check(checked === expected, `case : ${checked}`);
        await session.click(await session.button("Enregistrer"));
      };
      await toggle(true);
      await session.until("entrée de session écrite", present);
      const content = await Deno.readTextFile(entry);
      const program = await Deno.realPath(binary);
      check(content.includes(`\nTryExec=${program}\n`), content);
      check(content.includes(`\nExec="${program}" --demarrage\n`), content);
      await toggle(false);
      await session.until("entrée de session retirée", async () => !(await present()));
      await closeByEscape(session, handle, main);
    });
  } finally {
    await session.close().catch(() => {});
    driver.kill();
    await driver.status;
    await Deno.remove(home, { recursive: true }).catch(() => {});
  }
});
