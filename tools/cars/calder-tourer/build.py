"""Builds the Calder Tourer for the game: python tools/cars/calder-tourer/build.py [--draft]

Writes src/cars/models/calder-tourer.glb."""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE)]

import body  # noqa: E402
import cabin  # noqa: E402
import exterior  # noqa: E402
import wheel  # noqa: E402
from carkit.bring import run  # noqa: E402

WHEELS = [(s * body.TRACK, body.WHEEL, z) for s in (1, -1) for z in body.AXLES]
# Where the wheels stand: to the side, up, and both axles. And how far to the left the driver sits.
FACTS = {"wheels": [body.TRACK, body.WHEEL, *body.AXLES], "driver": 0.38}
PAINT = (0.5, 0.485, 0.455)

if __name__ == "__main__":
    run("calder-tourer", "tourer", (exterior.build, wheel.build, *cabin.STEPS), WHEELS, FACTS, PAINT)
