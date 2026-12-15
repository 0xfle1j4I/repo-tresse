// Prévisualisation dans un navigateur (développement seulement, jamais dans la version livrée) :
// imite le backend de simulation pour regarder et tester l'interface sans Tauri.
import type {
  AddMediaRequest,
  AddRequest,
  ApiError,
  BackendEvent,
  Category,
  ClassifyResult,
  DownloadSnapshot,
  MediaInfo,
  QualityChoice,
  SegmentSnapshot,
  Settings,
  ToolsStatus,
  WindowPayload,
} from '#lib/types.ts';
import type { Transport } from './transport';
import { version } from '../../../package.json';

const MIB = 1024 * 1024;
const listeners: ((event: BackendEvent) => void)[] = [];
const items = new Map<string, DownloadSnapshot>();
/** Départ programmé (aperçu : gardé, jamais déclenché). */
let scheduledAt: string | undefined;
let counter = 0;

let settings: Settings = {
  maxConcurrentDownloads: 3,
  connectionsPerDownload: 8,
  defaultSaveDirectory: '/home/exemple/Téléchargements/Tresse',
  sortByCategory: true,
  mediaQuality: 'best',
  mediaCompatibility: 'compatible',
  mediaSubtitles: 'none',
  playlistSubfolder: true,
  monitorClipboard: true,
  autoRetry: true,
  maxRetries: 20,
  startBeforeConfirmation: true,
  showProgressWindow: true,
  showCompletedWindow: true,
  showFailureWindow: true,
  startWithSystem: false,
  recordOriginUrl: false,
  checkUpdates: true,
  testVersions: false,
  theme: 'system',
};

let tools: ToolsStatus = {
  components: [
    { name: 'yt-dlp', state: 'missing' },
    { name: 'Deno', state: 'missing' },
    { name: 'ffmpeg', state: 'missing' },
  ],
};

function emit(event: BackendEvent): void {
  for (const listener of listeners) listener(event);
}

function minutesAgo(minutes: number): string {
  return new Date(Date.now() - minutes * 60_000).toISOString().replace(/\.\d+Z$/, 'Z');
}

function segments(total: number, percents: number[]): SegmentSnapshot[] {
  const size = Math.floor(total / percents.length);
  return percents.map((percent, index) => {
    const start = index * size;
    const end = index === percents.length - 1 ? total - 1 : start + size - 1;
    return { start, end, downloaded: Math.floor(((end - start + 1) * percent) / 100), connection: index + 1 };
  });
}

function sum(list: SegmentSnapshot[]): number {
  return list.reduce((acc, s) => acc + s.downloaded, 0);
}

function make(name: string, over: Partial<DownloadSnapshot> & { totalBytes: number }): DownloadSnapshot {
  counter += 1;
  const category = over.category ?? 'archives';
  const folders: Record<string, string> = {
    videos: 'Vidéos', music: 'Musique', documents: 'Documents', archives: 'Archives',
    programs: 'Programmes', images: 'Images', other: 'Autres',
  };
  return {
    id: `00000000-0000-4000-8000-${String(counter).padStart(12, '0')}`,
    displayName: name,
    sourceHost: 'exemple.org',
    unencrypted: false,
    localNetwork: false,
    kind: 'file',
    category,
    status: 'completed',
    saveDir: `${settings.defaultSaveDirectory}/${folders[category] ?? 'Autres'}`,
    fileName: name,
    downloadedBytes: over.totalBytes,
    resumable: true,
    createdAt: minutesAgo(counter * 7),
    ...over,
  };
}

