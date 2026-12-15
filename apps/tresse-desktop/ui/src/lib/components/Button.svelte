<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon, { type IconName } from './Icon.svelte';

  // Bouton en pastille : principal (or), secondaire (contour), discret (sans contour), danger.
  let {
    variant = 'secondaire',
    icon,
    disabled = false,
    type = 'button',
    title,
    onclick,
    children,
  }: {
    variant?: 'principal' | 'secondaire' | 'discret' | 'danger';
    icon?: IconName;
    disabled?: boolean;
    type?: 'button' | 'submit';
    title?: string;
    onclick?: (event: MouseEvent) => void;
    children?: Snippet;
  } = $props();
</script>

<button class="bouton {variant}" {type} {disabled} {title} {onclick}>
  {#if icon}<Icon name={icon} />{/if}
  {#if children}<span>{@render children()}</span>{/if}
</button>

<style>
  .bouton {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: var(--hauteur-controle);
    padding: 0 16px;
    border: 1px solid var(--bordure-controle);
    border-radius: var(--rayon-pastille);
    background: transparent;
    color: var(--texte);
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
  }
  .principal {
    background: var(--action);
    border-color: var(--action);
    color: var(--sur-action);
    font-weight: 700;
  }
  .secondaire {
    color: var(--texte);
  }
  .discret {
    border-color: transparent;
    color: var(--texte-doux);
  }
  .danger {
    border-color: var(--erreur);
    color: var(--erreur);
  }
  .bouton:disabled {
    border-color: var(--separateur);
    background: transparent;
    color: var(--texte-discret);
    cursor: default;
  }
  .discret:disabled {
    border-color: transparent;
  }
  @media (hover: hover) and (pointer: fine) {
    .bouton:not(:disabled):hover {
      filter: brightness(1.08);
    }
    .discret:not(:disabled):hover {
      background: var(--surface-haute);
      color: var(--texte);
    }
  }
</style>
