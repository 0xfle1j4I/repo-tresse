import { describe, expect, it } from 'vitest';
import type { DownloadSnapshot, DownloadStatus } from '#lib/types.ts';
import { groupIds, invertedIds, selectionLabel } from './selection.ts';

function snap(id: string, status: DownloadStatus): DownloadSnapshot {
  return {
    id,
    displayName: `fichier-${id}.zip`,
    sourceHost: 'exemple.org',
    unencrypted: false,
    localNetwork: false,
    kind: 'file',
    category: 'archives',
    status,
    saveDir: '/tmp/Tresse/Archives',
    downloadedBytes: 0,
    resumable: true,
    createdAt: '2026-12-03T10:00:00Z',
  };
}

const items = [
  snap('1', 'downloading'),
  snap('2', 'queued'),
  snap('3', 'paused'),
  snap('4', 'failed'),
  snap('5', 'completed'),
  snap('6', 'completed'),
  snap('7', 'retrying'),
];

describe('NEW-26 : sélection par groupe', () => {
  it("choisit les lignes affichées de chaque état, dans l'ordre de la liste", () => {
    const none = new Set<string>();
    expect(groupIds(items, 'active', none)).toEqual(['1', '2', '7']);
    expect(groupIds(items, 'paused', none)).toEqual(['3']);
    expect(groupIds(items, 'failed', none)).toEqual(['4']);
    expect(groupIds(items, 'completed', none)).toEqual(['5', '6']);
    expect(groupIds(items, 'missing', none)).toEqual([]);
  });

  it('les fichiers absents sont des terminés repérés par le service', () => {
    expect(groupIds(items, 'missing', new Set(['6', 'absent-de-la-liste']))).toEqual(['6']);
  });

  it("inverse la sélection sans sortir de ce qui est affiché", () => {
    expect(invertedIds(items, new Set(['1', '5', 'cache']))).toEqual(['2', '3', '4', '6', '7']);
    expect(invertedIds(items, new Set())).toHaveLength(items.length);
    expect(invertedIds([], new Set(['1']))).toEqual([]);
  });

  it('dit combien de lignes sont choisies', () => {
    expect(selectionLabel(0, 12)).toBe('12 éléments');
    expect(selectionLabel(0, 1)).toBe('1 élément');
    expect(selectionLabel(1, 4)).toBe('1 sélectionné sur 4');
    expect(selectionLabel(3, 12)).toBe('3 sélectionnés sur 12');
  });
});
