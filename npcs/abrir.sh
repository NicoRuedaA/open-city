#!/usr/bin/env bash
# Abre el editor de personas. La primera vez, o si ha cambiado el código, tarda en prepararse.
# Con «batch» detrás hace fotos en serie: npcs/abrir.sh batch --help
set -euo pipefail
cd "$(dirname "$0")/generador"
export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null || { echo "Falta Rust: se instala desde https://rustup.rs"; exit 1; }
exec cargo run --release -p face-app -- "$@"
