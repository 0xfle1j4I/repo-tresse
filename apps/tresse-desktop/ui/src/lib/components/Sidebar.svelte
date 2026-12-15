<script lang="ts">
  // Panneau latéral : filtres par état et par catégorie, avec compteurs (UI-05) ; en bas, `pied`
  // (vitesse totale).
  import { CATEGORIES, CATEGORY_LABELS, STATUS_FILTER_LABELS, STATUS_FILTERS } from '#lib/labels.ts';
  import type { Counts, ListView } from '#lib/stores/downloads.svelte.ts';
  import type { Snippet } from 'svelte';
  import Icon, { type IconName } from './Icon.svelte';

  let { view = $bindable(), counts, pied }: { view: ListView; counts: Counts; pied?: Snippet } = $props();

  const statusIcons: Record<string, IconName> = { all: 'tous', active: 'telecharger', completed: 'coche', unfinished: 'pause' };
</script>

<nav class="cote" aria-label="Filtres">
  <p class="libelle titre">État</p>
  {#each STATUS_FILTERS as filter (filter)}
    <button
      class="filtre"
      aria-pressed={view.status === filter && view.category === null && !view.missing}
      onclick={() => {
        view.status = filter;
        view.category = null;
        view.missing = false;
      }}
    >
      <Icon name={statusIcons[filter] ?? 'tous'} />
      <span class="nom">{STATUS_FILTER_LABELS[filter]}</span>
      <span class="compte">{counts.status[filter]}</span>
    </button>
  {/each}
  {#if counts.missing > 0 || view.missing}
    <!-- Fichiers supprimés ou déplacés hors de Tresse : à retirer de la liste (NEW-25). -->
    <button
      class="filtre"
      aria-pressed={view.missing === true}
      title="Terminés dont le fichier a été supprimé ou déplacé hors de Tresse"
      onclick={() => {
        view.status = 'all';
        view.category = null;
        view.missing = true;
      }}
    >
      <Icon name="alerte" />
      <span class="nom">Fichiers absents</span>
      <span class="compte">{counts.missing}</span>
    </button>
  {/if}
  <p class="libelle titre">Catégories</p>
  {#each CATEGORIES as category (category)}
    <button
      class="filtre"
      aria-pressed={view.category === category}
      onclick={() => {
        view.status = 'all';
        view.missing = false;
        view.category = view.category === category ? null : category;
      }}
    >
      <Icon name={category} />
      <span class="nom">{CATEGORY_LABELS[category]}</span>
      <span class="compte">{counts.category[category]}</span>
    </button>
  {/each}
  {#if pied}
    <span class="espace"></span>
    {@render pied()}
  {/if}
</nav>

<style>
  .cote {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 12px 0 0;
    background: var(--fond);
    border-right: 1px solid var(--separateur);
    overflow-y: auto;
    min-width: 0;
  }
  .titre {
    margin: 10px 22px 4px;
  }
  .titre:first-child {
    margin-top: 0;
  }
  .espace {
    flex: 1;
    min-height: 12px;
  }
  .filtre {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
    min-height: 30px;
    margin: 0 12px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--rayon-champ);
    background: transparent;
    color: var(--texte-doux);
    text-align: left;
    cursor: pointer;
  }
  .nom {
    flex: 1;
  }
  .compte {
    color: var(--texte-discret);
    font-size: 13px;
  }
  :global([data-densite='compacte']) .filtre {
    min-height: 26px;
  }
  .filtre :global(.icone) {
    color: var(--texte-discret);
  }
  .filtre[aria-pressed='true'] {
    background: var(--surface-haute);
    color: var(--texte);
    font-weight: 600;
  }
  .filtre[aria-pressed='true'] :global(.icone) {
    color: var(--accent);
  }
  @media (hover: hover) and (pointer: fine) {
    .filtre:hover {
      color: var(--texte);
    }
  }
</style>
