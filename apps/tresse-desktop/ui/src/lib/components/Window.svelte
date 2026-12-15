<script lang="ts">
  // Cadre des fenêtres secondaires : titre, problème global, contenu défilant, boutons en bas
  // (`note` : une précision à gauche des boutons, par exemple la taille estimée).
  // Échap déclenche `onescape` (en général : Annuler ou Fermer).
  import type { Snippet } from 'svelte';
  import { app } from '#lib/stores/app.svelte.ts';
  import Icon from './Icon.svelte';

  let {
    title,
    subtitle,
    onescape,
    children,
    actions,
    note,
  }: {
    title: string;
    subtitle?: string | undefined;
    onescape?: (() => void) | undefined;
    children: Snippet;
    actions?: Snippet | undefined;
    note?: Snippet | undefined;
  } = $props();

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && onescape && !event.defaultPrevented) {
      event.preventDefault();
      onescape();
    }
  }

  // Contenu plus haut que la fenêtre : la zone devient focalisable pour défiler au clavier (WCAG
  // 2.1.1, axe-core scrollable-region-focusable) ; sinon, aucun arrêt de tabulation inutile.
  let body: HTMLElement | undefined = $state();
  let scrollable = $state(false);
  $effect(() => {
    const element = body;
    if (!element) return;
    const measure = (): void => {
      scrollable = element.scrollHeight > element.clientHeight + 1;
    };
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    for (const child of element.children) observer.observe(child);
    measure();
    return () => observer.disconnect();
  });
</script>

<svelte:window {onkeydown} />
<svelte:head><title>{title} - Tresse</title></svelte:head>

<div class="fenetre">
  <header>
    <h1 id="titre-fenetre">{title}</h1>
    {#if subtitle}<p class="sous-titre">{subtitle}</p>{/if}
  </header>
  {#if app.problem}
    <p class="probleme" role="alert"><Icon name="alerte" /> <span>{app.problem}</span></p>
  {/if}
  <!-- Région défilante de l'APG (WAI-ARIA) : focalisable seulement quand elle déborde, pour défiler
       au clavier (WCAG 2.1.1, axe-core scrollable-region-focusable) ; exception à la règle de Svelte. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <main
    class="corps"
    bind:this={body}
    tabindex={scrollable ? 0 : undefined}
    aria-labelledby={scrollable ? 'titre-fenetre' : undefined}
  >
    {@render children()}
  </main>
  {#if actions}
    <footer class="actions">
      {#if note}<p class="note">{@render note()}</p>{/if}
      {@render actions()}
    </footer>
  {/if}
</div>

<style>
  .fenetre {
    display: flex;
    flex-direction: column;
    height: 100vh;
    height: 100dvh;
    background: var(--fond);
  }
  header {
    padding: 22px 24px 0;
  }
  h1 {
    margin: 0;
    font-size: 21px;
    line-height: 26px;
    font-weight: 700;
    letter-spacing: -0.02em;
    overflow-wrap: anywhere;
  }
  .sous-titre {
    margin: 4px 0 0;
    color: var(--texte-discret);
    overflow-wrap: anywhere;
  }
  .probleme {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 12px 24px 0;
    padding: 10px 14px;
    border: 1px solid var(--erreur);
    border-radius: var(--rayon-carte);
    color: var(--erreur);
    background: var(--surface);
  }
  .corps {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px 24px;
    display: grid;
    align-content: start;
    gap: 14px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    min-height: 68px;
    box-sizing: border-box;
    padding: 12px 24px;
    border-top: 1px solid var(--separateur);
    background: var(--surface);
  }
  .note {
    margin: 0 auto 0 0;
    color: var(--texte-discret);
    font-size: 13px;
  }
  .note :global(strong) {
    color: var(--texte);
  }
</style>
