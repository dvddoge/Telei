Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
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

; Conta em que passo parou, para nao depender de adivinhar no PC de outra pessoa.
!macro anotar TEXTO
  CreateDirectory "$LOCALAPPDATA\Telei"
  FileOpen $9 "$LOCALAPPDATA\Telei\instalador.log" a
  FileSeek $9 0 END
  FileWrite $9 "${VERSION} ${TEXTO}$\r$\n"
  FileClose $9
  ClearErrors
!macroend
!define anotar "!insertmacro anotar"

; Se a copia parar no meio, a versao anterior volta ao lugar.
Function .onInstFailed
  ${If} ${FileExists} "$INSTDIR\Telei.old"
    Delete "$INSTDIR\Telei.exe"
    Rename "$INSTDIR\Telei.old" "$INSTDIR\Telei.exe"
  ${EndIf}
  ${IfNot} ${FileExists} "$INSTDIR\vcruntime140.dll"
    Rename "$INSTDIR\vcruntime140.old" "$INSTDIR\vcruntime140.dll"
  ${EndIf}
  Call reabrirTelei
FunctionEnd

Section
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Telei"
  ${If} ${FileExists} "$INSTDIR\Telei.exe"
    Delete "$INSTDIR\Telei.old"
    ${Do}
      ; O Windows nega a escrita enquanto o programa estiver aberto.
      ClearErrors
      FileOpen $1 "$INSTDIR\Telei.exe" a
      ${IfNot} ${Errors}
        FileClose $1
        Rename "$INSTDIR\Telei.exe" "$INSTDIR\Telei.old"
        ${IfNot} ${Errors}
          ${ExitDo}
        ${EndIf}
      ${EndIf}
      ${If} $espera < 1
        ${anotar} "Telei.exe ocupado"
        MessageBox MB_OK|MB_ICONEXCLAMATION "Feche o Telei antes de continuar." /SD IDOK
        Call reabrirTelei
        SetErrorLevel 2
        Quit
      ${EndIf}
      IntOp $espera $espera - 1
      Sleep 500
    ${Loop}
  ${EndIf}
  SetOutPath "$INSTDIR"
  ; O Windows solta a DLL um pouco depois do Telei.exe. Ela pode mudar de nome
  ; mesmo em uso e, se nem isso der, a que ja esta la continua servindo.
  Delete "$INSTDIR\vcruntime140.old"
  Rename "$INSTDIR\vcruntime140.dll" "$INSTDIR\vcruntime140.old"
  SetOverwrite try
  File "${SOURCE}\vcruntime140.dll"
  SetOverwrite on
  ${IfNot} ${FileExists} "$INSTDIR\vcruntime140.dll"
    ${anotar} "vcruntime140.dll nao foi gravada"
    Abort
  ${EndIf}
  ; Um antivirus pode segurar o arquivo por um instante.
  StrCpy $2 0
  ${Do}
    ClearErrors
    File "${SOURCE}\Telei.exe"
    ${IfNot} ${Errors}
      ${ExitDo}
    ${EndIf}
    IntOp $2 $2 + 1
    ${If} $2 > 10
      ${anotar} "Telei.exe nao foi gravado"
      Abort
    ${EndIf}
    Sleep 500
  ${Loop}
  Delete "$INSTDIR\Telei.old"
  Delete "$INSTDIR\vcruntime140.old"
  ${anotar} "instalado"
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
  Delete "$INSTDIR\vcruntime140.old"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
