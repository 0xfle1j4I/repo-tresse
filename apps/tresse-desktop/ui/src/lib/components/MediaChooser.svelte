<script lang="ts">
  // Choix d'une vidéo (UI-13) : analyse, qualités avec taille estimée, format, sous-titres, nom,
  // playlist à cocher. Fenêtre vidéo du navigateur, et "Ajouter" quand l'adresse est une page vidéo.
  // Les réglages (app.settings) doivent être chargés avant l'affichage : ils donnent les défauts.
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import { countLabel, formatBytes, formatDuration, plainText } from '#lib/format.ts';
  import { app } from '#lib/stores/app.svelte.ts';
  import type { Compatibility, DownloadSnapshot, MediaInfo, MediaOptions, MediaQuality, StartMode, Subtitles } from '#lib/types.ts';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import Window from './Window.svelte';

  let {
    url,
    pageTitle,
    suggestedName,
    startMode = 'now',
    oncancel,
    ondone,
  }: {
    url: string;
    pageTitle?: string | undefined;
    suggestedName?: string | undefined;
    startMode?: StartMode;
    oncancel: () => void;
    ondone: (added: DownloadSnapshot[]) => void;
  } = $props();

  let info = $state<MediaInfo | null>(null);
  let problem = $state<string | null>(null);
  let phase = $state<'analyse' | 'pret' | 'envoi'>('analyse');
  let wholePlaylist = $state(false);
  let quality = $state<MediaQuality>('best');
  let compatibility = $state<Compatibility>('compatible');
  let subtitles = $state<Subtitles>('none');
  let title = $state('');
  let chosen = $state<ReadonlySet<number>>(new Set());

  const looksLikePlaylist = $derived(/[?&]list=|\/playlist|\/channel|\/@/i.test(url));
  const audioOnly = $derived(quality === 'mp3' || quality === 'm4a');
  const entries = $derived(info?.playlist?.entries ?? []);
  const canDownload = $derived(info !== null && phase === 'pret' && (entries.length === 0 || chosen.size > 0));

  onMount(() => {
    const settings = app.settings;
    if (settings) {
      quality = settings.mediaQuality;
      compatibility = settings.mediaCompatibility;
      subtitles = settings.mediaSubtitles;
    }
    void analyze();
  });

  async function analyze(): Promise<void> {
    phase = 'analyse';
    problem = null;
    try {
      const result = await api.analyze({ url, scope: wholePlaylist ? 'playlist' : 'single' });
      info = result;
      title = plainText(suggestedName ?? result.title, 200);
      chosen = new Set(result.playlist?.entries.map((e) => e.index) ?? []);
      if (!result.qualities.some((q) => q.quality === quality)) quality = result.qualities[0]?.quality ?? 'best';
    } catch (error) {
      problem = toApiError(error).message;
    } finally {
      phase = 'pret';
    }
  }

  async function download(): Promise<void> {
    if (!canDownload) return;
    phase = 'envoi';
    problem = null;
    const options: MediaOptions = { quality, compatibility, subtitles };
    const added: DownloadSnapshot[] = [];
    const done = new Set<number>();
    try {
      if (entries.length > 0) {
        for (const entry of entries) {
          if (!chosen.has(entry.index)) continue;
          added.push(await api.addMedia({ url: entry.url, options: { ...options, title: entry.title }, startMode }));
          done.add(entry.index);
        }
      } else {
        const name = title.trim();
        added.push(await api.addMedia({ url, options: name ? { ...options, title: name } : options, startMode }));
      }
      ondone(added);
    } catch (error) {
      const message = toApiError(error).message;
      // Les vidéos déjà ajoutées le restent : retirées du choix pour ne pas les ajouter deux fois.
      chosen = new Set([...chosen].filter((index) => !done.has(index)));
      problem = added.length > 0 ? `${countLabel(added.length, 'vidéo ajoutée', 'vidéos ajoutées')}, puis : ${message}` : message;
      phase = 'pret';
    }
  }

  function toggleEntry(index: number): void {
    const next = new Set(chosen);
    if (next.has(index)) next.delete(index);
    else next.add(index);
    chosen = next;
  }

  function chooseAll(all: boolean): void {
    chosen = all ? new Set(entries.map((e) => e.index)) : new Set();
  }
</script>

