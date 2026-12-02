import { Channel, invoke } from '@tauri-apps/api/core';
import type { BackendEvent } from '#lib/types.ts';
import type { Transport } from './transport';

/** Transport réel : commandes Tauri et canal d'événements (Channel, ordonné, conçu pour le débit). */
export const tauriTransport: Transport = {
  call: <T>(command: string, args?: Record<string, unknown>) => invoke<T>(command, args),
  async subscribe(onEvent) {
    const channel = new Channel<BackendEvent>();
    channel.onmessage = onEvent;
    await invoke('subscribe', { channel });
  },
};
