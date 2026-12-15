// Service worker de l'extension : capture des téléchargements, menus contextuels, repérage des flux
// vidéo et échange avec l'application par la messagerie native. Portage typé de `background.js`
// d'IDM-REA ; écarts : messages vérifiés (NEW-13), liens magnet laissés au navigateur (NEW-21).

import type { BrowserReply } from "./generated/BrowserReply.ts";
import type { BrowserRequest } from "./generated/BrowserRequest.ts";
import { readMedia, text, trusted, webUrl } from "./messages.ts";
import {
  baseName,
  classifyMediaResponse,
  cleanTitle,
  DEFAULT_SETTINGS,
  feedVideoUrl,
  HOST_NAME,
  isMagnet,
  isMediaSite,
  isVideoPage,
  type MediaEntry,
  mediaFileName,
  type PageDescription,
  pickBestMedia,
  rememberMedia,
  type Settings,
  shouldCapture,
  totalSize,
  videoName,
} from "./rules.ts";

const BYPASS_WINDOW_MS = 5000;
let bypassUntil = 0;

// ---------------------------------------------------------------------------------------------
// Échange avec l'application

type Reply = BrowserReply & { name?: string };

/** `quiet` : message d'arrière-plan (analyse anticipée), dont l'échec ne mérite pas le badge "!". */
async function sendToApp(message: BrowserRequest, quiet = false): Promise<BrowserReply> {
  try {
    const reply = (await chrome.runtime.sendNativeMessage(HOST_NAME, message)) as BrowserReply | undefined;
    if (!quiet) await chrome.action.setBadgeText({ text: reply?.ok ? "" : "!" });
    return reply ?? { ok: false, error: "Réponse vide de Tresse." };
  } catch (error) {
    // Hôte non installé ou application introuvable : le navigateur garde la main (EXT-24).
    if (!quiet) {
      await chrome.action.setBadgeBackgroundColor({ color: "#C2183F" });
      await chrome.action.setBadgeText({ text: "!" });
    }
    return { ok: false, error: error instanceof Error ? error.message : String(error) };
  }
}

async function getSettings(): Promise<Settings> {
  return (await chrome.storage.sync.get(DEFAULT_SETTINGS)) as Settings;
}

/** Cookies du site visé seulement : l'application les rejoue pour les fichiers qui exigent une session. */
async function cookieHeader(url: string): Promise<string | undefined> {
  try {
    const cookies = await chrome.cookies.getAll({ url });
    return cookies.map((cookie) => `${cookie.name}=${cookie.value}`).join("; ") || undefined;
  } catch {
    return undefined;
  }
}

interface FileFields {
  fileName?: string | undefined;
  mime?: string | undefined;
  size?: number | undefined;
}

async function sendDownload(url: string, referrer: string | undefined, extra: FileFields = {}): Promise<BrowserReply> {
  if (isMagnet(url)) return { ok: false, error: "Les liens magnet restent au navigateur." };
  const cookies = await cookieHeader(url);
  return await sendToApp({
    type: "download",
    url,
    userAgent: navigator.userAgent,
    ...(referrer ? { referrer } : {}),
    ...(cookies ? { cookies } : {}),
    ...(extra.fileName ? { fileName: extra.fileName } : {}),
    ...(extra.mime ? { mime: extra.mime } : {}),
    ...(extra.size !== undefined ? { size: extra.size } : {}),
  });
}

/** `name` : nom tiré de la page, sans extension (elle dépend du format choisi dans l'application). */
async function sendMedia(
  url: string,
  referrer: string | undefined,
  pageTitle: string | undefined,
  name: string | undefined,
): Promise<BrowserReply> {
  // Pour les sites vidéo connus, le titre trouvé par l'application est le bon.
  const fileName = isMediaSite(url) ? undefined : name;
  return await sendToApp({
    type: "media",
    url,
    userAgent: navigator.userAgent,
    ...(referrer ? { referrer } : {}),
    ...(pageTitle ? { pageTitle } : {}),
    ...(fileName ? { fileName } : {}),
  });
}

