Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Telei"
Name "Telei"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Telei"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Telei · Constelação"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Telei"
VIAddVersionKey "FileDescription" "Instalador do Telei"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Telei"
!define MUI_ICON "${SOURCE}\Telei.ico"
!define MUI_UNICON "${SOURCE}\Telei.ico"
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Telei.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Var espera
Var reabrir

; O Telei chama este instalador com /S /ATUALIZAR e fecha em seguida.
Function .onInit
  StrCpy $espera 0
  StrCpy $reabrir 0
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/ATUALIZAR" $R1
  IfErrors +2
  StrCpy $espera 60
  ClearErrors
  ${GetOptions} $R0 "/REABRIR" $R1
  IfErrors +2
  StrCpy $reabrir 1
  ClearErrors
FunctionEnd

Function reabrirTelei
  StrCmp $reabrir 1 0 +3
  IfFileExists "$INSTDIR\Telei.exe" 0 +2
  Exec '"$INSTDIR\Telei.exe"'
FunctionEnd

; Se a copia parar no meio, a versao anterior volta ao lugar.
Function .onInstFailed
  IfFileExists "$INSTDIR\Telei.old" 0 +3
  Delete "$INSTDIR\Telei.exe"
  Rename "$INSTDIR\Telei.old" "$INSTDIR\Telei.exe"
  Call reabrirTelei
FunctionEnd

Section
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Telei"
  IfFileExists "$INSTDIR\Telei.exe" 0 install
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  StrCmp $0 "$INSTDIR" 0 conflict
  Delete "$INSTDIR\Telei.old"
  tentar:
  ; O Windows nega a escrita enquanto o programa estiver aberto.
  ClearErrors
  FileOpen $1 "$INSTDIR\Telei.exe" a
  IfErrors ocupado
  FileClose $1
  ClearErrors
  Rename "$INSTDIR\Telei.exe" "$INSTDIR\Telei.old"
  IfErrors ocupado install
  ocupado:
    IntCmp $espera 0 conflict conflict
    IntOp $espera $espera - 1
    Sleep 500
    Goto tentar
  conflict:
    MessageBox MB_OK|MB_ICONEXCLAMATION "Feche o Telei e confira a pasta de instalação antes de continuar." /SD IDOK
    Call reabrirTelei
    SetErrorLevel 2
    Quit
  install:
  SetOutPath "$INSTDIR"
  ClearErrors
  File "${SOURCE}\vcruntime140.dll"
  File "${SOURCE}\Telei.exe"
  IfErrors 0 +2
  Abort
  Delete "$INSTDIR\Telei.old"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Telei.lnk" "$INSTDIR\Telei.exe" "" "$INSTDIR\Telei.exe" 0
  CreateShortcut "$DESKTOP\Telei.lnk" "$INSTDIR\Telei.exe" "" "$INSTDIR\Telei.exe" 0
  WriteRegStr HKCU "${KEY}" "DisplayName" "Telei"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "Telei"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\Telei.exe,0"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
  Call reabrirTelei
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  StrCmp $INSTDIR "$LOCALAPPDATA\Programs\Telei" +2
  Abort
  ClearErrors
  Delete "$INSTDIR\Telei.exe"
  IfErrors 0 +3
  MessageBox MB_OK|MB_ICONEXCLAMATION "Feche o Telei antes de desinstalar." /SD IDOK
  Abort
  Delete "$SMPROGRAMS\Telei.lnk"
  Delete "$DESKTOP\Telei.lnk"
  Delete "$INSTDIR\vcruntime140.dll"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
