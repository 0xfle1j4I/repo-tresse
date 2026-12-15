<script lang="ts">
  // Fenêtre "Ajouter" (Ctrl+N) : une ou plusieurs adresses. Une page vidéo seule ouvre le choix de
  // qualité (UI-13) ; un lot est ajouté avec les options des réglages, sans fenêtre par élément (UI-04).
  // Une adresse déjà dans la liste et inachevée est reprise au lieu d'être doublée (NEW-27).
  import { onMount } from 'svelte';
  import { MAX_ADDRESSES, MAX_TEXT, parseAddresses } from '#lib/addresses.ts';
  import { api, toApiError } from '#lib/api/client.ts';
  import { duplicateNote, planAdditions } from '#lib/duplicates.ts';
  import Button from '#lib/components/Button.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import MediaChooser from '#lib/components/MediaChooser.svelte';
  import Segmented from '#lib/components/Segmented.svelte';
  import Window from '#lib/components/Window.svelte';
  import { countLabel } from '#lib/format.ts';
  import { app, loadBasics } from '#lib/stores/app.svelte.ts';
  import type { DownloadSnapshot, FoundDownload, StartMode } from '#lib/types.ts';
  import { closeWindow, mediaDefaults, trackAlone } from '#lib/windows.ts';

  let text = $state('');
  let fileName = $state('');
  let startMode = $state<StartMode>('now');
  const STARTS = [
    { value: 'now', label: 'Tout de suite' },
    { value: 'paused', label: 'En pause' },
  ] as const satisfies readonly { value: StartMode; label: string }[];
  let ready = $state(false);
  let busy = $state(false);
  let problem = $state<string | null>(null);
  let mediaUrl = $state<string | null>(null);
  let field: HTMLTextAreaElement | undefined = $state();

  const parsed = $derived(parseAddresses(text));
  const count = $derived(parsed.addresses.length);
  const canSubmit = $derived(ready && !busy && count > 0 && parsed.dropped === 0);
  /** Téléchargements déjà présents pour les adresses saisies, relus pendant la saisie. */
  let found = $state<FoundDownload[]>([]);
  const plan = $derived(planAdditions(parsed.addresses, found, startMode));
  const known = $derived(duplicateNote(plan));
  let lookup = 0;

  $effect(() => {
    const urls = parsed.addresses;
    const ticket = ++lookup;
    if (urls.length === 0 || parsed.dropped > 0) {
      found = [];
      return;
    }
    const timer = setTimeout(() => {
      void findExisting(urls).then((result) => {
        if (ticket === lookup) found = result;
      });
    }, 250);
    return () => clearTimeout(timer);
  });

  /** Sans réponse (ancien service, erreur), rien n'est connu : les adresses sont ajoutées. */
  async function findExisting(urls: readonly string[]): Promise<FoundDownload[]> {
    try {
      return (await api.findByAddress({ urls: [...urls] })).found;
    } catch {
      return [];
    }
  }

  onMount(() => {
    field?.focus();
    void loadBasics().then((ok) => (ready = ok));
    void prefill();
  });

  /** Adresse remise par la fenêtre principale (lien copié, UI-07) : à l'ouverture, et en reprenant
   * le focus si la fenêtre était déjà ouverte. Ajoutée à la suite de ce qui est déjà saisi. */
  async function prefill(): Promise<void> {
    const payload = await api.takeWindowPayload().catch(() => null);
    if (payload?.type !== 'ajouter') return;
    const fresh = payload.urls.filter((url) => !text.includes(url));
    if (fresh.length === 0) return;
    text = text.trim() ? `${text.trimEnd()}\n${fresh.join('\n')}` : fresh.join('\n');
  }

  async function submit(): Promise<void> {
    if (!canSubmit) return;
    busy = true;
    problem = null;
    const current = planAdditions(parsed.addresses, await findExisting(parsed.addresses), startMode);
    try {
      const resumed = await resume(current.resume);
      if (resumed === null) return;
      const known = [...resumed, ...current.keep];
      const [first] = current.add;
      if (current.add.length === 0) await finish(known);
      else if (count === 1 && first !== undefined) await addOne(first);
      else await addMany(current.add, known);
    } finally {
      busy = false;
    }
  }

  /** Relance les inachevés déjà dans la liste ; `null` (et le problème affiché) si l'un est refusé. */
  async function resume(list: readonly DownloadSnapshot[]): Promise<DownloadSnapshot[] | null> {
    const out: DownloadSnapshot[] = [];
    for (const download of list) {
      try {
        out.push(await api.start(download.id));
      } catch (error) {
        problem = `${download.displayName} : ${toApiError(error).message}`;
        return null;
      }
    }
    return out;
  }

  async function addOne(url: string): Promise<void> {
    try {
      const { kind } = await api.classify(url);
      if (kind === 'media') {
        mediaUrl = url;
        return;
      }
      const name = fileName.trim();
      const added = await api.add({ url, startMode, ...(name ? { fileName: name } : {}) });
      await finish([added]);
    } catch (error) {
      problem = toApiError(error).message;
    }
  }

  async function addMany(list: readonly string[], known: readonly DownloadSnapshot[]): Promise<void> {
    const options = mediaDefaults(app.settings);
    const added: DownloadSnapshot[] = [...known];
    const refused: string[] = [];
    let reason = '';
    for (const url of list) {
      try {
        const { kind } = await api.classify(url);
        added.push(kind === 'media' ? await api.addMedia({ url, options, startMode }) : await api.add({ url, startMode }));
      } catch (error) {
        refused.push(url);
        reason = toApiError(error).message;
      }
    }
    if (refused.length === 0) {
      await finish(added);
      return;
    }
    // Les adresses refusées restent dans la zone de saisie, pour être corrigées.
    text = refused.join('\n');
    problem = `${countLabel(added.length - known.length, 'adresse ajoutée', 'adresses ajoutées')}, ${countLabel(refused.length, 'refusée (restée ci-dessus)', 'refusées (restées ci-dessus)')}. ${reason}`;
  }

  async function finish(added: DownloadSnapshot[], mode: StartMode = startMode): Promise<void> {
    await trackAlone(added, mode);
    await closeWindow();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      void submit();
    }
  }
