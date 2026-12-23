#!/usr/bin/env python3
"""Baja las canciones de la radio del coche y las deja listas para el juego.

    python3 -I tools/radio/importa.py <carpeta de descargas> assets/radio

Todas vienen de OpenGameArt y su autor las ofrece como CC0 (dominio público):
el programa lo comprueba en la página de cada una antes de bajarla y se para si
ha cambiado. Iguala el volumen (-16 LUFS), recorta silencios y guarda en Ogg
estéreo de 44,1 kHz. Escribe `emisoras.json` (lo que lee `radio.rs`) y
`CREDITOS.md`. Requiere red, curl y ffmpeg.
"""
import concurrent.futures as cf
import html
import json
import re
import subprocess
import sys
import urllib.parse
from pathlib import Path

# (página, archivos, título, veces que se repite el último). Las que son un
# bucle corto se repiten para que duren como una canción.
EMISORAS = [
    ("nit", "Nit FM", "electrónica", [
        ("midnight-drive", ["midnight_drive.ogg"], "Midnight Drive", 1),
        ("synth-wave", ["Synth Wave_0.mp3"], "Synth Wave", 1),
        ("slampe-synthwave-house", ["slampe_0.ogg"], "Slampe", 1),
        ("synthwave-1", ["synth_5.mp3"], "Synthwave", 1),
        ("eyeless-retrowave", ["eyeless.flac"], "Eyeless", 1),
    ]),
    ("ferro", "Ferro Rock", "rock y metal", [
        ("steel-commander", ["steel_commander_0.mp3"], "Steel Commander", 1),
        ("race-of-the-wasp", ["Race of the Wasp.wav"], "Race of the Wasp", 1),
        ("achilles", ["achilles_2.mp3"], "Achilles", 1),
        ("devoted-guard", ["devoted_guard_0.mp3"], "Devoted Guard", 1),
        ("boss-battle-9-metal", ["boss_battle_9_metal_opening.wav", "boss_battle_9_metal_loop.wav"], "Boss Battle 9", 2),
        ("action-track", ["actionTrack_0.mp3"], "Action Track", 1),
    ]),
    ("terrat", "Ràdio Terrat", "lofi y hip hop", [
        ("chill-lofi-inspired", ["ChillLofi.ogg"], "Chill Lofi", 1),
        ("funky-hip-hop-lofi-jam", ["CVP701Jam_0.ogg"], "CVP701 Jam", 1),
        ("japanese-lofi-hiphop-track", ["gods_notebook_-_main_theme.mp3"], "God's Notebook", 1),
        ("itchy", ["MrMalice - Itchy.mp3"], "Itchy", 1),
        ("lofi-hip-hop", ["lofihiphop.ogg"], "Lofi Hip Hop", 1),
    ]),
    ("passeig", "Passeig Funk", "funk y jazz", [
        ("midnight-cruiser", ["midnight_cruiser_0.mp3"], "Midnight Cruiser", 1),
        ("wednesday-night-funk-fusion", ["wednesday_night.ogg"], "Wednesday Night", 1),
        ("barriers", ["barriers_0.mp3"], "Barriers", 1),
        ("rhythm-factory", ["rhythm_factory_0.mp3"], "Rhythm Factory", 1),
        ("detour", ["detour_0.mp3"], "Detour", 1),
        ("freeway-fumes", ["freeway_fumes_0.mp3"], "Freeway Fumes", 1),
    ]),
]
WEB = "https://opengameart.org"


def curl(url, out):
    part = out.with_suffix(out.suffix + ".part")
    subprocess.run(["curl", "-sSfL", "--retry", "3", "--max-time", "600", "-C", "-", "-A", "Mozilla/5.0", url, "-o", str(part)], check=True)
    part.rename(out)


def fetch(cache, page, names):
    """Comprueba la licencia y baja los archivos. Devuelve autor y rutas."""
    web = cache / f"{page}.html"
    if not web.exists():
        curl(f"{WEB}/content/{page}", web)
    text = web.read_text(errors="replace")
    if "CC0" not in re.findall(r"license-name'?\"?>([^<]+)<", text):
        raise SystemExit(f"{page}: ya no está como CC0")
    author = html.unescape(re.search(r'field-name-author-submitter.*?<a href="/users/[^"]+"[^>]*>([^<]+)</a>', text, re.S)[1])
    links = {urllib.parse.unquote(u.split("/")[-1]): u for u in map(html.unescape, re.findall(rf'href="({WEB}/sites/default/files/[^"]+)"', text))}
    paths = []
    for i, name in enumerate(names):
        path = cache / f"{page}-{i}{Path(name).suffix}"
        if not path.exists():
            curl(links[name], path)
        paths.append(path)
    return author, paths


def duration(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)], check=True, capture_output=True, text=True)
    return float(out.stdout)


def song(cache, dest, page, names, title, times):
    author, paths = fetch(cache, page, names)
    paths = paths + paths[-1:] * (times - 1)
    out = dest / f"{page}.ogg"
    if not out.exists():
        dest.mkdir(parents=True, exist_ok=True)
        same = "".join(f"[{i}:a]aresample=44100,aformat=channel_layouts=stereo[a{i}];" for i in range(len(paths)))
        join = "".join(f"[a{i}]" for i in range(len(paths)))
        trim = "silenceremove=start_periods=1:start_threshold=-50dB"
        # El final se trata del revés: recortar el silencio y fundir. `asetpts`
        # rehace los tiempos, que si no dan una duración falsa.
        graph = (f"{same}{join}concat=n={len(paths)}:v=0:a=1,{trim},areverse,{trim},afade=t=in:d=2.5,areverse,"
                 "loudnorm=I=-16:TP=-1.5:LRA=11,aresample=44100,asetpts=N/SR/TB[o]")
        tmp = out.with_suffix(".tmp.ogg")
        subprocess.run(["ffmpeg", "-y", "-v", "error", *[a for p in paths for a in ("-i", str(p))], "-filter_complex", graph, "-map", "[o]",
                        "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "4", str(tmp)], check=True)
        tmp.rename(out)
    return dict(file=f"{dest.name}/{out.name}", title=title, artist=author, secs=round(duration(out), 2)), f"| {title} | {author} | CC0-1.0 | {WEB}/content/{page} |"


def main():
    cache, root = Path(sys.argv[1]), Path(sys.argv[2])
    cache.mkdir(parents=True, exist_ok=True)
    with cf.ThreadPoolExecutor(8) as pool:
        jobs = [(s, [pool.submit(song, cache, root / s[0], *c) for c in s[3]]) for s in EMISORAS]
        done = [(s, [j.result() for j in js]) for s, js in jobs]
    stations = [dict(id=i, name=n, genre=g, songs=[r[0] for r in rs]) for (i, n, g, _), rs in done]
    (root / "emisoras.json").write_text(json.dumps(stations, ensure_ascii=False, indent=1) + "\n")
    lines = ["# Música de la radio", "", "Generado por `tools/radio/importa.py`. Todas las canciones son de dominio público (CC0) según su página de OpenGameArt,",
             "comprobada al importarlas.", ""]
    for (_, name, genre, _), rs in done:
        lines += [f"## {name} ({genre})", "", "| Canción | Autor | Licencia | Procedencia |", "| :--- | :--- | :--- | :--- |", *[r[1] for r in rs], ""]
    (root / "CREDITOS.md").write_text("\n".join(lines))
    for s in stations:
        print(s["name"], [(c["title"], c["artist"], c["secs"]) for c in s["songs"]])


main()
