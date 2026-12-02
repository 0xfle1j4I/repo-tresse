# ADR-0015 : Mark-of-the-Web écrit en Rust sûr, avant que le fichier porte son nom final

- Statut : acceptée (le propriétaire a délégué les décisions du plan le 2026-12-01 : "continu jusqu'à
  la fin du projet" ; choix conservateur, aucune exception à `unsafe_code = "forbid"`)
- Date : 2026-12-01
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
Un fichier venu d'Internet doit porter la marque Web (Mark-of-the-Web, NEW-07) : sous Windows, le flux
NTFS `Zone.Identifier` (`ZoneId=3`) que lisent SmartScreen, Office (mode protégé) et l'Explorateur.
IDM-REA l'écrit lui-même. Le plan (T7.6, `docs/01-recherche.md` 1.3, `docs/05-modele-de-menaces.md`
section 5) demandait de choisir entre :
- écrire le flux soi-même (ce que fait Tresse depuis la phase 2, en Rust sûr : `std::fs::write` sur
  `<fichier>:Zone.Identifier`) ;
- appeler `IAttachmentExecute::Save` (Attachment Manager de Windows), la méthode que Microsoft
  recommande : elle suit les stratégies de l'entreprise (types de fichiers bloqués, "ne pas conserver
  les informations de zone") et demande un examen antivirus à l'enregistrement.

Faits vérifiés :
- `IAttachmentExecute` est une interface COM : `CoInitializeEx`, `CoCreateInstance`, puis
  `SetClientGuid`, `SetLocalPath`, `SetSource`, `SetReferrer`, `Save`. Depuis Rust, chaque appel passe
  par la crate `windows` et un bloc `unsafe` ; le projet l'interdit partout (`forbid`), sauf dans
  `tresse-sys` après une ADR.
- Écrire le flux soi-même suffit à SmartScreen et à Office : ils lisent le flux, pas la façon dont il
  a été écrit (blog textslashplain, "Downloads and the Mark-of-the-Web", 2016 mis à jour en 2024).
  Firefox écrit lui aussi le flux directement ; Chromium appelle `IAttachmentExecute` et revient à
  l'écriture directe en cas d'échec.
- L'antivirus de Windows (protection en temps réel) examine de toute façon les fichiers écrits sur le
  disque ; seul l'examen demandé explicitement par `Save` manque. Firefox lit en plus la stratégie
  "ne pas conserver les informations de zone" avant d'écrire le flux.
- Le flux suit le fichier quand il est renommé sur le même volume NTFS ; il disparaît sur un volume
  sans flux nommés (FAT32, exFAT, certains partages réseau).
- Jusqu'ici, Tresse donnait au fichier son nom final, puis écrivait le flux : pendant un court
  instant, le fichier existait sous son nom final sans marque. La recherche (1.3) demande de ne pas
  exposer le fichier dans un emplacement prévisible avant le marquage.
- Sous Linux, l'attribut étendu `user.xdg.origin.url` (freedesktop) note l'adresse d'origine ;
  Chromium a cessé de l'écrire, une adresse pouvant contenir un identifiant ou un jeton (oss-security,
  2019). La crate `xattr` 1.7.0 (MIT ou Apache-2.0, prévue dans `docs/versions.md`) l'écrit sans
  `unsafe` dans Tresse ; elle n'ajoute que sa propre crate (rustix 1.1.6 est déjà dans le verrou).

## Décision
Tresse garde, pour la v1, la marque Web écrite par lui-même en Rust sûr, et la pose sur le fichier
partiel (ou le fichier de travail de yt-dlp) avant de lui donner son nom final.

Détails :
- Windows : flux `Zone.Identifier` (`ZoneId=3`, `ReferrerUrl` et `HostUrl` sans identifiants,
  paramètres ni fragment), écrit sur le fichier partiel une fois synchronisé et fermé ; le renommage
  final, dans le même dossier, l'emporte avec lui. Un volume sans flux nommés : la marque manque,
  sans erreur (comme Firefox et IDM-REA).
- Linux : attributs `user.xdg.origin.url` et `user.xdg.referrer.url` (mêmes adresses épurées),
  seulement si le réglage "Noter l'adresse d'origine des fichiers" est actif (désactivé par défaut,
  `recordOriginUrl`) ; un système de fichiers sans attributs étendus : rien, sans erreur.
- Les programmes que Tresse installe lui-même (yt-dlp, Deno, ffmpeg) restent sans marque : leur
  empreinte SHA-256 est vérifiée avant l'installation (ADR-0007).

## Alternatives écartées
- `IAttachmentExecute::Save` dès la v1 : demande du code `unsafe` (COM) et une exception à la règle
  du projet, pour un gain limité aux postes d'entreprise gérés par stratégie ; à reprendre si un tel
  besoin apparaît (nouvelle ADR, code isolé dans `tresse-sys`, tests sous Windows).
- Les deux (appel COM, puis écriture directe en secours, comme Chromium) : même coût `unsafe`.
- Marquer après le renommage final (comportement d'avant cette ADR) : laisse un instant le fichier
  sous son nom final sans marque.
- Attribut Linux actif par défaut : contraire au choix de Chromium pour la vie privée ; l'adresse
  épurée reste une trace de navigation.

## Conséquences
- Plus simple : aucun `unsafe`, aucun appel COM, même code de marquage pour le moteur HTTP et pour
  yt-dlp ; le fichier final est marqué dès qu'il apparaît.
- Plus difficile ou risques acceptés : les stratégies "Attachment Manager" d'une entreprise ne
  s'appliquent pas aux fichiers de Tresse (la marque est même posée quand une stratégie demande de ne
  pas la conserver : choix plus prudent) ; pas d'examen antivirus explicite à l'enregistrement.
- Le réglage `recordOriginUrl` s'ajoute au contrat (ajout compatible, `false` si absent).

## Vérification
- Tests : contenu du flux (adresse épurée), attribut Linux présent sur le fichier final seulement
  quand le réglage est actif et absent sinon, pour le moteur HTTP et pour yt-dlp.
- Recette Windows (phase 2 et phase 7) : `Get-Content <fichier> -Stream Zone.Identifier` après un
  téléchargement, avertissement SmartScreen à l'ouverture d'un exécutable téléchargé.
- À revoir avant la v2, ou dès qu'un utilisateur en entreprise signale une stratégie ignorée.
