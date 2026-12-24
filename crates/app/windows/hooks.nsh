; Installs the MCP bridge (self-manager-mcp.exe) beside the app. AI apps on this computer
; start it; it relays to the running app over an owner-only named pipe.
; build.beforeBundleCommand builds it in release before the installer is made.

; Evaluated here, at include time, so the path is relative to this file.
!define SM_BRIDGE "${__FILEDIR__}\..\..\..\target\release\self-manager-mcp.exe"

; When another version is installed, Tauri's page offers "Uninstall before installing" first, and
; that uninstaller can delete the user's data. Update mode makes the installer always install over
; the old version, whatever is picked there. Not for the same version: there "Uninstall" is a real choice.
; This hook is only the place in the script where the variables below exist already.
!macro NSIS_HOOK_PREFINISHPAGE
  !define MUI_CUSTOMFUNCTION_GUIINIT KeepDataOnUpgrade
  Function KeepDataOnUpgrade
    Push $0
    ReadRegStr $0 SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $0 != ""
      nsis_tauri_utils::SemverCompare "${VERSION}" $0
      Pop $0
      ${If} $0 <> 0
        StrCpy $UpdateMode 1
        StrCpy $ReinstallPageCheck 2 ; shows "Do not uninstall" as picked
      ${EndIf}
    ${EndIf}
    Pop $0
  FunctionEnd
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; An AI app may be running the old bridge; a locked file would stop the update.
  nsExec::Exec 'taskkill /F /IM self-manager-mcp.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  SetOutPath "$INSTDIR"
  File "${SM_BRIDGE}"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM self-manager-mcp.exe'
  Pop $0
  Delete "$INSTDIR\self-manager-mcp.exe"
!macroend
