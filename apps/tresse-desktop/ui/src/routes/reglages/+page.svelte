<script lang="ts">
  // Réglages par onglets (UI-10) ; la version figure dans le titre de la fenêtre (windows.rs).
  // Brouillon local enregistré d'un coup : le backend valide et renvoie les réglages normalisés,
  // ou nomme le champ refusé (`fields`), que l'on montre dans son onglet.
  import { onMount, tick } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import { type Appearance, cleanFontName, type Density, type FontChoice, sameAppearance, TEXT_SIZES } from '#lib/appearance.ts';
  import { copyText } from '#lib/clipboard.ts';
  import { extensionSteps } from '#lib/extension-steps.ts';
  import Button from '#lib/components/Button.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import Segmented from '#lib/components/Segmented.svelte';
  import Window from '#lib/components/Window.svelte';
  import { formatBytes, formatDate } from '#lib/format.ts';
  import { app, applyTheme, connect, loadBasics } from '#lib/stores/app.svelte.ts';
  import { applyAppearance, loadAppearance, saveAppearance } from '#lib/stores/appearance.svelte.ts';
  import type {
    BackendEvent,
    BrowserStatus,
    Compatibility,
    CookieBrowser,
    ExtensionSetup,
    InstalledBrowser,
    MediaQuality,
    Settings,
    ThemePreference,
    ToolState,
    ToolsStatus,
  } from '#lib/types.ts';
  import { closeWindow } from '#lib/windows.ts';

  type Tab = 'general' | 'apparence' | 'connexions' | 'videos' | 'navigateur' | 'fenetres';
  type NumberKey = 'maxConcurrentDownloads' | 'connectionsPerDownload' | 'maxRetries';

  const TABS: readonly { id: Tab; label: string }[] = [
    { id: 'general', label: 'Général' },
    { id: 'apparence', label: 'Apparence' },
    { id: 'connexions', label: 'Connexions' },
    { id: 'videos', label: 'Vidéos' },
    { id: 'navigateur', label: 'Navigateur' },
    { id: 'fenetres', label: 'Fenêtres' },
  ];

  /** Onglet de chaque réglage que le backend peut refuser. */
  const FIELD_TAB: Readonly<Record<string, Tab>> = {
    defaultSaveDirectory: 'general',
    maxConcurrentDownloads: 'connexions',
    connectionsPerDownload: 'connexions',
    maxRetries: 'connexions',
    speedLimitBytesPerSecond: 'connexions',
    customFont: 'apparence',
  };

  const FONTS = [
    { value: 'tresse', label: 'Bricolage Grotesque' },
    { value: 'systeme', label: 'Police du système' },
    { value: 'autre', label: 'Autre' },
  ] as const satisfies readonly { value: FontChoice; label: string }[];
  const SIZES = TEXT_SIZES.map((size) => ({ value: String(size), label: `${size} %` }));
  const DENSITIES = [
    { value: 'confort', label: 'Confort' },
    { value: 'compacte', label: 'Compacte' },
  ] as const satisfies readonly { value: Density; label: string }[];
  const FORMATS = [
    { value: 'compatible', label: 'MP4 · lu partout' },
    { value: 'bestQuality', label: 'MKV · qualité maximale' },
  ] as const satisfies readonly { value: Compatibility; label: string }[];
  const THEMES = [
    { value: 'system', label: 'Comme le système' },
    { value: 'light', label: 'Clair' },
    { value: 'dark', label: 'Sombre' },
  ] as const satisfies readonly { value: ThemePreference; label: string }[];

  const NUMBER_KEYS: readonly NumberKey[] = ['maxConcurrentDownloads', 'connectionsPerDownload', 'maxRetries'];

  const QUALITIES: readonly { value: MediaQuality; label: string }[] = [
    { value: 'best', label: 'La meilleure disponible' },
    { value: '2160', label: '2160p (4K)' },
    { value: '1440', label: '1440p' },
    { value: '1080', label: '1080p (Full HD)' },
    { value: '720', label: '720p' },
    { value: '480', label: '480p' },
    { value: '360', label: '360p' },
    { value: 'mp3', label: 'Audio seul, MP3' },
    { value: 'm4a', label: 'Audio seul, M4A' },
  ];

  const BROWSERS: readonly { value: CookieBrowser; label: string }[] = [
    { value: 'firefox', label: 'Firefox' },
    { value: 'chrome', label: 'Chrome' },
    { value: 'edge', label: 'Edge' },
    { value: 'brave', label: 'Brave' },
    { value: 'opera', label: 'Opera' },
    { value: 'vivaldi', label: 'Vivaldi' },
  ];

  const TOOL_STATES: Record<ToolState, string> = {
    missing: 'à installer',
    installing: 'installation...',
    installed: 'installé',
  };

  interface Install {
    component: string;
    index: number;
    count: number;
    downloaded: number;
    total: number | undefined;
  }

  let tab = $state<Tab>('general');
  let saved = $state<Settings | null>(null);
  let draft = $state<Settings | null>(null);
  /** Apparence enregistrée (stockage local de l'interface) et brouillon, montré dans cette fenêtre. */
  let looks = $state<Appearance>(loadAppearance());
  let looksDraft = $state<Appearance>(loadAppearance());
  /** Taille du texte du brouillon, en texte pour le sélecteur segmenté. */
  let sizeText = $state(String(loadAppearance().size));
  let limitOn = $state(false);
  let limitKib = $state(1024);
  let invalid = $state<ReadonlySet<string>>(new Set());
  let notice = $state<string | null>(null);
  let justSaved = $state(false);
  let busy = $state(false);
  let tools = $state<ToolsStatus | null>(null);
  let install = $state<Install | null>(null);
  let browser = $state<BrowserStatus | null>(null);
  let browsers = $state<InstalledBrowser[] | null>(null);
  let setup = $state<{ browser: InstalledBrowser; result: ExtensionSetup } | null>(null);
  let setupBusy = $state(false);
  /** Chemin de l'extension dans le presse-papiers, à coller dans le sélecteur de fichiers. */
  let pathCopied = $state(false);
  /** Bloc des étapes : amené dans la vue, il apparaît sous la liste des navigateurs. */
  let stepsBlock = $state<HTMLElement | null>(null);

  /** Copie le chemin de l'extension : faux si le presse-papiers refuse (hors d'un clic, par exemple). */
  async function copyPath(path: string): Promise<boolean> {
    pathCopied = await copyText(path);
    return pathCopied;
  }

  /** Ajout de l'extension : ouvre la page d'extensions du navigateur et donne le chemin à y coller. */
  async function setupFor(item: InstalledBrowser): Promise<void> {
    // Dans le clic : l'adresse de la page d'extensions, à coller (famille Chromium).
    void copyText(item.extensionsPage);
    setupBusy = true;
    notice = null;
    pathCopied = false;
    try {
      const result = await api.setupExtension(item.id);
      setup = { browser: item, result };
      // Firefox et LibreWolf ouvrent eux-mêmes leur page : le presse-papiers sert au chemin du
      // fichier, collé ensuite dans le sélecteur. Sans succès, le bouton "Copier" reste.
      if (item.family !== 'chromium' && result.package) void copyPath(result.package);
      await tick();
      stepsBlock?.scrollIntoView({ block: 'nearest' });
      browsers = await api.listBrowsers().catch(() => browsers);
    } catch (error) {
      notice = toApiError(error).message;
    } finally {
      setupBusy = false;
    }
  }

  /** Découpe une étape : les touches (Ctrl+L, Entrée...) aux rangs impairs, affichées en touches. */
  function keys(step: string): string[] {
    return step.split(/(Ctrl\+[A-Z]|Entrée)/);
  }

  const candidate = $derived(draft ? withLimit(draft, limitOn, limitKib) : null);
  const settingsDirty = $derived(candidate !== null && saved !== null && !sameSettings(candidate, saved));
  const dirty = $derived(settingsDirty || !sameAppearance(looksDraft, looks));
  const missingTools = $derived(tools?.components.some((t) => t.state !== 'installed') ?? false);

  // Aperçu du thème et de l'apparence dans cette fenêtre ; les autres les reçoivent à l'enregistrement.
  $effect(() => {
    if (draft) applyTheme(draft.theme);
  });
  $effect(() => {
    looksDraft.size = TEXT_SIZES.find((size) => String(size) === sizeText) ?? 100;
  });
  $effect(() => {
    applyAppearance(looksDraft);
  });

  onMount(() => {
    void start();
  });

  async function start(): Promise<void> {
    if (!(await loadBasics()) || !app.settings) return;
    reset(app.settings);
    resetLooks(loadAppearance());
    await connect(onEvent);
    [tools, browser, browsers] = await Promise.all([
      api.toolsStatus().catch(() => null),
      api.browserStatus().catch(() => null),
      api.listBrowsers().catch(() => []),
    ]);
  }

  function reset(settings: Settings): void {
    saved = settings;
    draft = { ...settings };
    limitOn = settings.speedLimitBytesPerSecond !== undefined;
    limitKib = Math.round((settings.speedLimitBytesPerSecond ?? 1024 * 1024) / 1024);
    invalid = new Set();
  }

  function resetLooks(value: Appearance): void {
    looks = { ...value };
    looksDraft = { ...value };
    sizeText = String(value.size);
  }

  function withLimit(base: Settings, on: boolean, kib: number): Settings {
    const next = { ...base };
    if (on) next.speedLimitBytesPerSecond = Math.round(kib) * 1024;
    else delete next.speedLimitBytesPerSecond;
    return next;
  }

  /** Réglages plats (nombres, textes, booléens) : comparaison clé par clé. */
  function sameSettings(a: Settings, b: Settings): boolean {
    const keys = new Set([...Object.keys(a), ...Object.keys(b)]) as Set<keyof Settings>;
    return [...keys].every((key) => a[key] === b[key]);
  }

  function onEvent(event: BackendEvent): void {
    if (event.type === 'settingsChanged') {
      // Modifiés ailleurs : repris seulement si l'utilisateur n'a rien changé ici.
      if (!settingsDirty) reset(event.settings);
    } else if (event.type === 'toolsProgress') {
      install = { component: event.component, index: event.index, count: event.count, downloaded: event.downloaded, total: event.total };
      if (event.total !== undefined && event.downloaded >= event.total) void refreshTools(event.index >= event.count);
    }
  }

  async function refreshTools(last: boolean): Promise<void> {
    tools = await api.toolsStatus().catch(() => tools);
    if (last) install = null;
  }

  async function installTools(): Promise<void> {
    notice = null;
    try {
      await api.installTools();
      tools = await api.toolsStatus();
    } catch (error) {
      notice = toApiError(error).message;
    }
  }

  function showInvalid(fields: readonly string[], message: string): void {
    invalid = new Set(fields);
    notice = message;
    const first = fields[0];
    const target = first === undefined ? undefined : FIELD_TAB[first];
    if (target) tab = target;
  }

  async function save(): Promise<void> {
    if (!candidate || busy || !dirty) return;
    if (looksDraft.font === 'autre' && cleanFontName(looksDraft.customFont) === null) {
      showInvalid(['customFont'], "Nom de police : lettres, chiffres, espaces et tirets (64 au plus).");
      return;
    }
    const notNumbers: string[] = NUMBER_KEYS.filter((key) => !Number.isInteger(candidate[key]));
    if (limitOn && !Number.isFinite(limitKib)) notNumbers.push('speedLimitBytesPerSecond');
    if (notNumbers.length > 0) {
      showInvalid(notNumbers, 'Indiquez un nombre entier.');
      return;
    }
    busy = true;
    notice = null;
    try {
      if (settingsDirty) {
        const result = await api.updateSettings(candidate);
        app.settings = result;
        reset(result);
      }
      if (!sameAppearance(looksDraft, looks)) {
        if (!saveAppearance(looksDraft)) throw new Error("Apparence non enregistrée : le stockage de l'interface la refuse.");
        resetLooks(looksDraft);
      }
      justSaved = true;
    } catch (error) {
      const problem = toApiError(error);
      showInvalid(problem.fields ?? [], problem.message);
    } finally {
      busy = false;
    }
  }

  function setCookies(value: string): void {
    if (!draft) return;
    const browserChoice = BROWSERS.find((b) => b.value === value)?.value;
    if (browserChoice) draft.cookiesFromBrowser = browserChoice;
    else delete draft.cookiesFromBrowser;
  }

  /** Onglets au clavier (motif WAI-ARIA) : flèches, Début, Fin. */
  function onTabKey(event: KeyboardEvent, index: number): void {
    const moves: Record<string, number> = { ArrowRight: index + 1, ArrowLeft: index - 1, Home: 0, End: TABS.length - 1 };
    const move = moves[event.key];
    if (move === undefined) return;
    event.preventDefault();
    const next = TABS[(move + TABS.length) % TABS.length];
    if (!next) return;
    tab = next.id;
    document.getElementById(`onglet-${next.id}`)?.focus();
  }
