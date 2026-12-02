# Passer d'IDM-REA à Tresse (Windows)

Tresse remplace IDM-REA : mêmes catégories de rangement, même fenêtre de capture, même extension
de navigateur dans son principe. Ce guide dit ce qui est repris tout seul, ce qui ne l'est pas, et
comment retirer proprement l'ancienne liaison avec le navigateur.

## 1. Installer Tresse, puis le lancer une fois

Installer Tresse (`docs/installation.md`, section Windows), fermer IDM-REA, puis lancer Tresse.
**Au premier démarrage**, Tresse lit le dossier de données d'IDM-REA
(`%LOCALAPPDATA%\DownloadManager`) et reprend :

- la liste des téléchargements : terminés, en échec, en pause ; ceux qui étaient en cours reviennent
  **en pause** (rien ne repart tout seul) et reprennent là où ils en étaient si leur fichier partiel
  est toujours là (sinon, depuis le début) ;
- les vidéos de la liste (qualité, sous-titres) ;
- les réglages : dossier principal (gardé s'il existe, par exemple `Téléchargements\REAIDM`),
  nombre de téléchargements simultanés et de connexions (ramenés dans les bornes de Tresse : 10 et
  16 au plus), limite de vitesse, nouvelles tentatives, fenêtres affichées, options vidéo.

La fenêtre principale affiche alors un récapitulatif ("Données d'IDM-REA reprises") ; on le ferme
quand on l'a lu.

Ne sont **pas** repris :

- les **cookies** (en-têtes `Cookie` enregistrés par IDM-REA) : jamais, par sécurité. Un lien qui
  demandait d'être connecté se relance depuis sa page d'origine ;
- les **torrents** (`torrents.json`) : Tresse ne les gère pas en version 1 ; ils restent dans
  IDM-REA ;
- les entrées illisibles (comptées dans le récapitulatif) et les adresses autres que http/https.

Le dossier d'IDM-REA n'est jamais modifié ni supprimé : on peut revenir en arrière. La reprise n'a
lieu qu'au premier démarrage de Tresse ; pour la refaire, quitter Tresse et supprimer sa base
(`%APPDATA%\app.tresse.desktop\tresse.db` et ses fichiers `-wal` et `-shm`), ce qui efface la liste de
Tresse (les fichiers téléchargés restent).

## 2. Remplacer l'extension du navigateur

1. Installer l'extension de Tresse (`docs/installation.md`, section "Extension du navigateur").
2. Dans `chrome://extensions` (Edge : `edge://extensions`), **désactiver puis supprimer** l'extension
   d'IDM-REA : deux extensions actives captureraient le même téléchargement.
3. Cliquer sur l'icône de Tresse : "Relié à Tresse" confirme la liaison.

## 3. Retirer l'ancien hôte natif (facultatif)

IDM-REA avait déclaré aux navigateurs un hôte de messagerie native nommé
`local.idm_rea.download_manager` (clés de registre de l'utilisateur, aucune donnée personnelle).
Une fois l'extension d'IDM-REA supprimée, ces clés ne servent plus. Tresse ne les retire pas de
lui-même ; pour les retirer, dans PowerShell (sans droits administrateur) :

```powershell
$hote = 'local.idm_rea.download_manager'
foreach ($racine in 'Google\Chrome', 'Microsoft\Edge', 'BraveSoftware\Brave-Browser', 'Chromium', 'Vivaldi') {
    Remove-Item -Path "HKCU:\Software\$racine\NativeMessagingHosts\$hote" -ErrorAction SilentlyContinue
}
```

Le manifeste correspondant (`%LOCALAPPDATA%\DownloadManager\hote-natif.json`) peut rester : sans clé
de registre, aucun navigateur ne le lit.

## 4. Désinstaller IDM-REA (quand tout va bien)

Une fois les téléchargements repris vérifiés dans Tresse, IDM-REA peut être désinstallé. Ses
fichiers téléchargés restent où ils sont ; son dossier de données (`%LOCALAPPDATA%\DownloadManager`)
peut être supprimé à la main si on n'en a plus besoin (il contient la liste des torrents).
