#!/usr/bin/env bash
# Fabrica la gente del juego en assets/npcs.
#
#   npcs/fabrica.sh                                  todos
#   npcs/fabrica.sh --only Vecino_03,Policia_01      solo unos cuantos
#   npcs/fabrica.sh --civilians 30 --police 6        otra cantidad
#   npcs/fabrica.sh --caras si                       gestos de la cara, sin rehacer a nadie
#   npcs/fabrica.sh --personas .cache/personas-3D    la gente de Cdevida (docs/PERSONAS_3D.md)
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
if [ -z "${OC_KTX_BIN:-}" ] && [ ! -x .cache/rocketbox/KTX-Software-4.4.2-Linux-x86_64/bin/toktx ]; then
    echo "falta KTX-Software 4.4.2: pasa OC_KTX_BIN=<carpeta con toktx y ktx>," >&2
    echo "o lanza una vez 'cargo run -p city_tools -- rocketbox', que lo baja" >&2
    exit 1
fi
target="${CARGO_TARGET_DIR:-npcs/fabrica/target}"
cargo build --release --manifest-path npcs/fabrica/Cargo.toml
"$target/release/npcs" "$@"
