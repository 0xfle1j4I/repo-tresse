; Hôte de messagerie native (T4.4) : installé à côté de l'application ; ses déclarations auprès
; des navigateurs (clés HKCU, manifeste) sont écrites par l'application à chaque démarrage et
; retirées ici à la désinstallation. Le binaire vient de `cargo build --release -p tresse-host`
; (beforeBuildCommand), dans le même dossier que le programme principal.

!macro NSIS_HOOK_POSTINSTALL
  File "/oname=$INSTDIR\tresse-host.exe" "${MAINBINARYSRCPATH}\..\tresse-host.exe"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\tresse-host.exe"
  DeleteRegKey HKCU "Software\Google\Chrome\NativeMessagingHosts\app.tresse.hote"
  DeleteRegKey HKCU "Software\Microsoft\Edge\NativeMessagingHosts\app.tresse.hote"
  DeleteRegKey HKCU "Software\Chromium\NativeMessagingHosts\app.tresse.hote"
  ; Firefox et LibreWolf lisent la clé de Mozilla (oubliée en 0.1.0, recette Windows 10).
  DeleteRegKey HKCU "Software\Mozilla\NativeMessagingHosts\app.tresse.hote"
  Delete "$APPDATA\app.tresse.desktop\app.tresse.hote.json"
  Delete "$APPDATA\app.tresse.desktop\app.tresse.hote.firefox.json"
  ; Le modèle de Tauri retire le dossier avant ce crochet, quand l'hôte y est encore : dossier
  ; vide laissé en 0.1.0. RMDir sans /r ne supprime qu'un dossier vide.
  RMDir "$INSTDIR"
!macroend
