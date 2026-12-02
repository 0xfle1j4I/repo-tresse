# ADR-0012 : Empaquetage, signature et mises à jour

- Statut : acceptée en partie le 2026-11-30 (paquets ; voir "Mise en oeuvre") ; allégée tant que le
  projet reste personnel (ADR-0011) : pas de signature Windows payante, pas de SignPath (licence approuvée par l'OSI exigée),
  signatures minisign gardées pour les mises à jour
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
Faits vérifiés le 2026-11-30 :
- Le module de mise à jour de Tauri 2 exige une signature (minisign, Ed25519) qui ne peut pas être
  désactivée (https://v2.tauri.app/plugin/updater/).
- Windows : SignPath Foundation offre une signature gratuite aux projets open source qualifiés ; la
  signature "publique" d'Azure Artifact Signing est réservée à certaines régions (organisations des
  États-Unis, du Canada, de l'UE et du Royaume-Uni ; particuliers des États-Unis et du Canada, selon un
  article de février 2026), et des utilisateurs signalent encore des alertes SmartScreen en 2026.
- Les navigateurs Linux en Flatpak ou Snap ne peuvent pas, par défaut, lancer un hôte de messagerie
  native installé sur le système (bacs à sable) ; les contournements sont fragiles
  (https://github.com/keepassxreboot/keepassxc-browser/issues/1267).

## Décision
- Windows : installateur NSIS par utilisateur (sans droits administrateur, clés HKCU), plus une archive
  portable ; exécutables et installateur signés (SignPath si le dépôt est public et la licence OSI,
  sinon certificat de signature payant ou pas de signature en bêta).
- Linux : AppImage, `.deb`, `.rpm`, et un PKGBUILD pour l'AUR (Arch, Omarchy). Pas de Flatpak ni de Snap
  en v1 (messagerie native).
- Chaque version : `SHA256SUMS` signé avec minisign, SBOM CycloneDX (`cargo-cyclonedx` + npm), binaires
  construits avec `cargo auditable`, attestation de provenance GitHub.
- Mises à jour : module officiel Tauri, clé privée dans un secret GitHub d'environnement protégé
  (approbation manuelle), clé publique intégrée à l'application ; jamais de mise à jour non signée.

## Alternatives écartées
- MSI seul : demande souvent des droits administrateur.
- Flatpak : incompatible avec la messagerie native des navigateurs eux-mêmes en Flatpak.

## Conséquences
- Sans signature Windows, SmartScreen avertit à l'installation : acceptable en bêta, à éviter en v1.

## Mise en oeuvre (2026-11-30)
- Fait : `release.yml` construit sur tag `vX.Y.Z` l'installateur NSIS par utilisateur (Windows, en
  français ou en anglais selon le système), le `.deb` et le `.rpm` (Ubuntu 22.04, glibc 2.35), calcule
  `SHA256SUMS` et crée un brouillon de version ; le `.deb` et le `.rpm` déclarent
  libayatana-appindicator (chargée à l'exécution, Tauri ne la déclare pas) ; raccourci de menu commun
  (`src-tauri/linux/tresse.desktop`, rubrique Internet) ; `docs/licences-tierces.md` joint (ADR-0014).
- Depuis les sources : `scripts/installer.sh` (Linux, installation dans `~/.local`, sans droits
  administrateur) et `scripts/installer.ps1` (Windows, prérequis par winget puis installateur NSIS).
- Reporté : AppImage (le bundler de Tauri télécharge pendant la construction linuxdeploy et ses
  greffons, dont un greffon "continuous" non épinglé ni vérifié ; à reprendre avec des outils épinglés
  par empreinte), archive portable, PKGBUILD (AUR), signatures, SBOM, attestation, mises à jour.
- Les outils NSIS sont téléchargés par le bundler de Tauri avec une empreinte vérifiée (SHA-1) : risque
  accepté en attendant la phase 9.
- 2026-12-02 : publication directe (version d'essai, `--prerelease`) au lieu d'un brouillon, à la
  demande du propriétaire : le brouillon de la 0.1.0 restait invisible de `gh release download` et
  n'avait pas les correctifs de la recette Windows. La vérification se fait avant le tag, sur les
  artefacts d'un "Run workflow".

## Vérification
Installation et désinstallation testées sur des machines vierges (Windows 11, Arch, Ubuntu LTS) ;
vérification de signature des mises à jour par un test d'intégration (fausse mise à jour non signée
refusée).
