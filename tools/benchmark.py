"""Mide el rendimiento del motor en cualquier ordenador y compara commits.

    benchmark.py [correr] [opciones]     mide y escribe el informe en bench/
    benchmark.py comparar <antes.json> <después.json> [--formato md|json]
    benchmark.py tabla <eval.json> [más…] [--calidad alta]

Sin subcomando, corre `correr`: compila el juego si hace falta, arranca un escenario
por calidad y junta los números en `bench/eval-<ordenador>-<commit>-<fecha>.json`
(más un `.md` para leer y una tarjeta lista para pegar en Discord).

`comparar` enfrenta dos informes y sale con `2` si algo empeoró más de lo tolerado;
`tabla` junta varios ordenadores en una tabla. La guía completa, con el contrato
JSON que escribe el motor, está en docs/BENCHMARK.md.
"""
import argparse, json, os, platform, re, subprocess, sys, time
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
VISTAS = json.loads((HERE / "comparar" / "vistas.json").read_text(encoding="utf-8"))

ESCENARIOS = ("interiores", "ciudad", "multitud")  # como se piden en la línea de órdenes
CALIDADES = ("baja", "media", "alta")
EN_MOTOR = {"ciudad": "tour"}  # el nombre del escenario `ciudad` dentro del JSON del motor
RUST_MIN_STACK = "67108864"
PEATONES_MULTITUD = "30"


# -- de la máquina y del repositorio ---------------------------------------------------

def _run(cmd, timeout=10):
    """La salida de una orden, o cadena vacía si falla."""
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        return r.stdout.strip() if r.returncode == 0 else ""
    except (OSError, subprocess.SubprocessError):
        return ""


def cpu_model():
    system = platform.system()
    if system == "Darwin":
        return _run(["sysctl", "-n", "machdep.cpu.brand_string"])
    if system == "Linux":
        try:
            for line in Path("/proc/cpuinfo").read_text(encoding="utf-8").splitlines():
                if line.startswith("model name"):
                    return line.split(":", 1)[1].strip()
        except OSError:
            pass
        return platform.processor()
    said = _run(["powershell", "-NoProfile", "-Command", "(Get-CimInstance Win32_Processor).Name"])
    return said or platform.processor()


def ram_gb():
    system = platform.system()
    if system == "Darwin":
        said = _run(["sysctl", "-n", "hw.memsize"])
        if said.isdigit():
            return int(int(said) / 1024**3)
    if system == "Linux":
        try:
            for line in Path("/proc/meminfo").read_text(encoding="utf-8").splitlines():
                if line.startswith("MemTotal:"):
                    return int(int(line.split()[1]) / 1024**2)
        except (OSError, ValueError, IndexError):
            pass
    said = _run(["powershell", "-NoProfile", "-Command", "[int](Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB"])
    return int(said) if said.isdigit() else 0


def os_version():
    system = platform.system()
    if system == "Darwin":
        return platform.mac_ver()[0] or platform.release()
    if system == "Windows":
        return platform.release()
    try:
        for line in Path("/etc/os-release").read_text(encoding="utf-8").splitlines():
            if line.startswith("PRETTY_NAME="):
                return line.split("=", 1)[1].strip('"')
    except OSError:
        pass
    return platform.release()


def collect_machine_info():
    """Huella del ordenador que corre la medida. Nunca falla; lo que no se sepa, queda vacío."""
    return {
        "host": platform.node() or "host",
        "os": {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}.get(platform.system(), platform.system().lower()),
        "os_version": os_version(),
        "arch": platform.machine() or platform.processor(),
        "cpu": cpu_model() or "",
        "cores": os.cpu_count() or 0,
        "ram_gb": ram_gb(),
    }


def collect_git_info(root=ROOT):
    """Commit corto y si el árbol tiene cambios sin commitear."""
    return {
        "commit": _run(["git", "-C", str(root), "rev-parse", "--short", "HEAD"]) or "nogit",
        "dirty": bool(_run(["git", "-C", str(root), "status", "--porcelain"])),
    }


def sanitize(text):
    """Para nombres de archivo: sin espacios ni caracteres raros."""
    return re.sub(r"[^A-Za-z0-9._-]+", "-", text).strip("-") or "host"


# -- escenarios -------------------------------------------------------------------------

