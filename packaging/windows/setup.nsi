Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!ifndef VERSION
!error "Set VERSION to the Cargo package version"
!endif
!ifndef SOURCE
!define SOURCE "..\..\target\release\pulse-guard.exe"
!endif
Name "Pulse Guard ${VERSION}"
OutFile "..\..\dist\pulse-guard_${VERSION}_windows_x64_setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Pulse Guard"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Pulse Guard"
VIAddVersionKey "FileDescription" "Pulse Guard Windows beta setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Pulse Guard contributors"
!define MUI_ICON "pulse-guard.ico"
!define MUI_UNICON "pulse-guard.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\pulse-guard.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PulseGuard"

!macro checkRunning
  FindWindow $0 "PulseGuard.Monitor.Windows"
  StrCmp $0 0 done
  MessageBox MB_OK|MB_ICONEXCLAMATION "Quit Pulse Guard from the tray and try again." /SD IDOK
  Abort
  done:
!macroend
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK "Pulse Guard requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  !insertmacro checkRunning
  IfFileExists "$SMSTARTUP\Pulse Guard.lnk" 0 +2
    SectionSetFlags 1 ${SF_SELECTED}
FunctionEnd
Function un.onInit
  !insertmacro checkRunning
FunctionEnd
Section "Pulse Guard" Main
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "/oname=pulse-guard.exe" "${SOURCE}"
  File "pulse-guard.ico"
  File "..\..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Pulse Guard.lnk" "$INSTDIR\pulse-guard.exe" "" "$INSTDIR\pulse-guard.ico"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Pulse Guard"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\pulse-guard.ico"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  Delete "$SMSTARTUP\Pulse Guard.lnk"
SectionEnd
Section /o "Start in the tray when I sign in" Startup
  CreateShortcut "$SMSTARTUP\Pulse Guard.lnk" "$INSTDIR\pulse-guard.exe" "--background" "$INSTDIR\pulse-guard.ico"
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\Pulse Guard.lnk"
  Delete "$SMSTARTUP\Pulse Guard.lnk"
  DeleteRegKey HKCU "${KEY}"
  Delete "$INSTDIR\pulse-guard.exe"
  Delete "$INSTDIR\pulse-guard.ico"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
