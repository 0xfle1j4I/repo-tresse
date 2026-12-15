// État partagé d'une fenêtre : informations, réglages, thème, connexion aux événements.
import { api, toApiError } from '#lib/api/client.ts';
import { API_VERSION, type AppInfo, type BackendEvent, type DownloadSnapshot, type Settings, type ThemePreference } from '#lib/types.ts';
import { nextTools, type ToolsProgress } from '#lib/tools.ts';
import { DownloadsStore } from './downloads.svelte';

export const downloads = new DownloadsStore();

class AppState {
  info = $state<AppInfo | null>(null);
  settings = $state<Settings | null>(null);
  /** Message d'erreur global (backend injoignable, versions différentes...). */
  problem = $state<string | null>(null);
  /** Installation des outils vidéo en cours (premier usage), d'après les événements. */
  tools = $state<ToolsProgress | null>(null);
}


export const app = new AppState();

export function applyTheme(theme: ThemePreference): void {
  const root = document.documentElement;
  if (theme === 'system') delete root.dataset.theme;
  else root.dataset.theme = theme;
}

/**
 * Informations et réglages (et thème) de la fenêtre. Refuse un service d'une autre version du
 * contrat (section 2 de docs/06) : l'interface s'arrête sur un message clair.
 */
export async function loadBasics(): Promise<boolean> {
  try {
    const info = await api.info();
    app.info = info;
    if (info.apiVersion !== API_VERSION) {
      app.problem = `Interface et service de versions différentes (contrat ${API_VERSION} attendu, ${info.apiVersion} reçu). Réinstallez Tresse.`;
      return false;
    }
    const settings = await api.settings();
    app.settings = settings;
    applyTheme(settings.theme);
    return true;
  } catch (error) {
    app.problem = toApiError(error).message;
    return false;
  }
}

/** Téléchargement d'une fenêtre dédiée (suivi, terminé, échec, capture), mémorisé dans le magasin. */
export async function loadDownload(id: string): Promise<DownloadSnapshot | null> {
  try {
    const download = await api.get(id);
    downloads.remember(download);
    return download;
  } catch (error) {
    app.problem = toApiError(error).message;
    return null;
  }
}

let connected = false;

/** S'abonne une fois aux événements (fenêtres qui affichent une progression). */
export async function connect(onEvent?: (event: BackendEvent) => void): Promise<void> {
  if (connected) return;
  connected = true;
  try {
    await api.subscribe((event) => {
      downloads.apply(event);
      if (event.type === 'settingsChanged') {
        app.settings = event.settings;
        applyTheme(event.settings.theme);
      } else if (event.type === 'toolsProgress') {
        app.tools = nextTools(event);
      }
      onEvent?.(event);
    });
  } catch (error) {
    connected = false;
    app.problem = toApiError(error).message;
  }
}
