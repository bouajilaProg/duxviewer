param(
    [switch]$Yes,
    [switch]$Shortcut,
    [string]$ArchivePath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$ProgressPreference = 'SilentlyContinue'

function Write-Step([string]$Message) {
    if ($env:NO_COLOR -or [Console]::IsOutputRedirected) {
        Write-Host "[DuxViewer] $Message"
    } else {
        Write-Host '[DuxViewer] ' -ForegroundColor Yellow -NoNewline
        Write-Host $Message
    }
}

function Confirm-Choice([string]$Prompt) {
    if ([Console]::IsInputRedirected) { return $false }
    return (Read-Host "$Prompt [y/N]") -match '^(y|yes)$'
}

function Get-AppVersion([string]$Executable) {
    $version = & $Executable --version
    if ($LASTEXITCODE -ne 0) { throw "DuxViewer failed to start (exit code $LASTEXITCODE)." }
    return ($version | Select-Object -Last 1)
}

if ($env:OS -ne 'Windows_NT' -or
    $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw 'Use 64-bit PowerShell on x64 Windows.'
}

Write-Step 'Checking platform and install location.'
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
    $downloaded = Join-Path $env:USERPROFILE "Downloads/$archiveName"
    if (!$ArchivePath -and !$Yes -and (Test-Path -LiteralPath $downloaded -PathType Leaf) -and
        (Test-Path -LiteralPath "$downloaded.sha256" -PathType Leaf) -and
        (Confirm-Choice "Use the package found at $downloaded?")) {
        $ArchivePath = $downloaded
    }

    if ($ArchivePath) {
        Write-Step "Reading local package and checksum from $ArchivePath."
        if (!(Test-Path -LiteralPath $ArchivePath -PathType Leaf) -or
            !(Test-Path -LiteralPath "$ArchivePath.sha256" -PathType Leaf)) {
            throw 'Keep the archive and its matching .sha256 file in the same folder.'
        }
        Copy-Item -LiteralPath $ArchivePath -Destination $archive
        Copy-Item -LiteralPath "$ArchivePath.sha256" -Destination $checksum
    } else {
        Write-Step 'Downloading the latest Windows package from GitHub.'
        Invoke-WebRequest -UseBasicParsing "$baseUrl/$archiveName" -OutFile $archive -TimeoutSec 120
        Write-Step 'Package downloaded. Fetching its checksum.'
        Invoke-WebRequest -UseBasicParsing "$baseUrl/$archiveName.sha256" -OutFile $checksum -TimeoutSec 30
    }
    Write-Step 'Verifying SHA-256 checksum.'
    $expected = ((Get-Content $checksum -Raw).Trim() -split '\s+')[0]
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $expected) {
        throw 'Download checksum mismatch. Rerun the installer to retry.'
    }

    Write-Step 'Checksum verified. Extracting the package.'
    Expand-Archive -LiteralPath $archive -DestinationPath $stage
    $candidate = Join-Path $stage $package
    $exe = Join-Path $candidate 'duxviewer.exe'
    if (!(Test-Path -LiteralPath $exe -PathType Leaf) -or
        !(Test-Path -LiteralPath (Join-Path $candidate 'lib/pdfium.dll') -PathType Leaf)) {
        throw 'The package is missing the application or PDFium.'
    }

    Write-Step 'Package extracted. Checking the Visual C++ runtime.'
    if (!(Test-Path (Join-Path $env:WINDIR 'System32/vcruntime140.dll'))) {
        Write-Step 'Downloading the Microsoft Visual C++ runtime.'
        $runtime = Join-Path $stage 'vc_redist.x64.exe'
        Invoke-WebRequest -UseBasicParsing 'https://aka.ms/vc14/vc_redist.x64.exe' -OutFile $runtime
        $signature = Get-AuthenticodeSignature $runtime
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(?:^|,\s*)O=Microsoft Corporation(?:,|$)') {
            throw 'The Visual C++ runtime installer did not have a valid Microsoft signature.'
        }
        Write-Step 'Microsoft signature verified. Installing the runtime may require administrator approval.'
        $result = Start-Process -FilePath $runtime -ArgumentList '/install', '/passive', '/norestart' -Verb RunAs -Wait -PassThru
        if ($result.ExitCode -eq 3010) {
            throw 'Restart Windows to finish installing the Visual C++ runtime, then rerun this script.'
        }
        if ($result.ExitCode -notin 0, 1638) {
            throw "Visual C++ runtime installation failed (exit code $($result.ExitCode))."
        }
    }

    $packageVersion = Get-AppVersion $exe
    Write-Step "Package version: $packageVersion."
    if (Test-Path -LiteralPath $appDir) {
        $installedVersion = 'unknown'
        try {
            $installedVersion = Get-AppVersion (Join-Path $appDir 'duxviewer.exe')
        } catch {
            Write-Step 'Could not read the version of the existing installation.'
        }
        Write-Step "Existing installation: $installedVersion ($appDir)."
        $action = 'Install'
        if ($installedVersion -eq $packageVersion) { $action = 'Reinstall' }
        if (!$Yes -and !(Confirm-Choice "$action $packageVersion over the existing installation?")) {
            Write-Step 'Installation cancelled. Your existing copy is still installed.'
            return
        }
        Write-Step 'Backing up the existing copy before replacement.'
        Move-Item -LiteralPath $appDir -Destination $previous
    }

    Write-Step "Installing into $appDir."
    Move-Item -LiteralPath $candidate -Destination $appDir

    if ($Shortcut -or (!$Yes -and (Confirm-Choice 'Create or refresh a Start menu shortcut?'))) {
        $shell = New-Object -ComObject WScript.Shell
        $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'DuxViewer.lnk'))
        $link.TargetPath = Join-Path $appDir 'duxviewer.exe'
        $link.WorkingDirectory = $appDir
        $link.Save()
        Write-Step 'Start menu shortcut ready.'
    } else {
        Write-Step 'Start menu shortcut skipped.'
    }
    Write-Step "Installation complete. Open $(Join-Path $appDir 'duxviewer.exe')."
} finally {
    if ((Test-Path -LiteralPath $previous) -and !(Test-Path -LiteralPath $appDir)) {
        Move-Item -LiteralPath $previous -Destination $appDir
    }
    Remove-Item -LiteralPath $stage -Recurse -Force
    Write-Step 'Removed temporary files.'
}
