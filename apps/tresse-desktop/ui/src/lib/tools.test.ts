import { describe, expect, it } from 'vitest';
import { nextTools } from './tools';

const event = (index: number, downloaded: number, total?: number) =>
  ({ type: 'toolsProgress', component: 'Deno', index, count: 3, downloaded, ...(total === undefined ? {} : { total }) }) as const;

describe('nextTools', () => {
  it('garde la progression du composant en cours', () => {
    expect(nextTools(event(2, 12, 45))).toEqual({ component: 'Deno', index: 2, count: 3, downloaded: 12, total: 45 });
    expect(nextTools(event(3, 5))).toEqual({ component: 'Deno', index: 3, count: 3, downloaded: 5 });
  });
  it("un composant complet qui n'est pas le dernier : l'installation continue", () => {
    expect(nextTools(event(1, 45, 45))).not.toBeNull();
  });
  it("s'efface quand le dernier composant est complet", () => {
    expect(nextTools(event(3, 80, 80))).toBeNull();
  });
});
