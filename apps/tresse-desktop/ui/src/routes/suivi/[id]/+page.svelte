<script lang="ts">
  // Fenêtre de suivi (UI-01) : progression par segment, vitesse, temps restant, reprise possible,
  // Pause/Reprendre, Ouvrir le dossier, Masquer. À la fin, le backend la remplace par "Terminé".
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import Button from '#lib/components/Button.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import SegmentBar from '#lib/components/SegmentBar.svelte';
  import StatusPill from '#lib/components/StatusPill.svelte';
  import Window from '#lib/components/Window.svelte';
  import { countLabel, formatBytes, formatDuration, formatPercent, formatSpeed } from '#lib/format.ts';
  import { FAILURE_ADVICE, FAILURE_LABELS } from '#lib/labels.ts';
  import { connect, downloads, loadBasics, loadDownload } from '#lib/stores/app.svelte.ts';
  import { closeWindow } from '#lib/windows.ts';
  import type { PageProps } from './$types';

  let { params }: PageProps = $props();

  let loaded = $state(false);
  let notice = $state<string | null>(null);
  let now = $state(Date.now());

  const download = $derived(downloads.get(params.id));
  const running = $derived(download !== undefined && ['queued', 'connecting', 'downloading', 'retrying'].includes(download.status));
  const resumable = $derived(download !== undefined && ['paused', 'failed'].includes(download.status));
  const transferring = $derived(download?.status === 'downloading');
  const connections = $derived(new Set(download?.segments?.map((s) => s.connection) ?? []).size);

  onMount(() => {
    void start();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  async function start(): Promise<void> {
    if (!(await loadBasics())) return;
    await loadDownload(params.id);
    loaded = true;
    await connect();
  }

  async function act(action: () => Promise<unknown>): Promise<void> {
    notice = null;
    try {
      await action();
    } catch (error) {
      notice = toApiError(error).message;
    }
  }
</script>

<Window
  title={download?.displayName ?? 'Suivi du téléchargement'}
  subtitle={download ? `Depuis ${download.sourceHost}` : undefined}
  onescape={closeWindow}
>
  {#if download}
    <div class="progression">
      <SegmentBar {download} tall />
      <div class="etat">
        <StatusPill {download} {now} />
        <span class="pourcent">{formatPercent(download.downloadedBytes, download.totalBytes)}</span>
      </div>
    </div>

    <dl class="details">
      <div><dt>Taille</dt><dd>{download.totalBytes === undefined ? 'inconnue' : formatBytes(download.totalBytes)}</dd></div>
      <div><dt>Reçu</dt><dd>{formatBytes(download.downloadedBytes)}</dd></div>
      <div><dt>Vitesse</dt><dd>{transferring ? formatSpeed(download.speedBytesPerSecond) : '-'}</dd></div>
      <div><dt>Temps restant</dt><dd>{transferring ? formatDuration(download.etaSeconds) : '-'}</dd></div>
      <div>
        <dt>Connexion</dt>
        <dd>{download.unencrypted ? 'non chiffrée (http)' : 'chiffrée'}{download.localNetwork ? ', réseau local' : ''}</dd>
      </div>
      <div>
        <dt>Reprise</dt>
        <dd>{download.resumable ? 'possible' : 'impossible (serveur)'}</dd>
      </div>
      <div>
        <dt>Connexions</dt>
        <dd>{download.kind === 'media' ? 'vidéo (flux du site)' : connections > 0 ? connections : '-'}</dd>
      </div>
    </dl>
    <p class="dossier"><span class="libelle">Dossier</span> <span class="mono">{download.saveDir}</span></p>

    {#if download.failure && (download.status === 'failed' || download.status === 'retrying')}
      <div class="echec" role="alert">
        <p class="titre-echec"><Icon name="alerte" /> {FAILURE_LABELS[download.failure.kind]}</p>
        <p>{download.failure.message}</p>
        <p class="conseil">{FAILURE_ADVICE[download.failure.kind]}</p>
      </div>
    {/if}

    {#if download.segments && download.segments.length > 0}
      <div class="segments">
        <table>
          <caption class="libelle">{countLabel(download.segments.length, 'segment', 'segments')}</caption>
          <thead>
            <tr>
              <th scope="col">Connexion</th>
              <th scope="col">Plage</th>
              <th scope="col" class="droite">Reçu</th>
              <th scope="col" class="droite">%</th>
            </tr>
          </thead>
          <tbody>
            {#each download.segments as segment (segment.start)}
              {@const length = segment.end - segment.start + 1}
              <tr>
                <td><i class="brin brin-{((segment.connection - 1) % 3) + 1}"></i> {segment.connection}</td>
                <td class="mono">{formatBytes(segment.start)} - {formatBytes(segment.end + 1)}</td>
                <td class="droite">{formatBytes(segment.downloaded)} / {formatBytes(length)}</td>
                <td class="droite">{formatPercent(segment.downloaded, length)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}

    {#if notice}
      <p class="erreur" role="alert"><Icon name="alerte" /> <span>{notice}</span></p>
    {/if}
  {:else if loaded}
    <p class="discret">Ce téléchargement n'est plus dans la liste.</p>
  {:else}
    <p class="discret" role="status">Chargement...</p>
  {/if}

  {#snippet actions()}
    {#if download}
      <Button variant="discret" icon="dossier" onclick={() => act(() => api.openFolder({ id: download.id }))}>Ouvrir le dossier</Button>
    {/if}
    <Button onclick={closeWindow}>{download ? 'Masquer' : 'Fermer'}</Button>
    {#if download && running}
      <Button variant="principal" icon="pause" onclick={() => act(() => api.pause(download.id))}>Pause</Button>
    {:else if download && resumable}
      <Button variant="principal" icon="reprendre" onclick={() => act(() => api.start(download.id))}>
        {download.status === 'failed' ? 'Réessayer' : 'Reprendre'}
      </Button>
    {/if}
  {/snippet}
</Window>

<style>
  .progression {
    display: grid;
    gap: 8px;
  }
  .etat {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .pourcent {
    font-size: 18px;
    font-weight: 600;
  }
  .details {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
    gap: 10px 16px;
    margin: 0;
    padding: 12px 14px;
    border: 1px solid var(--separateur);
    background: var(--surface);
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
  .echec {
    display: grid;
    gap: 4px;
    padding: 10px 14px;
    border: 1px solid var(--erreur);
    background: var(--surface);
  }
  .echec p {
    margin: 0;
  }
  .titre-echec {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 600;
    color: var(--erreur);
  }
  .conseil {
    color: var(--texte-doux);
  }
  .segments {
    max-height: 220px;
    overflow-y: auto;
    border: 1px solid var(--separateur);
    background: var(--surface);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  caption {
    padding: 8px 10px 4px;
    text-align: left;
  }
  th,
  td {
    padding: 4px 10px;
    text-align: left;
    border-top: 1px solid var(--separateur);
    white-space: nowrap;
  }
  th {
    font-weight: 500;
    color: var(--texte-discret);
  }
  .droite {
    text-align: right;
  }
  .brin {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 6px;
  }
  .brin-1 {
    background: var(--brin-1);
  }
  .brin-2 {
    background: var(--brin-2);
  }
  .brin-3 {
    background: var(--brin-3);
    outline: 1px solid var(--bordure-controle);
  }
  .discret {
    margin: 0;
    color: var(--texte-discret);
  }
  .erreur {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--erreur);
  }
</style>
