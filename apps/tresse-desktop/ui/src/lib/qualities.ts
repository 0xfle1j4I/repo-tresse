// Qualités proposées par la fenêtre vidéo selon le format choisi (MP4 compatible ou MKV).
import type { Compatibility, MediaInfo, MediaQuality, QualityChoice } from '#lib/types.ts';

/** Qualités et tailles du format choisi ; ancien backend sans `qualitiesByFormat` : la liste unique. */
export function qualitiesFor(info: MediaInfo, compatibility: Compatibility): QualityChoice[] {
  return info.qualitiesByFormat?.[compatibility] ?? info.qualities;
}

/**
 * Qualité gardée quand la liste change (autre format, analyse terminée) : la même si elle y est,
 * sinon la plus grande hauteur en dessous (4K -> 1080p en MP4), sinon la première de la liste.
 */
export function keptQuality(list: readonly QualityChoice[], quality: MediaQuality): MediaQuality {
  if (list.some((q) => q.quality === quality)) return quality;
  const height = Number(quality);
  if (Number.isInteger(height)) {
    const lower = list.find((q) => Number.isInteger(Number(q.quality)) && Number(q.quality) < height);
    if (lower) return lower.quality;
  }
  return list[0]?.quality ?? 'best';
}
