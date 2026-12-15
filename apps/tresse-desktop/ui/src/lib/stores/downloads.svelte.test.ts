// Réactivité du store (runes) : un tick de progression ne reparcourt pas la liste (tâche 22).
import { describe, expect, it } from 'vitest';
import type { DownloadSnapshot } from '#lib/types.ts';
import { DownloadsStore } from './downloads.svelte';

function snap(id: string, minute: number, over: Partial<DownloadSnapshot> = {}): DownloadSnapshot {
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
    createdAt: `2026-11-30T10:${String(minute).padStart(2, '0')}:00Z`,
    ...over,
  };
}

const all = { status: 'all', category: null, search: '' } as const;

/** Laisse le runtime client appliquer les effets en attente (`flushSync` du paquet `svelte` est
 *  résolu par Node vers la version serveur, où il ne fait rien). */
const settle = (): Promise<void> => new Promise((done) => setTimeout(done, 0));

describe('DownloadsStore (réactivité)', () => {
  it('un tick de progression ne recalcule ni la liste ni les compteurs, seulement le détail', async () => {
    const store = new DownloadsStore();
    store.apply({ type: 'resync', downloads: [snap('a', 1), snap('b', 2, { status: 'completed' })] });
    const runs = { list: 0, counts: 0, detail: 0, summary: 0 };
    const stop = $effect.root(() => {
      const list = $derived.by(() => (runs.list += 1, store.list(all)));
      const counts = $derived.by(() => (runs.counts += 1, store.counts()));
      const detail = $derived.by(() => (runs.detail += 1, store.get('a')));
      const summary = $derived.by(() => (runs.summary += 1, store.summary()));
      $effect(() => {
        void [list, counts, detail, summary];
      });
    });
    await settle();
    store.apply({ type: 'progress', items: [{ id: 'a', downloadedBytes: 10, speedBytesPerSecond: 5 }] });
    await settle();
    expect(runs).toEqual({ list: 1, counts: 1, detail: 2, summary: 2 });
    expect(store.get('a')?.downloadedBytes).toBe(10);
    expect(store.summary()).toEqual({ active: 1, speed: 5 });
    store.apply({ type: 'downloadChanged', download: snap('a', 1, { status: 'completed', downloadedBytes: 10 }) });
    await settle();
    expect(runs.list).toBe(2);
    expect(store.summary()).toEqual({ active: 0, speed: 0 });
    stop();
  });

  it("un ajout prend sa place dans l'ordre, du plus récent au plus ancien", () => {
    const store = new DownloadsStore();
    store.apply({ type: 'resync', downloads: [snap('a', 1), snap('c', 3), snap('e', 5)] });
    store.apply({ type: 'downloadAdded', download: snap('d', 4) });
    store.apply({ type: 'downloadAdded', download: snap('f', 6) });
    store.apply({ type: 'downloadAdded', download: snap('0', 0) });
    store.apply({ type: 'downloadAdded', download: snap('b', 3) });
    expect(store.list(all).map((d) => d.id)).toEqual(['f', 'e', 'd', 'c', 'b', 'a', '0']);
  });
});
