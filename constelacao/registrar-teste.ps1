# Windows PowerShell 5.1 ou PowerShell 7. Nao coleta nomes, telas, audio ou rede.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('LAN','Internet')][string]$Rede,
    [Parameter(Mandatory)][ValidateSet('A','B')][string]$Anfitriao,
    [Parameter(Mandatory)][ValidateSet('Monitor','Janela')][string]$Fonte,
    [Parameter(Mandatory)][ValidateSet('Direta','Relay','ND')][string]$Rota,
    [Parameter(Mandatory)][ValidateSet('Boa','Borrada','Travando','Ausente','ND')][string]$Imagem,
    [Parameter(Mandatory)][ValidateSet('Bom','Cortes','Atraso','Ausente','ND')][string]$Audio,
    [Parameter(Mandatory)][ValidateSet('Nenhuma','Convite','Conexao','Aprovacao','Video','Audio','Controle','Queda','Encerramento')][string]$Falha,
    [ValidateRange(0,60000)][int]$RttMs,
    [ValidateRange(0,240)][int]$Fps,
    [ValidateRange(0,60000)][int]$LatenciaVideoMs,
    [ValidateRange(0,1000000)][int]$Kbps,
    [ValidateRange(0,6)][int]$Espectadores = 1,
    [ValidateSet(720,1080,1440)][int]$Resolucao = 720,
    [ValidateSet(30,60)][int]$LimiteFps = 30,
    [ValidateRange(1,100)][int]$LimiteMbps = 4,
    [ValidateRange(1,9999)][int]$Rodada = 1,
    [ValidateRange(0,3600)][int]$AmostraSegundos = 0,
    [string]$Saida = (Join-Path $PSScriptRoot 'resultados.csv')
)

$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'telei-constelacao.exe'
$hash = if (Test-Path -LiteralPath $exe -PathType Leaf) {
    (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
}
$cpu = $mem = $gpu = $null
if ($AmostraSegundos) {
    $app = @(Get-Process -Name 'telei-constelacao' -ErrorAction SilentlyContinue)
    if ($app.Count -ne 1) { throw 'Abra uma unica instancia de telei-constelacao.exe.' }
    $processo = $app[0]
    $inicio = $processo.TotalProcessorTime.TotalSeconds
    $relogio = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $AmostraSegundos
    $processo.Refresh()
    if ($processo.HasExited) { throw 'Telei encerrou durante a amostra.' }
    $uso = $processo.TotalProcessorTime.TotalSeconds - $inicio
    $cpu = [Math]::Round(100 * $uso / $relogio.Elapsed.TotalSeconds / [Environment]::ProcessorCount, 2)
    $mem = [Math]::Round($processo.WorkingSet64 / 1MB, 1)
    # Uso instantaneo do motor mais ocupado, quando o driver expoe contadores.
    try {
        $filtro = "Name LIKE 'pid_$($processo.Id)_%'"
        $motores = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -Filter $filtro |
            Where-Object { $_.Name.StartsWith("pid_$($processo.Id)_") }
        if ($motores) { $gpu = ($motores | Measure-Object UtilizationPercentage -Maximum).Maximum }
    } catch { Write-Warning 'GPU indisponivel. Campo vazio no CSV.' }
}

[pscustomobject]@{
    UTC = [DateTime]::UtcNow.ToString('o')
    PacoteSHA256 = $hash
    Rodada = $Rodada
    Rede = $Rede
    Anfitriao = $Anfitriao
    Fonte = $Fonte
    Resolucao = $Resolucao
    LimiteFps = $LimiteFps
    LimiteMbps = $LimiteMbps
    Espectadores = $Espectadores
    Rota = $Rota
    RttMs = $PSBoundParameters['RttMs']
    Fps = $PSBoundParameters['Fps']
    Kbps = $PSBoundParameters['Kbps']
    LatenciaVideoMs = $PSBoundParameters['LatenciaVideoMs']
    Imagem = $Imagem
    Audio = $Audio
    Falha = $Falha
    AmostraSegundos = $AmostraSegundos
    CpuPct = $cpu
    RamMiB = $mem
    GpuMotorMaxPct = $gpu
} | Export-Csv -LiteralPath $Saida -NoTypeInformation -Append -Encoding UTF8
