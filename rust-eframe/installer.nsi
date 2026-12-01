; ngx-inspector NSIS Clean Windows Installer Script
; Produces: ngx-inspector-v0.1.0-win64-setup.exe (User-scope install, zero UAC prompt, clean uninstaller)

!include "MUI2.nsh"

Name "ngx-inspector"
OutFile "..\dist-release\ngx-inspector-v${VERSION}-win64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\ngx-inspector"
RequestExecutionLevel user
Unicode True

VIProductVersion "0.1.0.0"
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
  File "target\x86_64-pc-windows-msvc\release\ngx-inspector.exe"
  File "..\LICENSE"
  File "..\README.md"

  CreateDirectory "$LOCALAPPDATA\ngx-inspector\cache"
  CreateDirectory "$SMPROGRAMS\ngx-inspector"
  CreateShortCut "$SMPROGRAMS\ngx-inspector\ngx-inspector.lnk" "$INSTDIR\ngx-inspector.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Standard user-scope Uninstall entry so Windows Settings > Installed Apps lists ngx-inspector cleanly
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "DisplayName" "ngx-inspector"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "Publisher" "ARS-Nova401"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\ngx-inspector.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\ngx-inspector\ngx-inspector.lnk"
  RMDir "$SMPROGRAMS\ngx-inspector"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ngx-inspector"
SectionEnd
