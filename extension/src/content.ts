// Script de page : bouton "Télécharger cette vidéo" sur les lecteurs, Alt + clic, collecte des liens
// et description de la page. Script classique (pas de module) : aucune importation. Portage typé de
// `content.js` d'IDM-REA ; écarts : DOM construit sans innerHTML, liens magnet laissés au
// navigateur (NEW-21), couleurs et angles de l'identité de Tresse.

(() => {
  const marker = globalThis as typeof globalThis & { __tresseContent?: boolean };
  if (marker.__tresseContent) return;
  marker.__tresseContent = true;

  const MIN_WIDTH = 240;
  const MIN_HEIGHT = 135;
  const HIDE_DELAY_MS = 2500;
  const PREPARE_INTERVAL_MS = 4000;

  interface Entry {
    url: string;
    kind: "stream" | "file";
    mime: string;
    size?: number;
    label: string;
  }

  interface Reply {
    ok?: boolean;
    name?: string;
  }

  // Site affiché dans l'onglet : pour un lecteur dans une iframe, c'est la page qui l'intègre.
  const siteHost = ((): string => {
    try {
      const ancestors = location.ancestorOrigins;
      const top = ancestors && ancestors.length > 0 ? ancestors[ancestors.length - 1] : undefined;
      return new URL(top ?? location.href).hostname.toLowerCase();
    } catch {
      return location.hostname.toLowerCase();
    }
  })();

  function isHiddenSite(list: unknown): boolean {
    return String(list ?? "")
      .toLowerCase()
      .split(/[\s,;]+/)
      .filter(Boolean)
      .some((site) => siteHost === site || siteHost.endsWith("." + site));
  }

  let videoButtonEnabled = true;
  const readButtonSettings = (): void => {
    void chrome.storage.sync.get({ videoButton: true, buttonHiddenSites: "" }).then((settings) => {
      videoButtonEnabled = settings["videoButton"] === true && !isHiddenSite(settings["buttonHiddenSites"]);
      if (!videoButtonEnabled) hide();
    });
  };
  readButtonSettings();
  chrome.storage.onChanged.addListener((changes) => {
    if (changes["videoButton"] || changes["buttonHiddenSites"]) readButtonSettings();
  });

  // -------------------------------------------------------------------------------------------
  // Alt + clic sur un lien : le navigateur télécharge lui-même (EXT-25).

  document.addEventListener(
    "click",
    (event) => {
      if (event.altKey && event.target instanceof Element && event.target.closest("a[href]")) {
        chrome.runtime.sendMessage({ type: "bypass" }).catch(() => {});
      }
    },
    true,
  );

  // -------------------------------------------------------------------------------------------
  // Liens de la page ("Télécharger tous les liens" / "les liens sélectionnés") et description

  chrome.runtime.onMessage.addListener((message: unknown, sender, sendResponse) => {
    // Seule l'extension parle à ce script.
    if (sender.id !== chrome.runtime.id || typeof message !== "object" || message === null) return false;
    const request = message as { type?: unknown; selectionOnly?: unknown };
    if (request.type === "collect-links") sendResponse(collectLinks(request.selectionOnly === true));
    else if (request.type === "describe-page") sendResponse(describePage());
    return false;
  });

  function collectLinks(selectionOnly: boolean): { url: string; text?: string }[] {
    const selection = selectionOnly ? getSelection() : null;
    const seen = new Set<string>();
    const links: { url: string; text?: string }[] = [];
    for (const anchor of document.querySelectorAll<HTMLAnchorElement>("a[href]")) {
      if (selection && !selection.containsNode(anchor, true)) continue;
      const url = anchor.href;
      if (!/^https?:\/\//i.test(url) || seen.has(url)) continue;
      seen.add(url);
      const text = (anchor.textContent ?? "").replace(/\s+/g, " ").trim().slice(0, 200);
      links.push(text ? { url, text } : { url });
      if (links.length >= 5000) break;
    }
    return links;
  }

  // Éléments marqués comme choisis : épisode en cours, langue, saison, lecteur...
  const SELECTED =
    ".active, .selected, .current, .is-active, .is-selected, .on, [aria-selected='true'], " +
    "[aria-current]:not([aria-current='false']), [aria-pressed='true'], select option:checked";
  const EPISODE_LIST = "[class*='episod' i], [id*='episod' i], select[name*='ep' i], select[id*='ep' i]";

  const textOf = (element: Element | null): string => (element?.textContent ?? "").replace(/\s+/g, " ").trim();

  function describePage(): Record<string, unknown> {
    const selected: string[] = [];
    for (const element of document.querySelectorAll(SELECTED)) {
      let text = textOf(element);
      if (!text || text.length > 60) continue;
      // Bouton d'épisode réduit à son numéro ("6") dans une liste d'épisodes.
      if (/^\d{1,4}$/.test(text) && element.closest(EPISODE_LIST)) text = `Épisode ${text}`;
      selected.push(text);
      if (selected.length >= 40) break;
    }
    return {
      url: location.href,
      title: document.title,
      ogTitle: document.querySelector<HTMLMetaElement>("meta[property='og:title']")?.content,
      heading: textOf(document.querySelector("h1")),
      selected,
    };
  }

  // -------------------------------------------------------------------------------------------
  // Bouton "Télécharger cette vidéo"

  interface Parts {
    main: HTMLButtonElement;
    more: HTMLButtonElement;
    close: HTMLButtonElement;
    menu: HTMLDivElement;
  }

  const STYLE = `
    .bar { display: flex; border-radius: 999px; overflow: hidden; box-shadow: 0 4px 14px rgba(34, 40, 49, .4); }
    button { all: unset; cursor: pointer; color: #EEEEEE; background: #222831; padding: 7px 12px; white-space: nowrap; }
    button:hover { background: #393E46; }
    button:focus-visible { outline: 2px solid #FFD369; outline-offset: -2px; }
    .main { font-weight: 600; }
    .more, .close { border-left: 1px solid rgba(238, 238, 238, .25); padding: 7px 10px; }
    .menu { margin-top: 6px; min-width: 280px; max-width: 420px; background: #FFFFFF; color: #222831;
            border-radius: 12px; box-shadow: 0 8px 24px rgba(34, 40, 49, .35); padding: 6px; }
    .menu[hidden] { display: none; }
    .item { display: block; width: 100%; box-sizing: border-box; color: #222831; background: transparent;
            border-radius: 8px; padding: 8px 10px; overflow: hidden; text-overflow: ellipsis; }
    .item:hover { background: #E2E4E8; }
    .hint { padding: 8px 10px; color: #5D636C; }
    .name { padding: 6px 10px 8px; font-weight: 600; border-bottom: 1px solid #DADDE1; margin-bottom: 4px;
            overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .separator { border-top: 1px solid #DADDE1; margin: 4px 0; }
    .quiet { color: #5D636C; }
    .tag { display: inline-block; min-width: 42px; font-weight: 600; color: #7A5A00; }
    .done { background: #1A7F4B; }
    .failed { background: #C2183F; }`;

  let host: HTMLElement | null = null;
  let parts: Parts | null = null;
  let currentVideo: HTMLVideoElement | null = null;
  let hideTimer = 0;
  let pointer = { x: -1, y: -1 };
  // Vidéos dont l'utilisateur a fermé le bouton : il ne revient plus sur elles.
  const dismissed = new WeakSet<HTMLVideoElement>();
  // Nom de chaque vidéo, trouvé dès l'apparition du bouton.
  const names = new WeakMap<HTMLVideoElement, string>();
  let lastPrepare: { video: HTMLVideoElement | null; time: number } = { video: null, time: 0 };

  function button(className: string, label: string, title: string): HTMLButtonElement {
    const element = document.createElement("button");
    element.className = className;
    element.textContent = label;
    element.title = title;
    return element;
  }

  function createButton(): Parts {
    const element = document.createElement("tresse-video-button");
    // Police fixée ici : "all: initial" remettrait sinon celle par défaut (à empattements).
    element.style.cssText =
      "all: initial; position: fixed; z-index: 2147483647; top: 0; left: 0; display: none; " +
      'font: 13px/1.2 "Bricolage Grotesque", "Segoe UI", system-ui, sans-serif;';
    // Shadow DOM fermé : les styles du site ne peuvent ni casser le bouton ni le lire.
    const shadow = element.attachShadow({ mode: "closed" });
    const style = document.createElement("style");
    style.textContent = STYLE;
    const bar = document.createElement("div");
    bar.className = "bar";
    const built: Parts = {
      main: button("main", "Télécharger cette vidéo", "Envoyer à Tresse"),
      more: button("more", "▾", "Flux repérés sur la page"),
      close: button("close", "✕", "Masquer le bouton sur cette vidéo"),
      menu: document.createElement("div"),
    };
    built.menu.className = "menu";
    built.menu.hidden = true;
    bar.append(built.main, built.more, built.close);
    shadow.append(style, bar, built.menu);

    built.close.addEventListener("click", (event) => {
      event.stopPropagation();
      if (currentVideo) dismissed.add(currentVideo);
      built.menu.hidden = true;
      hide();
    });
    built.main.addEventListener("click", (event) => {
      event.stopPropagation();
      const video = currentVideo;
      // Lecteur encore vide : beaucoup ne demandent leur flux qu'à la lecture. L'extension le guette
      // (30 s au plus) et l'envoie dès qu'il passe, comme IDM capte le flux pendant la lecture.
      const waitForStream = video !== null && video.readyState === 0;
      if (waitForStream) void video.play().catch(() => {});
      const source = video?.currentSrc ?? "";
      void send(
        {
          type: "video",
          pageUrl: location.href,
          playerId: playerIdOf(video),
          referrer: document.referrer,
          pageTitle: document.title,
          sourceUrl: source.startsWith("blob:") ? null : source,
          waitForStream,
        },
        waitForStream ? "Lancez la lecture : Tresse attend le flux..." : undefined,
      );
    });
    built.more.addEventListener("click", (event) => {
      event.stopPropagation();
      if (!built.menu.hidden) {
        built.menu.hidden = true;
        return;
      }
      void fillMenu(built).then(() => {
        built.menu.hidden = false;
      });
    });
    element.addEventListener("mouseenter", () => clearTimeout(hideTimer));
    element.addEventListener("mouseleave", scheduleHide);
    document.documentElement.appendChild(element);
    host = element;
    return built;
  }

  function displayName(url: string): string {
    try {
      return decodeURIComponent(new URL(url).pathname.split("/").pop() || url);
    } catch {
      return url;
    }
  }

  async function fillMenu(built: Parts): Promise<void> {
    const media = ((await chrome.runtime.sendMessage({ type: "list-media" }).catch(() => [])) ?? []) as Entry[];
    built.menu.replaceChildren();
    const name = currentVideo ? names.get(currentVideo) : undefined;
    if (name) {
      const title = document.createElement("div");
      title.className = "name";
      title.textContent = name;
      title.title = `Nom du fichier : ${name}`;
      built.menu.append(title);
    }
    if (media.length === 0) {
      const hint = document.createElement("div");
      hint.className = "hint";
      hint.textContent = "Aucun flux repéré : utilisez \"Télécharger cette vidéo\", Tresse analysera la page.";
      built.menu.append(hint);
    }
    for (const entry of media) {
      const item = document.createElement("button");
      item.className = "item";
      const tag = document.createElement("span");
      tag.className = "tag";
      tag.textContent = entry.label;
      item.append(tag, ` ${displayName(entry.url)}${entry.size ? "  ·  " + formatSize(entry.size) : ""}`);
      item.title = entry.url;
      item.addEventListener("click", (event) => {
        event.stopPropagation();
        built.menu.hidden = true;
        void send({ type: "download-media", media: entry, pageUrl: location.href, pageTitle: document.title });
      });
      built.menu.append(item);
    }
    const separator = document.createElement("div");
    separator.className = "separator";
    const hideSite = document.createElement("button");
    hideSite.className = "item quiet";
    hideSite.textContent = `Ne plus afficher ce bouton sur ${siteHost}`;
    hideSite.addEventListener("click", (event) => {
      event.stopPropagation();
      built.menu.hidden = true;
      hide();
      void chrome.storage.sync.get({ buttonHiddenSites: "" }).then((settings) =>
        chrome.storage.sync.set({ buttonHiddenSites: `${String(settings["buttonHiddenSites"] ?? "")} ${siteHost}`.trim() })
      );
    });
    built.menu.append(separator, hideSite);
  }

  /**
   * Dès que le bouton apparaît sur une vidéo, l'application l'analyse en arrière-plan (titre,
   * qualités) ; le nom trouvé s'affiche au survol du bouton.
   */
  async function prepare(video: HTMLVideoElement): Promise<void> {
    const now = Date.now();
    if (lastPrepare.video === video && now - lastPrepare.time < PREPARE_INTERVAL_MS) return;
    lastPrepare = { video, time: now };
    const source = video.currentSrc ?? "";
    const reply = (await chrome.runtime
      .sendMessage({
        type: "prepare-video",
        pageUrl: location.href,
        playerId: playerIdOf(video),
        referrer: document.referrer,
        pageTitle: document.title,
        sourceUrl: source.startsWith("blob:") ? null : source,
      })
      .catch(() => null)) as Reply | null;
    if (!reply?.name) return;
    names.set(video, reply.name);
    if (currentVideo === video) showName(reply.name);
  }

  /** Identifiant du lecteur qui contient la vidéo (TikTok : `xgwrapper-<rang>-<numéro>`, EXT-26). */
  function playerIdOf(video: HTMLVideoElement | null): string | null {
    return video?.closest("[id^='xgwrapper-']")?.id.slice(0, 64) ?? null;
  }

  function showName(name: string | undefined): void {
    if (parts) parts.main.title = name ? `Télécharger "${name}" avec Tresse` : "Envoyer à Tresse";
  }

  async function send(message: Record<string, unknown>, waiting?: string): Promise<void> {
    const label = parts?.main.textContent ?? "";
    if (waiting && parts) parts.main.textContent = waiting;
    const reply = (await chrome.runtime.sendMessage(message).catch(() => null)) as Reply | null;
    if (waiting && parts) parts.main.textContent = label;
    flash(reply?.ok ? "done" : "failed", reply?.ok ? "Envoyé à Tresse" : "Tresse injoignable");
  }

  function flash(className: string, text: string): void {
    if (!parts) return;
    const main = parts.main;
    const label = main.textContent;
    main.classList.add(className);
    main.textContent = text;
    setTimeout(() => {
      main.classList.remove(className);
      main.textContent = label;
    }, 1800);
  }

  function formatSize(bytes: number): string {
    const units = ["o", "Ko", "Mo", "Go"];
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
      value /= 1024;
      unit++;
    }
    return `${unit === 0 ? value : value.toFixed(1).replace(".", ",")} ${units[unit] ?? "o"}`;
  }

  function isLargeEnough(rect: DOMRect): boolean {
    return rect.width >= MIN_WIDTH && rect.height >= MIN_HEIGHT && rect.bottom > 0 && rect.top < innerHeight;
  }

  function showFor(video: HTMLVideoElement): void {
    if (!videoButtonEnabled || dismissed.has(video)) return;
    if (!isLargeEnough(video.getBoundingClientRect())) return;
    const built = parts ?? (parts = createButton());
    if (!host) return;
    // En plein écran, seul l'élément affiché en plein écran est visible : le bouton doit y être.
    const container = document.fullscreenElement ?? document.documentElement;
    if (host.parentNode !== container) container.appendChild(host);
    if (currentVideo !== video) {
      built.menu.hidden = true;
      showName(names.get(video));
    }
    currentVideo = video;
    host.style.display = "block";
    position();
    scheduleHide();
    void prepare(video);
  }

  function position(): void {
    if (!host || !currentVideo || host.style.display === "none") return;
    const rect = currentVideo.getBoundingClientRect();
    const width = host.getBoundingClientRect().width;
    host.style.top = `${Math.max(rect.top + 10, 6)}px`;
    host.style.left = `${Math.max(rect.right - width - 10, rect.left + 6)}px`;
  }

  function scheduleHide(): void {
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      if (pointerOverVideo(currentVideo) || (parts && !parts.menu.hidden)) {
        scheduleHide();
        return;
      }
      hide();
    }, HIDE_DELAY_MS);
  }

  function hide(): void {
    if (host) host.style.display = "none";
  }

  function pointerOverVideo(video: HTMLVideoElement | null): boolean {
    if (!video) return false;
    const rect = video.getBoundingClientRect();
    return pointer.x >= rect.left && pointer.x <= rect.right && pointer.y >= rect.top && pointer.y <= rect.bottom;
  }

  /**
   * Racine fantôme d'un élément, ouverte ou fermée : beaucoup de lecteurs (composants web) y
   * cachent leur `<video>`. Firefox : `openOrClosedShadowRoot` ; Chromium : `chrome.dom`.
   */
  function shadowOf(element: Element): ShadowRoot | null {
    const firefox = (element as Element & { openOrClosedShadowRoot?: ShadowRoot | null }).openOrClosedShadowRoot;
    if (firefox !== undefined) return firefox;
    const dom = (chrome as unknown as { dom?: { openOrClosedShadowRoot?: (element: HTMLElement) => ShadowRoot | null } })
      .dom;
    try {
      return (element instanceof HTMLElement ? dom?.openOrClosedShadowRoot?.(element) : null) ?? element.shadowRoot;
    } catch {
      return element.shadowRoot;
    }
  }

  /** Vidéo sous le point : même recouverte par les commandes du lecteur, ou dans une racine fantôme. */
  function videoAt(x: number, y: number, scope: Document | ShadowRoot = document, depth = 0): HTMLVideoElement | null {
    for (const element of scope.elementsFromPoint(x, y)) {
      if (element instanceof HTMLVideoElement) return element;
      const root = depth < 4 ? shadowOf(element) : null;
      if (root && root !== scope) {
        const inner = videoAt(x, y, root, depth + 1);
        if (inner) return inner;
      }
    }
    return null;
  }

  // La vidéo est souvent recouverte par les commandes du lecteur : on teste la position du pointeur
  // par rapport aux vidéos plutôt que l'élément survolé.
  let lastCheck = 0;
  document.addEventListener(
    "mousemove",
    (event) => {
      pointer = { x: event.clientX, y: event.clientY };
      const now = performance.now();
      if (now - lastCheck < 150) return;
      lastCheck = now;
      const under = videoAt(event.clientX, event.clientY);
      if (under) {
        showFor(under);
        return;
      }
      // Vidéo qui ne reçoit pas le pointeur (`pointer-events: none`) : position seulement.
      for (const video of document.querySelectorAll("video")) {
        if (pointerOverVideo(video)) {
          showFor(video);
          return;
        }
      }
    },
    { capture: true, passive: true },
  );
  document.addEventListener("play", (event) => {
    if (event.target instanceof HTMLVideoElement) showFor(event.target);
  }, true);
  addEventListener("scroll", position, { capture: true, passive: true });
  addEventListener("resize", position, { passive: true });
  document.addEventListener("fullscreenchange", () => {
    if (currentVideo) showFor(currentVideo);
  });

  // Analyse anticipée dès qu'une page s'ouvre (ou change d'adresse sans se recharger, comme
  // YouTube) : l'extension ne la transmet que pour une page vidéo d'un site connu (NEW-09), et les
  // qualités sont prêtes avant le clic. Page principale seulement.
  if (window === window.top) {
    let lastPage = "";
    setInterval(() => {
      if (location.href === lastPage || !videoButtonEnabled) return;
      lastPage = location.href;
      void chrome.runtime
        .sendMessage({
          type: "prepare-video",
          pageUrl: location.href,
          referrer: document.referrer,
          pageTitle: document.title,
          sourceUrl: null,
        })
        .catch(() => null);
    }, 1000);
  }
})();