function seed(): void {
  const iso = segments(3994 * MIB, [100, 92, 100, 55, 81, 63, 48, 71]);
  const blender = segments(412 * MIB, [62, 40, 51, 33, 48, 29, 57, 44]);
  const album = segments(1229 * MIB, [90, 70, 80, 60, 75, 50, 66, 58]);
  const capture = segments(754 * MIB, [12, 9, 11, 8]);
  const list: DownloadSnapshot[] = [
    make('debian-13-amd64-DVD-1.iso', { totalBytes: 3994 * MIB, status: 'downloading', segments: iso, downloadedBytes: sum(iso), speedBytesPerSecond: 48 * MIB, etaSeconds: 25, sourceHost: 'cdimage.debian.org' }),
    make('Conférence Rust 2026, épisode 6 (VF)', { totalBytes: 812 * MIB, kind: 'media', category: 'videos', status: 'downloading', downloadedBytes: 520 * MIB, speedBytesPerSecond: 4 * MIB, etaSeconds: 70, statusDetail: 'Audio (2/2)', sourceHost: 'www.youtube.com' }),
    make('blender-5.0-linux-x64.tar.xz', { totalBytes: 412 * MIB, status: 'paused', segments: blender, downloadedBytes: sum(blender) }),
    make('album-live-2025.zip', { totalBytes: 1229 * MIB, status: 'retrying', segments: album, downloadedBytes: sum(album), retryAt: new Date(Date.now() + 20_000).toISOString(), failure: { kind: 'busy', message: 'Le serveur est saturé (erreur 503). Nouvelle tentative prévue.', attempts: 2, keptBytes: sum(album) } }),
    make('jeu-de-donnees.csv.gz', { totalBytes: 96 * MIB, status: 'failed', downloadedBytes: 18 * MIB, failure: { kind: 'forbidden', message: 'Le serveur renvoie maintenant une page web au lieu du fichier : le lien a sans doute expiré.', attempts: 3, keptBytes: 18 * MIB } }),
    make('rapport-annuel-2026.pdf', { totalBytes: 2 * MIB, category: 'documents' }),
    make('podcast-episode-142.mp3', { totalBytes: 64 * MIB, category: 'music' }),
    make('installateur-outil.msi', { totalBytes: 48 * MIB, category: 'programs' }),
    make('photo-groupe.jpg', { totalBytes: 6 * MIB, category: 'images' }),
    make('tutoriel-svelte.mp4', { totalBytes: 540 * MIB, category: 'videos' }),
    // Capture en attente de confirmation (fenêtre capture/00000000-0000-4000-8000-000000000011).
    make('debian-13-amd64-netinst.iso', { totalBytes: 754 * MIB, status: 'pendingConfirmation', segments: capture, downloadedBytes: sum(capture), speedBytesPerSecond: 31 * MIB, sourceHost: 'cdimage.debian.org' }),
    // Capture d'une adresse déjà dans la liste (NEW-27 : fenêtre capture/00000000-0000-4000-8000-000000000012).
    make('blender-5.0-linux-x64.tar.xz', { totalBytes: 412 * MIB, status: 'pendingConfirmation', downloadedBytes: 0 }),
  ];
  for (const d of list) items.set(d.id, d);
}

let ticker: ReturnType<typeof setInterval> | null = null;

function tick(): void {
  const ticks = [];
  for (const d of items.values()) {
    if (d.status !== 'downloading' && d.status !== 'pendingConfirmation') continue;
    const total = d.totalBytes ?? 0;
    if (d.segments) {
      d.segments = d.segments.map((s) => {
        const len = s.end - s.start + 1;
        return { ...s, downloaded: Math.min(len, s.downloaded + Math.floor(len * 0.004 * (1 + (s.connection % 3)))) };
      });
      d.downloadedBytes = sum(d.segments);
    } else {
      d.downloadedBytes = Math.min(total, d.downloadedBytes + Math.floor(total * 0.002));
    }
    const remaining = Math.max(0, total - d.downloadedBytes);
    const speed = d.speedBytesPerSecond ?? 8 * MIB;
    d.etaSeconds = Math.round(remaining / speed);
    if (remaining === 0 && d.status === 'downloading') {
      d.status = 'completed';
      delete d.speedBytesPerSecond;
      delete d.etaSeconds;
      d.completedAt = new Date().toISOString();
      emit({ type: 'downloadChanged', download: { ...d } });
      emit({ type: 'downloadFinished', id: d.id });
      continue;
    }
    ticks.push({ id: d.id, downloadedBytes: d.downloadedBytes, speedBytesPerSecond: speed, ...(d.segments ? { segments: d.segments } : {}), etaSeconds: d.etaSeconds });
  }
  if (ticks.length > 0) emit({ type: 'progress', items: ticks });
}

