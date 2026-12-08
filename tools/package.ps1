# Builds Glint RGB in release mode and puts it in dist\Glint RGB (the window, the background
# program and glintctl; settings live in %APPDATA%\Glint RGB), plus a zip of that folder.
# Run from anywhere: powershell -ExecutionPolicy Bypass -File tools\package.ps1
# With -Msi, also a Windows Installer package (needs the WiX 5 command `wix` on PATH); its
# version drops a pre-release suffix (0.2.0-beta.1 installs as 0.2.0), which Windows Installer
# cannot hold.
# With -Identity, rgbd.exe names its package identity (packaging\rgbd.manifest) and the folder
# gets the package logo; register that identity afterwards with tools\identity.ps1.
# Quit Glint RGB from its tray icon first if it runs from dist (its files cannot be replaced).
param([switch]$Identity, [switch]$Msi)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
# the project-local toolchain and crate cache when present (a CI runner has its own)
$local = Test-Path (Join-Path $root ".toolchain")
if ($local) { . (Join-Path $PSScriptRoot "env.ps1") }

Push-Location $root
try {
    if ($Identity) { $env:GLINT_IDENTITY = "1" } else { Remove-Item Env:GLINT_IDENTITY -ErrorAction SilentlyContinue }
    $offline = if ($local) { "--offline" } else { $null }
    cargo build --release $offline -p rgbd -p glint-ui -p glintctl
    if ($LASTEXITCODE -ne 0) { throw "The build failed." }
    $version = (Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    $out = Join-Path $root "dist\Glint RGB"
    # a fresh folder, so files a build no longer ships do not stay behind
    if (Test-Path $out) { Remove-Item $out -Recurse -Force }
    New-Item -ItemType Directory -Force $out | Out-Null
    foreach ($exe in "rgbd.exe", "glint-ui.exe", "glintctl.exe") {
        Copy-Item (Join-Path $root "target\release\$exe") $out -Force
    }
    # the SMBus modules RAM lighting loads into PawnIO, with their licence
    Copy-Item (Join-Path $root "packaging\pawnio\*") $out -Force
    Copy-Item (Join-Path $root "LICENSE") $out -Force
    Copy-Item (Join-Path $root "packaging\Read me first.txt") $out -Force
    if ($Identity) {
        Copy-Item (Join-Path $root "ui\icons\glint.png") $out -Force
    } else {
        Remove-Item (Join-Path $out "glint.png") -ErrorAction SilentlyContinue
    }
    $zip = Join-Path $root "dist\Glint-RGB-$version-portable.zip"
    Compress-Archive -Path $out -DestinationPath $zip -Force
    Write-Host "Ready: $out (start glint-ui.exe), and $zip"
    if ($Msi) {
        $msiFile = Join-Path $root "dist\Glint-RGB-$version-setup.msi"
        wix build (Join-Path $root "packaging\glint.wxs") -arch x64 -d "Version=$($version -replace '-.*')" -d "Dist=$out" -o $msiFile
        if ($LASTEXITCODE -ne 0) { throw "The installer build failed." }
        # the build's debug database is not part of the release
        Remove-Item ([IO.Path]::ChangeExtension($msiFile, ".wixpdb")) -ErrorAction SilentlyContinue
        Write-Host "Ready: $msiFile"
    }
} finally {
    Remove-Item Env:GLINT_IDENTITY -ErrorAction SilentlyContinue
    Pop-Location
}
