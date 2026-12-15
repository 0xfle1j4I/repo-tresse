<script lang="ts">
  // Fenêtre de capture (UI-12) : le navigateur a confié un fichier, parfois déjà en cours de
  // téléchargement (réglage "startBeforeConfirmation"). Télécharger le garde (déplacé si le nom ou
  // le dossier changent), Plus tard le met en pause sans rien perdre, Annuler le supprime.
  // Échap ne fait rien ici : annuler efface ce qui est déjà reçu, ce doit être un choix explicite.
  // Fermer la fenêtre sans choisir vaut Plus tard (géré par le backend, `windows.rs`).
  // Même adresse déjà dans la liste (NEW-27) : "Reprendre celui-ci" relance l'existant et retire la
  // capture, au lieu d'un doublon.
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import Button from '#lib/components/Button.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import SegmentBar from '#lib/components/SegmentBar.svelte';
  import Window from '#lib/components/Window.svelte';
  import { formatBytes, formatSpeed } from '#lib/format.ts';
  import { CATEGORY_LABELS, detailLine, isExecutable, statusText } from '#lib/labels.ts';
  import { connect, downloads, loadBasics, loadDownload } from '#lib/stores/app.svelte.ts';
  import type { DownloadSnapshot, StartMode } from '#lib/types.ts';
  import { closeWindow, trackAlone } from '#lib/windows.ts';
  import type { PageProps } from './$types';

  let { params }: PageProps = $props();

  let loaded = $state(false);
  let busy = $state(false);
  let notice = $state<string | null>(null);
  let name = $state('');
  let folder = $state('');
  /** Téléchargement de la même adresse déjà dans la liste (le plus récent). */
  let existing = $state<DownloadSnapshot | null>(null);

  const download = $derived(downloads.get(params.id));
  const started = $derived(download !== undefined && download.downloadedBytes > 0);

  onMount(() => {
    void start();
  });

  // Une capture en attente n'émet pas de changement d'état (REL-08) et les ticks de progression
  // ne portent pas la taille : au premier octet reçu, la sonde du serveur est faite, la fiche est
  // relue une fois pour afficher la taille (constaté sous Windows : "Taille inconnue" à 397 Mo).
  let sizeRefreshed = false;
  $effect(() => {
    if (started && download?.totalBytes === undefined && !sizeRefreshed) {
      sizeRefreshed = true;
      void loadDownload(params.id);
    }
  });

  async function start(): Promise<void> {
    if (!(await loadBasics())) return;
    const pending = await loadDownload(params.id);
    if (pending) {
      name = pending.fileName ?? pending.displayName;
      folder = pending.saveDir;
      existing = (await api.findSameAddress(pending.id).catch(() => null))?.found[0]?.download ?? null;
    }
    loaded = true;
    await connect();
  }

  /** Nom et dossier, seulement s'ils ont changé (le backend les valide et les nettoie). */
  function changes(current: DownloadSnapshot): { fileName?: string; saveDir?: string } {
    const out: { fileName?: string; saveDir?: string } = {};
    const newName = name.trim();
    const newFolder = folder.trim();
    if (newName !== '' && newName !== (current.fileName ?? current.displayName)) out.fileName = newName;
    if (newFolder !== '' && newFolder !== current.saveDir) out.saveDir = newFolder;
    return out;
  }

  async function accept(mode: StartMode): Promise<void> {
    if (!download || busy) return;
    busy = true;
    notice = null;
    try {
      const confirmed = await api.confirm({ id: download.id, ...changes(download) });
      if (mode === 'paused') await api.pause(confirmed.id);
      else await trackAlone([confirmed], 'now');
      await closeWindow();
    } catch (error) {
      notice = toApiError(error).message;
      busy = false;
    }
  }

  /** Relance le téléchargement déjà présent (s'il est en pause ou en échec) et retire la capture. */
  async function resumeExisting(): Promise<void> {
    if (!download || !existing || busy) return;
    busy = true;
    notice = null;
    try {
      const resumed = existing.status === 'paused' || existing.status === 'failed' ? await api.start(existing.id) : existing;
      await api.cancelPending(download.id);
      await trackAlone([resumed], 'now');
      await closeWindow();
    } catch (error) {
      notice = toApiError(error).message;
      busy = false;
    }
  }

  async function cancel(): Promise<void> {
    if (busy) return;
    if (!download) {
      await closeWindow();
      return;
    }
    busy = true;
    notice = null;
    try {
      await api.cancelPending(download.id);
      await closeWindow();
    } catch (error) {
      notice = toApiError(error).message;
      busy = false;
    }
  }
