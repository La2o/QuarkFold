; Per-user archive handlers. Never write an extension's default value or UserChoice.
!define QF_PROGID "QuarkFold.Archive"
!define QF_CAPS "Software\QuarkFold\Capabilities"

!macro ArchiveTypes action
  !insertmacro ${action} .qfold
  !insertmacro ${action} .zip
  !insertmacro ${action} .7z
  !insertmacro ${action} .rar
  !insertmacro ${action} .cab
  !insertmacro ${action} .tar
  !insertmacro ${action} .tgz
  !insertmacro ${action} .tbz
  !insertmacro ${action} .tbz2
  !insertmacro ${action} .txz
  !insertmacro ${action} .tzst
  !insertmacro ${action} .tlz
  !insertmacro ${action} .tlz4
  !insertmacro ${action} .q6lab
  !insertmacro ${action} .cbz
  !insertmacro ${action} .cbr
  !insertmacro ${action} .cb7
  !insertmacro ${action} .cbt
  !insertmacro ${action} .epub
  !insertmacro ${action} .jar
  !insertmacro ${action} .war
  !insertmacro ${action} .ear
  !insertmacro ${action} .apk
  !insertmacro ${action} .aab
  !insertmacro ${action} .whl
  !insertmacro ${action} .nupkg
  !insertmacro ${action} .vsix
  !insertmacro ${action} .xpi
  !insertmacro ${action} .kmz
!macroend

; Explorer uses the last suffix for compound names like .tar.gz. Offer the
; viewer for these, but don't claim standalone compression streams in Settings.
!macro TarSuffixes action
  !insertmacro ${action} .gz
  !insertmacro ${action} .bz2
  !insertmacro ${action} .xz
  !insertmacro ${action} .zst
  !insertmacro ${action} .zstd
  !insertmacro ${action} .lz4
  !insertmacro ${action} .lzma
  !insertmacro ${action} .lz
  !insertmacro ${action} .sz
  !insertmacro ${action} .br
!macroend

!macro OfferArchive ext
  WriteRegStr HKCU "${SHELL}\${ext}\OpenWithProgids" "${QF_PROGID}" ""
!macroend

!macro AdvertiseArchive ext
  !insertmacro OfferArchive ${ext}
  WriteRegStr HKCU "${QF_CAPS}\FileAssociations" "${ext}" "${QF_PROGID}"
!macroend

!macro WithdrawArchive ext
  DeleteRegValue HKCU "${SHELL}\${ext}\OpenWithProgids" "${QF_PROGID}"
  DeleteRegKey /ifempty HKCU "${SHELL}\${ext}\OpenWithProgids"
  DeleteRegKey /ifempty HKCU "${SHELL}\${ext}"
!macroend

!macro RegisterArchiveViewer
  WriteRegStr HKCU "${SHELL}\${QF_PROGID}" "" "QuarkFold archive"
  WriteRegStr HKCU "${SHELL}\${QF_PROGID}\DefaultIcon" "" '"$INSTDIR\${APP}",0'
  WriteRegStr HKCU "${SHELL}\${QF_PROGID}\Application" "ApplicationName" "QuarkFold"
  WriteRegStr HKCU "${SHELL}\${QF_PROGID}\Application" "ApplicationIcon" '"$INSTDIR\${APP}",0'
  WriteRegStr HKCU "${SHELL}\${QF_PROGID}\shell\open" "FriendlyAppName" "QuarkFold"
  WriteRegStr HKCU "${SHELL}\${QF_PROGID}\shell\open\command" "" '"$INSTDIR\${APP}" "%1"'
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
  DeleteRegKey HKCU "${SHELL}\${QF_PROGID}"
!macroend
