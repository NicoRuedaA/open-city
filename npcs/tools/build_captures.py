"""Turn recorded movements into data for `body-core`.

    uv run --with numpy python tools/build_captures.py \
        <folder of read_captures.py> <folder of read_actions.py>

The recordings are the motion captures of Microsoft Rocketbox (MIT) in
captures.json, and the action moves in actions.json that personas-3d by Cdevida
made from those of the Carnegie Mellon Graphics Lab, for a woman and a man. Long
ones on the spot are cut where they come back to where they were, and those that
repeat end as they begin; feet that stand stay where they are. How to close them
without a jerk comes from Taller/fabrica/capturas.py of personas-3d (GPL-2.0).

Output: crates/body-core/data/captures.bin, little endian. "SFCAPT02", and the
number of movements, of turns in a frame and of grips; then how those who were
recorded stand, first the woman and the man of the captures and then those of
the action moves: height of the hips over the balls of the feet for legs of 1 m,
where the right upper arm, forearm and hand go and the palm looks (3 numbers
each), and the length of a hand up to its knuckles and of a leg (m).

Then for every movement its name (16 bytes) and 1 if it is one of the action
moves, and for the woman and the man:

- the number of frames, frames per second, speed (m/s for legs of 1 m), whether
  it ends as it begins, and the number of faces, hits, partners and things. No
  frames: she moves as he does.
- The frames, of 25 numbers of 16 bits: the point between the hips (3), and the
  ball of the right and of the left foot (3 each), in 1/5000 of the length of a
  leg, over the balls of somebody who stands; how much each foot stands (32767
  is all of it); how far the jaw is open, and how far the eyes look to the left
  and up from the head (1/100 degree); how far they have gone to the left and
  ahead (1/2000 of a leg), from where the places above are seen; height over the
  ground of the lowest point of the body without forearms and feet, and the
  places of the right and of the left wrist (3 each) over the ground, in 1/5000
  of a leg; and how
  much each hand holds on to something that stays (32767 is all of it).
  Then the turns (quaternion x, y, z, w; 32767 is 1), in the order of TURNS.
- The faces: when (0 to 1), and how strong FACES are (0 to 1).
- When they hit something (0 to 1).
- A partner: the name of the movement (16 bytes), where they are to the left and
  ahead (legs), how they are turned to the left, and how many seconds they begin
  later.
- Things: the name (8 bytes), what they are on (0 the hips, 1 and 2 the right
  and the left hand, 3 the ground), when they are there (0 to 1, 2 numbers), and
  the number of places: one, or one for every frame. A place (3) is in m from the
  wrist of a hand that hangs, or from between the hips of somebody who stands; on
  the ground it is in legs. Then the turn from there.

And the grips: name of the movement (16 bytes); 0 for the right hand, 1 for the
left one, and 2 for the left one before it taps; and for the woman and the man
the place and the turn of what is in the hand, as above, and the turns of the
fingers.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np

TOOLS = Path(__file__).resolve().parent
OUTPUT = TOOLS.parent / "crates/body-core/data/captures.bin"
CAPTURES = json.loads((TOOLS / "captures.json").read_text())
ACTIONS = json.loads((TOOLS / "actions.json").read_text())

FINGERS = [f"Finger{k}{part}" for k in range(5) for part in ["", 1, 2]]
# Turns in space since standing straight: the trunk and the arms.
TRUNK = ["Pelvis", "Spine", "Spine1", "Spine2", "Neck", "Head"]
ARMS = [f"{side} {part}" for side in "RL" for part in ["Clavicle", "UpperArm", "Forearm", "Hand"]]
# In space, since a leg that hangs and a foot that is flat and looks ahead.
LEGS = [f"{side} {part}" for side in "RL" for part in ["Thigh", "Foot", "Toe0"]]
# Against the hand, since a hand that hangs, along the axes of the hand.
HANDS = [f"{side} {part}" for side in "RL" for part in FINGERS]
TURNS = TRUNK + ARMS + LEGS + HANDS

# Longest and shortest movement on the spot (s), and how long the end takes to
# meet the beginning.
LONGEST, SHORTEST, MEET = 7.0, 3.5, 0.4
# Moments that are kept for each second.
FAST, SLOW = 30, 15
# Those that go on into another one.
CHANGES = ["walk-start", "walk-stop", "run-start", "run-stop", "walk-to-run", "run-to-walk"]
# How far (m) hips go before the figure itself goes with them.
STAYS = 0.3
FACES = [
    "cejas_bajas", "cejas_altas", "entornar", "disgusto", "abrir", "ojos_abiertos", "parpadeo", "labio_bajo"
]  # fmt: skip


def quaternion(m):
    """Of matrices, the last two axes."""
    m = np.asarray(m, float)
    t = np.einsum("...ii", m)
    q = np.empty(m.shape[:-2] + (4,))
    # The largest one of the four gives the others.
    size = np.stack([m[..., 0, 0], m[..., 1, 1], m[..., 2, 2], t], -1).argmax(-1)
    for k in range(3):
        i, j = (k + 1) % 3, (k + 2) % 3
        own = size == k
        n = m[own]
        w = np.empty((len(n), 4))
        w[:, k] = 1 + 2 * n[:, k, k] - t[own]
        w[:, i] = n[:, i, k] + n[:, k, i]
        w[:, j] = n[:, j, k] + n[:, k, j]
        w[:, 3] = n[:, j, i] - n[:, i, j]
        q[own] = w
    own = size == 3
    n = m[own]
    q[own] = np.stack(
        [n[:, 2, 1] - n[:, 1, 2], n[:, 0, 2] - n[:, 2, 0], n[:, 1, 0] - n[:, 0, 1], 1 + t[own]], -1
    )
    return q / np.linalg.norm(q, axis=-1, keepdims=True)


def about_y(angle):
    c, s = np.cos(angle), np.sin(angle)
    zero, one = np.zeros_like(c), np.ones_like(c)
    return np.stack([np.stack([c, zero, s], -1), np.stack([zero, one, zero], -1), np.stack([-s, zero, c], -1)], -2)


def smooth(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def pure(m):
    u, _, v = np.linalg.svd(m)
    return u @ v


class Capture:
    """Places and axes of the bones of a recording."""

    def __init__(self, folder, sex, path):
        file = np.load(folder / f"{sex}_{path.split('/')[-1]}.npz")
        self.number = {name: k for k, name in enumerate(file["names"])}
        self.places, self.axes = file["places"].astype(float), file["turns"].astype(float)

    def place(self, name):
        return self.places[:, self.number[name]]

    def turn(self, name):
        return self.axes[:, self.number[name]]

    def cut(self, first, last):
        self.places, self.axes = self.places[first : last + 1], self.axes[first : last + 1]

    def face_ahead(self):
        """Turn it so that the hips look ahead on average."""
        # The bones of the hips have their third axis to the left.
        left = self.turn("Pelvis")[:, :, 2].mean(0)
        back = about_y(np.arctan2(left[2], left[0]))
        self.places, self.axes = self.places @ back.T, back @ self.axes


def straight(folder, sex, path):
    """Axes of the bones of somebody who stands, the same on both sides, the
    length of a leg, and the height of the ball of the foot."""
    own = Capture(folder, sex, path)
    own.face_ahead()
    mirror = np.diag([-1.0, 1, 1])
    axes = {name: pure(own.turn(name).mean(0)) for name in own.number}
    out = {}
    for name in TRUNK:
        # Nobody leans to a side.
        x, _, z = axes[name].T
        x = x * [0, 1, 1] / np.linalg.norm(x[1:])
        z = np.array([1.0, 0, 0])
        out[name] = np.stack([x, np.cross(z, x), z], -1)
    for name in ARMS + HANDS:
        other = ("L" if name[0] == "R" else "R") + name[1:]
        # Seen in a mirror, one of the axes changes its side.
        seen = mirror @ axes[other]
        flip = [np.diag(d) for d in ([1.0, 1, -1], [1.0, -1, 1], [-1.0, 1, 1])]
        near = max(flip, key=lambda f: np.trace((seen @ f).T @ axes[name]))
        out[name] = pure(axes[name] + seen @ near)
    down, ahead, right = np.array([0, -1.0, 0]), np.array([0, 0, 1.0]), np.array([-1.0, 0, 0])
    for side in "RL":
        for part, first in [("Thigh", down), ("Foot", down), ("Toe0", ahead)]:
            out[f"{side} {part}"] = np.stack([first, np.cross(right, first), right], -1)
    leg = 0.0
    for side in "RL":
        bones = [own.place(f"{side} {part}") for part in ["Thigh", "Calf", "Foot"]]
        leg += sum(np.linalg.norm(a - b, axis=1).mean() for a, b in zip(bones, bones[1:])) / 2
    ball = np.mean([own.place(f"{side} Toe0")[:, 1].mean() for side in "RL"])
    hips = np.mean([own.place(f"{side} Thigh")[:, 1].mean() for side in "RL"])
    for name in {"MJaw", "REye"} & own.number.keys():
        out[name] = pure(np.mean(np.swapaxes(own.turn("Head"), 1, 2) @ own.turn(name), 0))
    hand = np.linalg.norm(own.place("R Hand")[0] - own.place("R Finger2")[0])
    # Bones have their first axis along them, and hands the second one out of
    # the palm.
    ways = [out["R UpperArm"][:, 0], out["R Forearm"][:, 0], out["R Hand"][:, 0], out["R Hand"][:, 1]]
    return out, leg, ball, struct.pack("<15f", (hips - ball) / leg, *np.concatenate(ways), hand, leg)


def window(own, rate=30):
    """The part of a long recording that ends most like it begins, with
    something going on."""
    count = len(own.places)
    longest, shortest = int(LONGEST * rate), int(SHORTEST * rate)
    if count <= longest * 1.35:
        return 0, count - 1
    names = ["Pelvis", "Spine2", "Head", "R UpperArm", "R Forearm", "R Hand", "L UpperArm", "L Forearm", "L Hand"]
    turns = np.stack([own.turn(name) for name in names], 1)
    speed = np.zeros(count)
    trace = np.einsum("tbij,tbij->tb", turns[1:], turns[:-1])
    speed[1:] = np.degrees(np.arccos(np.clip((trace - 1) / 2, -1, 1))).mean(1) * rate
    best = (np.inf, 0, 0)
    whole = np.concatenate([[0], np.cumsum(speed)])
    usual = np.percentile(speed, 75) + 1e-6
    feet = np.concatenate([own.place("R Foot"), own.place("L Foot"), own.place("Pelvis")], 1)
    for first in range(0, count - shortest, 3):
        lasts = np.arange(first + shortest, min(first + longest, count - 1) + 1, 3)
        trace = np.einsum("tbij,bij->tb", turns[lasts], turns[first])
        gap = np.degrees(np.arccos(np.clip((trace - 1) / 2, -1, 1))).mean(1)
        moved = np.abs(feet[lasts] - feet[first]).max(1) * 100
        alive = (whole[lasts] - whole[first]) / (lasts - first) / usual
        long = (lasts - first) / longest
        # Calm at both ends hides the seam.
        ends = (speed[lasts] + speed[first]) / usual
        score = gap / 4 + moved / 2 + 0.7 * ends - 2.0 * np.minimum(alive, 1.2) - 2.0 * long
        k = score.argmin()
        if score[k] < best[0]:
            best = (score[k], first, lasts[k])
    return best[1], best[2]


def meet(values, moments):
    """Let the last moments go over into the first one, without a jerk."""
    count = len(values)
    share = smooth((np.arange(count) - (count - 1 - moments)) / moments)
    return values + share.reshape(-1, *[1] * (values.ndim - 1)) * (values[0] - values[-1])


def follow(q):
    """The same sign for quaternions that are near each other."""
    q = q.copy()
    for k in range(1, len(q)):
        q[k] *= np.where((q[k] * q[k - 1]).sum(-1, keepdims=True) < 0, -1, 1)
    return q


def stretches(on):
    """Beginning and end of every stretch of the same value."""
    ends = [0, *(np.flatnonzero(on[1:] != on[:-1]) + 1), len(on)]
    return list(zip(ends, ends[1:]))


def standing(ball, speed, floor, leg):
    """Where the ball of a foot stays on the ground as it goes back, and how
    much it does so in every frame. The last frame is the first one again."""
    count = len(ball) - 1
    ring = np.concatenate([ball[count - 1 : count], ball])
    way = (ring[2:] - ring[:-2])[:, [0, 2]] * 15 / leg + [0, speed]
    ball = ball[:count]
    on = ((ball[:, 1] - floor) / leg < 0.022) & (np.linalg.norm(way, axis=1) < 0.45 + 0.12 * speed)
    if on.all():
        out = ball.copy()
        out[:, [0, 2]] = np.median(ball[:, [0, 2]], axis=0)
        return np.concatenate([out, out[:1]]), np.ones(count + 1)
    # Begin in the longest time in the air, for no step to be cut in two.
    twice = np.concatenate([on, on])
    first, _ = max((own for own in stretches(twice) if not twice[own[0]]), key=lambda own: own[1] - own[0])
    first %= count
    ball, on = np.roll(ball, -first, axis=0), np.roll(on, -first)
    # Without gaps and without single moments.
    for value, least in [(False, 3), (True, 4)]:
        for start, end in stretches(on):
            if on[start] == value and end - start < least and 0 < start and end < count:
                on[start:end] = not value
    out, share = ball.copy(), on.astype(float)
    for start, end in stretches(on):
        if on[start]:
            own = np.arange(start, end)
            back = -speed * leg * (own - own.mean()) / 30
            place = np.median(ball[own][:, [0, 2]] - np.stack([0 * back, back], 1), axis=0)
            out[own, 0], out[own, 2] = place[0], place[1] + back
    # What it was moved by goes away in a few frames before and after.
    moved, reach = out - ball, 4
    for k in np.flatnonzero(~on):
        near = [(abs(j), (k + j) % count) for j in range(-reach, reach + 1) if on[(k + j) % count]]
        if near:
            far, j = min(near)
            share[k] = 1 - smooth(far / (reach + 1))
            out[k] = ball[k] + moved[j] * share[k]
    out, share = np.roll(out, first, axis=0), np.roll(share, first)
    return np.concatenate([out, out[:1]]), np.append(share, share[0])


def standing_once(ball, floor, leg, stands=None):
    """The same for what does not repeat, with the ground at rest. `stands` tells
    when, if it is known."""
    count = len(ball)
    if stands is None:
        way = np.gradient(ball[:, [0, 2]], axis=0) * 30 / leg
        on = ((ball[:, 1] - floor) / leg < 0.022) & (np.linalg.norm(way, axis=1) < 0.45)
        for value, least in [(False, 3), (True, 3)]:
            for start, end in stretches(on):
                if on[start] == value and end - start < least and 0 < start and end < count:
                    on[start:end] = not value
    else:
        on = stands
    out, share = ball.copy(), on.astype(float)
    if stands is None:
        for start, end in stretches(on):
            if on[start]:
                out[start:end, 0], out[start:end, 2] = np.median(ball[start:end][:, [0, 2]], axis=0)
    moved, reach = out - ball, 4 if stands is None else 2
    for k in np.flatnonzero(~on):
        near = [(abs(j), k + j) for j in range(-reach, reach + 1) if 0 <= k + j < count and on[k + j]]
        if near:
            far, j = min(near)
            share[k] = 1 - smooth(far / (reach + 1))
            out[k] = ball[k] + moved[j] * share[k]
    return out, share


def calm(values, reach=8):
    """Smoother, with the same ends."""
    weight = np.hanning(2 * reach + 1)
    ends = [2 * values[0] - values[reach:0:-1], values, 2 * values[-1] - values[-2 : -reach - 2 : -1]]
    long = np.concatenate(ends)
    return sum(w * long[k : k + len(values)] for k, w in enumerate(weight)) / weight.sum()


def flat(turn, share, least, most):
    """A foot that stands and is almost flat lies flat: how far it tilts goes to
    nothing below some degrees."""
    ahead = turn[:, :, 2]
    heading = about_y(np.arctan2(ahead[:, 0], ahead[:, 2]))
    q = quaternion(np.swapaxes(heading, 1, 2) @ turn)
    q *= np.where(q[:, 3:] < 0, -1, 1)
    tilt = 2 * np.arccos(np.clip(q[:, 3], -1, 1))
    left = 1 - share * (1 - smooth((np.degrees(tilt) - least) / (most - least)))
    size = np.maximum(np.linalg.norm(q[:, :3], axis=1), 1e-9)
    axis, half = q[:, :3] / size[:, None], tilt * left / 2
    x, y, z = axis.T
    zero = np.zeros_like(x)
    cross = np.stack([np.stack([zero, -z, y], 1), np.stack([z, zero, -x], 1), np.stack([-y, x, zero], 1)], 1)
    s, c = np.sin(2 * half)[:, None, None], np.cos(2 * half)[:, None, None]
    return heading @ (np.eye(3) + s * cross + (1 - c) * cross @ cross)


def looks(own, axes):
    """How far the jaw is open, and the eyes look to the left and up (degrees)."""
    head = np.swapaxes(own.turn("Head"), 1, 2)
    jaw = np.einsum("tij,ij->t", head @ own.turn("MJaw"), axes["MJaw"])
    jaw = np.degrees(np.arccos(np.clip((jaw - 1) / 2, -1, 1)))
    # The first axis of an eye goes ahead. That of the head goes up, and the
    # third one to the left.
    way = (head @ own.turn("REye"))[:, :, 0]
    ahead = axes["REye"][:, 0]
    side = np.degrees(np.arcsin(way[:, 2]) - np.arcsin(ahead[2]))
    up = np.degrees(np.arcsin(way[:, 0]) - np.arcsin(ahead[0]))
    return np.stack([jaw, side, up], 1)


def since(own, axes):
    """How the bones are turned since somebody who stands."""
    turns = []
    for name in TURNS:
        turn = own.turn(name)
        if name in HANDS:
            hand, still = own.turn(f"{name[0]} Hand"), axes[f"{name[0]} Hand"]
            # Along the axes of space of a hand that hangs.
            turn = still @ np.swapaxes(hand, 1, 2) @ turn @ axes[name].T
        else:
            turn = turn @ axes[name].T
        turns.append(turn)
    return turns


def write(key, sex, still, travels, once, rate, speed, middle, feet, gone, low, wrists, turns, face, more):
    """The bytes of a movement. Places are seen from the way of the figure."""
    _, leg, _, _ = still
    assert len(middle) == len(turns) == len(gone) == len(wrists)
    numbers = np.concatenate(
        [
            middle / leg * 5000,
            *(ball / leg * 5000 for ball, _ in feet),
            np.stack([share for _, share in feet], 1) * 32767,
            face * 100,
            gone / leg * 2000,
            np.minimum(low / leg, 6)[:, None] * 5000,
            wrists[:, :6] / leg * 5000,
            wrists[:, 6:] * 32767,
        ],
        1,
    )
    assert numbers.shape[1] == 25 and np.abs(numbers).max() <= 32767, key
    faces, hits, others, things = more
    print(
        f"{key:13}{sex} {len(middle):4} frames {(len(middle) - 1) / rate:5.2f} s {speed * leg:5.2f} m/s "
        f"goes {gone[-1, 0]:5.2f} {gone[-1, 1]:5.2f} m stands {feet[0][1].mean():.2f} {feet[1][1].mean():.2f} "
        f"jaw {face[:, 0].max():4.1f} eyes {np.abs(face[:, 1:]).max():4.1f} "
        f"hips {middle[:, 1].min():.2f}-{middle[:, 1].max():.2f} m, leg {leg:.3f}, things {len(things)}"
    )
    out = struct.pack("<IIfIIIII", len(middle), rate, speed, not once, len(faces), len(hits), len(others), len(things))
    out += b"".join(
        np.round(n).astype("<i2").tobytes() + np.round(t * 32767).astype("<i2").tobytes()
        for n, t in zip(numbers, turns)
    )
    return out + b"".join([*faces, *hits, *others, *things])


def wrists_of(own, origin, gone, holds=None):
    """Places of the right and the left one, seen from the way of the figure, and
    how much each hand holds on to something that stays."""
    back = np.stack([gone[:, 0], 0 * gone[:, 0], gone[:, 1]], 1) + origin
    both = [own.place(f"{side} Hand") - back for side in "RL"]
    return np.concatenate([*both, np.zeros((len(back), 2)) if holds is None else holds], 1)


def make(folder, sex, key, path, still):
    axes, leg, floor, _ = still
    own = Capture(folder, sex, path)
    travels, once = path.startswith("xy/"), key in CHANGES
    first, last = (0, len(own.places) - 1) if travels else window(own)
    own.cut(first, last)
    own.face_ahead()
    count = len(own.places)
    hips = lambda: (own.place("R Thigh") + own.place("L Thigh")) / 2
    if travels:
        far = hips()[-1] - hips()[0]
        # Along the way that they go.
        turn = about_y(-np.arctan2(far[0], far[2]))
        own.places, own.axes = own.places @ turn.T, turn @ own.axes
    middle = hips()
    balls = [own.place(f"{side} Toe0").copy() for side in "RL"]
    # Every few frames the height of the floor is not the same in all files.
    low = min(np.percentile(ball[:, 1], 3) for ball in balls)
    level = low if abs(low - floor) < 0.05 else floor
    speed, gone = 0.0, np.zeros((count, 2))
    if once:
        origin = middle[0] * [1, 0, 1]
        middle, balls = middle - origin, [ball - origin for ball in balls]
        gone[:, 1] = calm(middle[:, 2])
        gone[:, 1] -= gone[0, 1]
        back = np.stack([gone[:, 0], 0 * gone[:, 0], gone[:, 1]], 1)
        feet = [standing_once(ball, level, leg) for ball in balls]
        feet = [(ball - back, share) for ball, share in feet]
        middle = middle - back
        face = looks(own, axes)
    else:
        if travels:
            far = middle[-1] - middle[0]
            speed = far[2] / (count - 1) * 30 / leg
            back = np.outer(np.arange(count) / (count - 1), far * [1, 0, 1])
            middle, balls = middle - back, [ball - back for ball in balls]
        origin = middle.mean(0) * [1, 0, 1]
        middle, balls = middle - origin, [ball - origin for ball in balls]
        moments = max(2, min(int(MEET * 30), count // 5))
        middle = meet(middle, moments)
        feet = [standing(meet(ball, moments), speed, level, leg) for ball in balls]
        face = meet(looks(own, axes), moments)
    turns = since(own, axes)
    for k, name in enumerate(TURNS):
        if name.endswith(("Foot", "Toe0")):
            share = feet["RL".index(name[0])][1]
            turns[k] = flat(turns[k], share, *((4, 12) if name.endswith("Foot") else (8, 20)))
    turns = follow(np.stack([quaternion(turn) for turn in turns], 1))
    if not once:
        end = np.where((turns[0] * turns[-1]).sum(-1, keepdims=True) < 0, -1, 1) * turns[0]
        share = smooth((np.arange(count) - (count - 1 - moments)) / moments)[:, None, None]
        turns = turns + share * (end - turns[-1])
    if travels:
        # Fingers flap by up to 50 degrees a frame in some recordings of steps.
        fingers = slice(len(TURNS) - len(HANDS), None)
        near = np.arange(-9, 10)
        weight = np.exp(-((near / 4.0) ** 2) / 2)
        if once:
            long = turns[np.clip(np.arange(-9, count + 9), 0, count - 1), fingers]
            turns[:, fingers] = sum(w * long[k : k + count] for k, w in enumerate(weight)) / weight.sum()
        else:
            loop = follow(turns[:-1, fingers])
            soft = sum(w * np.roll(loop, k, axis=0) for k, w in zip(near, weight)) / weight.sum()
            turns[:, fingers] = np.concatenate([soft, soft[:1]])
    turns /= np.linalg.norm(turns, axis=-1, keepdims=True)

    rate = FAST if travels else SLOW
    if not travels:
        # The last moment is the first one again: a whole number of steps.
        steps = round((count - 1) / 30 * rate)
        pick = moments_of(count, steps)
        middle, turns, face, gone = pick(middle), pick(turns), pick(face), pick(gone)
        turns /= np.linalg.norm(turns, axis=-1, keepdims=True)
        feet = [(pick(ball), pick(share)) for ball, share in feet]
        own.places, own.axes = pick(own.places), pick(own.axes)
    wrists = wrists_of(own, origin + [0, level, 0], gone if once else gone + back[:, [0, 2]] if travels else gone)
    middle, feet = middle - [0, level, 0], [(ball - [0, level, 0], share) for ball, share in feet]
    high = np.full(len(middle), np.inf)
    more = [], [], [], []
    return write(key, sex, still, travels, once, rate, speed, middle, feet, gone, high, wrists, turns, face, more)


def moments_of(count, steps):
    """Takes so many moments, at the same distance, out of others."""
    at = np.linspace(0, count - 1, steps + 1)
    k = np.minimum(at.astype(int), count - 2)
    part = at - k
    return lambda v: v[k] + part.reshape(-1, *[1] * (v.ndim - 1)) * (v[k + 1] - v[k])


def rotation(q):
    x, y, z, w = np.asarray(q, float) / np.linalg.norm(q)
    return np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ]
    )


def thing(name, bone, when, poses):
    """Bytes of something that is on a bone or on the ground."""
    out = name.encode().ljust(8, b"\0") + struct.pack("<IffI", bone, *when, len(poses))
    return out + b"".join(struct.pack("<7f", *place, *quaternion(turn[None])[0]) for place, turn in poses)


def things_of(own, takes, axes, leg, count, steps):
    """What somebody uses in one of the action moves."""
    out = []
    for item in takes["props"]:
        when = item["first"] / (count - 1), item["last"] / (count - 1)
        poses = [(np.array(key[:3]), rotation(key[3:])) for key in item["keys"]]
        if item["bone"] is None:
            assert len(poses) == 1
            out.append(thing(item["prop"], 3, when, [(poses[0][0] / leg, poses[0][1])]))
            continue
        still = axes[item["bone"]]
        # Places on the hips are seen from between both legs.
        off = np.zeros(3)
        if item["bone"] == "Pelvis":
            legs = (own.place("R Thigh") + own.place("L Thigh")) / 2
            off = still @ np.mean(np.einsum("tji,tj->ti", own.turn("Pelvis"), own.place("Pelvis") - legs), 0)
        if item["prop"] == "cuffs":
            # Each ring stays on its wrist once it is closed.
            place, turn = poses[-1]
            frame = item["last"]
            hands = {side: (own.place(f"{side} Hand")[frame], own.turn(f"{side} Hand")[frame]) for side in "RL"}
            at, axis = hands[item["bone"][0]]
            place, turn = at + axis @ place, axis @ turn
            for ring in item["rings"][-1]:
                middle, normal = place + turn @ ring[:3], turn @ ring[3:] / np.linalg.norm(ring[3:])
                side = min("RL", key=lambda side: np.linalg.norm(hands[side][0] - middle))
                at, axis = hands[side]
                other = np.cross(normal, axis[:, 0])
                other /= np.linalg.norm(other)
                own_axes = np.stack([np.cross(other, normal), other, normal], -1)
                still = axes[f"{side} Hand"]
                pose = still @ axis.T @ (middle - at), still @ axis.T @ own_axes
                out.append(thing("cuff", 1 + "RL".index(side), when, [pose]))
            continue
        bone = ["Pelvis", "R Hand", "L Hand"].index(item["bone"])
        if len(poses) > 1:
            # For every moment that is kept, still before and after.
            at = np.clip(np.linspace(0, count - 1, steps + 1) - item["first"], 0, len(poses) - 1)
            poses = [poses[k] for k in np.round(at).astype(int)]
        out.append(thing(item["prop"], bone, when, [(still @ place + off, still @ turn) for place, turn in poses]))
    return out


def act(folder, sex, key, takes, still):
    """One of the action moves, which have 60 moments a second."""
    axes, leg, floor, _ = still
    takes = takes["clips"][key][sex]
    own = Capture(folder, sex, key)
    count = len(own.places)
    steps = round((count - 1) / 60 * FAST)
    pick = moments_of(count, steps)
    things = things_of(own, takes, axes, leg, count, steps)
    stands = [np.zeros(count, bool), np.zeros(count, bool)]
    for start, end, side in takes["stands"]:
        stands[side][round(start * 60) : round(end * 60) + 1] = True
    middle = (own.place("R Thigh") + own.place("L Thigh")) / 2
    balls = [own.place(f"{side} Toe0") for side in "RL"]
    gone = np.zeros((count, 2))
    if np.linalg.norm(middle[:, [0, 2]] - middle[0, [0, 2]], axis=1).max() > STAYS:
        gone = calm(middle[:, [0, 2]], 16)
        gone = gone - gone[0]
    back = np.stack([gone[:, 0], 0 * gone[:, 0], gone[:, 1]], 1)
    feet = [standing_once(ball, floor, leg, on) for ball, on in zip(balls, stands)]
    feet = [(pick(ball - back - [0, floor, 0]), pick(share)) for ball, share in feet]
    turns = follow(np.stack([quaternion(turn) for turn in since(own, axes)], 1))
    turns = pick(turns)
    turns /= np.linalg.norm(turns, axis=-1, keepdims=True)
    holds = np.zeros((count, 2))
    for start, end, side in takes["holds"]:
        # A moment before and after, to come and go.
        at = np.arange(count) / 60
        own_share = smooth((at - start) / 0.15 + 1) * smooth((end - at) / 0.15 + 1)
        holds[:, side] = np.maximum(holds[:, side], own_share)
    wrists = pick(wrists_of(own, [0, 0, 0], gone, holds))
    middle, gone, low = pick(middle - back - [0, floor, 0]), pick(gone), pick(np.array(takes["low"]))
    seconds = (count - 1) / 60
    faces = [struct.pack("<9f", face["instante"] / seconds, *(face.get(name, 0) for name in FACES)) for face in takes["faces"]]
    hits = [struct.pack("<f", hit / seconds) for hit in takes["hits"]]
    others = [
        other["move"].encode().ljust(16, b"\0") + struct.pack("<4f", other["x"] / leg, other["z"] / leg, other["turn"], other["later"])
        for other in takes["others"]
    ]
    more = faces, hits, others, things
    face = np.zeros((steps + 1, 3))
    return write(key, sex, still, True, True, FAST, 0.0, middle, feet, gone, low, wrists, turns, face, more)


def grips(takes, stills):
    """How hands hold what they use in the captures."""
    out = []
    for key, (_, sides) in ACTIONS["grips"].items():
        for number, side in enumerate("RLT"):
            hand = "L" if side == "T" else side
            if hand not in sides or side == "T" and "apoyo" not in takes["grips"]["f"][key]["L"]:
                continue
            data = key.encode().ljust(16, b"\0") + struct.pack("<I", number)
            for sex in "fm":
                own, axes = takes["grips"][sex][key][hand], stills[sex][0]
                still, turn = axes[f"{hand} Hand"], rotation(own["q"])
                data += struct.pack("<7f", *(still @ turn.T @ -np.array(own["p"])), *quaternion((still @ turn.T)[None])[0])
                fingers = [rotation(q) for q in own["dedos"]]
                if side == "T":
                    fingers[3:6] = [rotation(q) for q in own["apoyo"]]
                for finger in range(5):
                    whole = np.eye(3)
                    for part in range(3):
                        whole = whole @ fingers[3 * finger + part]
                        name = f"{hand} " + FINGERS[3 * finger + part]
                        data += struct.pack("<4f", *quaternion((still @ whole @ axes[name].T)[None])[0])
            out.append(data)
    return out


def main(folder, actions):
    folder, actions = Path(folder), Path(actions)
    still = {sex: straight(folder, sex, CAPTURES["straight"]) for sex in "fm"}
    acting = {sex: straight(actions, sex, "straight") for sex in "fm"}
    takes = json.loads((actions / "actions.json").read_text())
    clips, holds = CAPTURES["clips"], grips(takes, acting)
    data = b"SFCAPT02" + struct.pack("<III", len(clips) + len(ACTIONS["clips"]), len(TURNS), len(holds))
    data += b"".join(who[sex][3] for who in (still, acting) for sex in "fm")
    for key, path in clips.items():
        data += key.encode().ljust(16, b"\0") + struct.pack("<I", 0)
        for sex in "fm":
            if sex == "f" and key in CAPTURES["only_of_men"]:
                data += bytes(32)
            else:
                data += make(folder, sex, key, path, still[sex])
    for key in ACTIONS["clips"]:
        data += key.encode().ljust(16, b"\0") + struct.pack("<I", 1)
        data += b"".join(act(actions, sex, key, takes, acting[sex]) for sex in "fm")
    data += b"".join(holds)
    OUTPUT.write_bytes(data)
    print(OUTPUT, len(data), "bytes")


if __name__ == "__main__":
    main(*sys.argv[1:])