<Window title="Télécharger une vidéo" subtitle={plainText(pageTitle) || undefined} onescape={oncancel}>
  <p class="adresse mono" title={url}>{url}</p>
  {#if looksLikePlaylist}
    <label class="case">
      <input type="checkbox" bind:checked={wholePlaylist} onchange={analyze} disabled={phase !== 'pret'} />
      Toute la playlist ou la chaîne
    </label>
  {/if}

  {#if phase === 'analyse'}
    <p class="attente" role="status"><Icon name="attente" /> Analyse de la page : recherche du titre et des qualités...</p>
  {/if}
  {#if problem}
    <p class="erreur" role="alert"><Icon name="alerte" /> <span>{problem}</span></p>
    {#if !info && phase === 'pret'}
      <div><Button icon="reprendre" onclick={analyze}>Réessayer l'analyse</Button></div>
    {/if}
  {/if}

  {#if info}
    <div class="carte">
      <p class="titre">{plainText(info.playlist?.title ?? info.title)}</p>
      <p class="discret">
        {info.site}{info.durationSeconds ? ` · ${formatDuration(info.durationSeconds)}` : ''}{entries.length > 0
          ? ` · ${countLabel(entries.length, 'vidéo', 'vidéos')}`
          : ''}
      </p>
    </div>

    <fieldset>
      <legend class="libelle">Qualité</legend>
      <div class="qualites">
        {#each info.qualities as q (q.quality)}
          <label class="qualite" class:choisie={quality === q.quality}>
            <input type="radio" name="qualite" value={q.quality} bind:group={quality} />
            <span>{q.label}</span>
            <span class="discret">{q.estimatedBytes ? `env. ${formatBytes(q.estimatedBytes)}` : ''}</span>
          </label>
        {/each}
      </div>
    </fieldset>

    {#if !audioOnly}
      <fieldset class="ligne">
        <legend class="libelle">Format</legend>
        <label class="case"><input type="radio" name="format" value="compatible" bind:group={compatibility} /> MP4 compatible (H.264 + AAC)</label>
        <label class="case"><input type="radio" name="format" value="bestQuality" bind:group={compatibility} /> Meilleure qualité (MKV)</label>
      </fieldset>
      <label class="case">
        <input type="checkbox" checked={subtitles === 'embedFrEn'} onchange={(e) => (subtitles = e.currentTarget.checked ? 'embedFrEn' : 'none')} />
        Sous-titres français et anglais intégrés
      </label>
    {/if}

    {#if entries.length > 0}
      <fieldset>
        <legend class="libelle">Vidéos de la playlist ({chosen.size} sur {entries.length})</legend>
        <div class="boutons">
          <Button variant="discret" onclick={() => chooseAll(true)}>Tout cocher</Button>
          <Button variant="discret" onclick={() => chooseAll(false)}>Tout décocher</Button>
        </div>
        <div class="entrees">
          {#each entries as entry (entry.index)}
            <label class="case entree">
              <input type="checkbox" checked={chosen.has(entry.index)} onchange={() => toggleEntry(entry.index)} />
              <span class="num">{entry.index}.</span>
              <span class="texte">{plainText(entry.title)}</span>
              <span class="discret">{formatDuration(entry.durationSeconds)}</span>
            </label>
          {/each}
        </div>
      </fieldset>
    {:else}
      <label class="champ">
        <span class="libelle">Nom du fichier</span>
        <input bind:value={title} maxlength="200" onkeydown={(e) => e.key === 'Enter' && download()} />
      </label>
    {/if}
    <p class="discret">Rangement : {audioOnly ? 'Musique' : 'Vidéos'}{startMode === 'paused' ? ' · ajouté en pause' : ''}.</p>
  {/if}

  {#snippet actions()}
    <Button onclick={oncancel}>Annuler</Button>
    <Button variant="principal" icon="telecharger" disabled={!canDownload} onclick={download}>
      {entries.length > 0 ? `Télécharger ${countLabel(chosen.size, 'vidéo', 'vidéos')}` : 'Télécharger'}
    </Button>
  {/snippet}
</Window>

<style>
  .adresse {
    margin: 0;
    font-size: 12px;
    color: var(--texte-discret);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .carte {
    padding: 12px 14px;
    background: var(--surface);
    border: 1px solid var(--separateur);
  }
  .titre {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .discret {
    margin: 0;
    color: var(--texte-discret);
    font-size: 13px;
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .ligne {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
  }
  .ligne legend {
    width: 100%;
  }
  .qualites {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 6px;
  }
  .qualite {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 8px;
    padding: 8px 10px;
    border: 1px solid var(--separateur);
    background: var(--surface);
    cursor: pointer;
  }
  .qualite .discret {
    grid-column: 2;
  }
  .qualite.choisie {
    border-color: var(--accent);
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .qualite input,
  .case input {
    min-height: 0;
  }
  .case {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .boutons {
    display: flex;
    gap: 4px;
  }
  .entrees {
    display: grid;
    max-height: 220px;
    overflow-y: auto;
    border: 1px solid var(--separateur);
    background: var(--surface);
  }
  .entree {
    padding: 6px 10px;
    border-bottom: 1px solid var(--separateur);
  }
  .entree .texte {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .num {
    width: 24px;
    color: var(--texte-discret);
  }
  .champ {
    display: grid;
    gap: 4px;
  }
  .attente,
  .erreur {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
  }
  .attente {
    color: var(--texte-doux);
  }
  .erreur {
    color: var(--erreur);
  }
</style>
