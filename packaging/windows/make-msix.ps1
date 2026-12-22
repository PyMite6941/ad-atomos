<#
.SYNOPSIS
  Build the Microsoft Store package: dist\Ad-Atomos-<version>-x64.msix

.DESCRIPTION
  Builds ad-atomos.exe (release), stages it with the tile images, fills in
  msix\AppxManifest.xml, indexes the images (makepri, so Windows picks the sharp
  taskbar icon) and packs it with makeappx. Needs the Windows SDK.

  For the Store, upload the .msix unsigned: Microsoft signs it. Pass the Identity
  values Partner Center shows under Product management > Product identity.
  To install it on your own PC first, sign it: -Certificate my.pfx -Password ...

.EXAMPLE
  .\packaging\windows\make-msix.ps1 -IdentityName 12345PyMite6941.AdAtomos -Publisher "CN=1A2B3C4D-..."
#>
param(
    [string]$IdentityName = "PyMite6941.AdAtomos",
    [string]$Publisher = "CN=PyMite6941",
    [string]$PublisherDisplayName = "PyMite6941",
    # Defaults to the version in Cargo.toml (MSIX wants four parts: 1.0.0 -> 1.0.0.0).
    [string]$Version = "",
    [string]$Certificate = "",
    [string]$Password = "",
    [switch]$NoBuild
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
Set-Location $root

if (-not $Version) {
    $line = Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    $Version = $line.Matches[0].Groups[1].Value
}
$parts = @($Version.Split(".") | ForEach-Object { [int]$_ })
while ($parts.Count -lt 4) { $parts += 0 }
$msixVersion = ($parts[0..3] -join ".")

if (-not $NoBuild) {
    cargo build --release --locked
    if ($LASTEXITCODE) { throw "cargo build failed" }
}
$target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
$exe = Join-Path $target "release\ad-atomos.exe"
if (-not (Test-Path $exe)) { throw "missing $exe (build first, or drop -NoBuild)" }

# The newest Windows SDK tools.
$kits = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
$sdk = Get-ChildItem $kits -Directory -Filter "10.*" -ErrorAction SilentlyContinue |
    Where-Object { Test-Path "$($_.FullName)\x64\makeappx.exe" } |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1
if (-not $sdk) { throw "Windows SDK not found: install it (it includes makeappx, makepri and signtool)." }
$tools = "$($sdk.FullName)\x64"

$stage = Join-Path $root "dist\msix"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$stage\Assets" | Out-Null
Copy-Item $exe $stage
Copy-Item README.md, LICENSE $stage
Copy-Item packaging\windows\msix\Assets\* "$stage\Assets"
(Get-Content packaging\windows\msix\AppxManifest.xml -Raw).
    Replace("{IDENTITY_NAME}", $IdentityName).
    Replace("{PUBLISHER}", [Security.SecurityElement]::Escape($Publisher)).
    Replace("{PUBLISHER_DISPLAY_NAME}", [Security.SecurityElement]::Escape($PublisherDisplayName)).
    Replace("{VERSION}", $msixVersion) |
    Set-Content -Encoding utf8 "$stage\AppxManifest.xml"

# Resource index: lets Windows choose Square44x44Logo.targetsize-*.png per size.
$pri = Join-Path $root "dist\priconfig.xml"
& "$tools\makepri.exe" createconfig /cf $pri /dq en-US /pv 10.0.0 /o | Out-Null
& "$tools\makepri.exe" new /pr $stage /cf $pri /mn "$stage\AppxManifest.xml" /of "$stage\resources.pri" /o | Out-Null
if ($LASTEXITCODE) { throw "makepri failed" }
Remove-Item $pri

$out = Join-Path $root "dist\Ad-Atomos-$Version-x64.msix"
& "$tools\makeappx.exe" pack /o /d $stage /p $out | Out-Null
if ($LASTEXITCODE) { throw "makeappx failed" }

if ($Certificate) {
    & "$tools\signtool.exe" sign /fd SHA256 /a /f $Certificate /p $Password $out
    if ($LASTEXITCODE) { throw "signing failed" }
}
Write-Host "Wrote $out ($msixVersion, $IdentityName, $Publisher)"
