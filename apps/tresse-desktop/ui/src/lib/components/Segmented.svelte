<script lang="ts" generics="T extends string">
  // Choix exclusif court (2 ou 3 options) en pastille segmentée : de vrais boutons radio cachés,
  // donc flèches du clavier, lecteurs d'écran et formulaire natifs.
  let {
    name,
    legend,
    options,
    value = $bindable(),
  }: {
    name: string;
    legend: string;
    options: readonly { value: T; label: string }[];
    value: T;
  } = $props();
</script>

<fieldset class="segments">
  <legend class="libelle">{legend}</legend>
  <div class="piste">
    {#each options as option (option.value)}
      <label class:choisi={value === option.value}>
        <input type="radio" {name} value={option.value} bind:group={value} />
        {option.label}
      </label>
    {/each}
  </div>
</fieldset>

<style>
  .segments {
    display: grid;
    gap: 6px;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .piste {
    display: inline-flex;
    justify-self: start;
    gap: 2px;
    padding: 3px;
    border: 1px solid var(--bordure-controle);
    border-radius: var(--rayon-pastille);
  }
  label {
    display: inline-flex;
    align-items: center;
    min-height: calc(var(--hauteur-controle) - 6px);
    padding: 0 14px;
    border-radius: var(--rayon-pastille);
    color: var(--texte-doux);
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }
  .choisi {
    background: var(--accent);
    color: var(--sur-accent);
    font-weight: 600;
  }
  /* Le bouton radio reste dans le document (clavier, lecteurs d'écran) sans se voir. */
  input {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    opacity: 0;
    pointer-events: none;
  }
  label:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
</style>
