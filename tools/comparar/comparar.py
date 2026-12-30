"""Las mismas vistas, siempre desde el mismo sitio y a la misma hora, para ver qué cambia una mejora.

    comparar.py saca <juego compilado> <carpeta> [ciudad …]
    comparar.py mide <juego compilado> <carpeta> [ciudad …]
    comparar.py pagina <carpeta de antes> <carpeta de después> <salida.html> [carpeta de fotos]

`saca` guarda una imagen por vista (`<ciudad>-<vista>.png`); `mide`, lo que tarda un fotograma quieto en
la primera vista de cada ciudad (`<ciudad>.log`). `pagina` lo pone todo junto con una cortina para pasar
de antes a después. Las fotos (`<ciudad>-<vista>.webp` o `.jpg`) son para mirar: no entran en el juego.

Las vistas están en `vistas.json`: ojo;hacia dónde mira, en metros del juego, o
`follow:` y a cuánto queda del protagonista. Las ciudades de fuera de
`ciudades/` se buscan en `OC_CIUDADES`. `LANZA` es la orden que abre el juego sin que se vea, si la hay.
`EXTRA` son más variables («OC_LUZ=0 OC_DESGASTE=0»).
"""
import html, json, os, re, shlex, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
VIEWS = json.loads((HERE / "vistas.json").read_text())
FIRST, STEP = 22.0, 5.0  # segundos hasta la primera imagen, y entre una y otra: que cargue cada sitio


def folder(city):
    """Carpeta que contiene la ciudad, o None si no está."""
    for base in (ROOT / "ciudades", *map(Path, filter(None, [os.environ.get("OC_CIUDADES")]))):
        if (base / city / "city.toml").exists():
            return base.resolve()


def launch(game, city, extra):
    clean = {k: v for k, v in os.environ.items() if not k.startswith("OC_") or k == "OC_LIMITE"}
    clean.setdefault("RUST_MIN_STACK", "67108864")
    fixed = {"OC_CIUDADES": folder(city), "OC_CIUDAD": city, "OC_HIDE_HUD": 1, "OC_MUTE": 1, "OC_RADIO": "no", "OC_HORA": 16, "OC_LLUVIA": 0}
    asked = dict(v.split("=", 1) for v in os.environ.get("EXTRA", "").split())
    env = [f"{k}={v}" for k, v in {**fixed, **extra, **asked}.items()]
    start = time.time()
    run = subprocess.run([*shlex.split(os.environ.get("LANZA", "env")), *env, str(Path(game).resolve())], cwd=ROOT, env=clean, capture_output=True, text=True)
    print(f"{city}: {time.time() - start:.0f} s, salida {run.returncode}", flush=True)
    return run.stdout + run.stderr


def shoot(game, out, cities):
    for city in cities:
        names = list(VIEWS[city])
        times = [FIRST + i * STEP for i in range(len(names))]
        said = launch(game, city, {"OC_CAM": "|".join(VIEWS[city].values()), "OC_SHOT_TIME": ",".join(map(str, times)), "OC_SCREENSHOT": out / "x.png", "OC_BENCH_RES": "1440x810"})
        (out / f"{city}.txt").write_text(said)
        for name, t in zip(names, times):
            shot = out / f"x-t{int(t * 1000)}.png"
            if shot.exists():
                shot.rename(out / f"{city}-{name}.png")
            else:
                print(f"  falta {city}-{name}: mira {out / city}.txt")


def measure(game, out, cities):
    """Con la carga dentro: por eso se mira el fotograma normal y no la media. No abrir nada más mientras."""
    os.environ.setdefault("OC_LIMITE", "45")  # el juego no se cierra solo: se corta, y el registro ya está escrito
    for city in cities:
        view = next(iter(VIEWS[city].values()))
        log = out / f"{city}.log"
        launch(game, city, {"OC_CAM": view, "OC_PERF": 1, "OC_PERF_GPU": 1, "OC_NO_VSYNC": 1, "OC_PERF_LOG": log})
        print("  " + (figures(log) or "sin medida"))


def figures(log):
    """El fotograma normal, el lento y lo que pone la gráfica."""
    said = log.read_text() if log.exists() else ""
    frame, card = re.search(r"p50 ([\d.]+) · p95 ([\d.]+)", said), re.search(r"([\d.]+)  TOTAL", said)
    if not frame:
        return ""
    return f"{frame[1]} ms el fotograma normal, {frame[2]} ms los lentos (uno de cada veinte)" + (f", {card[1]} ms de gráfica" if card else "")


STYLE = """body{margin:0;background:#16181b;color:#e8e6e1;font:16px/1.5 system-ui}main{max-width:1200px;margin:auto;padding:24px}
h2{margin:40px 0 4px}p{color:#a9a69f;margin:4px 0}.c{position:relative;margin:12px 0;overflow:hidden;border-radius:6px}.c img{display:block;width:100%}
.c .b{position:absolute;inset:0;clip-path:inset(0 0 0 var(--x,50%))}.c:after{content:"";position:absolute;top:0;bottom:0;left:var(--x,50%);width:2px;background:#fff}
.c span{position:absolute;top:10px;padding:2px 10px;border-radius:4px;background:#000a;z-index:1}input{width:100%}.f{max-width:60%;border-radius:6px}"""


def page(before, after, to, photos=None):
    link = lambda p: html.escape(os.path.relpath(p, to.parent))
    out = [f'<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Antes y después</title><style>{STYLE}</style><main><h1>Antes y después</h1><p>Misma cámara, misma hora y mismo tiempo. Mueve la barra.</p>']
    for city, views in VIEWS.items():
        for name in views:
            a, b = (d / f"{city}-{name}.png" for d in (before, after))
            if not (a.exists() and b.exists()):
                continue
            out.append(f'<h2>{city} · {name}</h2>')
            if name == next(iter(views)) and figures(before / f"{city}.log") and figures(after / f"{city}.log"):
                out.append(f'<p>Antes: {figures(before / f"{city}.log")}. Después: {figures(after / f"{city}.log")}.</p>')
            out.append(f'<div class="c"><span style="left:10px">antes</span><span style="right:10px">después</span><img src="{link(a)}" alt="antes"><img class="b" src="{link(b)}" alt="después"></div><input type="range" value="50" aria-label="antes o después" oninput="this.previousElementSibling.style.setProperty(\'--x\',this.value+\'%\')">')
            for photo in sorted(photos.glob(f"{city}-{name}.*")) if photos else []:
                out.append(f'<p>La foto de verdad:</p><img class="f" src="{link(photo)}" alt="foto">')
    to.write_text("\n".join(out) + "</main></html>\n")
    print(to)


def main(what, *rest):
    if what == "pagina":
        a, b, to, *photos = map(lambda p: Path(p).resolve(), rest)
        return page(a, b, to, *photos)
    game, out, *cities = rest
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    cities = [c for c in (cities or VIEWS) if folder(c) or print(f"{c}: no está")]
    {"saca": shoot, "mide": measure}[what](game, out, cities)


if __name__ == "__main__":
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
