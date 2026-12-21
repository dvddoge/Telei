# Empacota o EXE release produzido por empacotar.ps1. Exige o SDK do Windows.
[CmdletBinding()]
param(
    [uri]$BaseUri = 'https://example.invalid/telei/',
    [ValidatePattern('^[0-9a-fA-F]{40}$')][string]$Certificado,
    [uri]$CarimboUri
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root 'dist'
$exe = Join-Path $root 'target\release\telei-constelacao.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Execute empacotar.ps1 primeiro.' }
if (-not $BaseUri.IsAbsoluteUri -or $BaseUri.Scheme -ne 'https' -or $BaseUri.UserInfo -or
    $BaseUri.Query -or $BaseUri.Fragment -or -not $BaseUri.AbsolutePath.EndsWith('/')) {
    throw 'Use uma pasta HTTPS terminada em /, sem credenciais, query ou fragmento.'
}
$publisher = 'CN=Telei'
if ($Certificado) {
    if ($BaseUri.Host -like '*.invalid') { throw 'Defina o endereco HTTPS para atualizacoes.' }
    $cert = Get-Item -LiteralPath "Cert:\CurrentUser\My\$Certificado"
    if (-not $cert.HasPrivateKey) { throw 'O certificado precisa de chave privada.' }
    $publisher = $cert.Subject
}
$toml = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'Cargo.toml') -Raw
if ($toml -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"\s*$') {
    throw 'Use uma versao Cargo numerica de tres componentes.'
}
$version = "1.$($Matches[1])"
if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -cne "v$($Matches[1])") {
    throw 'A tag vX.Y.Z deve corresponder a versao da Constelacao.'
}
$pf = [Environment]::GetFolderPath('ProgramFilesX86')
$sdk = Get-ChildItem -Path "$pf\Windows Kits\10\bin\10.*\x64\makeappx.exe" |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
if (-not $sdk) { throw 'Instale o SDK do Windows com MakeAppx x64.' }
$vs = & "$pf\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Instale as ferramentas C++ x64 do Visual Studio.' }
$crt = Get-ChildItem -Path "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\vcruntime140.dll" |
    Sort-Object { $_.VersionInfo.FileVersionRaw } -Descending | Select-Object -First 1
if (-not $crt) { throw 'Instale os arquivos redistribuiveis x64 do Visual Studio.' }

# Mesma geometria de window_icon em src/paint.rs, nas dimensoes exigidas pelo MSIX.
function New-TeleiLogo([int]$Size, [string]$Path) {
    $image = [Drawing.Bitmap]::new($Size, $Size)
    try {
        for ($j = 0; $j -lt $Size; $j++) {
            $y = (($j + 0.5) / $Size - 0.5) * 96 / 1.8
            for ($i = 0; $i -lt $Size; $i++) {
                $x = (($i + 0.5) / $Size - 0.5) * 96 / 1.8 + 18 + $y * 0.355
                $color = if ($x -ge 10 -and $x -lt 23 -and [Math]::Abs($y) -lt 16) {
                    $t = ($y + 16) / 32
                    [Drawing.Color]::FromArgb((248 - 128*$t), (247 - 179*$t), (255 - 8*$t))
                } elseif ($x -ge -1 -and $x -lt 9 -and $y -ge -6 -and $y -lt 8) {
                    [Drawing.Color]::FromArgb(146, 102, 255)
                } elseif ($x -ge 25 -and $x -lt 36 -and $y -ge -12 -and $y -lt 3) {
                    [Drawing.Color]::FromArgb(215, 201, 255)
                } else {
                    [Drawing.Color]::FromArgb(14, 12, 22)
                }
                $image.SetPixel($i, $j, $color)
            }
        }
        $image.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $image.Dispose() }
}

