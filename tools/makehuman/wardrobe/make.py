# Make the clothes of the press room again, from the bodies to the game's files.
#
#   python3 tools/makehuman/wardrobe/make.py <dir with node_modules/meshoptimizer> [--skip-drape]
#
# Needs ../install.py once. About 8 minutes; `--skip-drape` keeps the cloth as
# it fell last time and only sews and packs it, in a minute.
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
BPY = os.environ.get("FSW_BPY_PYTHON", "/tmp/bpyenv/bin/python")
WORK = os.environ.get("FSW_WARDROBE_WORK", "/tmp/fsw-wardrobe")
GARMENTS = ["trousers", "shirt", "jacket", "jumper", "zip", "hoodie"]

HERS = dict(gender=0.0, muscle=0.45, firmness=0.6)
SLIM = {
    "torso/measure-shoulder-dist-decr": 0.3,
    "arms/l-upperarm-shoulder-muscle-decr": 0.3,
    "arms/r-upperarm-shoulder-muscle-decr": 0.3,
    "torso/torso-vshape-decr": 0.0,
    "torso/torso-muscle-pectoral-decr": 0.0,
}
# Somebody who sits at a desk, and the same person heavier: the clothes widen from one to the other.
# The athlete is the one of ../make.py.
BODIES = {
    "athlete": dict(),
    "man": dict(macro=dict(muscle=0.42, weight=0.5)),
    "man_mass": dict(macro=dict(muscle=0.42, weight=0.75)),
    "woman": dict(macro=dict(HERS, weight=0.45, cupsize=0.4), targets=SLIM),
    "woman_mass": dict(macro=dict(HERS, weight=0.68, cupsize=0.45), targets=SLIM),
}


def run(script, *args):
    """One step in Blender's Python, on two cores."""
    env = dict(os.environ, OMP_NUM_THREADS="2")
    r = subprocess.run([BPY, os.path.join(HERE, script), *args], capture_output=True, text=True, env=env)
    if r.returncode:
        raise SystemExit(f"{script} {' '.join(args)} failed:\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")


def each(job, things):
    with ThreadPoolExecutor(2) as pool:
        for thing in pool.map(job, things):
            print(thing, flush=True)


def body(name):
    run("../build.py", "--", json.dumps(dict(BODIES[name], out=os.path.join(WORK, name))))
    return f"built {name}"


def drape(piece):
    sex, name = piece
    run("drape.py", WORK, sex, name, f"{WORK}/{sex}_{name}.npz")
    return f"draped {sex} {name}"


def sew(piece):
    sex, name = piece
    run("tailor.py", WORK, sex, name, f"{WORK}/{sex}_{name}.npz", f"{WORK}/T_{sex}_{name}.npz")
    return f"sewn {sex} {name}"


if __name__ == "__main__":
    modules = os.path.abspath(sys.argv[1])
    pieces = [(sex, name) for name in GARMENTS for sex in ("man", "woman")]
    os.makedirs(WORK, exist_ok=True)
    each(body, BODIES)
    if "--skip-drape" not in sys.argv:
        each(drape, pieces)
    run("woman.py", WORK, f"{WORK}/woman_head.npz")
    each(sew, pieces)
    run("pack.py", WORK, modules)
