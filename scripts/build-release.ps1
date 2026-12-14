# Builds Klipbox release binary, Portable ZIP, and Windows Setup Installer (Inno Setup)
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Push-Location $root

try {
    # Extract version from Cargo.toml
    $cargoToml = Get-Content (Join-Path $root "Cargo.toml") -Raw
    if ($cargoToml -match 'version\s*=\s*"([^"]+)"') {
        $version = $Matches[1]
    } else {
        throw "Could not determine version from Cargo.toml"
    }

    Write-Host "==> Building Klipbox v$version (Release, GUI + CLI)..." -ForegroundColor Cyan
    cargo test --workspace
    if ($LASTEXITCODE -ne 0) { throw "Tests failed" }

    cargo build --release --workspace
    if ($LASTEXITCODE -ne 0) { throw "Release build failed" }

    $distDir = Join-Path $root "dist"
    New-Item -ItemType Directory -Force -Path $distDir | Out-Null

    # 1. Portable ZIP package (GUI + bin\klipbox-cli.exe + bin\klipbox.cmd + LICENSE)
    $stageDir = Join-Path $distDir "portable-stage"
    if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path (Join-Path $stageDir "bin") | Out-Null
    Copy-Item (Join-Path $root "target\release\klipbox.exe") $stageDir
    Copy-Item (Join-Path $root "LICENSE") $stageDir
    Copy-Item (Join-Path $root "target\release\klipbox-cli.exe") (Join-Path $stageDir "bin")
    Copy-Item (Join-Path $root "packaging\windows\klipbox.cmd") (Join-Path $stageDir "bin")

    $portableZip = Join-Path $distDir "Klipbox-Portable-v$version-x64.zip"
    if (Test-Path $portableZip) { Remove-Item $portableZip -Force }
    Compress-Archive -Path (Join-Path $stageDir "*") -DestinationPath $portableZip -CompressionLevel Optimal
    Remove-Item $stageDir -Recurse -Force
    Write-Host "==> Portable ZIP ready: $portableZip" -ForegroundColor Green

    # 2. Windows Setup Installer via Inno Setup 6
    $iscc = Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
    if (-not $iscc) {
        $candidates = @(
            (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
            "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
            "C:\Program Files\Inno Setup 6\ISCC.exe"
        )
        $iscc = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    }

    if ($iscc) {
        Write-Host "==> Compiling Windows Setup Installer via Inno Setup..." -ForegroundColor Cyan
        & $iscc "/DMyAppVersion=$version" (Join-Path $root "packaging\windows\klipbox.iss")
        if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed" }
        $setupExe = Join-Path $distDir "Klipbox-Setup-v$version-x64.exe"
        Write-Host "==> Windows Installer ready: $setupExe" -ForegroundColor Green
    } else {
        Write-Host ""
        Write-Host "NOTE: Inno Setup 6 (ISCC.exe) is not installed, so only the Portable ZIP was created." -ForegroundColor Yellow
        Write-Host "To build the Windows Setup Installer too, install Inno Setup 6:" -ForegroundColor Yellow
        Write-Host "  winget install JRSoftware.InnoSetup" -ForegroundColor White
        Write-Host "Then re-run: .\scripts\build-release.ps1" -ForegroundColor White
    }
} finally {
    Pop-Location
}