$null = New-Item -ItemType Directory -Force -Path $dist
$id = [Guid]::NewGuid().ToString('N')
$work = (New-Item -ItemType Directory -Path (Join-Path $dist $id)).FullName
$pkg = "Telei-$version-x64.msix"
if (-not $Certificado) { $pkg = "Telei-$version-x64-sem-assinatura.msix" }
$msix = Join-Path $work $pkg
$feed = if ($Certificado) { 'Telei.appinstaller' } else { 'Telei-teste.appinstaller' }
try {
    $stage = (New-Item -ItemType Directory -Path "$work\app").FullName
    Copy-Item -LiteralPath $exe, $crt.FullName -Destination $stage
    Add-Type -AssemblyName System.Drawing
    foreach ($size in 44, 50, 150) { New-TeleiLogo $size "$stage\Logo$size.png" }

    [xml]$manifest = @"
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap rescap">
  <Identity Name="Telei.Constelacao" Version="$version" ProcessorArchitecture="x64" Publisher="" />
  <Properties>
    <DisplayName>Telei</DisplayName>
    <PublisherDisplayName>Telei</PublisherDisplayName>
    <Logo>Logo50.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.22621.0" />
  </Dependencies>
  <Resources><Resource Language="pt-BR" /></Resources>
  <Applications>
    <Application Id="Telei" Executable="telei-constelacao.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="Telei" Description="Telei - Constelacao" BackgroundColor="#0e0c16"
                          Square44x44Logo="Logo44.png" Square150x150Logo="Logo150.png" />
    </Application>
  </Applications>
  <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
"@
    $manifest.Package.Identity.Publisher = $publisher
    $manifest.Save("$stage\AppxManifest.xml")
    & $sdk.FullName pack /d $stage /p $msix /h SHA256 /o
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao gerar o MSIX.' }
    if ($Certificado) {
        $sign = Join-Path $sdk.DirectoryName 'signtool.exe'
        $ts = @()
        if ($CarimboUri) { $ts = @('/tr', $CarimboUri.AbsoluteUri, '/td', 'SHA256') }
        & $sign sign /sha1 $Certificado /fd SHA256 @ts $msix
        if ($LASTEXITCODE -ne 0) { throw 'Falha na assinatura.' }
        & $sign verify /pa $msix
        if ($LASTEXITCODE -ne 0) { throw 'Assinatura nao verificada.' }
    }
    & $sdk.FullName unpack /p $msix /d "$work\check" /o
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao verificar o MSIX.' }
    foreach ($source in Get-ChildItem -LiteralPath $stage -File) {
        $copy = Join-Path "$work\check" $source.Name
        if ((Get-FileHash -LiteralPath $copy).Hash -ne (Get-FileHash -LiteralPath $source.FullName).Hash) {
            throw "Falha de integridade no MSIX ($($source.Name))."
        }
    }

    [xml]$installer = @"
<AppInstaller xmlns="http://schemas.microsoft.com/appx/appinstaller/2018" Version="$version" Uri="">
  <MainPackage Name="Telei.Constelacao" Version="$version" ProcessorArchitecture="x64" Publisher="" Uri="" />
  <UpdateSettings>
    <OnLaunch HoursBetweenUpdateChecks="0" />
    <AutomaticBackgroundTask />
  </UpdateSettings>
</AppInstaller>
"@
    $installer.AppInstaller.Uri = [uri]::new($BaseUri, $feed).AbsoluteUri
    $installer.AppInstaller.MainPackage.Uri = [uri]::new($BaseUri, $pkg).AbsoluteUri
    $installer.AppInstaller.MainPackage.Publisher = $publisher
    $installer.Save("$work\$feed")
    [xml]$packed = Get-Content -LiteralPath "$work\check\AppxManifest.xml" -Raw -Encoding UTF8
    [xml]$descriptor = Get-Content -LiteralPath "$work\$feed" -Raw -Encoding UTF8
    foreach ($attr in 'Name','Publisher','Version','ProcessorArchitecture') {
        if ($packed.Package.Identity.$attr -cne $descriptor.AppInstaller.MainPackage.$attr) {
            throw "Identidade divergente no descritor ($attr)."
        }
    }
    Copy-Item -LiteralPath $msix, "$work\$feed" -Destination $dist -Force
    Write-Output "Pacote e descritor verificados em $dist ($pkg, $feed)."
    if (-not $Certificado) { Write-Warning 'Apenas validacao. Assine e publique antes de distribuir.' }
} finally {
    $resolved = (Resolve-Path -LiteralPath $work).Path
    if ($resolved -eq (Join-Path (Resolve-Path -LiteralPath $dist).Path $id)) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