def tour_stops(city, vistas=None):
    """La ristra `OC_BENCH_TOUR` de una ciudad: sus vistas de vistas.json, o None si no tiene.

    Las paradas salen de tools/comparar/vistas.json, que es la única lista: no se duplican
    coordenadas aquí. Cada entrada ya viene como `x,y,z;lx,ly,lz`; se juntan con `|`.
    """
    paradas = (vistas if vistas is not None else VISTAS).get(city)
    return "|".join(paradas.values()) if paradas else None


def has_parcels(root, city):
    """Si la ciudad tiene parcelas: el escenario `interiores` las necesita."""
    carpeta = Path(root) / "ciudades" / city / "parcels"
    return carpeta.is_dir() and any(carpeta.iterdir())


def filter_scenarios(escenarios, root, city, vistas=None):
    """Quita los escenarios que la ciudad no puede correr. Devuelve (los que sí, avisos)."""
    que_si, avisos = [], []
    for escenario in escenarios:
        if escenario == "interiores" and not has_parcels(root, city):
            avisos.append(f"{city}: sin parcelas en ciudades/{city}/parcels/, se salta `interiores`")
        elif escenario == "ciudad" and not tour_stops(city, vistas):
            avisos.append(f"{city}: no está en tools/comparar/vistas.json, se salta `ciudad`")
        else:
            que_si.append(escenario)
    return que_si, avisos


# -- correr las medidas -----------------------------------------------------------------

