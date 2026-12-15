import { describe, expect, it } from 'vitest';
import { keptQuality, qualitiesFor } from './qualities';
import type { MediaInfo, MediaQuality, QualityChoice } from './types';

const choice = (quality: MediaQuality): QualityChoice => ({ quality, label: quality });
const mkv = (['best', '2160', '1440', '1080', '720', 'mp3', 'm4a'] as const).map(choice);
const mp4 = (['best', '1080', '720', 'mp3', 'm4a'] as const).map(choice);

describe('qualitiesFor', () => {
  it('suit le format choisi, sinon la liste unique', () => {
    const info: MediaInfo = { title: 't', site: 's', qualities: mp4, qualitiesByFormat: { compatible: mp4, bestQuality: mkv } };
    expect(qualitiesFor(info, 'bestQuality')).toBe(mkv);
    expect(qualitiesFor(info, 'compatible')).toBe(mp4);
    expect(qualitiesFor({ title: 't', site: 's', qualities: mkv }, 'compatible')).toBe(mkv);
  });
});

describe('keptQuality', () => {
  it('garde la qualité présente, descend à la hauteur inférieure sinon', () => {
    expect(keptQuality(mp4, '720')).toBe('720');
    expect(keptQuality(mp4, '2160')).toBe('1080');
    expect(keptQuality(mp4, '1440')).toBe('1080');
    expect(keptQuality(mkv, '1080')).toBe('1080');
  });
  it('revient à la première qualité quand rien ne convient', () => {
    expect(keptQuality([choice('best'), choice('mp3')], '360')).toBe('best');
    expect(keptQuality([choice('mp3')], 'm4a')).toBe('mp3');
    expect(keptQuality([], '720')).toBe('best');
  });
});