/** Fichier vidéo direct, nommé d'après la page quand c'est possible. */
async function sendMediaFile(
  url: string,
  referrer: string | undefined,
  name: string | undefined,
  mime?: string,
): Promise<BrowserReply> {
  return await sendDownload(url, referrer, { fileName: mediaFileName(name, url, mime) });
}

/**
 * Nom de la vidéo d'après la page principale de l'onglet : le lecteur est souvent dans une iframe
 * d'un autre site, dont le titre ne dit rien. Rien pour les sites vidéo connus.
 */
async function videoNameFor(tabId: number | undefined): Promise<string | undefined> {
  if (tabId === undefined) return undefined;
  const described = (await chrome.tabs
    .sendMessage(tabId, { type: "describe-page" }, { frameId: 0 })
    .catch(() => null)) as PageDescription | null;
  const page = described ??
    (await chrome.tabs.get(tabId).then(
      (tab): PageDescription => ({ url: tab.url, title: tab.title }),
      () => null,
    ));
  return page && !isMediaSite(page.url) ? videoName(page) : undefined;
}

// ---------------------------------------------------------------------------------------------
// Capture des téléchargements du navigateur

chrome.downloads.onCreated.addListener(async (item) => {
  if (item.state !== "in_progress" || item.byExtensionId === chrome.runtime.id) return;
  if (Date.now() < bypassUntil) {
    // Alt + clic : l'utilisateur veut que le navigateur s'en charge (EXT-25).
    bypassUntil = 0;
    return;
  }
  const settings = await getSettings();
  if (!settings.capture || !shouldCapture(item, settings)) return;

  // Pause le temps que l'application confirme : sans réponse, le navigateur reprend la main.
  await chrome.downloads.pause(item.id).catch(() => {});
  const url = item.finalUrl || item.url;
  const reply = await sendDownload(url, item.referrer, {
    fileName: baseName(item.filename) || undefined,
    mime: item.mime || undefined,
    size: item.totalBytes > 0 ? item.totalBytes : undefined,
  });
  if (reply.ok) {
    await chrome.downloads.cancel(item.id).catch(() => {});
    await chrome.downloads.erase({ id: item.id }).catch(() => {});
  } else {
    await chrome.downloads.resume(item.id).catch(() => {});
  }
});

// ---------------------------------------------------------------------------------------------
// Menus contextuels

const MENU = {
  link: "tresse-lien",
  media: "tresse-media",
  pageVideo: "tresse-video-page",
  allLinks: "tresse-tous-les-liens",
  selectedLinks: "tresse-liens-selectionnes",
} as const;

// Liens web seulement : un lien magnet reste au navigateur (NEW-21).
const WEB = ["http://*/*", "https://*/*"];

