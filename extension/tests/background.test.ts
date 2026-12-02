// Capture des téléchargements par le service worker (`src/background.ts`), contre une API `chrome`
// simulée : l'application injoignable laisse le téléchargement au navigateur (EXT-24), une capture
// acceptée le retire du navigateur, et Alt + clic le laisse au navigateur (EXT-25, partie service
// worker ; la touche Alt elle-même reste en recette manuelle).

import { DEFAULT_SETTINGS } from "../src/rules.ts";

function assertEquals(actual: unknown, expected: unknown): void {
  const [a, b] = [JSON.stringify(actual), JSON.stringify(expected)];
  if (a !== b) throw new Error(`attendu ${b}, obtenu ${a}`);
}

const EXTENSION_ID = "aaimkiidhabefibammcagilkccnncpbb";

type Listener = (...args: unknown[]) => unknown;

/** Appels faits à l'API, dans l'ordre (`downloads.pause:7`...). */
const calls: string[] = [];
const listeners = new Map<string, Listener[]>();
/** Réponse de l'application à la prochaine requête ; une erreur : hôte injoignable. */
let appReply: (() => Promise<unknown>) | null = null;

const overrides: Record<string, unknown> = {
  "chrome.runtime.id": EXTENSION_ID,
  "chrome.runtime.getURL": (path: string) => `chrome-extension://${EXTENSION_ID}/${path}`,
  "chrome.storage.sync.get": () => Promise.resolve({ ...DEFAULT_SETTINGS }),
  "chrome.runtime.sendNativeMessage": (_host: string, message: { type: string }) => {
    calls.push(`sendNativeMessage:${message.type}`);
    return appReply ? appReply() : Promise.resolve({ ok: true });
  },
};

/** Toute l'API : un `addListener` mémorise, tout autre appel est noté et réussit. */
function fake(path: string): unknown {
  return new Proxy(function () {}, {
    get(_target, property) {
      if (property === "then") return undefined;
      const next = `${path}.${String(property)}`;
      return next in overrides ? overrides[next] : fake(next);
    },
    apply(_target, _this, args: unknown[]) {
      if (path.endsWith(".addListener")) {
        const event = path.slice("chrome.".length, -".addListener".length);
        listeners.set(event, [...(listeners.get(event) ?? []), args[0] as Listener]);
        return undefined;
      }
      const name = path.slice("chrome.".length);
      const first = args[0];
      calls.push(typeof first === "number" ? `${name}:${first}` : name);
      return Promise.resolve(undefined);
    },
  });
}

(globalThis as Record<string, unknown>).chrome = fake("chrome");
// Adresse calculée : le module n'entre pas dans la vérification de types de Deno (types de
// l'API chrome absents ici), il est seulement exécuté.
await import(new URL("../src/background.ts", import.meta.url).href);

function emit(event: string, ...args: unknown[]): Promise<unknown[]> {
  return Promise.all((listeners.get(event) ?? []).map((listener) => listener(...args)));
}

/** Un fichier que le navigateur commence à télécharger. */
function item(id: number): Record<string, unknown> {
  return {
    id,
    url: `https://exemple.org/fichiers/f${id}.zip`,
    finalUrl: `https://exemple.org/fichiers/f${id}.zip`,
    filename: `/home/exemple/Téléchargements/f${id}.zip`,
    mime: "application/zip",
    totalBytes: 4096,
    state: "in_progress",
    referrer: "https://exemple.org/page",
  };
}

function downloadCalls(): string[] {
  return calls.filter((call) => call.startsWith("downloads.") || call.startsWith("sendNative"));
}

Deno.test("EXT-24 application injoignable : le navigateur reprend son téléchargement", async () => {
  calls.length = 0;
  appReply = () => Promise.reject(new Error("Specified native messaging host not found."));
  await emit("downloads.onCreated", item(7));
  assertEquals(downloadCalls(), ["downloads.pause:7", "sendNativeMessage:download", "downloads.resume:7"]);
  // Badge "!" : la liaison est rompue.
  assertEquals(calls.includes("action.setBadgeText"), true);
});

Deno.test("capture acceptée : le téléchargement quitte le navigateur", async () => {
  calls.length = 0;
  appReply = () => Promise.resolve({ ok: true });
  await emit("downloads.onCreated", item(8));
  assertEquals(downloadCalls(), [
    "downloads.pause:8",
    "sendNativeMessage:download",
    "downloads.cancel:8",
    "downloads.erase",
  ]);
});

Deno.test("capture refusée par l'application : le navigateur reprend", async () => {
  calls.length = 0;
  appReply = () => Promise.resolve({ ok: false, error: "Refusé." });
  await emit("downloads.onCreated", item(9));
  assertEquals(downloadCalls(), ["downloads.pause:9", "sendNativeMessage:download", "downloads.resume:9"]);
});

Deno.test("après un message de contournement (Alt + clic), le téléchargement suivant reste au navigateur", async () => {
  calls.length = 0;
  appReply = () => Promise.resolve({ ok: true });
  const page = { id: EXTENSION_ID, url: "https://exemple.org/page", tab: { id: 3 } };
  const answers: unknown[] = [];
  await emit("runtime.onMessage", { type: "bypass" }, page, (answer: unknown) => answers.push(answer));
  await new Promise((resolve) => setTimeout(resolve, 0));
  assertEquals(answers, [{ ok: true }]);
  await emit("downloads.onCreated", item(10));
  assertEquals(downloadCalls(), []);
  // Une seule fois : le suivant est de nouveau capturé.
  await emit("downloads.onCreated", item(11));
  assertEquals(downloadCalls()[0], "downloads.pause:11");
});

Deno.test("un message d'une autre extension est ignoré", async () => {
  calls.length = 0;
  const stranger = { id: "autre-extension", url: "https://exemple.org/page", tab: { id: 3 } };
  const handled = await emit("runtime.onMessage", { type: "bypass" }, stranger, () => {});
  assertEquals(handled, [false]);
  appReply = () => Promise.resolve({ ok: true });
  await emit("downloads.onCreated", item(12));
  assertEquals(downloadCalls()[0], "downloads.pause:12");
});
