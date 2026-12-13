Unicode True
RequestExecutionLevel user
Name "OpenIsland"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
!ifndef PAYLOAD
  !define PAYLOAD "..\.release\rune-win-x64"
!endif
!ifndef PE_VERSION
  !define PE_VERSION "${VERSION}.0"
!endif
!ifdef TESTROOT
  !define DEST "${TESTROOT}\Programs\OpenIsland"
  !define MENU "${TESTROOT}\Start Menu"
  !define DESK "${TESTROOT}\Desktop"
  !define REGKEY "Software\OpenIslandTests\${TESTID}"
  OutFile "${TESTROOT}\OpenIsland-Test.exe"
!else
  !define DEST "$LOCALAPPDATA\Programs\OpenIsland"
  !define MENU "$SMPROGRAMS"
  !define DESK "$DESKTOP"
  !define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenIsland"
  !ifndef OUTPUT
    !define OUTPUT "..\site\downloads\OpenIsland-Setup.exe"
  !endif
  OutFile "${OUTPUT}"
!endif
SetCompressor /FINAL lzma
SetDatablockOptimize on
ManifestDPIAware true
Icon "setup.ico"
UninstallIcon "setup.ico"
VIProductVersion "${PE_VERSION}"
VIAddVersionKey "ProductName" "OpenIsland"
VIAddVersionKey "FileDescription" "OpenIsland Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "OpenIsland contributors"
UninstallText "Remove OpenIsland and its shortcuts? Your settings, tasks and pinned clipboard items will stay on this PC."
UninstPage uninstConfirm
UninstPage instfiles
AutoCloseWindow true

Function .onInit
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "${DEST}"
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "OpenIsland needs Windows 10 or 11 on a 64-bit PC." /SD IDOK
    SetErrorLevel 3
    Quit
  ${EndIf}
  ; Only the explicitly silent child writes the payload. Closing setup cancels.
  IfSilent install
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=OpenIslandUI.exe "${PAYLOAD}\OpenIsland.exe"
  System::Call 'kernel32::SetEnvironmentVariableW(w "OI_SETUP", w "$EXEPATH")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "OI_DEST", w "$INSTDIR")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "OI_LINK", w "${DESK}\OpenIsland.lnk")'
  ExecWait '"$PLUGINSDIR\OpenIslandUI.exe" --setup' $0
  IfErrors bad
  SetErrorLevel $0
  Quit
  bad:
    MessageBox MB_ICONSTOP "Could not start OpenIsland Setup."
    SetErrorLevel 1
    Quit
  install:
FunctionEnd

Section
  SetOverwrite on
  StrCpy $3 0
  IfFileExists "$INSTDIR\Uninstall.exe" 0 +2
  StrCpy $3 1
  IfFileExists "$INSTDIR\OpenIsland.exe" 0 check_cli
  IfFileExists "$INSTDIR\Uninstall.exe" +3
    SetErrorLevel 4
    Quit
  ClearErrors
  FileOpen $0 "$INSTDIR\OpenIsland.exe" a
  IfErrors locked
  FileClose $0
  check_cli:
  IfFileExists "$INSTDIR\oi.exe" 0 ready
  FileOpen $0 "$INSTDIR\oi.exe" a
  IfErrors locked
  FileClose $0
  ready:
  ClearErrors
  SetOutPath "$INSTDIR"
  File "${PAYLOAD}\OpenIsland.exe"
  File "${PAYLOAD}\oi.exe"
  File "${PAYLOAD}\LICENSE-*.txt"
  File "${PAYLOAD}\README.md"
  File "setup.ico"
  SetOutPath "$INSTDIR\hooks"
  File "${PAYLOAD}\hooks\README.md"
  File "${PAYLOAD}\hooks\Publish-AgentStatus.ps1"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  IfErrors failed
  ${If} $3 == 0
    ${AndIfNot} ${FileExists} "${MENU}\OpenIsland.lnk"
    CreateDirectory "${MENU}"
    CreateShortcut "${MENU}\OpenIsland.lnk" "$INSTDIR\OpenIsland.exe" "" "$INSTDIR\setup.ico"
    IfErrors failed
  ${EndIf}
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/DESKTOP=" $1
  ClearErrors
  ${If} $1 == "1"
    ${IfNot} ${FileExists} "${DESK}\OpenIsland.lnk"
      CreateDirectory "${DESK}"
      CreateShortcut "${DESK}\OpenIsland.lnk" "$INSTDIR\OpenIsland.exe" "" "$INSTDIR\setup.ico"
      IfErrors failed
      WriteRegDWORD HKCU "${REGKEY}" "DesktopShortcut" 1
      IfErrors failed
    ${EndIf}
  ${ElseIf} $1 == "0"
    ReadRegDWORD $2 HKCU "${REGKEY}" "DesktopShortcut"
    ClearErrors
    ${If} $2 == 1
      ${If} ${FileExists} "${DESK}\OpenIsland.lnk"
        Delete "${DESK}\OpenIsland.lnk"
        IfErrors failed
      ${EndIf}
      WriteRegDWORD HKCU "${REGKEY}" "DesktopShortcut" 0
      IfErrors failed
    ${EndIf}
  ${EndIf}
  WriteRegStr HKCU "${REGKEY}" "DisplayName" "OpenIsland"
  WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REGKEY}" "DisplayIcon" "$INSTDIR\setup.ico"
  WriteRegStr HKCU "${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${REGKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${REGKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REGKEY}" "NoRepair" 1
  IfErrors failed
  SetErrorLevel 0
  Quit
  locked:
    SetErrorLevel 2
    Quit
  failed:
    SetErrorLevel 1
    Quit
