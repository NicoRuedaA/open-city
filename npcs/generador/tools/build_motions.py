"""Read whole movements off the animations that the poses come from.

    uv run --with numpy --with scipy --with torch \
        python tools/build_motions.py <gnm_body.npz> <folder with base_*_animada.glb>

Every pose of body-poses.json has a movement in body-motions.json: standing
people breathe, those who wave move their hand, and those who walk go on
walking. The references and the way to read them are those of `fit_body.py`, and
the arms, hands and fingers are changed as `build_body.py` does for the poses.
The hips and legs of those who walk or run are not from there: they are the mean
of real people, from `read_gait.py`.

Output: crates/body-core/data/motions.bin, little endian. "SFMOTN01", the number
of movements and of joints; then for every movement its frames, whether it goes
round, its length (s), the height of the feet over the ground in every frame (m
on the average body), and the rotation in space of every joint in every frame
(quaternion x, y, z, w; 32767 is 1).
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np

import build_body
import fit_body

TOOLS = Path(__file__).resolve().parent
OUTPUT = build_body.DATA / "body-core/data/motions.bin"
GAIT = json.loads((TOOLS / "gait.json").read_text())
FRAMES = 32
MOTIONS = json.loads((TOOLS / "body-motions.json").read_text())


def pure(m):
    u, _, v = np.linalg.svd(m)
    return u @ v


def halfway(a, b):
    return pure(a + b)


def between_frames(moments, share):
    """The turns between two frames of a movement that goes round."""
    at = share * (len(moments) - 1)
    k = min(int(at), len(moments) - 2)
    return {name: pure(m * (1 - at + k) + moments[k + 1][name] * (at - k)) for name, m in moments[k].items()}


def heading(m):
    return np.arctan2(m[0, 2], m[2, 2])


def about(angle):
    return np.array([[np.cos(angle), 0, -np.sin(angle)], [0, 1, 0], [np.sin(angle), 0, np.cos(angle)]])


def steps(kind):
    """Curves of one leg, and the speed (m/s) that they belong to. Nobody ran
    faster than 4.5 m/s: a sprint goes on from there in the same direction."""
    if kind != "sprinting":
        return GAIT[{"running": "running_35"}.get(kind, kind)]
    slow, fast = GAIT["running_35"], GAIT["running_45"]
    more = lambda a, b: (np.array(a) + 3 * (np.array(b) - np.array(a))).tolist()
    return {name: more(slow[name], fast[name]) for name in slow}


def legs_of(kind, model, at, places):
    """The hips and the legs at a moment (0 to 1) of two steps; the right heel
    comes down first."""
    curves = steps(kind)
    stance = curves.get("stance", 0.62)
    ahead, up, side = np.eye(3)[0], np.eye(3)[1], np.eye(3)[2]

    def value(name, t):
        # Smooth between the samples, which go round.
        curve = np.fft.rfft(curves[name])
        waves = np.arange(len(curve))
        keep = waves <= 9
        parts = curve * np.exp(2j * np.pi * waves * t) * np.where(waves == 0, 1, 2)
        return float(np.real(parts[keep]).sum() / len(curves[name]))

    def about_x(degrees):
        return build_body.turn(ahead, np.radians(-degrees))

    def lateral(a, b, sign):
        bone = places[at[b]] - places[at[a]]
        return np.degrees(np.arctan2(sign * bone[0], -bone[1]))

    def own(t, tipped=0.0, apart=0.0):
        turns = {}
        if "pelvis_ahead" in curves:
            both = lambda name, sign: (value(name, t) + sign * value(name, t + 0.5)) / 2
            yaw, tilt, tip = both("pelvis_ahead", -1), both("pelvis_up", -1), both("pelvis_forward", 1) + 2
        else:
            yaw, tilt, tip = 7 * np.cos(2 * np.pi * (t - 0.02)), 4 * np.sin(2 * np.pi * (t + 0.02)), 6
        turns["hips"] = (
            build_body.turn(up, np.radians(yaw)) @ build_body.turn(side, np.radians(-tilt)) @ about_x(-tip)
        )
        for name, sign, moment in (("right", -1, t), ("left", 1, t + 0.5)):
            out = value("out", moment) + apart
            hip, knee, ankle = f"{name}_leg", f"{name}_knee", f"{name}_foot"
            for joint, below, angle in ((hip, knee, "thigh"), (knee, ankle, "shank")):
                bone = places[at[below]] - places[at[joint]]
                aside = np.radians(out + lateral(joint, below, sign) - lateral(hip, knee, sign))
                hanging = np.array([sign * np.sin(aside), -np.cos(aside), 0])
                turns[joint] = about_x(value(angle, moment) - tipped) @ build_body.between(bone, hanging)
            pitch = value("foot", moment)
            turns[ankle] = about_x(pitch)
            # Toes stay on the ground until the foot leaves it.
            phase = moment % 1
            free = np.clip((phase - stance + 0.04) / 0.14, 0, 1) if phase < 0.95 else np.clip((1 - phase) / 0.05, 0, 1)
            free = free * free * (3 - 2 * free)
            toes = pitch if pitch > 0 else pitch * (0.3 + 0.62 * free)
            turns[f"{name}_toe_base"] = about_x(toes)
        return turns

    return own, curves["speed"], stance


def movement(model, reference, fitted, name, motion):
    names = [str(joint) for joint in model["joint_names"]]
    parents, places = model["joint_parent_indices"], model["template_joint_positions"].astype(float)
    at = {joint: k for k, joint in enumerate(names)}
    nodes = reference.document["nodes"]
    take = next(a for a in reference.document["animations"] if a["name"] == motion["animation"])
    keys = [take["samplers"][c["sampler"]] for c in take["channels"] if c["target"]["path"] == "rotation"]
    times = max((reference.values(key["input"]).ravel() for key in keys), key=len)
    hips = [c for c in take["channels"] if c["target"]["path"] == "translation" and nodes[c["target"]["node"]]["name"] == "Hips"]
    height = np.zeros(len(times))
    if hips:
        key = take["samplers"][hips[0]["sampler"]]
        height = np.interp(times, reference.values(key["input"]).ravel(), reference.values(key["output"])[:, 1])
        height = height - nodes[hips[0]["target"]["node"]].get("translation", [0, 0, 0])[1]
    # The references have hips at another height.
    height = height * (places[at["hips"], 1] - body_floor(model)) / reference.bind[reference.names["Hips"]][1, 3]

    parent = fit_body.PARENTS | fit_body.JOINTS
    moments = [reference.turns(motion["animation"], t / times[-1]) for t in times]
    gait = None
    if "hold" in motion:
        # The still pose, with what is added to it.
        count = motion.get("frames", FRAMES) + 1
        moments = [reference.turns(motion["animation"], motion["hold"])] * count
        times, height = np.linspace(0, motion["seconds"], count), np.zeros(count)
    if "gait" in motion:
        gait, speed, stance = legs_of(motion["gait"], model, at, places)
        shares = np.arange(FRAMES + 1) / FRAMES
        # The arms go with the other leg: the left thigh is furthest ahead at a
        # quarter of the animations.
        curve = np.array(steps(motion["gait"])["thigh"])
        first = np.angle(np.fft.rfft(curve)[1]) / (-2 * np.pi)
        moments = [between_frames(moments, (t + 0.5 - first + 0.25) % 1) for t in shares]
        times = shares.copy()
        height = np.zeros(len(times))
    ahead = np.array([heading(moved["Chest"] @ fitted[at["spine_3"]]) for moved in moments])
    # The whole movement goes ahead, but the chest may turn from side to side.
    way = about(np.mean(ahead[:-1]))
    entry = {k: v for k, v in build_body.POSES[name].items() if k != "legs"} | motion
    legs = build_body.POSES[name].get("legs", {}) if motion.get("legs", True) else {}

    tipped = apart = 0.0

    def frame(moved, legs, moment=0.0):
        turns = []
        for k, joint in enumerate(names):
            turns.append(way @ moved[parent[joint]] @ fitted[k] if joint in parent else turns[parents[k]])
        turned = build_body.joint_turns(model, entry | {"turns": np.array(turns), "legs": legs})
        head = way @ moved["Head"] @ fitted[at["head"]]
        for joint in ("head", "left_eye", "right_eye"):
            turned[at[joint]] = head
        if gait:
            for joint, turn in gait(moment, tipped, apart).items():
                turned[at[joint]] = turn
            turned[at["spine_1"]] = halfway(turned[at["hips"]], turned[at["spine_2"]])
        for kind, (angle, rounds) in motion.get("added", {}).items():
            add(turned, kind, np.radians(angle), 2 * np.pi * rounds * moment / times[-1], rounds)
        return np.array(turned)

    def add(turned, kind, angle, t, rounds):
        """Some more movement: degrees, and how often in all of it."""
        ahead, out = np.eye(3)[0], np.eye(3)[2]
        if kind == "bounce":
            # Thighs ahead and shins back: the feet stay under the hips, which
            # go down and up.
            bent = angle * (1 - np.cos(t)) / 2
            for side in ("left", "right"):
                turned[at[f"{side}_leg"]] = build_body.turn(ahead, -bent) @ turned[at[f"{side}_leg"]]
                turned[at[f"{side}_knee"]] = build_body.turn(ahead, bent) @ turned[at[f"{side}_knee"]]
            for joint in ("spine_2", "spine_3"):
                turned[at[joint]] = build_body.turn(ahead, 0.25 * bent) @ turned[at[joint]]
        elif kind == "wave":
            # The forearm from side to side, and the hand a bit later. No two
            # strokes are as wide, the upper arm gives way, and the weight goes
            # slowly from one leg to the other, with the head upright.
            slow = t / rounds
            wide = angle * (1 + 0.22 * np.sin(slow + 0.9))
            sway = np.radians(1.3) * np.sin(slow)
            nod = np.radians(2.2) * np.sin(slow - 0.7)
            swing = build_body.turn(out, np.radians(9) + wide * np.sin(t) + sway)
            late = build_body.turn(out, np.radians(6) + 1.35 * wide * np.sin(t - 0.5) + sway)
            lead = build_body.turn(out, 0.24 * wide * np.sin(t + 0.5) + sway)
            for k, joint in enumerate(names):
                if joint == "left_arm":
                    turned[k] = lead @ turned[k]
                elif joint == "left_elbow":
                    turned[k] = swing @ turned[k]
                elif joint.startswith("left_hand"):
                    turned[k] = late @ turned[k]
                elif joint in ("spine_2", "spine_3", "left_shoulder", "right_shoulder"):
                    turned[k] = build_body.turn(out, sway) @ turned[k]
                elif joint in ("head", "left_eye", "right_eye"):
                    turned[k] = build_body.turn(out, -nod) @ turned[k]
        elif kind == "pump":
            # Fists up and down, not both at quite the same time.
            for side, delay in (("left", 0.0), ("right", 0.35)):
                up = angle * np.sin(t - delay)
                for k, joint in enumerate(names):
                    if joint == f"{side}_arm":
                        turned[k] = build_body.turn(ahead, 0.4 * up) @ turned[k]
                    elif joint == f"{side}_elbow" or joint.startswith(f"{side}_hand"):
                        turned[k] = build_body.turn(ahead, -up) @ turned[k]
        else:
            raise ValueError(kind)

    def soles_of(turns):
        """Places under both feet, from the hips."""
        own = [np.zeros(3)]
        for k in range(1, len(names)):
            own.append(own[parents[k]] + turns[parents[k]] @ (places[k] - places[parents[k]]))
        points = []
        for side in ("left", "right"):
            for joint, ahead in (("foot", -0.05), ("toe_base", 0.0), ("toe_base", 0.06)):
                k = at[f"{side}_{joint}"]
                points.append(own[k] + turns[k] @ np.array([0.0, body_floor(model) - places[k, 1], ahead]))
        return np.array(points)

    def side_of(turns):
        """How far out the right heel is."""
        return -soles_of(turns)[3, 0]

    def reach(turns):
        """From the hips down to the lowest sole."""
        return -soles_of(turns)[:, 1].min()

    if gait:
        # Feet come down half the width of a step beside the middle: 9 cm for
        # those who walk and 4 for runners, about as in real people.
        wanted = 0.045 if motion["gait"] == "walking" else 0.02
        low, high = -6.0, 10.0
        for _ in range(12):
            apart = (low + high) / 2
            sides = [side_of(frame(moments[0], {}, t)) for t in np.linspace(0.05, stance - 0.05, 5)]
            low, high = (apart, high) if np.mean(sides) < wanted else (low, apart)
        print(f"{name}: legs {apart:.1f} degrees further apart")
    if motion.get("flight") == "steps":
        # How far the pelvis of the runners was tipped is not known. Whoever
        # jumps from one foot to the other lands as high as they took off.
        low, high = -4.0, 16.0
        for _ in range(12):
            tipped = (low + high) / 2
            landing, leaving = (reach(frame(moments[0], {}, t)) for t in (0.0, stance))
            low, high = (tipped, high) if landing < leaving else (low, tipped)
    frames = [frame(moved, legs if motion["loops"] else {}, t) for moved, t in zip(moments, times)]
    down = np.array([reach(turns) for turns in frames])
    lift = np.zeros(len(times))
    if motion.get("flight") == "steps":
        # Where the hips would be without a leg to push them, in the air.
        rise = 9.81 / 8 * ((0.5 - stance) * motion["seconds"]) ** 2
        share = (times % 0.5 - stance) / (0.5 - stance)
        level = reach(frame(moments[0], {}, stance))
        lift = np.where(share > 0, np.maximum(level + 4 * rise * share * (1 - share) - down, 0), 0)
    elif motion.get("flight") == "jump":
        # The feet leave the ground when the hips are as high as in standing,
        # and nothing but gravity moves these until legs that are still long
        # come down again.
        share, over = times / times[-1], np.where((height > 0) & (down > 0.95 * down[0]))[0]
        leaves, lands = share[over[0]], share[over[-1]]
        rise = 9.81 / 8 * ((lands - leaves) * motion["seconds"]) ** 2
        t = np.clip((share - leaves) / (lands - leaves), 0, 1)
        level = np.interp([leaves, lands], share, down)
        flying = level[0] + (level[1] - level[0]) * t + 4 * rise * t * (1 - t)
        lift = np.where((t > 0) & (t < 1), np.maximum(flying - down, 0), 0)
        times = share * motion["seconds"]
        # What is changed about the legs belongs to the pose in the air.
        share = lift / lift.max()
        scaled = [{side: [angle * s for angle in more] for side, more in legs.items()} for s in share]
        frames = [frame(moved, more) for moved, more in zip(moments, scaled)]
    if motion["loops"]:
        lift[-1] = lift[0]
    if gait:
        # The foot that is on the ground goes back under the hips, as fast as
        # these go ahead.
        soles = np.array([soles_of(turns) for turns in frames])
        used = [k for k, t in enumerate(times) if 0.08 < t < stance - 0.08]
        ball = soles[used, 4, 2]
        way = (ball[0] - ball[-1]) / (times[used[-1]] - times[used[0]])
        times = times * motion.get("seconds", way / speed)
        print(f"{name}: {way / times[-1]:.2f} m/s, those who were measured {speed:.2f}")
    if "--verbose" in sys.argv:
        print(np.round(down * 100, 1), np.round(lift * 100, 1), np.round(height * 100, 1))
    print(f"{name}: {len(times)} frames, {times[-1]:.2f} s, feet up to {lift.max() * 100:.1f} cm over the ground")
    turns = np.array([[build_body.quaternion(turn) for turn in turns] for turns in frames])
    # The same turn has two signs: those next to each other have the same.
    for k in range(1, len(turns)):
        turns[k] *= np.where((turns[k] * turns[k - 1]).sum(1, keepdims=True) < 0, -1, 1)
    return float(times[-1]), lift, turns


def body_floor(model):
    return float(model["template_vertex_positions"][:, 1].min())


def main(path, folder):
    model = np.load(path, allow_pickle=False)
    names = [str(joint) for joint in model["joint_names"]]
    reference = fit_body.Glb(folder / fit_body.KINDS["man_standard"])
    stored = build_body.FITS["poses"]
    fit_of = fit_body.stored_fit(names, reference, stored)
    parent = fit_body.PARENTS | fit_body.JOINTS
    fitted = [fit_of(parent[name], k) if name in parent else None for k, name in enumerate(names)]
    assert list(MOTIONS) == list(build_body.POSES)[: len(MOTIONS)], "one movement for every pose"
    output = b"SFMOTN01" + struct.pack("<2I", len(MOTIONS), len(names))
    for name, motion in MOTIONS.items():
        seconds, lift, turns = movement(model, reference, fitted, name, motion)
        output += struct.pack("<2If", len(turns), motion["loops"], seconds)
        output += lift.astype("<f4").tobytes() + np.round(turns * 32767).astype("<i2").tobytes()
    OUTPUT.write_bytes(output)
    print(f"{len(MOTIONS)} movements, {len(output) / 1e6:.2f} MB")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
