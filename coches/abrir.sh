#!/usr/bin/env bash
# Abre car-editor. La primera vez, o si ha cambiado el código, tarda en prepararse.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null || { echo "Falta Rust: se instala desde https://rustup.rs"; exit 1; }
exec cargo run --release -p car-editor "$@"
