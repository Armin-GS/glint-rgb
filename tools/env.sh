# Points the current Git Bash shell at the project-local toolchain in .toolchain/:
# Rust (x86_64-pc-windows-gnullvm) and llvm-mingw (clang, lld, llvm-dlltool, C/C++ compiler).
# Nothing outside this shell changes (no PATH, registry or profile edits).
# Usage, from anywhere: source <project>/tools/env.sh
_glint_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export RUSTUP_HOME="$_glint_root/.toolchain/rustup"
export CARGO_HOME="$_glint_root/.toolchain/cargo"
for _glint_dir in "$_glint_root/.toolchain/llvm-mingw/bin" "$CARGO_HOME/bin"; do
  case ":$PATH:" in *":$_glint_dir:"*) ;; *) export PATH="$_glint_dir:$PATH" ;; esac
done
unset _glint_root _glint_dir
