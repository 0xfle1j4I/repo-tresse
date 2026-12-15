// Règles de décision de l'extension, sans dépendance au navigateur (testées avec Deno).
// Portage typé de `lib/rules.js` d'IDM-REA ; écarts voulus : pas de torrents en v1 (ADR-0009), liste
// des sites vidéo partagée avec l'application (`sites.ts`, généré).

import { MEDIA_SITES } from "./sites.ts";

/** Nom de l'hôte de messagerie native (manifeste installé par l'application). */
export const HOST_NAME = "app.tresse.hote";

/** Réglages de l'extension (`chrome.storage.sync`). */
export interface Settings {
  capture: boolean;
  videoButton: boolean;
  extensions: string;
  excludedSites: string;
  minSizeKb: number;
  /** Sites où le bouton "Télécharger cette vidéo" ne s'affiche plus (menu du bouton). */
  buttonHiddenSites: string;
}

export const DEFAULT_SETTINGS: Readonly<Settings> = {
  capture: true,
  videoButton: true,
  // Types capturés, comme la liste "Types de fichiers" d'IDM ; plus de .torrent (ADR-0009).
  extensions:
    "zip rar 7z tar gz tgz bz2 xz zst iso img bin exe msi msix appx apk dmg deb rpm jar " +
    "mp3 m4a aac flac wav ogg opus wma mp4 mkv avi mov wmv flv webm m4v mpg mpeg 3gp ts " +
    "pdf epub doc docx xls xlsx ppt pptx odt ods odp",
  excludedSites: "",
  minSizeKb: 0,
  buttonHiddenSites: "",
};

/** Ce que l'extension lit d'un `chrome.downloads.DownloadItem`. */
export interface DownloadLike {
  url: string;
  finalUrl?: string | undefined;
  filename?: string | undefined;
  mime?: string | undefined;
  totalBytes?: number | undefined;
  referrer?: string | undefined;
}

/** Flux vidéo ou fichier repéré sur un onglet. */
export interface MediaEntry {
  url: string;
  kind: "stream" | "file";
  mime: string;
  size?: number | undefined;
  label: string;
  /** Origine du lecteur qui l'a chargé (page d'origine à rejouer). */
  pageUrl?: string | undefined;
  /** Document du lecteur (chaque épisode chargé est un nouveau document). */
  documentId?: string | undefined;
}

/** Description de la page envoyée par le script de page (`describe-page`). */
export interface PageDescription {
  url?: string | undefined;
  title?: string | undefined;
  ogTitle?: string | undefined;
  heading?: string | undefined;
  selected?: string[] | undefined;
}

// Serveurs de diffusion des sites vidéo : leurs morceaux ne servent à rien seuls.
const MEDIA_CDNS = [
  "googlevideo.com",
  "ytimg.com",
  "vimeocdn.com",
  "akamaized.net",
  "fbcdn.net",
  "cdninstagram.com",
  "twimg.com",
  "tiktokcdn.com",
  "ttwstatic.com",
];

const CAPTURED_MIME = [
  /^video\//,
  /^audio\//,
  /^application\/(zip|x-zip-compressed|x-7z-compressed|x-rar-compressed|vnd\.rar|gzip|x-gzip|x-tar|x-bzip2|x-xz|zstd)$/,
  /^application\/(x-msdownload|x-msi|x-ms-installer|vnd\.microsoft\.portable-executable|x-dosexec)$/,
  /^application\/(x-iso9660-image|x-apple-diskimage|vnd\.android\.package-archive|x-debian-package|x-rpm)$/,
  /^application\/(octet-stream|force-download|x-download|binary|pdf|epub\+zip)$/,
];

const STREAM_MIME = /^application\/(x-mpegurl|vnd\.apple\.mpegurl|dash\+xml)$/;
const STREAM_EXTENSIONS = ["m3u8", "mpd"];
// Morceaux de flux : on ne garde que la liste de lecture qui les décrit.
const SEGMENT_EXTENSIONS = ["ts", "m4s", "m4f", "m4v", "cmfv", "cmfa", "aac", "vtt", "webvtt", "key"];
const MIN_MEDIA_FILE_SIZE = 512 * 1024;

