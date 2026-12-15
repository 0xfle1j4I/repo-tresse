<script lang="ts">
  // "Téléchargement terminé" (UI-02) : Ouvrir, Ouvrir le dossier, "Ne plus afficher cette fenêtre".
  // Un programme ne se lance qu'après confirmation (NEW-16, le backend la redemande aussi).
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import Button from '#lib/components/Button.svelte';
  import Dialog from '#lib/components/Dialog.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import Window from '#lib/components/Window.svelte';
  import { formatBytes, formatDate } from '#lib/format.ts';
  import { CATEGORY_LABELS, isExecutable } from '#lib/labels.ts';
  import { app, loadBasics, loadDownload } from '#lib/stores/app.svelte.ts';
  import type { DownloadSnapshot } from '#lib/types.ts';
  import { closeWindow } from '#lib/windows.ts';
  import type { PageProps } from './$types';

  let { params }: PageProps = $props();

  let download = $state<DownloadSnapshot | null>(null);
  let loaded = $state(false);
  let notice = $state<string | null>(null);
  let execOpen = $state(false);

  onMount(() => {
    void start();
  });

  async function start(): Promise<void> {
    if (!(await loadBasics())) return;
    download = await loadDownload(params.id);
    loaded = true;
  }

  async function open(confirmed: boolean): Promise<void> {
    if (!download) return;
    execOpen = false;
    if (!confirmed && isExecutable(download)) {
      execOpen = true;
      return;
    }
    notice = null;
    try {
      await api.openFile({ id: download.id, ...(confirmed ? { confirmation: 'executableConfirmed' as const } : {}) });
      await closeWindow();
    } catch (error) {
      const problem = toApiError(error);
      if (problem.code === 'confirmationRequired') execOpen = true;
      else notice = problem.message;
    }
  }

  async function openFolder(): Promise<void> {
    if (!download) return;
    notice = null;
    try {
      await api.openFolder({ id: download.id });
    } catch (error) {
      notice = toApiError(error).message;
    }
  }

  /** "Ne plus afficher" : appliqué tout de suite (réglage `showCompletedWindow`). */
  async function setHidden(hidden: boolean): Promise<void> {
    if (!app.settings) return;
    try {
      app.settings = await api.updateSettings({ ...app.settings, showCompletedWindow: !hidden });
    } catch (error) {
      notice = toApiError(error).message;
    }
  }
</script>

<Window title="Téléchargement terminé" onescape={closeWindow}>
  {#if download}
    <div class="carte">
      <span class="marque" aria-hidden="true"><Icon name="coche" size={22} /></span>
      <div class="textes">
        <p class="nom">{download.displayName}</p>
        <p class="discret">
          {download.totalBytes === undefined ? formatBytes(download.downloadedBytes) : formatBytes(download.totalBytes)} · {CATEGORY_LABELS[download.category]} · depuis
          {download.sourceHost}{download.completedAt ? ` · ${formatDate(download.completedAt)}` : ''}
        </p>
      </div>
    </div>
    <p class="dossier"><span class="libelle">Dossier</span> <span class="mono">{download.saveDir}</span></p>
    {#if isExecutable(download)}
      <p class="attention"><Icon name="alerte" /> <span>Programme : Tresse demandera confirmation avant de le lancer.</span></p>
    {/if}
    <label class="case">
      <input type="checkbox" checked={app.settings?.showCompletedWindow === false} onchange={(e) => setHidden(e.currentTarget.checked)} />
      Ne plus afficher cette fenêtre
    </label>
    {#if notice}
      <p class="erreur" role="alert"><Icon name="alerte" /> <span>{notice}</span></p>
    {/if}
  {:else if loaded}
    <p class="discret">Retiré de la liste.</p>
  {:else}
    <p class="discret" role="status">Chargement...</p>
  {/if}

  {#snippet note()}
    {#if download}<Button variant="discret" icon="dossier" onclick={openFolder}>Ouvrir le dossier</Button>{/if}
  {/snippet}
  {#snippet actions()}
    <Button onclick={closeWindow}>Fermer</Button>
    {#if download}
      <Button variant="principal" icon="ouvrir" onclick={() => open(false)}>Ouvrir</Button>
    {/if}
  {/snippet}
</Window>

<Dialog bind:open={execOpen} title="Lancer ce programme ?">
  <p class="nom">{download?.displayName}</p>
  <p>Programme venu de {download?.sourceHost} : lancez-le seulement si vous faites confiance à ce site.</p>
  {#snippet actions()}
    <Button onclick={() => (execOpen = false)}>Annuler</Button>
    <Button variant="danger" icon="ouvrir" onclick={() => open(true)}>Lancer</Button>
  {/snippet}
</Dialog>

<style>
  .carte {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px;
    border: 1px solid var(--separateur);
    border-radius: var(--rayon-carte);
    background: var(--surface);
  }
  .marque {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 50%;
    background: var(--succes);
    color: var(--fond);
  }
  .textes {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .nom {
    margin: 0;
    font-weight: 600;
    color: var(--texte);
    overflow-wrap: anywhere;
  }
  .discret {
    margin: 0;
    color: var(--texte-discret);
    font-size: 13px;
  }
  .dossier {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .dossier .mono {
    font-size: 12px;
    color: var(--texte-doux);
  }
  .attention,
  .erreur {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
  }
  .attention {
    color: var(--attention);
  }
  .erreur {
    color: var(--erreur);
  }
  .case {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .case input {
    min-height: 0;
  }
</style>
