# Gera o instalador da conta atual, sem precisar de acesso de administrador.
[CmdletBinding()]
param([switch]$Instalar,[switch]$AtualizarLocal)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$destino = Join-Path $env:LOCALAPPDATA 'Programs\Telei'
$registro = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Telei'
if ($AtualizarLocal) {
    $app = Get-ItemProperty -LiteralPath $registro -ErrorAction SilentlyContinue
    if ($app.InstallLocation -ne $destino -or $app.LocalBuildRoot -ne $root) {return}
    if (Get-Process -Name Telei -ErrorAction SilentlyContinue | Where-Object Path -eq "$destino\Telei.exe") {
        Write-Warning 'O Telei está aberto. Feche-o e execute instalar-pc.ps1 -AtualizarLocal para atualizar.'
        return
    }
}
$cache = Join-Path $env:LOCALAPPDATA 'electron-builder\Cache'
$compiler = Join-Path $cache 'nsis\nsis-3.0.4.1\makensis.exe'
$editor = Join-Path $cache 'winCodeSign\winCodeSign-2.6.0\rcedit-x64.exe'
if (!(Test-Path -LiteralPath $compiler)) { $compiler = (Get-Command makensis.exe -ErrorAction Stop).Source }
if (!(Test-Path -LiteralPath $editor)) { $editor = (Get-Command rcedit-x64.exe -ErrorAction Stop).Source }
$exe=Join-Path $root 'target\release\telei-constelacao.exe'
# Sem isso, o Telei só entra na conta em PCs que já têm supabase.env.
$conteudo = [IO.File]::ReadAllText($exe, [Text.Encoding]::GetEncoding(28591))
if ($conteudo -cnotmatch 'https://[a-z0-9]{16,}\.supabase\.co') {
    throw 'O executável está sem a configuração da conta. Compile com compilar-social.ps1.'
}
$version=(Select-String -LiteralPath "$PSScriptRoot\Cargo.toml" -Pattern '^version\s*=\s*"([0-9.]+)"').Matches[0].Groups[1].Value
if (!$conteudo.Contains("Telei/$version")) {
    throw "O executável não é da versão $version. A última compilação pode ter falhado."
}
$hash=(Get-FileHash -LiteralPath $exe).Hash
$work = (New-Item -ItemType Directory -Force -Path "$root\target\setup-telei").FullName
$null = New-Item -ItemType Directory -Force -Path "$root\dist"
$setup = "$root\dist\Telei-Setup-$version-$($hash.Substring(0,12)).exe"
Add-Type -AssemblyName System.Drawing
. "$PSScriptRoot\logo.ps1"
$sizes = 16,24,32,48,64,128,256
$ico = [IO.BinaryWriter]::new([IO.File]::Create("$work\Telei.ico"))
try {
    $ico.Write([uint16]0)
    $ico.Write([uint16]1)
    $ico.Write([uint16]$sizes.Count)
    $offset=6+16*$sizes.Count
    foreach ($size in $sizes) {
        New-TeleiLogo $size "$work\$size.png"
        $len=(Get-Item -LiteralPath "$work\$size.png").Length
        $ico.Write([byte]($size%256))
        $ico.Write([byte]($size%256))
        $ico.Write([uint16]0)
        $ico.Write([uint16]1)
        $ico.Write([uint16]32)
        $ico.Write([uint32]$len)
        $ico.Write([uint32]$offset)
        $offset+=$len
    }
    foreach ($size in $sizes) { $ico.Write([IO.File]::ReadAllBytes("$work\$size.png")) }
} finally { $ico.Dispose() }
Copy-Item -LiteralPath $exe -Destination "$work\Telei.exe" -Force
Copy-Item -LiteralPath (& "$PSScriptRoot\runtime.ps1") -Destination $work -Force
& $editor "$work\Telei.exe" --set-icon "$work\Telei.ico" --set-version-string ProductName Telei --set-version-string FileDescription 'Telei · Constelação' --set-file-version "$version.0" --set-product-version "$version.0"
if ($LASTEXITCODE) {throw 'Falha na criação do ícone.'}
& $compiler /V2 /INPUTCHARSET UTF8 "/DSOURCE=$work" "/DOUTPUT=$setup" "/DVERSION=$version" "$PSScriptRoot\telei.nsi"
if ($LASTEXITCODE) {throw 'Falha ao criar o instalador.'}
Write-Output $setup
if ($Instalar -or $AtualizarLocal) {
    if (!(Test-Path -LiteralPath $registro)) {
        foreach ($folder in 'DesktopDirectory','Programs') {
            $shortcut=Join-Path ([Environment]::GetFolderPath($folder)) 'Telei.lnk'
            if(Test-Path -LiteralPath $shortcut) {throw "Já existe um atalho em $shortcut"}
        }
        if(Test-Path -LiteralPath $destino){throw "A pasta $destino já existe."}
    }
    $proc=Start-Process -FilePath $setup -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
    if ($proc.ExitCode -ne 0) {throw "Falha na instalação. Código $($proc.ExitCode)"}
    foreach ($name in 'Telei.exe','vcruntime140.dll') {
        if ((Get-FileHash -LiteralPath "$destino\$name").Hash -ne (Get-FileHash -LiteralPath "$work\$name").Hash) {throw "Falha de integridade em $name"}
    }
    if ((Get-ItemProperty -LiteralPath $registro).InstallLocation -ne $destino){throw 'Registro de instalação ausente.'}
    Set-ItemProperty -LiteralPath $registro -Name LocalBuildRoot -Value $root
    Write-Output "Instalado em $destino"
}
