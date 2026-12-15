import { describe, expect, it } from 'vitest';
import { detailLine, showsBar, statusText } from './labels';
import type { DownloadSnapshot } from './types';

const MIB = 1024 * 1024;

function make(fields: Partial<DownloadSnapshot>): DownloadSnapshot {
  return {
    id: '00000000-0000-4000-8000-000000000001',
    displayName: 'debian-13-amd64-DVD-1.iso',
    sourceHost: 'cdimage.debian.org',
    unencrypted: false,
    localNetwork: false,
    kind: 'file',
    category: 'archives',
    status: 'downloading',
    saveDir: '/tmp',
    downloadedBytes: 0,
    resumable: true,
    createdAt: '2026-12-14T10:00:00Z',
    ...fields,
  };
}

describe('statusText', () => {
  it('reste court : la raison d\'un échec va sur la seconde ligne', () => {
    const failed = make({ status: 'failed', failure: { kind: 'forbidden', message: 'Le serveur renvoie une page web : lien expiré.', attempts: 3, keptBytes: 0 } });
    expect(statusText(failed, 0, false)).toBe('Échec');
    expect(statusText(make({ status: 'downloading', statusDetail: 'Audio (2/2)' }), 0, false)).toBe('En cours');
  });
  it('compte à rebours avant un nouvel essai', () => {
    const now = Date.parse('2026-12-14T10:00:00Z');
    expect(statusText(make({ status: 'retrying', retryAt: '2026-12-14T10:00:20Z' }), now, false)).toBe('Réessai dans 20 s');
    expect(statusText(make({ status: 'retrying' }), now, false)).toBe('Réessai');
  });
  it('signale un fichier terminé disparu du disque', () => {
    expect(statusText(make({ status: 'completed' }), 0, true)).toBe('Fichier absent');
  });
});

describe('detailLine', () => {
  it('en cours : site, reçu sur total et pourcentage, étape vidéo', () => {
    const d = make({ totalBytes: 812 * MIB, downloadedBytes: 520 * MIB, statusDetail: 'Audio (2/2)', sourceHost: 'www.youtube.com' });
    expect(detailLine(d, false)).toBe('www.youtube.com · 520 Mo sur 812 Mo (64 %) · audio (2/2)');
  });
  it('taille inconnue : seulement ce qui est reçu', () => {
    expect(detailLine(make({ downloadedBytes: 18 * MIB }), false)).toBe('cdimage.debian.org · 18,0 Mo reçus');
  });
  it('échec : la raison et ce qui est gardé', () => {
    const d = make({ status: 'failed', downloadedBytes: 18 * MIB, failure: { kind: 'forbidden', message: '', attempts: 3, keptBytes: 18 * MIB } });
    expect(detailLine(d, false)).toBe('cdimage.debian.org · accès refusé ou lien expiré · 18,0 Mo gardés, reprise possible');
    expect(detailLine({ ...d, resumable: false, failure: { kind: 'disk', message: '', attempts: 1, keptBytes: 0 } }, false)).toBe('cdimage.debian.org · disque plein');
  });
  it('nouvel essai : la raison, le numéro de l\'essai, la progression', () => {
    const d = make({ status: 'retrying', totalBytes: 100 * MIB, downloadedBytes: 50 * MIB, failure: { kind: 'busy', message: '', attempts: 2, keptBytes: 50 * MIB } });
    expect(detailLine(d, false)).toBe('cdimage.debian.org · serveur saturé, essai 2 · 50,0 Mo sur 100 Mo (50 %)');
  });
  it('terminé : la taille, et le fichier absent le cas échéant', () => {
    const d = make({ status: 'completed', totalBytes: 2 * MIB, downloadedBytes: 2 * MIB });
    expect(detailLine(d, false)).toBe('cdimage.debian.org · 2,0 Mo');
    expect(detailLine(d, true)).toBe('cdimage.debian.org · 2,0 Mo · supprimé ou déplacé hors de Tresse');
  });
});

describe('showsBar', () => {
  it('pas de barre pour un terminé ni pour une taille inconnue', () => {
    expect(showsBar(make({ status: 'completed', totalBytes: 10 }))).toBe(false);
    expect(showsBar(make({ status: 'downloading' }))).toBe(false);
    expect(showsBar(make({ status: 'paused', totalBytes: 10 }))).toBe(true);
    expect(showsBar(make({ status: 'failed', totalBytes: 10 }))).toBe(true);
  });
});
