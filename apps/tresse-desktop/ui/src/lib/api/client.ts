// Seul point d'appel du backend dans l'interface (ADR-0008) : une fonction par opération du contrat.
import type {
  Affected,
  AddMediaRequest,
  AddRequest,
  AnalyzeRequest,
  ApiError,
  AppInfo,
  BackendEvent,
  BrowserStatus,
  ClassifyResult,
  ExtensionSetup,
  InstalledBrowser,
  ConfirmRequest,
  DownloadId,
  DownloadSnapshot,
  FindByAddressRequest,
  FoundDownloads,
  ListPage,
  ListRequest,
  MediaInfo,
  MissingFiles,
  MoveRequest,
  OpenFileRequest,
  OpenFolderRequest,
  OpenWindowRequest,
  RemoveRequest,
  Schedule,
  Settings,
  SimulatedRequest,
  ToolsStatus,
  UpdateStatus,
  WindowPayload,
} from '#lib/types.ts';
import { isTauri, type Transport } from './transport';

let transport: Promise<Transport> | null = null;

function current(): Promise<Transport> {
  transport ??= (async () => {
    if (isTauri()) {
      return (await import('./tauri')).tauriTransport;
    }
    if (import.meta.env.DEV) {
      return (await import('./preview')).previewTransport;
    }
    throw toApiError(new Error('Tresse doit être ouvert dans son application.'));
  })();
  return transport;
}

/** Toute erreur devient une `ApiError` (le backend en renvoie déjà ; le reste est générique). */
export function toApiError(error: unknown): ApiError {
  if (typeof error === 'object' && error !== null && 'code' in error && 'message' in error) {
    const { code, message } = error as { code: unknown; message: unknown };
    if (typeof code === 'string' && typeof message === 'string') {
      return error as ApiError;
    }
  }
  return { code: 'internal', message: 'Erreur inattendue. Réessayez ; si elle revient, redémarrez Tresse.' };
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    const target = await current();
    return await target.call<T>(command, args);
  } catch (error) {
    throw toApiError(error);
  }
}

export const api = {
  info: () => call<AppInfo>('get_info'),
  list: (request: ListRequest) => call<ListPage>('list_downloads', { request }),
  get: (id: DownloadId) => call<DownloadSnapshot>('get_download', { request: { id } }),
  add: (request: AddRequest) => call<DownloadSnapshot>('add_download', { request }),
  addMedia: (request: AddMediaRequest) => call<DownloadSnapshot>('add_media_download', { request }),
  classify: (url: string) => call<ClassifyResult>('classify_link', { request: { url } }),
  analyze: (request: AnalyzeRequest) => call<MediaInfo>('analyze_media', { request }),
  start: (id: DownloadId) => call<DownloadSnapshot>('start_download', { request: { id } }),
  pause: (id: DownloadId) => call<DownloadSnapshot>('pause_download', { request: { id } }),
  startAll: () => call<Affected>('start_all'),
  pauseAll: () => call<Affected>('pause_all'),
  remove: (request: RemoveRequest) => call<void>('remove_download', { request }),
  missingFiles: () => call<MissingFiles>('list_missing_files'),
  findByAddress: (request: FindByAddressRequest) => call<FoundDownloads>('find_by_address', { request }),
  findSameAddress: (id: DownloadId) => call<FoundDownloads>('find_same_address', { request: { id } }),
  schedule: () => call<Schedule>('get_schedule'),
  /** Programme le départ de la file (RFC 3339) ; sans heure, annule. */
  setSchedule: (at?: string) => call<Schedule>('set_schedule', { request: at ? { at } : {} }),
  /** Nouvelle version (NEW-29) : interroge maintenant (`now`), sinon le dernier résultat connu. */
  checkUpdate: (now = false) => call<UpdateStatus>('check_update', { request: { now } }),
  /** Ouvre dans le navigateur la page de la version annoncée par le service. */
  openUpdatePage: () => call<void>('open_update_page'),
  confirm: (request: ConfirmRequest) => call<DownloadSnapshot>('confirm_download', { request }),
  cancelPending: (id: DownloadId) => call<void>('cancel_pending', { request: { id } }),
  move: (request: MoveRequest) => call<DownloadSnapshot>('move_download', { request }),
  openFile: (request: OpenFileRequest) => call<void>('open_file', { request }),
  openFolder: (request: OpenFolderRequest) => call<void>('open_folder', { request }),
  settings: () => call<Settings>('get_settings'),
  updateSettings: (settings: Settings) => call<Settings>('update_settings', { request: { settings } }),
  toolsStatus: () => call<ToolsStatus>('get_tools_status'),
  installTools: () => call<void>('install_tools'),
  browserStatus: () => call<BrowserStatus>('get_browser_status'),
  listBrowsers: () => call<InstalledBrowser[]>('list_browsers'),
  setupExtension: (browser: string) => call<ExtensionSetup>('setup_extension', { request: { browser } }),
  simulate: (kind: SimulatedRequest) => call<void>('simulate_browser_request', { request: { kind } }),
  openWindow: (request: OpenWindowRequest) => call<void>('open_window', { request }),
  closeWindow: () => call<void>('close_window'),
  takeWindowPayload: () => call<WindowPayload | null>('take_window_payload'),
  async subscribe(onEvent: (event: BackendEvent) => void): Promise<void> {
    try {
      const target = await current();
      await target.subscribe(onEvent);
    } catch (error) {
      throw toApiError(error);
    }
  },
};
