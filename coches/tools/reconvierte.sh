#!/usr/bin/env bash
# Rehace los archivos del juego de un coche a partir de su .blend, con la misma escala y los mismos
# rótulos con los que se hizo (reconvertir.json). La ficha y los ajustes no se tocan.
#   coches/tools/reconvierte.sh <carpeta>
# Lo que había queda en copias/<carpeta>/<fecha>. Si algo falla, el coche sigue como estaba.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
id=${1:?falta la carpeta del coche}
case $id in */*|.*) echo "!! el nombre es el de una carpeta, sin barras"; exit 2;; esac
blend=$root/modelos/$id/2_aligerado/$id.blend
game=$root/listos/$id
[ -f "$blend" ] || { echo "!! no está $blend"; exit 2; }
# Cada vez en una carpeta nueva: lo que deje a medias una conversión fallida no se mezcla con la siguiente.
mkdir -p "$root/.cache/reconvertir"
work=$(mktemp -d "$root/.cache/reconvertir/$id.XXXXXX")
[ -x "$root/tools/ktx/bin/ktx" ] && export OC_KTX_BIN=$root/tools/ktx/bin
export PYTHONDONTWRITEBYTECODE=1
blender -b --factory-startup --python-exit-code 1 --python "$here/reconvierte.py" -- "$blend" "$id" "$work"
new=$work/$id
for f in coche.glb coche.json; do [ -s "$new/$f" ] || { echo "!! el conversor no ha dejado $f"; exit 1; }; done
model=(\( -name 'coche.*' -o -name 'atlas.*' -o -name 'arm.*' -o -name 'pintura.*' \))
if [ -d "$game" ]; then
  old=$root/copias/$id/$(date +%Y-%m-%d_%H%M%S)
  mkdir -p "$old"
  find "$game" -maxdepth 1 -type f "${model[@]}" -exec mv -t "$old" {} +
fi
mkdir -p "$game"
find "$new" -maxdepth 1 -type f "${model[@]}" -exec mv -t "$game" {} +
[ -f "$game/ficha.toml" ] || cp "$new/ficha.toml" "$game/"
