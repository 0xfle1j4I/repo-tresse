// Libellés français des états, catégories et échecs, et conseils associés.
import type { Category, DownloadSnapshot, DownloadStatus, FailureKind, StatusFilter } from '#lib/types.ts';

/** Ton visuel d'un état : décide la couleur du petit carré (jamais seule : toujours un libellé). */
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
  connection: 'Vérifiez votre connexion, puis cliquez sur Réessayer : ce qui est reçu est conservé.',
  timeout: 'Réessayez dans quelques minutes : ce qui est reçu est conservé.',
  server: 'Le problème vient du site. Réessayez plus tard.',
  busy: 'Le site limite les téléchargements en ce moment. Réessayez dans quelques minutes.',
  forbidden: 'Relancez le téléchargement depuis la page du site pour obtenir un nouveau lien.',
  notFound: "Vérifiez l'adresse : le fichier a peut-être été déplacé ou supprimé.",
  disk: 'Libérez de la place sur le disque, puis cliquez sur Réessayer.',
  content: "Ouvrez la page dans le navigateur : s'il s'agit d'une vidéo, ajoutez-la comme vidéo.",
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
