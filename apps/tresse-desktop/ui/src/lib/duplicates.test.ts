import { describe, expect, it } from 'vitest';
import { duplicateNote, planAdditions } from './duplicates';
import type { DownloadSnapshot, DownloadStatus, FoundDownload } from './types';

function found(url: string, status: DownloadStatus): FoundDownload {
  const download = { id: url, status } as unknown as DownloadSnapshot;
  return { url, download };
}

const URLS = ['https://a.org/pause', 'https://a.org/echec', 'https://a.org/cours', 'https://a.org/fini', 'https://a.org/neuf'];
const FOUND = [found(URLS[0]!, 'paused'), found(URLS[1]!, 'failed'), found(URLS[2]!, 'downloading'), found(URLS[3]!, 'completed')];

describe('planAdditions', () => {
  it('reprend les inachevés, garde ceux en cours, refait une copie des terminés', () => {
    const plan = planAdditions(URLS, FOUND, 'now');
    expect(plan.add).toEqual(['https://a.org/fini', 'https://a.org/neuf']);
    expect(plan.resume.map((d) => d.id)).toEqual(['https://a.org/pause', 'https://a.org/echec']);
    expect(plan.keep.map((d) => d.id)).toEqual(['https://a.org/cours']);
    expect(plan.copies).toBe(1);
  });
  it('ajout "En pause" : rien n\'est relancé', () => {
    const plan = planAdditions(URLS, FOUND, 'paused');
    expect(plan.resume).toEqual([]);
    expect(plan.keep).toHaveLength(3);
  });
  it('rien de connu : tout est ajouté, sans note', () => {
    const plan = planAdditions(URLS, [], 'now');
    expect(plan.add).toEqual(URLS);
    expect(duplicateNote(plan)).toBe('');
  });
});

describe('duplicateNote', () => {
  it('dit ce qui sera repris et ce qui sera copié', () => {
    expect(duplicateNote(planAdditions(URLS, FOUND, 'now'))).toBe(
      "2 en pause ou en échec : reprise au lieu d'un doublon ; 1 déjà dans la liste : pas de doublon ; 1 déjà téléchargée : nouvelle copie",
    );
  });
});