def clean_env():
    """El entorno sin ninguna OC_* previa (como comparar.py) y con la pila de Rust amplia."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("OC_")}
    env["RUST_MIN_STACK"] = RUST_MIN_STACK
    return env


def find_binary(ruta, compilar):
    nombre = "open-city.exe" if os.name == "nt" else "open-city"
    juego = Path(ruta) if ruta else ROOT / "target" / "release" / nombre
    if compilar or not juego.exists():
        print("Compilando (cargo build --release -p city_app)…", flush=True)
        env = dict(os.environ)
        cargo_bin = Path.home() / ".cargo" / "bin"
        if cargo_bin.is_dir():
            env["PATH"] = f"{cargo_bin}{os.pathsep}{env.get('PATH', '')}"
        if subprocess.run(["cargo", "build", "--release", "-p", "city_app"], cwd=str(ROOT), env=env).returncode:
            sys.exit("La compilación falló.")
    if not juego.exists():
        sys.exit(f"No encuentro el juego en {juego}. Dónde está con --bin <ruta>.")
    return juego


def run_one(juego, city, escenario, calidad, res, segundos, runs_dir, gpu_passes, timeout, tag=None):
    """Una corrida del juego. Devuelve el JSON que escribió el motor, o un dict con `error`."""
    sello = datetime.now().strftime("%Y%m%d-%H%M%S")
    ruta = runs_dir / f"{escenario}-{city}-{calidad}-{sello}.json"
    tag = tag or escenario
    env = clean_env()
    env.update({
        "OC_CIUDAD": city, "OC_CALIDAD": calidad, "OC_BENCH_RES": res,
        "OC_BENCH_JSON": str(ruta), "OC_BENCH_TAG": tag,
        "OC_HORA": "16", "OC_LLUVIA": "0", "OC_MUTE": "1", "OC_RADIO": "no", "OC_HIDE_HUD": "1",
    })
    if escenario == "interiores":
        env["OC_BENCH"] = "1"
    elif escenario == "ciudad":
        paradas = tour_stops(city)
        if not paradas:
            return {"scenario": EN_MOTOR.get(escenario, escenario), "city": city, "quality": calidad,
                    "tag": tag, "error": f"{city} no está en tools/comparar/vistas.json"}
        env["OC_BENCH"] = "tour"
        env["OC_BENCH_TOUR"] = paradas
        env["OC_BENCH_SECS"] = str(segundos)
    elif escenario == "multitud":
        env["OC_ROCKETBOX_BENCH"] = PEATONES_MULTITUD
    if gpu_passes:
        env["OC_PERF_GPU"] = "1"
    try:
        r = subprocess.run([str(juego)], cwd=str(ROOT), env=env, capture_output=True, text=True, timeout=timeout)
        salida = (r.stdout or "") + (r.stderr or "")
    except subprocess.TimeoutExpired as e:
        salida = ""
        for parte in (e.stdout, e.stderr):
            salida += parte.decode(errors="replace") if isinstance(parte, bytes) else (parte or "")
        return {"scenario": EN_MOTOR.get(escenario, escenario), "city": city, "quality": calidad,
                "tag": tag, "error": f"no acabó en {timeout} s", "salida": salida[-2000:]}
    try:
        run = json.loads(ruta.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {"scenario": EN_MOTOR.get(escenario, escenario), "city": city, "quality": calidad,
                "tag": tag, "error": "el juego no escribió OC_BENCH_JSON", "salida": salida[-2000:]}
    run.setdefault("scenario", EN_MOTOR.get(escenario, escenario))
    run.setdefault("city", city)
    run.setdefault("quality", calidad)
    run.setdefault("tag", tag)
    return run


def verdict_word(stats):
    """El veredicto de una corrida: el motor ya dice si pasa los 60 fps."""
    return "bien" if stats.get("passes_60fps") else "mal"


def summarize(runs):
    """Puntuación (FPS medio de todas las corridas) y veredicto por calidad."""
    ok = [r for r in runs if r.get("stats")]
    score = round(sum(float(r["stats"].get("fps_mean") or 0) for r in ok) / len(ok), 1) if ok else None
    veredictos = {}
    for calidad in CALIDADES:
        suyas = [r for r in ok if r.get("quality") == calidad]
        if not suyas:
            veredictos[calidad] = None
        else:
            veredictos[calidad] = "bien" if all(verdict_word(r["stats"]) == "bien" for r in suyas) else "mal"
    return {"score": score, "verdicts": veredictos, "runs_ok": len(ok), "runs_failed": len(runs) - len(ok)}


# -- informes ---------------------------------------------------------------------------

def discord_card(report):
    """Tarjeta Markdown compacta, lista para copiar y pegar en Discord."""
    machine, git, config = report["machine"], report["git"], report["config"]
    ok = [r for r in report["runs"] if r.get("stats")]
    gpu = next((r.get("gpu") for r in ok if r.get("gpu")), None)
    if gpu:
        grafica = f"{gpu.get('name', '?')} ({gpu.get('backend', '?')})"
    else:
        grafica = "GPU desconocida"
    cambia = " · con cambios" if git.get("dirty") else ""
    lines = [
        f"**Open City · benchmark** · `{git['commit']}`{cambia}",
        f"{machine['host']} · {grafica} · {config['city']} · {config['resolution']} · {machine['os']} {machine.get('os_version', '')}",
        "",
        "| escenario | calidad | FPS | 1 % low | p99 ms | carga s | veredicto |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for r in report["runs"]:
        s = r.get("stats")
        if not s:
            lines.append(f"| {r.get('scenario', '?')} | {r.get('quality', '?')} | — | — | — | — | falló |")
            continue
        carga = (r.get("load_ms") or 0) / 1000
        lines.append(f"| {r.get('scenario')} | {r.get('quality')} | {float(s.get('fps_mean') or 0):.1f}"
                     f" | {float(s.get('fps_1pct_low') or 0):.1f} | {float(s.get('p99_ms') or 0):.1f}"
                     f" | {carga:.1f} | {verdict_word(s)} |")
    return "\n".join(lines)


def markdown_report(report):
    """El informe `.md`: para leerlo con calma."""
    machine, git, config = report["machine"], report["git"], report["config"]
    lines = [
        f"# Benchmark · {machine['host']}",
        "",
        f"- Commit: `{git['commit']}`" + (" (árbol con cambios sin commitear)" if git.get("dirty") else ""),
        f"- Máquina: {machine.get('cpu') or 'CPU desconocida'} · {machine.get('cores')} núcleos ·"
        f" {machine.get('ram_gb')} GB RAM · {machine['os']} {machine.get('os_version', '')} ({machine.get('arch')})",
        f"- Config: ciudad `{config['city']}`, resolución {config['resolution']},"
        f" {config['seconds']} s por recorrido, gpu-passes {'sí' if config['gpu_passes'] else 'no'}",
        "",
    ]
    for r in report["runs"]:
        s = r.get("stats")
        lines += [f"## {r.get('scenario')} · {r.get('city')} · calidad {r.get('quality')}", ""]
        if not s:
            lines += [f"Falló: {r.get('error')}", ""]
            if r.get("salida"):
                lines += ["```", r["salida"], "```", ""]
            continue
        lines += [
            f"- FPS medio **{s.get('fps_mean')}** · 1 % low {s.get('fps_1pct_low')} · 0,1 % low {s.get('fps_01pct_low')}",
            f"- Fotograma: p50 {s.get('p50_ms')} ms · p95 {s.get('p95_ms')} ms · p99 {s.get('p99_ms')} ms · el peor {s.get('max_ms')} ms",
            f"- Sobre 16,7 ms: {s.get('over_16_7ms')} · sobre 33,3 ms: {s.get('over_33_3ms')} · veredicto: {verdict_word(s)}",
            f"- Carga: {r.get('load_ms')} ms · {r.get('duration_s')} s medidos · {r.get('warmup_frames')} fotogramas de calentamiento",
            f"- GPU: {(r.get('gpu') or {}).get('name', '?')} · {(r.get('gpu') or {}).get('backend', '?')}"
            f" · {(r.get('gpu') or {}).get('device_type', '?')}",
            "",
        ]
        if r.get("gpu_passes_ms"):
            lines += ["Pasadas de la GPU:", ""]
            lines += [f"- {p.get('name')}: {p.get('ms')} ms" for p in r["gpu_passes_ms"]]
            lines += [""]
    resumen = report["summary"]
    veredictos = ", ".join(f"{q} {v if v else '—'}" for q, v in resumen["verdicts"].items())
    lines += [
        "## Resumen", "",
        f"- Puntuación (FPS medio de todas las corridas): {resumen['score']}",
        f"- Veredicto por calidad: {veredictos}",
        f"- Corridas: {resumen['runs_ok']} bien · {resumen['runs_failed']} fallidas",
        "",
    ]
    return "\n".join(lines)


# -- comparar A/B -----------------------------------------------------------------------

def run_key(r):
    return (r.get("scenario"), r.get("city"), r.get("quality"))


def _compare_stats(a, b, umbral_fps, umbral_p99):
    """El estado de una misma corrida antes y después. Lo malo: FPS que baja, p99 que sube."""
    sa, sb = a["stats"], b["stats"]

    def delta(campo):
        x, y = sa.get(campo), sb.get(campo)
        if x is None or y is None or x == 0:
            return None
        return [x, y, (y - x) / x * 100]

    fps, low, p99 = delta("fps_mean"), delta("fps_1pct_low"), delta("p99_ms")
    sube_fps = baja_fps = 0.0
    for d in (fps, low):
        if d:
            sube_fps, baja_fps = max(sube_fps, d[2]), max(baja_fps, -d[2])
    sube_p99 = max(p99[2], 0) if p99 else 0.0
    baja_p99 = max(-p99[2], 0) if p99 else 0.0
    if baja_fps > umbral_fps or sube_p99 > umbral_p99:
        estado = "REGRESIÓN"
    elif sube_fps > umbral_fps or baja_p99 > umbral_p99:
        estado = "MEJORA"
    elif baja_fps > umbral_fps / 2 or sube_p99 > umbral_p99 / 2:
        estado = "AVISO"
    else:
        estado = "IGUAL"
    return {"key": run_key(a), "estado": estado, "fps_mean": fps, "fps_1pct_low": low, "p99_ms": p99}


def compare_evals(before, after, umbral_fps=5.0, umbral_p99=5.0):
    """Empareja por (escenario, ciudad, calidad) y dictamina cada fila.

    REGRESIÓN: algo empeoró más del umbral. AVISO: empeoró, pero menos del umbral.
    MEJORA: mejoró más del umbral. IGUAL: todo lo demás. Falta una corrida: AVISO.
    """
    antes = {run_key(r): r for r in before.get("runs", [])}
    despues = {run_key(r): r for r in after.get("runs", [])}
    rows = []
    for k in sorted(set(antes) | set(despues), key=str):
        a, b = antes.get(k), despues.get(k)
        if not (a and b and a.get("stats") and b.get("stats")):
            rows.append({"key": k, "estado": "AVISO", "nota": "falta la corrida o sus números"})
        else:
            rows.append(_compare_stats(a, b, umbral_fps, umbral_p99))
    return {"regressions": sum(1 for r in rows if r["estado"] == "REGRESIÓN"), "rows": rows}


def _par(vals):
    """`94.0 → 80.2 (-14.7 %)`; sin datos, `—`."""
    if not vals:
        return "—"
    a, b, d = vals
    return f"{float(a):.1f} → {float(b):.1f} ({d:+.1f} %)"


def compare_markdown(antes, despues, comp):
    lines = [
        f"# A/B: {antes} → {despues}", "",
        "| escenario | ciudad | calidad | FPS medio | 1 % low | p99 ms | estado |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for row in comp["rows"]:
        sc, city, q = row["key"]
        if "nota" in row:
            lines.append(f"| {sc} | {city} | {q} | — | — | — | AVISO ({row['nota']}) |")
        else:
            lines.append(f"| {sc} | {city} | {q} | {_par(row['fps_mean'])} | {_par(row['fps_1pct_low'])}"
                         f" | {_par(row['p99_ms'])} | {row['estado']} |")
    if comp["regressions"]:
        lines += ["", f"**{comp['regressions']} regresión(es): el cambio empeora el rendimiento.**"]
    else:
        lines += ["", "Sin regresiones: el cambio no empeora el rendimiento."]
    return "\n".join(lines)


# -- tabla de varios ordenadores --------------------------------------------------------

def multi_table(paths, calidad=None):
    """Una tabla Markdown con las corridas de varios informes; con `calidad`, solo esa, ordenada por FPS."""
    rows = []
    for p in paths:
        report = json.loads(Path(p).read_text(encoding="utf-8"))
        machine = report.get("machine", {})
        config = report.get("config", {})
        for r in report.get("runs", []):
            s = r.get("stats")
            if not s or (calidad and r.get("quality") != calidad):
                continue
            res = r.get("resolution") or config.get("resolution")
            res = res if isinstance(res, str) else "x".join(str(v) for v in res or [])
            rows.append({
                "host": machine.get("host", "?"),
                "gpu": (r.get("gpu") or {}).get("name", "?"),
                "cpu": machine.get("cpu", "?"),
                "so": f"{machine.get('os', '?')} {machine.get('os_version', '')}".strip(),
                "res": res or "?",
                "ciudad": r.get("city") or config.get("city", "?"),
                "escenario": r.get("scenario", "?"),
                "calidad": r.get("quality", "?"),
                "fps": float(s.get("fps_mean") or 0),
                "low": float(s.get("fps_1pct_low") or 0),
                "p99": float(s.get("p99_ms") or 0),
                "carga": (r.get("load_ms") or 0) / 1000,
            })
    if calidad:
        rows.sort(key=lambda r: r["fps"], reverse=True)
    lines = [
        "| ordenador | GPU | CPU | SO | resolución | ciudad | escenario | calidad | FPS | 1 % low | p99 ms | carga s |",
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    lines += [f"| {r['host']} | {r['gpu']} | {r['cpu']} | {r['so']} | {r['res']} | {r['ciudad']} | {r['escenario']}"
              f" | {r['calidad']} | {r['fps']:.1f} | {r['low']:.1f} | {r['p99']:.1f} | {r['carga']:.1f} |"
              for r in rows]
    return "\n".join(lines)


# -- órdenes ----------------------------------------------------------------------------

def parse_list(texto, validos, nombre):
    valores = [v.strip() for v in (texto or "").split(",") if v.strip()]
    if not valores:
        sys.exit(f"--{nombre} está vacío; son {'/'.join(validos)}")
    mal = [v for v in valores if v not in validos]
    if mal:
        sys.exit(f"--{nombre}: {', '.join(mal)} no vale; son {'/'.join(validos)}")
    return valores


def cmd_run(args):
    calidades = ["alta"] if (args.rapido and not args.calidades) else parse_list(args.calidades, CALIDADES, "calidades")
    segundos = args.segundos if args.segundos is not None else (8 if args.rapido else 12)
    escenarios = parse_list(args.escenarios, ESCENARIOS, "escenarios")
    juego = find_binary(args.bin, args.compilar)
    escenarios, avisos = filter_scenarios(escenarios, ROOT, args.ciudad)
    for aviso in avisos:
        print("· " + aviso)
    if not escenarios:
        sys.exit("Nada que medir: la ciudad no puede con ningún escenario.")
    salida = Path(args.salida)
    runs_dir = salida / "runs"
    runs_dir.mkdir(parents=True, exist_ok=True)

    runs = []
    for escenario in escenarios:
        for calidad in calidades:
            print(f"{escenario} · {args.ciudad} · {calidad}…", flush=True)
            r = run_one(juego, args.ciudad, escenario, calidad, args.res, segundos, runs_dir,
                        args.gpu_passes, args.timeout)
            s = r.get("stats")
            if s:
                print(
                    f"  {float(s.get('fps_mean') or 0):.1f} FPS · 1 % low {float(s.get('fps_1pct_low') or 0):.1f}"
                    f" · p99 {float(s.get('p99_ms') or 0):.1f} ms · {verdict_word(s)}",
                    flush=True,
                )
            else:
                print(f"  falló: {r.get('error')}", flush=True)
            runs.append(r)

    report = {
        "schema_version": 1,
        "machine": collect_machine_info(),
        "git": collect_git_info(),
        "config": {"bin": str(juego), "city": args.ciudad, "qualities": calidades,
                   "scenarios": [EN_MOTOR.get(e, e) for e in escenarios], "resolution": args.res,
                   "seconds": segundos, "gpu_passes": args.gpu_passes, "timeout": args.timeout},
        "runs": runs,
        "summary": summarize(runs),
    }
    sello = datetime.now().strftime("%Y%m%d-%H%M%S")
    stem = f"eval-{sanitize(report['machine']['host'])}-{report['git']['commit']}-{sello}"
    (salida / f"{stem}.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (salida / f"{stem}.md").write_text(markdown_report(report) + "\n", encoding="utf-8")
    print()
    print(f"Informe: {salida / (stem + '.json')} (y .md para leerlo)")
    print()
    print(discord_card(report))
    if report["summary"]["runs_ok"] == 0:
        return 1
    return 0


def cmd_compare(args):
    before = json.loads(Path(args.antes).read_text(encoding="utf-8"))
    after = json.loads(Path(args.despues).read_text(encoding="utf-8"))
    comp = compare_evals(before, after, args.umbral_fps, args.umbral_p99)
    if args.formato == "json":
        print(json.dumps(comp, ensure_ascii=False, indent=2))
    else:
        print(compare_markdown(args.antes, args.despues, comp))
    return 2 if comp["regressions"] else 0


def cmd_table(args):
    print(multi_table(args.archivos, args.calidad))
    return 0


def make_parser():
    parser = argparse.ArgumentParser(prog="benchmark.py", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command")

    correr = sub.add_parser("correr", help="mide y escribe el informe en bench/")
    correr.add_argument("--bin", help="ruta al juego compilado (por defecto, target/release/open-city[.exe])")
    correr.add_argument("--compilar", action="store_true", help="compilar aunque ya exista el binario")
    correr.add_argument("--ciudad", default="palma", help="ciudad a medir (por defecto, palma)")
    correr.add_argument("--calidades", help="lista separada por comas (por defecto, baja,media,alta)")
    correr.add_argument("--rapido", action="store_true", help="solo calidad alta y 8 s por recorrido")
    correr.add_argument("--escenarios", default="interiores,ciudad,multitud",
                        help="lista separada por comas (por defecto, los tres)")
    correr.add_argument("--res", default="1920x1080", help="resolución de la medida")
    correr.add_argument("--segundos", type=int, help="duración de cada recorrido (por defecto, 12; --rapido, 8)")
    correr.add_argument("--gpu-passes", action="store_true", help="medir también cada pasada de la GPU (OC_PERF_GPU=1)")
    correr.add_argument("--salida", default="bench", help="carpeta del informe (por defecto, bench/)")
    correr.add_argument("--timeout", type=int, default=180, help="segundos antes de cortar una corrida")

    comparar = sub.add_parser("comparar", help="¿empeora algo de un commit a otro?")
    comparar.add_argument("antes", help="informe JSON del commit de antes")
    comparar.add_argument("despues", help="informe JSON del commit de después")
    comparar.add_argument("--umbral-fps", type=float, default=5.0,
                         help="caída de FPS medio o 1 %% low tolerada, en %% (por defecto, 5)")
    comparar.add_argument("--umbral-p99", type=float, default=5.0,
                         help="subida de p99 ms tolerada, en %% (por defecto, 5)")
    comparar.add_argument("--formato", choices=["md", "json"], default="md")

    tabla = sub.add_parser("tabla", help="junta varios informes en una tabla")
    tabla.add_argument("archivos", nargs="+", help="informes JSON de uno o más ordenadores")
    tabla.add_argument("--calidad", choices=list(CALIDADES), help="solo esa calidad, ordenada por FPS")
    return parser


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if not argv or argv[0] not in ("correr", "comparar", "tabla"):
        argv = ["correr", *argv]  # sin subcomando, `correr`
    args = make_parser().parse_args(argv)
    if args.command == "comparar":
        return cmd_compare(args)
    if args.command == "tabla":
        return cmd_table(args)
    return cmd_run(args)


if __name__ == "__main__":
    sys.exit(main())