function notFound(): ApiError {
  return { code: 'notFound', message: "Ce téléchargement n'existe plus." };
}

function find(id: string): DownloadSnapshot {
  const d = items.get(id);
  if (!d) throw notFound();
  return d;
}

function changed(d: DownloadSnapshot): DownloadSnapshot {
  emit({ type: 'downloadChanged', download: { ...d } });
  return { ...d };
}

function httpUrl(url: string): URL {
  let parsed: URL | null = null;
  try {
    parsed = new URL(url);
  } catch {
    parsed = null;
  }
  if (!parsed || (parsed.protocol !== 'http:' && parsed.protocol !== 'https:')) {
    throw { code: 'invalidInput', message: 'Seules les adresses http et https sont prises en charge.', fields: ['url'] } satisfies ApiError;
  }
  return parsed;
}

function lastSegment(url: string): string {
  const path = httpUrl(url).pathname;
  return decodeURIComponent(path.slice(path.lastIndexOf('/') + 1));
}

function fileName(url: string): string {
  return lastSegment(url) || 'telechargement';
}

// Imitation simplifiée de rules.rs (catégories d'IDM-REA), pour la prévisualisation seulement.
const GROUPS: [Category, string[]][] = [
  ['videos', ['mp4', 'mkv', 'webm', 'avi', 'mov']],
  ['music', ['mp3', 'm4a', 'flac', 'ogg', 'wav']],
  ['documents', ['pdf', 'doc', 'docx', 'txt', 'csv', 'epub']],
  ['archives', ['zip', 'rar', '7z', 'tar', 'gz', 'xz', 'iso']],
  ['programs', ['exe', 'msi', 'deb', 'rpm', 'apk']],
  ['images', ['jpg', 'jpeg', 'png', 'gif', 'webp', 'svg']],
];

function classify(url: string): ClassifyResult {
  const host = httpUrl(url).host;
  const name = lastSegment(url);
  const extension = name.includes('.') ? name.slice(name.lastIndexOf('.') + 1).toLowerCase() : '';
  const media = /(^|\.)(youtube\.com|youtu\.be|vimeo\.com)$/.test(host) || extension === 'm3u8';
  const category: Category = media ? 'videos' : (GROUPS.find(([, list]) => list.includes(extension))?.[0] ?? 'other');
  return { kind: media ? 'media' : 'file', category, ...(name ? { fileName: name } : {}) };
}

// Comme sur YouTube : la 4K n'existe qu'en AV1 / VP9, donc seulement en MKV.
const mkvQualities: QualityChoice[] = [
  { quality: '2160', label: '2160p (4K)', estimatedBytes: 3500 * MIB },
  { quality: '1080', label: '1080p', estimatedBytes: 1100 * MIB },
  { quality: '720', label: '720p', estimatedBytes: 570 * MIB },
  { quality: '480', label: '480p', estimatedBytes: 285 * MIB },
  { quality: 'mp3', label: 'Audio seul, MP3', estimatedBytes: 42 * MIB },
];
const mp4Qualities: QualityChoice[] = [
  { quality: '1080', label: '1080p', estimatedBytes: 1300 * MIB },
  { quality: '720', label: '720p', estimatedBytes: 640 * MIB },
  { quality: '480', label: '480p', estimatedBytes: 300 * MIB },
  { quality: 'mp3', label: 'Audio seul, MP3', estimatedBytes: 42 * MIB },
];

function byFileName(name: string): DownloadSnapshot | undefined {
  return name === '' ? undefined : [...items.values()].find((d) => d.status !== 'pendingConfirmation' && d.fileName === decodeURIComponent(name));
}

