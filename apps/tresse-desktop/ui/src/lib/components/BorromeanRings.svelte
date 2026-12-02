<script lang="ts">
  // Anneaux borroméens : fermeture de la tresse (s1 s2^-1)^3. Chaque anneau passe au-dessus d'un
  // autre et sous le troisième. Coordonnées de docs/identite/logo/figures (générateur Python).
  let { size = 160, halo = 'var(--fond)' }: { size?: number; halo?: string } = $props();
</script>

<svg viewBox="0 0 256 256" width={size} height={size} role="img" aria-label="Anneaux borroméens" style:--halo={halo}>
  <circle cx="128" cy="95.49" r="62" fill="none" class="b1" stroke-width="16" />
  <circle cx="159.62" cy="150.26" r="62" fill="none" class="b2" stroke-width="16" />
  <circle cx="96.38" cy="150.26" r="62" fill="none" class="b3" stroke-width="16" />
  <path d="M118.79,156.8 A62,62 0 0 1 80.42,135.23" fill="none" class="halo" stroke-width="30" stroke-linecap="butt" />
  <path d="M120.77,157.07 A62,62 0 0 1 79.16,133.68" fill="none" class="b1" stroke-width="16" stroke-linecap="butt" />
  <path d="M186.21,74.15 A62,62 0 0 1 185.7,118.17" fill="none" class="halo" stroke-width="30" stroke-linecap="butt" />
  <path d="M185.49,72.29 A62,62 0 0 1 184.94,120.02" fill="none" class="b1" stroke-width="16" stroke-linecap="butt" />
  <path d="M111.13,111.62 A62,62 0 0 1 148.99,89.17" fill="none" class="halo" stroke-width="30" stroke-linecap="butt" />
  <path d="M109.91,113.21 A62,62 0 0 1 150.97,88.86" fill="none" class="b2" stroke-width="16" stroke-linecap="butt" />
  <path d="M148.99,211.34 A62,62 0 0 1 111.13,188.89" fill="none" class="halo" stroke-width="30" stroke-linecap="butt" />
  <path d="M150.97,211.65 A62,62 0 0 1 109.91,187.3" fill="none" class="b2" stroke-width="16" stroke-linecap="butt" />
  <path d="M154.08,127.58 A62,62 0 0 1 154.59,171.59" fill="none" class="halo" stroke-width="30" stroke-linecap="butt" />
  <path d="M153.32,125.73 A62,62 0 0 1 153.87,173.46" fill="none" class="b3" stroke-width="16" stroke-linecap="butt" />
  <path d="M48.8,110.51 A62,62 0 0 1 87.17,88.94" fill="none" class="halo" stroke-width="30" stroke-linecap="butt" />
  <path d="M47.54,112.07 A62,62 0 0 1 89.15,88.68" fill="none" class="b3" stroke-width="16" stroke-linecap="butt" />
</svg>

<style>
  svg {
    display: block;
    flex: none;
  }
  .b1 {
    stroke: var(--brin-1);
  }
  .b2 {
    stroke: var(--brin-2);
  }
  .b3 {
    stroke: var(--brin-3);
  }
  .halo {
    stroke: var(--halo);
  }
</style>
