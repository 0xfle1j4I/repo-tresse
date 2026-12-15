<script lang="ts">
  // Liens envoyés par le navigateur (UI-14) : liste filtrable à cocher. Les fichiers sont ajoutés
  // tels quels, les pages vidéo avec les options des réglages ; un seul lien choisi ouvre son
  // suivi, un lot n'ouvre aucune fenêtre (UI-04).
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import Button from '#lib/components/Button.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import Window from '#lib/components/Window.svelte';
  import { countLabel, plainText } from '#lib/format.ts';
  import { CATEGORY_LABELS } from '#lib/labels.ts';
  import { filterWords, isDownloadable, matchesFilter, MAX_LINKS, toRow, type LinkRow } from '#lib/links.ts';
  import { app, loadBasics } from '#lib/stores/app.svelte.ts';
  import type { ClassifyResult, DownloadSnapshot, LinkItem } from '#lib/types.ts';
  import { closeWindow, mediaDefaults, trackAlone } from '#lib/windows.ts';

  /** Classements envoyés en même temps au backend. */
  const BATCH = 50;

  let rows = $state<LinkRow[]>([]);
  let chosen = $state<ReadonlySet<number>>(new Set());
  let filter = $state('');
  let skipped = $state(0);
  let pageTitle = $state('');
  let phase = $state<'attente' | 'pret' | 'vide' | 'envoi'>('attente');
  let problem = $state<string | null>(null);

  const words = $derived(filterWords(filter));
  const visible = $derived(rows.filter((row) => matchesFilter(row, words)));

  onMount(() => {
    void start();
  });

  async function start(): Promise<void> {
    try {
      if (!(await loadBasics())) {
        phase = 'vide';
        return;
      }
      const received = await api.takeWindowPayload();
      if (received?.type !== 'links') {
        phase = 'vide';
        return;
      }
      pageTitle = plainText(received.pageTitle);
      const links = received.links.slice(0, MAX_LINKS);
      const next = await classifyAll(links);
      skipped = received.links.length - next.length;
      rows = next;
      chosen = new Set(next.filter(isDownloadable).map((row) => row.index));
      phase = 'pret';
    } catch (error) {
      app.problem = toApiError(error).message;
      phase = 'vide';
    }
  }

  /** Nature et catégorie de chaque lien (backend), par paquets ; les adresses refusées sont ignorées. */
  async function classifyAll(links: readonly LinkItem[]): Promise<LinkRow[]> {
    const out: LinkRow[] = [];
    for (let start = 0; start < links.length; start += BATCH) {
      const batch = links.slice(start, start + BATCH);
      // Une adresse refusée (mailto:, javascript:, ftp:...) n'est pas proposée, comme dans IDM-REA.
      const results = await Promise.all(batch.map((link) => api.classify(link.url).catch((): ClassifyResult | null => null)));
      results.forEach((result, offset) => {
        const link = batch[offset];
        if (result && link) out.push(toRow(link, start + offset, result));
      });
    }
    return out;
  }

  function setChosen(list: readonly LinkRow[], selected: boolean): void {
    const next = new Set(chosen);
    for (const row of list) {
      if (selected) next.add(row.index);
      else next.delete(row.index);
    }
    chosen = next;
  }

  function toggle(index: number): void {
    const next = new Set(chosen);
    if (next.has(index)) next.delete(index);
    else next.add(index);
    chosen = next;
  }

  async function download(): Promise<void> {
    const selected = rows.filter((row) => chosen.has(row.index));
    if (selected.length === 0 || phase !== 'pret') return;
    phase = 'envoi';
    problem = null;
    const options = mediaDefaults(app.settings);
    const added: DownloadSnapshot[] = [];
    const failed = new Set<number>();
    let reason = '';
    for (const row of selected) {
      try {
        added.push(
          row.kind === 'media'
            ? await api.addMedia({ url: row.url, options, startMode: 'now' })
            : await api.add({ url: row.url, startMode: 'now' }),
        );
      } catch (error) {
        failed.add(row.index);
        reason = toApiError(error).message;
      }
    }
    if (failed.size === 0) {
      await trackAlone(added, 'now');
      await closeWindow();
      return;
    }
    // Seuls les liens refusés restent cochés : réessayer n'ajoute pas deux fois les autres.
    chosen = failed;
    problem = `${countLabel(added.length, 'lien ajouté', 'liens ajoutés')}, ${countLabel(failed.size, 'refusé (resté coché)', 'refusés (restés cochés)')}. ${reason}`;
    phase = 'pret';
  }
</script>