chrome.runtime.onInstalled.addListener(async () => {
  await chrome.contextMenus.removeAll();
  chrome.contextMenus.create({ id: MENU.link, title: "Télécharger le lien avec Tresse", contexts: ["link"], targetUrlPatterns: WEB });
  chrome.contextMenus.create({ id: MENU.media, title: "Télécharger cette vidéo avec Tresse", contexts: ["video", "audio"] });
  chrome.contextMenus.create({ id: MENU.pageVideo, title: "Télécharger la vidéo de cette page", contexts: ["page", "frame"] });
  chrome.contextMenus.create({ id: MENU.selectedLinks, title: "Télécharger les liens sélectionnés...", contexts: ["selection"] });
  chrome.contextMenus.create({ id: MENU.allLinks, title: "Télécharger tous les liens de la page...", contexts: ["page"] });
});

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  const pageUrl = info.frameUrl || info.pageUrl || "";
  switch (info.menuItemId) {
    case MENU.link:
      if (info.linkUrl) await sendDownload(info.linkUrl, info.pageUrl);
      break;
    case MENU.media:
      if (!pageUrl) break;
      // Une source directe se télécharge telle quelle ; un flux "blob:" se retrouve depuis la page.
      if (/^https?:/i.test(info.srcUrl ?? "") && !isMediaSite(pageUrl) && info.srcUrl) {
        await sendMediaFile(info.srcUrl, pageUrl, await videoNameFor(tab?.id));
      } else {
        await sendMedia(pageUrl, info.pageUrl, tab?.title, await videoNameFor(tab?.id));
      }
      break;
    case MENU.pageVideo:
      if (pageUrl) await downloadVideo(tab?.id, pageUrl, info.pageUrl, tab?.title, null);
      break;
    case MENU.allLinks:
    case MENU.selectedLinks: {
      if (tab?.id === undefined) break;
      const links = (await chrome.tabs
        .sendMessage(
          tab.id,
          { type: "collect-links", selectionOnly: info.menuItemId === MENU.selectedLinks },
          { frameId: info.frameId ?? 0 },
        )
        .catch(() => null)) as { url: string; text?: string }[] | null;
      if (links?.length) {
        await sendToApp({
          type: "links",
          links,
          userAgent: navigator.userAgent,
          ...(info.pageUrl ? { referrer: info.pageUrl } : {}),
          ...(tab.title ? { pageTitle: tab.title } : {}),
        });
      }
      break;
    }
  }
});

// ---------------------------------------------------------------------------------------------
// Flux vidéo repérés sur chaque onglet (comme le panneau vidéo d'IDM)

// Le service worker peut s'endormir : la liste est gardée dans le stockage de session du navigateur.
// Les écritures sont enchaînées pour ne pas perdre d'entrées quand plusieurs réponses arrivent.
let mediaWrites: Promise<void> = Promise.resolve();

const mediaKey = (tabId: number): string => `media:${tabId}`;

async function getTabMedia(tabId: number | undefined): Promise<MediaEntry[]> {
  if (tabId === undefined) return [];
  const key = mediaKey(tabId);
  const stored = (await chrome.storage.session.get(key))[key];
  return Array.isArray(stored) ? (stored as MediaEntry[]) : [];
}

function updateTabMedia(tabId: number, update: (list: MediaEntry[]) => MediaEntry[]): Promise<void> {
  mediaWrites = mediaWrites
    .then(async () => {
      const list = update(await getTabMedia(tabId));
      await chrome.storage.session.set({ [mediaKey(tabId)]: list });
      await chrome.action.setBadgeBackgroundColor({ tabId, color: "#222831" }).catch(() => {});
      await chrome.action.setBadgeText({ tabId, text: list.length ? String(list.length) : "" }).catch(() => {});
    })
    .catch(() => {});
  return mediaWrites;
}

chrome.webRequest.onHeadersReceived.addListener(
  (details) => {
    if (details.tabId < 0 || details.statusCode >= 400) return;
    const header = (name: string): string | undefined =>
      details.responseHeaders?.find((h) => h.name.toLowerCase() === name)?.value;
    const size = totalSize(header("content-length"), header("content-range"));
    const media = classifyMediaResponse(details.url, header("content-type"), size, details.initiator);
    if (media) {
      // Chrome ne donne que l'origine du lecteur (page d'origine) et l'identifiant de son document :
      // chaque épisode chargé dans le lecteur est un nouveau document.
      updateTabMedia(details.tabId, (list) =>
        rememberMedia(list, { ...media, pageUrl: details.initiator, documentId: details.documentId }));
    }
  },
  { urls: ["<all_urls>"], types: ["media", "xmlhttprequest", "other"] },
  ["responseHeaders"],
);

chrome.tabs.onUpdated.addListener((tabId, changeInfo) => {
  // Nouvelle page : on oublie les flux de la précédente.
  if (changeInfo.status === "loading" && changeInfo.url) void updateTabMedia(tabId, () => []);
});

