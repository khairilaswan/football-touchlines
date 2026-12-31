"""Bake every take into one small file the match can read. See README.md."""

import json
import sys
from pathlib import Path

import headers
import keepers
import kicks
import numpy as np
import setpieces
import tackles
from gaits import pack, variations

OUT = Path(__file__).resolve().parents[2] / "src/screens/career/live/three/maps/motion"


def write(clips, folder):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    blob = []
    meta = {}
    at = 0
    for k, c in clips.items():
        t = c["take"]
        q_ = t.local().astype(float)
        for i in range(1, len(q_)):
            f = np.sum(q_[i] * q_[i - 1], -1) < 0
            q_[i][f] *= -1
        a = np.concatenate([np.round(q_.reshape(len(q_), -1) * 32767), np.round(t.pos * 4000), np.round(c["contact"] * 1000)], 1).astype(
            "<i2"
        )
        blob.append(a.tobytes())
        meta[k] = dict(at=at, frames=len(t), fps=round(float(t.fps), 4), loop=bool(c["loop"]), length=round(float(c["length"]), 4))
        at += a.size
        for x in ("marks",):
            if x in c:
                meta[k][x] = c[x]
    (folder / "motion.bin").write_bytes(b"".join(blob))
    (folder / "motion.json").write_text(json.dumps(meta, indent=1), newline="\n")
    print(len(clips), "clips", at * 2, "bytes")


if __name__ == "__main__":
    takes = pack()
    for kind in (headers, tackles, keepers, kicks, setpieces):
        kind.put(takes)
    takes.update(variations())
    write(takes, sys.argv[1] if len(sys.argv) > 1 else OUT)