</script>

<Window
  title="Réglages"
  subtitle={app.info ? `Tresse ${app.info.appVersion}${app.info.mode === 'simulation' ? ' · mode simulation' : ''}` : undefined}
  onescape={closeWindow}
>
  <div class="onglets" role="tablist" aria-label="Catégories de réglages">
    {#each TABS as item, index (item.id)}
      <button
        type="button"
        role="tab"
        id="onglet-{item.id}"
        aria-selected={tab === item.id}
        aria-controls="panneau"
        tabindex={tab === item.id ? 0 : -1}
        class:actif={tab === item.id}
        onclick={() => (tab = item.id)}
        onkeydown={(event) => onTabKey(event, index)}
      >
        {item.label}
      </button>
    {/each}
  </div>

  {#if draft}
    <div class="panneau" id="panneau" role="tabpanel" aria-labelledby="onglet-{tab}">
      {#if tab === 'general'}
        <label class="champ" class:invalide={invalid.has('defaultSaveDirectory')}>
          <span class="libelle">Dossier principal</span>
          <input bind:value={draft.defaultSaveDirectory} class="mono" maxlength="4096" spellcheck="false" />
        </label>
        <label class="option">
          <input type="checkbox" bind:checked={draft.sortByCategory} />
          <span><strong>Ranger par catégorie</strong><small>Un dossier par type de fichier.</small></span>
        </label>
        {#if app.info?.platform === 'linux'}
          <!-- Sous Windows, la marque Web (zone Internet) est toujours posée : rien à régler. -->
          <label class="option">
            <input type="checkbox" bind:checked={draft.recordOriginUrl} />
            <span title="Attribut étendu user.xdg.origin.url, sans identifiants ni paramètres"><strong>Noter l'adresse d'origine</strong><small>Visible dans certains gestionnaires de fichiers.</small></span>
          </label>
        {/if}
        <label class="option">
          <input type="checkbox" bind:checked={draft.monitorClipboard} />
          <span><strong>Surveiller le presse-papiers</strong><small>Propose les liens copiés.</small></span>
        </label>
        <label class="option">
          <input type="checkbox" bind:checked={draft.startWithSystem} />
          <span><strong>Démarrer avec le système</strong><small>Dans la zone de notification.</small></span>
        </label>
        <label class="option">
          <input type="checkbox" bind:checked={draft.checkUpdates} />
          <span><strong>Chercher les nouvelles versions</strong><small>Une fois par jour, sur GitHub ; rien ne s'installe sans vous.</small></span>
        </label>
        <label class="option">
          <input type="checkbox" bind:checked={draft.testVersions} />
          <span><strong>Recevoir les versions de test</strong><small>Les nouveautés en avance, parfois moins stables.</small></span>
        </label>
      {:else if tab === 'apparence'}
        <Segmented name="theme" legend="Thème" options={THEMES} bind:value={draft.theme} />
        <Segmented name="police" legend="Police" options={FONTS} bind:value={looksDraft.font} />
        {#if looksDraft.font === 'autre'}
          <label class="champ etroit-large" class:invalide={invalid.has('customFont')}>
            <span class="libelle">Nom d'une police installée</span>
            <input bind:value={looksDraft.customFont} maxlength="64" spellcheck="false" placeholder="Par exemple : Inter" />
          </label>
        {/if}
        <p class="apercu">Téléchargement terminé : 3,9 Go en 1 min 20 s.<span>debian-13-amd64-DVD-1.iso · 0123456789</span></p>
        <Segmented name="taille" legend="Taille du texte" options={SIZES} bind:value={sizeText} />
        <Segmented name="densite" legend="Densité" options={DENSITIES} bind:value={looksDraft.density} />
        <p class="aide">Police, taille et densité valent pour toutes les fenêtres de Tresse sur cet ordinateur.</p>
      {:else if tab === 'connexions'}
        <div class="grille">
          <label class="champ" class:invalide={invalid.has('maxConcurrentDownloads')}>
            <span class="libelle">Téléchargements simultanés</span>
            <input type="number" min="1" max="10" step="1" bind:value={draft.maxConcurrentDownloads} />
          </label>
          <label class="champ" class:invalide={invalid.has('connectionsPerDownload')}>
            <span class="libelle">Connexions par fichier</span>
            <input type="number" min="1" max="16" step="1" bind:value={draft.connectionsPerDownload} />
          </label>
        </div>
        <label class="option">
          <input type="checkbox" bind:checked={limitOn} />
          <span><strong>Limiter la vitesse</strong><small>Pour tous les téléchargements.</small></span>
        </label>
        {#if limitOn}
          <label class="champ etroit" class:invalide={invalid.has('speedLimitBytesPerSecond')}>
            <span class="libelle">Limite (Kio/s)</span>
            <input type="number" min="64" step="64" bind:value={limitKib} />
          </label>
        {/if}
        <label class="option">
          <input type="checkbox" bind:checked={draft.autoRetry} />
          <span><strong>Réessayer tout seul</strong><small>Après une coupure ou un serveur saturé.</small></span>
        </label>
        <label class="champ etroit" class:invalide={invalid.has('maxRetries')}>
          <span class="libelle">Tentatives au plus</span>
          <input type="number" min="1" max="100" step="1" bind:value={draft.maxRetries} disabled={!draft.autoRetry} />
        </label>
      {:else if tab === 'videos'}
        <div class="grille">
          <label class="champ">
            <span class="libelle">Qualité proposée</span>
            <select bind:value={draft.mediaQuality}>
              {#each QUALITIES as quality (quality.value)}<option value={quality.value}>{quality.label}</option>{/each}
            </select>
          </label>
          <label class="champ">
            <span class="libelle">Cookies du navigateur</span>
            <select value={draft.cookiesFromBrowser ?? ''} onchange={(e) => setCookies(e.currentTarget.value)}>
              <option value="">Aucun</option>
              {#each BROWSERS as item (item.value)}<option value={item.value}>{item.label}</option>{/each}
            </select>
          </label>
        </div>
        <p class="aide">Cookies : pour les vidéos réservées aux comptes connectés.</p>
        <Segmented name="format" legend="Format proposé" options={FORMATS} bind:value={draft.mediaCompatibility} />
        <label class="option">
          <input type="checkbox" checked={draft.mediaSubtitles === 'embedFrEn'} onchange={(e) => draft && (draft.mediaSubtitles = e.currentTarget.checked ? 'embedFrEn' : 'none')} />
          <span><strong>Sous-titres français et anglais</strong><small>Si le site en propose.</small></span>
        </label>
        <label class="option">
          <input type="checkbox" bind:checked={draft.playlistSubfolder} />
          <span><strong>Un sous-dossier par playlist</strong></span>
        </label>

        <section class="groupe" aria-labelledby="titre-outils">
          <h2 class="libelle" id="titre-outils">Composants vidéo</h2>
          <p class="aide">Téléchargés une fois, à votre demande.</p>
          {#if tools}
            <ul class="outils">
              {#each tools.components as tool (tool.name)}
                <li>
                  <span class="mono">{tool.name}</span>
                  <span class="etat-outil" class:ok={tool.state === 'installed'}>{TOOL_STATES[tool.state]}{tool.version ? ` (${tool.version})` : ''}</span>
                </li>
              {/each}
            </ul>
          {/if}
          {#if install}
            <div class="installation" role="status">
              <span>{install.component} ({install.index} sur {install.count}) : {formatBytes(install.downloaded)}{install.total ? ` sur ${formatBytes(install.total)}` : ''}</span>
              <span class="piste"><span class="rempli" style:width="{install.total ? Math.min(100, (install.downloaded / install.total) * 100) : 0}%"></span></span>
            </div>
          {/if}
          {#if missingTools}
            <div><Button icon="telecharger" disabled={install !== null} onclick={installTools}>Installer les composants</Button></div>
          {/if}
        </section>
      {:else if tab === 'navigateur'}
        <div class="liaison">
          <span class="carre" class:ok={browser?.lastContact !== undefined}></span>
          <div>
            <p class="fort">
              {browser?.lastContact !== undefined
                ? 'Extension reliée'
                : browser?.hostRegistered
                  ? 'Extension à ajouter'
                  : 'Navigateurs non reliés'}
            </p>
            <p class="aide">
              {browser?.lastContact ? `Dernier contact : ${formatDate(browser.lastContact)}` : 'Aucun contact pour le moment'}
            </p>
          </div>
        </div>
        <section class="groupe" aria-labelledby="titre-navigateurs">
          <h2 class="libelle" id="titre-navigateurs">Ajouter l'extension à un navigateur</h2>
          {#if browsers === null}
            <p class="aide" role="status">Recherche des navigateurs...</p>
          {:else if browsers.length === 0}
            <p class="aide">Aucun navigateur pris en charge trouvé (Chrome, Chromium, Brave, Edge, Vivaldi, Firefox, LibreWolf).</p>
          {:else}
            <ul class="outils">
              {#each browsers as item (item.id)}
                <li class="navigateur">
                  <span class="carre" class:ok={item.hostDeclared} title={item.hostDeclared ? 'Tresse est déclaré à ce navigateur' : 'Tresse pas encore déclaré'}></span>
                  <span class="nom-navigateur">{item.name}</span>
                  <Button variant="discret" icon="navigateur" disabled={setupBusy} onclick={() => setupFor(item)}>Ajouter l'extension</Button>
                </li>
              {/each}
            </ul>
          {/if}
          {#if setup}
            <div class="etapes" role="status" bind:this={stepsBlock}>
              <p class="fort">
                {setup.browser.name} :
                {setup.result.pageOpened ? `page ${setup.result.extensionsPage} ouverte` : 'navigateur ouvert'}
              </p>
              <ol>
                {#each extensionSteps(setup.browser, setup.result, app.info?.platform) as step (step)}
                  <li>{#each keys(step) as part, index (index)}{#if index % 2 === 1}<kbd>{part}</kbd>{:else}{part}{/if}{/each}</li>
                {/each}
              </ol>
              {#if setup.result.package}
                {@const path = setup.result.package}
                <div class="chemin">
                  <code>{path}</code>
                  <Button variant="discret" icon={pathCopied ? 'coche' : 'dossier'} onclick={() => void copyPath(path)}>
                    {pathCopied ? 'Chemin copié' : 'Copier le chemin'}
                  </Button>
                </div>
              {/if}
            </div>
          {/if}
        </section>
        {#if app.info?.mode === 'simulation'}
          <p class="aide">Mode simulation : les boutons "Simuler" de la fenêtre principale imitent l'extension.</p>
        {/if}
      {:else}
        <label class="option">
          <input type="checkbox" bind:checked={draft.startBeforeConfirmation} />
          <span><strong>Commencer avant la confirmation</strong><small>Le fichier part pendant que vous choisissez.</small></span>
        </label>
        <label class="option">
          <input type="checkbox" bind:checked={draft.showProgressWindow} />
          <span><strong>Fenêtre de suivi</strong><small>Pour un fichier seul.</small></span>
        </label>
        <label class="option">
          <input type="checkbox" bind:checked={draft.showCompletedWindow} />
          <span><strong>Fenêtre de fin</strong><small>Pour ouvrir le fichier tout de suite.</small></span>
        </label>
        <label class="option">
          <input type="checkbox" bind:checked={draft.showFailureWindow} />
          <span><strong>Alerte d'échec</strong><small>Avec un bouton Réessayer.</small></span>
        </label>
      {/if}
    </div>
  {:else if !app.problem}
    <p class="aide" role="status">Chargement...</p>
  {/if}

  {#if notice}
    <p class="erreur" role="alert"><Icon name="alerte" /> <span>{notice}</span></p>
  {/if}

  {#snippet actions()}
    {#if justSaved && !dirty}<span class="enregistre"><Icon name="coche" /> Enregistré</span>{/if}
    {#if dirty && saved}
      <Button
        variant="discret"
        onclick={() => {
          if (saved) reset(saved);
          resetLooks(looks);
        }}>Rétablir</Button
      >
    {/if}
    <Button onclick={closeWindow}>{dirty ? 'Annuler' : 'Fermer'}</Button>
    <Button variant="principal" icon="coche" disabled={!dirty || busy} onclick={save}>Enregistrer</Button>
  {/snippet}
</Window>

<style>
  .onglets {
    display: flex;
    gap: 2px;
    border-bottom: 1px solid var(--separateur);
  }
  .onglets button {
    padding: 8px 14px;
    border: 0;
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
    background: transparent;
    color: var(--texte-doux);
    font-weight: 500;
    cursor: pointer;
  }
  .onglets button.actif {
    border-bottom-color: var(--accent);
    color: var(--texte);
  }
  @media (hover: hover) and (pointer: fine) {
    .onglets button:not(.actif):hover {
      background: var(--surface-haute);
    }
  }
  .panneau {
    display: grid;
    gap: 14px;
  }
  .grille {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 14px;
  }
  .champ {
    display: grid;
    gap: 4px;
  }
  .etroit {
    max-width: 240px;
  }
  .etroit-large {
    max-width: 360px;
  }
  .apercu {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 14px 16px;
    border: 1px solid var(--separateur);
    border-radius: var(--rayon-carte);
    background: var(--surface);
    font-size: 16px;
    line-height: 22px;
    font-weight: 600;
  }
  .apercu span {
    font-size: 13px;
    font-weight: 400;
    color: var(--texte-doux);
  }
  .invalide input {
    border-color: var(--erreur);
    outline: 1px solid var(--erreur);
  }
  .invalide .libelle {
    color: var(--erreur);
  }
  .option {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .option input {
    min-height: 0;
    margin-top: 3px;
  }
  .option span {
    display: grid;
    gap: 2px;
  }
  .option strong {
    font-weight: 500;
  }
  .option small {
    font-size: 13px;
    color: var(--texte-discret);
  }
  .aide {
    margin: 0;
    color: var(--texte-discret);
    font-size: 13px;
  }
  .groupe {
    display: grid;
    gap: 8px;
    padding-top: 14px;
    border-top: 1px solid var(--separateur);
  }
  .groupe h2 {
    margin: 0;
  }
  .outils {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--separateur);
    background: var(--surface);
  }
  .outils li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--separateur);
  }
  .etat-outil {
    color: var(--texte-discret);
  }
  .etat-outil.ok {
    color: var(--succes);
  }
  .installation {
    display: grid;
    gap: 6px;
    font-size: 13px;
    color: var(--texte-doux);
  }
  .piste {
    display: block;
    height: 8px;
    background: var(--piste);
  }
  .rempli {
    display: block;
    height: 100%;
    background: var(--brin-1);
  }
  .liaison {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border: 1px solid var(--separateur);
    background: var(--surface);
  }
  .liaison p {
    margin: 0;
  }
  .fort {
    font-weight: 600;
  }
  .carre {
    width: 12px;
    height: 12px;
    flex: none;
    background: var(--texte-discret);
  }
  .carre.ok {
    background: var(--succes);
  }
  .navigateur {
    align-items: center;
  }
  .nom-navigateur {
    flex: 1;
  }
  .etapes {
    display: grid;
    gap: 6px;
    padding: 10px 14px;
    border: 1px solid var(--separateur);
    background: var(--surface);
    font-size: 13px;
  }
  .etapes p,
  .etapes ol {
    margin: 0;
  }
  .etapes ol {
    display: grid;
    gap: 4px;
    padding-left: 20px;
  }
  .chemin {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .chemin code {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    user-select: all;
  }
  .erreur {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--erreur);
  }
  .enregistre {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-right: auto;
    color: var(--succes);
  }
</style>
