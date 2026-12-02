<script lang="ts">
  // Fenêtre principale : barre d'outils, filtres, liste, barre d'état (parité IDM-REA, UI-05 à UI-11).
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import BorromeanRings from '#lib/components/BorromeanRings.svelte';
  import Button from '#lib/components/Button.svelte';
  import Dialog from '#lib/components/Dialog.svelte';
  import DownloadTable from '#lib/components/DownloadTable.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import Logo from '#lib/components/Logo.svelte';
  import Sidebar from '#lib/components/Sidebar.svelte';
  import { formatSpeed } from '#lib/format.ts';
  import { isExecutable } from '#lib/labels.ts';
  import { app, connect, downloads, loadBasics } from '#lib/stores/app.svelte.ts';
  import type { ListView } from '#lib/stores/downloads.svelte.ts';
  import type { BackendEvent, BrowserStatus, DownloadSnapshot, ImportSummary, SimulatedRequest } from '#lib/types.ts';

  /** Lien copié proposé par le backend (UI-07). */
  type CopiedLink = Extract<BackendEvent, { type: 'clipboardLink' }>;

  let view = $state<ListView>({ status: 'all', category: null, search: '' });
  let selected = $state<string | null>(null);
  let now = $state(Date.now());
  let notice = $state<string | null>(null);
  let browser = $state<BrowserStatus | null>(null);
  let copied = $state<CopiedLink | null>(null);
  // Récapitulatif de la reprise d'IDM-REA (premier démarrage), jusqu'à ce qu'on le ferme.
  let importClosed = $state(false);
  const imported = $derived(importClosed ? undefined : app.info?.import);

  /** Une phrase par point du récapitulatif (ce qui est repris, puis ce qui ne l'est pas). */
  function importLines(summary: ImportSummary): string[] {
    const plural = (n: number, one: string, many: string): string => `${n} ${n > 1 ? many : one}`;
    const lines = [
      `${plural(summary.downloads, 'téléchargement repris', 'téléchargements repris')}${summary.settings ? ', réglages repris' : ''} ; les téléchargements en cours sont en pause.`,
    ];
    if (summary.restarted > 0) lines.push(`${plural(summary.restarted, 'fichier partiel introuvable', 'fichiers partiels introuvables')} : reprise depuis le début.`);
    if (summary.renamed > 0) lines.push(`${plural(summary.renamed, 'nom corrigé', 'noms corrigés')} pour Windows et Linux.`);
    if (summary.cookiesDropped > 0) lines.push('Cookies non repris (sécurité) : un lien qui demandait une connexion se relance depuis sa page.');
    if (summary.torrentsIgnored) lines.push("Torrents non repris : Tresse ne les gère pas encore, ils restent dans IDM-REA.");
    if (summary.skipped > 0) lines.push(`${plural(summary.skipped, 'entrée illisible ignorée', 'entrées illisibles ignorées')}.`);
    return lines;
  }
  let searchField: HTMLInputElement | undefined = $state();

  let removeOpen = $state(false);
  let removeTarget = $state<DownloadSnapshot | null>(null);
  let removeFile = $state(false);
  let execOpen = $state(false);
  let execTarget = $state<DownloadSnapshot | null>(null);

  const items = $derived(downloads.list(view));
  const counts = $derived(downloads.counts());
  const summary = $derived(downloads.summary());
  const current = $derived(selected === null ? undefined : downloads.get(selected));
  const canStart = $derived(current !== undefined && ['paused', 'failed', 'retrying'].includes(current.status));
  const canPause = $derived(current !== undefined && ['queued', 'connecting', 'downloading', 'retrying'].includes(current.status));
  const simulation = $derived(app.info?.mode === 'simulation');
  const limit = $derived(app.settings?.speedLimitBytesPerSecond);

  onMount(() => {
    void start();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  /** Version du contrat vérifiée d'abord : pas d'abonnement à un service incompatible. */
  async function start(): Promise<void> {
    if (!(await loadBasics())) return;
    await connect((event) => {
      if (event.type === 'clipboardLink') copied = event;
    });
    browser = await api.browserStatus().catch(() => null);
  }

  /** Nom court d'un lien copié : nom du fichier, sinon hôte. */
  function copiedLabel(link: CopiedLink): string {
    if (link.fileName) return link.fileName;
    try {
      return new URL(link.url).host;
    } catch {
      return link.url;
    }
  }

  /** "Télécharger" : la fenêtre Ajouter s'ouvre avec l'adresse (fichier ou page vidéo). */
  function downloadCopied(): void {
    const link = copied;
    copied = null;
    if (link) void run(() => api.openWindow({ kind: 'ajouter', url: link.url }));
  }

  async function run(action: () => Promise<unknown>): Promise<void> {
    notice = null;
    try {
      await action();
    } catch (error) {
      notice = toApiError(error).message;
    }
  }

  function open(download: DownloadSnapshot): void {
    if (download.status === 'completed') {
      if (isExecutable(download)) {
        execTarget = download;
        execOpen = true;
      } else {
        void run(() => api.openFile({ id: download.id }));
      }
    } else {
      void run(() => api.openWindow({ kind: 'suivi', id: download.id }));
    }
  }

  function toggle(download: DownloadSnapshot): void {
    if (['queued', 'connecting', 'downloading', 'retrying'].includes(download.status)) void run(() => api.pause(download.id));
    else if (['paused', 'failed'].includes(download.status)) void run(() => api.start(download.id));
  }

  function askRemove(download: DownloadSnapshot): void {
    removeTarget = download;
    removeFile = false;
    removeOpen = true;
  }

  function confirmRemove(): void {
    const target = removeTarget;
    removeOpen = false;
    if (!target) return;
    if (selected === target.id) selected = null;
    void run(() => api.remove({ id: target.id, files: removeFile ? 'deleteCompleted' : 'keep' }));
  }

  function confirmExec(): void {
    const target = execTarget;
    execOpen = false;
    if (target) void run(() => api.openFile({ id: target.id, confirmation: 'executableConfirmed' }));
  }

  function openFolder(): void {
    if (current) void run(() => api.openFolder({ id: current.id }));
    else if (view.category !== null) {
      const category = view.category;
      void run(() => api.openFolder({ category }));
    } else void run(() => api.openFolder({}));
  }

  function simulate(kind: SimulatedRequest): void {
    void run(() => api.simulate(kind));
  }

  function onkeydown(event: KeyboardEvent): void {
    if (!(event.ctrlKey || event.metaKey)) return;
    const key = event.key.toLowerCase();
    if (key === 'n') {
      event.preventDefault();
      void run(() => api.openWindow({ kind: 'ajouter' }));
    } else if (key === 'f') {
      event.preventDefault();
      searchField?.focus();
    }
  }
</script>

<svelte:window {onkeydown} />
<svelte:head><title>Tresse</title></svelte:head>

<div class="principale">
  <header class="outils">
    <h1 class="marque"><Logo size={22} /><span>Tresse</span></h1>
    <Button variant="principal" icon="ajouter" title="Ajouter des adresses (Ctrl+N)" onclick={() => run(() => api.openWindow({ kind: 'ajouter' }))}>Ajouter</Button>
    <Button icon="reprendre" disabled={!canStart} onclick={() => current && run(() => api.start(current.id))}>Reprendre</Button>
    <Button icon="pause" disabled={!canPause} onclick={() => current && run(() => api.pause(current.id))}>Pause</Button>
    <Button icon="retirer" disabled={!current} onclick={() => current && askRemove(current)}>Retirer</Button>
    <span class="separateur" aria-hidden="true"></span>
    <Button variant="discret" icon="reprendre" title="Tout reprendre" onclick={() => run(() => api.startAll())}>Tout</Button>
    <Button variant="discret" icon="pause" title="Tout mettre en pause" onclick={() => run(() => api.pauseAll())}>Tout</Button>
    <span class="espace"></span>
    <Button variant="discret" icon="dossier" onclick={openFolder}>Dossier</Button>
    <Button variant="discret" icon="reglages" onclick={() => run(() => api.openWindow({ kind: 'reglages' }))}>Réglages</Button>
    <Button variant="discret" icon="info" title="À propos de Tresse" onclick={() => run(() => api.openWindow({ kind: 'apropos' }))} />
  </header>

  {#if simulation}
    <div class="simulation" role="status">
      <Icon name="info" />
      <span><strong>Mode simulation</strong> : téléchargements factices, rien n'est écrit sur le disque.</span>
      <span class="espace"></span>
      <Button variant="discret" icon="navigateur" onclick={() => simulate('capture')}>Simuler une capture</Button>
      <Button variant="discret" icon="videos" onclick={() => simulate('media')}>une vidéo</Button>
      <Button variant="discret" icon="tous" onclick={() => simulate('links')}>des liens</Button>
    </div>
  {/if}

  {#if app.problem}
    <div class="avis" role="alert">
      <Icon name="alerte" />
      <span>{app.problem}</span>
    </div>
  {/if}

  {#if imported}
    <div class="copie import" role="status">
      <Icon name="info" />
      <div class="lignes">
        <strong>Données d'IDM-REA reprises</strong>
        {#each importLines(imported) as line (line)}
          <span>{line}</span>
        {/each}
      </div>
      <span class="espace"></span>
      <Button variant="discret" icon="fermer" title="Fermer le récapitulatif" onclick={() => (importClosed = true)} />
    </div>
  {/if}

  {#if copied}
    <div class="copie" role="status">
      <Icon name={copied.kind === 'media' ? 'videos' : 'telecharger'} />
      <span>Lien copié : <strong class="lien" title={copied.url}>{copiedLabel(copied)}</strong></span>
      <span class="espace"></span>
      <Button variant="principal" icon="telecharger" onclick={downloadCopied}>Télécharger</Button>
      <Button variant="discret" icon="fermer" title="Ignorer ce lien" onclick={() => (copied = null)} />
    </div>
  {/if}

  {#if notice}
    <div class="avis" role="alert">
      <Icon name="alerte" />
      <span>{notice}</span>
      <span class="espace"></span>
      <Button variant="discret" icon="fermer" title="Fermer le message" onclick={() => (notice = null)} />
    </div>
  {/if}

  <div class="milieu">
    <Sidebar bind:view {counts} />
    <main class="liste" aria-label="Liste des téléchargements">
      <div class="recherche">
        <label class="champ">
          <Icon name="recherche" />
          <span class="visuellement-cache">Rechercher</span>
          <input bind:this={searchField} bind:value={view.search} type="search" placeholder="Rechercher (Ctrl+F)" />
        </label>
        <span class="compte">{items.length} {items.length > 1 ? 'éléments' : 'élément'}</span>
      </div>
      {#if downloads.ready && items.length === 0}
        <div class="vide">
          <BorromeanRings size={148} halo="var(--fond)" />
          {#if counts.status.all === 0}
            <p class="grand">Aucun téléchargement pour le moment</p>
            <p>Ajoutez une adresse (Ctrl+N) ou cliquez sur un lien dans votre navigateur.</p>
          {:else}
            <p class="grand">Aucun élément ne correspond</p>
            <p>Changez de filtre ou effacez la recherche.</p>
          {/if}
        </div>
      {:else}
        <DownloadTable {items} bind:selected {now} onopen={open} onremove={askRemove} ontoggle={toggle} />
      {/if}
    </main>
  </div>

  <footer class="etat">
    <span><strong>{summary.active} {summary.active > 1 ? 'actifs' : 'actif'}</strong> · {formatSpeed(summary.speed)} · limite : {limit ? formatSpeed(limit) : 'aucune'}</span>
    <!-- Relié seulement après un message de l'extension : l'hôte déclaré ne suffit pas. -->
    <span class="relie" class:ok={browser?.lastContact !== undefined}>
      <i></i>Navigateur : {browser?.lastContact !== undefined ? 'relié' : browser?.hostRegistered ? 'extension en attente' : 'non relié'}
    </span>
  </footer>
</div>

<Dialog bind:open={removeOpen} title="Retirer ce téléchargement ?">
  <p class="nom-fichier">{removeTarget?.displayName}</p>
  <p>Le fichier partiel est toujours supprimé.</p>
  {#if removeTarget?.status === 'completed'}
    <label class="case"><input type="checkbox" bind:checked={removeFile} /> Supprimer aussi le fichier terminé du disque</label>
  {/if}
  {#snippet actions()}
    <Button onclick={() => (removeOpen = false)}>Annuler</Button>
    <Button variant="danger" icon="retirer" onclick={confirmRemove}>Retirer</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={execOpen} title="Lancer ce programme ?">
  <p class="nom-fichier">{execTarget?.displayName}</p>
  <p>Ce fichier est un programme téléchargé depuis {execTarget?.sourceHost}. Ne le lancez que si vous faites confiance à ce site.</p>
  {#snippet actions()}
    <Button onclick={() => (execOpen = false)}>Annuler</Button>
    <Button variant="danger" icon="ouvrir" onclick={confirmExec}>Lancer</Button>
  {/snippet}
</Dialog>

<style>
  .principale {
    display: flex;
    flex-direction: column;
    height: 100vh;
    height: 100dvh;
    min-width: 0;
  }
  .outils {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 12px;
    background: var(--surface);
    border-bottom: 1px solid var(--separateur);
  }
  .marque {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 10px 0 0;
    font-size: 16px;
    line-height: inherit;
    font-weight: 800;
    letter-spacing: -0.01em;
  }
  .separateur {
    width: 1px;
    height: 22px;
    margin: 0 4px;
    background: var(--separateur);
  }
  .espace {
    flex: 1;
  }
  .simulation,
  .copie,
  .avis {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 12px 4px 16px;
    border-bottom: 1px solid var(--separateur);
    color: var(--texte-doux);
  }
  .simulation,
  .copie {
    background: var(--surface-haute);
  }
  .import {
    align-items: flex-start;
    padding-top: 8px;
    padding-bottom: 8px;
  }
  .import .lignes {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .import strong {
    color: var(--texte);
  }
  .copie .lien {
    min-width: 0;
    overflow-wrap: anywhere;
    color: var(--texte);
  }
  .simulation strong {
    color: var(--texte);
  }
  .avis {
    color: var(--erreur);
    background: var(--surface);
  }
  .milieu {
    display: grid;
    grid-template-columns: 200px 1fr;
    flex: 1;
    min-height: 0;
  }
  .liste {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .recherche {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 16px;
    border-bottom: 1px solid var(--separateur);
  }
  .champ {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--texte-discret);
  }
  .champ input {
    width: 320px;
  }
  .compte {
    color: var(--texte-discret);
    font-size: 13px;
  }
  .vide {
    display: grid;
    place-items: center;
    align-content: center;
    gap: 8px;
    flex: 1;
    padding: 24px;
    text-align: center;
    color: var(--texte-discret);
  }
  .vide p {
    margin: 0;
  }
  .grand {
    margin-top: 12px !important;
    font-size: 16px;
    font-weight: 600;
    color: var(--texte);
  }
  .etat {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 16px;
    border-top: 1px solid var(--separateur);
    background: var(--surface);
    color: var(--texte-doux);
    font-size: 13px;
  }
  .etat strong {
    color: var(--texte);
  }
  .relie {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .relie i {
    width: 8px;
    height: 8px;
    background: var(--texte-discret);
  }
  .relie.ok i {
    background: var(--succes);
  }
  .nom-fichier {
    margin: 0;
    font-weight: 600;
    color: var(--texte);
    overflow-wrap: anywhere;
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