chrome.tabs.onRemoved.addListener((tabId) => {
  mediaWrites = mediaWrites.then(() => chrome.storage.session.remove(mediaKey(tabId))).catch(() => {});
});

type Target =
  | { kind: "media"; url: string; referrer?: string | undefined; pageTitle?: string | undefined; name?: string | undefined; page?: boolean }
  | { kind: "file"; url: string; referrer?: string | undefined; name?: string | undefined; mime?: string | undefined };

/**
 * Ce que "Télécharger cette vidéo" confie à l'application : la page entière pour les sites connus
 * (l'application choisit la qualité), sinon la source directe du lecteur, sinon le meilleur flux
 * repéré, en dernier recours la page.
 */
async function resolveVideo(
  tabId: number | undefined,
  pageUrl: string,
  referrer: string | undefined,
  pageTitle: string | undefined,
  sourceUrl: string | null | undefined,
  documentId?: string,
  waitMs = 0,
): Promise<Target> {
  if (isMediaSite(pageUrl)) return { kind: "media", url: pageUrl, referrer, pageTitle };
  const name = await videoNameFor(tabId);
  if (sourceUrl && /^https?:/i.test(sourceUrl)) return { kind: "file", url: sourceUrl, referrer: pageUrl, name };
  let best = pickBestMedia(await getTabMedia(tabId), documentId);
  // Lecteur pas encore lancé : on attend que la lecture fasse passer le flux (borné).
  for (const deadline = Date.now() + waitMs; !best && Date.now() < deadline; ) {
    await new Promise((resolve) => setTimeout(resolve, STREAM_POLL_MS));
    best = pickBestMedia(await getTabMedia(tabId), documentId);
  }
  if (!best) return { kind: "media", url: pageUrl, referrer, pageTitle, name, page: true };
  // Page d'origine : celle du lecteur qui a chargé le flux (souvent une iframe d'un autre site).
  const origin = documentId && best.documentId === documentId ? pageUrl : best.pageUrl ?? pageUrl;
  return best.kind === "stream"
    ? { kind: "media", url: best.url, referrer: origin, pageTitle, name }
    : { kind: "file", url: best.url, referrer: origin, name, mime: best.mime };
}

/** Attente d'un flux après le clic sur un lecteur encore vide, et intervalle de vérification. */
const STREAM_WAIT_MS = 30_000;
const STREAM_POLL_MS = 500;

async function downloadVideo(
  tabId: number | undefined,
  pageUrl: string,
  referrer: string | undefined,
  pageTitle: string | undefined,
  sourceUrl: string | null | undefined,
  documentId?: string,
  waitForStream = false,
): Promise<BrowserReply> {
  const target = await resolveVideo(
    tabId,
    pageUrl,
    referrer,
    pageTitle,
    sourceUrl,
    documentId,
    waitForStream ? STREAM_WAIT_MS : 0,
  );
  return target.kind === "media"
    ? await sendMedia(target.url, target.referrer, target.pageTitle, target.name)
    : await sendMediaFile(target.url, target.referrer, target.name, target.mime);
}

// Analyse anticipée (comme IDM) : dès que le bouton apparaît sur un lecteur, l'application analyse la
// vidéo en silence. Une même adresse n'est envoyée qu'une fois toutes les cinq minutes.
const PREPARE_INTERVAL_MS = 5 * 60 * 1000;
const preparedAt = new Map<string, number>();

