"""Animaciones del combate de aura de la plaza (`city_app::aura`).

    blender -b --factory-startup -P npcs/fabrica/aura.py

No salen de ninguna biblioteca ni copian a nadie: cada postura se da por el sitio
de las manos, la cadera y los pies, y de ahí se calculan los giros de los huesos
del modelo de origen (`mixamo.donor`). Las deja en `aura.json`, con el formato de
`animaciones.json`; `mixamo.py --baile` y el niño de `src/main.rs` las cogen de ahí.

- `sixseven`: palmas arriba, una sube y otra baja, como pesando el seis y el siete.
- `remo`: molinillo con los brazos y remate señalando a un lado.
- `olas`: un brazo delante haciendo la ola y el otro a la espalda.
- `carga`: puños apretados y a temblar.
- `espera`: en jarras, llevando el compás con el pie.
- `gana` y `pierde`: brazos en alto dando botes, y hundido diciendo que no.
"""
import json
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mixamo import ROOT, about, arc, donor, from_matrix, inv, mul, turn, unit  # noqa: E402

FPS = 30
OUT = ROOT / "npcs/fabrica/aura.json"
# Dedos: 0 estirados, 1 cerrados (del pulgar al meñique).
OPEN, FIST, POINT = (0.0,) * 5, (0.7, 1, 1, 1, 1), (0.8, 0.0, 1, 1, 1)
RELAXED = (0.2, 0.25, 0.3, 0.35, 0.4)
NONE = np.array([0, 0, 0, 1.0])


def wave(u, turns=1, late=0.0):
    return math.sin(2 * math.pi * (u * turns - late))


def hop(u, turns):
    """Botes: 0 en el suelo, 1 arriba."""
    return abs(math.sin(math.pi * u * turns))


def keys(u, points):
    """Va de un valor a otro sin tirones; el último enlaza con el primero."""
    points = [(at, np.asarray(value, float)) for at, value in points]
    points.append((points[0][0] + 1, points[0][1]))
    u = points[0][0] + (u - points[0][0]) % 1
    for (a, before), (b, after) in zip(points, points[1:]):
        if a <= u <= b:
            k = (u - a) / (b - a)
            return before + (after - before) * k * k * (3 - 2 * k)
    raise ValueError(u)


# Cada postura: `hands` son las manos respecto al hombro, en largos de brazo
# (hacia fuera, arriba, delante); `elbow`, hacia dónde cae el codo; `palm` y
# `way`, adónde miran palma y dedos (los tres, en los mismos ejes); `fingers`;
# `hip` (m) y `tilt`, `chest`, `head` en grados (cabeceo, giro, ladeo);
# `feet` (m), lo que se levanta y se mueve cada pie.

def sixseven(u):
    up = wave(u)
    side = lambda s: dict(hand=(-0.10, -0.40 + 0.28 * s * up, 0.60 + 0.05 * s * up), elbow=(0.35, -1, -0.45), palm=(0, 1, 0.12), way=(-0.12, 0.12 * s * up, 1), fingers=OPEN)
    return dict(R=side(1), L=side(-1), hip=(0.032 * up, -0.045 + 0.026 * hop(u, 2), 0), tilt=(0, 0, 2.5 * up), chest=(-3, 6 * up, -9 * up), head=(-7, -5 * up, 12 * up), feet={})


def remo(u):
    # La primera mitad remata a su derecha; la segunda es la misma del revés.
    first = u < 0.5
    k = (u % 0.5) * 2
    roll = lambda late: (math.cos(2 * math.pi * (3 * k - late)), math.sin(2 * math.pi * (3 * k - late)))
    spin = lambda late: (-0.30, -0.30 + 0.15 * roll(late)[1], 0.64 + 0.14 * roll(late)[0])
    # Cuánto es ya remate: molinillo, estirarse, aguantar y volver.
    hit = float(keys(k, [(0.0, 0.0), (0.48, 0.0), (0.60, 1.0), (0.92, 1.0)]))
    pulse = 0.03 * wave(k, 4) * hit
    far = np.array((0.94, 0.12 + pulse, 0.22))
    near = np.array((-0.62, 0.02 + pulse, 0.52))
    ways = lambda a, b: np.array(a) * (1 - hit) + np.array(b) * hit
    lead = dict(hand=ways(spin(0), far), elbow=ways((0.8, -0.6, 0.2), (0, -1, -0.4)), palm=ways((-0.2, -0.3, -1), (0, -1, 0)), way=ways((-1, 0, 0.2), (1, 0.1, 0.2)), fingers=np.array(FIST) * (1 - hit) + np.array(POINT) * hit)
    other = dict(hand=ways(spin(0.5), near), elbow=ways((0.8, -0.6, 0.2), (0.9, 0.1, 0.4)), palm=ways((-0.2, -0.3, -1), (0, -1, 0)), way=ways((-1, 0, 0.2), (-1, 0.05, 0.1)), fingers=np.array(FIST) * (1 - hit) + np.array(POINT) * hit)
    s = 1 if first else -1  # derecha: hacia −x
    body = dict(hip=(-0.06 * s * hit, -0.06 + 0.035 * hop(k, 4), 0), tilt=(0, 0, 0), chest=(4 * (1 - hit), -16 * s * hit, 7 * s * hit), head=(-4, -26 * s * hit, -3 * s * hit), feet={})
    return dict(R=lead if first else other, L=other if first else lead, **body)


