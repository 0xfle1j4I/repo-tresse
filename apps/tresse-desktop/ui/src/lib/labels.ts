// Libellés français des états, catégories et échecs, et conseils associés.
import { formatBytes, formatCountdown, formatPercent } from '#lib/format.ts';
import type { Category, DownloadSnapshot, DownloadStatus, FailureKind, StatusFilter } from '#lib/types.ts';

/** Ton visuel d'un état : décide la couleur du point (jamais seule : toujours un libellé). */
export type Tone = 'actif' | 'pause' | 'ok' | 'ko' | 'attente' | 'neutre';

export const STATUS_LABELS: Record<DownloadStatus, string> = {
  pendingConfirmation: 'En attente de confirmation',
  queued: 'En file',
  connecting: 'Connexion',
  downloading: 'En cours',
  retrying: 'Nouvelle tentative',
  paused: 'En pause',
  failed: 'Échec',
  completed: 'Terminé',
};

export function statusTone(status: DownloadStatus): Tone {
  switch (status) {
    case 'downloading':
    case 'connecting':
    case 'pendingConfirmation':
      return 'actif';
    case 'paused':
      return 'pause';
    case 'completed':
      return 'ok';
    case 'failed':
      return 'ko';
    case 'retrying':
      return 'attente';
    case 'queued':
      return 'neutre';
  }
}

export const CATEGORY_LABELS: Record<Category, string> = {
  videos: 'Vidéos',
  music: 'Musique',
  documents: 'Documents',
  archives: 'Archives',
  programs: 'Programmes',
  images: 'Images',
  other: 'Autres',
};

export const CATEGORIES: readonly Category[] = ['videos', 'music', 'documents', 'archives', 'programs', 'images', 'other'];

export const STATUS_FILTER_LABELS: Record<StatusFilter, string> = {
  all: 'Tous',
  active: 'En cours',
  completed: 'Terminés',
  unfinished: 'Inachevés',
};

export const STATUS_FILTERS: readonly StatusFilter[] = ['all', 'active', 'completed', 'unfinished'];

export function matchesStatusFilter(status: DownloadStatus, filter: StatusFilter): boolean {
  switch (filter) {
    case 'all':
      return status !== 'pendingConfirmation';
    case 'active':
      return status === 'queued' || status === 'connecting' || status === 'downloading' || status === 'retrying';
    case 'completed':
      return status === 'completed';
    case 'unfinished':
      return status === 'paused' || status === 'failed';
  }
}

export const FAILURE_LABELS: Record<FailureKind, string> = {
  connection: 'Connexion perdue',
  timeout: 'Le serveur ne répond plus',
  server: 'Erreur du serveur',
  busy: 'Serveur saturé',
  forbidden: 'Accès refusé ou lien expiré',
  notFound: 'Fichier introuvable',
  disk: 'Disque plein',
  content: 'Contenu inattendu',
};

/** Ce que l'utilisateur peut faire, selon la nature de l'échec. */
export const FAILURE_ADVICE: Record<FailureKind, string> = {
  connection: 'Vérifiez la connexion, puis Réessayer.',
  timeout: 'Réessayez dans quelques minutes.',
  server: 'Problème du site : réessayez plus tard.',
  busy: 'Site saturé : réessayez dans quelques minutes.',
  forbidden: 'Relancez depuis la page du site (nouveau lien).',
  notFound: "Vérifiez l'adresse : fichier déplacé ou supprimé ?",
  disk: 'Libérez de la place, puis Réessayer.',
  content: 'Une vidéo ? Ajoutez-la comme vidéo.',
};

/** Extensions lancées seulement après confirmation (même liste que le backend). */
const EXECUTABLES = new Set([
  'exe', 'msi', 'msix', 'msixbundle', 'appx', 'bat', 'cmd', 'com', 'ps1', 'vbs', 'js', 'jar', 'scr', 'lnk',
  'appimage', 'sh', 'run', 'bin', 'deb', 'rpm', 'desktop',
]);

export function isExecutable(download: DownloadSnapshot): boolean {
  const name = download.fileName ?? '';
  const dot = name.lastIndexOf('.');
  return dot > 0 && EXECUTABLES.has(name.slice(dot + 1).toLowerCase());
}

/** "Accès refusé" -> "accès refusé" (au milieu d'une phrase). */
function lowerFirst(text: string): string {
  return text.charAt(0).toLocaleLowerCase('fr') + text.slice(1);
}

/** Libellé court de l'état, assez court pour tenir dans sa pastille (la raison va dans `detailLine`). */
export function statusText(download: DownloadSnapshot, now: number, missing: boolean): string {
  if (missing) return 'Fichier absent';
  if (download.status === 'retrying') return `Réessai ${formatCountdown(download.retryAt, now)}`.trim();
  return STATUS_LABELS[download.status];
}

/** Ce qui est reçu : "3,2 Go sur 3,9 Go (81 %)", ou "18,0 Mo reçus" si la taille est inconnue. */
function received(download: DownloadSnapshot): string {
  const got = formatBytes(download.downloadedBytes);
  if (download.totalBytes === undefined) return `${got} reçus`;
  return `${got} sur ${formatBytes(download.totalBytes)} (${formatPercent(download.downloadedBytes, download.totalBytes)})`;
}

/** Seconde ligne d'un téléchargement dans la liste : le site, puis ce qui compte dans cet état. */
export function detailLine(download: DownloadSnapshot, missing: boolean): string {
  const parts = [download.sourceHost];
  const failure = download.failure;
  switch (download.status) {
    case 'completed':
      parts.push(formatBytes(download.totalBytes ?? download.downloadedBytes));
      if (missing) parts.push('supprimé ou déplacé hors de Tresse');
      break;
    case 'failed':
      if (failure) parts.push(lowerFirst(FAILURE_LABELS[failure.kind]));
      if ((failure?.keptBytes ?? download.downloadedBytes) > 0) {
        parts.push(`${formatBytes(failure?.keptBytes ?? download.downloadedBytes)} gardés${download.resumable ? ', reprise possible' : ''}`);
      }
      break;
    case 'retrying':
      if (failure) parts.push(`${lowerFirst(FAILURE_LABELS[failure.kind])}, essai ${failure.attempts}`);
      parts.push(received(download));
      break;
    case 'pendingConfirmation':
      break;
    default:
      parts.push(received(download));
      if (download.statusDetail) parts.push(lowerFirst(download.statusDetail));
  }
  return parts.join(' · ');
}

/** Une barre seulement pour ce qui n'est pas fini : une liste de barres pleines n'apprend rien. */
export function showsBar(download: DownloadSnapshot): boolean {
  return download.status !== 'completed' && download.status !== 'pendingConfirmation' && download.totalBytes !== undefined;
}
