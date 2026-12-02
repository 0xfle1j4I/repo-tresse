import { beforeEach, describe, expect, it, vi } from 'vitest';

const { openWindow } = vi.hoisted(() => ({ openWindow: vi.fn(async () => undefined) }));
vi.mock('#lib/api/client.ts', () => ({
  api: { openWindow },
  toApiError: (error: unknown) => error,
}));

import { app } from '#lib/stores/app.svelte.ts';
import type { DownloadSnapshot, Settings } from '#lib/types.ts';
import { trackAlone } from '#lib/windows.ts';

function download(status: DownloadSnapshot['status']): DownloadSnapshot {
  return { id: 'd1', status } as DownloadSnapshot;
}

describe('trackAlone', () => {
  beforeEach(() => {
    openWindow.mockClear();
    app.settings = { showProgressWindow: true, showCompletedWindow: true } as Settings;
  });

  it("ouvre le suivi d'un téléchargement lancé seul", async () => {
    await trackAlone([download('downloading')], 'now');
    expect(openWindow).toHaveBeenCalledWith({ kind: 'suivi', id: 'd1' });
  });

  it('ouvre directement "Terminé" pour une capture finie avant la confirmation', async () => {
    await trackAlone([download('completed')], 'now');
    expect(openWindow).toHaveBeenCalledWith({ kind: 'termine', id: 'd1' });
  });

  it('respecte le réglage de la fenêtre "Terminé"', async () => {
    app.settings = { showProgressWindow: true, showCompletedWindow: false } as Settings;
    await trackAlone([download('completed')], 'now');
    expect(openWindow).not.toHaveBeenCalled();
  });

  it("n'ouvre rien pour un lot ou un ajout en pause", async () => {
    await trackAlone([download('downloading'), { ...download('queued'), id: 'd2' }], 'now');
    await trackAlone([download('paused')], 'paused');
    expect(openWindow).not.toHaveBeenCalled();
  });
});
