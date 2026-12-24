$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$logDirectory = Join-Path $repoRoot "docs/performance"
$logPath = Join-Path $logDirectory "thumbnail-benchmark.log"
New-Item -ItemType Directory -Force -Path $logDirectory | Out-Null
Set-Location $repoRoot

$started = Get-Date
"=== Wust thumbnail benchmark ===" | Tee-Object -FilePath $logPath -Append
"timestamp=$($started.ToString('o'))" | Tee-Object -FilePath $logPath -Append
$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name)
$ramGb = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
"host=$env:COMPUTERNAME os=$([System.Environment]::OSVersion.VersionString)" | Tee-Object -FilePath $logPath -Append
"cpu=$cpu ram_gb=$ramGb build_profile=test" | Tee-Object -FilePath $logPath -Append
"rustc=$(& rustc --version)" | Tee-Object -FilePath $logPath -Append

cargo test -p wust-app thumbnail_decode_benchmark -- --ignored --nocapture 2>&1 |
    Tee-Object -FilePath $logPath -Append
if ($LASTEXITCODE -ne 0) {
    throw "Thumbnail benchmark failed with exit code $LASTEXITCODE"
}
"benchmark_finished=$((Get-Date).ToString('o'))" | Tee-Object -FilePath $logPath -Append
"Log saved to $logPath"
