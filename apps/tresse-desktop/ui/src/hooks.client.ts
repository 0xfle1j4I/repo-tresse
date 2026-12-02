// Crochets du client SvelteKit (toutes les fenêtres de Tresse).
//
// SvelteKit cherche une nouvelle version de l'application (`/_app/version.json`) à chaque retour
// du focus, sans réglage pour l'en empêcher. Dans Tresse, la version ne change qu'avec une
// installation, et la CSP (`connect-src` limité à l'IPC) bloquerait la requête : elle est servie
// ici, sans réseau, avec la version courante. Toute autre requête passe inchangée.
import { version } from '$app/env';

const VERSION_FILE = '/_app/version.json';
const original = window.fetch.bind(window);

window.fetch = (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
  const target = input instanceof Request ? input.url : input instanceof URL ? input.href : input;
  if (new URL(target, window.location.href).pathname === VERSION_FILE) {
    return Promise.resolve(
      new Response(JSON.stringify({ version }), { headers: { 'content-type': 'application/json' } }),
    );
  }
  return original(input, init);
};
