Unicode True
RequestExecutionLevel user
ManifestDPIAware True
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!include "Sections.nsh"
!include "FileFunc.nsh"
!include "WordFunc.nsh"
Var Updating
!define APP "quarkfold-desktop.exe"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\QuarkFold"
!define SHELL "Software\Classes"
!include "associations.nsh"
!include "modern-menu.nsh"
!ifdef SIGNED_MENU_FAMILY
; NSIS creates the uninstaller before embedding it. Abort if the signer fails.
!uninstfinalize '"${SIGNING_HOST}" -NoProfile -NonInteractive -File "sign-uninstaller.ps1" -Thumbprint "${SIGNING_THUMBPRINT}" -FilePath "%1"' = 0
!endif
!define LOGO "..\..\assets\quarkfold.ico"
Name "QuarkFold"
OutFile "..\..\artifacts\QuarkFold-${VERSION}-Windows-x64-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\QuarkFold"
BrandingText "QuarkFold ${VERSION} - Created by La2o"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "QuarkFold"
VIAddVersionKey "FileDescription" "QuarkFold Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "QuarkFold contributors"

!define MUI_ICON "${LOGO}"
!define MUI_UNICON "${LOGO}"
!define MUI_ABORTWARNING
!ifdef SIGNED_MENU_FAMILY
!define MUI_COMPONENTSPAGE_TEXT_TOP "Install QuarkFold for your account. Windows 11 includes the signed right-click menu and replaces the older menu preview. The classic menu is separate. Your default apps stay the same."
!else
!define MUI_COMPONENTSPAGE_TEXT_TOP "Install QuarkFold for your account. Windows 11 includes the right-click menu and requires administrator approval for it. The classic menu is separate. Your default apps stay the same."
!endif
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP}"
!define MUI_FINISHPAGE_RUN_TEXT "Open QuarkFold"
!define MUI_FINISHPAGE_TEXT "QuarkFold is installed for your account.$\r$\n$\r$\nQuarkFold and the .qfold archive format were created by La2o."
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; One Explorer selection becomes one operation. Remove only our old verbs.
!define COMMAND_ID "{E95527F5-874E-424F-8206-DA86763E6888}"
!define COM_KEY "Software\Classes\CLSID\${COMMAND_ID}"
!define MENU_KEY "Software\Classes\AllFilesystemObjects\shell\QuarkFold.archive"
!define DLL "QuarkFoldExplorer-${VERSION}.dll"
!macro RemoveLegacyMenus
  DeleteRegKey HKCU "Software\Classes\*\shell\QuarkFold.create"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\QuarkFold.create"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.zip\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.7z\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.rar\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.qfold\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.tar\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.tgz\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.txz\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.tbz2\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.zst\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.gz\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.bz2\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.xz\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.sz\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.br\shell\QuarkFold.extract"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.lz4\shell\QuarkFold.extract"
!macroend

!macro RetireClassicLibraries
  Delete "$INSTDIR\QuarkFoldExplorer-0.5.0.dll"
  Delete "$INSTDIR\QuarkFoldExplorer-0.6.0.dll"
  Delete "$INSTDIR\QuarkFoldExplorer-0.7.0.dll"
  Delete "$INSTDIR\QuarkFoldExplorer-0.8.0.dll"
  Delete "$INSTDIR\QuarkFoldExplorer-0.9.0.dll"
  Delete "$INSTDIR\QuarkFoldExplorer-0.10.0.dll"
  Delete "$INSTDIR\QuarkFoldExplorer-0.11.0.dll"
!macroend

!macro RemoveMenu
  !insertmacro RemoveLegacyMenus
  DeleteRegKey HKCU "${MENU_KEY}"
  DeleteRegKey HKCU "${COM_KEY}"
  Delete "$INSTDIR\${DLL}"
!macroend

Section "QuarkFold desktop and command line" Program
  SectionIn RO
  SetRegView 64
  SetShellVarContext current
  Call InstallModernMenu
  SetOutPath "$INSTDIR"
  SetOverwrite on
  ; Only retire known DLLs from prior releases. Explorer may
  ; retain its handle until logout, so retry on uninstall as well.
  !insertmacro RetireClassicLibraries
  File "..\..\target\release\${APP}"
  File "..\..\target\release\quarkfold.exe"
  File "..\..\LICENSE.md"
  File "..\..\AUTHORS.md"
  File "..\..\COMMERCIAL.md"
  File "..\..\CLA.md"
  File "..\..\CAB-NOTICES.txt"
  File "..\..\RELINK.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  !insertmacro RegisterArchiveViewer
  CreateShortcut "$SMPROGRAMS\QuarkFold.lnk" "$INSTDIR\${APP}"
  WriteRegStr HKCU "${ARP}" "DisplayName" "QuarkFold"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ARP}" "Publisher" "QuarkFold contributors"
  WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" '"$INSTDIR\${APP}",0'
  WriteRegStr HKCU "${ARP}" "URLInfoAbout" "https://github.com/La2o/QuarkFold"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${ARP}" "ModernMenu" $ModernMenu
  WriteRegDWORD HKCU "${ARP}" "NoModify" 1
  WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
