# PowerShell 7 e FFmpeg. Apenas fontes geradas, sem abrir dispositivos.
[CmdletBinding()]
param(
    [ValidateRange(2,60)][int]$Segundos = 5,
    [string]$Saida = (Join-Path $PSScriptRoot '..\target\codecs.csv')
)
$ErrorActionPreference = 'Stop'
$ffmpeg = (Get-Command ffmpeg -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$work = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ("telei-codecs-" + [guid]::NewGuid().ToString('N')))
$rows = [Collections.Generic.List[object]]::new()
$common = @('-nostdin','-hide_banner','-nostats','-y')
function Measure-TeleiCodec([string]$Codec, [string]$Fonte, [string[]]$Opcoes, [switch]$Audio) {
    $ext = if ($Audio) { 'ogg' } else { 'mp4' }
    $file = Join-Path $work.FullName "$Codec.$ext"
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $encode = & $ffmpeg @common -loglevel error -f lavfi -i $Fonte @Opcoes $file 2>&1
    $timer.Stop()
    $ok = $LASTEXITCODE -eq 0
    $quality = $kbps = $speed = $null
    if ($ok) {
        $speed = [Math]::Round($Segundos / $timer.Elapsed.TotalSeconds, 2)
        $kbps = [Math]::Round((Get-Item -LiteralPath $file).Length * 8 / $Segundos / 1000, 1)
        $filter = if ($Audio) { '[0:a][1:a]asdr' } else { '[0:v][1:v]psnr' }
        $report = & $ffmpeg @common -f lavfi -i $Fonte -i $file -filter_complex $filter -f null - 2>&1
        $ok = $LASTEXITCODE -eq 0
        $pattern = if ($Audio) { 'SDR ch0: ([-0-9.]+)' } else { 'average:([0-9.]+)' }
        if (($report -join " ") -match $pattern) {
            $quality = $Matches[1]
        } else {
            $ok = $false
            $encode = $report
        }
    }
    if (-not $ok) { Write-Warning "$Codec - $($encode | Select-Object -First 2)" }
    $rows.Add([pscustomobject]@{
        Codec=$Codec
        Segundos=$Segundos
        Verificado=$ok
        VelocidadeX=$speed
        KbpsComContainer=$kbps
        PSNRdB=if (-not $Audio) { $quality }
        SDRdB=if ($Audio) { $quality }
    })
}
try {
    $scene = "testsrc2=size=1920x1080:rate=60:duration=$Segundos"
    foreach ($codec in 'h264_mf','h264_amf','h264_nvenc','h264_qsv') {
        $options = @('-pix_fmt','nv12','-c:v',$codec,'-b:v','12M','-g','60','-bf','0')
        if ($codec -eq 'h264_mf') { $options += @('-hw_encoding','0') }
        Measure-TeleiCodec $codec $scene $options
    }
    $audio = "aevalsrc=0.3*sin(2*PI*220*t)+0.15*sin(2*PI*880*t)+0.1*sin(2*PI*330*t)*sin(2*PI*4*t):s=48000:d=$Segundos,pan=stereo|c0=c0|c1=c0"
    Measure-TeleiCodec 'libopus' $audio @('-c:a','libopus','-b:a','96k','-frame_duration','20','-vbr','off') -Audio
    $parent = Split-Path -Parent $Saida
    if ($parent) { $null = New-Item -ItemType Directory -Path $parent -Force }
    $rows | Export-Csv -NoTypeInformation -LiteralPath $Saida -Encoding utf8
    $rows
    if (-not $rows[0].Verificado -or -not $rows[-1].Verificado) {
        throw 'Verifique o suporte a h264_mf, libopus, psnr e asdr no FFmpeg.'
    }
} finally {
    foreach ($file in $work.GetFiles()) { Remove-Item -LiteralPath $file.FullName -Force }
    $work.Delete()
}