def olas(u):
    first = u < 0.5
    k = (u % 0.5) * 2
    out = float(keys(k, [(0.0, 0.0), (0.14, 1.0), (0.86, 1.0)]))
    swell = wave(k, 2)
    mix = lambda a, b: np.array(a) * (1 - out) + np.array(b) * out
    rest = (0.10, -0.72, 0.30)
    lead = dict(hand=mix(rest, (0.05 - 0.10 * wave(k, 1), 0.02 + 0.17 * swell, 0.90)), elbow=(0.5, -1, 0), palm=(0, -1, 0.35 * swell * out), way=mix((0, -0.6, 0.8), (0, 0.75 * wave(k, 2, 0.18), 1)), fingers=OPEN)
    other = dict(hand=mix(rest, (0.16, -0.70, -0.22)), elbow=mix((0.6, -0.5, -0.6), (0.9, -0.2, -0.6)), palm=mix((-0.6, 0, -0.6), (-0.2, 0, -1)), way=mix((0, -0.8, 0.5), (-0.5, -1, 0)), fingers=RELAXED)
    s = 1 if first else -1
    return dict(R=lead if first else other, L=other if first else lead, hip=(0.03 * s * wave(k, 1), -0.03 + 0.015 * swell * out, 0), tilt=(0, 0, 0), chest=(-4 * out, 13 * s * out, 3 * swell * out), head=(-8 * out, -9 * s * out, 4 * swell * out), feet={})


def carga(u):
    shake = 0.010 * wave(u, 6)
    arm = lambda s: dict(hand=(0.24 + shake, -0.62 + 0.012 * wave(u, 5, s), 0.16), elbow=(1, -0.2, -0.75), palm=(-1, 0.1, 0.2), way=(0.1, -0.35, 1), fingers=FIST)
    return dict(R=arm(0), L=arm(0.3), hip=(0.004 * wave(u, 4), -0.13 + 0.008 * wave(u, 6), -0.02), tilt=(6, 0, 0), chest=(-10 + 1.5 * wave(u, 5), 0, 0), head=(-15 + 2 * wave(u, 6), 0, 0), feet={"R": (-0.07, 0, 0), "L": (0.07, 0, 0)})


def espera(u):
    nod = hop(u, 4)
    arm = dict(hand=(0.02, -0.80, 0.10), elbow=(1, -0.05, -0.35), palm=(-1, -0.1, 0.1), way=(-0.55, -0.45, 0.75), fingers=RELAXED)
    tap = 0.028 * hop(u, 4)
    return dict(R=arm, L=arm, hip=(0.035, -0.01, 0), tilt=(0, 0, -3), chest=(-4, 0, 4), head=(-9 + 6 * nod, 6 * wave(u), -4), feet={"R": (0, 0, 0.03, tap)})


def gana(u):
    pump = wave(u, 2)
    up = 0.085 * hop(u, 2)
    arm = lambda s: dict(hand=(0.42, 0.72 + 0.09 * pump, 0.20), elbow=(1, -0.3, -0.2), palm=(-0.5, 0, 1), way=(0.15, 1, 0.1), fingers=FIST)
    bend = -0.045 * (1 - hop(u, 2)) ** 2
    return dict(R=arm(1), L=arm(-1), hip=(0, up + bend, 0), tilt=(0, 6 * wave(u), 0), chest=(-9, 0, 4 * wave(u)), head=(-14, 0, 5 * wave(u)), feet={"R": (-0.03, up, 0), "L": (0.03, up, 0)})


def pierde(u):
    arm = dict(hand=(0.02, -0.90, 0.30), elbow=(0.5, 0, -1), palm=(-1, 0, -0.2), way=(0, -1, 0.15), fingers=RELAXED)
    return dict(R=arm, L=arm, hip=(0, -0.045 + 0.006 * wave(u), -0.03), tilt=(6, 0, 0), chest=(27, 4 * wave(u), 0), head=(30, 15 * wave(u, 2), 0), feet={})


