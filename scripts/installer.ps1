<#
.SYNOPSIS
  Installe Tresse depuis les sources sous Windows, pour l'utilisateur courant.

.DESCRIPTION
  Vérifie les prérequis (Rust, Node.js, outils C++ de Microsoft ; WebView2 pour -Dev), propose de les installer
  avec winget, construit l'installateur NSIS de Tresse puis l'exécute (installation par utilisateur,
  sans droits administrateur ; désinstallation dans Paramètres > Applications).
  Les paquets tout faits sont décrits dans docs/installation.md.

.PARAMETER Dev
  Prépare seulement l'environnement de développement (puis : npm run tauri dev).

.PARAMETER Verifier
  Vérifie les prérequis sans rien modifier (code de sortie 1 s'il en manque).

.PARAMETER Oui
  Accepte d'avance l'installation des prérequis manquants avec winget.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\installer.ps1
#>
[CmdletBinding()]
param(
    [switch]$Dev,
    [switch]$Verifier,
    [switch]$Oui
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

$Racine = Split-Path -Parent $PSScriptRoot
$App = Join-Path $Racine 'apps\tresse-desktop'
$Ui = Join-Path $App 'ui'
$NodeMin = [version]'22.17.0' # "engines" de apps/tresse-desktop/ui/package.json
$WebView2 = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'

function Write-Info([string]$Message) { Write-Host "[*] $Message" }
function Write-Ok([string]$Message) { Write-Host "[+] $Message" -ForegroundColor Green }
function Write-Alerte([string]$Message) { Write-Host "[!] $Message" -ForegroundColor Yellow }
function Stop-Echec([string]$Message) {
    Write-Host "[x] $Message" -ForegroundColor Red
    exit 1
}

# Ajoute à PATH ce que le registre contient (sans rien retirer de la session) : un outil installé par
# winget devient visible sans rouvrir le terminal.
function Update-SessionPath {
    $machine = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $utilisateur = [Environment]::GetEnvironmentVariable('Path', 'User')
    $env:Path = "$env:Path;$machine;$utilisateur"
    $cargo = Join-Path $env:USERPROFILE '.cargo\bin'
    if (Test-Path $cargo) { $env:Path = "$env:Path;$cargo" }
}

function Test-Commande([string]$Nom) {
    return [bool](Get-Command $Nom -ErrorAction SilentlyContinue)
}

function Get-VersionNode {
    if (-not (Test-Commande 'node')) { return $null }
    $texte = (& node -p 'process.versions.node' | Out-String).Trim()
    try { return [version]$texte } catch { return $null }
}

function Test-OutilsCpp {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) { return $false }
    $chemin = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    return [bool]$chemin
}

function Test-WebView2 {
    $cles = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$WebView2",
        "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$WebView2",
        "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$WebView2"
    )
    foreach ($cle in $cles) {
        try { $version = Get-ItemPropertyValue -Path $cle -Name pv -ErrorAction Stop } catch { continue }
        if ($version -and $version -ne '0.0.0.0') { return $true }
    }
    return $false
}

