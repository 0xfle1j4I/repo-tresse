// Fenêtre de l'extension : état de la liaison avec Tresse, réglages rapides, vidéo de la page et flux
// repérés sur l'onglet (EXT-22).

import { DEFAULT_SETTINGS, formatSize, isMediaSite, type MediaEntry, type Settings } from "./rules.ts";

function element<T extends HTMLElement>(id: string): T {
  const found = document.getElementById(id);
  if (!found) throw new Error(`élément #${id} absent`);
  return found as T;
}

interface Reply {
  ok?: boolean;
  running?: boolean;
  error?: string;
}

const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });

// Réglages rapides.
const settings = (await chrome.storage.sync.get(DEFAULT_SETTINGS)) as Settings;
for (const key of ["capture", "videoButton"] as const) {
  const box = element<HTMLInputElement>(key);
  box.checked = settings[key];
  box.addEventListener("change", () => void chrome.storage.sync.set({ [key]: box.checked }));
}

// Accès aux sites (Firefox, LibreWolf) : en Manifest V3, une extension installée hors de leur
// catalogue n'a d'accès que là où l'utilisateur l'a accordé ; le script de page ne s'injecte pas
// ailleurs (ni dans l'iframe d'un lecteur hébergé ailleurs). L'accord demande un clic.
const ALL_SITES: chrome.permissions.Permissions = { origins: ["<all_urls>"] };
const access = element<HTMLDivElement>("access");
const showAccess = async (): Promise<void> => {
  access.hidden = await chrome.permissions.contains(ALL_SITES).catch(() => true);
};
void showAccess();
element<HTMLButtonElement>("grant").addEventListener("click", () => {
  // Dans un onglet à part : cette fenêtre se ferme dès que le navigateur affiche sa demande.
  void chrome.tabs.create({ url: chrome.runtime.getURL("autoriser.html") }).then(() => globalThis.close());
});

// État de la liaison avec l'application.
void chrome.runtime.sendMessage({ type: "ping" }).then((reply: Reply | undefined) => {
  const status = element<HTMLParagraphElement>("status");
  if (reply?.ok && reply.running) {
    status.textContent = "Relié à Tresse.";
    status.className = "status ok";
  } else if (reply?.ok) {
    status.textContent = "Tresse est fermé : il s'ouvrira tout seul au prochain téléchargement.";
    status.className = "status warn";
  } else {
    status.textContent = /not found|introuvable|not registered/i.test(reply?.error ?? "")
      ? "Tresse introuvable : ouvrez-le une fois pour qu'il se relie au navigateur."
      : `Tresse injoignable : ${reply?.error ?? "erreur inconnue"}`;
    status.className = "status error";
  }
});

// Vidéo de la page.
const pageButton = element<HTMLButtonElement>("pageVideo");
pageButton.disabled = !/^https?:/i.test(tab?.url ?? "");
pageButton.addEventListener("click", async () => {
  pageButton.disabled = true;
  const reply = (await chrome.runtime.sendMessage({
    type: "page-video",
    tabId: tab?.id,
    pageUrl: tab?.url,
    pageTitle: tab?.title,
  })) as Reply | undefined;
  pageButton.textContent = reply?.ok ? "Envoyé à Tresse" : "Échec : Tresse injoignable";
  setTimeout(() => globalThis.close(), 900);
});

// Flux repérés.
const knownSite = isMediaSite(tab?.url);
const media = knownSite
  ? []
  : (((await chrome.runtime.sendMessage({ type: "list-media", tabId: tab?.id })) ?? []) as MediaEntry[]);
element<HTMLSpanElement>("mediaCount").textContent = media.length ? `(${media.length})` : "";
const noMedia = element<HTMLParagraphElement>("noMedia");
noMedia.hidden = media.length > 0;
if (knownSite) noMedia.textContent = "Site vidéo reconnu : le bouton ci-dessus laisse choisir la qualité.";
for (const entry of media) {
  const item = document.createElement("li");
  const tag = document.createElement("span");
  tag.className = "tag";
  tag.textContent = entry.label;
  const name = document.createElement("span");
  name.className = "name";
  let shown = entry.url;
  try {
    shown = decodeURIComponent(new URL(entry.url).pathname.split("/").pop() || entry.url);
  } catch {
    // Adresse illisible : affichée telle quelle.
  }
  name.textContent = shown + (entry.size ? ` · ${formatSize(entry.size)}` : "");
  name.title = entry.url;
  const send = document.createElement("button");
  send.textContent = "Télécharger";
  send.addEventListener("click", async () => {
    const reply = (await chrome.runtime.sendMessage({
      type: "download-media",
      media: entry,
      tabId: tab?.id,
      pageUrl: tab?.url,
      pageTitle: tab?.title,
    })) as Reply | undefined;
    send.textContent = reply?.ok ? "Envoyé" : "Échec";
  });
  item.append(tag, name, send);
  element<HTMLUListElement>("media").append(item);
}

element<HTMLAnchorElement>("options").addEventListener("click", (event) => {
  event.preventDefault();
  void chrome.runtime.openOptionsPage();
});