SectionEnd

Section "Classic right-click menu (Show more options)" Menus
  !insertmacro RemoveLegacyMenus
  SetOutPath "$INSTDIR"
  SetOverwrite ifdiff
  File /oname=${DLL} "..\..\artifacts\explorer\QuarkFoldExplorer.dll"
  SetOverwrite on
  WriteRegStr HKCU "${COM_KEY}\InprocServer32" "" "$INSTDIR\${DLL}"
  WriteRegStr HKCU "${COM_KEY}\InprocServer32" "ThreadingModel" "Apartment"
  WriteRegStr HKCU "${MENU_KEY}" "" "QuarkFold"
  WriteRegStr HKCU "${MENU_KEY}" "Icon" '"$INSTDIR\${APP}",0'
  WriteRegStr HKCU "${MENU_KEY}" "MultiSelectModel" "Player"
  WriteRegStr HKCU "${MENU_KEY}" "ExplorerCommandHandler" "${COMMAND_ID}"
SectionEnd

Section -Finish
  ${If} ${SectionIsSelected} ${Menus}
    WriteRegDWORD HKCU "${ARP}" "ExplorerMenus" 1
  ${Else}
    !insertmacro RemoveMenu
    WriteRegDWORD HKCU "${ARP}" "ExplorerMenus" 0
  ${EndIf}
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  StrCmp $Updating 1 0 +2
    Exec '"$INSTDIR\${APP}"'
SectionEnd

; Probe the existing binaries without truncating them. Another window
; or a command-line job must not leave a partially updated installation.
!macro CheckWritable filename failure
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\${filename}", i 0x40000000, i 1, p 0, i 3, i 0x80, p 0) p.r2'
  StrCmp $2 -1 ${failure}
  System::Call 'kernel32::CloseHandle(p r2)'
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "QuarkFold requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  IfSilent 0 regular
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/QFUPDATE=" $1
  IfErrors regular
  IntOp $1 $1 + 0
  IntCmp $1 0 update_failed update_failed
  ReadRegStr $0 HKCU "${ARP}" "DisplayVersion"
  StrCmp $0 "" update_failed
  ${VersionCompare} "$0" "${VERSION}" $4
  StrCmp $4 2 0 update_failed
  ; The requesting app can already have exited by the time setup starts.
  System::Call 'kernel32::OpenProcess(i 0x00100000, i 0, i r1) p.r2'
  StrCmp $2 0 check_files
  System::Call 'kernel32::WaitForSingleObject(p r2, i 30000) i.r3'
  System::Call 'kernel32::CloseHandle(p r2)'
  StrCmp $3 0 check_files update_failed
  check_files:
  !insertmacro CheckWritable "${APP}" update_failed
  !insertmacro CheckWritable "quarkfold.exe" update_failed
  StrCpy $Updating 1
  Goto regular

  update_failed:
  SetErrorLevel 1
  Abort

  regular:
  Call DetectModernMenu
  ${If} $ModernMenu == 1
    SectionSetText ${Program} "QuarkFold with Windows 11 right-click menu"
  ${EndIf}
  ReadRegDWORD $0 HKCU "${ARP}" "ExplorerMenus"
  ${If} $0 == "0"
    !insertmacro UnselectSection ${Menus}
  ${EndIf}
FunctionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Program} "Install the app, command-line tool and Start menu shortcut for this account."
  !insertmacro MUI_DESCRIPTION_TEXT ${Menus} "Create a single archive from multiple files and folders or extract a supported archive. Use Shift + right-click for the classic menu."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetRegView 64
  SetShellVarContext current
  retry:
  ; Do not unregister the menu while the desktop or CLI is still in use.
  ${If} ${FileExists} "$INSTDIR\${APP}"
    !insertmacro CheckWritable "${APP}" locked
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\quarkfold.exe"
    !insertmacro CheckWritable "quarkfold.exe" locked
  ${EndIf}
  Call un.RemoveModernMenu
  ClearErrors
  Delete "$INSTDIR\${APP}"
  IfErrors locked
  Delete "$INSTDIR\quarkfold.exe"
  Delete "$INSTDIR\LICENSE.md"
  Delete "$INSTDIR\AUTHORS.md"
  Delete "$INSTDIR\COMMERCIAL.md"
  Delete "$INSTDIR\CLA.md"
  Delete "$INSTDIR\CAB-NOTICES.txt"
  Delete "$INSTDIR\RELINK.md"
  IfErrors locked removed
  locked:
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Close QuarkFold and any running command-line jobs, then retry." /SD IDCANCEL IDRETRY retry
  SetErrorLevel 1
  Abort
  removed:
  !insertmacro UnregisterArchiveViewer
  !insertmacro RetireClassicLibraries
  !insertmacro RemoveMenu
  Delete "$SMPROGRAMS\QuarkFold.lnk"
  Delete "$INSTDIR\Uninstall.exe"
  DeleteRegKey HKCU "${ARP}"
  RMDir "$INSTDIR"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
