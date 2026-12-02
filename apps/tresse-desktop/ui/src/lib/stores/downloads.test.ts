import { describe, expect, it } from 'vitest';
import type { DownloadSnapshot } from '#lib/types.ts';
import { DownloadsStore } from './downloads.svelte';

function snap(id: string, over: Partial<DownloadSnapshot> = {}): DownloadSnapshot {
  return {
    id,
    displayName: `fichier-${id}.zip`,
    sourceHost: 'exemple.org',
    unencrypted: false,
    localNetwork: false,
    kind: 'file',
    category: 'archives',
    status: 'downloading',
    saveDir: '/tmp/Tresse/Archives',
    downloadedBytes: 0,
    resumable: true,
    createdAt: `2026-11-30T10:00:0${id}Z`,
    ...over,
  };
}

const all = { status: 'all', category: null, search: '' } as const;

describe('DownloadsStore', () => {
  it('repart de la liste complète puis applique les changements', () => {
    const store = new DownloadsStore();
    store.apply({ type: 'resync', downloads: [snap('1'), snap('2', { status: 'completed', category: 'videos' })] });
    expect(store.ready).toBe(true);
    expect(store.list(all).map((d) => d.id)).toEqual(['2', '1']);
    store.apply({ type: 'downloadChanged', download: snap('1', { status: 'paused' }) });
    expect(store.get('1')?.status).toBe('paused');
    store.apply({ type: 'downloadRemoved', id: '2' });
    expect(store.list(all).map((d) => d.id)).toEqual(['1']);
  });

  it("met à jour la progression sans changer l'ordre", () => {
    const store = new DownloadsStore();
    store.apply({ type: 'resync', downloads: [snap('1'), snap('2')] });
    store.apply({ type: 'progress', items: [{ id: '1', downloadedBytes: 500, speedBytesPerSecond: 50, etaSeconds: 10 }] });
    const updated = store.get('1');
    expect(updated?.downloadedBytes).toBe(500);
    expect(updated?.etaSeconds).toBe(10);
    expect(store.list(all).map((d) => d.id)).toEqual(['2', '1']);
    expect(store.summary()).toEqual({ active: 2, speed: 50 });
  });

  it("garde les captures hors de la liste jusqu'à la confirmation", () => {
    const store = new DownloadsStore();
    store.apply({ type: 'resync', downloads: [] });
    const pending = snap('3', { status: 'pendingConfirmation' });
    store.apply({ type: 'captureRequested', download: pending, source: {} });
    expect(store.list(all)).toEqual([]);
    expect(store.get('3')?.status).toBe('pendingConfirmation');
    store.apply({ type: 'downloadAdded', download: snap('3', { status: 'downloading' }) });
    expect(store.list(all).map((d) => d.id)).toEqual(['3']);
  });

  it('filtre par état, catégorie et texte, et compte', () => {
    const store = new DownloadsStore();
    store.apply({
      type: 'resync',
      downloads: [
        snap('1', { status: 'completed', category: 'videos', displayName: 'Conférence.mp4' }),
        snap('2', { status: 'paused' }),
        snap('3', { status: 'retrying' }),
        snap('4', { status: 'failed', category: 'documents' }),
      ],
    });
    expect(store.list({ status: 'unfinished', category: null, search: '' }).map((d) => d.id)).toEqual(['4', '2']);
    expect(store.list({ status: 'all', category: 'videos', search: '' }).map((d) => d.id)).toEqual(['1']);
    expect(store.list({ status: 'all', category: null, search: 'CONFÉ' }).map((d) => d.id)).toEqual(['1']);
    const counts = store.counts();
    expect(counts.status).toEqual({ all: 4, active: 1, completed: 1, unfinished: 2 });
    expect(counts.category.archives).toBe(2);
  });

  it('NEW-25 : filtre et compte les terminés dont le fichier a disparu', () => {
    const store = new DownloadsStore();
    store.apply({ type: 'resync', downloads: [snap('1', { status: 'completed' }), snap('2', { status: 'completed' }), snap('3')] });
    // Un identifiant inconnu (retiré entre-temps) n'est pas compté.
    store.setMissing(['2', '9']);
    expect(store.counts().missing).toBe(1);
    expect(store.list({ ...all, missing: true }).map((d) => d.id)).toEqual(['2']);
    expect(store.list(all).map((d) => d.id)).toEqual(['3', '2', '1']);
    store.apply({ type: 'downloadRemoved', id: '2' });
    expect(store.counts().missing).toBe(0);
    expect(store.missing().has('2')).toBe(false);
  });
});
