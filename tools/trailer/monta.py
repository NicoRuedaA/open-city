#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2", "pillow>=11"]
# ///
"""Monta el tráiler con los planos de `rueda.py`: cortes al compás, rótulos, efectos y música.

    tools/trailer/monta.py <carpeta de los planos> --letra <fuente.ttf> [--formato ambos]
        [--cancion <audio> --cancion-desde <s> --cancion-golpe <s>] [--sin-musica] [--logo <png>]

Deja `trailer-<formato>.mp4` en esa carpeta. Los efectos son los sonidos del juego (`rueda.py
--sonidos`) colocados donde dice el `.json` de cada plano. La música es propia, compuesta aquí a
120 golpes por minuto, como los bailes. Con `--cancion` se usa otra: empieza por
`--cancion-desde` y, con la explosión, salta a `--cancion-golpe`. Con `--sin-musica`
quedan solo los efectos, para poner la canción en la propia red social. Con `--logo` el título
escrito se cambia por esa imagen, que debe tener el fondo transparente.
"""
import argparse, json, math, subprocess, tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

RATE, FPS, BEAT = 44100, 60, 0.375  # 160 pulsos por minuto
SIZES = {"horizontal": (1920, 1080), "vertical": (1080, 1920)}
# Plano, desde qué segundo suyo y cuánto dura. Todo cae en el compás. Las persecuciones salen
# distintas en cada toma: si se vuelven a grabar, hay que elegir otra vez el tramo de cada formato.
# Si no coincide en los dos: {"horizontal": 2.5, "vertical": 3.4}.
CUTS = [("toma", 0.0, 10.25), ("bmw", 0.3, 2.25), ("nitro", 0.1, 1.125), ("derrape", 0.75, 1.125), ("casa", 1.15, 1.5), ("escalera", 0.2, 1.5),
        ("rellano", {"horizontal": 1.75, "vertical": 1.7}, 1.125), ("horno", 0.45, 2.625), ("horno_cae", 0.0, 2.25), ("casa_cae", 0.0, 2.25), ("pizza", 1.0, 2.25), ("tren", 1.0, 1.5),
        ("estatua", 2.1, 2.25), ("persecucion", 0.3, 4.5), ("pinchos", 0.85, 1.5), ("final", 0.2, 3.75)]
WHIP_S, SHOT_S, BOOM_S = 3.75, 6.0, 8.0  # de la toma: latigazo, disparo y explosión; en medio, el misil a cámara lenta
# Empiezan enteros: lo que retumbaba antes se aparta hasta su primera explosión. La música no se corta.
HUSH = ("horno_cae", "casa_cae", "tren")
SCOPE = (5.25, 8.25)  # se mira por el visor del lanzamisiles


def begins(begin, form):
    return begin[form] if isinstance(begin, dict) else begin


CUT_AT = np.cumsum([0.0] + [c[2] for c in CUTS]).tolist()
AT = {c[0]: at for c, at in zip(CUTS, CUT_AT)}
LONG = {c[0]: c[2] for c in CUTS}
TOTAL_S = CUT_AT[-1]
# El título va sobre la imagen y se quita antes del último latigazo, que enlaza con el primer
# fotograma: en bucle no se nota el corte.
TITLE_AT = (AT["final"] + 2 * BEAT, TOTAL_S - 0.4)
# Rótulos: texto, desde y hasta. No lleva ninguno: solo el título.
CAPTIONS = []
TITLE = "OPEN CITY"


# ---------- sonido ----------
def secs(s):
    return round(s * RATE)


def put(mix, sound, at, gain=1.0):
    i = secs(at)
    if i < 0:
        sound, i = sound[-i:], 0
    n = min(len(sound), len(mix) - i)
    if n > 0:
        mix[i:i + n] += sound[:n] * gain


def smooth(x, cutoff):
    """Quita los agudos por encima de `cutoff` (Hz), sin retrasar."""
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    return np.fft.irfft(np.fft.rfft(x) / (1 + (f / cutoff) ** 4), len(x))


