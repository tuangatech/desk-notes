; Up to 0.6.0 the app was DeskNotes. The installer names its folder, uninstall entry and
; start-at-login entry after the product, so this one would be installed beside the old one.
; The old one is uninstalled first. Its settings and local copies hang on the identifier,
; com.andy.desknotes, which stays, and a silent uninstall leaves them (technical design 20.5).

!define OLD_PRODUCT "DeskNotes"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVED_KEY "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

; What the old start-at-login entry said; empty when it was off.
Var OldStartAtLogin

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $R0 HKCU "${MANUKEY}\${OLD_PRODUCT}" ""
  ReadRegStr $R1 HKCU "${WINDOWSUNINSTKEY}\${OLD_PRODUCT}" "UninstallString"
  ${If} $R1 != ""
  ${AndIf} ${FileExists} "$R0\uninstall.exe"
    ReadRegStr $OldStartAtLogin HKCU "${RUN_KEY}" "${OLD_PRODUCT}"
    ; Switched off in Task Manager: the first byte of this value is odd.
    System::Alloc 12
    Pop $R2
    System::Call 'advapi32::RegGetValueW(p 0x80000001, w "${APPROVED_KEY}", w "${OLD_PRODUCT}", i 8, p 0, p R2, *i 12) i .R3'
    ${If} $R3 = 0
      System::Call '*$R2(&i1 .R4)'
      IntOp $R4 $R4 & 1
      ${If} $R4 = 1
        StrCpy $OldStartAtLogin ""
      ${EndIf}
    ${EndIf}
    System::Free $R2
    DetailPrint "Removing ${OLD_PRODUCT}"
    ; It closes the old app if it is running. "_?=" makes ExecWait wait; it takes no quotes.
    ExecWait '"$R0\uninstall.exe" /S _?=$R0'
    ; Run that way the uninstaller cannot delete itself. It stays if the app could not be removed.
    ${IfNot} ${FileExists} "$R0\${MAINBINARYNAME}.exe"
      Delete "$R0\uninstall.exe"
      RMDir "$R0"
      DeleteRegValue HKCU "${APPROVED_KEY}" "${OLD_PRODUCT}"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $OldStartAtLogin != ""
    ; As the app writes it.
    WriteRegStr HKCU "${RUN_KEY}" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe"'
  ${EndIf}
!macroend
