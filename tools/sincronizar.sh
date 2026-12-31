#!/usr/bin/env bash
# Iguala Open City con sus tres módulos. Los cuatro repositorios van en la misma carpeta.
#
#   npcs/           es npc-generator: se trabaja allí y se trae aquí.
#   reconstructor/  es city-reconstruction, de Rubén Moyano, sin sus ejemplos. Se trae el `main` de nuestra copia:
#                   lo nuevo de su autor no entra hasta que se junta allí (reconstructor/LEEME.md).
#   coches/         es car-editor: se copia de donde haya cambiado, aquí o allí. Si ha cambiado en los dos, para.
#
# Uso:  tools/sincronizar.sh
# Copia lo que está en `main` y crea un commit donde haga falta. No sube nada.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/.."
game=$PWD npcs=$(dirname "$PWD")/npc-generator cars=$(dirname "$PWD")/car-editor
rebuild=$(dirname "$PWD")/city-reconstruction

# Lo que coches/ y car-editor tienen en común. Lo demás (Cargo.toml, guía, licencias) es de cada uno.
own=(abrir.sh ficha conduccion efectos src tests tools docs listos miniaturas fotos)
# Lo del juego que car-editor necesita para compilarse suelto: el humo está en city_render. Los dos últimos no
# son código, pero esos crates los llevan dentro (`include_str!`) y sin ellos no compilan.
shared=(crates/city_types crates/city_proto crates/city_procgen crates/city_sim crates/city_stream crates/city_render
    data assets/materials/pintados/programas.toml)
# Lo mismo, visto desde car-editor: allí no hay otros crates.
in_cars=(crates data assets/materials/pintados)

