// Tests des règles de l'extension : `deno test --allow-read tests/` (depuis extension/).
// Les 19 tests d'IDM-REA, portés, plus ceux des écarts de la v1 (EXT-18, EXT-19, liste partagée).

import {
  classifyMediaResponse,
  cleanTitle,
  DEFAULT_SETTINGS,
  type DownloadLike,
  extensionOf,
  feedVideoUrl,
  formatSize,
  isListedSite,
  isMagnet,
  isMediaSite,
  isVideoPage,
  type MediaEntry,
  mediaFileName,
  type PageDescription,
  parseList,
  pickBestMedia,
  rememberMedia,
  shouldCapture,
  totalSize,
  videoName,
} from "../src/rules.ts";
import { MEDIA_SITES } from "../src/sites.ts";
import { readMedia, text, trusted, webUrl } from "../src/messages.ts";

function assertEquals(actual: unknown, expected: unknown, message = ""): void {
  const a = JSON.stringify(actual);
  const e = JSON.stringify(expected);
  if (a !== e) throw new Error(`${message} attendu ${e}, obtenu ${a}`);
}

const download = (fields: Partial<DownloadLike>): DownloadLike => ({
  url: "",
  finalUrl: "",
  filename: "",
  mime: "",
  totalBytes: -1,
  referrer: "",
  ...fields,
});

const media = (url: string, kind: MediaEntry["kind"], extra: Partial<MediaEntry> = {}): MediaEntry => ({
  url,
  kind,
  mime: "",
  label: "",
  ...extra,
});

Deno.test("EXT-01 capture les types de fichiers de la liste", () => {
  assertEquals(shouldCapture(download({ url: "https://exemple.test/setup.exe" }), DEFAULT_SETTINGS), true);
  assertEquals(shouldCapture(download({ url: "https://exemple.test/a/archive.ZIP?x=1" }), DEFAULT_SETTINGS), true);
  assertEquals(
    shouldCapture(download({ url: "https://exemple.test/f", filename: "C:\\Users\\a\\Downloads\\film.mkv" }), DEFAULT_SETTINGS),
    true,
  );
});

Deno.test("EXT-02 laisse au navigateur ce qui n'est pas dans la liste", () => {
  assertEquals(shouldCapture(download({ url: "https://exemple.test/notes.txt", mime: "text/plain" }), DEFAULT_SETTINGS), false);
  assertEquals(shouldCapture(download({ url: "https://exemple.test/photo.jpg", mime: "image/jpeg" }), DEFAULT_SETTINGS), false);
});

Deno.test("EXT-03 sans extension, se fie au type annoncé", () => {
  assertEquals(
    shouldCapture(download({ url: "https://exemple.test/telecharger.php", mime: "application/octet-stream" }), DEFAULT_SETTINGS),
    false,
  );
  assertEquals(
    shouldCapture(download({ url: "https://exemple.test/telecharger?id=3", mime: "application/octet-stream" }), DEFAULT_SETTINGS),
    true,
  );
  assertEquals(
    shouldCapture(download({ url: "https://exemple.test/get?id=3", mime: "application/zip; charset=binary" }), DEFAULT_SETTINGS),
    true,
  );
  assertEquals(shouldCapture(download({ url: "https://exemple.test/page", mime: "text/html" }), DEFAULT_SETTINGS), false);
});

Deno.test("EXT-04 ignore blob:, data: et les sites exclus", () => {
  assertEquals(shouldCapture(download({ url: "blob:https://exemple.test/1234" }), DEFAULT_SETTINGS), false);
  assertEquals(shouldCapture(download({ url: "data:application/zip;base64,AAAA" }), DEFAULT_SETTINGS), false);
  const settings = { ...DEFAULT_SETTINGS, excludedSites: "banque.fr, intranet.local" };
  assertEquals(shouldCapture(download({ url: "https://www.banque.fr/releve.pdf" }), settings), false);
  assertEquals(shouldCapture(download({ url: "https://cdn.test/a.pdf", referrer: "https://intranet.local/page" }), settings), false);
});

