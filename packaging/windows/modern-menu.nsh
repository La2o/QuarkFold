; Windows 11 requires package identity for the modern Explorer menu.
; Keep Setup per-user. Only registration of the embedded unsigned MSIX
; requests elevation. Never load a script from the user's writable directory.
!define MENU_PS "$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe"
!define MENU_FAMILY "La2o.QuarkFold.ExplorerPreview_s5jzf6qwcf2dg"
!define MENU_MSIX "Explorer-${MENU_HASH}.msix"
!define MENU_QUERY "Get-AppxPackage -Name La2o.QuarkFold.ExplorerPreview | Where-Object PackageFamilyName -eq '${MENU_FAMILY}'"
!define MENU_ARGS "-NoProfile -NonInteractive -WindowStyle Hidden -Command"
!define MENU_OPEN "$$p=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'QuarkFold\Updates\${MENU_MSIX}'; $$f=[IO.File]::OpenRead($$p);"
!define MENU_VERIFY "if ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($$f)).Replace('-','') -ne '${MENU_HASH}') { exit 2 };"
!define MENU_IDLE "$$old=${MENU_QUERY}; if ($$old -and (Get-Process quarkfold-desktop -ErrorAction SilentlyContinue | Where-Object Path -eq (Join-Path $$old.InstallLocation 'quarkfold-desktop.exe'))) { exit 3 };"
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
  ExecWait `"${MENU_PS}" ${MENU_ARGS} "$$ErrorActionPreference='Stop'; $$p=${MENU_QUERY}; if ($$p.Status -eq 'Ok' -and $$p.Version -eq '${VERSION}.0') { exit 0 }; exit 1"` $0
  IfErrors 0 +2
    StrCpy $0 1
FunctionEnd

Function InstallModernMenu
  StrCmp $ModernMenu 1 0 done
  retry:
  Call CheckModernMenu
  StrCmp $0 0 done
  SetOverwrite on
  SetOutPath "$LOCALAPPDATA\QuarkFold\Updates"
  File /oname=${MENU_MSIX} "..\..\artifacts\explorer\QuarkFold-Explorer-x64.msix"
  SetOutPath "$WINDIR"
  ; Use fixed paths and a build-time hash. Lock the package against writes
  ; and deletes until deployment finishes. Do not terminate an archive job
  ; when the older Explorer surrogate needs to be released.
  ClearErrors
  ; The 64-bit elevation broker cannot resolve the 32-bit Sysnative alias.
  ; Give it the real Windows PowerShell path. Keep Sysnative for ExecWait.
  ExecShellWait "runas" "$WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" `${MENU_ARGS} "$$ErrorActionPreference='Stop'; ${MENU_OPEN} try { ${MENU_VERIFY} ${MENU_IDLE} Add-AppxPackage -Path $$p -AllowUnsigned -ForceTargetApplicationShutdown } finally { $$f.Dispose() }"` SW_HIDE
  IfErrors failed
  ; ExecShellWait does not report the child exit code. Require registration.
  Call CheckModernMenu
  StrCmp $0 0 installed
  failed:
  Delete "$LOCALAPPDATA\QuarkFold\Updates\${MENU_MSIX}"
  MessageBox MB_RETRYCANCEL|MB_ICONSTOP "Windows could not install the required QuarkFold right-click menu. Close QuarkFold windows, then retry and approve the administrator prompt for this account. Setup has not replaced the app." /SD IDCANCEL IDRETRY retry
  StrCmp $Updating 1 0 +2
    Exec '"$INSTDIR\${APP}"'
  SetErrorLevel 1
  Abort
  installed:
  Delete "$LOCALAPPDATA\QuarkFold\Updates\${MENU_MSIX}"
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
