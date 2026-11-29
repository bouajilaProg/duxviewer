$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location (Join-Path $PSScriptRoot '..')
& "$PSScriptRoot/bundle-pdfium.ps1"
cargo build --locked --release
if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
$package = 'dist/duxviewer-windows-x86_64'
if (Test-Path $package) { Remove-Item $package -Recurse -Force }
New-Item -ItemType Directory -Force "$package/lib", "$package/licenses/pdfium", "$package/assets" | Out-Null
Copy-Item 'target/release/duxviewer.exe' "$package/duxviewer.exe"
Copy-Item 'vendor/pdfium/lib/pdfium.dll' "$package/lib/pdfium.dll"
Copy-Item 'vendor/pdfium/licenses/*' "$package/licenses/pdfium" -Recurse
Copy-Item 'vendor/pdfium/LICENSE' "$package/licenses/pdfium/LICENSE"
Copy-Item README.md, LICENSE, CONTRIBUTING.md, TODO.md, DESIGN.md $package
Copy-Item docs "$package/docs" -Recurse
Copy-Item 'assets/duck.svg' "$package/assets/duck.svg"
$metadata = cargo metadata --locked --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
$metadata | Set-Content 'dist/dependency-metadata.json' -Encoding utf8
python scripts/collect-licenses.py dist/dependency-metadata.json "$package/licenses"
if ($LASTEXITCODE -ne 0) { throw 'License collection failed' }
$archive = "$package.zip"
Compress-Archive -Path $package -DestinationPath $archive -Force
$hash = (Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $(Split-Path $archive -Leaf)" | Set-Content "$archive.sha256" -Encoding ascii
Write-Output "Package: $archive"