SectionEnd

Function un.onInit
  IfSilent proceed
  SetShellVarContext current
  StrCpy $INSTDIR "${DEST}"
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  ClearErrors
  CopyFiles /SILENT "$INSTDIR\OpenIsland.exe" "$PLUGINSDIR\RemoveUI.exe"
  CopyFiles /SILENT "$INSTDIR\Uninstall.exe" "$PLUGINSDIR\RemoveEngine.exe"
  IfErrors proceed
  System::Call 'kernel32::SetEnvironmentVariableW(w "OI_REMOVE", w "1")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "OI_SETUP", w "$PLUGINSDIR\RemoveEngine.exe")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "OI_DEST", w "$INSTDIR")'
  ExecWait '"$PLUGINSDIR\RemoveUI.exe" --setup' $0
  IfErrors proceed
  StrCmp $0 0 0 proceed
  Quit
  proceed:
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "${DEST}"
  ClearErrors
  ; Check both binaries before deleting either one.
  IfFileExists "$INSTDIR\OpenIsland.exe" 0 cli
  FileOpen $0 "$INSTDIR\OpenIsland.exe" a
  IfErrors locked
  FileClose $0
  cli:
  IfFileExists "$INSTDIR\oi.exe" 0 ready
  FileOpen $0 "$INSTDIR\oi.exe" a
  IfErrors locked
  FileClose $0
  ready:
  Delete "$INSTDIR\OpenIsland.exe"
  Delete "$INSTDIR\oi.exe"
  IfErrors locked
  Delete "${MENU}\OpenIsland.lnk"
  ReadRegDWORD $0 HKCU "${REGKEY}" "DesktopShortcut"
  ${If} $0 == 1
    Delete "${DESK}\OpenIsland.lnk"
  ${EndIf}
  Delete "$INSTDIR\hooks\Publish-AgentStatus.ps1"
  Delete "$INSTDIR\hooks\README.md"
  RMDir "$INSTDIR\hooks"
  Delete "$INSTDIR\LICENSE-OpenIsland.txt"
  Delete "$INSTDIR\LICENSE-LobeHub.txt"
  Delete "$INSTDIR\LICENSE-Rune.txt"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\setup.ico"
  Delete "$INSTDIR\Uninstall.exe"
  DeleteRegKey HKCU "${REGKEY}"
  RMDir "$INSTDIR"
  SetErrorLevel 0
  Quit
  locked:
    MessageBox MB_ICONSTOP "Quit OpenIsland and its command line tool, then try again." /SD IDOK
    SetErrorLevel 2
    Quit
SectionEnd