<Window title="Liens de la page" subtitle={pageTitle || undefined} onescape={closeWindow}>
  {#if phase === 'attente'}
    <p class="discret" role="status"><Icon name="attente" /> Examen des liens...</p>
  {:else if phase === 'vide' && !app.problem}
    <p class="discret">Plus de liens : relancez depuis le navigateur.</p>
  {:else if rows.length > 0}
    <div class="outils">
      <label class="filtre">
        <Icon name="recherche" />
        <span class="visuellement-cache">Filtrer</span>
        <input bind:value={filter} type="search" placeholder="Filtrer : .zip .pdf, un mot..." />
      </label>
      <span class="choix">
      <Button variant="discret" onclick={() => (chosen = new Set(rows.filter(isDownloadable).map((row) => row.index)))}>Cocher les fichiers</Button>
      <Button variant="discret" onclick={() => setChosen(visible, true)}>Tout cocher</Button>
      <Button variant="discret" onclick={() => setChosen(visible, false)}>Tout décocher</Button>
      </span>
    </div>
    <div class="liste" role="group" aria-label="Liens">
      {#each visible as row (row.index)}
        <label class="lien" class:coche={chosen.has(row.index)} title={row.url}>
          <input type="checkbox" checked={chosen.has(row.index)} onchange={() => toggle(row.index)} />
          <span class="vignette" title={row.kind === 'media' ? 'Page vidéo' : CATEGORY_LABELS[row.category]}>
            <Icon name={row.kind === 'media' ? 'videos' : row.category} />
          </span>
          <span class="textes">
            <span class="nom">{row.name}</span>
            <span class="adresse mono">{row.url}</span>
          </span>
          {#if row.kind === 'media'}<span class="etiquette">vidéo</span>{/if}
        </label>
      {:else}
        <p class="discret vide">Aucun lien ne correspond au filtre.</p>
      {/each}
    </div>
  {:else if phase === 'pret'}
    <p class="discret">Aucun lien téléchargeable sur cette page.</p>
  {/if}
  {#if problem}
    <p class="erreur" role="alert"><Icon name="alerte" /> <span>{problem}</span></p>
  {/if}

  {#snippet note()}
    {#if rows.length > 0}
      <span class="chiffres">
        {countLabel(rows.length, 'lien', 'liens')}, <strong>{countLabel(chosen.size, 'coché', 'cochés')}</strong>{skipped > 0
          ? ` · ${countLabel(skipped, 'ignoré', 'ignorés')}`
          : ''}
      </span>
    {/if}
  {/snippet}
  {#snippet actions()}
    <Button variant="discret" onclick={closeWindow}>Annuler</Button>
    <Button variant="principal" icon="telecharger" disabled={chosen.size === 0 || phase !== 'pret'} onclick={download}>
      {chosen.size > 1 ? `Télécharger (${chosen.size})` : 'Télécharger'}
    </Button>
  {/snippet}
</Window>

<style>
  .outils {
    display: flex;
    align-items: center;
    gap: 6px 10px;
    flex-wrap: wrap;
  }
  .filtre {
    position: relative;
    display: flex;
    align-items: center;
    flex: 1 1 220px;
    color: var(--texte-discret);
  }
  .filtre :global(.icone) {
    position: absolute;
    left: 12px;
    pointer-events: none;
  }
  .filtre input {
    flex: 1;
    min-width: 0;
    padding-left: 36px;
    border-radius: var(--rayon-pastille);
  }
  .choix {
    display: flex;
    flex-wrap: wrap;
  }
  /* Six lignes entières : la liste ne s'arrête jamais au milieu d'un lien (fenêtre 640x560). */
  .liste {
    display: grid;
    align-content: start;
    max-height: calc(6 * 46px + 2px);
    overflow-y: auto;
    border: 1px solid var(--separateur);
    border-radius: var(--rayon-carte);
    background: var(--surface);
  }
  .lien {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 46px;
    box-sizing: border-box;
    padding: 0 12px;
    border-bottom: 1px solid var(--separateur);
    cursor: pointer;
  }
  .lien:last-child {
    border-bottom: 0;
  }
  .lien.coche {
    background: var(--surface-haute);
  }
  .vignette {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: var(--rayon-champ);
    background: var(--surface-haute);
    color: var(--texte-doux);
  }
  .coche .vignette {
    background: var(--surface);
  }
  .textes {
    display: grid;
    flex: 1;
    min-width: 0;
  }
  .nom,
  .adresse {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nom {
    font-weight: 500;
  }
  .adresse {
    font-size: 11px;
    line-height: 16px;
    color: var(--texte-discret);
  }
  .etiquette {
    padding: 1px 10px;
    border-radius: var(--rayon-pastille);
    background: color-mix(in srgb, var(--texte) 9%, transparent);
    font-size: 12px;
    color: var(--texte-doux);
  }
  .discret {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--texte-discret);
    font-size: 13px;
  }
  .vide {
    padding: 12px;
  }
  .erreur {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--erreur);
  }
</style>
