// Page d'accord de l'accès aux sites (Firefox, LibreWolf), ouverte dans un onglet depuis la fenêtre
// de l'extension : celle-ci se ferme dès que le navigateur affiche sa demande, l'onglet reste.

const ALL_SITES: chrome.permissions.Permissions = { origins: ["<all_urls>"] };
const etat = document.getElementById("etat");
const bouton = document.getElementById("autoriser") as HTMLButtonElement | null;

function accorde(): void {
  if (etat) {
    etat.textContent = "C'est fait : Tresse a accès à tous les sites. Cet onglet va se fermer.";
    etat.className = "status ok";
  }
  if (bouton) bouton.hidden = true;
  setTimeout(() => globalThis.close(), 1500);
}

void chrome.permissions.contains(ALL_SITES).then((ok) => {
  if (ok) accorde();
}, () => {});

bouton?.addEventListener("click", () => {
  // Appel direct dans le clic : la demande doit venir d'un geste de l'utilisateur.
  void chrome.permissions.request(ALL_SITES).then(
    (ok) => {
      if (ok) accorde();
      else if (etat) etat.textContent = "Refusé : recliquez pour réessayer.";
    },
    () => {
      if (etat) etat.textContent = "Le navigateur n'a pas pu afficher la demande : recliquez.";
    },
  );
});
