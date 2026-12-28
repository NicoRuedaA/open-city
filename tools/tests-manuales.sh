#!/bin/bash
# Tests de aceptación F1–F3 (documento 06 §5) de disparo MANUAL.
# Petición de Nico (2026-12-19): nada de CI ni disparo automático; se lanzan
# solo cuando él quiere, con este script. Los tests nuevos van marcados
# #[ignore] (cargo test normal no los ejecuta); el script incluye además, por
# nombre, los criterios que ya tenían test automático en el repo.
#
# Uso:  tools/tests-manuales.sh
# El criterio de rendimiento F1 (p99 ≤ 16,7 ms entrando al interior) es una
# medición con ventana en la plataforma de referencia, no un test:
#   OC_BENCH=1 cargo run --release -p city_app   (docs/MEDICION_F1.md)
set -u
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:/Users/Mac/.cargo/bin:/Users/Mac/.unity/bin:$PATH"
cd "$(dirname "$0")/.." || exit 1
fail=0
run() {
    echo
    echo "== $*"
    "$@" || fail=1
}

# F1: destrucción + guardar/recargar, hash no coincidente, malla/colisionador
# desactivados tras recargar, vectores ParcelId.
run cargo test -p city_sim --test f1_delta_log -- \
    destroy_save_reload_keeps_cascade_collapsed \
    log_with_mismatching_structural_hash_is_not_applied
run cargo test -p city_app --test f1_ecs_collapse -- \
    collapsed_nodes_hidden_in_lod0_lod1_and_colliders_disabled_after_reload
run cargo test -p city_types --lib -- parcel_id_vectors

# F2: parcelas inválidas rechazadas, procgen byte a byte, créditos CC-BY.
# (golden_digests vigila la igualdad entre plataformas y ya es automático.)
run cargo test -p city_procgen --lib -- golden_digests
run cargo test --workspace -- --ignored manual_f2_

# F3: peatón acera → planta 2 por portal/escalera, ruta por el hueco tras
# WallBreached, 0 colisiones IA en 10.000 ticks con semilla fija.
run cargo test -p city_stream --test f3_pednav -- \
    pilot_route_from_sidewalk_to_floor_2_uses_portal_and_stairs \
    wall_breach_opens_a_shorter_route_through_the_gap
run cargo test -p city_sim --lib -- ten_thousand_ticks_without_collisions

# Gente de npcs/fabrica y jugador: selección residente y presupuestos del manifiesto.
run cargo test -p city_app --test manual_aceptacion -- --ignored manual_rocketbox_

echo
if [ "$fail" -eq 0 ]; then
    echo "TODOS LOS TESTS MANUALES DE ACEPTACIÓN PASAN"
else
    echo "HAY FALLOS (ver arriba)"
fi
exit "$fail"
