<script lang="ts">
  // Fenêtre vidéo ouverte par le navigateur (UI-13) : ses données sont remises une seule fois par le
  // backend (`takeWindowPayload`) ; recharger la fenêtre ne les rend pas une seconde fois.
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import Button from '#lib/components/Button.svelte';
  import MediaChooser from '#lib/components/MediaChooser.svelte';
  import Window from '#lib/components/Window.svelte';
  import { app, loadBasics } from '#lib/stores/app.svelte.ts';
  import type { DownloadSnapshot, WindowPayload } from '#lib/types.ts';
  import { closeWindow, trackAlone } from '#lib/windows.ts';

  type MediaPayload = Extract<WindowPayload, { type: 'media' }>;

  let payload = $state<MediaPayload | null>(null);
  let waiting = $state(true);

  onMount(() => {
    void start();
  });

  /** Réglages d'abord : ils donnent la qualité et le format proposés. */
  async function start(): Promise<void> {
    try {
      if (!(await loadBasics())) return;
      const received = await api.takeWindowPayload();
      if (received?.type === 'media') payload = received;
    } catch (error) {
      app.problem = toApiError(error).message;
    } finally {
      waiting = false;
    }
  }

  async function finish(added: DownloadSnapshot[]): Promise<void> {
    await trackAlone(added, 'now');
    await closeWindow();
  }
</script>

{#if payload}
  <MediaChooser url={payload.url} pageTitle={payload.pageTitle} suggestedName={payload.suggestedName} oncancel={closeWindow} ondone={finish} />
{:else}
  <Window title="Télécharger une vidéo" onescape={closeWindow}>
    {#if waiting}
      <p class="discret" role="status">Chargement...</p>
    {:else if !app.problem}
      <p class="discret">Cette fenêtre n'a plus de vidéo à proposer : relancez le téléchargement depuis le navigateur.</p>
    {/if}
    {#snippet actions()}
      <Button onclick={closeWindow}>Fermer</Button>
    {/snippet}
  </Window>
{/if}

<style>
  .discret {
    margin: 0;
    color: var(--texte-discret);
  }
</style>
