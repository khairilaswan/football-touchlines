# Rebuild the match athlete from MakeHuman (see README.md).
#
#   python3 tools/makehuman/make.py [--skip-build]
#
# Builds the base body with its assets and one body per morph target, then
# runs fit.py to write src/screens/career/live/three/maps/athlete/.
import json, os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
BPY = os.environ.get("FSW_BPY_PYTHON", "/tmp/bpyenv/bin/python")
WORK = os.environ.get("FSW_MH_WORK", "/tmp/fsw-makehuman")
HAIRS = ["short01", "short02", "short03", "short04", "afro01", "long01", "ponytail01", "braid01"]
BASE = {"assets": [["eyes", "low-poly"], ["eyebrows", "eyebrow001"]] + [["hair", h] for h in HAIRS]}


def both(name, weight):
    return {f"{name.split('/')[0]}/l-{name.split('/')[1]}": weight, f"{name.split('/')[0]}/r-{name.split('/')[1]}": weight}


# One body per morph, named after the identity morphs in identity.ts. Each
# morph is the difference to the base body, applied with weights -1..1.
VARIANTS = {
    "mass": {"macro": {"weight": 0.65}},
    "muscle": {"macro": {"muscle": 0.9}},
    "shoulders": {"targets": {"torso/measure-shoulder-dist-decr": 0.3, **both("arms/upperarm-shoulder-muscle-decr", 0.3)}},
    "cheeks": {"targets": {**both("cheek/cheek-volume-incr", 1.0), "head/head-fat-incr": 0.5, "head/head-square": 0.4}},
    "jaw": {"targets": {"chin/chin-width-incr": 1.0, "chin/chin-prominent-incr": 0.6, "chin/chin-height-incr": 0.3}},
    "nose": {"targets": {"nose/nose-scale-horiz-incr": 1.0, "nose/nose-flaring-incr": 0.7, "nose/nose-volume-incr": 0.6}},
    "features": {"targets": {**both("cheek/cheek-bones-incr", 1.0), **both("eyes/eye-bag-decr", 0.6)}},
    "ears": {"targets": {**both("ears/ear-scale-incr", 1.0), **both("ears/ear-flap-incr", 0.5)}},
    "lips": {"targets": {"mouth/mouth-upperlip-volume-incr": 1.0, "mouth/mouth-lowerlip-volume-incr": 1.0, "mouth/mouth-scale-horiz-incr": 0.3}},
}

if __name__ == "__main__":
    os.makedirs(WORK, exist_ok=True)
    if "--skip-build" not in sys.argv:
        for name, spec in [("base", BASE), *VARIANTS.items()]:
            args = dict(spec, out=os.path.join(WORK, name))
            r = subprocess.run([BPY, "-I", os.path.join(HERE, "build.py"), "--", json.dumps(args)], capture_output=True, text=True)
            if r.returncode or "done" not in r.stdout:
                sys.exit(f"build {name} failed:\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
            print("built", name)
    subprocess.run([sys.executable, os.path.join(HERE, "fit.py"), WORK, *VARIANTS], check=True)
    subprocess.run([BPY, "-I", os.path.join(HERE, "finish.py")], check=True)
    subprocess.run([sys.executable, os.path.join(HERE, "kit.py")], check=True)
    subprocess.run([sys.executable, os.path.join(HERE, "faces.py")], check=True)
