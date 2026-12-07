; ngx-inspector v0.9.0 NSIS Clean Windows Installer Script (Tauri v2 Native Rust Desktop App)
; Produces: ngx-inspector-v0.9.0-win64-setup.exe (User-scope install, zero UAC prompt, Desktop Shortcut & Launch prompts)

!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.9.0"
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

!ifndef ICON_PATH
  !define ICON_PATH "icons\icon.ico"
!endif

Name "ngx-inspector"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\ngx-inspector"
RequestExecutionLevel user
Unicode True

!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "ngx-inspector"
VIAddVersionKey "CompanyName" "ARS-Nova401"
VIAddVersionKey "FileDescription" "ngx-inspector Clean Windows Installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES

!define MUI_FINISHPAGE_RUN "$INSTDIR\ngx-inspector.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start ngx-inspector after installation"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "ngx-inspector Application (Required)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  ExecWait 'taskkill /IM ngx-inspector.exe /T /F'
  File "/oname=ngx-inspector.exe" "${BIN_PATH}"
  File /nonfatal "${LICENSE_PATH}"
  File /nonfatal "${README_PATH}"

  ; Write explicit installed.mode marker so custom install directories resolve LocalAppData cleanly
  FileOpen $0 "$INSTDIR\installed.mode" w
  FileWrite $0 "installed-v${VERSION}"
  FileClose $0

  CreateDirectory "$LOCALAPPDATA\ngx-inspector\cache"
  CreateDirectory "$LOCALAPPDATA\ngx-inspector\profiles"
  CreateDirectory "$LOCALAPPDATA\ngx-inspector\backups"
  CreateDirectory "$SMPROGRAMS\ngx-inspector"
  CreateShortCut "$SMPROGRAMS\ngx-inspector\ngx-inspector.lnk" "$INSTDIR\ngx-inspector.exe" "" "$INSTDIR\ngx-inspector.exe" 0
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Standard user-scope Uninstall entry so Windows Settings > Installed Apps lists ngx-inspector cleanly
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "DisplayName" "ngx-inspector"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "DisplayIcon" "$INSTDIR\ngx-inspector.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "Publisher" "ARS-Nova401"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "NoRepair" 1
SectionEnd

Section "Create Desktop Shortcut" SecDesktop
  SetOutPath "$INSTDIR"
  CreateShortCut "$DESKTOP\ngx-inspector.lnk" "$INSTDIR\ngx-inspector.exe" "" "$INSTDIR\ngx-inspector.exe" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "Installs the ngx-inspector desktop application, Start Menu entry, and clean uninstaller."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Creates a shortcut to ngx-inspector on your Windows Desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Delete "$INSTDIR\ngx-inspector.exe"
  Delete "$INSTDIR\installed.mode"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$DESKTOP\ngx-inspector.lnk"
  Delete "$SMPROGRAMS\ngx-inspector\ngx-inspector.lnk"
  RMDir "$SMPROGRAMS\ngx-inspector"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector"
SectionEnd
