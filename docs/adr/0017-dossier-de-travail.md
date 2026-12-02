# ADR-0017 : Dossier de travail des téléchargements

- Statut : acceptée (demande du propriétaire, 2026-12-01 : "tout est dans le dossier temp ; quand
  c'est reconstruit, on le met dans le dossier final", comme les gestionnaires habituels)
- Date : 2026-12-01
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
Jusqu'ici, le fichier partiel du moteur (`<nom>.<id>.part`) et les fichiers de travail de yt-dlp
(`tresse-<id>.*`) vivaient dans le dossier de destination (Vidéos, Programmes...) : l'utilisateur y
voyait des fichiers à moitié reçus. IDM télécharge dans un dossier de travail de l'application, puis
pose le fichier terminé dans son dossier final.

## Décision
L'application donne au service un dossier de travail, `temp` dans le dossier local de Tresse
(`~/.local/share/app.tresse.desktop/temp`, `%LOCALAPPDATA%\app.tresse.desktop\temp`, ou `donnees\temp`
en portable) :
- le moteur y crée le fichier partiel (`Job::work_dir`) ; yt-dlp y écrit ses fichiers de travail
  (`DownloadSpec::temp_dir`) ;
- à la fin, le fichier terminé prend son nom final dans la destination : renommage sur le même
  disque ; sur un autre disque, copie synchronisée (`sync_all`) puis suppression de l'original, la
  marque Web (ADR-0015) étant reposée sur la copie ; une copie qui échoue retire le fichier final
  réservé et garde le fichier de travail (nouvelle tentative) ;
- l'espace libre est vérifié sur le disque de travail, et aussi sur celui de la destination quand
  ils diffèrent ;
- le retrait d'une vidéo et la recherche des fichiers partiels orphelins couvrent ce dossier.
Sans dossier de travail (ligne de commande `tresse-cli`), rien ne change : le fichier partiel reste
à côté de la destination. Un téléchargement commencé avant ce changement reprend son fichier partiel
là où il est (chemin enregistré).

## Alternatives écartées
- Un dossier de travail par disque (à la racine de chaque disque de destination) : pas de copie,
  mais des dossiers créés hors du dossier de l'utilisateur.
- Garder les fichiers partiels dans un sous-dossier caché de la destination : la destination reste
  encombrée et partagée (synchronisation, sauvegardes).

## Conséquences
- Destination sur un autre disque que le dossier de travail (disque externe, partition séparée) :
  la fin d'un gros fichier prend le temps d'une copie et demande un moment la place des deux.
- Le dossier de travail grossit pendant les téléchargements ; il est vidé à leur fin ou à leur
  retrait.

## Vérification
Tests : fichier partiel né dans le dossier de travail, destination vide pendant le transfert puis
seul le fichier terminé (moteur, et service avec le moteur réel) ; copie d'un autre disque complète
puis original retiré ; copie échouée sans fichier final cassé.
