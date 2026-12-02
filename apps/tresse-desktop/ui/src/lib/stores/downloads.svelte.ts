// État de la liste dans une fenêtre : appliqué événement par événement, dans l'ordre du contrat.
import { CATEGORIES, matchesStatusFilter, STATUS_FILTERS } from '#lib/labels.ts';
import type { BackendEvent, Category, DownloadSnapshot, ProgressTick, StatusFilter } from '#lib/types.ts';

export interface ListView {
  status: StatusFilter;
  category: Category | null;
  search: string;
  /** Seulement les terminés dont le fichier a disparu du disque (NEW-25). */
  missing?: boolean;
}

export interface Counts {
  status: Record<StatusFilter, number>;
  category: Record<Category, number>;
  /** Terminés dont le fichier a disparu du disque. */
  missing: number;
}

function newestFirst(a: DownloadSnapshot, b: DownloadSnapshot): number {
  if (a.createdAt === b.createdAt) return a.id < b.id ? 1 : -1;
  return a.createdAt < b.createdAt ? 1 : -1;
}

export class DownloadsStore {
  /** Éléments de la liste (hors captures en attente). */
  #listed = new Map<string, DownloadSnapshot>();
  /** Captures en attente de confirmation (fenêtre de capture). */
  #pending = new Map<string, DownloadSnapshot>();
  #order: string[] = [];
  #revision = $state(0);
  /** Terminés dont le fichier a disparu du disque (`listMissingFiles`, relu au retour dans la fenêtre). */
  #missing = new Set<string>();
  /** Vrai après le premier `resync`. */
  ready = $state(false);

  apply(event: BackendEvent): void {
    switch (event.type) {
      case 'resync':
        this.#listed = new Map(event.downloads.map((d) => [d.id, d]));
        this.#reorder();
        this.ready = true;
        break;
      case 'downloadAdded':
      case 'downloadChanged':
        this.#upsert(event.download);
        break;
      case 'captureRequested':
        this.#pending.set(event.download.id, event.download);
        break;
      case 'downloadRemoved':
        this.#pending.delete(event.id);
        this.#missing.delete(event.id);
        if (this.#listed.delete(event.id)) this.#order = this.#order.filter((id) => id !== event.id);
        break;
      case 'progress':
        for (const tick of event.items) this.#tick(tick);
        break;
      default:
        return;
    }
    this.#revision += 1;
  }

  /** Mémorise un instantané lu directement (`getDownload`) avant l'arrivée des événements. */
  remember(download: DownloadSnapshot): void {
    if (download.status === 'pendingConfirmation') this.#pending.set(download.id, download);
    else this.#upsert(download);
    this.#revision += 1;
  }

  /** Remplace la liste des fichiers disparus. */
  setMissing(ids: readonly string[]): void {
    this.#missing = new Set(ids);
    this.#revision += 1;
  }

  /** Fichiers disparus (lecture seule). */
  missing(): ReadonlySet<string> {
    void this.#revision;
    return this.#missing;
  }

  get(id: string): DownloadSnapshot | undefined {
    void this.#revision;
    return this.#listed.get(id) ?? this.#pending.get(id);
  }

  /** Liste filtrée, du plus récent au plus ancien. */
  list(view: ListView): DownloadSnapshot[] {
    void this.#revision;
    const search = view.search.trim().toLowerCase();
    const out: DownloadSnapshot[] = [];
    for (const id of this.#order) {
      const d = this.#listed.get(id);
      if (!d) continue;
      if (view.missing && !this.#missing.has(id)) continue;
      if (!matchesStatusFilter(d.status, view.status)) continue;
      if (view.category !== null && d.category !== view.category) continue;
      if (search !== '' && !d.displayName.toLowerCase().includes(search)) continue;
      out.push(d);
    }
    return out;
  }

  counts(): Counts {
    void this.#revision;
    const status = Object.fromEntries(STATUS_FILTERS.map((f) => [f, 0])) as Record<StatusFilter, number>;
    const category = Object.fromEntries(CATEGORIES.map((c) => [c, 0])) as Record<Category, number>;
    for (const d of this.#listed.values()) {
      for (const f of STATUS_FILTERS) if (matchesStatusFilter(d.status, f)) status[f] += 1;
      category[d.category] += 1;
    }
    let missing = 0;
    for (const id of this.#missing) if (this.#listed.has(id)) missing += 1;
    return { status, category, missing };
  }

  /** Téléchargements actifs et vitesse totale (barre d'état). */
  summary(): { active: number; speed: number } {
    void this.#revision;
    let active = 0;
    let speed = 0;
    for (const d of this.#listed.values()) {
      if (d.status === 'downloading' || d.status === 'connecting') active += 1;
      speed += d.speedBytesPerSecond ?? 0;
    }
    return { active, speed };
  }

  #upsert(download: DownloadSnapshot): void {
    this.#pending.delete(download.id);
    const known = this.#listed.has(download.id);
    this.#listed.set(download.id, download);
    if (!known) this.#reorder();
  }

  #tick(tick: ProgressTick): void {
    const map = this.#listed.has(tick.id) ? this.#listed : this.#pending;
    const current = map.get(tick.id);
    if (!current) return;
    const next: DownloadSnapshot = {
      ...current,
      downloadedBytes: tick.downloadedBytes,
      speedBytesPerSecond: tick.speedBytesPerSecond,
    };
    if (tick.etaSeconds !== undefined) next.etaSeconds = tick.etaSeconds;
    else delete next.etaSeconds;
    if (tick.segments !== undefined) next.segments = tick.segments;
    map.set(tick.id, next);
  }

  #reorder(): void {
    this.#order = [...this.#listed.values()].sort(newestFirst).map((d) => d.id);
  }
}
