; Windows 11 requires package identity for the modern Explorer menu.
; Keep Setup per-user. Only registration of the embedded unsigned MSIX
; requests elevation. Never load a script from the user's writable directory.
!define MENU_PS "$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe"
!define PREVIEW_QUERY "Get-AppxPackage -Name La2o.QuarkFold.ExplorerPreview | Where-Object PackageFamilyName -eq 'La2o.QuarkFold.ExplorerPreview_s5jzf6qwcf2dg'"
!ifdef SIGNED_MENU_FAMILY
!define MENU_QUERY "Get-AppxPackage -Name La2o.QuarkFold.Explorer | Where-Object PackageFamilyName -eq '${SIGNED_MENU_FAMILY}'"
!define MENU_SIGNED " -and $$p.SignatureKind -in 'Developer','Enterprise','Store'"
!else
!define MENU_QUERY "${PREVIEW_QUERY}"
!define MENU_SIGNED ""
!endif
!define MENU_MSIX "Explorer-${MENU_HASH}.msix"
!define MENU_ARGS "-NoProfile -NonInteractive -WindowStyle Hidden -Command"
!define MENU_OPEN "$$p=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'QuarkFold\Updates\${MENU_MSIX}'; $$f=[IO.File]::OpenRead($$p);"
!define MENU_VERIFY "if ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($$f)).Replace('-','') -ne '${MENU_HASH}') { exit 2 };"
!define MENU_IDLE "if ($$old -and (Get-Process quarkfold-desktop -ErrorAction SilentlyContinue | Where-Object Path -eq (Join-Path $$old.InstallLocation 'quarkfold-desktop.exe'))) { exit 3 };"
Var ModernMenu

Function DetectModernMenu
  StrCpy $ModernMenu 0
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "InstallationType"
  ReadRegStr $1 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentBuildNumber"
  ${If} $0 == "Client"
  ${AndIf} $1 >= 22000
    StrCpy $ModernMenu 1
  ${EndIf}
FunctionEnd

Function CheckModernMenu
  ; Compare identity, status and version for the actual installing user.
  StrCpy $0 1
  ClearErrors
  ExecWait `"${MENU_PS}" ${MENU_ARGS} "$$ErrorActionPreference='Stop'; $$p=${MENU_QUERY}; if ($$p.Status -eq 'Ok' -and $$p.Version -eq '${VERSION}.0'${MENU_SIGNED}) { exit 0 }; exit 1"` $0
  IfErrors 0 +2
    StrCpy $0 1
FunctionEnd

Function InstallModernMenu
  StrCmp $ModernMenu 1 0 done
  retry:
  Call CheckModernMenu
  StrCmp $0 0 registered
  SetOverwrite on
  SetOutPath "$LOCALAPPDATA\QuarkFold\Updates"
  File /oname=${MENU_MSIX} "..\..\artifacts\explorer\QuarkFold-Explorer-x64.msix"
  SetOutPath "$WINDIR"
  ; Use fixed paths and a build-time hash. Lock the package against writes
  ; and deletes until deployment finishes. Do not terminate an archive job
  ; when the older Explorer surrogate needs to be released.
  ClearErrors
!ifdef SIGNED_MENU_FAMILY
  ; The signed MSIX uses normal per-user deployment. Never retry unsigned.
  ExecWait `"${MENU_PS}" ${MENU_ARGS} "$$ErrorActionPreference='Stop'; ${MENU_OPEN} try { ${MENU_VERIFY} $$old=${MENU_QUERY}; ${MENU_IDLE} Add-AppxPackage -Path $$p -ForceTargetApplicationShutdown } finally { $$f.Dispose() }"` $0
  IfErrors failed
  StrCmp $0 0 +2
    Goto failed
!else
  ; The 64-bit elevation broker cannot resolve the 32-bit Sysnative alias.
  ; Give it the real Windows PowerShell path. Keep Sysnative for ExecWait.
  ExecShellWait "runas" "$WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" `${MENU_ARGS} "$$ErrorActionPreference='Stop'; ${MENU_OPEN} try { ${MENU_VERIFY} $$old=${MENU_QUERY}; ${MENU_IDLE} Add-AppxPackage -Path $$p -AllowUnsigned -ForceTargetApplicationShutdown } finally { $$f.Dispose() }"` SW_HIDE
  IfErrors failed
!endif
  ; ExecShellWait does not report the child exit code. Require registration.
  Call CheckModernMenu
  StrCmp $0 0 installed failed
  installed:
  Delete "$LOCALAPPDATA\QuarkFold\Updates\${MENU_MSIX}"
  registered:
!ifdef SIGNED_MENU_FAMILY
  ; Only retire the exact per-user preview once the signed family is ready.
  ; A retry can finish migration if a running preview prevented removal.
  ClearErrors
  ExecWait `"${MENU_PS}" ${MENU_ARGS} "$$ErrorActionPreference='Stop'; $$old=${PREVIEW_QUERY}; if ($$old) { ${MENU_IDLE} if ([version]$$old.Version -gt [version]'${VERSION}.0') { exit 4 }; Remove-AppxPackage -Package $$old.PackageFullName; if (${PREVIEW_QUERY}) { exit 1 } }; exit 0"` $0
  IfErrors failed
  StrCmp $0 0 done failed
!else
  Goto done
!endif
  failed:
  Delete "$LOCALAPPDATA\QuarkFold\Updates\${MENU_MSIX}"
!ifdef SIGNED_MENU_FAMILY
  MessageBox MB_RETRYCANCEL|MB_ICONSTOP "Windows could not finish installing the signed QuarkFold menu or removing the older preview. Close QuarkFold windows and check your app installation policy before retrying. Setup has not replaced the app." /SD IDCANCEL IDRETRY retry
!else
  MessageBox MB_RETRYCANCEL|MB_ICONSTOP "Windows could not install the required QuarkFold right-click menu. Close QuarkFold windows, then retry and approve the administrator prompt for this account. Setup has not replaced the app." /SD IDCANCEL IDRETRY retry
!endif
  StrCmp $Updating 1 0 +2
    Exec '"$INSTDIR\${APP}"'
  SetErrorLevel 1
  Abort
  done:
FunctionEnd

Function un.RemoveModernMenu
  ReadRegDWORD $0 HKCU "${ARP}" "ModernMenu"
  StrCmp $0 1 0 done
  retry:
  ClearErrors
  ExecWait `"${MENU_PS}" ${MENU_ARGS} "$$ErrorActionPreference='Stop'; $$p=${MENU_QUERY}; if ($$p -and $$p.Version -eq '${VERSION}.0') { Remove-AppxPackage -Package $$p.PackageFullName; if (${MENU_QUERY}) { exit 1 } }; exit 0"` $0
  IfErrors failed
  StrCmp $0 0 done
  failed:
  MessageBox MB_RETRYCANCEL|MB_ICONSTOP "Windows could not remove the QuarkFold right-click menu. Close QuarkFold and retry." /SD IDCANCEL IDRETRY retry
  SetErrorLevel 1
  Abort
  done:
FunctionEnd
