<script lang="ts">
  // État d'un téléchargement : un carré de couleur ET un libellé (jamais la couleur seule).
  import { formatCountdown } from '#lib/format.ts';
  import { STATUS_LABELS, statusTone } from '#lib/labels.ts';
  import type { DownloadSnapshot } from '#lib/types.ts';

  let {
    download,
    now = Date.now(),
    missing = false,
  }: { download: DownloadSnapshot; now?: number; missing?: boolean } = $props();

  // Fichier terminé supprimé ou déplacé hors de Tresse (NEW-25).
  const tone = $derived(missing ? 'attente' : statusTone(download.status));
  const text = $derived.by(() => {
    if (missing) return 'Fichier absent';
    if (download.status === 'retrying') return `${STATUS_LABELS.retrying} ${formatCountdown(download.retryAt, now)}`.trim();
    if (download.status === 'failed' && download.failure) return `Échec : ${download.failure.message.split(':')[0]?.toLowerCase() ?? ''}`.trim();
    if (download.status === 'downloading' && download.statusDetail) return download.statusDetail;
    return STATUS_LABELS[download.status];
  });
</script>

<span class="etat {tone}" title={missing ? 'Fichier supprimé ou déplacé hors de Tresse' : (download.failure?.message ?? text)}><i></i><span class="texte">{text}</span></span>

<style>
  .etat {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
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
    background: var(--texte-discret);
  }
  .actif i {
    background: var(--brin-1);
  }
  .pause i {
    background: var(--texte-discret);
    outline: 1px solid var(--bordure-controle);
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
