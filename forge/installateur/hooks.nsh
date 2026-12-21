; Crochets de l'installateur NSIS de POP Forge (bundle.windows.nsis.installerHooks dans tauri.conf.json).

; #1349 : le jeton de reprise de la session (forge/src/session.rs) est rangé dans %LOCALAPPDATA%\POP Forge, qui est
; aussi le dossier d'installation ; le désinstalleur ne retire que les fichiers qu'il a posés, donc Forge réinstallé
; se rouvrait sur l'ancien compte. Le cookie de session de la WebView (%LOCALAPPDATA%\app.pop.forge\EBWebView) suffit
; lui aussi à rouvrir la session, et Forge réécrit alors un jeton (vérifié le 21/12/2026) : les deux partent.
; Une désinstallation par l'utilisateur efface le jeton et le profil WebView ; une mise à jour (option
; /UPDATE, $UpdateMode = 1, comme pour les données de l'application dans le modèle de Tauri) le garde, pour ne pas
; redemander la connexion à chaque version. Les créations (blender, creations, terrain) restent, comme les données.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    Delete "$LOCALAPPDATA\POP Forge\session.jeton"
    Delete "$INSTDIR\session.jeton"
    RmDir /r "$LOCALAPPDATA\app.pop.forge\EBWebView"
  ${EndIf}
!macroend
