<script lang="ts">
  // Fenêtre principale : barre d'outils, filtres, liste, barre d'état (parité IDM-REA, UI-05 à UI-11).
  import { onMount } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { webLinks } from '#lib/addresses.ts';
  import { api, toApiError } from '#lib/api/client.ts';
  import BorromeanRings from '#lib/components/BorromeanRings.svelte';
  import Button from '#lib/components/Button.svelte';
  import Dialog from '#lib/components/Dialog.svelte';
  import DownloadTable from '#lib/components/DownloadTable.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import IconButton from '#lib/components/IconButton.svelte';
  import Logo from '#lib/components/Logo.svelte';
  import Menu, { type MenuEntry } from '#lib/components/Menu.svelte';
  import Sidebar from '#lib/components/Sidebar.svelte';
  import SpeedCard from '#lib/components/SpeedCard.svelte';
  import { formatSpeed } from '#lib/format.ts';
  import { nextOccurrence, scheduleLabel, timeValue } from '#lib/schedule.ts';
  import { CATEGORY_LABELS, isExecutable } from '#lib/labels.ts';
  import { GROUP_LABELS, GROUPS, groupIds, invertedIds, selectionLabel } from '#lib/selection.ts';
  import { app, connect, downloads, loadBasics } from '#lib/stores/app.svelte.ts';
  import type { ListView } from '#lib/stores/downloads.svelte.ts';
  import type { AvailableUpdate, BackendEvent, BrowserStatus, DownloadSnapshot, ImportSummary, SimulatedRequest } from '#lib/types.ts';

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
  /** Vitesse totale, une mesure par seconde sur la dernière minute (courbe de la carte). */
  let speeds = $state<number[]>([]);
  let notice = $state<string | null>(null);
  /** Un lien survole la fenêtre (glisser-déposer). */
  let dropping = $state(false);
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
  /** Départ programmé de la file (NEW-28) : heure RFC 3339, et le champ "HH:MM" du dialogue. */
  let scheduledAt = $state<string | undefined>(undefined);
  /** Version plus récente annoncée par le service (NEW-29) ; "Plus tard" la cache pour la session. */
  let update = $state<AvailableUpdate | null>(null);
  let updateClosed = $state(false);
  let scheduleOpen = $state(false);
  let scheduleTime = $state('');
  let scheduleProblem = $state<string | null>(null);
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
  /** Titre de la liste : la vue choisie dans le panneau latéral. */
  const title = $derived.by(() => {
    if (view.missing) return 'Fichiers absents';
    if (view.category !== null) return CATEGORY_LABELS[view.category];
    return { all: 'Tous les téléchargements', active: 'En cours', completed: 'Terminés', unfinished: 'Inachevés' }[view.status];
  });

  onMount(() => {
    void start();
    const timer = setInterval(() => {
      now = Date.now();
      speeds = [...speeds.slice(-59), summary.speed];
    }, 1000);
    return () => clearInterval(timer);
  });

  /** Version du contrat vérifiée d'abord : pas d'abonnement à un service incompatible. */
  async function start(): Promise<void> {
    if (!(await loadBasics())) return;
    await connect((event) => {
      if (event.type === 'clipboardLink') copied = event;
      if (event.type === 'scheduleChanged') scheduledAt = event.at;
      if (event.type === 'updateAvailable') {
        update = event.update;
        updateClosed = false;
      }
    });
    browser = await api.browserStatus().catch(() => null);
    scheduledAt = (await api.schedule().catch(() => null))?.at;
    update ??= (await api.checkUpdate().catch(() => null))?.available ?? null;
    await refreshMissing();
  }

  function openUpdatePage(): void {
    api.openUpdatePage().catch((error: unknown) => (notice = toApiError(error).message));
  }

  function openSchedule(): void {
    const at = scheduledAt ? new Date(scheduledAt) : null;
    scheduleTime = at && !Number.isNaN(at.getTime()) ? timeValue(at) : '02:00';
    scheduleProblem = null;
    scheduleOpen = true;
  }

  /** Programme (heure saisie, aujourd'hui ou demain) ou annule (`clear`) le départ de la file. */
  async function saveSchedule(clear: boolean): Promise<void> {
    const at = clear ? null : nextOccurrence(scheduleTime, new Date());
    if (!clear && !at) {
      scheduleProblem = 'Indiquez une heure (HH:MM).';
      return;
    }
    try {
      scheduledAt = (await api.setSchedule(at?.toISOString())).at;
      scheduleOpen = false;
    } catch (error) {
      scheduleProblem = toApiError(error).message;
    }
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

  /** Lien collé (Ctrl+V hors d'un champ) ou déposé : la fenêtre Ajouter s'ouvre avec lui. */
  function addLinks(text: string): void {
    const links = webLinks(text);
    const first = links[0];
    if (first === undefined) {
      notice = 'Aucun lien web (http ou https) à télécharger.';
      return;
    }
    void run(() => api.openWindow({ kind: 'ajouter', url: first }));
    // Une adresse par ouverture : la zone d'adresses d'Ajouter accepte les suivantes.
    if (links.length > 1) notice = `${links.length} liens : Ajouter s'ouvre avec le premier ; collez les autres dans sa zone d'adresses.`;
  }

  function onpaste(event: ClipboardEvent): void {
    const target = event.target;
    if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement || (target instanceof HTMLElement && target.isContentEditable)) return;
    const text = event.clipboardData?.getData('text/plain') ?? '';
    if (webLinks(text).length === 0) return;
    event.preventDefault();
    addLinks(text);
  }

  /** Glisser-déposer d'un lien (depuis le navigateur) : texte ou liste d'adresses, jamais un fichier. */
  function carriesLink(event: DragEvent): boolean {
    const types = event.dataTransfer?.types ?? [];
    return types.includes('text/uri-list') || types.includes('text/plain');
  }

  function ondragover(event: DragEvent): void {
    if (!carriesLink(event)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
    dropping = true;
  }

  function ondragleave(event: DragEvent): void {
    // Sortie de la fenêtre (pas le passage d'un élément à l'autre).
    if (event.relatedTarget === null) dropping = false;
  }

  function ondrop(event: DragEvent): void {
    dropping = false;
    if (!carriesLink(event)) return;
    event.preventDefault();
    const data = event.dataTransfer;
    addLinks(data?.getData('text/uri-list') || data?.getData('text/plain') || '');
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

<svelte:window {onkeydown} {onpaste} {ondragover} {ondragleave} {ondrop} onfocus={() => void refreshMissing()} />
<svelte:head><title>Tresse</title></svelte:head>

<div class="principale">
  <header class="outils">
    <h1 class="marque"><Logo size={24} /><span>tresse</span></h1>
    <label class="recherche">
      <Icon name="recherche" />
      <span class="visuellement-cache">Rechercher</span>
      <input bind:this={searchField} bind:value={view.search} type="search" placeholder="Rechercher un fichier" />
      <kbd aria-hidden="true">Ctrl F</kbd>
    </label>
    <span class="espace"></span>
    <Button variant="principal" icon="ajouter" title="Ajouter des adresses (Ctrl+N)" onclick={() => run(() => api.openWindow({ kind: 'ajouter' }))}>Ajouter</Button>
    <IconButton icon="dossier" label={current ? 'Ouvrir le dossier du fichier' : 'Ouvrir le dossier des téléchargements'} onclick={openFolder} />
    <IconButton icon="reglages" label="Réglages" onclick={() => run(() => api.openWindow({ kind: 'reglages' }))} />
    <IconButton icon="info" label="À propos de Tresse" onclick={() => run(() => api.openWindow({ kind: 'apropos' }))} />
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
      <IconButton icon="fermer" label="Fermer le récapitulatif" onclick={() => (importClosed = true)} />
    </div>
  {/if}

  {#if copied}
    <div class="copie" role="status">
      <Icon name={copied.kind === 'media' ? 'videos' : 'telecharger'} />
      <span>Lien copié : <strong class="lien" title={copied.url}>{copiedLabel(copied)}</strong></span>
      <span class="espace"></span>
      <Button variant="principal" icon="telecharger" onclick={downloadCopied}>Télécharger</Button>
      <IconButton icon="fermer" label="Ignorer ce lien" onclick={() => (copied = null)} />
    </div>
  {/if}

  {#if update && !updateClosed}
    <div class="copie" role="status">
      <Icon name="telecharger" />
      <span>Tresse <strong>{update.version}</strong>{update.test ? ' (version de test)' : ''} est disponible.</span>
      <span class="espace"></span>
      <Button variant="principal" icon="ouvrir" onclick={openUpdatePage}>Voir la version</Button>
      <IconButton icon="fermer" label="Plus tard" onclick={() => (updateClosed = true)} />
    </div>
  {/if}

  {#if notice}
    <div class="avis" role="alert">
      <Icon name="alerte" />
      <span>{notice}</span>
      <span class="espace"></span>
      <IconButton icon="fermer" label="Fermer le message" onclick={() => (notice = null)} />
    </div>
  {/if}

  <div class="milieu">
    <Sidebar bind:view {counts}>
      {#snippet pied()}
        <SpeedCard speed={summary.speed} {limit} history={speeds} />
      {/snippet}
    </Sidebar>
    <main class="liste" aria-label="Liste des téléchargements">
      <div class="tete">
        <div class="titre">
          <h2>{title}</h2>
          <!-- Annoncé aux lecteurs d'écran à chaque changement de la sélection. -->
          <p class="compte" role="status" aria-live="polite">{selectionLabel(chosen.length, items.length)}</p>
        </div>
        {#if chosen.length > 0}
          <Button icon="reprendre" disabled={!canStart} onclick={startChosen}>Reprendre{many(chosen.filter(startable).length)}</Button>
          <Button icon="pause" disabled={!canPause} onclick={pauseChosen}>Pause{many(chosen.filter(pausable).length)}</Button>
          <Button icon="retirer" title="Retirer de la liste (Suppr)" onclick={askRemove}>Retirer{many(chosen.length)}</Button>
          <IconButton icon="fermer" label="Tout désélectionner (Échap)" onclick={() => selection.clear()} />
        {:else}
          <Button icon="reprendre" title="Reprendre tous les téléchargements arrêtés" onclick={() => run(() => api.startAll())}>Tout reprendre</Button>
          <Button icon="pause" title="Mettre en pause tous les téléchargements" onclick={() => run(() => api.pauseAll())}>Tout suspendre</Button>
          <IconButton icon="attente" label="Programmer le départ de la file" onclick={openSchedule} />
        {/if}
        <span class="ancre" bind:this={selectButton}>
          <Button variant="discret" icon="coche" title="Tout, aucun, l'inverse, ou un état" disabled={items.length === 0} onclick={toggleSelectMenu}>Sélectionner</Button>
        </span>
      </div>
      {#if downloads.ready && items.length === 0}
        <div class="vide">
          <BorromeanRings size={148} halo="var(--fond)" />
          {#if counts.status.all === 0}
            <p class="grand">Aucun téléchargement pour le moment</p>
            <p>Ajoutez une adresse (<kbd>Ctrl+N</kbd>), collez ou glissez un lien ici, ou cliquez sur un lien dans le navigateur.</p>
          {:else}
            <p class="grand">Aucun élément ne correspond</p>
            <p>Changez de filtre ou de recherche.</p>
          {/if}
        </div>
      {:else}
        <DownloadTable {items} live={(id) => downloads.get(id)} {selection} bind:focused {missing} {now} onopen={open} onremove={askRemove} ontoggle={toggleChosen} onmenu={(x, y) => (menu = { kind: 'actions', x, y })} />
      {/if}
    </main>
  </div>

  {#if dropping}
    <div class="depot" aria-hidden="true"><Icon name="telecharger" size={28} /><span>Déposez le lien pour le télécharger</span></div>
  {/if}

  <footer class="etat">
    <span class="chiffres"><strong>{summary.active} {summary.active > 1 ? 'actifs' : 'actif'}</strong> · {formatSpeed(summary.speed)}</span>
    {#if scheduledAt}
      <button type="button" class="programme" title="Modifier ou annuler le départ programmé" onclick={openSchedule}>
        <Icon name="attente" size={14} />Départ programmé : {scheduleLabel(scheduledAt, new Date(now))}
      </button>
    {/if}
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

<Dialog bind:open={scheduleOpen} title="Programmer le départ">
  <p>À l'heure choisie, tout ce qui est en pause ou en échec repart, comme "Tout reprendre".</p>
  <label class="heure">
    <span class="libelle">Heure</span>
    <input type="time" bind:value={scheduleTime} required />
  </label>
  {#if scheduledAt}
    <p class="prevu">Prévu : {scheduleLabel(scheduledAt, new Date(now))}.</p>
  {/if}
  {#if scheduleProblem}
    <p class="erreur-dialogue" role="alert">{scheduleProblem}</p>
  {/if}
  {#snippet actions()}
    {#if scheduledAt}
      <Button variant="discret" onclick={() => saveSchedule(true)}>Ne plus programmer</Button>
    {/if}
    <Button onclick={() => (scheduleOpen = false)}>Fermer</Button>
    <Button variant="principal" icon="attente" onclick={() => saveSchedule(false)}>Programmer</Button>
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
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100vh;
    height: 100dvh;
    min-width: 0;
  }
  .outils {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 60px;
    box-sizing: border-box;
    padding: 0 16px;
    background: var(--surface);
    border-bottom: 1px solid var(--separateur);
  }
  /* Même largeur que le panneau latéral : la recherche commence au-dessus de la liste. */
  .marque {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
    width: 192px;
    margin: 0;
    font: 800 24px/1 var(--font-marque);
    letter-spacing: -0.03em;
    text-transform: lowercase;
  }
  .recherche {
    position: relative;
    display: flex;
    align-items: center;
    flex: 1 1 280px;
    max-width: 480px;
    color: var(--texte-discret);
  }
  .recherche :global(.icone) {
    position: absolute;
    left: 12px;
    pointer-events: none;
  }
  .recherche input {
    width: 100%;
    padding: 0 64px 0 36px;
    border-radius: var(--rayon-pastille);
  }
  .recherche kbd {
    position: absolute;
    right: 10px;
    font-size: 11px;
    pointer-events: none;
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
    min-height: 40px;
    box-sizing: border-box;
    padding: 2px 12px 2px 16px;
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
    grid-template-columns: 208px 1fr;
    flex: 1;
    min-height: 0;
  }
  .liste {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface);
  }
  .tete {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    padding: 16px 20px 12px;
  }
  .titre {
    flex: 1 1 auto;
    min-width: 0;
  }
  h2 {
    margin: 0;
    font-size: 22px;
    line-height: 28px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .compte {
    margin: 0;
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
  .depot {
    position: absolute;
    inset: 72px 16px 44px;
    z-index: 5;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 10px;
    border: 2px dashed var(--accent);
    border-radius: var(--rayon-panneau);
    background: color-mix(in srgb, var(--surface) 88%, transparent);
    color: var(--texte);
    font-size: 16px;
    font-weight: 600;
    pointer-events: none;
  }
  .depot :global(.icone) {
    color: var(--accent);
  }
  .etat {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 32px;
    box-sizing: border-box;
    padding: 2px 16px;
    border-top: 1px solid var(--separateur);
    background: var(--fond);
    color: var(--texte-discret);
    font-size: 12px;
  }
  .etat strong {
    color: var(--texte);
  }
  .programme {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 10px;
    border: 1px solid color-mix(in srgb, var(--accent) 50%, transparent);
    border-radius: var(--rayon-pastille);
    background: transparent;
    color: var(--texte);
    font: inherit;
    cursor: pointer;
  }
  .programme :global(.icone) {
    color: var(--accent);
  }
  .heure {
    display: grid;
    gap: 4px;
    margin: 12px 0;
    max-width: 160px;
  }
  .erreur-dialogue {
    color: var(--erreur);
  }
  .prevu {
    color: var(--texte-discret);
  }
  .relie {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 2px 10px;
    border-radius: var(--rayon-pastille);
    background: color-mix(in srgb, var(--texte) 9%, transparent);
    color: var(--texte-doux);
  }
  .relie i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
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
