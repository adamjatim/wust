param(
    [int]$DurationSeconds = 90,
    [int]$IntervalMilliseconds = 1000,
    [string]$ProcessName = "wust-app",
    [string]$OutputPath = ""
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$logDirectory = Join-Path $repoRoot "docs/performance"
New-Item -ItemType Directory -Force -Path $logDirectory | Out-Null
if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $OutputPath = Join-Path $logDirectory "windows-profile-$stamp.csv"
}

$process = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue |
    Sort-Object StartTime -Descending |
    Select-Object -First 1
if ($null -eq $process) {
    throw "Process '$ProcessName' is not running. Start Wust, load a representative library, then run this script."
}

$cpuInfo = Get-CimInstance Win32_Processor | Select-Object -First 1
$systemInfo = Get-CimInstance Win32_ComputerSystem
$logicalProcessors = [math]::Max(1, [int]$systemInfo.NumberOfLogicalProcessors)
$metaPath = [System.IO.Path]::ChangeExtension($OutputPath, ".meta.txt")
@(
    "timestamp=$((Get-Date).ToString('o'))"
    "host=$env:COMPUTERNAME"
    "os=$([System.Environment]::OSVersion.VersionString)"
    "cpu=$($cpuInfo.Name)"
    "logical_processors=$logicalProcessors"
    "ram_gb=$([math]::Round($systemInfo.TotalPhysicalMemory / 1GB, 1))"
    "rustc=$(& rustc --version)"
    "process=$($process.ProcessName) pid=$($process.Id)"
    "duration_seconds=$DurationSeconds interval_ms=$IntervalMilliseconds"
) | Set-Content -Encoding UTF8 -Path $metaPath

$rows = [System.Collections.Generic.List[object]]::new()
$endAt = (Get-Date).AddSeconds($DurationSeconds)
$previousCpu = $process.CPU
while ((Get-Date) -lt $endAt) {
    Start-Sleep -Milliseconds $IntervalMilliseconds
    $process.Refresh()
    if ($process.HasExited) { break }
    $cpu = $process.CPU
    $rows.Add([pscustomobject]@{
        Timestamp = (Get-Date).ToString("o")
        ProcessId = $process.Id
        CpuSecondsTotal = [math]::Round($cpu, 3)
        CpuSecondsDelta = [math]::Round(($cpu - $previousCpu), 3)
        CpuPercentTotal = [math]::Round((($cpu - $previousCpu) / ($IntervalMilliseconds / 1000) / $logicalProcessors) * 100, 2)
        WorkingSetBytes = $process.WorkingSet64
        PrivateBytes = $process.PrivateMemorySize64
        ThreadCount = $process.Threads.Count
        HandleCount = $process.HandleCount
    })
    $previousCpu = $cpu
}
$rows | Export-Csv -NoTypeInformation -Encoding UTF8 -Path $OutputPath
Write-Host "Captured $($rows.Count) samples for PID $($process.Id)."
Write-Host "CSV: $OutputPath"
Write-Host "Metadata: $metaPath"
