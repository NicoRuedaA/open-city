"""Average the steps of real people.

    uv run --with numpy python tools/read_gait.py <folder with walk/ and run/>

`walk/` has the files WBDS*walkOCang.txt of Fukuchi, Fukuchi and Duarte (2018),
"A public dataset of overground and treadmill walking kinematics and kinetics in
healthy individuals" (https://doi.org/10.6084/m9.figshare.5722711): 42 people
who walk at the speed they like. `run/` has the RBDS*processed.txt of Fukuchi,
Fukuchi and Duarte (2017), "A public dataset of running biomechanics"
(https://doi.org/10.6084/m9.figshare.4543435): 39 runners at 2.5, 3.5 and 4.5
m/s. Both are CC BY 4.0, as registered with DataCite.

Output: tools/gait.json, the mean angles (degrees) of a leg from the moment when
its heel comes down to the next one: thigh and shank ahead of straight down, the
toes up, all in the world; the thigh outwards; and in walking also the pelvis,
its own side ahead, up, and tipped forward from how it is on average.
"""

import csv
import json
import sys
from pathlib import Path

import numpy as np

STEPS = 40
OUTPUT = Path(__file__).resolve().parent / "gait.json"


def table(path):
    rows = [line.split("\t") for line in path.read_text().splitlines()]
    names = [name.strip() for name in rows[0]]
    values = np.array([[float(v) if v.strip() else np.nan for v in row] for row in rows[1:102]])
    # Some files fill what is missing with numbers that no leg reaches.
    return dict(zip(names, np.where(abs(values) > 500, np.nan, values).T))


def mean(tables, names):
    """Of both sides of everybody, over one step and the next."""
    every = np.array([t[name] for t in tables for name in names if name in t])
    # Nothing pushes against a foot in the air.
    curve = np.array([np.median(v) if len(v) else 0.0 for v in (step[~np.isnan(step)] for step in every.T)])
    # Where the end does not meet the start, both give way.
    gap = curve[-1] - curve[0]
    curve = curve - gap * (np.linspace(0, 1, len(curve)) - 0.5)
    return np.interp(np.arange(STEPS) / STEPS, np.linspace(0, 1, len(curve)), curve)


def rounded(curves):
    return {name: value if isinstance(value, float) else np.round(value, 2).tolist() for name, value in curves.items()}


def main(folder):
    walks = [table(path) for path in sorted((folder / "walk").glob("*walkOCang.txt"))]
    both = lambda name: mean(walks, [f"{side}{name}" for side in "RL"])
    tilt = both("PelvisAngleZ")
    thigh = both("HipAngleZ") - tilt
    shank = thigh - both("KneeAngleZ")
    flat = lambda foot: foot - np.median(foot[STEPS // 5 : STEPS * 2 // 5])
    with (folder / "WBDSinfo.csv").open() as file:
        speeds = [row["GaitSpeed(m/s)"] for row in csv.DictReader(file) if "walkOC" in row["FileName"]]
    speeds = [float(speed) for speed in speeds if speed.replace(".", "").isdigit()]
    result = {"walking": rounded({
        "people": float(len(walks)), "speed": round(float(np.mean(speeds)), 2) if speeds else 1.23,
        "thigh": thigh, "shank": shank, "foot": flat(both("FootAngleZ")),
        "out": both("PelvisAngleX") - both("HipAngleX"),
        "pelvis_ahead": both("PelvisAngleY"), "pelvis_up": both("PelvisAngleX"), "pelvis_forward": tilt - tilt.mean(),
    })}
    runs = [table(path) for path in sorted((folder / "run").glob("*processed.txt"))]
    for speed in (25, 35, 45):
        both = lambda name: mean(runs, [f"{side}{name}{speed}" for side in "RL"])
        hip, knee, ankle, push = both("hipAngZ"), both("kneeAngZ"), both("ankleAngZ"), both("grfY")
        # The pelvis was not written down: the sole is flat when it pushes most.
        middle = int(np.argmax(push))
        tilt = (hip - knee + ankle)[middle]
        used = sum(f"RhipAngZ{speed}" in t for t in runs)
        result[f"running_{speed}"] = rounded({
            "people": float(used), "speed": speed / 10, "stance": float(np.round((push > 0.05 * push.max()).mean(), 3)),
            "thigh": hip - tilt, "shank": hip - tilt - knee, "foot": hip - tilt - knee + ankle, "out": -both("hipAngX"),
        })
        print(speed, "pelvis tipped", round(float(tilt), 1), "stance", result[f"running_{speed}"]["stance"], "people", used)
    OUTPUT.write_text(json.dumps(result, separators=(",", ":")) + "\n")
    for name, curves in result.items():
        print(name, {k: v if isinstance(v, float) else [round(x) for x in v[::4]] for k, v in curves.items()})


if __name__ == "__main__":
    main(Path(sys.argv[1]))
