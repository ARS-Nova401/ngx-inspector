<#
.SYNOPSIS
  Builds ngx-inspector from clean source on Windows (Portable .exe + optional NSIS Setup .exe).
.DESCRIPTION
  Compiles the Vite/React Aero desktop UI and embeds it into the native Rust Tauri v2
  Windows x64 executable with custom app icon, authentic PE manifest, and zero bundled DLLs.
#>

$ErrorActionPreference = "Stop"
$Version = "0.7.0"

Write-Host "=== ngx-inspector v$Version — Native Rust Desktop Builder (Tauri v2) ===" -ForegroundColor Green

if (-not (Get-Command node -ErrorAction SilentlyContinue)) {
    Write-Error "Node.js was not found. Install Node.js LTS via: winget install OpenJS.NodeJS.LTS"
    exit 1
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "Rust 'cargo' was not found. Install Rust via: winget install Rustlang.Rustup"
    exit 1
}

Push-Location $PSScriptRoot
try {
    Write-Host "[1/4] Building embedded desktop UI bundle (Vite + React + Tailwind)..." -ForegroundColor Cyan
    if (-not (Test-Path "$PSScriptRoot\node_modules")) {
        if (Test-Path "$PSScriptRoot\package-lock.json") {
            npm ci --no-audit --no-fund
        } else {
            npm install --no-audit --no-fund
        }
        if ($LASTEXITCODE -ne 0) {
            npm install --legacy-peer-deps --no-audit --no-fund
        }
        if ($LASTEXITCODE -ne 0) {
            throw "npm dependency installation failed with exit code $LASTEXITCODE"
        }
    }
    npm run build
    if ($LASTEXITCODE -ne 0) {
        throw "Frontend build failed with exit code $LASTEXITCODE"
    }
    if (Test-Path "$PSScriptRoot\dist\releases") {
        Remove-Item -Recurse -Force "$PSScriptRoot\dist\releases"
    }
    if (Test-Path "$PSScriptRoot\dist\assets\aistudio") {
        Remove-Item -Recurse -Force "$PSScriptRoot\dist\assets\aistudio"
    }
} finally {
    Pop-Location
}

Push-Location "$PSScriptRoot\src-tauri"
try {
    Write-Host "[2/4] Compiling native Rust Tauri v2 Windows x64 GUI executable (MSVC)..." -ForegroundColor Cyan
    $env:CARGO_INCREMENTAL = "0"
    cargo build --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}

$OutDir = Join-Path $PSScriptRoot "dist-release"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$BuiltBin = Join-Path $PSScriptRoot "src-tauri\target\x86_64-pc-windows-msvc\release\ngx-inspector.exe"
$PortableOut = Join-Path $OutDir "ngx-inspector-v$Version-win64-portable.exe"
Copy-Item $BuiltBin $PortableOut -Force
Write-Host "[3/4] Built Portable .exe -> $PortableOut" -ForegroundColor Green

$MakeNsis = @(
    (Get-Command makensis -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
    "$env:ProgramFiles\NSIS\makensis.exe",
    "$env:LOCALAPPDATA\Programs\NSIS\makensis.exe",
    "C:\ProgramData\chocolatey\bin\makensis.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1

if ($MakeNsis) {
    Write-Host "[3b/4] NSIS detected ($MakeNsis) — building clean user-scope Setup .exe..." -ForegroundColor Cyan
    Push-Location "$PSScriptRoot\src-tauri"
    try {
        $SetupOut = "..\dist-release\ngx-inspector-v$Version-win64-setup.exe"
        & $MakeNsis "/DVERSION=$Version" "/DBIN_PATH=target\x86_64-pc-windows-msvc\release\ngx-inspector.exe" "/DOUT_FILE=$SetupOut" "/DLICENSE_PATH=..\LICENSE" "/DREADME_PATH=..\README.md" "/DICON_PATH=icons\icon.ico" installer.nsi
        if ($LASTEXITCODE -ne 0) {
            throw "makensis exited with code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
} else {
    Write-Host "[3b/4] NSIS (makensis) not installed — skipped optional Setup .exe (install via: winget install NSIS.NSIS)." -ForegroundColor Yellow
}

Write-Host "[4/4] Generating SHA256SUMS.txt..." -ForegroundColor Cyan
Get-ChildItem "$OutDir\*.exe" | ForEach-Object {
    $hash = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    "$hash  $($_.Name)"
} | Set-Content -Encoding UTF8 (Join-Path $OutDir "SHA256SUMS.txt")

Get-Content (Join-Path $OutDir "SHA256SUMS.txt")
Write-Host "Build complete! Output binaries are ready in: $OutDir" -ForegroundColor Green
