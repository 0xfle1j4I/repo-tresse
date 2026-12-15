import { describe, expect, it } from 'vitest';
import { cleanFontName, DEFAULT_APPEARANCE, fontStack, parseAppearance, sameAppearance } from './appearance';

describe('cleanFontName', () => {
  it('garde un nom de police ordinaire, espaces resserrés', () => {
    expect(cleanFontName('  DejaVu   Serif ')).toBe('DejaVu Serif');
    expect(cleanFontName('Noto Sans CJK-JP')).toBe('Noto Sans CJK-JP');
    expect(cleanFontName('Écriture 2')).toBe('Écriture 2');
  });
  it('refuse ce qui sortirait de la chaîne CSS', () => {
    expect(cleanFontName('Inter", serif; color: red')).toBeNull();
    expect(cleanFontName('a\\b')).toBeNull();
    expect(cleanFontName('')).toBeNull();
    expect(cleanFontName('x'.repeat(65))).toBeNull();
  });
});

describe('parseAppearance', () => {
  it('reprend une préférence enregistrée', () => {
    const saved = { font: 'autre', customFont: 'Inter', size: 110, density: 'compacte' };
    expect(parseAppearance(JSON.stringify(saved))).toEqual(saved);
  });
  it('remplace par défaut tout champ absent ou invalide', () => {
    expect(parseAppearance(null)).toEqual(DEFAULT_APPEARANCE);
    expect(parseAppearance('pas du json')).toEqual(DEFAULT_APPEARANCE);
    expect(parseAppearance('[1, 2]')).toEqual({ ...DEFAULT_APPEARANCE });
    expect(parseAppearance(JSON.stringify({ size: 300, density: 'large', font: 'comic' }))).toEqual(DEFAULT_APPEARANCE);
    expect(parseAppearance('x'.repeat(2000))).toEqual(DEFAULT_APPEARANCE);
  });
  it('"autre" sans nom valable revient à la police de Tresse', () => {
    expect(parseAppearance(JSON.stringify({ font: 'autre', customFont: 'a;b' })).font).toBe('tresse');
  });
});

describe('fontStack', () => {
  it('rien pour la police de Tresse, une pile de secours sinon', () => {
    expect(fontStack(DEFAULT_APPEARANCE)).toBeNull();
    expect(fontStack({ ...DEFAULT_APPEARANCE, font: 'systeme' })).toContain('system-ui');
    expect(fontStack({ ...DEFAULT_APPEARANCE, font: 'autre', customFont: 'Inter' })).toBe(`"Inter", 'Bricolage Grotesque Variable', system-ui, sans-serif`);
    expect(fontStack({ ...DEFAULT_APPEARANCE, font: 'autre', customFont: '' })).toBeNull();
  });
});

describe('sameAppearance', () => {
  it('compare champ par champ', () => {
    expect(sameAppearance(DEFAULT_APPEARANCE, { ...DEFAULT_APPEARANCE })).toBe(true);
    expect(sameAppearance(DEFAULT_APPEARANCE, { ...DEFAULT_APPEARANCE, size: 90 })).toBe(false);
  });
});
