[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LibraryPath,

    [Parameter(Mandatory = $true)]
    [string[]]$MediaPath,

    [ValidateRange(1, 3600)]
    [int]$RuntimeSeconds = 15
)

$ErrorActionPreference = "Stop"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Cargo was not found. Install Rust using rustup, then reopen PowerShell."
}

$resolvedLibrary = (Resolve-Path -LiteralPath $LibraryPath).Path
if ([Environment]::Is64BitOperatingSystem -and -not [Environment]::Is64BitProcess) {
    throw "This PowerShell process is 32-bit. Use 64-bit PowerShell for the Windows x64 libmpv build."
}

$env:WUST_LIBMPV_PATH = $resolvedLibrary
$libraryDirectory = Split-Path -Parent $resolvedLibrary
$env:PATH = "$libraryDirectory;$env:PATH"
$libraryHash = (Get-FileHash -LiteralPath $resolvedLibrary -Algorithm SHA256).Hash

Write-Host "libmpv path : $resolvedLibrary"
Write-Host "libmpv SHA256: $libraryHash"
Write-Host "Runtime     : $RuntimeSeconds seconds per media file"
Write-Host ""

foreach ($path in $MediaPath) {
    $resolvedMedia = (Resolve-Path -LiteralPath $path).Path
    $mediaHash = (Get-FileHash -LiteralPath $resolvedMedia -Algorithm SHA256).Hash

    Write-Host "============================================================"
    Write-Host "Media       : $resolvedMedia"
    Write-Host "Media SHA256: $mediaHash"
    Write-Host "============================================================"

    & cargo run --manifest-path experiments/libmpv-poc/Cargo.toml --release -- $resolvedMedia --runtime-seconds $RuntimeSeconds
    if ($LASTEXITCODE -ne 0) {
        throw "libmpv PoC failed for '$resolvedMedia' (exit code $LASTEXITCODE)."
    }
}

Write-Host ""
Write-Host "All supplied media files passed the libmpv load smoke test."
