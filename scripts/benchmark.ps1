# Sample an already-running recorder process. No synthetic capture or encoder claims.
param(
    [Parameter(Mandatory=$true)][int]$RecorderPid,
    [ValidateRange(2,3600)][int]$Seconds = 30,
    [ValidateNotNullOrEmpty()][string]$Output = 'screen-studio-benchmark.csv'
)
$ErrorActionPreference = 'Stop'
$resolvedOutput = if ([IO.Path]::IsPathRooted($Output)) {
    [IO.Path]::GetFullPath($Output)
} else {
    [IO.Path]::GetFullPath((Join-Path (Get-Location).ProviderPath $Output))
}
$parentDir = Split-Path -Path $resolvedOutput -Parent
if (-not $parentDir -or -not (Test-Path -LiteralPath $parentDir -PathType Container)) {
    throw "Output parent directory does not exist: $parentDir"
}
if (Test-Path -LiteralPath $resolvedOutput) { throw "Refusing to overwrite $resolvedOutput" }
$p = Get-Process -Id $RecorderPid
$logical = [Environment]::ProcessorCount
$clock = [Diagnostics.Stopwatch]::StartNew()
$lastTime = $clock.Elapsed.TotalSeconds
$lastCpu = $p.TotalProcessorTime.TotalSeconds
$rows = @()
for ($i=0; $i -lt $Seconds; $i++) {
    Start-Sleep -Seconds 1
    try {
        $p.Refresh()
        if ($p.HasExited) { break }
        $now = $clock.Elapsed.TotalSeconds
        $cpu = $p.TotalProcessorTime.TotalSeconds
        $ws = $p.WorkingSet64
        $priv = $p.PrivateMemorySize64
    } catch {
        break
    }
    $dt = $now - $lastTime
    if ($dt -le 0) { continue }
    $rows += [pscustomobject]@{
        ElapsedSeconds = [Math]::Round($now,3)
        CPUPercentOfSystem = [Math]::Round(100*($cpu-$lastCpu)/$dt/$logical,2)
        WorkingSetMiB = [Math]::Round($ws/1MB,2)
        PrivateMemoryMiB = [Math]::Round($priv/1MB,2)
    }
    $lastTime = $now; $lastCpu = $cpu
}
if ($rows.Count -eq 0) { throw 'No samples collected' }
$rows | Export-Csv -LiteralPath $resolvedOutput -NoTypeInformation -NoClobber
$rows | Measure-Object -Property CPUPercentOfSystem,WorkingSetMiB,PrivateMemoryMiB -Average -Maximum
Write-Host "Saved $resolvedOutput. GPU encoder utilization and dropped frames require separate measurement."
