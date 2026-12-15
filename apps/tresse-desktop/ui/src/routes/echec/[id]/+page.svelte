<script lang="ts">
  // Alerte d'échec (UI-03) : nature, message du serveur, tentatives, ce qui est conservé, conseil,
  // "Réessayer" (qui reprend là où le téléchargement s'est arrêté quand le serveur le permet).
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import Button from '#lib/components/Button.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import Window from '#lib/components/Window.svelte';
  import { formatBytes, plainText } from '#lib/format.ts';
  import { FAILURE_ADVICE, FAILURE_LABELS } from '#lib/labels.ts';
  import { app, loadBasics, loadDownload } from '#lib/stores/app.svelte.ts';
  import type { DownloadSnapshot } from '#lib/types.ts';
  import { closeWindow, trackAlone } from '#lib/windows.ts';
  import type { PageProps } from './$types';

  let { params }: PageProps = $props();

  let download = $state<DownloadSnapshot | null>(null);
  let loaded = $state(false);
  let busy = $state(false);
  let notice = $state<string | null>(null);

  const failure = $derived(download?.failure);

  onMount(() => {
    void start();
  });

  async function start(): Promise<void> {
    if (!(await loadBasics())) return;
    download = await loadDownload(params.id);
    loaded = true;
  }

  async function retry(): Promise<void> {
    if (!download || busy) return;
    busy = true;
    notice = null;
    try {
      const restarted = await api.start(download.id);
      await trackAlone([restarted], 'now');
      await closeWindow();
    } catch (error) {
      notice = toApiError(error).message;
      busy = false;
    }
  }

  /** "Ne plus afficher les alertes d'échec" : appliqué tout de suite (réglage `showFailureWindow`). */
  async function setHidden(hidden: boolean): Promise<void> {
    if (!app.settings) return;
    try {
      app.settings = await api.updateSettings({ ...app.settings, showFailureWindow: !hidden });
    } catch (error) {
      notice = toApiError(error).message;
    }
  }
</script>

<Window title="Échec du téléchargement" subtitle={download?.displayName} onescape={closeWindow}>
  {#if download && failure}
    <div class="nature" role="alert">
      <span class="marque" aria-hidden="true"><Icon name="alerte" size={22} /></span>
      <div class="textes">
        <p class="titre">{FAILURE_LABELS[failure.kind]}</p>
        <p>{failure.message}</p>
      </div>
    </div>

    {#if failure.serverDetail}
      <div class="champ">
        <span class="libelle">Message du serveur</span>
        <p class="serveur mono">{plainText(failure.serverDetail, 1000)}</p>
      </div>
    {/if}

    <dl class="details">
      <div><dt>Site</dt><dd>{download.sourceHost}</dd></div>
      <div><dt>Tentatives</dt><dd>{failure.attempts}</dd></div>
      <div>
        <dt>Conservé</dt>
        <dd>
          {#if failure.keptBytes > 0 && download.resumable}
            {formatBytes(failure.keptBytes)}, repris au prochain essai
          {:else if failure.keptBytes > 0}
            {formatBytes(failure.keptBytes)}, à refaire (reprise impossible)
          {:else}
            rien encore
          {/if}
        </dd>
      </div>
    </dl>

    <p class="conseil"><Icon name="info" /> <span>{FAILURE_ADVICE[failure.kind]}</span></p>

    <label class="case">
      <input type="checkbox" checked={app.settings?.showFailureWindow === false} onchange={(e) => setHidden(e.currentTarget.checked)} />
      Ne plus afficher les alertes d'échec
    </label>
  {:else if download}
    <p class="discret">Plus en échec.</p>
  {:else if loaded}
    <p class="discret">Retiré de la liste.</p>
  {:else}
    <p class="discret" role="status">Chargement...</p>
  {/if}
  {#if notice}
    <p class="erreur" role="alert"><Icon name="alerte" /> <span>{notice}</span></p>
  {/if}

  {#snippet actions()}
    <Button onclick={closeWindow}>Fermer</Button>
    {#if download?.status === 'failed'}
      <Button variant="principal" icon="reprendre" disabled={busy} onclick={retry}>Réessayer</Button>
    {/if}
  {/snippet}
</Window>

<style>
  .nature {
    display: flex;
    gap: 14px;
    padding: 14px;
    border: 1px solid var(--erreur);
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
    background: var(--erreur);
    color: var(--fond);
  }
  .textes {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .textes p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .titre {
    font-weight: 600;
    color: var(--erreur);
  }
  .champ {
    display: grid;
    gap: 4px;
  }
  .serveur {
    margin: 0;
    padding: 8px 10px;
    font-size: 12px;
    border: 1px solid var(--separateur);
    border-radius: var(--rayon-champ);
    background: var(--surface);
    color: var(--texte-doux);
    overflow-wrap: anywhere;
  }
  .details {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 10px 16px;
    margin: 0;
  }
  .details div {
    display: grid;
    align-content: start;
    gap: 2px;
  }
  dt {
    font-size: 12px;
    line-height: 16px;
    color: var(--texte-discret);
  }
  dd {
    margin: 0;
    font-weight: 500;
  }
  .conseil,
  .erreur {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
  }
  .conseil {
    color: var(--texte-doux);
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
  .discret {
    margin: 0;
    color: var(--texte-discret);
  }
</style>
