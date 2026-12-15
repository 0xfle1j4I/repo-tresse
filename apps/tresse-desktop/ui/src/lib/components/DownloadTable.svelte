<script lang="ts">
  // Liste des téléchargements, virtualisée (seules les lignes visibles existent dans le DOM) pour
  // rester fluide avec 10 000 entrées. Sélection multiple : cases à cocher, Ctrl+clic, Maj+clic,
  // Ctrl+A, Échap. Clavier : flèches (Maj : étendre), Début/Fin, Entrée, Suppr, Espace. Clic droit,
  // touche Menu ou Maj+F10 : menu des actions sur la sélection (NEW-26).
  import type { SvelteSet } from 'svelte/reactivity';
  import { formatDate, formatDuration, formatFullDate, formatSpeed } from '#lib/format.ts';
  import { detailLine, showsBar } from '#lib/labels.ts';
  import { appearance } from '#lib/stores/appearance.svelte.ts';
  import type { DownloadSnapshot } from '#lib/types.ts';
  import Icon from './Icon.svelte';
  import SegmentBar from './SegmentBar.svelte';
  import StatusPill from './StatusPill.svelte';

  let {
    items,
    live,
    selection,
    focused = $bindable(),
    missing,
    now,
    onopen,
    onremove,
    ontoggle,
    onmenu,
  }: {
    items: DownloadSnapshot[];
    /** Instantané à jour d'une ligne rendue : `items` ne change pas à chaque tick de progression. */
    live: (id: string) => DownloadSnapshot | undefined;
    /** Identifiants choisis (modifiés sur place). */
    selection: SvelteSet<string>;
    /** Ligne courante (clavier, double-clic, dossier). */
    focused: string | null;
    /** Terminés dont le fichier a disparu du disque. */
    missing: ReadonlySet<string>;
    now: number;
    onopen: (download: DownloadSnapshot) => void;
    onremove: () => void;
    ontoggle: () => void;
    /** Menu des actions, ouvert au point (x, y) de la fenêtre ; la sélection est déjà à jour. */
    onmenu: (x: number, y: number) => void;
  } = $props();

  /** Hauteur fixe (liste virtualisée) : nom, puis site et taille, puis barre pour ce qui avance ;
   *  plus serrée en densité compacte (Réglages > Apparence). */
  const ROW = $derived(appearance.current.density === 'compacte' ? 44 : 56);
  /** En-tête collé en haut de la grille : il couvre le haut de la zone visible. */
  const HEADER = 34;
  const OVERSCAN = 8;
  let scrollTop = $state(0);
  let height = $state(400);
  let viewport: HTMLDivElement | undefined = $state();
  /** Début d'une plage (Maj+clic, Maj+flèches). */
  let anchor = $state<string | null>(null);

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN));
  /** Hauteur où les lignes sont visibles (sous l'en-tête). */
  const rows = $derived(Math.max(ROW, height - HEADER));
  const last = $derived(Math.min(items.length, Math.ceil((scrollTop + rows) / ROW) + OVERSCAN));
  const visible = $derived(items.slice(first, last));
  const focusedIndex = $derived(items.findIndex((d) => d.id === focused));
  const allChosen = $derived(items.length > 0 && selection.size === items.length);
  const someChosen = $derived(selection.size > 0 && !allChosen);
  /** Portée de "tout" : les lignes affichées (filtre et recherche compris). */
  const shown = $derived(`${items.length} ${items.length > 1 ? 'affichés' : 'affiché'}`);

  /** Choisit seulement `ids` (vide : rien). */
  function only(ids: Iterable<string>): void {
    selection.clear();
    for (const id of ids) selection.add(id);
  }

  /** Ids de la plage entre l'ancre et `index` (bornes comprises). */
  function range(index: number): string[] {
    const from = items.findIndex((d) => d.id === anchor);
    const start = from < 0 ? index : from;
    const [low, high] = start <= index ? [start, index] : [index, start];
    return items.slice(low, high + 1).map((d) => d.id);
  }

  /** Amène la ligne `index` dans la vue. */
  function reveal(index: number): void {
    const top = index * ROW;
    if (viewport) {
      if (top < viewport.scrollTop) viewport.scrollTop = top;
      else if (top + ROW > viewport.scrollTop + rows) viewport.scrollTop = top + ROW - rows;
    }
  }

  /** Déplacement au clavier : sélection simple, ou étendue avec Maj. */
  function moveTo(index: number, extend: boolean): void {
    const bounded = Math.max(0, Math.min(items.length - 1, index));
    const target = items[bounded];
    if (!target) return;
    focused = target.id;
    if (extend) only(range(bounded));
    else {
      anchor = target.id;
      only([target.id]);
    }
    reveal(bounded);
  }

  function toggleAll(): void {
    if (allChosen) selection.clear();
    else only(items.map((d) => d.id));
  }

  /** Ligne sous le pointeur (un seul gestionnaire pour toute la liste, lignes recyclées). */
  function rowAt(event: MouseEvent): number {
    const row = event.target instanceof Element ? event.target.closest<HTMLElement>('[data-index]') : null;
    return row ? Number(row.dataset['index']) : -1;
  }

  function onclick(event: MouseEvent): void {
    const index = rowAt(event);
    const download = items[index];
    if (!download) return;
    // La case à cocher et Ctrl+clic ajoutent ou retirent une ligne sans toucher aux autres.
    const box = event.target instanceof Element && event.target.closest('.case') !== null;
    if (event.shiftKey) {
      const ids = range(index);
      if (!(event.ctrlKey || event.metaKey)) selection.clear();
      for (const id of ids) selection.add(id);
    } else if (box || event.ctrlKey || event.metaKey) {
      if (selection.has(download.id)) selection.delete(download.id);
      else selection.add(download.id);
      anchor = download.id;
    } else {
      only([download.id]);
      anchor = download.id;
    }
    focused = download.id;
  }

  /** Clic droit : une ligne hors de la sélection devient la sélection (comme l'Explorateur). */
  function oncontextmenu(event: MouseEvent): void {
    event.preventDefault();
    const download = items[rowAt(event)];
    if (!download) return;
    if (!selection.has(download.id)) {
      only([download.id]);
      anchor = download.id;
    }
    focused = download.id;
    onmenu(event.clientX, event.clientY);
  }

  /** Touche Menu, Maj+F10 : le menu s'ouvre sous la ligne courante. */
  function menuFromKeyboard(): void {
    const current = items[focusedIndex];
    if (!current) return;
    if (!selection.has(current.id)) {
      only([current.id]);
      anchor = current.id;
    }
    reveal(focusedIndex);
    const row = viewport?.querySelector<HTMLElement>(`[data-index="${focusedIndex}"]`);
    const box = (row ?? viewport)?.getBoundingClientRect();
    if (box) onmenu(box.left + 48, box.bottom);
  }

  function ondblclick(event: MouseEvent): void {
    if (event.target instanceof Element && event.target.closest('.case')) return;
    const download = items[rowAt(event)];
    if (download) onopen(download);
  }

  function onkeydown(event: KeyboardEvent): void {
    const current = items[focusedIndex];
    const page = Math.max(1, Math.floor(rows / ROW) - 1);
    const moves: Record<string, number> = {
      ArrowDown: focusedIndex + 1,
      ArrowUp: focusedIndex - 1,
      PageDown: focusedIndex + page,
      PageUp: focusedIndex - page,
      Home: 0,
      End: items.length - 1,
    };
    const move = moves[event.key];
    if (move !== undefined) {
      event.preventDefault();
      moveTo(focusedIndex < 0 && event.key !== 'End' ? 0 : move, event.shiftKey);
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a') {
      event.preventDefault();
      only(items.map((d) => d.id));
    } else if (event.key === 'Escape' && selection.size > 0) {
      event.preventDefault();
      selection.clear();
    } else if (current && event.key === 'Enter') {
      event.preventDefault();
      onopen(current);
    } else if (selection.size > 0 && event.key === 'Delete') {
      event.preventDefault();
      onremove();
    } else if (selection.size > 0 && event.key === ' ') {
      event.preventDefault();
      ontoggle();
    } else if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
      event.preventDefault();
      menuFromKeyboard();
    }
  }
