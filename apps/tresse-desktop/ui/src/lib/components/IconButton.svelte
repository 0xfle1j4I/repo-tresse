<script lang="ts">
  // Bouton d'icône seule : un cercle de 36 px (au lieu d'un long rectangle), nommé par `label`
  // (lecteurs d'écran et infobulle).
  import Icon, { type IconName } from './Icon.svelte';

  let {
    icon,
    label,
    disabled = false,
    onclick,
  }: {
    icon: IconName;
    label: string;
    disabled?: boolean;
    onclick?: (event: MouseEvent) => void;
  } = $props();
</script>

<button class="rond" type="button" aria-label={label} title={label} {disabled} {onclick}>
  <Icon name={icon} size={18} />
</button>

<style>
  .rond {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: var(--hauteur-controle);
    height: var(--hauteur-controle);
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--surface-haute);
    color: var(--texte-doux);
    cursor: pointer;
  }
  .rond:disabled {
    background: transparent;
    color: var(--texte-discret);
    cursor: default;
  }
  @media (hover: hover) and (pointer: fine) {
    .rond:not(:disabled):hover {
      color: var(--texte);
      background: color-mix(in srgb, var(--texte) 14%, var(--surface-haute));
    }
  }
</style>