die() { echo "$*" >&2; exit 1; }
ready() { # repositorio, rutas que se van a sustituir
    [ "$(git -C "$1" branch --show-current)" = main ] || die "$1 no está en main."
    [ -z "$(git -C "$1" status --porcelain -- "${@:2}")" ] || die "$1 tiene cambios sin confirmar: haz antes su commit."
    git -C "$1" pull -q --no-rebase --ff-only 2>/dev/null || die "$1 y GitHub no coinciden, o no hay conexión."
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
same() { # carpeta, sus rutas. ¿Lo que hay aquí es ya lo que trae brought.tar?
    rm -rf "$tmp/here" "$tmp/there"
    mkdir -p "$tmp/here" "$tmp/there/$1"
    git ls-files -z -- "${@:2}" | tar -c --null -T - | tar -x -C "$tmp/here"
    tar -xf "$tmp/brought.tar" -C "$tmp/there/$1"
    diff -rq "$tmp/here" "$tmp/there" >/dev/null
}
bring() { # carpeta de aquí, su repositorio. En `apart`, lo que solo está aquí; en `skip`, lo que no se trae.
    local name theirs last
    name=$(basename "$2")
    theirs=("$1" "${apart[@]/#/:!$1/}")
    [ -z "$(git -C "$2" ls-tree main -- "${apart[@]}")" ] || die "$name tiene ahora archivos que chocan con: ${apart[*]}"
    last=$(git log -1 --format=%h main -- "${theirs[@]}")
    git -C "$2" archive -o "$tmp/brought.tar" main -- . "${skip[@]/#/:!}"
    [ -z "$last" ] || git log -1 --format=%B "$last" | grep -q "^$name: " || same "$1" "${theirs[@]}" ||
        die "$name se ha cambiado en $1/: lleva antes ese cambio a su repositorio ($(git log -1 --format='%h %s' "$last"))."
    git -c core.quotePath=off ls-files -- "${theirs[@]}" | drop .
    mkdir -p "$1"
    tar -xf "$tmp/brought.tar" -C "$1" --no-same-owner
    tar --quoting-style=literal -tf "$tmp/brought.tar" | grep -v '/$' | sed "s|^|$1/|" |
        save "$game" "chore($1): lo último de $name

$name: $(head_of "$2")" "${theirs[@]}"
}
list() { git -C "$1" -c core.quotePath=off ls-tree -r "$2" -- "${@:3}" | cut -d' ' -f3-; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git config --get filter.lfs.clean >/dev/null || die "Falta Git LFS: git lfs install --local"
ready "$game" npcs reconstructor coches "${shared[@]}"
ready "$npcs"
ready "$rebuild"
ready "$cars" "${own[@]}" "${in_cars[@]}" Cargo.toml Cargo.lock
start_game=$(head_of "$game") start_cars=$(head_of "$cars") broken=

# --- npc-generator -> npcs/
apart=(fabrica fabrica.sh abrir.sh .gitattributes) skip=()
bring npcs "$npcs"

# --- city-reconstruction -> reconstructor/. Los ejemplos son 91 MB de Albacete, y esas pruebas los necesitan.
apart=(LEEME.md) skip=(examples tests/feria.test.mjs tests/open-city.test.mjs tests/zonas.test.mjs)
bring reconstructor "$rebuild"

# --- coches/ <-> car-editor. El último commit de car-editor con «Open-City:» dice cuándo quedaron iguales.
mark=$(git -C "$cars" log -1 --format=%H --grep='^Open-City: ' main)
was=$(git -C "$cars" log -1 --format='%(trailers:key=Open-City,valueonly)' "$mark" | head -1)
git cat-file -e "$was^{commit}" 2>/dev/null || die "No está en open-city la versión con la que se igualó car-editor: $was"
here=$(git diff --name-only "$was" main -- "${own[@]/#/coches/}" "${shared[@]}" | sed -n 1,5p)
there=$(git -C "$cars" diff --name-only "$mark" main -- "${own[@]}" "${in_cars[@]}" | sed -n 1,5p)
[ -z "$here" ] || [ -z "$there" ] || die "Los coches han cambiado en los dos sitios desde la última vez.
En open-city: $here
En car-editor: $there"

{ list "$game" main:coches "${own[@]}"; list "$game" main "${shared[@]}"; } | sort >"$tmp/game"
list "$cars" main "${own[@]}" "${in_cars[@]}" | sort >"$tmp/cars"
# Solo los archivos que cambian: los coches son más de 5 GB.
if [ -n "$here" ]; then
    comm -13 "$tmp/game" "$tmp/cars" | cut -f2 | drop "$cars"
    comm -23 "$tmp/game" "$tmp/cars" | cut -f2 >"$tmp/new"
    sed -E 's,^,coches/,; s,^coches/(crates|data|assets)/,\1/,' "$tmp/new" | tar -c -T - | tar -x -C "$cars" --no-same-owner --transform='s|^coches/||'
    save "$cars" "chore: lo último de coches/, en open-city

Open-City: $(head_of "$game")" "${own[@]}" "${in_cars[@]}" <"$tmp/new"
elif [ -n "$there" ]; then
    ! grep -qE '^(crates|data|assets)/' <<<"$there" || die "Eso es del juego: cámbialo en open-city, y no en car-editor: $there"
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
    # Pone al día Cargo.lock y dice si falta por copiar algo de lo que esos crates necesitan.
    (cd "$cars" && PATH=$HOME/.cargo/bin:$PATH cargo check -q --workspace) ||
        broken="CUIDADO: car-editor no compila con lo que se ha copiado. No lo subas. Si falta un fichero del juego, añádelo a «shared» en tools/sincronizar.sh."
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
[ -z "$broken" ] || echo "$broken"
if git -C "$rebuild" fetch -q upstream 2>/dev/null; then
    new=$(git -C "$rebuild" rev-list --count main..upstream/main)
    [ "$new" = 0 ] || echo "city-reconstruction: su autor tiene $new cambios nuevos. Para verlos: git -C $rebuild log -p main..upstream/main"
fi
[ -z "$broken" ]
