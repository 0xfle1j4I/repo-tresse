# Installe ou met à jour Tresse sous Windows 10 ou 11, pour l'utilisateur courant (sans droits
# administrateur) :
#
#   irm https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.ps1 | iex
#
# Version de test, si elle est plus récente :
#   $env:TRESSE_TEST=1; irm https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.ps1 | iex
# ou, sans variable d'environnement :
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.ps1))) -Test
#
# Télécharge l'installateur de la version (Tresse_X.Y.Z_x64-setup.exe), compare son empreinte au
# SHA256SUMS de la même version, puis l'exécute sans questions (/S). Relancer la même commande met à
# jour ; liste, réglages et fichiers téléchargés sont gardés. Jamais de retour à une version plus
# ancienne (elle ne relirait pas une base plus récente). Désinstaller : Paramètres > Applications.
#
# Fichier enregistré en UTF-8 SANS BOM, exprès : il est fait pour "irm | iex" (texte décodé d'après
# l'en-tête charset=utf-8), où un BOM arriverait en tête du script. Compatible Windows PowerShell 5.1.
# Tout est dans un bloc : "iex" exécute le texte dans la session de l'utilisateur, qui ne garde ainsi
# ni variable, ni fonction, ni réglage (StrictMode, préférences) ; @args lui transmet -Test.
& {
    param([switch]$Test)
    Set-StrictMode -Version 3.0
    $ErrorActionPreference = 'Stop'
    # Barre de progression de Windows PowerShell 5.1 : téléchargement très ralenti sans cela.
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor
        [Net.SecurityProtocolType]::Tls12

    $Depot = '0xfle1j4I/repo-tresse'
    $Canal = if ($Test -or $env:TRESSE_TEST -eq '1') { 'test' } else { 'stable' }

    function Write-Info([string]$Message) { Write-Host "[*] $Message" }
    function Write-Ok([string]$Message) { Write-Host "[+] $Message" -ForegroundColor Green }
    function Stop-Installation([string]$Message) {
        Write-Host "[x] $Message" -ForegroundColor Red
        throw 'Installation de Tresse interrompue.'
    }

    # Clé de tri d'une version vX.Y.Z ou X.Y.Z-beta.N (X.Y.Z-beta.N avant X.Y.Z) ; $null sinon.
    function Get-Cle([string]$Version) {
        $m = [regex]::Match($Version, '^v?([0-9]{1,9})\.([0-9]{1,9})\.([0-9]{1,9})(-beta\.([1-9][0-9]{0,4}))?$')
        if (-not $m.Success) { return $null }
        $etape = if ($m.Groups[5].Success) { [int]$m.Groups[5].Value } else { 99999 }
        return '{0:D9}{1:D9}{2:D9}{3:D5}' -f [int]$m.Groups[1].Value, [int]$m.Groups[2].Value,
            [int]$m.Groups[3].Value, $etape
    }

    function Test-PlusRecente([string]$A, [string]$B) {
        return [string]::CompareOrdinal((Get-Cle $A), (Get-Cle $B)) -gt 0
    }

    # Dernière version stable ("Latest"), ou avec -Test la plus haute version publiée.
    function Get-Etiquette {
        $api = "https://api.github.com/repos/$Depot/releases"
        try {
            if ($Canal -eq 'stable') {
                $etiquettes = @((Invoke-RestMethod -UseBasicParsing -Uri "$api/latest").tag_name)
            } else {
                $etiquettes = @(Invoke-RestMethod -UseBasicParsing -Uri "${api}?per_page=30" | ForEach-Object { $_.tag_name })
            }
        } catch {
            # 404 sur /latest : aucune version stable (seulement des versions de test).
            $statut = 0
            try { $statut = [int]$_.Exception.Response.StatusCode } catch { $statut = 0 }
            if ($Canal -eq 'stable' -and $statut -eq 404) {
                Stop-Installation "Aucune version stable publiée pour l'instant ; pour la version de test, ajoutez `$env:TRESSE_TEST=1; devant la commande."
            }
            Stop-Installation 'GitHub ne répond pas : vérifiez la connexion, puis relancez la commande.'
        }
        $valides = @($etiquettes | Where-Object { $_ -is [string] -and (Get-Cle $_) })
        if ($valides.Count -eq 0) { Stop-Installation 'Aucune version publiée de Tresse trouvée.' }
        $meilleure = $valides[0]
        foreach ($e in $valides) { if (Test-PlusRecente $e $meilleure) { $meilleure = $e } }
        return $meilleure
    }

    # Version installée (clé de désinstallation écrite par l'installateur) ; $null si aucune.
    function Get-VersionInstallee {
        $cle = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
        if (-not (Test-Path $cle)) { return $null }
        foreach ($entree in Get-ChildItem $cle -ErrorAction SilentlyContinue) {
            $valeurs = Get-ItemProperty $entree.PSPath -ErrorAction SilentlyContinue
            if ($valeurs -and $valeurs.PSObject.Properties['DisplayName'] -and $valeurs.DisplayName -eq 'Tresse' -and
                $valeurs.PSObject.Properties['DisplayVersion'] -and (Get-Cle $valeurs.DisplayVersion)) {
                return [string]$valeurs.DisplayVersion
            }
        }
        return $null
    }

    if (-not [Environment]::Is64BitOperatingSystem) {
        Stop-Installation 'Tresse est publié pour Windows 64 bits seulement.'
    }
    $etiquette = Get-Etiquette
    $version = $etiquette.Substring(1)
    $installee = Get-VersionInstallee
    if ($installee -eq $version) {
        Write-Ok "Tresse $version est déjà installé : rien à mettre à jour."
        return
    }
    if ($installee -and (Test-PlusRecente $installee $version)) {
        Write-Ok "Tresse $installee est installé, plus récent que $version : rien à faire."
        Write-Info "Une version plus ancienne ne relirait pas sa base : celle-ci reste jusqu'à la suivante."
        return
    }
    $nature = if ($version.Contains('-')) { ' (version de test)' } else { '' }
    $remplace = if ($installee) { ", remplace $installee" } else { '' }
    Write-Info "Tresse $version$nature$remplace."
    if (Get-Process -Name 'tresse-desktop' -ErrorAction SilentlyContinue) {
        Stop-Installation 'Tresse est ouvert : quittez-le (zone de notification > Quitter Tresse), puis relancez la commande.'
    }

    $dossier = Join-Path ([IO.Path]::GetTempPath()) ("tresse-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $dossier | Out-Null
    try {
        $base = "https://github.com/$Depot/releases/download/$etiquette"
        $sommes = Join-Path $dossier 'SHA256SUMS'
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $sommes
        } catch {
            Stop-Installation "Liste des empreintes introuvable pour Tresse $version."
        }
        # Lignes "empreinte  nom" ; le nom ne garde que lettres, chiffres, point, tiret, soulignement.
        $lignes = @(Get-Content -LiteralPath $sommes | ForEach-Object {
                $m = [regex]::Match($_, '^([0-9a-fA-F]{64}) [ *]([A-Za-z0-9._-]+_x64-setup\.exe)$')
                if ($m.Success) { $m }
            })
        if ($lignes.Count -ne 1) { Stop-Installation "Tresse $version n'a pas d'installateur Windows." }
        $nom = $lignes[0].Groups[2].Value
        $attendue = $lignes[0].Groups[1].Value
        $installateur = Join-Path $dossier $nom
        Write-Info "Téléchargement de $nom..."
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$base/$nom" -OutFile $installateur
        } catch {
            Stop-Installation "Téléchargement de $nom interrompu : relancez la commande."
        }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $installateur).Hash -ne $attendue.ToUpperInvariant()) {
            Stop-Installation "Empreinte de $nom différente de SHA256SUMS : rien n'a été installé."
        }
        Write-Ok 'Empreinte SHA-256 vérifiée.'
        Write-Info 'Installation pour votre compte (sans droits administrateur)...'
        $processus = Start-Process -FilePath $installateur -ArgumentList '/S' -Wait -PassThru
        if ($processus.ExitCode -ne 0) {
            Stop-Installation "L'installateur s'est arrêté (code $($processus.ExitCode)) : relancez la commande."
        }
    } finally {
        Remove-Item -LiteralPath $dossier -Recurse -Force -ErrorAction SilentlyContinue
    }
    Write-Ok "Tresse $version est installé : menu Démarrer > Tresse."
    Write-Info 'Mettre à jour : relancez la même commande.'
} @args