async function prepareVideo(
  tabId: number | undefined,
  pageUrl: string,
  referrer: string | undefined,
  pageTitle: string | undefined,
  sourceUrl: string | null | undefined,
  documentId?: string,
): Promise<Reply> {
  const target = await resolveVideo(tabId, pageUrl, referrer, pageTitle, sourceUrl, documentId);
  // Pages de vidéo des sites connus et flux repérés seulement : pas l'accueil d'un site.
  const worthIt = target.kind === "media" && (isMediaSite(target.url) ? isVideoPage(target.url) : !target.page);
  const last = preparedAt.get(target.url) ?? 0;
  if (worthIt && Date.now() - last > PREPARE_INTERVAL_MS) {
    preparedAt.set(target.url, Date.now());
    // Jamais de cookies (NEW-09), et l'application ne s'ouvre pas pour si peu (BRW-10).
    await sendToApp(
      {
        type: "prepare",
        url: target.url,
        userAgent: navigator.userAgent,
        ...(target.referrer ? { referrer: target.referrer } : {}),
      },
      true,
    );
  }
  const name = target.name ?? (isMediaSite(pageUrl) ? cleanTitle(pageTitle, pageUrl) : undefined);
  return { ok: true, ...(name ? { name } : {}) };
}

// ---------------------------------------------------------------------------------------------
// Messages du script de page et de la fenêtre de l'extension, vérifiés avant tout (NEW-13)

async function handle(message: Record<string, unknown>, sender: chrome.runtime.MessageSender): Promise<unknown> {
  // Un onglet ne parle que de lui-même ; seule la fenêtre de l'extension désigne un onglet.
  const tabId = sender.tab?.id ?? (typeof message["tabId"] === "number" ? message["tabId"] : undefined);
  const pageUrl = webUrl(message["pageUrl"]);
  const referrer = webUrl(message["referrer"]);
  const pageTitle = text(message["pageTitle"]);
  const sourceUrl = webUrl(message["sourceUrl"]);
  // Bouton d'un lecteur : la vidéo affichée, même quand le fil garde l'adresse de l'accueil (EXT-26).
  const videoUrl = pageUrl && feedVideoUrl(pageUrl, text(message["playerId"], 64));
  // Le titre du fil ("TikTok - Make Your Day") ne nomme pas cette vidéo : l'application trouvera le sien.
  const videoTitle = videoUrl === pageUrl ? pageTitle : undefined;
  switch (message["type"]) {
    case "bypass":
      bypassUntil = Date.now() + BYPASS_WINDOW_MS;
      return { ok: true };
    case "ping":
      return await sendToApp({ type: "ping" });
    case "list-media": {
      // Menu du bouton : les flux du lecteur d'abord, ceux des autres lecteurs de l'onglet ensuite.
      const media = await getTabMedia(tabId);
      const own = (entry: MediaEntry): boolean =>
        sender.documentId !== undefined && entry.documentId === sender.documentId;
      return [...media.filter(own), ...media.filter((entry) => !own(entry))];
    }
    case "video":
      if (!videoUrl) break;
      return await downloadVideo(
        tabId,
        videoUrl,
        referrer,
        videoTitle,
        sourceUrl,
        sender.documentId,
        message["waitForStream"] === true,
      );
    case "prepare-video":
      if (!videoUrl) break;
      return await prepareVideo(tabId, videoUrl, referrer, videoTitle, sourceUrl, sender.documentId);
    case "download-media": {
      const media = readMedia(message["media"]);
      if (!media || !pageUrl) break;
      const name = await videoNameFor(tabId);
      const origin = media.documentId === sender.documentId ? pageUrl : media.pageUrl ?? pageUrl;
      return media.kind === "stream"
        ? await sendMedia(media.url, origin, pageTitle, name)
        : await sendMediaFile(media.url, origin, name, media.mime);
    }
    case "page-video":
      if (!pageUrl) break;
      return await downloadVideo(tabId, pageUrl, pageUrl, pageTitle, null);
    default:
      break;
  }
  return { ok: false, error: "Message refusé." };
}

chrome.runtime.onMessage.addListener((message: unknown, sender, sendResponse) => {
  if (!trusted(sender, chrome.runtime.id, chrome.runtime.getURL("")) || typeof message !== "object" || message === null) return false;
  handle(message as Record<string, unknown>, sender).then(sendResponse, (error: unknown) =>
    sendResponse({ ok: false, error: String(error) }));
  return true; // réponse asynchrone
});
