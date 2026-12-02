<script lang="ts">
  // Liste des téléchargements, virtualisée (seules les lignes visibles existent dans le DOM) pour
  // rester fluide avec 10 000 entrées. Clavier : flèches, Début/Fin, Entrée, Suppr, Espace.
  import { formatBytes, formatDate, formatDuration, formatPercent, formatSpeed } from '#lib/format.ts';
  import type { DownloadSnapshot } from '#lib/types.ts';
  import Icon from './Icon.svelte';
  import SegmentBar from './SegmentBar.svelte';
  import StatusPill from './StatusPill.svelte';

  let {
    items,
    selected = $bindable(),
    now,
    onopen,
    onremove,
    ontoggle,
  }: {
    items: DownloadSnapshot[];
    selected: string | null;
    now: number;
    onopen: (download: DownloadSnapshot) => void;
    onremove: (download: DownloadSnapshot) => void;
    ontoggle: (download: DownloadSnapshot) => void;
  } = $props();

  const ROW = 36;
  /** En-tête collé en haut de la grille : il couvre le haut de la zone visible. */
  const HEADER = 32;
  const OVERSCAN = 8;
  let scrollTop = $state(0);
  let height = $state(400);
  let viewport: HTMLDivElement | undefined = $state();

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN));
  /** Hauteur où les lignes sont visibles (sous l'en-tête). */
  const rows = $derived(Math.max(ROW, height - HEADER));
  const last = $derived(Math.min(items.length, Math.ceil((scrollTop + rows) / ROW) + OVERSCAN));
  const visible = $derived(items.slice(first, last));
  const selectedIndex = $derived(items.findIndex((d) => d.id === selected));

  function select(index: number): void {
    const target = items[Math.max(0, Math.min(items.length - 1, index))];
    if (!target) return;
    selected = target.id;
    const top = items.indexOf(target) * ROW;
    if (viewport) {
      if (top < viewport.scrollTop) viewport.scrollTop = top;
      else if (top + ROW > viewport.scrollTop + rows) viewport.scrollTop = top + ROW - rows;
    }
  }

  /** Ligne sous le pointeur (un seul gestionnaire pour toute la liste, lignes recyclées). */
  function rowAt(event: MouseEvent): DownloadSnapshot | undefined {
    const row = event.target instanceof Element ? event.target.closest<HTMLElement>('[data-index]') : null;
    return row ? items[Number(row.dataset['index'])] : undefined;
  }

  function onclick(event: MouseEvent): void {
    const download = rowAt(event);
    if (download) selected = download.id;
  }

  function ondblclick(event: MouseEvent): void {
    const download = rowAt(event);
    if (download) onopen(download);
  }

  function onkeydown(event: KeyboardEvent): void {
    const current = items[selectedIndex];
    const page = Math.max(1, Math.floor(rows / ROW) - 1);
    const moves: Record<string, number> = {
      ArrowDown: selectedIndex + 1,
      ArrowUp: selectedIndex - 1,
      PageDown: selectedIndex + page,
      PageUp: selectedIndex - page,
      Home: 0,
      End: items.length - 1,
    };
    const move = moves[event.key];
    if (move !== undefined) {
      event.preventDefault();
      select(selectedIndex < 0 && event.key !== 'End' ? 0 : move);
    } else if (current && event.key === 'Enter') {
      event.preventDefault();
      onopen(current);
    } else if (current && event.key === 'Delete') {
      event.preventDefault();
      onremove(current);
    } else if (current && event.key === ' ') {
      event.preventDefault();
      ontoggle(current);
    }
  }
</script>

<div
  class="tableau"
  role="grid"
  aria-label="Téléchargements"
  aria-rowcount={items.length + 1}
  aria-multiselectable="false"
  aria-activedescendant={selectedIndex >= first && selectedIndex < last ? `ligne-${selected}` : undefined}
  tabindex="0"
  bind:this={viewport}
  bind:clientHeight={height}
  onscroll={(event) => (scrollTop = event.currentTarget.scrollTop)}
  {onkeydown}
  {onclick}
  {ondblclick}
>
  <div class="ligne entete" role="row" aria-rowindex="1">
    <span role="columnheader">Nom</span>
    <span role="columnheader" class="droite">Taille</span>
    <span role="columnheader">Progression</span>
    <span role="columnheader" class="droite">Vitesse</span>
    <span role="columnheader" class="droite">Reste</span>
    <span role="columnheader">État</span>
    <span role="columnheader" class="droite">Ajouté</span>
  </div>
  <div class="defilement">
    <div class="hauteur" style:height="{items.length * ROW}px">
      {#each visible as download, offset (download.id)}
        {@const index = first + offset}
        <div
          class="ligne"
          class:choisie={download.id === selected}
          id="ligne-{download.id}"
          data-index={index}
          role="row"
          aria-rowindex={index + 2}
          aria-selected={download.id === selected}
          style:transform="translateY({index * ROW}px)"
        >
          <span role="gridcell" class="nom" title={download.displayName}>
            <Icon name={download.category} />
            <span class="texte">{download.displayName}</span>
          </span>
          <span role="gridcell" class="droite">{download.totalBytes === undefined ? '?' : formatBytes(download.totalBytes)}</span>
          <span role="gridcell" class="progression">
            <SegmentBar {download} />
            <span class="pourcent">{formatPercent(download.downloadedBytes, download.totalBytes)}</span>
          </span>
          <span role="gridcell" class="droite">{download.status === 'downloading' ? formatSpeed(download.speedBytesPerSecond) : '-'}</span>
          <span role="gridcell" class="droite">{download.status === 'downloading' ? formatDuration(download.etaSeconds) : '-'}</span>
          <span role="gridcell" class="etat"><StatusPill {download} {now} /></span>
          <span role="gridcell" class="droite discret">{formatDate(download.createdAt)}</span>
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  /* La grille focalisable défile elle-même : le clavier (flèches, pages, Début, Fin) atteint toute
     la liste (axe-core : scrollable-region-focusable). */
  .tableau {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
    overflow-y: auto;
    outline-offset: -2px;
  }
  .ligne {
    display: grid;
    grid-template-columns: minmax(180px, 1fr) 76px 168px 84px 56px minmax(140px, 200px) 124px;
    align-items: center;
    gap: 12px;
    height: 36px;
    padding: 0 16px;
    border-bottom: 1px solid var(--separateur);
    white-space: nowrap;
  }
  .entete {
    position: sticky;
    top: 0;
    z-index: 1;
    flex: none;
    height: 32px;
    background: var(--surface);
  }
  .entete span {
    font-size: 12px;
    font-weight: 500;
    letter-spacing: 0.02em;
    text-transform: uppercase;
    color: var(--texte-discret);
  }
  .defilement {
    position: relative;
    flex: none;
  }
  .hauteur {
    position: relative;
  }
  .hauteur .ligne {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    cursor: default;
  }
  .choisie {
    background: var(--surface-haute);
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .nom {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    font-weight: 500;
  }
  .nom :global(.icone) {
    color: var(--texte-discret);
  }
  .texte {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .progression {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pourcent {
    width: 40px;
    flex: none;
    text-align: right;
    font-size: 12px;
    color: var(--texte-discret);
  }
  .etat {
    min-width: 0;
    overflow: hidden;
  }
  .droite {
    text-align: right;
  }
  .discret {
    color: var(--texte-discret);
    font-size: 13px;
  }
</style>
