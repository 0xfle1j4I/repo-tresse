import { describe, expect, it } from 'vitest';
import { nextOccurrence, scheduleLabel, timeValue } from './schedule';

const now = new Date(2026, 11, 14, 21, 30);

describe('nextOccurrence', () => {
  it("aujourd'hui si l'heure est à venir, demain sinon", () => {
    expect(nextOccurrence('22:00', now)).toEqual(new Date(2026, 11, 14, 22, 0));
    expect(nextOccurrence('02:00', now)).toEqual(new Date(2026, 11, 15, 2, 0));
    expect(nextOccurrence('21:30', now)).toEqual(new Date(2026, 11, 15, 21, 30));
  });
  it('passe au mois suivant', () => {
    expect(nextOccurrence('08:00', new Date(2026, 11, 31, 23, 0))).toEqual(new Date(2027, 0, 1, 8, 0));
  });
  it('refuse une heure illisible', () => {
    for (const bad of ['', '7:00', '24:00', '12:60', 'midi']) expect(nextOccurrence(bad, now)).toBeNull();
  });
});

describe('scheduleLabel', () => {
  it("l'heure, avec le jour s'il n'est pas aujourd'hui", () => {
    expect(scheduleLabel(new Date(2026, 11, 14, 22, 0).toISOString(), now)).toBe('22:00');
    expect(scheduleLabel(new Date(2026, 11, 15, 2, 5).toISOString(), now)).toBe('demain 02:05');
    expect(scheduleLabel(new Date(2026, 11, 17, 9, 0).toISOString(), now)).toBe('jeudi 09:00');
    expect(scheduleLabel(undefined, now)).toBe('');
    expect(scheduleLabel('pas une date', now)).toBe('');
  });
});

describe('timeValue', () => {
  it('HH:MM sur deux chiffres', () => {
    expect(timeValue(new Date(2026, 0, 1, 7, 5))).toBe('07:05');
  });
});
