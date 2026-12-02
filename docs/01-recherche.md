# Recherche : bonnes pratiques pour un gestionnaire de téléchargements en Rust

Recherche du 2026-11-30 : documentation officielle (Chrome, Tauri, Microsoft, SQLite, Tokio), avis de
sécurité (CVE), retours d'incidents réels, pages crates.io. Chaque pratique est notée avec sa source et
ce qu'elle change pour Tresse. Ce qui n'a pas pu être confirmé est marqué `[A VERIFIER]`.

## 0. Leçons des incidents réels (ce type d'application est une cible)

| Incident | Ce qui s'est passé | Leçon pour Tresse |
|---|---|---|
| Free Download Manager, paquet Linux (2020-2022) | Le site officiel redirigeait certains visiteurs vers un `.deb` piégé (porte dérobée + vol de mots de passe) pendant au moins trois ans | Signer les versions, publier les empreintes signées, attestations de provenance ; ne jamais servir de binaire depuis une source non contrôlée |
| qBittorrent, CVE-2024-51774 (corrigée en 5.0.1) | Le gestionnaire de téléchargements interne ignorait toutes les erreurs de certificat TLS (homme du milieu, puis exécution de code) | Aucune option pour désactiver la vérification TLS, même en débogage |
| yt-dlp, CVE-2024-38519 (corrigée en 2024.07.01) | Extension de sous-titres non contrôlée : écriture de fichiers arbitraires, traversée de chemin sous Windows ; yt-dlp lit aussi une configuration dans le dossier courant | yt-dlp à jour, `--ignore-config`, dossier de travail vide dédié |
| yt-dlp, CVE-2024-22423 puis CVE-2025-54072 | Injection de commande via `--exec` sous Windows, corrections successives incomplètes | Ne jamais utiliser `--exec` ; aucun shell |
| Rust std, CVE-2024-24576 ("BatBadBut", corrigée en 1.77.2) | Échappement incorrect des arguments passés à un `.bat` / `.cmd` sous Windows | Ne lancer que des `.exe` par chemin absolu, Rust à jour |
| Usurpation par caractère U+202E (MITRE T1036.002) | Un nom "rapport\u{202E}fdp.exe" s'affiche comme "rapportexe.pdf" | Retirer les caractères de direction des noms de fichiers |

## 1. Sécurité

### 1.1 Extension et messagerie native
- Le manifeste de l'hôte natif liste les extensions autorisées dans `allowed_origins`, sans joker. Un hôte
  peut envoyer au plus 1 Mo à Chrome ; Chrome peut envoyer jusqu'à 64 Mio à l'hôte. Les scripts de
  contenu partagent le processus des pages non fiables : le service worker doit vérifier `sender` et
  nettoyer les données avant de les transmettre (documentation Chrome).
  -> Tresse : `sender.id` vérifié, schéma de messages strict, bornes plus basses que celles de Chrome
  (NEW-08, NEW-13).
- Firefox utilise `allowed_extensions` et d'autres emplacements de manifeste (documentation MDN).
  -> Tresse v1.1 : manifeste Firefox à part.
- Les navigateurs Linux en Flatpak ou Snap ne peuvent pas lancer un hôte natif du système par défaut ;
  les contournements (flatpak-spawn, permissions manuelles) sont fragiles (rapports KeePassXC, Mozilla).
  -> Tresse : documenter la limite, ne pas publier de Flatpak en v1.

### 1.2 Tauri 2
- Le coeur Rust a tous les droits ; la WebView n'accède qu'à ce que les capacités lui accordent. Tauri ne
  protège pas contre des capacités trop larges, du code Rust non sûr, ni la chaîne d'approvisionnement
  (page Security de Tauri).
- Capacités : fichiers dans `src-tauri/capabilities`, permissions par fenêtre ; une fenêtre présente dans
  plusieurs capacités cumule toutes leurs permissions ; par défaut toutes les commandes de l'application
  sont appelables depuis toutes les fenêtres, à restreindre avec `AppManifest::commands` dans `build.rs`.
- Contenu distant : désactivé par défaut ; sous Linux, Tauri ne distingue pas une iframe de la fenêtre.
- CSP : appliquée seulement si elle est configurée ; Tauri ajoute lui-même empreintes et nonces aux
  ressources embarquées ; éviter tout script distant (CDN).
  -> Tresse : une capacité par fenêtre, aucune URL distante, CSP stricte, polices embarquées (ADR-0002).
- Mises à jour : signature minisign obligatoire, impossible à désactiver (page du module updater).
  -> Tresse : clé privée en secret d'environnement protégé (ADR-0012).

