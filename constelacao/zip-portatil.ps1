# Empacota o binário release indicado sem iniciá-lo nem executar a rotina de QA.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$DiretorioTarget)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Get-Item -LiteralPath (Join-Path $DiretorioTarget 'release\telei-constelacao.exe')
$runtime = & "$PSScriptRoot\runtime.ps1"
$guide = Join-Path $PSScriptRoot 'LEIA-ME.txt'
$version = (Select-String -LiteralPath "$PSScriptRoot\Cargo.toml" -Pattern '^version\s*=\s*"([0-9.]+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value
$dist = Join-Path $root 'dist\portatil'
$null = New-Item -ItemType Directory -Force -Path $dist
$build = (Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256).Hash.Substring(0,12)
$zip = Join-Path $dist "Telei-Constelacao-$version-Windows-x64-$build.zip"

# Lista fechada para manter configurações locais e dados do usuário fora do ZIP.
Compress-Archive -LiteralPath @($exe.FullName, $runtime, $guide) -DestinationPath $zip -ErrorAction Stop
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
"$hash  $([IO.Path]::GetFileName($zip))" | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
Write-Output $zip
Write-Output "SHA-256 $hash"
