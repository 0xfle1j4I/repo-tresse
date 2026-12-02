# Remise à zéro de la VM avant une prise (session de l'utilisateur). VM dédiée seulement : efface
# les données de Tresse et remplace le profil Chrome par le modèle (voir storyboard.md).
$ErrorActionPreference = 'Stop'
$base = 'C:\tresse-tournage'
$modele = "$base\chrome-modele"
$installateur = "$base\Tresse_0.1.0_x64-setup.exe"
foreach ($requis in $modele, $installateur, "$base\ffmpeg\ffmpeg.exe") {
  if (-not (Test-Path $requis)) { throw "[x] VM non préparée pour le tournage : $requis manque." }
}

Write-Output '[*] Arrêt des programmes'
foreach ($nom in 'chrome', 'tresse-desktop', 'Tresse_0.1.0_x64-setup', 'IDMan', 'firefox', 'ffmpeg') {
  Get-Process $nom -ErrorAction SilentlyContinue | Stop-Process -Force
}
Start-Sleep 2

Write-Output '[*] Désinstallation de Tresse et de ses données'
$desinstalleur = "$env:LOCALAPPDATA\Tresse\uninstall.exe"
if (Test-Path $desinstalleur) { Start-Process $desinstalleur -ArgumentList '/S' -Wait; Start-Sleep 4 }
foreach ($dossier in "$env:LOCALAPPDATA\Tresse", "$env:LOCALAPPDATA\app.tresse.desktop",
    "$env:APPDATA\app.tresse.desktop", "$env:USERPROFILE\Downloads\Tresse") {
  if (Test-Path $dossier) { Remove-Item $dossier -Recurse -Force }
}

Write-Output '[*] Profil Chrome neuf (modèle)'
$profil = "$env:LOCALAPPDATA\Google\Chrome\User Data"
if (Test-Path $profil) { Remove-Item $profil -Recurse -Force }
Copy-Item $modele $profil -Recurse

Write-Output '[*] Installateur dans Téléchargements, marqué comme venu d''Internet (SmartScreen)'
$copie = "$env:USERPROFILE\Downloads\Tresse_0.1.0_x64-setup.exe"
Copy-Item $installateur $copie -Force
(Get-Item $copie).LastWriteTime = Get-Date
Set-Content -Path $copie -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3`r`nHostUrl=https://github.com/"

Write-Output '[*] Bureau : fenêtres réduites'
(New-Object -ComObject Shell.Application).MinimizeAll()
Get-Process explorer -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -ne '' |
  ForEach-Object { $_.CloseMainWindow() | Out-Null }
Remove-Item "$base\prise" -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$base\prise" | Out-Null
Write-Output '[+] Prêt pour tournage.ps1'
