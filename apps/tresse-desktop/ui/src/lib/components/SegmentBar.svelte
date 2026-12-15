<script lang="ts">
  // Barre de segments (composant signature) : une portion par plage d'octets, remplie de la
  // couleur de sa connexion. Le découpage dynamique se voit en direct.
  import { fraction } from '#lib/format.ts';
  import type { DownloadSnapshot } from '#lib/types.ts';

  let { download, tall = false }: { download: DownloadSnapshot; tall?: boolean } = $props();

  const percent = $derived(Math.round(fraction(download.downloadedBytes, download.totalBytes) * 100));
  const parts = $derived.by(() => {
    if (download.status === 'completed') return [{ grow: 1, fill: 100, strand: 0 }];
    const segments = download.segments ?? [];
    if (segments.length === 0) {
      return [{ grow: 1, fill: percent, strand: download.kind === 'media' ? 2 : 1 }];
    }
    return segments.map((s) => {
      const len = s.end - s.start + 1;
      return { grow: len, fill: len > 0 ? Math.min(100, (s.downloaded / len) * 100) : 100, strand: ((s.connection - 1) % 3) + 1 };
    });
  });
  const label = $derived(
    download.status === 'completed'
      ? 'Terminé'
      : `${percent} %${download.segments ? `, ${new Set(download.segments.map((s) => s.connection)).size} connexions` : ''}`,
  );
</script>

<div
  class="barre"
  class:haute={tall}
  class:echec={download.status === 'failed'}
  role="progressbar"
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={download.status === 'completed' ? 100 : percent}
  aria-label={label}
>
  {#each parts as part, index (index)}
    <span class="segment" style:flex-grow={part.grow}>
      <span class="rempli brin-{part.strand}" style:width="{part.fill}%"></span>
    </span>
  {/each}
</div>

<style>
  .barre {
    display: flex;
    gap: 2px;
    width: 100%;
    height: 6px;
  }
  .haute {
    height: 10px;
  }
  .segment {
    display: block;
    flex-basis: 0;
    min-width: 2px;
    overflow: hidden;
    border-radius: var(--rayon-pastille);
    background: var(--piste);
  }
  .rempli {
    display: block;
    height: 100%;
  }
  .brin-0 {
    background: var(--succes);
  }
  .brin-1 {
    background: var(--brin-1);
  }
  .brin-2 {
    background: var(--brin-2);
  }
  .brin-3 {
    background: var(--brin-3);
  }
  .echec .rempli {
    background: var(--erreur);
  }
</style>