def edges(n, up=0.003, down=0.02):
    e = np.ones(n)
    a, b = min(secs(up), n), min(secs(down), n)
    e[:a] *= np.linspace(0, 1, a)
    e[n - b:] *= np.linspace(1, 0, b)
    return e


def saw(freq, n, detune=(1.0,)):
    t = np.arange(n) / RATE
    return sum(2 * ((freq * d * t + k * 0.37) % 1) - 1 for k, d in enumerate(detune)) / len(detune)


def hz(note):
    return 440 * 2 ** ((note - 69) / 12)


def organ(note, length, gain=0.3):
    """Organillo de feria."""
    n = secs(length)
    t = np.arange(n) / RATE
    f = hz(note) * (1 + 0.004 * np.sin(2 * np.pi * 6.5 * t))
    ph = 2 * np.pi * np.cumsum(f) / RATE
    x = np.sin(ph) + 0.6 * np.sin(2 * ph) + 0.35 * np.sin(4 * ph) + 0.15 * np.sin(8 * ph)
    return x * edges(n, 0.006, 0.05) * np.exp(-t / (length * 1.6)) * gain


def lead(note, length, gain=0.3):
    """Sirena de coches de choque: diente de sierra gordo."""
    n = secs(length)
    x = saw(hz(note), n, (1.0, 1.007, 0.993, 2.003, 0.5))
    return smooth(np.tanh(x * 2.2), 5200) * edges(n, 0.003, 0.04) * gain


def kick():
    t = np.arange(secs(0.32)) / RATE
    ph = 2 * np.pi * (48 * t + 5.5 * (1 - np.exp(-t / 0.028)))
    return np.tanh(np.sin(ph) * 2.6) * np.exp(-t / 0.13) * edges(len(t), 0.001, 0.05)


def clap(rng):
    t = np.arange(secs(0.22)) / RATE
    w = rng.standard_normal(len(t))
    w = smooth(w, 6500) - smooth(w, 1100)
    env = sum(np.where(t >= d, np.exp(-(t - d) / 0.007), 0) for d in (0, 0.011, 0.023)) + 0.5 * np.exp(-t / 0.06)
    return w * env * 0.45


def hat(rng):
    t = np.arange(secs(0.05)) / RATE
    w = rng.standard_normal(len(t))
    return (w - smooth(w, 7500)) * np.exp(-t / 0.014) * 0.3


def whoosh(length, rng):
    """El misil a cámara lenta: un silbido que se acerca y un latido."""
    n = secs(length)
    x = np.linspace(0, 1, n)
    w = rng.standard_normal(n)
    air = (smooth(w, 900) * (1 - x) + smooth(w, 3800) * x) * (0.10 + 0.9 * x ** 3)
    tone = np.sin(2 * np.pi * np.cumsum(170 + 520 * x ** 2) / RATE) * 0.16 * x ** 2
    t = np.arange(n) / RATE
    beat = sum(np.where(t >= d, np.exp(-(t - d) / 0.09) * np.sin(2 * np.pi * 46 * (t - d)), 0) for d in np.arange(0.2, length, BEAT))
    return (air + tone + beat * 0.8) * edges(n, 0.08, 0.01)


def boom():
    """Golpe grave para subrayar un chiste."""
    t = np.arange(secs(1.6)) / RATE
    ph = 2 * np.pi * np.cumsum(38 + 55 * np.exp(-t / 0.09)) / RATE
    return np.tanh(np.sin(ph) * 2) * np.exp(-t / 0.42)


# La melodía, en semicorcheas (None: silencio; «-»: alarga la anterior). Compuesta aquí.
RIFF = [76, 76, 81, "-", None, 79, 79, 76, 74, 74, 79, "-", None, 77, 76, 74,
        72, 72, 77, "-", None, 76, 76, 72, 71, 71, 76, "-", 80, "-", 83, "-"]
ROOTS = [45, 43, 41, 40]  # la, sol, fa, mi
FAIR = [69, 72, 76, 72, 67, 71, 74, 71, 65, 69, 72, 69, 64, 68, 71, 74]


