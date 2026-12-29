# Publica no GitHub a versão de Cargo.toml. O Telei instalado encontra essa versão sozinho.
#   .\constelacao\publicar.ps1 -Notas novidades.md
[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'High')]
param([Parameter(Mandatory)][string]$Notas)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$repo = 'dvddoge/Telei'
$notes = (Resolve-Path -LiteralPath $Notas).Path
$version = (Select-String -LiteralPath "$PSScriptRoot\Cargo.toml" -Pattern '^version\s*=\s*"(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
$tag = "v$version"
Push-Location $root
try {
    # O instalador precisa corresponder ao código que está no GitHub.
    if (git status --porcelain -- src design constelacao Cargo.toml Cargo.lock) { throw 'Há alterações sem commit.' }
    git fetch --quiet origin main
    if ($LASTEXITCODE) { throw 'Não foi possível consultar o GitHub.' }
    $commit = git rev-parse HEAD
    if ($commit -ne (git rev-parse origin/main)) { throw 'Envie os commits ao main antes de publicar.' }
    $tags = @(gh release list -R $repo -L 100 --json tagName --jq '.[].tagName')
    if ($LASTEXITCODE) { throw 'Entre no GitHub com gh auth login.' }
    $last = $tags | Where-Object { $_ -match '^v\d+\.\d+\.\d+$' } | ForEach-Object { [version]$_.Substring(1) } | Sort-Object | Select-Object -Last 1
    if ($last -and [version]$version -le $last) { throw "Aumente a versão em Cargo.toml. A última publicada é $last." }

    & "$PSScriptRoot\compilar-social.ps1" -SomenteCompilar
    $built = & "$PSScriptRoot\instalar-pc.ps1" | Select-Object -Last 1
    $setup = Join-Path $root "dist\Telei-Setup-$version.exe"
    Copy-Item -LiteralPath $built -Destination $setup -Force
    $hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
    Write-Host "$setup`nSHA-256 $hash"
    if (!$PSCmdlet.ShouldProcess("$repo $tag", 'Publicar para todos')) { return }

    # O rascunho só aparece para todos depois de conferido.
    gh release create $tag $setup -R $repo --title "Telei $version" --notes-file $notes --target $commit --draft
    if ($LASTEXITCODE) { throw 'Falha ao enviar o instalador.' }
    $sent = gh release view $tag -R $repo --json assets --jq '.assets[0].digest'
    if ($sent -ne "sha256:$hash") { throw "O arquivo enviado não confere. Apague o rascunho $tag no GitHub." }
    gh release edit $tag -R $repo --draft=false --latest
    if ($LASTEXITCODE) { throw 'O rascunho foi enviado, mas não publicado.' }
} finally {
    Pop-Location
}
