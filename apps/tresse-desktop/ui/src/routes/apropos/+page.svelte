<script lang="ts">
  // À propos : version, système, mode du service, origine du projet et crédits (docs/credits.md).
  import { onMount } from 'svelte';
  import Button from '#lib/components/Button.svelte';
  import Logo from '#lib/components/Logo.svelte';
  import Window from '#lib/components/Window.svelte';
  import { app, loadBasics } from '#lib/stores/app.svelte.ts';
  import type { Platform } from '#lib/types.ts';
  import { closeWindow } from '#lib/windows.ts';

  const PLATFORMS: Record<Platform, string> = { windows: 'Windows', linux: 'Linux', macos: 'macOS' };

  onMount(() => {
    void loadBasics();
  });
</script>

<Window title="À propos de Tresse" onescape={closeWindow}>
  <div class="marque">
    <Logo size={88} animated />
    <div>
      <p class="nom">Tresse</p>
      {#if app.info}
        <p class="discret">
          Version {app.info.appVersion} · {PLATFORMS[app.info.platform]} · contrat {app.info.apiVersion}
        </p>
        {#if app.info.mode === 'simulation'}
          <p class="simulation">Mode simulation : téléchargements factices, rien n'est écrit sur le disque.</p>
        {/if}
      {/if}
    </div>
  </div>

  <p>
    Gestionnaire de téléchargements pour Windows et Linux : plusieurs connexions par fichier, reprise après une coupure,
    vidéos et musique, liaison avec le navigateur.
  </p>
  <p class="discret">Réécriture en Rust d'IDM-REA, avec son auteur. Projet personnel.</p>

  <section aria-labelledby="titre-credits">
    <h2 class="libelle" id="titre-credits">Crédits</h2>
    <ul>
      <li>Polices Inter et JetBrains Mono, sous licence SIL Open Font 1.1.</li>
      <li>Logo, icônes et anneaux borroméens dessinés pour Tresse, en formes géométriques simples.</li>
      <li>Couleurs : palette Color Hunt 090040, 471396, B13BFF, FFCC00.</li>
      <li>Fenêtres : Tauri et Svelte. Vidéos : yt-dlp, Deno et ffmpeg, installés à la demande.</li>
      <li>
        Composants sous Mozilla Public License 2.0 (tirés par Tauri) : sources indiquées dans
        <span class="mono">licences-tierces.md</span>, installé avec Tresse.
      </li>
    </ul>
  </section>

  {#snippet actions()}
    <Button onclick={closeWindow}>Fermer</Button>
  {/snippet}
</Window>

<style>
  .marque {
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .marque p {
    margin: 0;
  }
  .nom {
    font-size: 28px;
    line-height: 34px;
    font-weight: 800;
    letter-spacing: -0.01em;
  }
  p {
    margin: 0;
  }
  .discret {
    color: var(--texte-discret);
  }
  .simulation {
    margin-top: 6px !important;
    color: var(--attention);
  }
  section {
    display: grid;
    gap: 6px;
  }
  h2 {
    margin: 0;
  }
  ul {
    display: grid;
    gap: 4px;
    margin: 0;
    padding-left: 18px;
    color: var(--texte-doux);
  }
</style>