</script>

<div
  class="tableau"
  role="grid"
  aria-label="Téléchargements"
  aria-rowcount={items.length + 1}
  aria-multiselectable="true"
  aria-activedescendant={focusedIndex >= first && focusedIndex < last ? `ligne-${focused}` : undefined}
  tabindex="0"
  bind:this={viewport}
  bind:clientHeight={height}
  onscroll={(event) => (scrollTop = event.currentTarget.scrollTop)}
  {onkeydown}
  {onclick}
  {ondblclick}
  {oncontextmenu}
>
  <div class="ligne entete" role="row" aria-rowindex="1">
    <span role="columnheader" class="case">
      <input
        type="checkbox"
        tabindex="-1"
        aria-label={allChosen ? 'Tout désélectionner' : `Tout sélectionner (${shown})`}
        title={allChosen ? 'Tout désélectionner (Échap)' : `Tout sélectionner : ${shown} (Ctrl+A)`}
        checked={allChosen}
        indeterminate={someChosen}
        disabled={items.length === 0}
        onclick={(event) => {
          event.stopPropagation();
          toggleAll();
        }}
      />
    </span>
    <span role="columnheader">Nom</span>
    <span role="columnheader" class="droite">Vitesse</span>
    <span role="columnheader" class="droite">Reste</span>
    <span role="columnheader">État</span>
    <span role="columnheader" class="droite">Ajouté</span>
  </div>
  <div class="defilement">
    <div class="hauteur" style:height="{items.length * ROW}px">
      {#each visible as row, offset (row.id)}
        {@const download = live(row.id) ?? row}
        {@const index = first + offset}
        {@const absent = missing.has(download.id)}
        <div
          class="ligne"
          class:choisie={selection.has(download.id)}
          class:courante={download.id === focused}
          id="ligne-{download.id}"
          data-index={index}
          role="row"
          aria-rowindex={index + 2}
          aria-selected={selection.has(download.id)}
          style:transform="translateY({index * ROW}px)"
          style:height="{ROW}px"
        >
          <span role="gridcell" class="case">
            <!-- La grille garde le focus (clavier) : la case ne le prend pas au clic. -->
            <input type="checkbox" tabindex="-1" aria-label="Sélectionner {download.displayName}" checked={selection.has(download.id)} onmousedown={(event) => event.preventDefault()} />
          </span>
          <span role="gridcell" class="fichier">
            <span class="vignette"><Icon name={download.category} /></span>
            <span class="lignes">
              <span class="nom" title={download.displayName}>{download.displayName}</span>
              <span class="detail">{detailLine(download, absent)}</span>
              {#if showsBar(download)}<SegmentBar {download} />{/if}
            </span>
          </span>
          <span role="gridcell" class="droite">{download.status === 'downloading' ? formatSpeed(download.speedBytesPerSecond) : ''}</span>
          <span role="gridcell" class="droite">{download.status === 'downloading' ? formatDuration(download.etaSeconds) : ''}</span>
          <span role="gridcell" class="etat"><StatusPill {download} {now} missing={absent} /></span>
          <span role="gridcell" class="droite discret" title={formatFullDate(download.createdAt)}>{formatDate(download.createdAt, new Date(now))}</span>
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
    /* Maj+clic choisit une plage de lignes, pas du texte. */
    user-select: none;
  }
  .ligne {
    display: grid;
    grid-template-columns: 18px minmax(180px, 1fr) 80px 52px 160px 60px;
    align-items: center;
    gap: 12px;
    box-sizing: border-box;
    padding: 0 12px;
    border-radius: var(--rayon-carte);
    white-space: nowrap;
  }
  .entete {
    position: sticky;
    top: 0;
    z-index: 1;
    flex: none;
    height: 34px;
    margin: 0 8px;
    border-radius: 0;
    border-bottom: 1px solid var(--separateur);
    background: var(--surface);
  }
  .entete span {
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.08em;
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
    left: 8px;
    right: 8px;
    top: 0;
    cursor: default;
  }
  /* Séparateur fin entre deux lignes, effacé autour de la ligne choisie (fond arrondi). */
  .hauteur .ligne::after {
    content: '';
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 0;
    height: 1px;
    background: var(--separateur);
    opacity: 0.6;
  }
  .choisie {
    background: var(--surface-haute);
  }
  .hauteur .choisie::after {
    opacity: 0;
  }
  .courante {
    outline: 1px dashed var(--texte-discret);
    outline-offset: -2px;
  }
  @media (hover: hover) and (pointer: fine) {
    .hauteur .ligne:not(.choisie):hover {
      background: color-mix(in srgb, var(--surface-haute) 55%, transparent);
    }
  }
  .case {
    display: flex;
    align-items: center;
  }
  .fichier {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .vignette {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: var(--rayon-champ);
    background: var(--surface-haute);
    color: var(--texte-doux);
  }
  .choisie .vignette {
    background: var(--surface);
  }
  .lignes {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }
  .nom,
  .detail {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nom {
    font-weight: 600;
    color: var(--texte);
  }
  .detail {
    font-size: 12px;
    line-height: 16px;
    color: var(--texte-discret);
  }
  .lignes :global(.barre) {
    height: 4px;
    margin-top: 3px;
  }
  :global([data-densite='compacte']) .lignes {
    gap: 0;
  }
  :global([data-densite='compacte']) .lignes :global(.barre) {
    margin-top: 2px;
  }
  :global([data-densite='compacte']) .vignette {
    width: 28px;
    height: 28px;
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
    font-size: 12px;
  }
</style>
