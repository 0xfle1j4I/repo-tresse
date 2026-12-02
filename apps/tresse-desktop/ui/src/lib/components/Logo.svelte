<script lang="ts">
  // Symbole de Tresse (piste C) : six triangles équilatéraux d'un triangle pointé vers le bas,
  // couleurs en tourniquet. Coordonnées identiques à docs/identite/logo/generer_logos.py.
  let { size = 24, animated = false, label = 'Tresse' }: { size?: number; animated?: boolean; label?: string } = $props();

  const A = 72;
  const H = (A * Math.sqrt(3)) / 2;
  const X0 = (256 - 3 * A) / 2;
  const Y0 = (256 - 3 * H) / 2 - H * 0.12;
  const PINWHEEL: Record<string, 1 | 2 | 3> = { '0,0': 1, '0,1': 1, '0,2': 2, '1,1': 2, '2,0': 3, '1,0': 3 };

  function shrink(points: [number, number][], s: number): string {
    const cx = points.reduce((t, p) => t + p[0], 0) / points.length;
    const cy = points.reduce((t, p) => t + p[1], 0) / points.length;
    return points.map(([x, y]) => `${(cx + (x - cx) * s).toFixed(2)},${(cy + (y - cy) * s).toFixed(2)}`).join(' ');
  }

  const pieces: { points: string; strand: 1 | 2 | 3 }[] = [];
  for (let r = 0; r < 3; r++) {
    for (let k = 0; k < 3 - r; k++) {
      const tri: [number, number][] = [
        [X0 + (r * A) / 2 + k * A, Y0 + r * H],
        [X0 + (r * A) / 2 + (k + 1) * A, Y0 + r * H],
        [X0 + (r * A) / 2 + k * A + A / 2, Y0 + (r + 1) * H],
      ];
      pieces.push({ points: shrink(tri, 0.84), strand: PINWHEEL[`${r},${k}`] ?? 1 });
    }
  }
</script>

<svg viewBox="0 0 256 256" width={size} height={size} role="img" aria-label={label} class:anime={animated}>
  {#each pieces as piece, index (index)}
    <polygon points={piece.points} class="brin-{piece.strand}" style:animation-delay="{index * 80}ms" />
  {/each}
</svg>

<style>
  svg {
    display: block;
    flex: none;
  }
  .brin-1 {
    fill: var(--brin-1);
  }
  .brin-2 {
    fill: var(--brin-2);
  }
  .brin-3 {
    fill: var(--brin-3);
  }
  .anime polygon {
    animation: assemble 480ms cubic-bezier(0.2, 0, 0, 1) both;
  }
  @keyframes assemble {
    from {
      opacity: 0.12;
    }
    to {
      opacity: 1;
    }
  }
</style>
