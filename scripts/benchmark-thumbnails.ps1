$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$logDirectory = Join-Path $repoRoot "docs/performance"
$logPath = Join-Path $logDirectory "thumbnail-benchmark.log"
New-Item -ItemType Directory -Force -Path $logDirectory | Out-Null
Set-Location $repoRoot

$utf8NoBom = [System.Text.UTF8Encoding]::new($false)
function Write-LogLine([string]$Line) {
    Write-Host $Line
    [System.IO.File]::AppendAllText($logPath, $Line + [Environment]::NewLine, $utf8NoBom)
}

$started = Get-Date
Write-LogLine "=== Wust thumbnail benchmark ==="
Write-LogLine "timestamp=$($started.ToString('o'))"
$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name).Trim()
$ramGb = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
Write-LogLine "host=$env:COMPUTERNAME os=$([System.Environment]::OSVersion.VersionString)"
Write-LogLine "cpu=$cpu ram_gb=$ramGb build_profile=test"
Write-LogLine "rustc=$(& rustc --version)"

$benchmarkOutput = & cargo test -p wust-app thumbnail_decode_benchmark -- --ignored --nocapture 2>&1
$benchmarkExitCode = $LASTEXITCODE
foreach ($line in $benchmarkOutput) {
    Write-LogLine $line.ToString()
}
if ($benchmarkExitCode -ne 0) {
    throw "Thumbnail benchmark failed with exit code $benchmarkExitCode"
}
Write-LogLine "benchmark_finished=$((Get-Date).ToString('o'))"
Write-Host "Log saved to $logPath"