### 1.3 Fichiers téléchargés
- Mark-of-the-Web : la méthode recommandée est de laisser Windows l'écrire via
  `IAttachmentExecute::Save` (suit les stratégies, déclenche l'antivirus) ; écrire `Zone.Identifier` à la
  main fonctionne mais ignore ces stratégies ; ne pas exposer le fichier dans un emplacement prévisible
  avant le marquage ; la marque disparaît sur un volume non NTFS (blog textslashplain, 2016 mis à jour
  en 2024, et compléments de 2022).
  -> Tresse : écriture du flux en Rust sûr en v1, posé sur le fichier partiel avant son nom final ;
  `IAttachmentExecute` écarté pour la v1 (code unsafe, ADR-0015).
- Linux : attribut `user.xdg.origin.url` défini par freedesktop ; Chromium a cessé de l'écrire, car une
  URL peut contenir un identifiant et un mot de passe (oss-security, 2019).
  -> Tresse : option désactivée par défaut, URL sans identifiants ni paramètres (NEW-07).
- Content-Disposition (RFC 6266) : préférer `filename*` à `filename`, ne garder que le dernier segment du
  chemin, traiter `\` et `/` comme séparateurs.
  -> Tresse : analyseur maison testé par propriétés et par fuzzing (pas de crate mûre : `content_disposition`
  0.4.0 date de 2024 et reste peu utilisée).
- Caractères de direction (U+202A à U+202E, U+2066 à U+2069) : à retirer ou afficher échappés (bug
  Mozilla 1995384, MITRE T1036.002).

### 1.4 Chaîne d'approvisionnement
- `cargo-deny` (licences, sources, doublons, avis), `cargo-audit` (RustSec), `cargo-vet` (revue humaine
  des crates), `cargo-auditable` (liste des dépendances intégrée au binaire), `cargo-cyclonedx` (SBOM).
  cargo-auditable rappelle qu'un SBOM n'empêche pas une attaque : il aide seulement à réagir.
- Le projet Rust a un objectif 2026 "Secure your supply chain" (SBOM fiables, détection des ruptures
  SemVer).
- Hooks du propriétaire (`rust-guard`) : version publiée depuis moins de 72 h refusée.
  Exemples constatés le 2026-11-30 : `tauri` 2.13.0, `zip` 9.9.0, `sha2` 0.11.3 et `interprocess`
  2.4.11 ont moins de 72 h ; prendre la version précédente au démarrage.

### 1.5 Signature Windows
- SignPath Foundation : signature gratuite pour les projets open source qualifiés (licence OSI, builds
  automatisés). Azure Artifact Signing : recommandé par Microsoft hors Store, mais la confiance
  SmartScreen se construit dans le temps ; signature publique limitée à certaines régions et des alertes
  SmartScreen signalées en 2026 (questions Microsoft Q&A) `[A VERIFIER au moment de signer]`.

## 2. Optimisation

### 2.1 Réseau
- HTTP/2 : reqwest garde en général une seule connexion TCP et y multiplexe les requêtes ; en désactivant
  HTTP/2, il revient au pool HTTP/1.1 (discussion reqwest 1470). Plusieurs plages sur une connexion
  partagent son contrôle de flux et les limites du serveur.
  -> Tresse : `http1_only()` pour le téléchargement segmenté (ADR-0004, NEW-24).
- aria2 : ne découpe pas une plage plus petite que 2 x `min-split-size` ; le nombre de connexions par
  serveur est un réglage séparé (défaut prudent) ; ouvrir une connexion coûte cher, d'où une sélection
  des morceaux qui limite les ouvertures (manuel aria2c).
  -> Tresse : garde `MinSegmentSize` 1 Mio / `MinSplitSize` 512 Kio d'IDM-REA, 8 connexions par défaut,
  16 au plus, mesurés en phase 2.
- Les serveurs "intelligents" refusent les plages, refusent les connexions en trop ou partagent le débit
  entre toutes les connexions d'un client (billet "Parallel downloading", 2024).
  -> Tresse : REL-01 (une connexion refusée abandonne seule, les autres continuent).
- reqwest 0.13 : rustls par défaut et vérificateur de la plateforme (autorités d'entreprise prises en
  compte) ; proxy du système lu sous Windows (registre, ProxyOverride) et macOS.

### 2.2 Disque
- Écritures positionnelles : `write_at` (Unix, `pwrite`) et `seek_write` (Windows, `WriteFile` avec
  position) n'ont pas exactement le même comportement ; aucune ne garantit d'écrire tout le tampon en un
  appel (documentation std). Ce sont des appels bloquants.
  -> Tresse : un écrivain par téléchargement sur un fil bloquant, boucle "tout écrire", écritures
  regroupées (au moins 1 Mio contigu quand c'est possible).
- NTFS : agrandir un fichier réserve l'espace sans écrire de zéros ; écrire au-delà de la "longueur de
  données valide" force le remplissage de zéros de l'intervalle, au moment de l'écriture
  (`SetFileValidData`, Raymond Chen). Avec 8 segments, la première écriture du dernier segment peut donc
  déclencher un remplissage de 7/8 du fichier. `SetFileValidData` exige un privilège d'administration et
  expose d'anciennes données : à exclure.
  -> Tresse : mesure dédiée (banc B-04, phase 2) avant toute optimisation.
- Linux : `set_len` crée un fichier creux ; réserver les blocs (fallocate, crate `fs4`) évite un disque
  plein au milieu et limite la fragmentation.

### 2.3 Concurrence
- Acteurs Tokio : une tâche propriétaire de son état, des messages par canal borné, des réponses par
  `oneshot` (Alice Ryhl, "Actors with Tokio").
- Arrêt propre : `CancellationToken` pour demander l'arrêt, `TaskTracker` pour attendre la fin ; à
  l'inverse de `JoinSet`, abandonner un `TaskTracker` n'interrompt pas ses tâches (documentation
  tokio-util).

### 2.4 Interface
- Les événements Tauri ne sont pas conçus pour la faible latence ou le haut débit ; les canaux
  (`Channel`) sont faits pour les flux ordonnés, et Tauri les utilise lui-même pour la progression des
  téléchargements (page "Calling the frontend").
  -> Tresse : progression par canal, 10 Hz au plus.

### 2.5 Persistance
- SQLite en WAL : `synchronous=NORMAL` reste cohérent mais peut perdre les dernières transactions en cas de
  coupure de courant ; un plantage de l'application ne perd rien ; `synchronous=FULL` garde tout (doc
  SQLite WAL, billet "SQLite durability").

## 3. Codage et tests

- Règles Rust du propriétaire (skill `rust-stack`) : lints pedantic, `unwrap` interdit hors tests,
  `#[expect(..., reason)]`, erreurs typées, pas de verrou tenu au-delà d'un `.await`, délais partout.
- Guides de référence : Microsoft Pragmatic Rust Guidelines, Rust API Guidelines, guide de l'ANSSI
  "Règles de programmation pour le développement d'applications sécurisées en Rust".
- Tests réseau déterministes : `turmoil` (Tokio) simule plusieurs hôtes sur un seul fil, avec latence,
  pertes, partitions ; le projet se dit "très expérimental".
  -> Tresse : faux serveur HTTP maison pour les tests de comportement, `turmoil` à évaluer pour les
  scénarios de coupure.
- Propriétés et fuzzing : `proptest` 1.12 pour les invariants (segments, noms), `cargo-fuzz` 0.13 pour les
  analyseurs (Content-Disposition, trames, sortie de yt-dlp).
- Mutation et couverture : `cargo-mutants` 27.1, `cargo-llvm-cov` 0.9.
- Types partagés : `tauri-specta` reste en version candidate pour Tauri 2 ; `ts-rs` 12.0.1 est stable
  (ADR-0008).

## 4. Écosystème : projets comparables

| Projet | Technologie | Intérêt pour Tresse |
|---|---|---|
| Gopeed | Go + Flutter, GPL-3.0, très actif | Capture navigateur, extensions par scripts |
| AB Download Manager | Kotlin, multi-plateforme | Alternative open source d'IDM la plus citée |
| Motrix | Electron + aria2 | Montre le coût d'Electron et l'intérêt d'aria2 |
| ODM, DLMan | Rust + Tauri + React | Concurrents directs sur la même pile : se distinguer par la fiabilité (reprises, intégrité), la sécurité et l'intégration vidéo |

`[A VERIFIER]` : piles techniques et licences de ces projets d'après leurs dépôts avant de les citer
publiquement.

## 5. Questions que la recherche n'a pas tranchées

1. Gain réel de N connexions HTTP/1.1 contre N flux HTTP/2 sur les grands hébergeurs : à mesurer.
2. Coût réel du remplissage de zéros NTFS avec 8 segments sur SSD et disque dur : banc B-04.
3. Surveillance du presse-papiers sous Wayland (GNOME, KDE, Hyprland) : comportement de
   `tauri-plugin-clipboard-manager` et d'`arboard` à vérifier sur chaque environnement.
4. Clé GPG de yt-dlp : empreinte à vérifier par une seconde source avant de l'épingler.
5. Chiffrement du protocole BitTorrent dans librqbit (pour le jour où les torrents reviendront).

## Sources

Sécurité
- Chrome, Native messaging : https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging
- MDN, Native messaging : https://developer.mozilla.org/Add-ons/WebExtensions/Native_messaging
- Tauri, Security : https://v2.tauri.app/security/
- Tauri, Capabilities : https://v2.tauri.app/security/capabilities/
- Tauri, CSP : https://v2.tauri.app/security/csp/
- Tauri, Permissions : https://v2.tauri.app/security/permissions/
- Tauri, Updater : https://v2.tauri.app/plugin/updater/
- GitHub Security Lab, GHSL-2024-090 (yt-dlp) : https://securitylab.github.com/advisories/GHSL-2024-090_yt-dlp/
- OSV, CVE-2024-38519 : https://osv.dev/vulnerability/CVE-2024-38519
- OSV, CVE-2024-22423 : https://osv.dev/vulnerability/CVE-2024-22423
- Feedly, CVE-2024-22423 et suite CVE-2025-54072 : https://feedly.com/cve/CVE-2024-22423
- NVD, CVE-2024-51774 (qBittorrent) : https://nvd.nist.gov/vuln/detail/CVE-2024-51774
- Wiz, CVE-2024-51774 : https://www.wiz.io/vulnerability-database/cve/cve-2024-51774
- Kaspersky Securelist, Free Download Manager : https://securelist.com/backdoored-free-download-manager-linux-malware/110465/
- Rust, CVE-2024-24576 : https://blog.rust-lang.org/2024/04/09/cve-2024-24576.html
- Mark-of-the-Web : https://textslashplain.com/2016/04/04/downloads-and-the-mark-of-the-web/
- Mark-of-the-Web, compléments : https://textslashplain.com/2022/12/02/mark-of-the-web-additional-guidance
- Microsoft, Attachment Manager : https://support.microsoft.com/en-us/help/883260
- MITRE ATT&CK T1036.002 : https://attack.mitre.org/techniques/T1036/002/
- Mozilla, bug 1995384 : https://bugzilla.mozilla.org/show_bug.cgi?id=1995384
- RFC 6266 : https://httpwg.org/specs/rfc6266.html
- Chromium, attributs étendus Linux : https://chromium.googlesource.com/chromium/src/+/4ac09b7fc3abe50520e0fb7b3bd8c67056d047b9/components/download/quarantine/common_linux.cc
- oss-security 2019, URL d'origine en attribut : https://openwall.com/lists/oss-security/2019/01/02/1
- KeePassXC, Flatpak et messagerie native : https://github.com/keepassxreboot/keepassxc-browser/issues/1267
- Mozilla, bug 1621763 (Flatpak) : https://bugzilla.mozilla.org/show_bug.cgi?id=1621763
- Microsoft, options de signature : https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options
- cargo-vet : https://github.com/mozilla/cargo-vet
- cargo-auditable : https://github.com/rust-secure-code/cargo-auditable
- Rust project goals 2026 : https://rust-lang.github.io/rust-project-goals/2026/roadmap-secure-your-supply-chain.html
- ANSSI, guide Rust : https://anssi-fr.github.io/rust-guide
- Microsoft Pragmatic Rust Guidelines : https://microsoft.github.io/rust-guidelines/

Optimisation
- reqwest et HTTP/2 : https://github.com/seanmonstar/reqwest/discussions/1470
- reqwest 0.13, rustls par défaut : https://seanmonstar.com/blog/reqwest-v013-rustls-default/
- Parallel downloading : https://textslashplain.com/2024/11/22/parallel-downloading/
- Manuel aria2c : https://aria2.github.io/manual/en/html/aria2c
- SetFileValidData : https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-setfilevaliddata
- Raymond Chen, longueur de données valide : https://devblogs.microsoft.com/oldnewthing/20150710-00/?p=45171
- std FileExt (Unix) : https://doc.rust-lang.org/std/os/unix/fs/trait.FileExt.html
- std FileExt (Windows) : https://doc.rust-lang.org/std/os/windows/fs/trait.FileExt.html
- Tokio, arrêt propre : https://tokio.rs/tokio/topics/shutdown
- tokio-util TaskTracker : https://docs.rs/tokio-util/latest/tokio_util/task/struct.TaskTracker.html
- Actors with Tokio : https://ryhl.io/blog/actors-with-tokio/
- Tauri, Calling the frontend : https://v2.tauri.app/develop/calling-frontend/
- SQLite WAL : https://www.sqlite.org/wal.html
- SQLite durability : https://www.agwa.name/blog/post/sqlite_durability

Codage, tests, écosystème
- turmoil : https://github.com/tokio-rs/turmoil
- tauri-specta : https://lib.rs/crates/tauri-specta
- ts-rs : https://github.com/Aleph-Alpha/ts-rs
- rqbit / librqbit : https://github.com/ikatson/rqbit
- Tauri et SvelteKit : https://v2.tauri.app/start/frontend/sveltekit/
- Gopeed : https://www.opensourcealternatives.to/item/gopeed
- AB Download Manager : https://itsfoss.com/news/ab-download-manager.md
- Gestionnaires de téléchargements 2026 (ODM, DLMan) : https://dev.to/soroushpng/best-download-managers-in-2026-macos-windows-linux-opb
- crates.io (versions, licences, dates) : API publique `https://crates.io/api/v1/crates/<nom>`, consultée le 2026-11-30
