<script lang="ts" module>
  import type { IconName } from './Icon.svelte';

  /** Entrée de menu, ou trait de séparation. */
  export type MenuEntry =
    | { label: string; icon?: IconName; hint?: string; disabled?: boolean; action: () => void }
    | 'separateur';
</script>

<script lang="ts">
  // Menu flottant (bouton "Sélectionner", clic droit sur la liste, NEW-26) : flèches, Début, Fin,
  // Entrée ; Échap, Tab, un clic ailleurs ou la fenêtre qui perd le focus le ferment. Le focus
  // revient ensuite là où il était (la liste, le bouton).
  import { onMount, tick } from 'svelte';
  import Icon from './Icon.svelte';

  let {
    entries,
    x,
    y,
    align = 'start',
    label,
    anchor,
    onclose,
  }: {
    entries: MenuEntry[];
    /** Point d'ancrage dans la fenêtre (pointeur, ou coin du bouton). */
    x: number;
    y: number;
    /** `end` : le menu finit à `x` (bouton au bord droit). */
    align?: 'start' | 'end';
    label: string;
    /** Bouton qui ouvre le menu : un clic dessus n'est pas un clic "ailleurs" (il le referme). */
    anchor?: HTMLElement | undefined;
    onclose: () => void;
  } = $props();

  const MARGIN = 4;
  let menu: HTMLDivElement | undefined = $state();
  let width = $state(0);
  let height = $state(0);
  let viewWidth = $state(0);
  let viewHeight = $state(0);
  // Gardé dans la fenêtre : un clic droit près du bord ouvre le menu de l'autre côté.
  const left = $derived(Math.max(MARGIN, Math.min(align === 'end' ? x - width : x, viewWidth - width - MARGIN)));
  const top = $derived(y + height + MARGIN > viewHeight ? Math.max(MARGIN, y - height) : y);

  function buttons(): HTMLButtonElement[] {
    return menu ? [...menu.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')] : [];
  }

  onMount(() => {
    const previous = document.activeElement;
    buttons()[0]?.focus();
    return () => {
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
    };
  });

  async function choose(action: () => void): Promise<void> {
    onclose();
    // Le menu disparaît (et rend le focus) avant l'action : une fenêtre de dialogue ouverte par
    // l'action garde ainsi le focus.
    await tick();
    action();
  }

  function onkeydown(event: KeyboardEvent): void {
    const list = buttons();
    const index = list.indexOf(document.activeElement as HTMLButtonElement);
    const moves: Record<string, number> = {
      ArrowDown: (index + 1) % list.length,
      ArrowUp: (index - 1 + list.length) % list.length,
      Home: 0,
      End: list.length - 1,
    };
    const move = moves[event.key];
    if (move !== undefined && list.length > 0) {
      event.preventDefault();
      list[move]?.focus();
    } else if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault();
      event.stopPropagation();
      onclose();
    }
  }

  function onpointerdown(event: PointerEvent): void {
    const target = event.target instanceof Node ? event.target : null;
    if (menu?.contains(target) || anchor?.contains(target)) return;
    onclose();
  }
</script>

<svelte:window bind:innerWidth={viewWidth} bind:innerHeight={viewHeight} {onpointerdown} onblur={onclose} onresize={onclose} />

<div
  class="menu"
  role="menu"
  aria-label={label}
  tabindex="-1"
  bind:this={menu}
  bind:offsetWidth={width}
  bind:offsetHeight={height}
  style:left="{left}px"
  style:top="{top}px"
  {onkeydown}
  oncontextmenu={(event) => event.preventDefault()}
>
  {#each entries as entry, index (index)}
    {#if entry === 'separateur'}
      <div class="trait" role="separator"></div>
    {:else}
      <button type="button" role="menuitem" disabled={entry.disabled} onclick={() => void choose(entry.action)}>
        <span class="icone">{#if entry.icon}<Icon name={entry.icon} />{/if}</span>
        <span class="entree">{entry.label}</span>
        {#if entry.hint}<kbd>{entry.hint}</kbd>{/if}
      </button>
    {/if}
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 20;
    display: flex;
    flex-direction: column;
    min-width: 220px;
    padding: 6px;
    border: 1px solid var(--separateur);
    border-radius: var(--rayon-carte);
    background: var(--surface);
    outline: none;
  }
  button {
    display: grid;
    grid-template-columns: 16px 1fr auto;
    align-items: center;
    gap: 10px;
    min-height: 32px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--rayon-champ);
    background: transparent;
    color: var(--texte);
    font: inherit;
    font-size: 13px;
    text-align: left;
    white-space: nowrap;
  }
  button:not(:disabled):hover,
  button:focus-visible,
  button:focus {
    background: var(--surface-haute);
    outline: none;
  }
  button:disabled {
    color: var(--texte-discret);
  }
  .icone {
    display: flex;
    color: var(--texte-discret);
  }
  kbd {
    font: inherit;
    font-size: 12px;
    color: var(--texte-discret);
  }
  .trait {
    height: 1px;
    margin: 4px 6px;
    background: var(--separateur);
  }
</style>
