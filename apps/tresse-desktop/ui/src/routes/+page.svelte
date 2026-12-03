<script lang="ts">
  // Fenêtre principale : barre d'outils, filtres, liste, barre d'état (parité IDM-REA, UI-05 à UI-11).
  import { onMount } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { api, toApiError } from '#lib/api/client.ts';
  import BorromeanRings from '#lib/components/BorromeanRings.svelte';
  import Button from '#lib/components/Button.svelte';
  import Dialog from '#lib/components/Dialog.svelte';
  import DownloadTable from '#lib/components/DownloadTable.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import Logo from '#lib/components/Logo.svelte';
  import Menu, { type MenuEntry } from '#lib/components/Menu.svelte';
  import Sidebar from '#lib/components/Sidebar.svelte';
  import { formatSpeed } from '#lib/format.ts';
  import { isExecutable } from '#lib/labels.ts';
  import { GROUP_LABELS, GROUPS, groupIds, invertedIds, selectionLabel } from '#lib/selection.ts';
  import { app, connect, downloads, loadBasics } from '#lib/stores/app.svelte.ts';
  import type { ListView } from '#lib/stores/downloads.svelte.ts';
  import type { BackendEvent, BrowserStatus, DownloadSnapshot, ImportSummary, SimulatedRequest } from '#lib/types.ts';

  /** Lien copié proposé par le backend (UI-07). */
  type CopiedLink = Extract<BackendEvent, { type: 'clipboardLink' }>;

  let view = $state<ListView>({ status: 'all', category: null, search: '', missing: false });
  /** Lignes choisies (cases, Ctrl/Maj+clic) ; les actions de la barre portent sur elles. */
  const selection = new SvelteSet<string>();
  let focused = $state<string | null>(null);
  /** Menu ouvert : "Sélectionner" (bouton) ou actions sur la sélection (clic droit), NEW-26. */
  let menu = $state<{ kind: 'selection' | 'actions'; x: number; y: number } | null>(null);
  let selectButton: HTMLSpanElement | undefined = $state();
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
  let removeTargets = $state<DownloadSnapshot[]>([]);
  let removeFile = $state(false);
  let execOpen = $state(false);
  let execTarget = $state<DownloadSnapshot | null>(null);

  const items = $derived(downloads.list(view));
  const counts = $derived(downloads.counts());
  const summary = $derived(downloads.summary());
  const missing = $derived(downloads.missing());
  const current = $derived(focused === null ? undefined : downloads.get(focused));
  /** Lignes choisies, dans l'ordre de la liste. */
  const chosen = $derived(items.filter((d) => selection.has(d.id)));
  const startable = (d: DownloadSnapshot): boolean => ['paused', 'failed', 'retrying'].includes(d.status);
  const pausable = (d: DownloadSnapshot): boolean => ['queued', 'connecting', 'downloading', 'retrying'].includes(d.status);
  const canStart = $derived(chosen.some(startable));
  const canPause = $derived(chosen.some(pausable));
  /** Compteur affiché dans un bouton quand l'action porte sur plusieurs lignes. */
  const many = (n: number): string => (n > 1 ? ` (${n})` : '');
  /** Fichiers terminés encore sur le disque parmi ceux à retirer (case "Supprimer aussi"). */
  const removableFiles = $derived(removeTargets.filter((d) => d.status === 'completed' && !missing.has(d.id)).length);

  // Une ligne qui quitte la liste (retirée, filtre changé) quitte aussi la sélection.
  $effect(() => {
    const shown = new Set(items.map((d) => d.id));
    for (const id of [...selection]) if (!shown.has(id)) selection.delete(id);
    if (focused !== null && !shown.has(focused)) focused = null;
  });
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
    await refreshMissing();
  }

  /** Relit les fichiers terminés disparus du disque (au démarrage et au retour dans la fenêtre). */
  async function refreshMissing(): Promise<void> {
    const found = await api.missingFiles().catch(() => null);
    if (found) downloads.setMissing(found.ids);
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

  /** Choisit seulement `ids`. */
  function only(ids: Iterable<string>): void {
    selection.clear();
    for (const id of ids) selection.add(id);
  }

  function toggleSelectMenu(): void {
    const box = selectButton?.getBoundingClientRect();
    menu = menu?.kind === 'selection' || !box ? null : { kind: 'selection', x: box.right, y: box.bottom + 2 };
  }

  /** Menu "Sélectionner" : tout, rien, l'inverse, ou un état (parmi les lignes affichées). */
  function selectionEntries(): MenuEntry[] {
    const groups = GROUPS.filter((group) => group !== 'missing' || missing.size > 0).map((group): MenuEntry => {
      const ids = groupIds(items, group, missing);
      return { label: `${GROUP_LABELS[group]} (${ids.length})`, disabled: ids.length === 0, action: () => only(ids) };
    });
    return [
      { label: `Tout (${items.length})`, icon: 'tous', hint: 'Ctrl+A', action: () => only(items.map((d) => d.id)) },
      { label: 'Aucun', icon: 'fermer', hint: 'Échap', disabled: selection.size === 0, action: () => selection.clear() },
      { label: 'Inverser la sélection', action: () => only(invertedIds(items, selection)) },
      'separateur',
      ...groups,
    ];
  }

  /** Clic droit : actions sur la sélection (ouvrir et dossier pour une seule ligne). */
  function actionEntries(): MenuEntry[] {
    const one = chosen.length === 1 ? chosen[0] : undefined;
    const single: MenuEntry[] = one
      ? [
          { label: one.status === 'completed' ? 'Ouvrir le fichier' : 'Voir le suivi', icon: 'ouvrir', hint: 'Entrée', action: () => open(one) },
          { label: 'Ouvrir le dossier', icon: 'dossier', action: () => void run(() => api.openFolder({ id: one.id })) },
          'separateur',
        ]
      : [];
    return [
      ...single,
      { label: `Reprendre${many(chosen.filter(startable).length)}`, icon: 'reprendre', disabled: !canStart, action: startChosen },
      { label: `Pause${many(chosen.filter(pausable).length)}`, icon: 'pause', disabled: !canPause, action: pauseChosen },
      'separateur',
      { label: 'Tout sélectionner', icon: 'tous', hint: 'Ctrl+A', action: () => only(items.map((d) => d.id)) },
      'separateur',
      { label: `Retirer de la liste${many(chosen.length)}...`, icon: 'retirer', hint: 'Suppr', action: askRemove },
    ];
  }

  /** Applique `action` à chaque ligne, l'une après l'autre ; un échec n'arrête pas les suivantes. */
  async function each(targets: DownloadSnapshot[], action: (download: DownloadSnapshot) => Promise<unknown>): Promise<void> {
    notice = null;
    let failed = 0;
    let first = '';
    for (const download of targets) {
      try {
        await action(download);
      } catch (error) {
        failed += 1;
        first ||= toApiError(error).message;
      }
    }
    if (failed > 0) notice = targets.length > 1 ? `${failed} sur ${targets.length} non traités : ${first}` : first;
  }

  function startChosen(): void {
    void each(chosen.filter(startable), (d) => api.start(d.id));
  }

  function pauseChosen(): void {
    void each(chosen.filter(pausable), (d) => api.pause(d.id));
  }

  /** Espace : met en pause ce qui avance, sinon reprend ce qui est arrêté. */
  function toggleChosen(): void {
    if (canPause) pauseChosen();
    else if (canStart) startChosen();
  }

  function askRemove(): void {
    if (chosen.length === 0) return;
    removeTargets = chosen;
    removeFile = false;
    removeOpen = true;
  }

  function confirmRemove(): void {
    const targets = removeTargets;
    const files = removeFile ? 'deleteCompleted' : 'keep';
    removeOpen = false;
    void each(targets, (d) => api.remove({ id: d.id, files }));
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

<svelte:window {onkeydown} onfocus={() => void refreshMissing()} />
<svelte:head><title>Tresse</title></svelte:head>

<div class="principale">
  <header class="outils">
    <h1 class="marque"><Logo size={22} /><span>Tresse</span></h1>
    <Button variant="principal" icon="ajouter" title="Ajouter des adresses (Ctrl+N)" onclick={() => run(() => api.openWindow({ kind: 'ajouter' }))}>Ajouter</Button>
    <Button icon="reprendre" disabled={!canStart} onclick={startChosen}>Reprendre{many(chosen.filter(startable).length)}</Button>
    <Button icon="pause" disabled={!canPause} onclick={pauseChosen}>Pause{many(chosen.filter(pausable).length)}</Button>
    <Button icon="retirer" disabled={chosen.length === 0} title="Retirer de la liste (Suppr)" onclick={askRemove}>Retirer{many(chosen.length)}</Button>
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
        <div class="selection">
          <!-- Annoncé aux lecteurs d'écran à chaque changement de la sélection. -->
          <span class="compte" role="status" aria-live="polite">{selectionLabel(chosen.length, items.length)}</span>
          {#if chosen.length > 0}
            <Button variant="discret" icon="fermer" title="Tout désélectionner (Échap)" onclick={() => selection.clear()}>Désélectionner</Button>
          {/if}
          <span class="ancre" bind:this={selectButton}>
            <Button variant="discret" icon="coche" title="Tout, aucun, l'inverse, ou un état" disabled={items.length === 0} onclick={toggleSelectMenu}>Sélectionner</Button>
          </span>
        </div>
      </div>
      {#if downloads.ready && items.length === 0}
        <div class="vide">
          <BorromeanRings size={148} halo="var(--fond)" />
          {#if counts.status.all === 0}
            <p class="grand">Aucun téléchargement pour le moment</p>
            <p>Ajoutez une adresse (<kbd>Ctrl+N</kbd>) ou cliquez sur un lien dans le navigateur.</p>
          {:else}
            <p class="grand">Aucun élément ne correspond</p>
            <p>Changez de filtre ou de recherche.</p>
          {/if}
        </div>
      {:else}
        <DownloadTable {items} {selection} bind:focused {missing} {now} onopen={open} onremove={askRemove} ontoggle={toggleChosen} onmenu={(x, y) => (menu = { kind: 'actions', x, y })} />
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

{#if menu}
  <Menu
    entries={menu.kind === 'selection' ? selectionEntries() : actionEntries()}
    x={menu.x}
    y={menu.y}
    align={menu.kind === 'selection' ? 'end' : 'start'}
    label={menu.kind === 'selection' ? 'Sélectionner' : 'Actions sur la sélection'}
    anchor={menu.kind === 'selection' ? selectButton : undefined}
    onclose={() => (menu = null)}
  />
{/if}

<Dialog bind:open={removeOpen} title={removeTargets.length > 1 ? `Retirer ${removeTargets.length} téléchargements ?` : 'Retirer ce téléchargement ?'}>
  {#each removeTargets.slice(0, 3) as target (target.id)}
    <p class="nom-fichier">{target.displayName}</p>
  {/each}
  {#if removeTargets.length > 3}
    <p>et {removeTargets.length - 3} autres.</p>
  {/if}
  <p>Les fichiers partiels sont supprimés.</p>
  {#if removableFiles > 0}
    <label class="case">
      <input type="checkbox" bind:checked={removeFile} />
      {removableFiles > 1 ? `Supprimer aussi les ${removableFiles} fichiers du disque` : 'Supprimer aussi le fichier du disque'}
    </label>
  {/if}
  {#snippet actions()}
    <Button onclick={() => (removeOpen = false)}>Annuler</Button>
    <Button variant="danger" icon="retirer" onclick={confirmRemove}>Retirer</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={execOpen} title="Lancer ce programme ?">
  <p class="nom-fichier">{execTarget?.displayName}</p>
  <p>Programme venu de {execTarget?.sourceHost} : lancez-le seulement si vous faites confiance à ce site.</p>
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
    font: 400 20px/1 var(--font-marque);
    font-synthesis: none;
    letter-spacing: 0.04em;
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
  .selection {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .compte {
    margin-right: 6px;
    color: var(--texte-discret);
    font-size: 13px;
  }
  .ancre {
    display: inline-flex;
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
