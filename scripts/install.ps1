$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if ($env:OS -ne 'Windows_NT' -or
    $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw 'Use 64-bit PowerShell on x64 Windows.'
}

$baseUrl = 'https://github.com/bouajilaProg/duxviewer/releases/latest/download'
$package = 'duxviewer-windows-x86_64'
$archiveName = "$package.zip"
$programs = Join-Path $env:LOCALAPPDATA 'Programs'
$appDir = Join-Path $programs 'DuxViewer'
$stage = Join-Path $programs ".duxviewer-install-$([guid]::NewGuid())"
$previous = Join-Path $stage 'previous'
$archive = Join-Path $stage $archiveName
$checksum = Join-Path $stage "$archiveName.sha256"

New-Item -ItemType Directory -Path $stage -Force | Out-Null
try {
    Invoke-WebRequest -UseBasicParsing "$baseUrl/$archiveName" -OutFile $archive
    Invoke-WebRequest -UseBasicParsing "$baseUrl/$archiveName.sha256" -OutFile $checksum
    $expected = ((Get-Content $checksum -Raw).Trim() -split '\s+')[0]
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $expected) {
        throw 'Download checksum mismatch. Rerun the installer to retry.'
    }

    Expand-Archive -LiteralPath $archive -DestinationPath $stage
    $candidate = Join-Path $stage $package
    $exe = Join-Path $candidate 'duxviewer.exe'
    if (!(Test-Path -LiteralPath $exe -PathType Leaf) -or
        !(Test-Path -LiteralPath (Join-Path $candidate 'lib/pdfium.dll') -PathType Leaf)) {
        throw 'The package is missing the application or PDFium.'
    }

    if (!(Test-Path (Join-Path $env:WINDIR 'System32/vcruntime140.dll'))) {
        $runtime = Join-Path $stage 'vc_redist.x64.exe'
        Invoke-WebRequest -UseBasicParsing 'https://aka.ms/vc14/vc_redist.x64.exe' -OutFile $runtime
        $signature = Get-AuthenticodeSignature $runtime
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(?:^|,\s*)O=Microsoft Corporation(?:,|$)') {
            throw 'The Visual C++ runtime installer did not have a valid Microsoft signature.'
        }
        $result = Start-Process -FilePath $runtime -ArgumentList '/install', '/passive', '/norestart' -Verb RunAs -Wait -PassThru
        if ($result.ExitCode -eq 3010) {
            throw 'Restart Windows to finish installing the Visual C++ runtime, then rerun this script.'
        }
        if ($result.ExitCode -notin 0, 1638) {
            throw "Visual C++ runtime installation failed (exit code $($result.ExitCode))."
        }
    }

    & $exe --version
    if ($LASTEXITCODE -ne 0) { throw "DuxViewer failed to start (exit code $LASTEXITCODE)." }

    if (Test-Path -LiteralPath $appDir) {
        Move-Item -LiteralPath $appDir -Destination $previous
    }
    Move-Item -LiteralPath $candidate -Destination $appDir

    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'DuxViewer.lnk'))
    $shortcut.TargetPath = Join-Path $appDir 'duxviewer.exe'
    $shortcut.WorkingDirectory = $appDir
    $shortcut.Save()
    Write-Output 'Installed. Open DuxViewer from the Start menu.'
} finally {
    if ((Test-Path -LiteralPath $previous) -and !(Test-Path -LiteralPath $appDir)) {
        Move-Item -LiteralPath $previous -Destination $appDir
    }
    Remove-Item -LiteralPath $stage -Recurse -Force
}
