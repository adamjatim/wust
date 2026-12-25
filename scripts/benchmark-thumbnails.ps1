param(
    [switch]$Release
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$logDirectory = Join-Path $repoRoot "docs/performance"
$logPath = Join-Path $logDirectory "thumbnail-benchmark.log"
New-Item -ItemType Directory -Force -Path $logDirectory | Out-Null
Set-Location $repoRoot

$buildProfile = if ($Release) { "release" } else { "test" }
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
Write-LogLine "cpu=$cpu ram_gb=$ramGb build_profile=$buildProfile"
Write-LogLine "rustc=$(& rustc --version)"

$tempPrefix = Join-Path ([System.IO.Path]::GetTempPath()) ("wust-benchmark-" + [guid]::NewGuid().ToString("N"))
$stdoutPath = "$tempPrefix.stdout"
$stderrPath = "$tempPrefix.stderr"
$cargoPath = (Get-Command cargo -ErrorAction Stop).Source

try {
    # Start-Process keeps native stderr separate from PowerShell's error stream.
    # This prevents normal Cargo progress output from becoming NativeCommandError
    # when ErrorActionPreference is set to Stop.
    $cargoArguments = @("test")
    if ($Release) {
        $cargoArguments += "--release"
    }
    $cargoArguments += @(
        "-p",
        "wust-app",
        "thumbnail_decode_benchmark",
        "--",
        "--ignored",
        "--nocapture"
    )

    $process = Start-Process -FilePath $cargoPath -ArgumentList $cargoArguments -WorkingDirectory $repoRoot -NoNewWindow -Wait -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath

    if (Test-Path -LiteralPath $stdoutPath) {
        $stdout = [System.IO.File]::ReadAllText($stdoutPath, [System.Text.Encoding]::UTF8)
        foreach ($line in ($stdout -split '\\r?\\n')) {
            if ($line.Length -gt 0) {
                Write-LogLine $line
            }
        }
    }

    if (Test-Path -LiteralPath $stderrPath) {
        $stderr = [System.IO.File]::ReadAllText($stderrPath, [System.Text.Encoding]::UTF8)
        foreach ($line in ($stderr -split '\\r?\\n')) {
            if ($line.Length -gt 0) {
                Write-LogLine "[stderr] $line"
            }
        }
    }

    if ($process.ExitCode -ne 0) {
        throw "Thumbnail benchmark failed with exit code $($process.ExitCode)"
    }
}
finally {
    Remove-Item -LiteralPath $stdoutPath, $stderrPath -Force -ErrorAction SilentlyContinue
}

Write-LogLine "benchmark_finished=$((Get-Date).ToString('o'))"
Write-Host "Log saved to $logPath"
