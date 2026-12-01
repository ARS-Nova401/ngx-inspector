<#
.SYNOPSIS
  Builds ngx-inspector from clean source on Windows (Portable .exe + optional NSIS Setup .exe).
.DESCRIPTION
  Allows any user to verify and compile ngx-inspector themselves instead of downloading
  the prebuilt GitHub Release binaries. Zero proprietary .dll files are bundled.
#>

$ErrorActionPreference = "Stop"
$Version = "0.1.0"

Write-Host "=== ngx-inspector v$Version — Local Windows Source Builder ===" -ForegroundColor Green

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "Rust 'cargo' was not found. Install Rust in one command via: winget install Rustlang.Rustup"
    exit 1
}

Push-Location "$PSScriptRoot\rust-eframe"
try {
    Write-Host "[1/3] Compiling unpacked Windows x64 GUI executable (MSVC)..." -ForegroundColor Cyan
    $env:CARGO_INCREMENTAL = "0"
    cargo build --release --target x86_64-pc-windows-msvc
} finally {
    Pop-Location
}

$OutDir = Join-Path $PSScriptRoot "dist-release"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$BuiltBin = Join-Path $PSScriptRoot "rust-eframe\target\x86_64-pc-windows-msvc\release\ngx-inspector.exe"
$PortableOut = Join-Path $OutDir "ngx-inspector-v$Version-win64-portable.exe"
Copy-Item $BuiltBin $PortableOut -Force
Write-Host "[2/3] Built Portable .exe -> $PortableOut" -ForegroundColor Green

$MakeNsis = @(
    (Get-Command makensis -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
    "$env:ProgramFiles\NSIS\makensis.exe",
    "$env:LOCALAPPDATA\Programs\NSIS\makensis.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1

if ($MakeNsis) {
    Write-Host "[2b/3] NSIS detected ($MakeNsis) — building clean user-scope Setup .exe..." -ForegroundColor Cyan
    Push-Location "$PSScriptRoot\rust-eframe"
    try {
        $SetupOut = "..\dist-release\ngx-inspector-v$Version-win64-setup.exe"
        & $MakeNsis "/DVERSION=$Version" "/DBIN_PATH=target\x86_64-pc-windows-msvc\release\ngx-inspector.exe" "/DOUT_FILE=$SetupOut" "/DLICENSE_PATH=..\LICENSE" "/DREADME_PATH=..\README.md" installer.nsi
        if ($LASTEXITCODE -ne 0) {
            throw "makensis exited with code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
} else {
    Write-Host "[2b/3] NSIS (makensis) not installed — skipped optional Setup .exe (install via: winget install NSIS.NSIS)." -ForegroundColor Yellow
}

Write-Host "[3/3] Generating SHA256SUMS.txt..." -ForegroundColor Cyan
Get-ChildItem "$OutDir\*.exe" | ForEach-Object {
    $hash = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    "$hash  $($_.Name)"
} | Set-Content -Encoding UTF8 (Join-Path $OutDir "SHA256SUMS.txt")

Get-Content (Join-Path $OutDir "SHA256SUMS.txt")
Write-Host "Build complete! Output binaries are ready in: $OutDir" -ForegroundColor Green
