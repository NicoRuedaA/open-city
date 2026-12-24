#!/usr/bin/env bash
# Fabrica la gente del juego en assets/npcs. La primera vez baja el generador
# (repositorio privado: hace falta acceso a él) y le pone el parche.
#
#   tools/npcs/fabrica.sh                                  todos
#   tools/npcs/fabrica.sh --only Vecino_03,Policia_01      solo unos cuantos
#   tools/npcs/fabrica.sh --civilians 30 --police 6        otra cantidad
set -euo pipefail
cd "$(dirname "$0")/../.."
here=tools/npcs
clone=.cache/npcs/face-generator-rust
commit=$(<"$here/generador.txt")

if [ ! -d "$clone" ]; then
    mkdir -p .cache/npcs
    git clone "${OC_GENERADOR:-https://github.com/NicoRuedaA/face-generator-rust}" "$clone.nuevo"
    git -C "$clone.nuevo" checkout --quiet "$commit"
    git -C "$clone.nuevo" apply "$PWD/$here/generador.patch"
    mv "$clone.nuevo" "$clone"
fi
if [ "$(git -C "$clone" rev-parse HEAD)" != "$commit" ]; then
    echo "$clone no está en $commit: bórralo y vuelve a lanzar esto" >&2
    exit 1
fi
if [ -z "${OC_KTX_BIN:-}" ] && [ ! -x .cache/rocketbox/KTX-Software-4.4.2-Linux-x86_64/bin/toktx ]; then
    echo "falta KTX-Software 4.4.2: pasa OC_KTX_BIN=<carpeta con toktx y ktx>," >&2
    echo "o lanza una vez 'cargo run -p city_tools -- rocketbox', que lo baja" >&2
    exit 1
fi
cargo build --release --manifest-path "$here/Cargo.toml"
"$here/target/release/npcs" "$@"