Deno.test("EXT-05 respecte la taille minimale", () => {
  const settings = { ...DEFAULT_SETTINGS, minSizeKb: 100 };
  assertEquals(shouldCapture(download({ url: "https://exemple.test/a.zip", totalBytes: 50 * 1024 }), settings), false);
  assertEquals(shouldCapture(download({ url: "https://exemple.test/a.zip", totalBytes: 500 * 1024 }), settings), true);
  assertEquals(shouldCapture(download({ url: "https://exemple.test/a.zip", totalBytes: -1 }), settings), true);
});

Deno.test("EXT-06 lit extensions et listes", () => {
  assertEquals(extensionOf("https://exemple.test/dossier/Fichier%20final.TAR.GZ?v=2"), "gz");
  assertEquals(extensionOf("https://exemple.test/dossier/"), "");
  assertEquals(extensionOf(".bashrc"), "");
  assertEquals(extensionOf("https://exemple.test/mauvais%E9.zip"), "zip");
  assertEquals(parseList(" .zip, *.RAR;\n7z "), ["zip", "rar", "7z"]);
});

Deno.test("EXT-07 reconnaît les sites vidéo", () => {
  assertEquals(isMediaSite("https://www.youtube.com/watch?v=x"), true);
  assertEquals(isMediaSite("https://m.youtube.com/shorts/x"), true);
  assertEquals(isMediaSite("https://notyoutube.com/"), false);
});

Deno.test("EXT-08 n'analyse d'avance que les pages d'une vidéo précise", () => {
  assertEquals(isVideoPage("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3"), true);
  assertEquals(isVideoPage("https://www.youtube.com/shorts/abc_DEF-1"), true);
  assertEquals(isVideoPage("https://www.youtube.com/"), false);
  assertEquals(isVideoPage("https://www.youtube.com/feed/subscriptions"), false);
  assertEquals(isVideoPage("https://www.youtube.com/watch"), false);
  assertEquals(isVideoPage("https://vimeo.com/123456"), true);
  assertEquals(isVideoPage("https://vimeo.com/"), false);
  assertEquals(isVideoPage("pas une adresse"), false);
});

Deno.test("EXT-26 sur le fil TikTok, le bouton désigne la vidéo affichée, pas l'accueil", () => {
  const id = "7684393418373549345";
  assertEquals(feedVideoUrl("https://www.tiktok.com/", `xgwrapper-0-${id}`), `https://www.tiktok.com/@/video/${id}`);
  assertEquals(feedVideoUrl("https://www.tiktok.com/foryou?lang=fr", `xgwrapper-12-${id}`), `https://www.tiktok.com/@/video/${id}`);
  assertEquals(feedVideoUrl("https://www.tiktok.com/explore", `xgwrapper-3-${id}`), `https://www.tiktok.com/@/video/${id}`);
  // Page d'une vidéo précise : son adresse reste la bonne.
  const page = `https://www.tiktok.com/@trynnab2.0/video/${id}?is_from_webapp=1`;
  assertEquals(feedVideoUrl(page, "xgwrapper-0-7000000000000000001"), page);
  // Lecteur inconnu ou identifiant mal formé : la page telle quelle.
  assertEquals(feedVideoUrl("https://www.tiktok.com/", null), "https://www.tiktok.com/");
  assertEquals(feedVideoUrl("https://www.tiktok.com/", "xgwrapper-0-123"), "https://www.tiktok.com/");
  assertEquals(feedVideoUrl("https://www.tiktok.com/", `xgwrapper-0-${id}/../x`), "https://www.tiktok.com/");
  assertEquals(feedVideoUrl("https://www.tiktok.com/", `player-${id}`), "https://www.tiktok.com/");
  // Autres sites : jamais réécrits, même avec un lecteur du même nom.
  assertEquals(feedVideoUrl("https://tiktok.com.exemple.test/", `xgwrapper-0-${id}`), "https://tiktok.com.exemple.test/");
  assertEquals(feedVideoUrl("https://www.youtube.com/", `xgwrapper-0-${id}`), "https://www.youtube.com/");
});