</script>

<!-- Échap vaut Plus tard, comme fermer la fenêtre : rien n'est perdu. -->
<Window
  title="Téléchargement détecté"
  subtitle={download ? `Depuis ${download.sourceHost}` : undefined}
  onescape={() => void accept('paused')}
>
  {#if download}
    <div class="carte">
      <span class="icone" aria-hidden="true"><Icon name={download.category} size={22} /></span>
      <div class="textes">
        <p class="nom">{download.displayName}</p>
        <p class="discret">
          {download.totalBytes === undefined ? 'Taille inconnue' : formatBytes(download.totalBytes)} · {CATEGORY_LABELS[download.category]}
        </p>
      </div>
    </div>

    {#if started}
      <div class="avance">
        <SegmentBar {download} />
        <p class="discret chiffres">
          Déjà reçu : {formatBytes(download.downloadedBytes)}{download.speedBytesPerSecond ? ` · ${formatSpeed(download.speedBytesPerSecond)}` : ''}.
          Déjà commencé : rien n'est perdu.
        </p>
      </div>
    {/if}

    {#if existing}
      <div class="deja" role="status">
        <p><Icon name="info" /> <span>{existing.status === 'completed' ? 'Déjà téléchargé' : 'Déjà dans la liste'} : {statusText(existing, Date.now(), false).toLocaleLowerCase('fr')}, {detailLine(existing, false)}.</span></p>
        {#if existing.status === 'completed'}
          <p class="discret">Télécharger en fait une nouvelle copie.</p>
        {:else}
          <Button icon="reprendre" disabled={busy} onclick={resumeExisting}>Reprendre celui-ci</Button>
        {/if}
      </div>
    {/if}

    {#if isExecutable(download)}
      <p class="attention"><Icon name="alerte" /> <span>Programme : lancez-le seulement si vous faites confiance à {download.sourceHost}.</span></p>
    {/if}
    {#if download.unencrypted}
      <p class="attention"><Icon name="alerte" /> <span>Non chiffré (http) : le fichier peut être modifié en route.</span></p>
    {/if}
    {#if download.localNetwork}
      <p class="attention"><Icon name="alerte" /> <span>Réseau local : confirmez seulement si vous l'attendiez.</span></p>
    {/if}

    <label class="champ">
      <span class="libelle">Nom du fichier</span>
      <input bind:value={name} maxlength="255" disabled={busy} />
    </label>
    <label class="champ">
      <span class="libelle">Dossier</span>
      <input bind:value={folder} class="mono" maxlength="4096" spellcheck="false" disabled={busy} />
    </label>
    {#if notice}
      <p class="erreur" role="alert"><Icon name="alerte" /> <span>{notice}</span></p>
    {/if}
  {:else if loaded}
    <p class="discret">Plus proposé : annulé ou déjà confirmé.</p>
  {:else}
    <p class="discret" role="status">Chargement...</p>
  {/if}

  {#snippet actions()}
    {#if download}
      <Button variant="discret" icon="retirer" disabled={busy} onclick={cancel}>Annuler</Button>
      <Button icon="pause" disabled={busy} onclick={() => accept('paused')}>Plus tard</Button>
      <Button variant="principal" icon="telecharger" disabled={busy} onclick={() => accept('now')}>Télécharger</Button>
    {:else}
      <Button onclick={closeWindow}>Fermer</Button>
    {/if}
  {/snippet}
</Window>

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
  .deja {
    display: grid;
    justify-items: start;
    gap: 8px;
    padding: 12px 14px;
    border: 1px solid color-mix(in srgb, var(--accent) 45%, var(--separateur));
    border-radius: var(--rayon-carte);
  }
  .deja p {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
  }
  .icone {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: var(--rayon-champ);
    background: var(--surface-haute);
    color: var(--accent);
  }
  .textes {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .nom {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .discret {
    margin: 0;
    color: var(--texte-discret);
    font-size: 13px;
  }
  .avance {
    display: grid;
    gap: 6px;
  }
  .champ {
    display: grid;
    gap: 4px;
  }
  .champ .mono {
    font-size: 13px;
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
</style>
