<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon, { type IconName } from './Icon.svelte';

  // Bouton à angles nets : principal (jaune signal / violet profond), secondaire, discret, danger.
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
    min-height: 32px;
    padding: 0 12px;
    border: 1px solid var(--bordure-controle);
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
    font-weight: 600;
  }
  .secondaire {
    background: var(--action-2);
    border-color: var(--action-2);
    color: var(--sur-action-2);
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
    opacity: 0.45;
    cursor: default;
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