function analyzeFake(url: string, playlist: boolean): MediaInfo {
  const host = new URL(url).host;
  return {
    title: 'Conférence Rust 2026, épisode 7 (VF)',
    site: host,
    durationSeconds: 1834,
    qualities: mp4Qualities,
    qualitiesByFormat: { compatible: mp4Qualities, bestQuality: mkvQualities },
    ...(playlist
      ? { playlist: { title: 'Conférence Rust 2026', entries: Array.from({ length: 6 }, (_, i) => ({ index: i + 1, title: `Épisode ${i + 1} (VF)`, url: `${url}&e=${i + 1}`, durationSeconds: 1500 + i * 60 })) } }
      : {}),
  };
}

const sampleMedia: WindowPayload = {
  type: 'media',
  url: 'https://www.youtube.com/watch?v=exemple',
  pageTitle: 'Conférence Rust 2026 : épisode 7 (VF) - YouTube',
  suggestedName: 'Conférence Rust 2026, épisode 7 (VF)',
};

const sampleLinks: WindowPayload = {
  type: 'links',
  pageTitle: 'Index of /pub/miroir',
  links: [
    ...['debian-13-amd64-netinst.iso', 'debian-13-amd64-DVD-1.iso', 'SHA256SUMS', 'notes-de-version.pdf', 'firmware.zip', 'presentation.mp4'].map(
      (f) => ({ url: `https://miroir.exemple.org/pub/debian/${f}`, text: f }),
    ),
    { url: 'https://miroir.exemple.org/pub/', text: 'Dossier parent' },
    { url: 'https://miroir.exemple.org/logo-debian.png', text: 'Logo' },
    { url: 'https://www.youtube.com/watch?v=exemple', text: 'Présentation de Debian 13 (vidéo)' },
    { url: 'mailto:webmaster@exemple.org', text: 'Contact' },
  ],
};

let installing = false;

/** Installation imitée : un composant après l'autre, progression par événements. */
function fakeInstall(): void {
  if (installing) return;
  installing = true;
  tools = { components: tools.components.map((c) => (c.state === 'installed' ? c : { ...c, state: 'installing' })) };
  const sizes = [18 * MIB, 40 * MIB, 80 * MIB];
  let index = 0;
  let downloaded = 0;
  const timer = setInterval(() => {
    const total = sizes[index];
    const component = tools.components[index];
    if (total === undefined || component === undefined) {
      clearInterval(timer);
      installing = false;
      return;
    }
    downloaded = Math.min(total, downloaded + 6 * MIB);
    emit({ type: 'toolsProgress', component: component.name, index: index + 1, count: sizes.length, downloaded, total });
    if (downloaded >= total) {
      const done = index;
      tools = { components: tools.components.map((c, i) => (i === done ? { ...c, state: 'installed', version: 'simulé' } : c)) };
      index += 1;
      downloaded = 0;
    }
  }, 150);
}

type Handler = (args: Record<string, unknown>) => unknown;
const request = <T>(args: Record<string, unknown>): T => args['request'] as T;

