; Per-user installer. It needs no administrator rights and never touches settings.
Unicode true
SetCompressor /SOLID lzma
!include MUI2.nsh

!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\WindTermPlus"
Name "WindTermPlus"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\WindTermPlus"
InstallDirRegKey HKCU "${KEY}" "InstallLocation"
RequestExecutionLevel user
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "WindTermPlus"
VIAddVersionKey "FileDescription" "WindTermPlus Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" ""

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\WindTermPlus.exe"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

Section
    SetOutPath "$INSTDIR"
    File "${STAGE}\WindTermPlus.exe"
    File "${STAGE}\RobotoMono-LICENSE.txt"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\WindTermPlus.lnk" "$INSTDIR\WindTermPlus.exe"
    WriteRegStr HKCU "${KEY}" "DisplayName" "WindTermPlus"
    WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\WindTermPlus.exe"
    WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\WindTermPlus.exe"
    Delete "$INSTDIR\RobotoMono-LICENSE.txt"
    Delete "$INSTDIR\Uninstall.exe"
    ; Only removes an empty directory, so files added by the user survive.
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\WindTermPlus.lnk"
    DeleteRegKey HKCU "${KEY}"
SectionEnd
