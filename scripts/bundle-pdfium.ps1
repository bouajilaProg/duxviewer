$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location (Join-Path $PSScriptRoot '..')
if (-not $IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'This script supports Windows x64 only. Run with PowerShell 7.'
}
$version = '8179'
$checksum = '836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6'
$temp = Join-Path ([System.IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $temp | Out-Null
try {
    $archive = Join-Path $temp 'pdfium.tgz'
    Invoke-WebRequest "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/$version/pdfium-win-x64.tgz" -OutFile $archive
    if ((Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $checksum) {
        throw 'PDFium SHA-256 checksum mismatch'
    }
    New-Item -ItemType Directory -Force 'vendor/pdfium' | Out-Null
    tar -xzf $archive -C vendor/pdfium
    if ($LASTEXITCODE -ne 0) { throw 'Cannot extract PDFium' }
    if (-not (Test-Path 'vendor/pdfium/bin/pdfium.dll')) { throw 'PDFium DLL missing' }
    # Match the application's development library search path.
    New-Item -ItemType Directory -Force 'vendor/pdfium/lib' | Out-Null
    Copy-Item 'vendor/pdfium/bin/pdfium.dll' 'vendor/pdfium/lib/pdfium.dll' -Force
} finally {
    Remove-Item $temp -Recurse -Force
}
Write-Output "Prepared PDFium $version (verified SHA-256)"
