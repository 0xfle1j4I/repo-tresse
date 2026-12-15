<script lang="ts">
  // Boîte de dialogue modale native (<dialog>) : focus piégé, Échap pour fermer.
  import type { Snippet } from 'svelte';

  let { open = $bindable(), title, children, actions }: { open: boolean; title: string; children: Snippet; actions: Snippet } =
    $props();
  let element: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!element) return;
    if (open && !element.open) element.showModal();
    if (!open && element.open) element.close();
  });
</script>

<dialog bind:this={element} onclose={() => (open = false)} aria-labelledby="titre-dialogue">
  <h2 id="titre-dialogue">{title}</h2>
  <div class="contenu">{@render children()}</div>
  <div class="actions">{@render actions()}</div>
</dialog>

<style>
  dialog {
    /* Centrée : la remise à zéro globale (* { margin: 0 }) annule le margin: auto du navigateur. */
    margin: auto;
    width: min(460px, calc(100vw - 32px));
    padding: 24px;
    border: 1px solid var(--separateur);
    border-radius: var(--rayon-panneau);
    background: var(--surface);
    color: var(--texte);
  }
  dialog::backdrop {
    background: var(--voile);
  }
  h2 {
    margin: 0 0 12px;
    font-size: 18px;
    font-weight: 700;
  }
  .contenu {
    display: grid;
    gap: 12px;
    color: var(--texte-doux);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 20px;
  }
</style>
