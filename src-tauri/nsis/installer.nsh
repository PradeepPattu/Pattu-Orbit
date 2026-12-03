; Pattu-Orbit NSIS Installer Hooks
; Created by Pattu

!macro NSIS_HOOK_POSTINSTALL
  ; Register application metadata in Windows Uninstall key cleanly
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "Publisher" "Pattu"
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "Comments" "Pattu orbit: Everything floating, everything yours. Created by Pattu."
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTKEY}" "HelpLink" "https://github.com/PradeepPattu/pattu-orbit"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Preserve %LOCALAPPDATA%\Pattu-Orbit-Data user data during upgrades and normal uninstallation.
  ; Only prompt to remove local workspace database & managed storage when doing a manual full uninstall (not silent upgrade).
  IfSilent +5
  IfFileExists "$LOCALAPPDATA\Pattu-Orbit-Data\*.*" 0 +4
    MessageBox MB_YESNO|MB_ICONQUESTION "Keep your Pattu-Orbit workspaces, settings, and managed files at $LOCALAPPDATA\Pattu-Orbit-Data?$\r$\n$\r$\nChoose YES to preserve your data (recommended), or NO to permanently delete local Pattu-Orbit data." IDYES +2
    RMDir /r "$LOCALAPPDATA\Pattu-Orbit-Data"
!macroend
