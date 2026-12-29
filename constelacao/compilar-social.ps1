# Builds the hosted edition without including a credentials file in the ZIP.
[CmdletBinding()]
param([switch]$SomenteCompilar)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$oldUrl = $env:TELEI_PROJECT_URL
$oldKey = $env:TELEI_PUBLIC_KEY
Push-Location $root
try {
    $file = Join-Path $env:LOCALAPPDATA 'Telei\supabase.env'
    $config = Get-Content -LiteralPath $file -Encoding UTF8 | ConvertFrom-StringData
    if ($config.SUPABASE_URL -cnotmatch '^https://[a-z0-9-]+\.supabase\.co/?$' -or
        $config.SUPABASE_PUBLISHABLE_KEY -cnotmatch '^sb_publishable_[A-Za-z0-9_-]+$') {
        throw 'Confira o endereço do projeto e a chave publicável no arquivo do Telei.'
    }
    $env:TELEI_PROJECT_URL = $config.SUPABASE_URL
    $env:TELEI_PUBLIC_KEY = $config.SUPABASE_PUBLISHABLE_KEY
    cargo build --release --locked --manifest-path constelacao/Cargo.toml --target-dir target
    if ($LASTEXITCODE) {throw 'Compilação interrompida.'}
    if ($SomenteCompilar) {return}
    & "$PSScriptRoot\zip-portatil.ps1" -DiretorioTarget (Join-Path $root 'target')
    # Somente o PC vinculado a esta pasta por instalar-pc.ps1 recebe builds locais.
    & "$PSScriptRoot\instalar-pc.ps1" -AtualizarLocal
} finally {
    $env:TELEI_PROJECT_URL = $oldUrl
    $env:TELEI_PUBLIC_KEY = $oldKey
    Pop-Location
}
