#!/usr/bin/env python3
"""Rueda los planos del tráiler con el juego compilado, sin abrir nada en el escritorio.

    tools/trailer/rueda.py --salida <carpeta> [--formato horizontal|vertical|ambos] [--escala 1] [plano ...]

Deja `<plano>-<formato>.mp4` y, al lado, `.json` (qué suena y cuándo) y `.log`. Sin planos los
rueda todos. Los planos están en `planos.json`: ver `crates/city_app/src/film.rs`.

Necesita `weston` para pintar en una pantalla invisible (o `--weston <orden>`, la orden que abre
una: recibe `--width`, `--height` y `--socket`) y ffmpeg.
"""
import argparse, json, os, shlex, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SIZES = {"horizontal": (1920, 1080), "vertical": (1080, 1920)}


def film(name, plan, form, args):
    w, h = (int(n * args.escala) // 2 * 2 for n in SIZES[form])
    out = args.salida / f"{name}-{form}.mp4"
    socket = f"oc-rodaje-{os.getpid()}-{name}-{form}"
    run = Path(os.environ.get("XDG_RUNTIME_DIR") or f"/run/user/{os.getuid()}")
    clean = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY")}
    clean["XDG_RUNTIME_DIR"] = str(run)
    log = open(out.with_suffix(".log"), "w")
    screen = subprocess.Popen([*shlex.split(args.weston), f"--socket={socket}", f"--width={w}", f"--height={h}"], env=clean, stdout=log, stderr=log)
    try:
        for _ in range(100):
            if (run / socket).exists():
                break
            time.sleep(0.1)
        game = clean | {"WAYLAND_DISPLAY": socket, "OC_MUTE": "1", "OC_HIDE_HUD": "1", "OC_BENCH_RES": f"{w}x{h}", "OC_RODAJE": name, "OC_RODAJE_SALIDA": str(out)}
        game |= plan.get("juego", {})
        if args.coches_propios:
            game["OC_SIN_MODELOS"] = "1"
            game.pop("OC_DEMO_CAR", None)
        began = time.time()
        done = subprocess.run([ROOT / "target/release/open-city"], cwd=ROOT, env=game, stdout=log, stderr=log, timeout=args.limite).returncode
        if not (out.exists() and out.stat().st_mtime >= began):
            return 1, f"{out.name}: no se ha grabado, mira {out.stem}.log"
        return done, f"{out.name}: salida {done}, {time.time() - began:.0f} s"
    except subprocess.TimeoutExpired:
        return 1, f"{out.name}: no acabó en {args.limite} s"
    finally:
        screen.terminate()
        screen.wait()
        log.close()


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("planos", nargs="*")
    p.add_argument("--salida", type=Path, required=True)
    p.add_argument("--formato", choices=[*SIZES, "ambos"], default="ambos")
    p.add_argument("--escala", type=float, default=1.0)
    p.add_argument("--coches-propios", action="store_true", help="sin los coches de coches/listos, que son de un juego comercial")
    p.add_argument("--limite", type=float, default=300)
    p.add_argument("--a-la-vez", type=int, default=2, help="partidas a la vez: tres no caben en 8 GB de gráfica")
    p.add_argument("--weston", default="weston --backend=headless --renderer=gl --shell=kiosk --idle-time=0 --no-config")
    p.add_argument("--sonidos", action="store_true", help="además, saca los sonidos del juego a <salida>/sonidos")
    args = p.parse_args()
    args.salida = args.salida.resolve()
    args.salida.mkdir(parents=True, exist_ok=True)
    plans = json.loads((Path(__file__).parent / "planos.json").read_text())
    if unknown := set(args.planos) - set(plans):
        sys.exit(f"no hay planos {', '.join(sorted(unknown))}; hay {', '.join(plans)}")
    if args.sonidos:
        test = ["cargo", "test", "--release", "--locked", "-q", "-p", "city_app", "--lib", "manual_export_clips", "--", "--ignored"]
        subprocess.run(test, cwd=ROOT, env=os.environ | {"OC_SONIDOS": str(args.salida / "sonidos")}, check=True, stdout=subprocess.DEVNULL)
    forms = SIZES if args.formato == "ambos" else [args.formato]
    with ThreadPoolExecutor(args.a_la_vez) as pool:
        jobs = [pool.submit(film, name, plans[name], form, args) for name in args.planos or plans for form in forms]
        ends = [job.result() for job in jobs]
    print(*(text for _, text in ends), sep="\n")
    sys.exit(any(code for code, _ in ends))


if __name__ == "__main__":
    main()