const handlers: Record<string, Handler> = {
  get_info: () => ({ apiVersion: 0, appVersion: version, platform: 'linux', mode: 'simulation' }),
  get_settings: () => settings,
  update_settings: (args) => {
    settings = request<{ settings: Settings }>(args).settings;
    emit({ type: 'settingsChanged', settings });
    return settings;
  },
  get_download: (args) => ({ ...find(request<{ id: string }>(args).id) }),
  list_downloads: () => {
    const list = [...items.values()].filter((d) => d.status !== 'pendingConfirmation');
    return { items: list, total: list.length };
  },
  start_download: (args) => {
    const d = find(request<{ id: string }>(args).id);
    if (d.status === 'completed') throw { code: 'invalidTransition', message: 'Ce téléchargement est déjà terminé.' } satisfies ApiError;
    d.status = 'downloading';
    delete d.failure;
    delete d.retryAt;
    d.speedBytesPerSecond = 9 * MIB;
    return changed(d);
  },
  pause_download: (args) => {
    const d = find(request<{ id: string }>(args).id);
    d.status = 'paused';
    delete d.speedBytesPerSecond;
    delete d.etaSeconds;
    return changed(d);
  },
  start_all: () => ({ affected: 0 }),
  // Aperçu : le premier terminé passe pour supprimé hors de Tresse (filtre "Fichiers absents").
  list_missing_files: () => ({ ids: [...items.values()].filter((d) => d.status === 'completed').slice(0, 1).map((d) => d.id) }),
  pause_all: () => ({ affected: 0 }),
  get_schedule: () => (scheduledAt ? { at: scheduledAt } : {}),
  // `?mise-a-jour=0.2.0` (ou `0.2.0-beta.1`) : une version plus récente est annoncée (NEW-29).
  check_update: () => {
    const shown = new URLSearchParams(location.search).get('mise-a-jour');
    return {
      current: version,
      checkedAt: new Date(Date.now() - 3_600_000).toISOString(),
      ...(shown ? { available: { version: shown, test: shown.includes('-') } } : {}),
    };
  },
  open_update_page: () => undefined,
  set_schedule: (args) => {
    scheduledAt = request<{ at?: string }>(args).at;
    emit(scheduledAt ? { type: 'scheduleChanged', at: scheduledAt } : { type: 'scheduleChanged' });
    return scheduledAt ? { at: scheduledAt } : {};
  },
  // Aperçu : les éléments n'ont pas d'adresse ; le dernier segment du chemin y tient lieu de nom.
  find_by_address: (args) => ({
    found: request<{ urls: string[] }>(args).urls.flatMap((url) => {
      const download = byFileName(url.split('/').pop() ?? '');
      return download ? [{ url, download }] : [];
    }),
  }),
  find_same_address: (args) => {
    const self = items.get(request<{ id: string }>(args).id);
    const other = [...items.values()].find((d) => d !== self && d.status !== 'pendingConfirmation' && d.fileName === self?.fileName);
    return { found: other && self ? [{ url: `https://${self.sourceHost}/${self.fileName ?? ''}`, download: other }] : [] };
  },
  remove_download: (args) => {
    const id = request<{ id: string }>(args).id;
    items.delete(id);
    emit({ type: 'downloadRemoved', id });
  },
  add_download: (args) => {
    const req = request<AddRequest>(args);
    const name = req.fileName ?? fileName(req.url);
    const d = make(name, { totalBytes: 300 * MIB, status: req.startMode === 'now' ? 'downloading' : 'paused', downloadedBytes: 0, segments: segments(300 * MIB, [0, 0, 0, 0, 0, 0, 0, 0]), speedBytesPerSecond: 20 * MIB, createdAt: new Date().toISOString() });
    items.set(d.id, d);
    emit({ type: 'downloadAdded', download: { ...d } });
    return { ...d };
  },
  add_media_download: (args) => {
    const req = request<AddMediaRequest>(args);
    const audio = req.options.quality === 'mp3' || req.options.quality === 'm4a';
    const d = make(req.options.title ?? 'Vidéo', { totalBytes: 600 * MIB, kind: 'media', category: audio ? 'music' : 'videos', status: 'downloading', downloadedBytes: 0, statusDetail: 'Vidéo (1/2)', createdAt: new Date().toISOString() });
    items.set(d.id, d);
    emit({ type: 'downloadAdded', download: { ...d } });
    return { ...d };
  },
  classify_link: (args) => classify(request<{ url: string }>(args).url),
  analyze_media: async (args) => {
    const req = request<{ url: string; scope: string }>(args);
    // Comme le service : la première analyse installe les outils vidéo manquants.
    if (tools.components.some((c) => c.state !== 'installed')) {
      fakeInstall();
      while (installing) await new Promise((resolve) => setTimeout(resolve, 150));
    }
    await new Promise((resolve) => setTimeout(resolve, 900));
    return analyzeFake(req.url, req.scope === 'playlist');
  },
  confirm_download: (args) => {
    const req = request<{ id: string; fileName?: string }>(args);
    const d = find(req.id);
    if (req.fileName) {
      d.fileName = req.fileName;
      d.displayName = req.fileName;
    }
    d.status = 'downloading';
    emit({ type: 'downloadAdded', download: { ...d } });
    return { ...d };
  },
  cancel_pending: (args) => {
    const id = request<{ id: string }>(args).id;
    items.delete(id);
    emit({ type: 'downloadRemoved', id });
  },
  move_download: (args) => changed(find(request<{ id: string }>(args).id)),
  get_tools_status: () => tools,
  install_tools: () => fakeInstall(),
  get_browser_status: () => ({ hostRegistered: false }),
  list_browsers: () => [
    { id: 'firefox', name: 'Firefox', family: 'firefox', extensionsPage: 'about:debugging#/runtime/this-firefox', hostDeclared: true },
    { id: 'chromium', name: 'Chromium', family: 'chromium', extensionsPage: 'chrome://extensions', hostDeclared: true },
    { id: 'brave', name: 'Brave', family: 'chromium', extensionsPage: 'brave://extensions', hostDeclared: false },
  ],
  setup_extension: () => ({ extensionsPage: 'chrome://extensions', pageOpened: false, package: '/usr/share/tresse-desktop/extension/chromium' }),
  simulate_browser_request: (args) => {
    const kind = request<{ kind: string }>(args).kind;
    if (kind === 'capture') {
      const d = make('debian-13-amd64-netinst.iso', { totalBytes: 754 * MIB, status: 'pendingConfirmation', downloadedBytes: 40 * MIB, segments: segments(754 * MIB, [12, 9, 11, 8]), speedBytesPerSecond: 31 * MIB, sourceHost: 'cdimage.debian.org', createdAt: new Date().toISOString() });
      items.set(d.id, d);
      emit({ type: 'captureRequested', download: { ...d }, source: { pageTitle: 'Debian -- Téléchargement', siteHost: 'www.debian.org' } });
    }
  },
  open_file: () => {
    throw { code: 'unavailable', message: "Fichier introuvable : en mode simulation, rien n'est écrit sur le disque." } satisfies ApiError;
  },
  open_folder: () => {
    throw { code: 'unavailable', message: "Dossier introuvable : en mode simulation, rien n'est écrit sur le disque." } satisfies ApiError;
  },
  open_window: () => undefined,
  close_window: () => undefined,
  take_window_payload: () => {
    if (location.pathname.startsWith('/video')) return sampleMedia;
    if (location.pathname.startsWith('/liens')) return sampleLinks;
    return null;
  },
};

