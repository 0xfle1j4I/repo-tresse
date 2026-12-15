<script lang="ts">
  // Fenêtre de suivi (UI-01) : grand pourcentage, une voie par segment (les brins de la tresse),
  // vitesse, temps restant, reprise possible, Pause/Reprendre, Ouvrir le dossier, Masquer. À la fin,
  // le backend la remplace par "Terminé".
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
  /** "81 %" -> "81" en très grand ; vide si la taille est inconnue. */
  const percent = $derived(download ? formatPercent(download.downloadedBytes, download.totalBytes).replace(' %', '') : '');
  /** Segments dans l'ordre du fichier, avec leur avancement. */
  const lanes = $derived(
    [...(download?.segments ?? [])]
      .sort((a, b) => a.start - b.start)
      .map((s) => {
        const length = s.end - s.start + 1;
        return { ...s, length, fill: length > 0 ? Math.min(100, (s.downloaded / length) * 100) : 100, strand: ((s.connection - 1) % 3) + 1 };
      }),
  );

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
  subtitle={download
    ? `Depuis ${download.sourceHost} · ${download.unencrypted ? 'connexion non chiffrée (http)' : 'connexion chiffrée'}${download.localNetwork ? ', réseau local' : ''}`
    : undefined}
  onescape={closeWindow}
>
  {#if download}
    <div class="tete">
      {#if percent}
        <p class="grand chiffres">{percent}<span>%</span></p>
      {/if}
      <dl class="mesures">
        <div>
          <dt>Reçu</dt>
          <dd class="chiffres">
            {formatBytes(download.downloadedBytes)}{#if download.totalBytes !== undefined}<span class="sur">{` sur ${formatBytes(download.totalBytes)}`}</span>{/if}
          </dd>
        </div>
        <div><dt>Vitesse</dt><dd class="chiffres">{transferring ? formatSpeed(download.speedBytesPerSecond) : '-'}</dd></div>
        <div><dt>Reste</dt><dd class="chiffres">{transferring ? formatDuration(download.etaSeconds) : '-'}</dd></div>
      </dl>
      <div class="etat">
        {#if download.status === 'downloading' && download.statusDetail}<span class="etape">{download.statusDetail}</span>{/if}
        <StatusPill {download} {now} />
      </div>
    </div>

    {#if download.failure && (download.status === 'failed' || download.status === 'retrying')}
      <div class="echec" role="alert">
        <p class="titre-echec"><Icon name="alerte" /> {FAILURE_LABELS[download.failure.kind]}</p>
        <p>{download.failure.message}</p>
        <p class="conseil">{FAILURE_ADVICE[download.failure.kind]}</p>
      </div>
    {/if}

    {#if lanes.length > 0}
      <section class="voies" aria-labelledby="titre-voies">
        <p class="entete-voies">
          <span class="libelle" id="titre-voies">{countLabel(connections, 'connexion tressée', 'connexions tressées')}</span>
          <span class="discret">{countLabel(lanes.length, 'segment', 'segments')}</span>
        </p>
        <ol>
          {#each lanes as lane (lane.start)}
            <li title="{formatBytes(lane.start)} - {formatBytes(lane.end + 1)} : {formatBytes(lane.downloaded)} sur {formatBytes(lane.length)}">
              <span class="numero"><span class="visuellement-cache">Connexion </span>{lane.connection}</span>
              <span class="piste" aria-hidden="true"><span class="rempli brin-{lane.strand}" style:width="{lane.fill}%"></span></span>
              <span class="avance chiffres">{lane.fill >= 100 ? 'fini' : `${Math.floor(lane.fill)} %`}</span>
            </li>
          {/each}
        </ol>
      </section>
    {:else}
      <SegmentBar {download} tall />
    {/if}

    <dl class="faits">
      <div><dt>Reprise</dt><dd>{download.resumable ? 'possible après une coupure ou un redémarrage' : 'impossible (le serveur ne la permet pas)'}</dd></div>
      {#if download.kind === 'media'}<div><dt>Source</dt><dd>vidéo, flux du site</dd></div>{/if}
      <div><dt>Dossier</dt><dd class="mono">{download.saveDir}</dd></div>
    </dl>

    {#if notice}
      <p class="erreur" role="alert"><Icon name="alerte" /> <span>{notice}</span></p>
    {/if}
  {:else if loaded}
    <p class="discret">Retiré de la liste.</p>
  {:else}
    <p class="discret" role="status">Chargement...</p>
  {/if}

  {#snippet note()}
    {#if download}
      <Button variant="discret" icon="dossier" onclick={() => act(() => api.openFolder({ id: download.id }))}>Ouvrir le dossier</Button>
    {/if}
  {/snippet}
  {#snippet actions()}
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
  .tete {
    display: flex;
    align-items: flex-end;
    flex-wrap: wrap;
    gap: 12px 32px;
  }
  .grand {
    margin: 0;
    font-size: 52px;
    line-height: 48px;
    font-weight: 800;
    letter-spacing: -0.04em;
    color: var(--accent);
  }
  .grand span {
    margin-left: 4px;
    font-size: 28px;
    font-weight: 700;
    letter-spacing: 0;
  }
  .mesures {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 28px;
    margin: 0 0 4px;
  }
  .mesures div,
  .faits div {
    display: grid;
    align-content: start;
    gap: 2px;
  }
  .mesures dt {
    font-size: 11px;
    line-height: 14px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--texte-discret);
  }
  .mesures dd {
    margin: 0;
    font-size: 16px;
    line-height: 22px;
    font-weight: 700;
  }
  .sur {
    font-weight: 400;
    color: var(--texte-doux);
  }
  .etat {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 0 4px auto;
  }
  .etape {
    color: var(--texte-doux);
  }
  .voies {
    display: grid;
    gap: 6px;
  }
  .entete-voies {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin: 0;
  }
  ol {
    display: grid;
    gap: 3px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: 22px 1fr 44px;
    align-items: center;
    gap: 10px;
    font-size: 11px;
    line-height: 14px;
  }
  .numero {
    color: var(--texte-discret);
  }
  .piste {
    height: 6px;
    overflow: hidden;
    border-radius: var(--rayon-pastille);
    background: var(--piste);
  }
  .rempli {
    display: block;
    height: 100%;
    border-radius: var(--rayon-pastille);
  }
  .brin-1 {
    background: var(--brin-1);
  }
  .brin-2 {
    background: var(--brin-2);
  }
  .brin-3 {
    background: var(--brin-3);
  }
  .avance {
    text-align: right;
    color: var(--texte-doux);
  }
  .faits {
    display: grid;
    gap: 4px;
    margin: 0;
    padding-top: 10px;
    border-top: 1px solid var(--separateur);
  }
  .faits div {
    grid-template-columns: 72px 1fr;
    gap: 12px;
  }
  .faits dt {
    color: var(--texte-discret);
  }
  .faits dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .faits .mono {
    font-size: 12px;
  }
  .echec {
    display: grid;
    gap: 4px;
    padding: 10px 14px;
    border: 1px solid var(--erreur);
    border-radius: var(--rayon-carte);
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
