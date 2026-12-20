#!/bin/bash
# Rendimiento jugable de Open City (petición de Nico, 2026-12-20).
#
# Uso:  ./tools/rendimiento.sh
#
# Compila en release y arranca el juego normal, sin rutas ni demos, con un
# overlay de rendimiento en pantalla (FPS, fotograma medio, p95/p99 de los
# últimos ~600 fotogramas y peor de la sesión; F3 lo oculta/muestra).
# Al salir queda el resumen de tu sesión libre en logs/rendimiento-<fecha>.log
# (y copia en logs/ultimo.log): FPS medio, percentiles, fotogramas sobre
# 16,7 y 33,3 ms, peor fotograma, resolución y commit.
#
# Sin vsync, para ver el coste real jugando; el compositor (Hyprland/Wayland)
# puede seguir capando la presentación al refresco del monitor: si los FPS
# se clavan en el refresco, sospecha cap del compositor, no coste del juego.
set -u
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
cd "$(dirname "$0")/.." || exit 1

mkdir -p logs
STAMP="$(date +%Y%m%d-%H%M%S)"
LOG="logs/rendimiento-$STAMP.log"

{
    echo "== Open City: rendimiento jugable =="
    echo "Fecha:      $(date '+%Y-%m-%d %H:%M:%S %Z')"
    echo "Commit:     $(git rev-parse --short HEAD 2>/dev/null) $(git log -1 --format=%s 2>/dev/null)"
    [ -n "$(git status --porcelain 2>/dev/null)" ] && echo "Árbol:      con cambios sin commitear"
    echo "Máquina:    $(hostname) · $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | sed 's/^ //') · $(free -g | awk '/^Mem:/{print $2}') GB RAM"
    if command -v nvidia-smi >/dev/null; then
        echo "GPU:        $(nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv,noheader)"
    fi
    echo "Modo:       juego libre, sin vsync (Hyprland puede capar al refresco del monitor)"
    echo "Objetivo:   60 FPS (p99 ≤ 16,7 ms, ningún fotograma > 33,3 ms)"
    echo
} >"$LOG"

echo "Compilando en release…"
if ! cargo build --release -p city_app; then
    echo "ERROR: la compilación falló; no se arranca el juego."
    exit 1
fi

echo "Arrancando Open City con overlay de rendimiento (F3 oculta/muestra)."
echo "Al salir, el resumen de la sesión queda en $LOG"
OC_PERF=1 OC_NO_VSYNC=1 OC_PERF_LOG="$LOG" ./target/release/open-city
code=$?

cp "$LOG" logs/ultimo.log 2>/dev/null
echo
cat "$LOG"
echo
echo "Log: $LOG (copia en logs/ultimo.log)"
exit "$code"