seed();
fill(Number(new URLSearchParams(location.search).get('elements') ?? 0));

/** `?elements=N` : N éléments de plus, pour mesurer la liste sous charge (tâche 22). */
function fill(count: number): void {
  const categories = ['archives', 'videos', 'music', 'documents', 'programs', 'images', 'other'] as const;
  const limit = Number.isInteger(count) ? Math.min(count, 50_000) : 0;
  for (let n = 0; n < limit; n += 1) {
    const downloading = n % 500 === 0;
    const d = make(`fichier-${String(n).padStart(5, '0')}.bin`, {
      totalBytes: (1 + (n % 97)) * MIB,
      category: categories[n % categories.length] ?? 'other',
      ...(downloading ? { status: 'downloading', downloadedBytes: 0, speedBytesPerSecond: 2 * MIB } : {}),
    });
    items.set(d.id, d);
  }
}

export const previewTransport: Transport = {
  async call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    const handler = handlers[command];
    if (!handler) {
      throw { code: 'unavailable', message: `${command} : indisponible en prévisualisation.` } satisfies ApiError;
    }
    return (await handler(args ?? {})) as T;
  },
  async subscribe(onEvent) {
    listeners.push(onEvent);
    onEvent({ type: 'resync', downloads: [...items.values()].filter((d) => d.status !== 'pendingConfirmation').map((d) => ({ ...d })) });
    ticker ??= setInterval(tick, 200);
  },
};