Deno.test("EXT-09 reconnaît les sites d'une liste, sous-domaines compris", () => {
  assertEquals(isListedSite("https://www.exemple.com/page", "autre.fr exemple.com"), true);
  assertEquals(isListedSite("https://exemple.com.pirate.test/", "exemple.com"), false);
  assertEquals(isListedSite("https://exemple.com/", ""), false);
});

Deno.test("EXT-10 repère les flux vidéo utiles et ignore les morceaux", () => {
  assertEquals(
    classifyMediaResponse("https://cdn.test/live/master.m3u8?t=1", "application/vnd.apple.mpegurl", 900, "https://site.test/")
      ?.label,
    "HLS",
  );
  assertEquals(classifyMediaResponse("https://cdn.test/manifest.mpd", "", undefined, "https://site.test/")?.kind, "stream");
  assertEquals(classifyMediaResponse("https://cdn.test/seg-12.ts", "video/mp2t", 800000, "https://site.test/"), null);
  assertEquals(classifyMediaResponse("https://cdn.test/film.mp4", "video/mp4", 40_000_000, "https://site.test/")?.kind, "file");
  assertEquals(classifyMediaResponse("https://cdn.test/clic.mp3", "audio/mpeg", 3000, "https://site.test/"), null);
  // YouTube : la page est confiée à l'application, ses morceaux sont ignorés.
  assertEquals(
    classifyMediaResponse("https://rr1.googlevideo.com/videoplayback?x", "video/mp4", 9_000_000, "https://www.youtube.com/watch?v=x"),
    null,
  );
});

Deno.test("EXT-11 calcule la taille totale d'une réponse partielle", () => {
  assertEquals(totalSize("2", "bytes 0-1/12345"), 12345);
  assertEquals(totalSize("678", null), 678);
  assertEquals(totalSize(null, null), undefined);
});

Deno.test("EXT-12 garde les flux d'un onglet sans doublon et choisit le meilleur", () => {
  let list: MediaEntry[] = [];
  list = rememberMedia(list, media("https://a/1.mp4", "file", { size: 10 }));
  list = rememberMedia(list, media("https://a/2.mp4", "file", { size: 30 }));
  list = rememberMedia(list, media("https://a/1.mp4", "file", { size: 10 }));
  assertEquals(list.map((m) => m.url), ["https://a/1.mp4", "https://a/2.mp4"]);
  assertEquals(pickBestMedia(list)?.url, "https://a/2.mp4");
  list = rememberMedia(list, media("https://a/master.m3u8", "stream"));
  assertEquals(pickBestMedia(list)?.url, "https://a/master.m3u8");
});

Deno.test("EXT-13 choisit les flux du lecteur cliqué, puis ceux du dernier lecteur chargé", () => {
  let list: MediaEntry[] = [];
  list = rememberMedia(list, media("https://a/ep5/master.m3u8", "stream", { documentId: "D5" }));
  list = rememberMedia(list, media("https://a/ep5/720.m3u8", "stream", { documentId: "D5" }));
  list = rememberMedia(list, media("https://a/ep6/master.m3u8", "stream", { documentId: "D6" }));
  list = rememberMedia(list, media("https://a/ep6/720.m3u8", "stream", { documentId: "D6" }));
  assertEquals(pickBestMedia(list)?.url, "https://a/ep6/master.m3u8");
  assertEquals(pickBestMedia(list, "D5")?.url, "https://a/ep5/master.m3u8");
  assertEquals(pickBestMedia(list, "AUTRE")?.url, "https://a/ep6/master.m3u8");
});

Deno.test("EXT-14 nettoie le titre de la page", () => {
  assertEquals(cleanTitle("MobLand saison 2 en streaming VF et VOSTFR | Flemmix", "https://flemmix.studio/x.html"), "MobLand saison 2");
  assertEquals(cleanTitle("Flemmix - Regarder la série Dark en streaming gratuit", "https://www.flemmix.studio/"), "Dark");
  assertEquals(cleanTitle("Tour de France | France.tv", "https://www.france.tv/sport"), "Tour de France");
  assertEquals(cleanTitle("Le Tour de France", "https://www.france.tv/sport"), "Le Tour de France");
  assertEquals(cleanTitle("Comment réparer un vélo - Blog de Paul", "https://blogdepaul.fr/velo"), "Comment réparer un vélo");
  assertEquals(cleanTitle("Spider-Man : New Generation", "https://site.test/"), "Spider-Man : New Generation");
});

