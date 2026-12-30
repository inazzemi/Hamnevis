; Builds Hamnevis-Setup.exe. Installs for the current user only, so it needs no administrator password.
; makensis /DAPP=path\Hamnevis.exe /DOUT=path\Hamnevis-Setup.exe /DLICENSES=path\LICENSES.txt installer.nsi
Unicode true
!include MUI2.nsh
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Hamnevis"
Name "$(AppName)"
BrandingText " "
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Hamnevis"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
VIProductVersion 0.5.0.0
VIAddVersionKey ProductName "Hamnevis"
VIAddVersionKey FileDescription "Hamnevis setup"
VIAddVersionKey FileVersion "0.5.0"
VIAddVersionKey LegalCopyright "See LICENSES.txt"
; the language chosen here is also the program's own; it is remembered for updates and removal
!define MUI_LANGDLL_REGISTRY_ROOT HKCU
!define MUI_LANGDLL_REGISTRY_KEY "${KEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Language"
!define MUI_LANGDLL_WINDOWTITLE "هم‌نویس  Hamnevis"
!define MUI_LANGDLL_INFO "زبان برنامه را انتخاب کنید$\nChoose the language"
!define MUI_ICON "res\app.ico"
!define MUI_UNICON "res\app.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Hamnevis.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Farsi"
!insertmacro MUI_RESERVEFILE_LANGDLL
LangString AppName ${LANG_ENGLISH} "Hamnevis"
LangString AppName ${LANG_FARSI} "هم‌نویس"
LangString Running ${LANG_ENGLISH} "Hamnevis is running. Press OK to close it and go on."
LangString Running ${LANG_FARSI} "هم‌نویس در حال اجراست. برای بستن آن و ادامه، OK را بزنید."
LangString Stuck ${LANG_ENGLISH} "Hamnevis could not be closed. Quit it from its icon next to the clock, then run this again."
LangString Stuck ${LANG_FARSI} "هم‌نویس بسته نشد. از نماد کنار ساعت از آن خارج شوید و دوباره امتحان کنید."
LangString Only64 ${LANG_ENGLISH} "Hamnevis needs 64-bit Windows 10 or 11."
LangString Only64 ${LANG_FARSI} "هم‌نویس به ویندوز ۱۰ یا ۱۱ شصت‌وچهاربیتی نیاز دارد."

!macro CLOSED CLASS
  ; the program cannot be replaced or removed while it runs
  FindWindow $0 "${CLASS}"
  ${If} $0 <> 0
    ; 1: quit, do not just hide the window
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION $(Running) /SD IDCANCEL IDOK +2
    Abort
    SendMessage $0 ${WM_CLOSE} 1 0 /TIMEOUT=5000
    ${ForEach} $1 1 20 + 1
      FindWindow $0 "${CLASS}"
      ${If} $0 = 0
        ${Break}
      ${EndIf}
      Sleep 200
    ${Next}
    ${If} $0 <> 0
      MessageBox MB_OK|MB_ICONSTOP $(Stuck) /SD IDOK
      Abort
    ${EndIf}
    Sleep 500 ; until its file is free
  ${EndIf}
!macroend
!include LogicLib.nsh
Function .onInit
  !insertmacro MUI_LANGDLL_DISPLAY
  !insertmacro CLOSED "HamnevisWindow"
  !insertmacro CLOSED "TinyASRWindow"
  ${IfNot} ${FileExists} "$WINDIR\SysWOW64\*.*"
    MessageBox MB_OK|MB_ICONSTOP $(Only64) /SD IDOK
    Abort
  ${EndIf}
