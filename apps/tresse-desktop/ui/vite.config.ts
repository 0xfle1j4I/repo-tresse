/// <reference types="vitest/config" />
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite';

// SvelteKit 3 : la configuration passe par le plugin (svelte.config.js n'est plus lu).
// SPA statique servie par Tauri : pas de rendu serveur, page de repli index.html pour toutes les
// adresses de fenêtre (suivi/<id>, capture/<id>...).
export default defineConfig({
  plugins: [
    tailwindcss(),
    sveltekit({
      adapter: adapter({ fallback: 'index.html' }),
      preprocess: vitePreprocess(),
    }),
  ],
  // Aucun fichier inliné en data: (polices, images) : la CSP de Tauri n'autorise que 'self'.
  build: { assetsInlineLimit: 0 },
  clearScreen: false,
  server: { host: '127.0.0.1', port: 5173, strictPort: true },
  // Tests sous Node, mais code compilé pour le navigateur (comme dans l'application) : la
  // compilation serveur de Svelte n'exécute aucun effet (tests de réactivité des stores).
  test: { include: ['src/**/*.test.ts'], environment: './src/test/client-environment.ts' },
});
