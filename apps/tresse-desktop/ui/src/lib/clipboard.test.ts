import { afterEach, describe, expect, it, vi } from 'vitest';
import { copyText } from './clipboard';

/** Presse-papiers factice : refuse les `refusals` premières écritures, garde la dernière acceptée. */
function fakeClipboard(refusals: number): { written: string[] } {
  const state = { written: [] as string[] };
  let left = refusals;
  vi.stubGlobal('navigator', {
    clipboard: {
      writeText: (text: string) => {
        if (left > 0) {
          left -= 1;
          return Promise.reject(new DOMException('Document is not focused.', 'NotAllowedError'));
        }
        state.written.push(text);
        return Promise.resolve();
      },
    },
  });
  return state;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('copyText', () => {
  it('copie directement quand la page a le focus', async () => {
    const clipboard = fakeClipboard(0);
    const refocus = vi.fn(() => Promise.resolve());
    expect(await copyText('edge://extensions', refocus)).toBe(true);
    expect(clipboard.written).toEqual(['edge://extensions']);
    expect(refocus).not.toHaveBeenCalled();
  });
  it('reprend le focus puis réessaie une fois (premier clic dans une fenêtre rappelée)', async () => {
    const clipboard = fakeClipboard(1);
    const refocus = vi.fn(() => Promise.resolve());
    expect(await copyText('C:\\Tresse\\extension\\chromium', refocus)).toBe(true);
    expect(refocus).toHaveBeenCalledTimes(1);
    expect(clipboard.written).toEqual(['C:\\Tresse\\extension\\chromium']);
  });
  it('renonce après un seul nouvel essai', async () => {
    const clipboard = fakeClipboard(5);
    const refocus = vi.fn(() => Promise.resolve());
    expect(await copyText('x', refocus)).toBe(false);
    expect(refocus).toHaveBeenCalledTimes(1);
    expect(clipboard.written).toEqual([]);
  });
  it('focus refusé ou presse-papiers absent : faux, sans exception', async () => {
    fakeClipboard(1);
    expect(await copyText('x', () => Promise.reject(new Error('permission absente')))).toBe(false);
    vi.stubGlobal('navigator', {});
    expect(await copyText('x', () => Promise.resolve())).toBe(false);
  });
});
