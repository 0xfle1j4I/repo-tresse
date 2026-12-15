@echo off
rem Remise a zero de la VM avant une prise, dans la session de l'utilisateur (tache planifiee
rem "Interactive", voir vm.session). VM dediee seulement : desinstalle Tresse et efface ses donnees,
rem outils video compris (la video montre leur installation au premier usage).
rem L'extension se retire a la main dans edge://extensions (Supprimer), mode developpeur coupe.
taskkill /f /im tresse-desktop.exe >nul 2>&1
taskkill /f /im tresse-host.exe >nul 2>&1
taskkill /f /im yt-dlp.exe >nul 2>&1
taskkill /f /im ffmpeg.exe >nul 2>&1
if exist "%LOCALAPPDATA%\Tresse\uninstall.exe" "%LOCALAPPDATA%\Tresse\uninstall.exe" /S
timeout /t 10 /nobreak >nul
for %%d in ("%LOCALAPPDATA%\Tresse" "%LOCALAPPDATA%\app.tresse.desktop" "%APPDATA%\app.tresse.desktop" "%USERPROFILE%\Downloads\Tresse") do if exist %%d rmdir /s /q %%d
if exist C:\tresse-tournage\prise rmdir /s /q C:\tresse-tournage\prise
mkdir C:\tresse-tournage\prise
if exist "%LOCALAPPDATA%\Tresse" (echo reste > C:\tresse-tournage\prise\preparation.txt) else (echo pret > C:\tresse-tournage\prise\preparation.txt)
