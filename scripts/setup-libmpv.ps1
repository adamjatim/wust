param(
    [string]$RuntimeDirectory = (Join-Path $PSScriptRoot "..\vendor\libmpv\windows-x86_64\bin")
)

$ErrorActionPreference = "Stop"
$resolvedDirectory = [System.IO.Path]::GetFullPath($RuntimeDirectory)

Write-Host "Wust libmpv runtime check"
Write-Host "Directory: $resolvedDirectory"

if (-not (Test-Path -LiteralPath $resolvedDirectory -PathType Container)) {
    New-Item -ItemType Directory -Path $resolvedDirectory -Force | Out-Null
    Write-Host ""
    Write-Warning "Runtime directory was missing, so it has been created."
    Write-Host "Copy/extract the complete Windows x86_64 libmpv runtime into:"
    Write-Host "  $resolvedDirectory"
    exit 2
}

$libraryCandidates = @("libmpv-2.dll", "mpv-2.dll")
$library = $null
foreach ($candidate in $libraryCandidates) {
    $candidatePath = Join-Path $resolvedDirectory $candidate
    if (Test-Path -LiteralPath $candidatePath -PathType Leaf) {
        $library = Get-Item -LiteralPath $candidatePath
        break
    }
}

if ($null -eq $library) {
    Write-Host ""
    Write-Error "Neither libmpv-2.dll nor mpv-2.dll was found. Copy the runtime files into the directory above."
    exit 1
}

Write-Host ""
Write-Host "Found library: $($library.Name)"
Write-Host "Size: $($library.Length) bytes"
Write-Host ""
Write-Host "Runtime DLL files:"
$dllFiles = Get-ChildItem -LiteralPath $resolvedDirectory -Filter "*.dll" -File | Sort-Object Name
$dllFiles | Select-Object Name, Length | Format-Table -AutoSize

Write-Host "SHA-256:"
Get-FileHash -LiteralPath $library.FullName -Algorithm SHA256 | Format-List

Write-Host "All DLL hashes (record these for reproducibility):"
$dllFiles | ForEach-Object {
    Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256
} | Format-Table Algorithm, Hash, Path -AutoSize

Write-Host ""
Write-Host "Presence check passed. This does not validate architecture, dependency completeness, codecs, or license compliance."
