[CmdletBinding()]
param(
    [switch]$RequireInstaller
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$native = Join-Path $root 'rust-eframe'
$manifest = Get-Content -Raw -LiteralPath (Join-Path $native 'Cargo.toml')
$versionMatch = [regex]::Match($manifest, '(?m)^version\s*=\s*"(?<version>[^"]+)"')
if (!$versionMatch.Success) { throw 'Version missing in Cargo.toml' }
$version = $versionMatch.Groups['version'].Value

$nsis = @(
    (Get-Command makensis -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source)
    (Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe')
    (Join-Path $env:ProgramFiles 'NSIS\makensis.exe')
    (Join-Path $env:LOCALAPPDATA 'Programs\NSIS\makensis.exe')
) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1

if (!$nsis -and $RequireInstaller) { throw 'NSIS is required to build the installer.' }

$outDir = Join-Path $root 'dist-release'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$target = Join-Path $native 'target'
$bin = Join-Path $target 'x86_64-pc-windows-msvc\release\ngx-inspector.exe'
$portable = Join-Path $outDir "ngx-inspector-v$version-win64-portable.exe"
$setup = Join-Path $outDir "ngx-inspector-v$version-win64-setup.exe"

Push-Location $native
try {
    cargo build --locked --release --target x86_64-pc-windows-msvc --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed ($LASTEXITCODE)." }
    Copy-Item -LiteralPath $bin -Destination $portable -Force
    $outputs = @($portable)
    if ($nsis) {
        & $nsis "/DVERSION=$version" "/DBIN_PATH=$bin" "/DOUT_FILE=$setup" "/DLICENSE_PATH=$root\LICENSE" "/DREADME_PATH=$root\README.md" installer.nsi
        if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $setup -PathType Leaf)) { throw "NSIS build failed ($LASTEXITCODE)." }
        $outputs += $setup
    } else {
        Write-Warning 'NSIS was unavailable. Built the portable executable.'
    }
    $outputs | ForEach-Object {
        $hash = (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $([IO.Path]::GetFileName($_))"
    } | Set-Content -LiteralPath (Join-Path $outDir 'SHA256SUMS.txt') -Encoding ascii
} finally {
    Pop-Location
}
