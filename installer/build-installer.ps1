# Build the Ambient Pomodoro Windows installer.
#
# Requirements on the build machine only: Rust (MSVC x64 toolchain) and
# Inno Setup 6. Neither is needed by the people who install the application.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
#   powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1 -SkipBuild
#
# Output: release\installer\Ambient-Pomodoro-Setup-<version>-x64.exe

[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [switch]$DynamicCrt
)

$ErrorActionPreference = 'Stop'
$installerDir = $PSScriptRoot
$root = Split-Path -Parent $installerDir
$targetTriple = 'x86_64-pc-windows-msvc'
$cargoOut = Join-Path $root "target\$targetTriple\release"
$exePath = Join-Path $cargoOut 'ambient-pomodoro.exe'

function Get-VersionFromCargo {
    param([string]$Manifest)
    $text = Get-Content -Raw -LiteralPath $Manifest
    $match = [regex]::Match($text, '(?m)^\s*version\s*=\s*"([^"]+)"')
    if (-not $match.Success) { throw "Cannot read package.version from $Manifest" }
    return $match.Groups[1].Value
}

function Find-Iscc {
    $envName = $env:INNO_SETUP_DIR
    $candidates = @()
    if ($envName) { $candidates += (Join-Path $envName 'ISCC.exe') }
    $candidates += @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    $onPath = Get-Command 'ISCC.exe' -ErrorAction SilentlyContinue
    if ($onPath) { $candidates = @($onPath.Source) + $candidates }
    foreach ($path in $candidates) {
        if ($path -and (Test-Path -LiteralPath $path)) { return $path }
    }
    throw 'ISCC.exe not found. Install Inno Setup 6, or set INNO_SETUP_DIR.'
}

$fullVersion = Get-VersionFromCargo (Join-Path $root 'Cargo.toml')
$parts = $fullVersion.Split('.')
if ($parts.Count -lt 2) { throw "Unexpected version string: $fullVersion" }
$displayVersion = '{0}.{1}' -f $parts[0], $parts[1]
$quad = $fullVersion
while ($quad.Split('.').Count -lt 4) { $quad = "$quad.0" }

Write-Host "Ambient Pomodoro $displayVersion ($fullVersion)"

if (-not $SkipBuild) {
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
    if (-not $DynamicCrt) {
        # Static C runtime: the installed EXE needs no Visual C++ Redistributable.
        $env:RUSTFLAGS = (($env:RUSTFLAGS, '-C target-feature=+crt-static') | Where-Object { $_ }) -join ' '
        Write-Host 'Building release with static CRT ...'
    } else {
        Write-Host 'Building release with the system CRT (needs the VC++ runtime) ...'
    }
    & cargo build --release --target $targetTriple
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
}

if (-not (Test-Path -LiteralPath $exePath)) {
    throw "Release executable not found: $exePath"
}
$exeInfo = Get-Item -LiteralPath $exePath
Write-Host ("Executable: {0} ({1:N0} bytes)" -f $exeInfo.FullName, $exeInfo.Length)

$iscc = Find-Iscc
Write-Host "Inno Setup compiler: $iscc"

$issPath = Join-Path $installerDir 'AmbientPomodoro.iss'
$args = @(
    "/DMyAppVersion=$displayVersion",
    "/DMyAppFullVersion=$fullVersion",
    "/DAppExePath=$exePath",
    "/Qp",
    $issPath
)
& $iscc @args
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }

$setup = Join-Path $root "release\installer\Ambient-Pomodoro-Setup-$fullVersion-x64.exe"
if (-not (Test-Path -LiteralPath $setup)) { throw "Installer not found: $setup" }
$hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash
$setupInfo = Get-Item -LiteralPath $setup

Write-Host ''
Write-Host 'Installer ready:'
Write-Host ("  {0}" -f $setupInfo.FullName)
Write-Host ("  {0:N0} bytes" -f $setupInfo.Length)
Write-Host ("  SHA-256 {0}" -f $hash)
