; Explorer right-click entry "Remove hidden info" for the supported file types and folders (current
; user, matching installMode currentUser). Explorer starts one process per selected item; the
; single-instance plugin forwards them all into the same window.

!macro PRIVACLEAN_MENU KEY
  ${If} $LANGUAGE == 1055
    WriteRegStr SHCTX "Software\Classes\${KEY}\shell\PrivaClean" "" "Gizli bilgileri temizle"
  ${Else}
    WriteRegStr SHCTX "Software\Classes\${KEY}\shell\PrivaClean" "" "Remove hidden info"
  ${EndIf}
  WriteRegStr SHCTX "Software\Classes\${KEY}\shell\PrivaClean" "Icon" "$INSTDIR\${MAINBINARYNAME}.exe"
  WriteRegStr SHCTX "Software\Classes\${KEY}\shell\PrivaClean\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
!macroend

!macro PRIVACLEAN_UNMENU KEY
  DeleteRegKey SHCTX "Software\Classes\${KEY}\shell\PrivaClean"
!macroend

; SystemFileAssociations adds the verb without taking over the type's default app.
!macro NSIS_HOOK_POSTINSTALL
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.jpg"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.jpeg"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.png"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.webp"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.heic"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.heif"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.avif"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.mp4"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.m4v"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.mov"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.3gp"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.pdf"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.docx"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.xlsx"
  !insertmacro PRIVACLEAN_MENU "SystemFileAssociations\.pptx"
  !insertmacro PRIVACLEAN_MENU "Directory"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.jpg"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.jpeg"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.png"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.webp"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.heic"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.heif"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.avif"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.mp4"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.m4v"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.mov"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.3gp"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.pdf"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.docx"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.xlsx"
  !insertmacro PRIVACLEAN_UNMENU "SystemFileAssociations\.pptx"
  !insertmacro PRIVACLEAN_UNMENU "Directory"
!macroend
