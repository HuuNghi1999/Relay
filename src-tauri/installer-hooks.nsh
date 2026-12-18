; Removing Relay also removes the "open when Windows starts" entry it may have
; written. An update runs the uninstaller too, and must keep the choice.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Relay"
  ${EndIf}
!macroend
