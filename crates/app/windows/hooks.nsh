; Installs the MCP bridge (self-manager-mcp.exe) beside the app. AI apps on this computer
; start it; it relays to the running app over an owner-only named pipe.
; build.beforeBundleCommand builds it in release before the installer is made.

; Evaluated here, at include time, so the path is relative to this file.
!define SM_BRIDGE "${__FILEDIR__}\..\..\..\target\release\self-manager-mcp.exe"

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