# Segundos que dura cada vuelta, a 120 golpes por minuto.
CLIPS = {sixseven: 1.0, remo: 4.0, olas: 4.0, carga: 0.5, espera: 2.0, gana: 1.0, pierde: 2.0}


def spun(pitch, yaw, roll):
    """Cabeceo (adelante), giro (a su izquierda) y ladeo (hacia su derecha), en grados."""
    return mul(about([0, 1, 0], math.radians(yaw)), mul(about([1, 0, 0], math.radians(pitch)), about([0, 0, 1], math.radians(roll))))


class Poser:
    """Lleva una postura a los giros de los huesos."""

    def __init__(self, own):
        self.own = own
        idle = next(clip for clip in own.clips if clip["name"] == "idle_breathe")
        posed = own.posed(idle)
        self.turns = [q[0] for q, _ in posed]
        self.places = [v[0] for _, v in posed]
        self.start = idle["pelvis"][0]
        self.locals = [own.local(k) for k in range(len(own.names))]
        # Hacia dónde se cierran los dedos: hacia la palma del modelo en reposo.
        self.closes = {}
        for s in "RL":
            hand, one, four, two = (own.at(f"{s} {part}") for part in ("Hand", "Finger1", "Finger4", "Finger2"))
            way = unit(own.places[two] - own.places[hand])
            across = unit(own.places[one] - own.places[four])
            palm = unit(np.cross(way, across)) * (1 if s == "L" else -1)
            # En reposo las palmas miran hacia abajo.
            if palm[1] > 0:
                palm = -palm
            self.closes[s] = (way, unit(across - way * (way @ across)), palm)

    def limb(self, start, bend, end, target, pole, turns, places, above):
        """Dobla dos huesos para que el final llegue a `target`."""
        own = self.own
        a = np.linalg.norm(own.places[bend] - own.places[start])
        b = np.linalg.norm(own.places[end] - own.places[bend])
        origin = places[start]
        reach = target - origin
        d = np.clip(np.linalg.norm(reach), abs(a - b) + 0.01, (a + b) * 0.995)
        way = unit(reach)
        side = pole - way * (way @ pole)
        side = unit(side)
        cos = (a * a + d * d - b * b) / (2 * a * d)
        knee = origin + way * a * cos + side * a * math.sqrt(max(0.0, 1 - cos * cos))
        tip = origin + way * d
        for bone, to, frm in ((start, knee, origin), (bend, tip, knee)):
            # Sigue a su padre como en reposo y de ahí gira lo justo.
            parent = above if bone == start else turns[start]
            free = mul(parent, self.locals[bone][0])
            child = bend if bone == start else end
            now = turn(free, self.locals[child][1])
            turns[bone] = unit(mul(arc(now, to - frm), free))
        places[bend], places[end] = knee, tip

    def solve(self, pose):
        own, at = self.own, self.own.at
        turns, places = [None] * len(own.names), [None] * len(own.names)
        tilt, chest, head = (spun(*pose[k]) for k in ("tilt", "chest", "head"))
        places[0] = self.start + np.array(pose["hip"], float)
        turns[0] = unit(mul(tilt, self.turns[0]))

        def follow(name, extra):
            """Un hueso del tronco: la postura de pie más lo que se le añada."""
            k = at(name)
            p = own.parents[k]
            turns[k] = unit(mul(extra, self.turns[k]))
            places[k] = places[p] + turn(turns[p], self.locals[k][1])
        part = lambda q, share: about(q[:3] if np.linalg.norm(q[:3]) > 1e-9 else [0, 1, 0], 2 * math.atan2(np.linalg.norm(q[:3]), q[3]) * share)
        for k, name in enumerate(("Spine", "Spine1", "Spine2")):
            follow(name, mul(part(chest, (k + 1) / 3), part(tilt, 1 - (k + 1) / 3)))
        follow("Neck", mul(part(head, 0.4), chest))
        follow("Head", mul(head, part(chest, 0.35)))
        for s, out in (("R", -1), ("L", 1)):
            # Piernas: los pies se quedan donde estaban, salvo lo que se diga.
            leg = [at(f"{s} {b}") for b in ("Thigh", "Calf", "Foot", "Toe0")]
            spine = own.parents[leg[0]]
            # Los muslos cuelgan de la espalda, pero van con la cadera.
            places[leg[0]] = places[0] + turn(mul(tilt, inv(NONE)), self.places[leg[0]] - self.places[0])
            step = list(pose["feet"].get(s, (0, 0, 0))) + [0]
            ankle = self.places[leg[2]] + np.array(step[:3])
            toe_up = step[3]
            # La punta se levanta sobre el talón: el tobillo casi no se mueve.
            self.limb(*leg[:3], ankle, np.array([0.25 * out, 0, 1.0]), turns, places, turns[0])
            lift = about([1, 0, 0], -math.asin(min(0.9, toe_up / 0.15)))
            turns[leg[2]] = unit(mul(lift, self.turns[leg[2]]))
            turns[leg[3]] = unit(mul(lift, self.turns[leg[3]]))
            places[leg[3]] = places[leg[2]] + turn(turns[leg[2]], self.locals[leg[3]][1])
            del spine
            # Brazos.
            arm = pose[s]
            axes = lambda v: turn(chest, np.asarray(v, float) * [out, 1, 1])
            clavicle, upper, fore, hand = (at(f"{s} {b}") for b in ("Clavicle", "UpperArm", "Forearm", "Hand"))
            neck = own.parents[clavicle]
            # El hombro sube un poco con la mano.
            shrug = about([0, 0, 1], math.radians(16) * out * float(np.clip(arm["hand"][1] + 0.1, 0, 1)))
            turns[clavicle] = unit(mul(mul(chest, shrug), self.turns[clavicle]))
            base = places[at("Spine2")] + turn(mul(chest, inv(NONE)), self.places[clavicle] - self.places[at("Spine2")])
            places[clavicle] = base
            places[upper] = base + turn(turns[clavicle], self.locals[upper][1])
            # Los hombros cuelgan del cuello: se deshace lo que él gire.
            long = np.linalg.norm(own.places[fore] - own.places[upper]) + np.linalg.norm(own.places[hand] - own.places[fore])
            self.limb(upper, fore, hand, places[upper] + axes(arm["hand"]) * long, axes(arm["elbow"]), turns, places, turns[clavicle])
            way0, across0, palm0 = self.closes[s]
            way = unit(axes(arm["way"]))
            palm = axes(arm["palm"])
            palm = unit(palm - way * (way @ palm))
            theirs = np.stack([way0, palm0, np.cross(way0, palm0)], -1)
            mine = np.stack([way, palm, np.cross(way, palm)], -1)
            turns[hand] = unit(mul(from_matrix(mine @ theirs.T), own.turns[hand]))
            # La muñeca no gira sobre sí misma: lo hace el antebrazo.
            free = mul(turns[fore], self.locals[hand][0])
            twist = mul(turns[hand], inv(free))
            axis = unit(places[hand] - places[fore])
            angle = 2 * math.atan2(twist[:3] @ axis, twist[3])
            angle = (angle + math.pi) % (2 * math.pi) - math.pi
            turns[fore] = unit(mul(about(axis, angle * 0.6), turns[fore]))
            for f, close in enumerate(arm["fingers"]):
                above = hand
                for j, most in enumerate((38, 40, 30) if f == 0 else (72, 88, 62)):
                    bone = at(f"{s} Finger{f}{j or ''}")
                    axis = np.cross(way0, palm0) if f else unit(np.cross(turn(own.turns[at(f'{s} Finger0')], self.locals[at(f'{s} Finger01')][1]), palm0 * 0.4 - across0))
                    local = turn(inv(own.turns[above]), axis)
                    turns[bone] = unit(mul(turns[above], mul(about(local, math.radians(most) * close), self.locals[bone][0])))
                    above = bone
            del neck
        out = []
        for k, p in enumerate(own.parents):
            out.append(turns[k] if p is None else unit(mul(inv(turns[p]), turns[k])))
        return places[0], out


def main():
    own, _ = donor()
    poser = Poser(own)
    done = {}
    for pose, seconds in CLIPS.items():
        frames = round(seconds * FPS)
        rows = [poser.solve(pose(k / frames)) for k in range(frames)]
        # El último momento es otra vez el primero.
        rows.append(rows[0])
        done[pose.__name__] = {
            "times": [round(k / FPS, 4) for k in range(frames + 1)],
            "pelvis": [[round(float(x), 5) for x in place] for place, _ in rows],
            "turns": {f"Bip01 {name}": [[round(float(x), 5) for x in turns[k]] for _, turns in rows] for k, name in enumerate(own.names)},
        }
        print(f"{pose.__name__}: {seconds} s, {frames} fotogramas")
    OUT.write_text(json.dumps(done, separators=(",", ":")) + "\n")
    print(f"{OUT}: {OUT.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
