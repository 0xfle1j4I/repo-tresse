<script lang="ts">
  import '../app.css';
  import { onMount, type Snippet } from 'svelte';
  import { holdBrowserShortcuts } from '#lib/browser-keys.ts';
  import { followAppearance } from '#lib/stores/appearance.svelte.ts';

  let { children }: { children: Snippet } = $props();

  // Avant le premier rendu (application sans rendu serveur) : pas d'éclair de l'ancienne police.
  const stopFollowing = followAppearance();
  onMount(() => {
    const stopHolding = holdBrowserShortcuts(window);
    return () => {
      stopHolding();
      stopFollowing();
    };
  });
</script>

{@render children()}
