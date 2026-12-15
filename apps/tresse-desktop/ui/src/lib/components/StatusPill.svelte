<script lang="ts">
  // État d'un téléchargement : un point de couleur ET un libellé (jamais la couleur seule).
  import { statusText, statusTone } from '#lib/labels.ts';
  import type { DownloadSnapshot } from '#lib/types.ts';

  let {
    download,
    now = Date.now(),
    missing = false,
  }: { download: DownloadSnapshot; now?: number; missing?: boolean } = $props();

  // Fichier terminé supprimé ou déplacé hors de Tresse (NEW-25).
  const tone = $derived(missing ? 'attente' : statusTone(download.status));
  const text = $derived(statusText(download, now, missing));
</script>

<span class="etat {tone}" title={missing ? 'Fichier supprimé ou déplacé hors de Tresse' : (download.failure?.message ?? text)}><i></i><span class="texte">{text}</span></span>

<style>
  .etat {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
    padding: 2px 10px;
    border-radius: var(--rayon-pastille);
    background: color-mix(in srgb, var(--texte) 9%, transparent);
    color: var(--texte-doux);
  }
  .texte {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  i {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 50%;
    background: var(--texte-discret);
  }
  .actif i {
    background: var(--brin-1);
  }
  .pause i {
    background: transparent;
    box-shadow: inset 0 0 0 2px var(--texte-discret);
  }
  .ok i {
    background: var(--succes);
  }
  .ko {
    color: var(--erreur);
  }
  .ko i {
    background: var(--erreur);
  }
  .attente {
    color: var(--attention);
  }
  .attente i {
    background: var(--attention);
  }
</style>
