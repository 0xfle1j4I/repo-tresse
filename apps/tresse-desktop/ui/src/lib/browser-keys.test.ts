import { describe, expect, it } from 'vitest';
import { holdBrowserShortcuts, isBrowserShortcut } from './browser-keys';

const stroke = (key: string, mods: { ctrl?: boolean; meta?: boolean; alt?: boolean } = {}) => ({
  key,
  ctrlKey: mods.ctrl ?? false,
  metaKey: mods.meta ?? false,
  altKey: mods.alt ?? false,
});

describe('isBrowserShortcut', () => {
  it('recharger, imprimer, enregistrer, rechercher dans la page', () => {
    for (const key of ['r', 'R', 'p', 's', 'u', 'f', 'g']) expect(isBrowserShortcut(stroke(key, { ctrl: true }))).toBe(true);
    for (const key of ['F5', 'F3', 'BrowserBack', 'BrowserForward', 'BrowserRefresh']) expect(isBrowserShortcut(stroke(key))).toBe(true);
    expect(isBrowserShortcut(stroke('p', { meta: true }))).toBe(true);
  });
  it('page précédente ou suivante', () => {
    expect(isBrowserShortcut(stroke('ArrowLeft', { alt: true }))).toBe(true);
    expect(isBrowserShortcut(stroke('ArrowRight', { alt: true }))).toBe(true);
    expect(isBrowserShortcut(stroke('ArrowLeft'))).toBe(false);
  });
  it("laisse les raccourcis de Tresse et la saisie", () => {
    for (const key of ['n', 'a', 'v', 'c', 'x', 'z', 'Enter']) expect(isBrowserShortcut(stroke(key, { ctrl: true }))).toBe(false);
    for (const key of ['r', 'p', 'f', 'Escape', 'Delete', ' ', 'F2']) expect(isBrowserShortcut(stroke(key))).toBe(false);
    expect(isBrowserShortcut(stroke('p', { ctrl: true, alt: true }))).toBe(false);
  });
});

// Node n'a pas KeyboardEvent : un Event annulable portant les champs lus.
const keydown = (key: string, ctrl = false) =>
  Object.assign(new Event('keydown', { cancelable: true }), { key, ctrlKey: ctrl, metaKey: false, altKey: false });

describe('holdBrowserShortcuts', () => {
  it('annule le geste du navigateur sans retenir la touche, puis se retire', () => {
    const target = new EventTarget();
    const stop = holdBrowserShortcuts(target as unknown as Window);
    let seen = 0;
    target.addEventListener('keydown', () => seen++);
    const f5 = keydown('F5');
    target.dispatchEvent(f5);
    expect(f5.defaultPrevented).toBe(true);
    const ctrlN = keydown('n', true);
    target.dispatchEvent(ctrlN);
    expect(ctrlN.defaultPrevented).toBe(false);
    expect(seen).toBe(2);
    stop();
    const later = keydown('F5');
    target.dispatchEvent(later);
    expect(later.defaultPrevented).toBe(false);
  });
});
