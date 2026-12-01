; ngx-inspector NSIS Clean Windows Installer Script
; Produces: ngx-inspector-v0.4.0-win64-setup.exe (User-scope install, zero UAC prompt, clean uninstaller)

!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.4.0"
!endif

!ifndef BIN_PATH
  !define BIN_PATH "target\x86_64-pc-windows-msvc\release\ngx-inspector.exe"
!endif

!ifndef OUT_FILE
  !define OUT_FILE "..\dist-release\ngx-inspector-v${VERSION}-win64-setup.exe"
!endif

!ifndef LICENSE_PATH
  !define LICENSE_PATH "..\LICENSE"
!endif

!ifndef README_PATH
  !define README_PATH "..\README.md"
!endif

Name "ngx-inspector"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\ngx-inspector"
RequestExecutionLevel user
Unicode True
Icon "assets\ngx-inspector.ico"
UninstallIcon "assets\ngx-inspector.ico"

!define MUI_ICON "assets\ngx-inspector.ico"
!define MUI_UNICON "assets\ngx-inspector.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\ngx-inspector.exe"
!define MUI_FINISHPAGE_RUN_PARAMETERS "--installed"
!define MUI_FINISHPAGE_RUN_TEXT "Start ngx-inspector now"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "ngx-inspector"
VIAddVersionKey "CompanyName" "ARS-Nova401"
VIAddVersionKey "FileDescription" "ngx-inspector Clean Windows Installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Install ngx-inspector" SecMain
  SetOutPath "$INSTDIR"
  File "/oname=ngx-inspector.exe" "${BIN_PATH}"
  File /nonfatal "${LICENSE_PATH}"
  File /nonfatal "${README_PATH}"

  FileOpen $0 "$INSTDIR\.installed" w
  FileClose $0
  CreateDirectory "$SMPROGRAMS\ngx-inspector"
  CreateShortCut "$SMPROGRAMS\ngx-inspector\ngx-inspector.lnk" "$INSTDIR\ngx-inspector.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Standard user-scope Uninstall entry so Windows Settings > Installed Apps lists ngx-inspector cleanly
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "DisplayName" "ngx-inspector"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "Publisher" "ARS-Nova401"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "DisplayIcon" "$INSTDIR\ngx-inspector.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\ngx-inspector.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\.installed"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\ngx-inspector\ngx-inspector.lnk"
  RMDir "$SMPROGRAMS\ngx-inspector"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector"
SectionEnd