Deno.test("EXT-15 nomme une vidéo d'après la page, l'épisode et la langue sélectionnés", () => {
  const page = (fields: PageDescription): PageDescription => ({
    url: "https://flemmix.studio/serie-en-streaming/37007-mobland-saison-2.html",
    selected: [],
    ...fields,
  });
  assertEquals(
    videoName(page({ title: "MobLand saison 2 en streaming VF et VOSTFR | Flemmix", selected: ["Séries", "Episode 6", "VF", "Lecteur 1"] })),
    "MobLand S02E06 VF",
  );
  assertEquals(videoName(page({ title: "MobLand | Flemmix" })), "MobLand Saison 2");
  assertEquals(
    videoName({ url: "https://sitex.com/the-bear", title: "Regarder The Bear - Saison 3 - Épisode 4 en streaming - SiteX" }),
    "The Bear S03E04",
  );
  assertEquals(videoName({ url: "https://site.test/v/1", title: "The Office S05E14 VOSTFR" }), "The Office S05E14 VOSTFR");
  assertEquals(videoName({ url: "https://site.test/serie/dark/saison-1/episode-3", title: "Dark | Site" }), "Dark S01E03");
  assertEquals(
    videoName({ url: "https://blogdepaul.fr/velo", title: "Comment réparer un vélo - Blog de Paul" }),
    "Comment réparer un vélo",
  );
  assertEquals(videoName({ url: "https://site.test/", title: "", heading: "" }), undefined);
});

Deno.test("EXT-16 ajoute l'extension d'un fichier vidéo direct", () => {
  assertEquals(mediaFileName("MobLand S02E06 VF", "https://cdn.test/v.mp4?t=1", "video/mp4"), "MobLand S02E06 VF.mp4");
  assertEquals(mediaFileName("Clip", "https://cdn.test/stream?id=4", "video/webm"), "Clip.webm");
  assertEquals(mediaFileName("Clip", "https://cdn.test/get.php", ""), "Clip.mp4");
  assertEquals(mediaFileName(undefined, "https://cdn.test/v.mp4", "video/mp4"), undefined);
});

Deno.test("EXT-17 formate les tailles", () => {
  assertEquals(formatSize(0), "");
  assertEquals(formatSize(512), "512 o");
  assertEquals(formatSize(45 * 1024 * 1024 + 300 * 1024), "45,3 Mo");
});

Deno.test("EXT-18 reconnaît les liens magnet, qui restent au navigateur (ADR-0009)", () => {
  assertEquals(isMagnet("magnet:?xt=urn:btih:0941DC004F9592B22EF5FA88A1FC56911D59909C&dn=Debian"), true);
  assertEquals(isMagnet("  MAGNET:?dn=Debian&xt=urn:btih:0941dc004f9592b22ef5fa88a1fc56911d59909c"), true);
  assertEquals(isMagnet("magnet:?xt=urn:btmh:1220abcdef"), true);
  assertEquals(isMagnet("magnet:?dn=sans-empreinte"), false);
  assertEquals(isMagnet("https://exemple.test/magnet:?xt=urn:btih:00"), false);
  assertEquals(isMagnet(undefined), false);
  // Jamais capturé comme un téléchargement.
  assertEquals(shouldCapture(download({ url: "magnet:?xt=urn:btih:0941dc00" }), DEFAULT_SETTINGS), false);
});

Deno.test("EXT-19 les fichiers .torrent restent au navigateur en v1 (ADR-0009)", () => {
  assertEquals(shouldCapture(download({ url: "https://exemple.test/debian.torrent" }), DEFAULT_SETTINGS), false);
  assertEquals(
    shouldCapture(download({ url: "https://exemple.test/get?id=4", mime: "application/x-bittorrent" }), DEFAULT_SETTINGS),
    false,
  );
});

