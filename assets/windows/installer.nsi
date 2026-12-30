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

LangString RUNNING ${LANG_ENGLISH} "WindTermPlus is running. Close it and try again."
LangString RUNNING ${LANG_SIMPCHINESE} "WindTermPlus 正在运行，请关闭后重试。"

; Windows refuses to write or delete a running executable.
!macro STOP_IF_RUNNING
    IfErrors 0 +4
        MessageBox MB_OK|MB_ICONEXCLAMATION "$(RUNNING)" /SD IDOK
        SetErrorLevel 2
        Abort
!macroend

Section
    ClearErrors
    IfFileExists "$INSTDIR\WindTermPlus.exe" 0 +3
        FileOpen $0 "$INSTDIR\WindTermPlus.exe" a
        FileClose $0
    !insertmacro STOP_IF_RUNNING
    SetOutPath "$INSTDIR"
    File "${STAGE}\WindTermPlus.exe"
    File "${STAGE}\WindTermPlus-LICENSE.txt"
    File "${STAGE}\RobotoMono-LICENSE.txt"
    File "${STAGE}\*-OFL.txt"
    File "${STAGE}\NerdFonts-LICENSE.txt"
    File "${STAGE}\LobeHub-LICENSE.txt"
    File "${STAGE}\Brands-NOTICES.txt"
    File "${STAGE}\Dashboard-LICENSE.txt"
    File "${STAGE}\Devicon-LICENSE.txt"
    File "${STAGE}\Syntaxes-NOTICES.txt"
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
    ClearErrors
    Delete "$INSTDIR\WindTermPlus.exe"
    !insertmacro STOP_IF_RUNNING
    Delete "$INSTDIR\WindTermPlus-LICENSE.txt"
    Delete "$INSTDIR\RobotoMono-LICENSE.txt"
    Delete "$INSTDIR\FiraCode-OFL.txt"
    Delete "$INSTDIR\JetBrainsMono-OFL.txt"
    Delete "$INSTDIR\IBMPlexMono-OFL.txt"
    Delete "$INSTDIR\SourceCodePro-OFL.txt"
    Delete "$INSTDIR\SpaceMono-OFL.txt"
    Delete "$INSTDIR\NerdFonts-LICENSE.txt"
    Delete "$INSTDIR\LobeHub-LICENSE.txt"
    Delete "$INSTDIR\Brands-NOTICES.txt"
    Delete "$INSTDIR\Dashboard-LICENSE.txt"
    Delete "$INSTDIR\Devicon-LICENSE.txt"
    Delete "$INSTDIR\Syntaxes-NOTICES.txt"
    Delete "$INSTDIR\Uninstall.exe"
    ; Only removes an empty directory, so files added by the user survive.
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\WindTermPlus.lnk"
    DeleteRegKey HKCU "${KEY}"
SectionEnd