FunctionEnd
Function un.onInit
  !insertmacro MUI_UNGETLANGUAGE
  !insertmacro CLOSED "HamnevisWindow"
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  File "/oname=Hamnevis.exe" "${APP}"
  File "/oname=LICENSES.txt" "${LICENSES}"
  ; up to version 0.3 the program was called TinyASR: its place is taken, and its languages and settings are kept
  StrCpy $2 "$LOCALAPPDATA\Programs\TinyASR"
  ${If} ${FileExists} "$2\TinyASR.exe"
    Delete "$2\TinyASR.exe"
    Delete "$2\LICENSES.txt"
    Delete "$2\Uninstall.exe"
    RMDir "$2"
    Delete "$SMPROGRAMS\TinyASR.lnk"
    Delete "$DESKTOP\TinyASR.lnk"
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TinyASR"
    ReadRegStr $1 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "TinyASR"
    ${If} $1 != ""
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "TinyASR"
      WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Hamnevis" '"$INSTDIR\Hamnevis.exe" --tray'
    ${EndIf}
    ${IfNot} ${FileExists} "$LOCALAPPDATA\Hamnevis\*.*"
      Rename "$LOCALAPPDATA\TinyASR" "$LOCALAPPDATA\Hamnevis"
    ${EndIf}
  ${EndIf}
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  Delete "$SMPROGRAMS\Hamnevis.lnk"
  Delete "$DESKTOP\Hamnevis.lnk"
  Delete "$SMPROGRAMS\هم‌نویس.lnk"
  Delete "$DESKTOP\هم‌نویس.lnk"
  CreateShortcut "$SMPROGRAMS\$(AppName).lnk" "$INSTDIR\Hamnevis.exe"
  CreateShortcut "$DESKTOP\$(AppName).lnk" "$INSTDIR\Hamnevis.exe"
  ; only the first time: later it is changed in the program
  ${IfNot} ${FileExists} "$LOCALAPPDATA\Hamnevis\ui.txt"
    CreateDirectory "$LOCALAPPDATA\Hamnevis"
    FileOpen $1 "$LOCALAPPDATA\Hamnevis\ui.txt" w
    ${If} $LANGUAGE = ${LANG_FARSI}
      FileWrite $1 "fa"
    ${Else}
      FileWrite $1 "en"
    ${EndIf}
    FileClose $1
  ${EndIf}
  WriteRegStr HKCU "${KEY}" Language $LANGUAGE
  WriteRegStr HKCU "${KEY}" DisplayName "$(AppName)"
  WriteRegStr HKCU "${KEY}" Publisher "Tabaghe AI"
  WriteRegStr HKCU "${KEY}" URLInfoAbout "https://tabagheai.ir/hamnevis/"
  WriteRegStr HKCU "${KEY}" DisplayVersion "0.5.0"
  WriteRegStr HKCU "${KEY}" DisplayIcon "$INSTDIR\Hamnevis.exe"
  WriteRegStr HKCU "${KEY}" UninstallString '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" QuietUninstallString '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" NoModify 1
  WriteRegDWORD HKCU "${KEY}" NoRepair 1
SectionEnd

Section Uninstall
  ; only what this program put there: itself, its shortcuts, and the downloaded languages
  Delete "$INSTDIR\Hamnevis.exe"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Hamnevis.lnk"
  Delete "$DESKTOP\Hamnevis.lnk"
  Delete "$SMPROGRAMS\هم‌نویس.lnk"
  Delete "$DESKTOP\هم‌نویس.lnk"
  Delete "$LOCALAPPDATA\Hamnevis\models\*.tzf"
  Delete "$LOCALAPPDATA\Hamnevis\models\*.part"
  Delete "$LOCALAPPDATA\Hamnevis\models\silero_vad.onnx"
  Delete "$LOCALAPPDATA\Hamnevis\models\tinypar.tpar"
  RMDir "$LOCALAPPDATA\Hamnevis\models"
  Delete "$LOCALAPPDATA\Hamnevis\language.txt"
  Delete "$LOCALAPPDATA\Hamnevis\dictation.txt"
  Delete "$LOCALAPPDATA\Hamnevis\ui.txt"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Hamnevis"
  RMDir "$LOCALAPPDATA\Hamnevis"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
