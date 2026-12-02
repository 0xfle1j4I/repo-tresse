<script lang="ts">
  // Fenêtre "Ajouter" (Ctrl+N) : une ou plusieurs adresses. Une page vidéo seule ouvre le choix de
  // qualité (UI-13) ; un lot est ajouté avec les options des réglages, sans fenêtre par élément (UI-04).
  import { onMount } from 'svelte';
  import { MAX_ADDRESSES, MAX_TEXT, parseAddresses } from '#lib/addresses.ts';
  import { api, toApiError } from '#lib/api/client.ts';
  import Button from '#lib/components/Button.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import MediaChooser from '#lib/components/MediaChooser.svelte';
  import Window from '#lib/components/Window.svelte';
  import { countLabel } from '#lib/format.ts';
  import { app, loadBasics } from '#lib/stores/app.svelte.ts';
  import type { DownloadSnapshot, StartMode } from '#lib/types.ts';
  import { closeWindow, mediaDefaults, trackAlone } from '#lib/windows.ts';

  let text = $state('');
  let fileName = $state('');
  let startMode = $state<StartMode>('now');
  let ready = $state(false);
  let busy = $state(false);
  let problem = $state<string | null>(null);
  let mediaUrl = $state<string | null>(null);
  let field: HTMLTextAreaElement | undefined = $state();

  const parsed = $derived(parseAddresses(text));
  const count = $derived(parsed.addresses.length);
  const canSubmit = $derived(ready && !busy && count > 0 && parsed.dropped === 0);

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
    const [first] = parsed.addresses;
    try {
      if (count === 1 && first !== undefined) await addOne(first);
      else await addMany(parsed.addresses);
    } finally {
      busy = false;
    }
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

  async function addMany(list: readonly string[]): Promise<void> {
    const options = mediaDefaults(app.settings);
    const added: DownloadSnapshot[] = [];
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
    problem = `${countLabel(added.length, 'adresse ajoutée', 'adresses ajoutées')}, ${countLabel(refused.length, 'refusée (restée ci-dessus)', 'refusées (restées ci-dessus)')}. ${reason}`;
  }

  async function finish(added: DownloadSnapshot[]): Promise<void> {
    await trackAlone(added, startMode);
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
  <Window title="Ajouter des téléchargements" subtitle="Fichiers, pages vidéo ou playlists : une adresse par ligne." onescape={closeWindow}>
    <label class="champ">
      <span class="libelle">Adresses</span>
      <textarea
        bind:this={field}
        bind:value={text}
        class="mono"
        rows="4"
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
    {#if count === 1}
      <label class="champ">
        <span class="libelle">Nom du fichier (facultatif)</span>
        <input bind:value={fileName} maxlength="255" placeholder="Celui donné par le serveur" {onkeydown} />
      </label>
    {/if}
    <fieldset class="ligne">
      <legend class="libelle">Démarrage</legend>
      <label class="case"><input type="radio" name="demarrage" value="now" bind:group={startMode} /> Tout de suite</label>
      <label class="case"><input type="radio" name="demarrage" value="paused" bind:group={startMode} /> Plus tard (ajouté en pause)</label>
    </fieldset>
    {#if app.settings}
      <p class="discret">
        Rangement dans <span class="mono">{app.settings.defaultSaveDirectory}</span>{app.settings.sortByCategory ? ', sous-dossier de la catégorie' : ''}.
      </p>
    {/if}

    {#snippet actions()}
      <span class="compte">{countLabel(count, 'adresse', 'adresses')} · Ctrl+Entrée pour valider</span>
      <Button onclick={closeWindow}>Annuler</Button>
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
    min-height: 96px;
    font-size: 13px;
    line-height: 20px;
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
  }
  .ligne {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
  }
  .ligne legend {
    width: 100%;
    margin-bottom: 6px;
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
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .erreur {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--erreur);
  }
  .compte {
    margin-right: auto;
    color: var(--texte-discret);
    font-size: 13px;
  }
</style>
