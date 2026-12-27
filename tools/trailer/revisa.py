#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2", "pillow>=11"]
# ///
"""Busca, fotograma a fotograma, fallos en los planos en los que el protagonista anda.

    tools/trailer/revisa.py <carpeta de los planos>

Mira solo el tramo que entra en el montaje (`CUTS`). Avisa si mueve las piernas sin avanzar, si avanza
sin moverlas, si pasa demasiado tiempo sin apoyar un pie, si el que apoya resbala, si lleva la postura
de ir por el aire o si algo macizo lo tapa. Los datos los apunta `film.rs` en el `.json` de cada plano.
"""
import json, math, sys
from pathlib import Path

from monta import CUTS, SIZES, begins

PLANS = json.loads(Path(__file__).with_name("planos.json").read_text())
FPS = 60


def check(name, form, begin, long, events):
    pace = lambda t: next((p for at, p in reversed(PLANS[name].get("ritmo", [])) if t >= at - 1e-4), 1.0)
    steps = [e for e in events if e["que"] == "paso" and begin - 1e-3 <= e["t"] <= begin + long + 1e-3]
    if not steps:
        return True
    still = sliding = longest = loose = slips = air = hidden = 0
    speeds = []
    for a, b in zip(steps, steps[1:]):
        dt = (b["t"] - a["t"]) * pace(a["t"])
        flat = lambda k: math.dist((a[k][0], a[k][2]), (b[k][0], b[k][2])) / dt
        body, legs = flat("en"), a["piernas_ms"]
        speeds.append(body)
        still += legs > 0.8 and body < 0.5 * legs
        sliding += body > 0.8 and legs < 0.5 * body
        # Apoya el pie que tiene la puntera a menos de 13 cm del suelo.
        down = [k for k in ("izq", "der") if a[k][1] - (a["en"][1] - 1.0) < 0.13]
        loose = 0 if down else loose + dt * FPS
        slips += bool(down) and min(map(flat, down)) > 2.5
        longest = max(longest, loose)
        air += a["aire"] > 0.3
        hidden += a["tapado_a_m"] is not None
    n = len(steps) - 1
    # Corriendo hay un instante con los dos pies en el aire, y al girar de golpe el apoyo pivota.
    good = not (still or sliding or air) and longest <= 12 and slips <= n * 0.15
    print(f"{'bien' if good else 'MAL '} {name}-{form}: {n} fotogramas, avanza a {min(speeds):.1f}-{max(speeds):.1f} m/s; anda sin avanzar {still}, "
          f"avanzar sin andar {sliding}, el apoyo resbala {slips}, sin pisar {longest / FPS:.2f} s seguidos, postura de salto {air}, tapado {hidden}")
    return good


def main():
    shots, good = Path(sys.argv[1]), True
    for form in SIZES:
        for name, begin, long in CUTS:
            good &= check(name, form, begins(begin, form), long, json.loads((shots / f"{name}-{form}.mp4.json").read_text()))
    sys.exit(not good)


if __name__ == "__main__":
    main()
