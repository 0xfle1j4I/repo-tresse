import { describe, expect, it } from 'vitest';
import {
  countLabel,
  formatBytes,
  formatCountdown,
  formatDate,
  formatFullDate,
  formatDuration,
  formatPercent,
  formatSpeed,
  fraction,
  plainText,
} from './format';

describe('formatBytes', () => {
  it('écrit les tailles avec une virgule et la bonne unité', () => {
    expect(formatBytes(0)).toBe('0 o');
    expect(formatBytes(812)).toBe('812 o');
    expect(formatBytes(2.1 * 1024 * 1024)).toBe('2,1 Mo');
    expect(formatBytes(3994 * 1024 * 1024)).toBe('3,9 Go');
    expect(formatBytes(512 * 1024 * 1024)).toBe('512 Mo');
  });
  it('refuse les valeurs absurdes sans planter', () => {
    expect(formatBytes(-1)).toBe('?');
    expect(formatBytes(Number.NaN)).toBe('?');
  });
});

describe('formatSpeed et formatDuration', () => {
  it('écrit vitesses et durées restantes', () => {
    expect(formatSpeed(48.2 * 1024 * 1024)).toBe('48,2 Mo/s');
    expect(formatSpeed(undefined)).toBe('-');
    expect(formatDuration(42)).toBe('0:42');
    expect(formatDuration(725)).toBe('12:05');
    expect(formatDuration(3900)).toBe('1 h 05');
    expect(formatDuration(90_000)).toBe("plus d'un jour");
    expect(formatDuration(undefined)).toBe('-');
  });
});

describe('formatPercent et fraction', () => {
  it('bornent entre 0 et 100 %', () => {
    expect(formatPercent(50, 200)).toBe('25 %');
    expect(formatPercent(300, 200)).toBe('100 %');
    expect(formatPercent(10, undefined)).toBe('');
    expect(fraction(10, 0)).toBe(0);
    expect(fraction(5, 10)).toBe(0.5);
  });
});

describe('formatDate et formatCountdown', () => {
  it("date courte comme IDM : l'heure aujourd'hui, Hier, le jour, puis la date", () => {
    const now = new Date(2026, 10, 30, 15, 0);
    expect(formatDate(new Date(2026, 10, 30, 14, 5).toISOString(), now)).toBe('14:05');
    expect(formatDate(new Date(2026, 10, 30, 0, 0).toISOString(), now)).toBe('00:00');
    expect(formatDate(new Date(2026, 10, 29, 23, 59).toISOString(), now)).toBe('Hier');
    expect(formatDate(new Date(2026, 10, 28, 9, 12).toISOString(), now)).toBe('28 nov.');
    expect(formatDate(new Date(2026, 0, 3, 9, 12).toISOString(), now)).toBe('3 janv.');
    expect(formatDate(new Date(2025, 10, 28, 9, 12).toISOString(), now)).toBe('28/11/2025');
    expect(formatDate(new Date(2026, 0, 1, 10, 0).toISOString(), new Date(2026, 0, 2, 8, 0))).toBe('Hier');
    expect(formatDate(new Date(2025, 11, 31, 10, 0).toISOString(), new Date(2026, 0, 1, 8, 0))).toBe('Hier');
    expect(formatDate('pas une date', now)).toBe('');
    expect(formatFullDate(new Date(2026, 11, 2, 14, 5).toISOString())).toBe('mercredi 2 décembre 2026 à 14:05');
  });
  it("compte à rebours d'une nouvelle tentative", () => {
    const now = Date.UTC(2026, 10, 30, 12, 0, 0);
    expect(formatCountdown(new Date(now + 20_000).toISOString(), now)).toBe('dans 20 s');
    expect(formatCountdown(new Date(now + 125_000).toISOString(), now)).toBe('dans 3 min');
    expect(formatCountdown(new Date(now - 1000).toISOString(), now)).toBe('maintenant');
  });
});

describe('countLabel', () => {
  it('accorde au pluriel à partir de 2', () => {
    expect(countLabel(0, 'vidéo', 'vidéos')).toBe('0 vidéo');
    expect(countLabel(1, 'vidéo', 'vidéos')).toBe('1 vidéo');
    expect(countLabel(3, 'vidéo', 'vidéos')).toBe('3 vidéos');
  });
});

describe('plainText', () => {
  it('retire les caractères de direction qui maquillent une extension', () => {
    expect(plainText('rapport\u202Efdp.exe')).toBe('rapportfdp.exe');
    expect(plainText('\u2067nom\u2069 \u200Fici')).toBe('nom ici');
  });
  it('resserre les espaces et retire les caractères de contrôle', () => {
    expect(plainText('  a\u0000b\n\tc  ')).toBe('ab c');
    expect(plainText(undefined)).toBe('');
  });
  it('coupe un texte trop long sans casser un caractère', () => {
    expect(plainText('abcdefghij', 6)).toBe('abc...');
    expect(plainText('\u{1F600}'.repeat(10), 5)).toBe('\u{1F600}\u{1F600}...');
  });
});
