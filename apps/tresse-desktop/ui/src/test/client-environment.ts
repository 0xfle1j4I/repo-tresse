// Environnement Vitest "client" sans DOM : le code `.svelte.ts` est compilé pour le navigateur, où les
// effets s'exécutent (la compilation serveur les ignore). Pour les tests de réactivité des stores.
import type { Environment } from 'vitest/runtime';

export default {
  name: 'client-sans-dom',
  viteEnvironment: 'client',
  setup() {
    return { teardown() {} };
  },
} satisfies Environment;