</script>

<svelte:window onfocus={() => void prefill()} />

{#if mediaUrl}
  <MediaChooser url={mediaUrl} {startMode} oncancel={() => (mediaUrl = null)} ondone={finish} />
{:else}
  <Window title="Ajouter des téléchargements" subtitle="Une adresse par ligne : fichiers, vidéos, playlists." onescape={closeWindow}>
    <label class="champ">
      <span class="libelle">Adresses</span>
      <textarea
        bind:this={field}
        bind:value={text}
        class="mono"
        rows="6"
        maxlength={MAX_TEXT}
        spellcheck="false"
        autocomplete="off"
        placeholder="https://"
        {onkeydown}
      ></textarea>
    </label>
    {#if parsed.dropped > 0}
      <p class="erreur" role="alert"><Icon name="alerte" /> <span>{MAX_ADDRESSES} adresses au plus à la fois : retirez-en {parsed.dropped}.</span></p>
    {/if}
    {#if problem}
      <p class="erreur" role="alert"><Icon name="alerte" /> <span>{problem}</span></p>
    {/if}
    {#if known}
      <p class="info" role="status"><Icon name="info" /> <span>{known}.</span></p>
    {/if}
    {#if count === 1}
      <label class="champ">
        <span class="libelle">Nom du fichier (facultatif)</span>
        <input bind:value={fileName} maxlength="255" placeholder="Automatique" {onkeydown} />
      </label>
    {/if}
    <Segmented name="demarrage" legend="Démarrage" options={STARTS} bind:value={startMode} />
    {#if app.settings}
      <p class="discret">
        Dans <span class="mono">{app.settings.defaultSaveDirectory}</span>{app.settings.sortByCategory ? ' (par catégorie)' : ''}
      </p>
    {/if}

    {#snippet note()}
      <span class="chiffres">{countLabel(count, 'adresse', 'adresses')}</span> · <kbd>Ctrl+Entrée</kbd>
    {/snippet}
    {#snippet actions()}
      <Button variant="discret" onclick={closeWindow}>Annuler</Button>
      <Button variant="principal" icon="telecharger" disabled={!canSubmit} onclick={submit}>{busy ? 'Ajout...' : 'Télécharger'}</Button>
    {/snippet}
  </Window>
{/if}

<style>
  .champ {
    display: grid;
    gap: 4px;
  }
  textarea {
    resize: vertical;
    min-height: 136px;
    font-size: 13px;
    line-height: 20px;
  }
  .discret {
    margin: 0;
    color: var(--texte-discret);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .erreur,
  .info {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--erreur);
  }
  .info {
    color: var(--texte-discret);
    font-size: 13px;
  }
</style>
