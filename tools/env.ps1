# Points the current PowerShell session at the project-local toolchain in .toolchain/:
# Rust (x86_64-pc-windows-gnullvm) and llvm-mingw (clang, lld, llvm-dlltool, C/C++ compiler).
# Nothing outside this session changes (no PATH, registry or profile edits).
# Usage, from anywhere: . <project>/tools/env.ps1
$root = Split-Path -Parent $PSScriptRoot
$env:RUSTUP_HOME = Join-Path $root '.toolchain\rustup'
$env:CARGO_HOME  = Join-Path $root '.toolchain\cargo'
foreach ($dir in @((Join-Path $root '.toolchain\llvm-mingw\bin'), (Join-Path $env:CARGO_HOME 'bin'))) {
    if (-not ($env:PATH -split ';' | Where-Object { $_ -eq $dir })) { $env:PATH = "$dir;$env:PATH" }
}