# Prérequis manquants : nom affiché et commande winget (identifiants vérifiés le 2026-11-30 dans
# github.com/microsoft/winget-pkgs ; outils C++ d'après https://v2.tauri.app/start/prerequisites/).
function Get-Manquants {
    $manquants = @()
    if (-not (Test-OutilsCpp)) {
        $manquants += [pscustomobject]@{
            Nom    = 'Outils de compilation C++ de Microsoft (Build Tools 2022)'
            Winget = @('install', '--id', 'Microsoft.VisualStudio.2022.BuildTools', '-e', '--override',
                '--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
        }
    }
    # WebView2 : l'installateur de Tresse l'installe s'il manque ; seul le mode -Dev en a besoin avant.
    if ($Dev -and -not (Test-WebView2)) {
        $manquants += [pscustomobject]@{
            Nom    = 'WebView2 (moteur des fenêtres)'
            Winget = @('install', '--id', 'Microsoft.EdgeWebView2Runtime', '-e')
        }
    }
    if (-not (Test-Commande 'cargo')) {
        $manquants += [pscustomobject]@{
            Nom    = 'Rust (rustup)'
            Winget = @('install', '--id', 'Rustlang.Rustup', '-e')
        }
    }
    $node = Get-VersionNode
    if ($null -eq $node -or $node -lt $NodeMin) {
        $manquants += [pscustomobject]@{
            Nom    = "Node.js $NodeMin ou plus (LTS)"
            Winget = @('install', '--id', 'OpenJS.NodeJS.LTS', '-e')
        }
    }
    return , $manquants
}

function Show-Etat($Manquants) {
    if ($Manquants.Count -eq 0) {
        Write-Ok 'Prérequis présents : outils C++, Rust, Node.js.'
        if (-not (Test-WebView2)) { Write-Info "WebView2 absent : l'installateur de Tresse l'installera." }
        return
    }
    foreach ($m in $Manquants) {
        Write-Alerte "Manquant : $($m.Nom)  ->  winget $($m.Winget -join ' ')"
    }
}

function Install-Manquants($Manquants) {
    if (-not (Test-Commande 'winget')) {
        Stop-Echec "winget est absent : installez les outils ci-dessus à la main (https://v2.tauri.app/start/prerequisites/)."
    }
    if (-not $Oui) {
        $reponse = Read-Host '[?] Les installer maintenant avec winget ? [o/N]'
        if ($reponse -notmatch '^(o|oui|y|yes)$') {
            Stop-Echec 'Prérequis non installés : lancez les commandes ci-dessus, puis relancez ce script.'
        }
    }
    foreach ($m in $Manquants) {
        Write-Info "Installation : $($m.Nom)"
        $arguments = $m.Winget + @('--accept-source-agreements', '--accept-package-agreements')
        & winget @arguments
        if ($LASTEXITCODE -ne 0) { Stop-Echec "winget a échoué pour : $($m.Nom) (code $LASTEXITCODE)." }
    }
    Update-SessionPath
}

function Invoke-Natif([string]$Fichier, [string[]]$Arguments, [string]$Dossier) {
    Push-Location $Dossier
    try {
        & $Fichier @Arguments
        if ($LASTEXITCODE -ne 0) { Stop-Echec "$Fichier $($Arguments -join ' ') a échoué (code $LASTEXITCODE)." }
    } finally {
        Pop-Location
    }
}

Update-SessionPath
$manquants = Get-Manquants
Show-Etat $manquants
if ($Verifier) {
    if ($manquants.Count -gt 0) { exit 1 }
    Write-Ok 'Tout est prêt.'
    exit 0
}
if ($manquants.Count -gt 0) {
    Install-Manquants $manquants
    $manquants = Get-Manquants
    if ($manquants.Count -gt 0) {
        Show-Etat $manquants
        Stop-Echec 'Il manque encore des prérequis : rouvrez un terminal (PATH) puis relancez ce script.'
    }
}

Write-Info "Rust du projet (rust-toolchain.toml)..."
Invoke-Natif 'cargo' @('--version') $Racine
Write-Info "Dépendances de l'interface (package-lock.json, sans scripts d'installation)..."
Invoke-Natif 'npm.cmd' @('ci', '--ignore-scripts', '--no-audit', '--no-fund') $Ui
if ($Dev) {
    Write-Ok "Environnement prêt. Lancer l'application en développement :"
    Write-Info '  cd apps\tresse-desktop\ui ; npm run tauri dev'
    exit 0
}

Write-Info 'Construction de l''installateur (mode release, quelques minutes la première fois)...'
# La CLI Tauri cherche tauri.conf.json sous le dossier courant : on la lance depuis apps\tresse-desktop.
Invoke-Natif (Join-Path $Ui 'node_modules\.bin\tauri.cmd') @('build', '--ci', '--bundles', 'nsis') $App
$cible = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Racine 'target' }
$installateur = Get-ChildItem -Path (Join-Path $cible 'release\bundle\nsis') -Filter '*-setup.exe' |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($null -eq $installateur) { Stop-Echec "Installateur introuvable dans $cible\release\bundle\nsis." }

Write-Info "Installation de $($installateur.Name) (pour l'utilisateur courant, sans droits administrateur)..."
$processus = Start-Process -FilePath $installateur.FullName -ArgumentList '/S' -Wait -PassThru
if ($processus.ExitCode -ne 0) { Stop-Echec "L'installateur a échoué (code $($processus.ExitCode))." }
Write-Ok 'Tresse est installé : menu Démarrer > Tresse.'
Write-Info 'Pour le retirer : Paramètres > Applications > Tresse > Désinstaller.'
