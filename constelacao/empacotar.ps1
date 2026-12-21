# Execute com PowerShell a partir de qualquer pasta.
param([switch]$SemCompilar)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
$target = Join-Path $root 'target'
$dist = Join-Path $root 'dist'
$guide = Join-Path $PSScriptRoot 'TESTE-DOIS-PCS.txt'
$logger = Join-Path $PSScriptRoot 'registrar-teste.ps1'

if (-not ((rustc -vV) -match '^host: x86_64-pc-windows-msvc$')) {
    throw 'Use Rust MSVC para Windows x64.'
}

if (-not $SemCompilar) {
    cargo build --release --locked --manifest-path $manifest --target-dir $target --bin telei-constelacao
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao compilar o Telei.' }
}

$exe = Join-Path $target 'release\telei-constelacao.exe'
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash
$null = New-Item -ItemType Directory -Force -Path $dist
$zip = Join-Path $dist ("Telei-Windows-x64-" + $hash.Substring(0, 12) + ".zip")
$runtime = & "$PSScriptRoot\runtime.ps1"
$files = @($exe, $runtime, $guide, $logger)
Compress-Archive -LiteralPath $files -DestinationPath $zip -Force

Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::OpenRead($zip)
try {
    if ($archive.Entries.Count -ne $files.Count) { throw 'Conteudo inesperado no pacote.' }
    foreach ($file in $files) {
        $entry = $archive.GetEntry([IO.Path]::GetFileName($file))
        if ($null -eq $entry) { throw "Arquivo ausente no ZIP ($file)." }
        $stream = $entry.Open()
        try {
            $packed = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash
            if ($packed -ne (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash) {
                throw "Falha de integridade ($file)."
            }
        } finally {
            $stream.Dispose()
        }
    }
} finally {
    $archive.Dispose()
}
Write-Output "Pacote verificado em $zip"
Write-Output "SHA-256 do executavel $hash"
