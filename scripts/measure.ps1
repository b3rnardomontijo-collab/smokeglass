#Requires -Version 5.1
<#
.EXAMPLE
.\scripts\measure.ps1 -Scenario SemIPad
Repita com ComIPad e Atalhos. Em Atalhos, anote a latencia exibida em Ajustes.
.EXAMPLE
.\scripts\measure.ps1 -WithoutService .\sem.csv -WithService .\com.csv
Use duas capturas PresentMon da mesma cena, mesmo jogo e mesma duracao.
O CSV deve conter uma unica cadeia de apresentacao e MsBetweenPresents.
#>
[CmdletBinding(DefaultParameterSetName='Sample')]
param(
    [Parameter(Mandatory,ParameterSetName='Sample')]
    [ValidateSet('SemIPad','ComIPad','Atalhos')][string]$Scenario,
    [Parameter(ParameterSetName='Sample')][ValidateRange(1,3600)][int]$Seconds = 300,
    [Parameter(ParameterSetName='Compare',Mandatory)][string]$WithoutService,
    [Parameter(ParameterSetName='Compare',Mandatory)][string]$WithService,
    [string]$OutputDirectory = (Join-Path (Split-Path -Parent $PSScriptRoot) 'medicoes')
)
$ErrorActionPreference = 'Stop'
$csvOptions = @{ Encoding = 'UTF8' }
if ($PSVersionTable.PSVersion.Major -lt 6) { $csvOptions.NoTypeInformation = $true }
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
[void][IO.Directory]::CreateDirectory($OutputDirectory)

function Get-FrameStatistics([string]$File, [string]$Label) {
    $frames = [Collections.Generic.List[double]]::new()
    $streams = @{}
    Import-Csv -LiteralPath $File | ForEach-Object {
        $key = "$($_.Application)/$($_.ProcessID)/$($_.SwapChainAddress)"
        $streams[$key] = $true
        if ($streams.Count -gt 1) { throw "Filtre o CSV para um jogo e uma unica SwapChainAddress: $File" }
        $duration = 0.0
        if (![double]::TryParse($_.MsBetweenPresents, [Globalization.NumberStyles]::Float,
            [Globalization.CultureInfo]::InvariantCulture, [ref]$duration) -or
            [double]::IsNaN($duration) -or [double]::IsInfinity($duration) -or $duration -lt 0) {
            throw "Esperado CSV com virgulas e coluna MsBetweenPresents em milissegundos: $File"
        }
        if ($duration -gt 0) { $frames.Add($duration) }
    }
    if ($frames.Count -lt 100) { throw "Necessarios pelo menos 100 intervalos validos: $File" }
    $frames.Sort()
    $count = [int][math]::Ceiling($frames.Count / 100.0)
    $slow = $frames.GetRange($frames.Count - $count, $count)
    [pscustomobject]@{
        Servico = $Label
        Intervalos = $frames.Count
        FPS = [math]::Round(1000 / ($frames | Measure-Object -Average).Average, 2)
        Low1Pct = [math]::Round(1000 / ($slow | Measure-Object -Average).Average, 2)
    }
}

if ($PSCmdlet.ParameterSetName -eq 'Compare') {
    $stats = @(Get-FrameStatistics $WithoutService 'Desligado'
               Get-FrameStatistics $WithService 'Ligado')
    $file = Join-Path $OutputDirectory "FPS-$stamp.csv"
    $stats | Export-Csv -LiteralPath $file @csvOptions
    $stats | Format-Table
    Write-Host "1% low = 1000 / media em ms do 1% de intervalos mais lentos. Arquivo: $file"
    return
}

$instances = @(Get-Process -Name SmokeGlass -ErrorAction SilentlyContinue)
if ($instances.Count -ne 1) { throw 'Abra uma unica instancia do SmokeGlass.exe antes de medir.' }
$app = $instances[0]
$file = Join-Path $OutputDirectory "$Scenario-$stamp.csv"
$cores = [Environment]::ProcessorCount
Write-Host "$Scenario | PID $($app.Id) | $Seconds s | $cores processadores logicos"
if ($Scenario -eq 'Atalhos') { Write-Host 'Use os atalhos e confira a latencia do ultimo comando em Ajustes.' }
$app.Refresh()
$initialCpu = $lastCpu = $app.TotalProcessorTime.TotalSeconds
$lastTime = 0.0
$timer = [Diagnostics.Stopwatch]::StartNew()
$samples = for ($i = 1; $i -le $Seconds; $i++) {
    $wait = [int][math]::Ceiling(1000 * $i - $timer.Elapsed.TotalMilliseconds)
    if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
    $app.Refresh()
    if ($app.HasExited) { throw 'O Smoke Glass foi encerrado antes do fim da medicao.' }
    $cpu = $app.TotalProcessorTime.TotalSeconds
    $now = $timer.Elapsed.TotalSeconds
    [pscustomobject]@{
        Cenario = $Scenario
        UTC = [datetime]::UtcNow.ToString('o')
        Segundos = [math]::Round($now, 3)
        CPU_pct = [math]::Round(100 * ($cpu - $lastCpu) / ($now - $lastTime) / $cores, 4)
        Privada_bytes = $app.PrivateMemorySize64
    }
    $lastCpu = $cpu
    $lastTime = $now
    if ($now -ge $Seconds) { break }
}
$samples | Export-Csv -LiteralPath $file @csvOptions
$memory = $samples | Measure-Object -Property Privada_bytes -Average -Maximum
[pscustomobject]@{
    Cenario = $Scenario
    CPU_media_pct = [math]::Round(100 * ($lastCpu - $initialCpu) / $lastTime / $cores, 4)
    Privada_media_MB = [math]::Round($memory.Average / 1000000, 2)
    Privada_pico_MB = [math]::Round($memory.Maximum / 1000000, 2)
    Arquivo = $file
}
