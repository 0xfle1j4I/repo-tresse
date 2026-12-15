<script lang="ts">
  // À propos : version, système, mode du service, origine du projet et crédits (docs/credits.md).
  import { onMount } from 'svelte';
  import { api, toApiError } from '#lib/api/client.ts';
  import Button from '#lib/components/Button.svelte';
  import Logo from '#lib/components/Logo.svelte';
  import Window from '#lib/components/Window.svelte';
  import { app, loadBasics } from '#lib/stores/app.svelte.ts';
  import { formatFullDate } from '#lib/format.ts';
  import type { Platform, UpdateStatus } from '#lib/types.ts';
  import { closeWindow } from '#lib/windows.ts';

  const PLATFORMS: Record<Platform, string> = { windows: 'Windows', linux: 'Linux', macos: 'macOS' };

  /** Nouvelles versions (NEW-29) : dernier résultat connu, puis à la demande. */
  let update = $state<UpdateStatus | null>(null);
  let checking = $state(false);
  let updateProblem = $state<string | null>(null);

  onMount(() => {
    void loadBasics();
    void api
      .checkUpdate()
      .then((status) => (update = status))
      .catch(() => undefined);
  });

  async function checkNow(): Promise<void> {
    checking = true;
    updateProblem = null;
    try {
      update = await api.checkUpdate(true);
    } catch (error) {
      updateProblem = toApiError(error).message;
    } finally {
      checking = false;
    }
  }

  function openUpdatePage(): void {
    api.openUpdatePage().catch((error: unknown) => (updateProblem = toApiError(error).message));
  }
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
    Téléchargements rapides et reprenables, vidéos, capture depuis le navigateur. Windows et Linux.
  </p>
  <p class="discret">Réécriture en Rust d'IDM-REA, avec son auteur. Projet personnel.</p>

  <section aria-labelledby="titre-versions">
    <h2 class="libelle" id="titre-versions">Mises à jour</h2>
    {#if update?.available}
      <p class="nouvelle">
        Tresse <strong>{update.available.version}</strong>{update.available.test ? ' (version de test)' : ''} est disponible.
      </p>
    {:else if update?.checkedAt}
      <p class="discret">À jour : dernière vérification le {formatFullDate(update.checkedAt)}.</p>
    {:else}
      <p class="discret">Aucune vérification pour l'instant.</p>
    {/if}
    {#if updateProblem}<p class="probleme" role="alert">{updateProblem}</p>{/if}
    <div class="boutons">
      <Button icon="recherche" disabled={checking} onclick={checkNow}>{checking ? 'Recherche...' : 'Rechercher maintenant'}</Button>
      {#if update?.available}
        <Button variant="principal" icon="ouvrir" onclick={openUpdatePage}>Voir la version</Button>
      {/if}
    </div>
  </section>

  <section aria-labelledby="titre-credits">
    <h2 class="libelle" id="titre-credits">Crédits</h2>
    <ul>
      <li>Polices Bricolage Grotesque et JetBrains Mono, sous licence SIL Open Font 1.1.</li>
      <li>Logo, icônes et anneaux borroméens dessinés pour Tresse, en formes géométriques simples.</li>
      <li>Couleurs : palette Color Hunt 222831, 393E46, FFD369, EEEEEE.</li>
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
    font: 800 40px/44px var(--font-marque);
    letter-spacing: -0.03em;
    text-transform: lowercase;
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
    padding: 12px 14px;
    border: 1px solid var(--separateur);
    border-radius: var(--rayon-carte);
    background: var(--surface);
  }
  h2 {
    margin: 0;
  }
  .nouvelle {
    color: var(--texte);
  }
  .probleme {
    color: var(--erreur);
  }
  .boutons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 4px;
  }
  ul {
    display: grid;
    gap: 4px;
    margin: 0;
    padding-left: 18px;
    color: var(--texte-doux);
    font-size: 13px;
    line-height: 18px;
  }
</style>
