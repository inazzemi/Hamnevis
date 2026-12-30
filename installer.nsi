; Builds TinyASR-Setup.exe. Installs for the current user only, so it needs no administrator password.
; makensis /DAPP=path\TinyASR.exe /DOUT=path\TinyASR-Setup.exe /DLICENSES=path\LICENSES.txt installer.nsi
Unicode true
!include MUI2.nsh
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\TinyASR"
Name "TinyASR"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\TinyASR"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
VIProductVersion 0.2.0.0
VIAddVersionKey ProductName "TinyASR"
VIAddVersionKey FileDescription "TinyASR setup"
VIAddVersionKey FileVersion "0.2.0"
VIAddVersionKey LegalCopyright "See LICENSES.txt"
!define MUI_ICON "res\app.ico"
!define MUI_UNICON "res\app.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\TinyASR.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro CLOSED
  ; the program cannot be replaced or removed while it runs
  FindWindow $0 "TinyASRWindow"
  ${If} $0 <> 0
    ; 1: quit, do not just hide the window
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "TinyASR is running. Press OK to close it and go on." /SD IDCANCEL IDOK +2
    Abort
    SendMessage $0 ${WM_CLOSE} 1 0 /TIMEOUT=5000
    ${ForEach} $1 1 20 + 1
      FindWindow $0 "TinyASRWindow"
      ${If} $0 = 0
        ${Break}
      ${EndIf}
      Sleep 200
    ${Next}
    ${If} $0 <> 0
      MessageBox MB_OK|MB_ICONSTOP "TinyASR could not be closed. Quit it from its icon next to the clock, then run this again." /SD IDOK
      Abort
    ${EndIf}
    Sleep 500 ; until its file is free
  ${EndIf}
!macroend
!include LogicLib.nsh
Function .onInit
  !insertmacro CLOSED
  ${IfNot} ${FileExists} "$WINDIR\SysWOW64\*.*"
    MessageBox MB_OK|MB_ICONSTOP "TinyASR needs 64-bit Windows 10 or 11." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd
Function un.onInit
  !insertmacro CLOSED
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  File "/oname=TinyASR.exe" "${APP}"
  File "/oname=LICENSES.txt" "${LICENSES}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\TinyASR.lnk" "$INSTDIR\TinyASR.exe"
  CreateShortcut "$DESKTOP\TinyASR.lnk" "$INSTDIR\TinyASR.exe"
  WriteRegStr HKCU "${KEY}" DisplayName "TinyASR"
  WriteRegStr HKCU "${KEY}" DisplayVersion "0.2.0"
  WriteRegStr HKCU "${KEY}" DisplayIcon "$INSTDIR\TinyASR.exe"
  WriteRegStr HKCU "${KEY}" UninstallString '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" QuietUninstallString '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" NoModify 1
  WriteRegDWORD HKCU "${KEY}" NoRepair 1
SectionEnd

Section Uninstall
  ; only what this program put there: itself, its shortcuts, and the downloaded languages
  Delete "$INSTDIR\TinyASR.exe"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\TinyASR.lnk"
  Delete "$DESKTOP\TinyASR.lnk"
  Delete "$LOCALAPPDATA\TinyASR\models\*.tzf"
  Delete "$LOCALAPPDATA\TinyASR\models\*.part"
  Delete "$LOCALAPPDATA\TinyASR\models\silero_vad.onnx"
  Delete "$LOCALAPPDATA\TinyASR\models\tinypar.tpar"
  RMDir "$LOCALAPPDATA\TinyASR\models"
  Delete "$LOCALAPPDATA\TinyASR\language.txt"
  Delete "$LOCALAPPDATA\TinyASR\dictation.txt"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "TinyASR"
  RMDir "$LOCALAPPDATA\TinyASR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
