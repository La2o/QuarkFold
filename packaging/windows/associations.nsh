; Per-user archive handlers. Never write an extension's default value or UserChoice.
!define QF_PROGID "QuarkFold.Archive"
!define QF_CAPS "Software\QuarkFold\Capabilities"

!macro ArchiveTypes action
  !insertmacro ${action} .qfold QFold
  !insertmacro ${action} .zip Zip
  !insertmacro ${action} .7z SevenZip
  !insertmacro ${action} .rar Rar
  !insertmacro ${action} .cab Cab
  !insertmacro ${action} .tar Tar
  !insertmacro ${action} .tgz Tar
  !insertmacro ${action} .tbz Tar
  !insertmacro ${action} .tbz2 Tar
  !insertmacro ${action} .txz Tar
  !insertmacro ${action} .tzst Tar
  !insertmacro ${action} .tlz Tar
  !insertmacro ${action} .tlz4 Tar
  !insertmacro ${action} .q6lab QFold
  !insertmacro ${action} .cbz Comic
  !insertmacro ${action} .cbr Comic
  !insertmacro ${action} .cb7 Comic
  !insertmacro ${action} .cbt Comic
  !insertmacro ${action} .epub Package
  !insertmacro ${action} .jar Package
  !insertmacro ${action} .war Package
  !insertmacro ${action} .ear Package
  !insertmacro ${action} .apk Package
  !insertmacro ${action} .aab Package
  !insertmacro ${action} .whl Package
  !insertmacro ${action} .nupkg Package
  !insertmacro ${action} .vsix Package
  !insertmacro ${action} .xpi Package
  !insertmacro ${action} .kmz Package
!macroend

; Explorer uses the last suffix for compound names like .tar.gz. Offer the
; viewer for these, but don't claim standalone compression streams in Settings.
!macro TarSuffixes action
  !insertmacro ${action} .gz Tar
  !insertmacro ${action} .bz2 Tar
  !insertmacro ${action} .xz Tar
  !insertmacro ${action} .zst Tar
  !insertmacro ${action} .zstd Tar
  !insertmacro ${action} .lz4 Tar
  !insertmacro ${action} .lzma Tar
  !insertmacro ${action} .lz Tar
  !insertmacro ${action} .sz Tar
  !insertmacro ${action} .br Tar
!macroend

; Each group has its own name and icon. The numbers are the icon IDs in crates/app/quarkfold.rc.
!macro ArchiveGroups action
  !insertmacro ${action} QFold "QuarkFold archive" 101
  !insertmacro ${action} Zip "ZIP archive" 102
  !insertmacro ${action} SevenZip "7Z archive" 103
  !insertmacro ${action} Rar "RAR archive" 104
  !insertmacro ${action} Cab "CAB archive" 105
  !insertmacro ${action} Tar "TAR archive" 106
  !insertmacro ${action} Package "Package" 107
  !insertmacro ${action} Comic "Comic book archive" 108
!macroend

!macro OfferArchive ext group
  WriteRegStr HKCU "${SHELL}\${ext}\OpenWithProgids" "QuarkFold.${group}" ""
  ; Up to 0.15.1 all types shared one entry. Leaving it would list QuarkFold twice.
  DeleteRegValue HKCU "${SHELL}\${ext}\OpenWithProgids" "${QF_PROGID}"
!macroend

!macro AdvertiseArchive ext group
  !insertmacro OfferArchive ${ext} ${group}
  WriteRegStr HKCU "${QF_CAPS}\FileAssociations" "${ext}" "QuarkFold.${group}"
!macroend

!macro WithdrawArchive ext group
  DeleteRegValue HKCU "${SHELL}\${ext}\OpenWithProgids" "QuarkFold.${group}"
  DeleteRegValue HKCU "${SHELL}\${ext}\OpenWithProgids" "${QF_PROGID}"
  DeleteRegKey /ifempty HKCU "${SHELL}\${ext}\OpenWithProgids"
  DeleteRegKey /ifempty HKCU "${SHELL}\${ext}"
!macroend

!macro WriteViewer progid name icon
  WriteRegStr HKCU "${SHELL}\${progid}" "" "${name}"
  WriteRegStr HKCU "${SHELL}\${progid}\DefaultIcon" "" '"$INSTDIR\${APP}",${icon}'
  WriteRegStr HKCU "${SHELL}\${progid}\Application" "ApplicationName" "QuarkFold"
  WriteRegStr HKCU "${SHELL}\${progid}\Application" "ApplicationIcon" '"$INSTDIR\${APP}",0'
  WriteRegStr HKCU "${SHELL}\${progid}\shell\open" "FriendlyAppName" "QuarkFold"
  WriteRegStr HKCU "${SHELL}\${progid}\shell\open\command" "" '"$INSTDIR\${APP}" "%1"'
!macroend

; A negative number names the icon by its ID instead of its position.
!macro RegisterGroup group name icon
  !insertmacro WriteViewer "QuarkFold.${group}" "${name}" -${icon}
!macroend

!macro UnregisterGroup group name icon
  DeleteRegKey HKCU "${SHELL}\QuarkFold.${group}"
!macroend

!macro RegisterArchiveViewer
  ; Windows remembers the shared entry for people who chose QuarkFold before. Without it their files stop opening.
  !insertmacro WriteViewer "${QF_PROGID}" "QuarkFold archive" 0
  !insertmacro ArchiveGroups RegisterGroup
  WriteRegStr HKCU "${QF_CAPS}" "ApplicationName" "QuarkFold"
  WriteRegStr HKCU "${QF_CAPS}" "ApplicationDescription" "Browse, test and extract archives with QuarkFold."
  WriteRegStr HKCU "${QF_CAPS}" "ApplicationIcon" '"$INSTDIR\${APP}",0'
  !insertmacro ArchiveTypes AdvertiseArchive
  !insertmacro TarSuffixes OfferArchive
  WriteRegStr HKCU "Software\RegisteredApplications" "QuarkFold" "${QF_CAPS}"
!macroend

!macro UnregisterArchiveViewer
  !insertmacro ArchiveTypes WithdrawArchive
  !insertmacro TarSuffixes WithdrawArchive
  DeleteRegValue HKCU "Software\RegisteredApplications" "QuarkFold"
  DeleteRegKey HKCU "${QF_CAPS}"
  DeleteRegKey /ifempty HKCU "Software\QuarkFold"
  !insertmacro ArchiveGroups UnregisterGroup
  DeleteRegKey HKCU "${SHELL}\${QF_PROGID}"
!macroend
