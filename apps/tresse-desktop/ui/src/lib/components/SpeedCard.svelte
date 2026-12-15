<script lang="ts">
  // Vitesse totale en grand, sa courbe sur la dernière minute et la limite (bas du panneau latéral).
  import { formatSpeed } from '#lib/format.ts';

  let { speed, limit, history }: { speed: number; limit: number | undefined; history: readonly number[] } = $props();

  const WIDTH = 176;
  const HEIGHT = 28;
  /** "52,0 Mo/s" -> "52,0" en grand, "Mo/s" en petit. */
  const parts = $derived.by(() => {
    const text = formatSpeed(speed);
    const cut = text.lastIndexOf(' ');
    return cut < 0 ? { value: text, unit: '' } : { value: text.slice(0, cut), unit: text.slice(cut + 1) };
  });
  /** Courbe à l'échelle du maximum de la minute (au moins 1 octet/s : pas de division par zéro). */
  const points = $derived.by(() => {
    if (history.length < 2) return '';
    const top = Math.max(1, ...history);
    const step = WIDTH / (history.length - 1);
    return history.map((v, i) => `${(i * step).toFixed(1)},${(HEIGHT - 2 - (v / top) * (HEIGHT - 6)).toFixed(1)}`).join(' ');
  });
</script>

<div class="carte">
  <p class="libelle">Vitesse totale</p>
  <p class="valeur chiffres">{parts.value} <span>{parts.unit}</span></p>
  <svg width={WIDTH} height={HEIGHT} viewBox="0 0 {WIDTH} {HEIGHT}" aria-hidden="true">
    <line x1="0" y1={HEIGHT - 0.5} x2={WIDTH} y2={HEIGHT - 0.5} class="axe" />
    {#if points}<polyline {points} class="courbe" />{/if}
  </svg>
  <p class="limite chiffres">Limite : {limit ? formatSpeed(limit) : 'aucune'}</p>
</div>

<style>
  .carte {
    margin: 8px 12px 12px;
    padding: 12px;
    border-radius: var(--rayon-panneau);
    background: var(--surface-haute);
  }
  p {
    margin: 0;
  }
  .valeur {
    font-size: 24px;
    line-height: 30px;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: var(--texte);
  }
  .valeur span {
    font-size: 14px;
    font-weight: 500;
    color: var(--texte-doux);
  }
  svg {
    display: block;
    max-width: 100%;
    margin-top: 4px;
  }
  .axe {
    stroke: var(--separateur);
    stroke-width: 1;
  }
  .courbe {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .limite {
    margin-top: 4px;
    font-size: 12px;
    color: var(--texte-discret);
  }
</style>