export function parseList(text: string | undefined | null): string[] {
  return String(text ?? "")
    .toLowerCase()
    .split(/[\s,;]+/)
    .map((token) => token.replace(/^\*?\./, "").trim())
    .filter(Boolean);
}

export function hostOf(url: string | undefined | null): string {
  try {
    return new URL(String(url ?? "")).hostname.toLowerCase();
  } catch {
    return "";
  }
}

function matchesSite(host: string, site: string): boolean {
  return host === site || host.endsWith("." + site);
}

/** Lien magnet complet (xt=urn:btih:... ou urn:btmh:...) : en v1, il reste au navigateur. */
export function isMagnet(url: string | undefined | null): boolean {
  const text = String(url ?? "").trim();
  return /^magnet:\?/i.test(text) && /[?&]xt=urn:bt[im]h:/i.test(text);
}

export function isMediaSite(url: string | undefined | null): boolean {
  const host = hostOf(url);
  return host !== "" && MEDIA_SITES.some((site) => matchesSite(host, site));
}

/** Extension en minuscules d'un nom de fichier ou d'une adresse ("" si aucune). */
export function extensionOf(nameOrUrl: string | undefined | null): string {
  if (!nameOrUrl) return "";
  let path = String(nameOrUrl);
  try {
    path = new URL(path).pathname;
  } catch {
    // Simple nom de fichier, éventuellement avec un chemin Windows.
  }
  let name = path.split(/[\\/]/).pop() ?? "";
  try {
    name = decodeURIComponent(name);
  } catch {
    // Séquence %XX invalide : le nom tel quel.
  }
  const dot = name.lastIndexOf(".");
  return dot > 0 && dot < name.length - 1 ? name.slice(dot + 1).toLowerCase() : "";
}

export function baseName(path: string | undefined | null): string {
  return String(path ?? "").split(/[\\/]/).pop() ?? "";
}

/**
 * Page d'une vidéo précise sur un site vidéo connu (pas l'accueil ni une liste) : elle mérite d'être
 * analysée d'avance, dès que le bouton apparaît sur son lecteur.
 */
export function isVideoPage(url: string | undefined | null): boolean {
  let parsed: URL;
  try {
    parsed = new URL(String(url ?? ""));
  } catch {
    return false;
  }
  const host = parsed.hostname.toLowerCase();
  if (matchesSite(host, "youtube.com") || matchesSite(host, "youtube-nocookie.com")) {
    return (parsed.pathname === "/watch" && parsed.searchParams.has("v")) ||
      /^\/(shorts|live|embed)\/[\w-]+/.test(parsed.pathname);
  }
  return parsed.pathname.replace(/\/+$/, "").length > 0;
}

/**
 * Adresse de la vidéo affichée dans un fil qui ne change pas d'adresse (EXT-26) : sur TikTok,
 * "Pour toi", "Abonnements" ou "Explorer" restent sur `tiktok.com/` pendant qu'on fait défiler les
 * vidéos. Le lecteur porte alors le numéro de sa vidéo (`xgwrapper-<rang>-<numéro>`), et
 * `tiktok.com/@/video/<numéro>` suffit à l'application. Toute autre page reste telle quelle.
 */
export function feedVideoUrl(pageUrl: string, playerId: string | undefined | null): string {
  let parsed: URL;
  try {
    parsed = new URL(pageUrl);
  } catch {
    return pageUrl;
  }
  if (!matchesSite(parsed.hostname.toLowerCase(), "tiktok.com") || /\/(video|photo)\/\d+/.test(parsed.pathname)) {
    return pageUrl;
  }
  const id = /^xgwrapper-\d{1,4}-(\d{15,22})$/.exec(String(playerId ?? ""))?.[1];
  return id ? `https://www.tiktok.com/@/video/${id}` : pageUrl;
}

/** Le site est-il dans une liste de domaines (sous-domaines compris) ? */
export function isListedSite(url: string | undefined | null, list: string | undefined | null): boolean {
  const host = hostOf(url);
  return host !== "" && parseList(list).some((site) => matchesSite(host, site));
}

