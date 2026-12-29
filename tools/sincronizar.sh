#!/usr/bin/env bash
# Iguala Open City con sus dos módulos. Los tres repositorios van en la misma carpeta.
#
#   npcs/    es npc-generator: se trabaja allí y se trae aquí.
#   coches/  es car-editor: se copia de donde haya cambiado, aquí o allí. Si ha cambiado en los dos, para.
#
# Uso:  tools/sincronizar.sh
# Copia lo que está en `main` y crea un commit donde haga falta. No sube nada.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/.."
game=$PWD npcs=$(dirname "$PWD")/npc-generator cars=$(dirname "$PWD")/car-editor

# Lo único de npcs/ que no es de npc-generator.
apart=(fabrica fabrica.sh abrir.sh .gitattributes)
theirs=(npcs "${apart[@]/#/:!npcs/}")
# Lo que coches/ y car-editor tienen en común. Lo demás (Cargo.toml, guía, licencias) es de cada uno.
own=(abrir.sh ficha conduccion efectos src tests tools docs listos miniaturas fotos)
# Lo del juego que car-editor necesita para compilarse suelto: el humo está en city_render.
crates=(crates/city_types crates/city_proto crates/city_procgen crates/city_sim crates/city_stream crates/city_render)

die() { echo "$*" >&2; exit 1; }
ready() { # repositorio, rutas que se van a sustituir
    [ "$(git -C "$1" branch --show-current)" = main ] || die "$1 no está en main."
    [ -z "$(git -C "$1" status --porcelain -- "${@:2}")" ] || die "$1 tiene cambios sin confirmar: haz antes su commit."
    git -C "$1" pull -q --ff-only 2>/dev/null || die "$1 y GitHub no coinciden, o no hay conexión."
}
head_of() { git -C "$1" rev-parse --short=10 main; }
save() { # repositorio, mensaje, rutas. Por la entrada, los archivos copiados: así no entra nada ignorado.
    xargs -d '\n' -r git -C "$1" --literal-pathspecs add -f --
    git -C "$1" add -u -- "${@:3}"
    git -C "$1" diff --cached --quiet -- "${@:3}" || git -C "$1" commit -q -m "$2" -- "${@:3}"
}
drop() { # carpeta. Borra los archivos que llegan por la entrada, y las carpetas que se quedan vacías.
    cat >"$tmp/dropped"
    (cd "$1" && xargs -d '\n' -r rm -f <"$tmp/dropped")
    (cd "$1" && sed -n 's|/[^/]*$||p' "$tmp/dropped" | sort -u | xargs -d '\n' -r rmdir -p --ignore-fail-on-non-empty 2>/dev/null) || true
}
list() { git -C "$1" -c core.quotePath=off ls-tree -r "$2" -- "${@:3}" | cut -d' ' -f3-; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git config --get filter.lfs.clean >/dev/null || die "Falta Git LFS: git lfs install --local"
ready "$game" npcs coches "${crates[@]}"
ready "$npcs"
ready "$cars" "${own[@]}" crates Cargo.toml Cargo.lock
start_game=$(head_of "$game") start_cars=$(head_of "$cars")

# --- npc-generator -> npcs/
[ -z "$(git -C "$npcs" ls-tree main -- "${apart[@]}")" ] || die "npc-generator tiene ahora archivos que chocan con: ${apart[*]}"
git log -1 --format=%B main -- "${theirs[@]}" | grep -q '^npc-generator: ' ||
    die "El generador se ha cambiado en npcs/: lleva antes ese cambio a npc-generator ($(git log -1 --format='%h %s' main -- "${theirs[@]}"))."
git -c core.quotePath=off ls-files -- "${theirs[@]}" | drop .
git -C "$npcs" archive main | tar -x -C npcs --no-same-owner
git -C "$npcs" -c core.quotePath=off ls-tree -r --name-only main | sed 's|^|npcs/|' |
    save "$game" "chore(npcs): lo último de npc-generator

npc-generator: $(head_of "$npcs")" "${theirs[@]}"

# --- coches/ <-> car-editor. El último commit de car-editor con «Open-City:» dice cuándo quedaron iguales.
mark=$(git -C "$cars" log -1 --format=%H --grep='^Open-City: ' main)
was=$(git -C "$cars" log -1 --format='%(trailers:key=Open-City,valueonly)' "$mark" | head -1)
git cat-file -e "$was^{commit}" 2>/dev/null || die "No está en open-city la versión con la que se igualó car-editor: $was"
here=$(git diff --name-only "$was" main -- "${own[@]/#/coches/}" "${crates[@]}" | head -5)
there=$(git -C "$cars" diff --name-only "$mark" main -- "${own[@]}" crates | head -5)
[ -z "$here" ] || [ -z "$there" ] || die "Los coches han cambiado en los dos sitios desde la última vez.
En open-city: $here
En car-editor: $there"

{ list "$game" main:coches "${own[@]}"; list "$game" main "${crates[@]}"; } | sort >"$tmp/game"
list "$cars" main "${own[@]}" crates | sort >"$tmp/cars"
# Solo los archivos que cambian: los coches son más de 5 GB.
if [ -n "$here" ]; then
    comm -13 "$tmp/game" "$tmp/cars" | cut -f2 | drop "$cars"
    comm -23 "$tmp/game" "$tmp/cars" | cut -f2 >"$tmp/new"
    sed 's|^|coches/|; s|^coches/crates/|crates/|' "$tmp/new" | tar -c -T - | tar -x -C "$cars" --no-same-owner --transform='s|^coches/||'
    save "$cars" "chore: lo último de coches/, en open-city

Open-City: $(head_of "$game")" "${own[@]}" crates <"$tmp/new"
elif [ -n "$there" ]; then
    ! grep -q '^crates/' <<<"$there" || die "crates/ es del juego: cámbialo en open-city, y no en car-editor."
    comm -23 "$tmp/game" "$tmp/cars" | cut -f2 | sed 's|^|coches/|' | drop .
    comm -13 "$tmp/game" "$tmp/cars" | cut -f2 >"$tmp/new"
    tar -c -C "$cars" -T "$tmp/new" | tar -x --no-same-owner --transform='s|^|coches/|'
    sed 's|^|coches/|' "$tmp/new" | save "$game" "feat(coches): lo último de car-editor

car-editor: $(head_of "$cars")" "${own[@]/#/coches/}"
    git -C "$cars" commit -q --allow-empty -m "chore: igualado con coches/, en open-city

Open-City: $(head_of "$game")"
fi

# --- car-editor lleva las mismas versiones de todo que el juego.
sed -n '/^\[workspace.dependencies\]$/,/^\[/{/^\[/!p}' Cargo.toml | sed 's|"coches/|"|' >"$tmp/deps"
sed -i -e '/^\[workspace.dependencies\]$/,/^\[/{/^\[/!d}' -e "/^\[workspace.dependencies\]$/r $tmp/deps" "$cars/Cargo.toml"
if [ "$(head_of "$cars")" != "$start_cars" ] || ! git -C "$cars" diff --quiet -- Cargo.toml; then
    (cd "$cars" && PATH=$HOME/.cargo/bin:$PATH cargo metadata --format-version 1 >/dev/null) ||
        echo "Aviso: revisa el Cargo.toml de car-editor, que no encaja con lo copiado."
    printf 'Cargo.toml\nCargo.lock\n' | save "$cars" "build: las mismas versiones que el juego" Cargo.toml Cargo.lock
fi

report() { # repositorio, versión de antes
    if [ "$(head_of "$1")" = "$2" ]; then
        echo "$(basename "$1"): ya estaba al día."
    else
        git -C "$1" log --reverse --shortstat --format="$(basename "$1"): %h %s" "$2..main" | grep .
        echo "  Para subirlo: git -C $1 push"
    fi
}
report "$game" "$start_game"
report "$cars" "$start_cars"