Deno.test("la liste des sites vidéo est celle de l'application (T3.6)", async () => {
  const shared = new URL("../../crates/tresse-service/data/sites-video.json", import.meta.url);
  const json = JSON.parse(await Deno.readTextFile(shared)) as { sites: string[] };
  assertEquals([...MEDIA_SITES], json.sites, "sites.ts périmé : npm run build");
});

Deno.test("NEW-13 le service worker n'écoute que sa propre extension, depuis un onglet http(s)", () => {
  const id = "aaimkiidhabefibammcagilkccnncpbb";
  assertEquals(trusted({ id, tab: { id: 3 }, url: "https://exemple.org/page" }, id), true);
  assertEquals(trusted({ id, url: `chrome-extension://${id}/popup.html` }, id), true);
  // Page de l'extension ouverte dans un onglet (options, fenêtre ouverte à part).
  assertEquals(trusted({ id, tab: { id: 4 }, url: `chrome-extension://${id}/options.html` }, id), true);
  // Expéditeur sans onglet ni page de l'extension.
  assertEquals(trusted({ id, url: "https://exemple.org/" }, id), false);
  // Autre extension, page interne du navigateur, fichier local, expéditeur sans identité.
  assertEquals(trusted({ id: "autreextension", tab: { id: 3 }, url: "https://exemple.org/" }, id), false);
  assertEquals(trusted({ id, tab: { id: 3 }, url: "chrome://settings/" }, id), false);
  assertEquals(trusted({ id, tab: { id: 3 }, url: "file:///etc/passwd" }, id), false);
  assertEquals(trusted({ id, url: "chrome-extension://autreextension/page.html" }, id), false);
  assertEquals(trusted({ tab: { id: 3 }, url: "https://exemple.org/" }, id), false);
  assertEquals(trusted({ id: "", url: "chrome-extension:///" }, ""), false);
});

Deno.test("NEW-13 sous Firefox et LibreWolf, les pages de l'extension ont leur propre origine", () => {
  const id = "tresse@app.tresse";
  const base = "moz-extension://4f3b2c1d-0000-4000-8000-123456789abc/";
  assertEquals(trusted({ id, url: `${base}popup.html` }, id, base), true);
  assertEquals(trusted({ id, tab: { id: 3 }, url: "https://exemple.org/page" }, id, base), true);
  assertEquals(trusted({ id, url: "moz-extension://autre-uuid/popup.html" }, id, base), false);
  // Base vide ou mal formée : aucune page n'est reconnue.
  assertEquals(trusted({ id, url: "moz-extension://x/popup.html" }, id, ""), false);
  assertEquals(trusted({ id, url: "https://exemple.org/" }, id, "https://"), false);
});

Deno.test("NEW-13 les champs reçus sont typés et bornés", () => {
  assertEquals(webUrl("javascript:alert(1)"), undefined);
  assertEquals(webUrl("https://a.org/" + "x".repeat(40_000)), undefined);
  assertEquals(text(42), undefined);
  assertEquals(readMedia({ url: "data:video/mp4;base64,AA", kind: "file" }), undefined);
  assertEquals(readMedia({ url: "https://a.org/v.mp4", kind: "exe" }), undefined);
  assertEquals(readMedia({ url: "https://a.org/v.mp4", kind: "file", size: -5, label: "MP4" })?.size, undefined);
  assertEquals(readMedia({ url: "https://a.org/v.mp4", kind: "file", pageUrl: "chrome://x" })?.pageUrl, undefined);
});

Deno.test("NEW-21 les liens magnet et les fichiers .torrent restent au navigateur", () => {
  for (const url of ["magnet:?xt=urn:btih:0941dc00", "https://exemple.test/debian.torrent"]) {
    assertEquals(shouldCapture(download({ url }), DEFAULT_SETTINGS), false, url);
  }
  assertEquals(parseList(DEFAULT_SETTINGS.extensions).includes("torrent"), false);
});