export function isExcluded(url: string | undefined | null, settings: Settings): boolean {
  return isListedSite(url, settings.excludedSites);
}

/** Faut-il confier ce téléchargement du navigateur à l'application ? */
export function shouldCapture(item: DownloadLike, settings: Settings): boolean {
  const url = item.finalUrl || item.url || "";
  // blob:, data:, file: n'existent que dans le navigateur ; magnet: lui reste (ADR-0009).
  if (!/^https?:\/\//i.test(url)) return false;
  if (isExcluded(url, settings) || (item.referrer && isExcluded(item.referrer, settings))) return false;
  const total = item.totalBytes ?? -1;
  if (settings.minSizeKb > 0 && total > 0 && total < settings.minSizeKb * 1024) return false;

  const extension = extensionOf(item.filename) || extensionOf(url);
  if (extension) return parseList(settings.extensions).includes(extension);

  // Pas d'extension parlante ("telecharger.php?id=3") : on se fie au type annoncé par le serveur.
  const mime = String(item.mime ?? "").toLowerCase().split(";")[0]?.trim() ?? "";
  return CAPTURED_MIME.some((pattern) => pattern.test(mime));
}

/** Taille totale d'une réponse, y compris partielle ("Content-Range: bytes 0-1/12345"). */
export function totalSize(
  contentLength: string | undefined | null,
  contentRange: string | undefined | null,
): number | undefined {
  const total = /\/(\d+)\s*$/.exec(String(contentRange ?? ""));
  if (total?.[1]) return Number(total[1]);
  const length = Number(contentLength);
  return Number.isFinite(length) && length > 0 ? length : undefined;
}

/** Une réponse réseau est-elle une vidéo ou une musique à proposer ? */
export function classifyMediaResponse(
  url: string,
  contentType: string | undefined | null,
  size: number | undefined,
  pageUrl: string | undefined | null,
): MediaEntry | null {
  if (!/^https?:\/\//i.test(url)) return null;
  const host = hostOf(url);
  if (MEDIA_CDNS.some((cdn) => matchesSite(host, cdn)) || (pageUrl && isMediaSite(pageUrl))) return null;

  const mime = String(contentType ?? "").toLowerCase().split(";")[0]?.trim() ?? "";
  const extension = extensionOf(url);
  if (STREAM_EXTENSIONS.includes(extension) || STREAM_MIME.test(mime)) {
    const dash = extension === "mpd" || mime === "application/dash+xml";
    return { url, kind: "stream", mime, size, label: dash ? "DASH" : "HLS" };
  }
  if (SEGMENT_EXTENSIONS.includes(extension)) return null;
  if (/^(video|audio)\//.test(mime)) {
    if (size !== undefined && size < MIN_MEDIA_FILE_SIZE) return null; // aperçus, sons d'interface
    const label = (extension || mime.split("/")[1] || "vidéo").toUpperCase();
    return { url, kind: "file", mime, size, label };
  }
  return null;
}

/** Ajoute un flux à la liste d'un onglet, sans doublon, les plus récents en premier. */
export function rememberMedia(list: readonly MediaEntry[] | undefined, media: MediaEntry, limit = 25): MediaEntry[] {
  const others = (list ?? []).filter((entry) => entry.url !== media.url);
  return [media, ...others].slice(0, limit);
}

/**
 * Meilleur candidat pour "Télécharger cette vidéo" : une liste de lecture, sinon le plus gros fichier.
 * `documentId` (document du lecteur cliqué) écarte les flux des autres lecteurs.
 */
export function pickBestMedia(list: readonly MediaEntry[] | undefined, documentId?: string): MediaEntry | null {
  const all = list ?? [];
  const scoped = documentId && all.some((entry) => entry.documentId === documentId)
    ? all.filter((entry) => entry.documentId === documentId)
    : all;
  const streams = scoped.filter((entry) => entry.kind === "stream");
  const newest = streams[0];
  if (newest) {
    // Plusieurs lecteurs chargés l'un après l'autre (épisode suivant) : celui du flux le plus récent.
    const current = streams.filter((entry) => entry.documentId === newest.documentId);
    // La liste "maîtresse" (qui référence les qualités) est en général la première chargée.
    return current[current.length - 1] ?? newest;
  }
  return [...scoped].sort((a, b) => (b.size ?? 0) - (a.size ?? 0))[0] ?? null;
}

// ---------------------------------------------------------------------------------------------
// Nom des vidéos : tiré de la page (titre, saison, épisode et langue sélectionnés) plutôt que de
// l'adresse du flux, qui ne dit rien ("master.m3u8", "v.mp4"...).

// \b ne connaît pas les lettres accentuées ("épisode") : limites de mot Unicode.
const word = (body: string, flags = "iu"): RegExp => new RegExp(`(?<![\\p{L}\\p{N}])(?:${body})(?![\\p{L}\\p{N}])`, flags);

const LANGUAGES = "VOSTFR|VOSTA|VOST|VFQ|VFF|VFI|VF|VO|TRUEFRENCH|FRENCH|MULTI";
const SEASON_EPISODE = word("s0*(\\d{1,2})\\s*e0*(\\d{1,4})");
const SEASON = word("(?:saison|season)\\s*0*(\\d{1,3})");
const EPISODE = word("(?:[ée]pisode|[ée]p\\.?)\\s*0*(\\d{1,4})");
const LANGUAGE = word(`(${LANGUAGES})`);
// "VF et VOSTFR" : la page propose les deux, ce n'est pas la langue de la vidéo.
const LANGUAGE_LIST = word(`(?:${LANGUAGES})(?:\\s*(?:et|and|ou|/|&|,|\\+)\\s*(?:${LANGUAGES}))+`, "giu");
const NOISE = word(
  "en\\s+streaming|streaming|en\\s+ligne|gratuitement|gratuit|en\\s+entier|full\\s*hd|hd|1080p|720p|online|free",
  "giu",
);
const LEADING_VERB = /^(?:regarder|voir|t[ée]l[ée]charger|watch)\s+/iu;
const LEADING_KIND = /^(?:(?:la|le|les|l')\s*)?(?:s[ée]rie|film|anime|anim[ée]|documentaire)\s+/iu;
const SEPARATORS = /\s+[|\-–—·•]\s+|\s*[|•]\s*/u;
const MAX_NAME_LENGTH = 150;

/** Nom du site ("flemmix" pour flemmix.studio, "bbc" pour bbc.co.uk), pour l'ôter du titre. */
function siteStem(url: string | undefined): string {
  const labels = hostOf(url).replace(/^www\d*\./, "").split(".");
  if (labels.length < 2) return labels[0] ?? "";
  const stem = labels[labels.length - 2] ?? "";
  return stem.length <= 3 && labels.length >= 3 ? labels[labels.length - 3] ?? stem : stem;
}

function tidy(text: string): string {
  return text
    .replace(/(?:\s*-\s*){2,}/g, " - ")
    .replace(/\s{2,}/g, " ")
    .replace(/^[\s\-–—|:,.]+|[\s\-–—|:,]+$/gu, "")
    .trim();
}

const compact = (text: string): string => text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

/** Titre de page sans le nom du site ni les mots ajoutés pour les moteurs de recherche. */
export function cleanTitle(title: string | undefined | null, siteUrl: string | undefined): string {
  const stem = siteStem(siteUrl);
  const host = compact(hostOf(siteUrl).replace(/^www\d*\./, ""));
  let segments = String(title ?? "").replace(/\s+/g, " ").split(SEPARATORS);
  // Le nom du site est en fin ("... | Site") ou en début ("Site - ...") ; ailleurs, seulement s'il est seul.
  if (stem.length >= 3 && segments.length >= 2) {
    if (compact(segments.at(-1) ?? "").includes(stem)) segments.pop();
    else if (compact(segments[0] ?? "").includes(stem)) segments.shift();
  }
  segments = segments
    .filter((segment) => ![stem, host].includes(compact(segment)))
    .map((segment) =>
      tidy(segment.replace(LEADING_VERB, "").replace(LEADING_KIND, "").replace(LANGUAGE_LIST, " ").replace(NOISE, " "))
    )
    .filter(Boolean);
  return segments.join(" - ");
}

const pad = (value: number): string => String(value).padStart(2, "0");

function find(pattern: RegExp, texts: readonly (string | undefined)[], group = 1): number | undefined {
  for (const text of texts) {
    const match = pattern.exec(text ?? "");
    const value = match?.[group];
    if (value !== undefined) return Number(value);
  }
  return undefined;
}

/**
 * Nom de fichier (sans extension) d'une vidéo, d'après la description de la page. Exemple :
 * "MobLand saison 2 en streaming VF et VOSTFR | Site" avec "Episode 6" et "VF" sélectionnés donne
 * "MobLand S02E06 VF".
 */
export function videoName(page: PageDescription): string | undefined {
  const title = [page.title, page.ogTitle, page.heading]
    .map((text) => cleanTitle(text, page.url))
    .find(Boolean);
  if (!title) return undefined;

  const selected = (page.selected ?? []).filter((text) => text.length <= 60);
  // Adresse lisible : "/serie/dark/saison-1/episode-3" donne "serie dark saison 1 episode 3".
  const path = (() => {
    try {
      return decodeURIComponent(new URL(page.url ?? "").pathname).replace(/[-_/.+]+/g, " ");
    } catch {
      return "";
    }
  })();

  const season = find(SEASON_EPISODE, [title]) ?? find(SEASON, [title, ...selected, path]);
  const episode = find(SEASON_EPISODE, [title], 2) ?? find(EPISODE, [title, ...selected, path]);
  const language = (LANGUAGE.exec(title) ??
    selected.filter((text) => text.length <= 20).map((text) => LANGUAGE.exec(text)).find(Boolean))?.[1];

  const show =
    tidy(title.replace(SEASON_EPISODE, " ").replace(SEASON, " ").replace(EPISODE, " ").replace(LANGUAGE, " ")) ||
    title;
  let name = show;
  if (episode !== undefined) {
    name += season !== undefined ? ` S${pad(season)}E${pad(episode)}` : ` Épisode ${episode}`;
  } else if (season !== undefined) {
    name += ` Saison ${season}`;
  }
  if (language) name += ` ${language.toUpperCase()}`;
  return name.slice(0, MAX_NAME_LENGTH).trim();
}

const MEDIA_EXTENSIONS = [
  "mp4", "mkv", "webm", "mov", "avi", "m4v", "flv", "wmv", "mpg", "mpeg", "3gp",
  "mp3", "m4a", "aac", "ogg", "opus", "flac", "wav",
];
const MIME_EXTENSIONS: Readonly<Record<string, string>> = {
  "video/mp4": "mp4",
  "video/webm": "webm",
  "video/x-matroska": "mkv",
  "video/quicktime": "mov",
  "video/x-msvideo": "avi",
  "video/x-flv": "flv",
  "audio/mpeg": "mp3",
  "audio/mp4": "m4a",
  "audio/aac": "aac",
  "audio/ogg": "ogg",
  "audio/flac": "flac",
};

/** Nom complet d'un fichier vidéo direct : nom tiré de la page + extension de l'adresse ou du type. */
export function mediaFileName(
  name: string | undefined,
  url: string,
  mime: string | undefined | null,
): string | undefined {
  if (!name) return undefined;
  const fromUrl = extensionOf(url);
  const type = String(mime ?? "").split(";")[0]?.trim() ?? "";
  const extension = MEDIA_EXTENSIONS.includes(fromUrl) ? fromUrl : MIME_EXTENSIONS[type] ?? "mp4";
  return `${name}.${extension}`;
}

export function formatSize(bytes: number | undefined): string {
  if (!bytes) return "";
  const units = ["o", "Ko", "Mo", "Go"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  return `${unit === 0 ? value : value.toFixed(1).replace(".", ",")} ${units[unit] ?? "o"}`;
}