def play(mix, notes, start, stop, step, voice, **kw):
    n = 0
    while start + n * step < stop - 1e-6:
        note = notes[n % len(notes)]
        if isinstance(note, int):
            hold = 1
            while notes[(n + hold) % len(notes)] == "-":
                hold += 1
            put(mix, voice(note, min(hold * step * 0.92, stop - start - n * step), **kw), start + n * step)
        n += 1


def compose():
    rng, mix = np.random.default_rng(67), np.zeros(secs(TOTAL_S))
    k, c, h = kick(), clap(rng), hat(rng)
    # Feria: organillo, chimpún y palmas.
    play(mix, FAIR, 0, WHIP_S, BEAT / 2, organ, gain=0.16)
    for i in range(int(WHIP_S / BEAT)):
        put(mix, organ(ROOTS[i // 2 % 4], 0.3, 0.42), i * BEAT)
        put(mix, k, i * BEAT, 0.55)
        put(mix, c, (i + 0.5) * BEAT, 0.5)
    # Tirirí hasta la explosión: tres notas cortas y la tercera se queda; cada vez más arriba.
    for i, top in enumerate(((76, 79, 83, 76, 83, 88) * 2)[:int((BOOM_S - WHIP_S) / BEAT)]):
        at = WHIP_S + i * BEAT
        for j, note in enumerate((top - 5, top - 5, top)):
            put(mix, lead(note, 0.10 if j < 2 else 0.24, 0.32), at + j * BEAT / 4)
        put(mix, k, at, 0.8)
    # Tras la explosión, a tope hasta el latigazo.
    def full(start, stop):
        for i in range(round((stop - start) / BEAT)):
            at = start + i * BEAT
            put(mix, k, at, 0.95)
            root = ROOTS[i // 4 % 4]
            for off in (0.25, 0.5, 0.75):
                n = secs(BEAT * 0.2)
                bass = smooth(saw(hz(root), n, (1.0, 1.004)), 900) * edges(n, 0.002, 0.02)
                put(mix, np.tanh(bass * 2.5), at + off * BEAT, 0.30 if off != 0.5 else 0.42)
            put(mix, h, at + BEAT / 2)
            if i % 2:
                put(mix, c, at)
        play(mix, RIFF, start, stop, BEAT / 4, lead, gain=0.24)
    full(BOOM_S, TOTAL_S - 2 * BEAT)
    # El último compás es otro tirirí, que vuelve a la feria del principio.
    for i, top in enumerate((81, 88)):
        for j, note in enumerate((top - 5, top - 5, top)):
            put(mix, lead(note, 0.10 if j < 2 else 0.24, 0.34), TOTAL_S - 2 * BEAT + i * BEAT + j * BEAT / 4)
        put(mix, k, TOTAL_S - 2 * BEAT + i * BEAT, 0.9)
    return mix


def song(path, parts):
    """Trozos de una canción, en estéreo: `parts` dice en qué segundo del vídeo entra cada uno y desde dónde.
    Suena de principio a fin: cada trozo se funde con el siguiente, sin hueco."""
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-ac", "2", "-ar", str(RATE), "-f", "f32le", "-"], check=True, capture_output=True).stdout
    x, mix = np.frombuffer(raw, np.float32).reshape(-1, 2).astype(float), np.zeros((secs(TOTAL_S), 2))
    blend = 0.012
    for k, (at, begin) in enumerate(parts):
        stop = parts[k + 1][0] + blend if k + 1 < len(parts) else TOTAL_S
        part = x[secs(begin):secs(begin + stop - at)]
        put(mix, part * edges(len(part), blend if k else 0.004, blend)[:, None], at)
    return mix / max(1e-9, np.abs(mix).max()) * 0.8


def spans(text):
    """`0:2.01,8:54.5` -> [(0.0, 2.01), (8.0, 54.5)]"""
    return [tuple(float(n) for n in part.split(":")) for part in text.split(",")]


def footfalls(events):
    """Cuándo se posa cada pie: iba deprisa y se para."""
    steps, out = [e for e in events if e["que"] == "paso"], []
    for foot in ("izq", "der"):
        flying = False
        for a, b in zip(steps, steps[1:]):
            v = math.dist(a[foot], b[foot]) / (b["t"] - a["t"])
            if v > 2.0:
                flying = True
            elif flying and v < 0.9:
                flying = False
                out.append((b["t"], foot))
    return sorted(out)


def first_blast(shots, name, form):
    """Segundo del tráiler en que revienta el plano `name`."""
    begin = begins(next(c[1] for c in CUTS if c[0] == name), form)
    events = json.loads((shots / f"{name}-{form}.mp4.json").read_text())
    return AT[name] + min(e["t"] for e in events if e["que"] == "explosion" and e["t"] >= begin) - begin


def hush(shots, form):
    """Volumen de lo que retumba del plano anterior (1 = entero): se calla antes de cada derrumbe."""
    gate = np.ones(secs(TOTAL_S))
    for name in HUSH:
        gate[secs(AT[name]):secs(first_blast(shots, name, form))] = 0.0
    return smooth(gate, 80)


def effects(shots, form):
    bank = {p.stem: np.fromfile(p, np.float32).astype(float) for p in (shots / "sonidos").glob("*.f32")}
    mix = np.zeros(secs(TOTAL_S))

    def loop(name, at, stop, gain):
        x = np.resize(bank[name], secs(stop - at))
        put(mix, x * edges(len(x), 0.04, 0.05), at, gain)

    for (name, begin, long), at in zip(CUTS, CUT_AT):
        begin, booms = begins(begin, form), 0
        for e in json.loads((shots / f"{name}-{form}.mp4.json").read_text()):
            t = e["t"] - begin
            # Lo que sonó justo antes del corte aún retumba.
            if not -0.25 <= t < long or e["que"] not in ("launcher", "explosion", "pinchazo"):
                continue
            far = 1 / (1 + e["a_m"] / 30)
            if e["que"] == "launcher":
                put(mix, bank["Launcher"], at + t, 0.9)
            elif e["que"] == "pinchazo":
                put(mix, bank["Burst"], at + t, 1.2 * far)
            else:
                put(mix, bank["ExplosionBig"], at + t, 1.1 * far * 0.8 ** booms)
                booms += 1
    put(mix, bank["AuraFlash"], 0.0, 0.5)
    put(mix, boom(), WHIP_S + 0.35, 0.45)
    put(mix, whoosh(BOOM_S - 0.06 - SHOT_S, np.random.default_rng(6)), SHOT_S, 0.7)
    put(mix, boom(), SCOPE[0], 0.45)
    put(mix, boom(), BOOM_S, 1.5)
    for name in HUSH:
        put(mix, boom(), first_blast(shots, name, form), 1.2)
    # Caen uno detrás de otro.
    for at in (BOOM_S + 1.9, BOOM_S + 2.03):
        put(mix, bank["Slam"], at, 0.8)
    # El coche: motor en sus planos y goma en el derrape.
    for name in ("bmw", "nitro", "derrape", "horno", "pizza", "persecucion", "pinchos", "final"):
        loop("Engine", AT[name], AT[name] + LONG[name], 0.4)
    loop("Skid", AT["derrape"] + 0.1, AT["derrape"] + LONG["derrape"], 0.45)
    loop("Skid", AT["pizza"] + 0.1, AT["pizza"] + 1.1, 0.45)
    put(mix, whoosh(LONG["nitro"], np.random.default_rng(9))[::-1], AT["nitro"], 0.55)
    loop("Siren", AT["persecucion"], AT["final"], 0.2)
    loop("Rain", AT["persecucion"], TOTAL_S, 0.25)
    # Escaparate, tabique, tren y estatua: golpe y cascotes.
    for at in (AT["horno"] + 0.5, AT["horno"] + 1.9, AT["estatua"] + 1.0):
        put(mix, bank["Slam"], at, 0.9)
    for name, after in (("horno", 0.6), ("horno_cae", 1.25), ("horno_cae", 1.75), ("casa", 0.7), ("casa_cae", 1.2), ("casa_cae", 1.7), ("final", 1.6), ("final", 2.3)):
        put(mix, bank["Gravel"], AT[name] + after, 0.5)
    loop("Rumble", AT["horno_cae"] + 0.85, AT["casa_cae"], 0.5)
    loop("Rumble", AT["casa_cae"] + 0.8, AT["pizza"] + 0.6, 0.6)
    # Cada pisada suena cuando el pie se posa.
    for name, begin, long in CUTS:
        events = json.loads((shots / f"{name}-{form}.mp4.json").read_text())
        for t, foot in footfalls(events):
            if 0 <= t - begins(begin, form) < long:
                put(mix, bank["StepA" if foot == "izq" else "StepB"], AT[name] + t - begins(begin, form), 0.6)
    put(mix, boom(), TITLE_AT[0], 0.9)
    return mix


def squeeze(x, over=0.32, ratio=4.0):
    """Baja lo que pasa de `over` para que un estallido no tape la música. Entra en 3 ms y suelta en 120."""
    step = secs(0.001)
    peaks = np.abs(np.pad(x, (0, -len(x) % step))).reshape(-1, step).max(axis=1)
    level, held = np.zeros(len(peaks)), 0.0
    for i, p in enumerate(peaks):
        held += (p - held) * (0.33 if p > held else 1 / 120)
        level[i] = held
    gain = np.where(level > over, (np.maximum(level, over) / over) ** (1 / ratio - 1), 1.0)
    return x * np.interp(np.arange(len(x)) / step, np.arange(len(gain)), gain)


def stems(args, form):
    """La música y los efectos por separado, tal como entran en la mezcla."""
    fx = effects(args.planos, form)
    # Lo que aún retumba del plano anterior también se aparta.
    fx = fx * (0.25 + 0.75 * hush(args.planos, form))
    # La pegada va en los graves, donde no hay voz ni melodía que tapar; el resto se rebaja.
    low = smooth(fx, 170)
    fx = squeeze(low, 0.7, 2.5) * 1.05 + squeeze(fx - low) * 0.62
    if args.sin_musica:
        return np.zeros((len(fx), 2)), fx
    music = song(args.cancion, spans(args.cancion_tramos)) if args.cancion else np.repeat(compose()[:, None], 2, axis=1)
    # La música cede un poco con cada estallido, 2 dB como mucho: nunca se para.
    loud = np.clip(smooth(np.abs(fx), 6) / 0.25, 0, 1)
    return music * 0.62 * (1 - 0.2 * loud[:, None]), fx


def soundtrack(args, form, out):
    music, fx = stems(args, form)
    # Sin saturar: un golpe fuerte no debe ensuciar la canción. De los picos se encarga `level`.
    mix = (music + fx[:, None]) * 0.5
    out.write_bytes(mix.astype(np.float32).tobytes())


def level(sound):
    """Filtro que deja el sonido a -14 LUFS con la misma ganancia de principio a fin. `loudnorm` la va
    cambiando sobre la marcha y, tras cada explosión, hundía la música."""
    said = subprocess.run(["ffmpeg", "-hide_banner", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", str(sound), "-af", "ebur128", "-f", "null", "-"], check=True, capture_output=True, text=True).stderr
    now = float(said.rsplit("I:", 1)[1].split("LUFS")[0])
    return f"volume={-14 - now:.2f}dB,alimiter=limit=0.82:attack=3:release=60:level=false,aresample=48000"


# ---------- imagen ----------
def write(text, font, size, wide, fill="white", stroke=0.11):
    """Letrero blanco con borde negro, en las líneas que hagan falta."""
    f = ImageFont.truetype(str(font), size)
    lines = [""]
    for word in text.split():
        longer = f"{lines[-1]} {word}".strip()
        if f.getlength(longer) > wide and lines[-1]:
            lines.append(word)
        else:
            lines[-1] = longer
    border = round(size * stroke)
    text = "\n".join(lines)
    box = ImageDraw.Draw(Image.new("L", (1, 1))).multiline_textbbox((0, 0), text, font=f, stroke_width=border, align="center", spacing=size * 0.12)
    im = Image.new("RGBA", (math.ceil(box[2] - box[0]) + 8, math.ceil(box[3] - box[1]) + 8))
    ImageDraw.Draw(im).multiline_text((4 - box[0], 4 - box[1]), text, font=f, fill=fill, stroke_width=border, stroke_fill="black", align="center", spacing=size * 0.12)
    return im


def sight(w, h):
    """Visor del lanzamisiles: todo negro menos un círculo con su retícula. Sobra por los lados para poder sacudirlo."""
    big, r = (round(w * 1.3), round(h * 1.3)), round(min(w, h) * 0.47)
    cx, cy = big[0] / 2, big[1] / 2
    y, x = np.ogrid[:big[1], :big[0]]
    d = np.hypot(x - cx, y - cy) / r
    # Del cristal al tubo, y una sombra suave por dentro del borde.
    alpha = np.clip(np.maximum((d - 0.985) / 0.02, 0.55 * np.clip((d - 0.72) / 0.28, 0, 1) ** 2), 0, 1)
    im = Image.fromarray(np.dstack([np.zeros((*d.shape, 3)), alpha * 255]).astype(np.uint8), "RGBA")
    pen = ImageDraw.Draw(im)
    ink, amber, fine = (8, 10, 8, 235), (255, 176, 32, 255), max(2, round(r * 0.005))
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        pen.line([(cx + dx * r * 0.14, cy + dy * r * 0.14), (cx + dx * r, cy + dy * r)], fill=ink, width=fine)
        pen.line([(cx + dx * r * 0.62, cy + dy * r * 0.62), (cx + dx * r, cy + dy * r)], fill=ink, width=fine * 4)
        for k in (0.24, 0.34, 0.44, 0.54):
            a, half = r * k, r * 0.022
            pen.line([(cx + dx * a - dy * half, cy + dy * a - dx * half), (cx + dx * a + dy * half, cy + dy * a + dx * half)], fill=ink, width=fine)
    # Las cuatro esquinas del blanco.
    for sx in (-1, 1):
        for sy in (-1, 1):
            a, leg = r * 0.10, r * 0.045
            pen.line([(cx + sx * (a - leg), cy + sy * a), (cx + sx * a, cy + sy * a), (cx + sx * a, cy + sy * (a - leg))], fill=amber, width=fine * 2)
    return im


def jumps(name, form, begin, long):
    """Fotogramas en que la cámara salta dentro de un plano: ese y el siguiente salen emborronados, y se cambian por el tercero."""
    shot = json.loads((Path(__file__).parent / "planos.json").read_text())[name]
    keys = shot.get(form, shot["camara"])
    at = [math.ceil(k["t"] * FPS - 1e-3) - round(begin * FPS) for k in keys if k.get("paso") == "corte"]
    return [n for n in at if 0 <= n < round(long * FPS) - 2]


def cut(args, form, tmp):
    w, h = SIZES[form]
    tall = h > w
    inputs, graph = [], []

    def add(*what):
        inputs.extend(what)
        return sum(1 for x in inputs if x == "-i") - 1

    for k, (name, begin, long) in enumerate(CUTS):
        i = add("-ss", f"{begins(begin, form)}", "-t", f"{long}", "-i", str(args.planos / f"{name}-{form}.mp4"))
        graph.append(f"[{i}:v]setpts=PTS-STARTPTS,scale={w}:{h},fps={FPS},setsar=1,format=yuv420p[c{k}]")
        for n, frame in enumerate(jumps(name, form, begins(begin, form), long)):
            graph[-1] = graph[-1].removesuffix(f"[c{k}]") + f",split[a{k}_{n}][b{k}_{n}];[a{k}_{n}][b{k}_{n}]freezeframes=first={frame}:last={frame + 1}:replace={frame + 2}[c{k}]"
    graph.append("".join(f"[c{k}]" for k in range(len(CUTS))) + f"concat=n={len(CUTS)}:v=1[v0]")
    if args.logo:
        card = Image.open(args.logo).convert("RGBA")
        card = card.crop(card.getbbox())
        k = min(w * 0.9 / card.width, h * (0.4 if tall else 0.5) / card.height)
        card = card.resize((round(card.width * k), round(card.height * k)), Image.LANCZOS)
    else:
        card = write(TITLE, args.letra, round(w * 0.25 if tall else h * 0.27), w * 0.95, stroke=0.05)
    signs = [(write(t, args.letra, round(h * (0.05 if tall else 0.085)), w * 0.86), a, b, (0.5, 0.13 if tall else 0.86)) for t, a, b in CAPTIONS]
    signs.append((card, *TITLE_AT, (0.5, 0.5)))
    # El visor se cierra de golpe sobre la imagen y da un respingo con el disparo.
    sight(w, h).save(tmp / "visor.png")
    i = add("-loop", "1", "-framerate", str(FPS), "-t", f"{SCOPE[1] - SCOPE[0]}", "-i", str(tmp / "visor.png"))
    graph.append(f"[{i}:v]format=rgba,scale=w='trunc(iw*(1+0.5*pow(max(0,1-t/0.12),2))/2)*2':h=-2:eval=frame,setpts=PTS+{SCOPE[0]}/TB[visor]")
    kick = f"gte(t,{SHOT_S})*exp(-7*(t-{SHOT_S}))*{h * 0.035:.0f}"
    graph.append(f"[v0][visor]overlay=x='(W-w)/2+{kick}*sin(50*(t-{SHOT_S}))':y='(H-h)/2-{kick}*cos(38*(t-{SHOT_S}))':eof_action=pass:enable='between(t,{SCOPE[0]},{SCOPE[1] - 1e-3})'[visto]")
    last = "visto"
    for k, (im, a, b, (x, y)) in enumerate(signs):
        im.save(tmp / f"r{k}.png")
        i = add("-loop", "1", "-framerate", str(FPS), "-t", f"{b - a}", "-i", str(tmp / f"r{k}.png"))
        pop = "1+0.35*pow(max(0\\,1-t/0.13)\\,2)"
        graph.append(f"[{i}:v]format=rgba,scale=w='trunc(iw*({pop})/2)*2':h='trunc(ih*({pop})/2)*2':eval=frame,setpts=PTS+{a}/TB[r{k}]")
        graph.append(f"[{last}][r{k}]overlay=x=W*{x}-w/2:y=H*{y}-h/2:eof_action=pass:enable='between(t,{a},{b - 1e-3})'[v{k + 1}]")
        last = f"v{k + 1}"
    sound = tmp / "sonido.f32"
    soundtrack(args, form, sound)
    i = add("-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", str(sound))
    graph.append(f"[{i}:a]{level(sound)}[a]")
    out = args.planos / f"trailer-{form}{'-sin-musica' if args.sin_musica else ''}.mp4"
    subprocess.run(["ffmpeg", "-y", "-v", "error", *inputs, "-filter_complex", ";".join(graph), "-map", f"[{last}]", "-map", "[a]", "-t", f"{TOTAL_S}",
                    "-c:v", "libx264", "-preset", args.ajuste, "-crf", "17", "-pix_fmt", "yuv420p", "-profile:v", "high", "-r", str(FPS), "-ac", "2", "-c:a", "aac", "-b:a", "256k", "-movflags", "+faststart", str(out)], check=True)
    print(out)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("planos", type=Path)
    p.add_argument("--letra", type=Path, required=True, help="fuente de los rótulos (se usó Anton, OFL)")
    p.add_argument("--formato", choices=[*SIZES, "ambos"], default="ambos")
    p.add_argument("--cancion", type=Path)
    p.add_argument("--cancion-tramos", default=f"0:0,{BOOM_S}:{BOOM_S}", help="segundo del vídeo:segundo de la canción, separados por comas")
    p.add_argument("--sin-musica", action="store_true")
    p.add_argument("--logo", type=Path, help="imagen con fondo transparente en lugar del título escrito")
    p.add_argument("--ajuste", default="medium", help="ajuste de x264: ultrafast para pruebas")
    args = p.parse_args()
    for form in SIZES if args.formato == "ambos" else [args.formato]:
        with tempfile.TemporaryDirectory() as tmp:
            cut(args, form, Path(tmp))


if __name__ == "__main__":
    main()
