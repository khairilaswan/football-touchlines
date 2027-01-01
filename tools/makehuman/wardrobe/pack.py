# Write the wardrobe of the press room: every garment for him and for her, and
# what makes the match athlete a woman. Ends in src/talk/press3d/maps/.
#
#   python pack.py <work dir> <dir with node_modules/meshoptimizer>
import json
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = os.path.join(HERE, "../../../src/talk/press3d/maps")
WORK, MODULES = sys.argv[1:3]
GARMENTS = ["shirt", "jumper", "zip", "hoodie", "jacket", "trousers"]
RATIOS = [0.52, 0.2, 0.06]
STEP, MOVE = 4e-5, 1e-5
EDGE = 0.08
os.makedirs(HOME, exist_ok=True)

blob, at = bytearray(), {}


def put(a):
    while len(blob) % 4:
        blob.append(0)
    offset = len(blob)
    blob.extend(np.ascontiguousarray(a).tobytes())
    return offset


def small(a, step, kind):
    out = np.round(a / step)
    limit = np.iinfo(kind).max
    assert np.abs(out).max() <= limit, np.abs(a).max()
    return out.astype(kind)


parts, loaded = [], []
for sex in ("man", "woman"):
    for name in GARMENTS:
        d = dict(np.load(f"{WORK}/T_{sex}_{name}.npz"))
        loaded.append((sex, name, d))
        # Seen as it is worn: the bind pose squeezes what lies in a bent joint.
        parts.append(dict(name=name, positions=d["sat"].round(5).ravel().tolist(), indices=d["tri"].ravel().tolist(), ratios=RATIOS, lock=False))
json.dump(parts, open(f"{WORK}/lod_in.json", "w"))
subprocess.run(["node", os.path.join(HERE, "../lod.mjs"), MODULES, f"{WORK}/lod_in.json", f"{WORK}/lod_out.json"], check=True)
levels = json.load(open(f"{WORK}/lod_out.json"))

meta = {"step": STEP, "moveStep": MOVE, "edge": EDGE, "uvStep": 1e-4, "garments": {}}
for (sex, name, d), lods in zip(loaded, levels):
    used = np.unique(np.concatenate([np.array(l, int) for l in lods]))
    number = np.full(len(d["bind"]), -1)
    number[used] = np.arange(len(used))
    assert len(used) < 65536
    g = {
        "count": len(used),
        "position": put(small(d["bind"][used], STEP, np.int16)),
        "normal": put(small(d["normal"][used], 1 / 127, np.int8)),
        "uv": put(small(d["uv"][used], 1e-4, np.int16)),
        "bones": put(d["bones"][used].astype(np.uint8)),
        "shares": put(d["shares"][used].astype(np.uint8)),
        # What it is made of, distance to an opening, light that gets there, part of the body
        "detail": put(np.stack([d["zone"][used], (d["edge"][used].clip(0, EDGE) / EDGE * 255).round(), (d["light"][used].clip(0, 1) * 255).round(), d["part"][used]], 1).astype(np.uint8)),
        "mass": put(small(d["mass"][used], MOVE, np.int16)),
        "levels": [],
    }
    for l in lods:
        g["levels"].append({"offset": put(number[np.array(l, int)].astype(np.uint16)), "count": len(l)})
    meta["garments"][f"{sex}.{name}"] = g
    print(sex, name, len(used), "points", [len(l) // 3 for l in lods], "triangles")

d = np.load(f"{WORK}/woman_head.npz")
keep = np.where((d["part"] == 0) | (d["part"] > 4))[0]
meta["woman"] = {
    "config": [[int(r[0]), *r[1:].round(4).tolist()] for r in d["config"]],
    # Her arms as long as de Leva (1996) has them for her height: see ../fit.py
    "arms": {"upper": 0.2785, "fore": 0.2675},
    "height": round(float(d["height"]), 4),
    "count": len(keep),
    "vertex": put(keep.astype(np.uint16)),
    "move": put(small(d["move"][keep], MOVE, np.int16)),
    "normal": put(small(d["normal"][keep], 1 / 127, np.int8)),
}
open(f"{HOME}/wardrobe.bin", "wb").write(blob)
json.dump(meta, open(f"{HOME}/wardrobe.json", "w"), separators=(",", ":"))
print(len(blob) // 1024, "KB")
