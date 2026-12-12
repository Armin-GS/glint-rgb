# Builds an effect (a Rust project with its effect.toml, such as effects\waves) for WebAssembly
# and copies it into Shimmer RGB's effects folder, %APPDATA%\Shimmer RGB\effects\<folder name>. It
# shows under Effects, "Your effects", within a few seconds. Needs Rust with the
# wasm32-unknown-unknown target (rustup target add wasm32-unknown-unknown).
param([Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = "Stop"

$Folder = (Resolve-Path $Folder).Path
$name = Split-Path $Folder -Leaf
Push-Location $Folder
try {
    cargo build --release --target wasm32-unknown-unknown
    if ($LASTEXITCODE) { throw "The build failed." }
} finally {
    Pop-Location
}
$wasm = Get-ChildItem (Join-Path $Folder "target\wasm32-unknown-unknown\release") -Filter *.wasm |
    Select-Object -First 1
if (-not $wasm) { throw "The build made no .wasm file: is crate-type cdylib set in Cargo.toml?" }
$to = Join-Path $env:APPDATA "Shimmer RGB\effects\$name"
New-Item -ItemType Directory -Force $to | Out-Null
Copy-Item (Join-Path $Folder "effect.toml") $to
Copy-Item $wasm.FullName (Join-Path $to "effect.wasm")
Write-Host "Installed $name in $to. It shows under Effects, Your effects, within a few seconds."
