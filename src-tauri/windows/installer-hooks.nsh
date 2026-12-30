!macro NSIS_HOOK_POSTINSTALL
  ; Create or update the Desktop shortcut automatically during interactive installs.
  ; (Tauri's template already calls CreateOrUpdateDesktopShortcut for silent/passive installs.)
  ${If} $PassiveMode <> 1
  ${AndIfNot} ${Silent}
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}

  ; Start Dusk automatically right after installation completes.
  ; Silent installs (/S) still respect Tauri's standard /R flag to avoid surprising unattended runs.
  ${IfNot} ${Silent}
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREFINISHPAGE
  ; Desktop shortcut creation and launching are handled automatically in NSIS_HOOK_POSTINSTALL,
  ; so remove the redundant checkboxes from the Finish page.
  !undef MUI_FINISHPAGE_SHOWREADME
  !undef MUI_FINISHPAGE_SHOWREADME_TEXT
  !undef MUI_FINISHPAGE_SHOWREADME_FUNCTION
  !undef MUI_FINISHPAGE_RUN
  !undef MUI_FINISHPAGE_RUN_FUNCTION
!macroend
