Unicode True
RequestExecutionLevel user
ManifestDPIAware True
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!include "Sections.nsh"
!define APP "quarkfold-desktop.exe"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\QuarkFold"
!define SHELL "Software\Classes"
!define LOGO "..\..\assets\quarkfold.ico"
Name "QuarkFold"
OutFile "..\..\artifacts\QuarkFold-${VERSION}-Windows-x64-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\QuarkFold"
BrandingText "QuarkFold ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "QuarkFold"
VIAddVersionKey "FileDescription" "QuarkFold Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "QuarkFold contributors"

!define MUI_ICON "${LOGO}"
!define MUI_UNICON "${LOGO}"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_TEXT_TOP "Install QuarkFold for your account. Choose whether to add right-click actions in File Explorer. Your default apps will stay the same."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP}"
!define MUI_FINISHPAGE_RUN_TEXT "Open QuarkFold"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Keep all registry changes per-user and never change the default open verb.
!macro Verb MODE TYPE ACTION LABEL FILTER
  !define KEY "${SHELL}\${TYPE}\shell\QuarkFold.${ACTION}"
  !if "${MODE}" == "install"
    WriteRegStr HKCU "${KEY}" "" "${LABEL} with QuarkFold..."
    WriteRegStr HKCU "${KEY}" "Icon" '"$INSTDIR\${APP}",0'
    WriteRegStr HKCU "${KEY}" "MultiSelectModel" "Single"
    !if "${FILTER}" != ""
      WriteRegStr HKCU "${KEY}" "AppliesTo" 'System.FileName:~>"${FILTER}"'
    !endif
    WriteRegStr HKCU "${KEY}\command" "" '"$INSTDIR\${APP}" --${ACTION} "%1"'
  !else
    DeleteRegKey HKCU "${KEY}"
    DeleteRegKey /ifempty HKCU "${SHELL}\${TYPE}\shell"
    DeleteRegKey /ifempty HKCU "${SHELL}\${TYPE}"
  !endif
  !undef KEY
!macroend

!macro ExplorerMenus MODE
  !insertmacro Verb ${MODE} "*" create "Create archive" ""
  !insertmacro Verb ${MODE} "Directory" create "Create archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.zip" extract "Extract archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.7z" extract "Extract archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.rar" extract "Extract archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.qfold" extract "Extract archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.tar" extract "Extract archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.tgz" extract "Extract archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.txz" extract "Extract archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.tbz2" extract "Extract archive" ""
  !insertmacro Verb ${MODE} "SystemFileAssociations\.zst" extract "Extract archive" ".tar.zst"
  !insertmacro Verb ${MODE} "SystemFileAssociations\.gz" extract "Extract archive" ".tar.gz"
  !insertmacro Verb ${MODE} "SystemFileAssociations\.bz2" extract "Extract archive" ".tar.bz2"
  !insertmacro Verb ${MODE} "SystemFileAssociations\.xz" extract "Extract archive" ".tar.xz"
  !insertmacro Verb ${MODE} "SystemFileAssociations\.sz" extract "Extract archive" ".tar.sz"
  !insertmacro Verb ${MODE} "SystemFileAssociations\.br" extract "Extract archive" ".tar.br"
  !insertmacro Verb ${MODE} "SystemFileAssociations\.lz4" extract "Extract archive" ".tar.lz4"
!macroend

Section "QuarkFold desktop and command line" Program
  SectionIn RO
  SetRegView 64
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "..\..\target\release\${APP}"
  File "..\..\target\release\quarkfold.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\QuarkFold.lnk" "$INSTDIR\${APP}"
  WriteRegStr HKCU "${ARP}" "DisplayName" "QuarkFold"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ARP}" "Publisher" "QuarkFold contributors"
  WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" '"$INSTDIR\${APP}",0'
  WriteRegStr HKCU "${ARP}" "URLInfoAbout" "https://github.com/La2o/QuarkFold"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${ARP}" "NoModify" 1
  WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
SectionEnd

Section "File Explorer right-click actions" Menus
  !insertmacro ExplorerMenus install
SectionEnd

Section -Finish
  ${If} ${SectionIsSelected} ${Menus}
    WriteRegDWORD HKCU "${ARP}" "ExplorerMenus" 1
  ${Else}
    !insertmacro ExplorerMenus remove
    WriteRegDWORD HKCU "${ARP}" "ExplorerMenus" 0
  ${EndIf}
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "QuarkFold requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  ReadRegDWORD $0 HKCU "${ARP}" "ExplorerMenus"
  ${If} $0 == "0"
    !insertmacro UnselectSection ${Menus}
  ${EndIf}
FunctionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Program} "Install the app, command-line tool and Start menu shortcut for this account."
  !insertmacro MUI_DESCRIPTION_TEXT ${Menus} "Create archives from a file or folder and extract supported archives. On Windows 11 use Show more options."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetRegView 64
  SetShellVarContext current
  retry:
  ClearErrors
  Delete "$INSTDIR\${APP}"
  IfErrors locked
  Delete "$INSTDIR\quarkfold.exe"
  IfErrors locked removed
  locked:
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Close QuarkFold and any running command-line jobs, then retry." /SD IDCANCEL IDRETRY retry
  SetErrorLevel 1
  Abort
  removed:
  !insertmacro ExplorerMenus remove
  Delete "$SMPROGRAMS\QuarkFold.lnk"
  Delete "$INSTDIR\Uninstall.exe"
  DeleteRegKey HKCU "${ARP}"
  RMDir "$INSTDIR"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
