// Vérification des messages reçus par le service worker (NEW-13), sans dépendance au navigateur :
// expéditeur de confiance, champs typés et bornés.

import type { MediaEntry } from "./rules.ts";

const MAX_URL = 32 * 1024;
const MAX_TEXT = 2048;

/** Ce que le service worker sait de l'expéditeur (`chrome.runtime.MessageSender`). */
export interface Sender {
  id?: string | undefined;
  tab?: unknown;
  url?: string | undefined;
}

/**
 * Expéditeur de confiance : cette extension seulement, depuis l'une de ses pages (fenêtre, options,
 * même ouvertes dans un onglet) ou depuis un onglet http(s) (script de page).
 */
export function trusted(
  sender: Sender,
  extensionId: string,
  extensionBase = `chrome-extension://${extensionId}/`,
): boolean {
  if (!extensionId || sender.id !== extensionId) return false;
  // Base des pages de l'extension : `chrome-extension://<id>/` (Chromium), `moz-extension://<uuid>/`
  // (Firefox, LibreWolf) ; une base mal formée ne laisse passer aucune page.
  if (!/^(chrome|moz)-extension:\/\/[^/]+\/$/.test(extensionBase)) return false;
  const url = sender.url ?? "";
  if (url.startsWith(extensionBase)) return true;
  return sender.tab !== undefined && /^https?:\/\//i.test(url);
}

/** Texte borné, sinon rien. */
export function text(value: unknown, max = MAX_TEXT): string | undefined {
  return typeof value === "string" && value.length <= max ? value : undefined;
}

/** Adresse http(s) bornée, sinon rien. */
export function webUrl(value: unknown): string | undefined {
  const url = text(value, MAX_URL);
  return url && /^https?:\/\//i.test(url) ? url : undefined;
}

/** Flux décrit par un script de page, relu champ par champ. */
export function readMedia(value: unknown): MediaEntry | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const entry = value as Record<string, unknown>;
  const url = webUrl(entry["url"]);
  const kind = entry["kind"];
  if (!url || (kind !== "stream" && kind !== "file")) return undefined;
  const size = typeof entry["size"] === "number" && Number.isFinite(entry["size"]) && entry["size"] >= 0
    ? entry["size"]
    : undefined;
  return {
    url,
    kind,
    mime: text(entry["mime"], 256) ?? "",
    label: text(entry["label"], 32) ?? "",
    size,
    pageUrl: webUrl(entry["pageUrl"]),
    documentId: text(entry["documentId"], 256),
  };
}
