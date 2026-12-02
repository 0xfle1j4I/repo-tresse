<script lang="ts" module>
  export type IconName =
    | 'ajouter'
    | 'reprendre'
    | 'pause'
    | 'retirer'
    | 'dossier'
    | 'reglages'
    | 'recherche'
    | 'fermer'
    | 'tous'
    | 'videos'
    | 'music'
    | 'documents'
    | 'archives'
    | 'programs'
    | 'images'
    | 'other'
    | 'telecharger'
    | 'attente'
    | 'alerte'
    | 'coche'
    | 'ouvrir'
    | 'navigateur'
    | 'info';
</script>

<script lang="ts">
  // Icônes dessinées en formes de base sur une grille de 24 (rectangles, triangles, cercles),
  // angles nets, couleur du texte (currentColor). Purement décoratives : aria-hidden.
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" focusable="false" class="icone">
  {#if name === 'ajouter'}
    <rect x="11" y="4" width="2" height="16" />
    <rect x="4" y="11" width="16" height="2" />
  {:else if name === 'reprendre'}
    <polygon points="7,4.5 19,12 7,19.5" />
  {:else if name === 'pause'}
    <rect x="6.5" y="5" width="3.5" height="14" />
    <rect x="14" y="5" width="3.5" height="14" />
  {:else if name === 'retirer'}
    <rect x="9.5" y="3.5" width="5" height="2" />
    <rect x="4.5" y="6" width="15" height="2" />
    <rect x="6.5" y="9.5" width="11" height="11" class="contour" />
    <rect x="10" y="12" width="1.5" height="6" />
    <rect x="12.5" y="12" width="1.5" height="6" />
  {:else if name === 'dossier'}
    <rect x="3" y="5" width="8" height="3" />
    <rect x="3" y="8" width="18" height="11" class="contour" />
  {:else if name === 'reglages'}
    <polygon points="12,3 19.79,7.5 19.79,16.5 12,21 4.21,16.5 4.21,7.5" class="contour" />
    <circle cx="12" cy="12" r="3" />
  {:else if name === 'recherche'}
    <circle cx="10" cy="10" r="5.5" class="contour" />
    <polygon points="14.2,15.6 15.6,14.2 21,19.6 19.6,21" />
  {:else if name === 'fermer'}
    <polygon points="5.4,4 12,10.6 18.6,4 20,5.4 13.4,12 20,18.6 18.6,20 12,13.4 5.4,20 4,18.6 10.6,12 4,5.4" />
  {:else if name === 'tous'}
    <rect x="4" y="5" width="16" height="2" />
    <rect x="4" y="11" width="16" height="2" />
    <rect x="4" y="17" width="16" height="2" />
  {:else if name === 'videos'}
    <rect x="3" y="6" width="12" height="12" class="contour" />
    <polygon points="16,12 21,7.5 21,16.5" />
  {:else if name === 'music'}
    <circle cx="7" cy="17" r="3" />
    <circle cx="17" cy="15" r="3" />
    <rect x="8.5" y="5" width="2" height="12" />
    <rect x="18.5" y="3" width="2" height="12" />
    <polygon points="8.5,5 20.5,3 20.5,5 8.5,7" />
  {:else if name === 'documents'}
    <rect x="5" y="3" width="14" height="18" class="contour" />
    <rect x="8" y="7" width="8" height="1.5" />
    <rect x="8" y="11" width="8" height="1.5" />
    <rect x="8" y="15" width="5" height="1.5" />
  {:else if name === 'archives'}
    <rect x="3" y="4" width="18" height="5" />
    <rect x="4.5" y="9" width="15" height="11" class="contour" />
    <rect x="9.5" y="12" width="5" height="2" />
  {:else if name === 'programs'}
    <rect x="3" y="4" width="18" height="16" class="contour" />
    <rect x="3" y="4" width="18" height="3" />
    <polygon points="7,10.5 11,13.5 7,16.5" />
    <rect x="12" y="15.5" width="5" height="1.5" />
  {:else if name === 'images'}
    <rect x="3" y="4" width="18" height="16" class="contour" />
    <polygon points="5.5,18 10.5,11 15.5,18" />
    <circle cx="16" cy="9" r="2" />
  {:else if name === 'other'}
    <rect x="4" y="10.5" width="3.5" height="3.5" />
    <rect x="10.25" y="10.5" width="3.5" height="3.5" />
    <rect x="16.5" y="10.5" width="3.5" height="3.5" />
  {:else if name === 'telecharger'}
    <rect x="11" y="3" width="2" height="10" />
    <polygon points="6,11 18,11 12,17.5" />
    <rect x="4" y="19" width="16" height="2" />
  {:else if name === 'attente'}
    <circle cx="12" cy="12" r="8.5" class="contour" />
    <rect x="11" y="6.5" width="2" height="6.5" />
    <rect x="11" y="11.5" width="5" height="2" />
  {:else if name === 'alerte'}
    <polygon points="12,3 22,20 2,20" class="contour" />
    <rect x="11" y="9" width="2" height="6" />
    <rect x="11" y="16.5" width="2" height="2" />
  {:else if name === 'coche'}
    <polygon points="4,12.5 5.5,11 10,15.5 18.5,7 20,8.5 10,18.5" />
  {:else if name === 'ouvrir'}
    <rect x="4" y="7" width="13" height="13" class="contour" />
    <polygon points="13,3 21,3 21,11 18.5,8.5 12.5,14.5 9.5,11.5 15.5,5.5" />
  {:else if name === 'navigateur'}
    <rect x="3" y="4" width="18" height="16" class="contour" />
    <rect x="3" y="4" width="18" height="4" />
    <rect x="6" y="11" width="12" height="1.5" />
    <rect x="6" y="14.5" width="8" height="1.5" />
  {:else if name === 'info'}
    <circle cx="12" cy="12" r="8.5" class="contour" />
    <rect x="11" y="10.5" width="2" height="7" />
    <rect x="11" y="6.5" width="2" height="2" />
  {/if}
</svg>

<style>
  .icone {
    display: block;
    flex: none;
    fill: currentColor;
  }
  .contour {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linejoin: miter;
  }
</style>
