"""Builds the Merrow Dart for the game: python tools/cars/merrow-dart/build.py [--draft]

Writes src/cars/models/merrow-dart.glb, and showroom.glb with the hall around it."""

from __future__ import annotations

import sys
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE)]

import body  # noqa: E402
import cabin  # noqa: E402
import exterior  # noqa: E402
import shell  # noqa: E402
import wheel  # noqa: E402
from carkit import bake, glb, showroom  # noqa: E402
from carkit.mesh import Car, fine, join  # noqa: E402

OUT = HERE.parents[2] / "src" / "cars" / "models"
TRACK = 0.782
WHEELS = [(s * TRACK, body.WHEEL, z) for s in (1, -1) for z in body.AXLES]
# Where the wheels stand: to the side, up, and both axles. And how far to the left the driver sits.
FACTS = {"wheels": [TRACK, body.WHEEL, *body.AXLES], "driver": 0.37}

# The colours that the light bounces off, and the light that glass lets through. The game has its own, finer table.
TONES = {
    "paint": (0.03, 0.13, 0.15), "glass": (0, 0, 0), "satin": (0.5, 0.5, 0.5), "chrome": (0.6, 0.6, 0.6), "mirror": (0.6, 0.6, 0.6), "plate": (0.7, 0.7, 0.68),
    "reflector": (0.8, 0.8, 0.8), "rim": (0.16, 0.16, 0.17), "rim_cut": (0.6, 0.6, 0.6), "disc": (0.4, 0.4, 0.4), "steel": (0.5, 0.5, 0.5),
    "cloth": (0.10, 0.105, 0.11), "weave": (0.17, 0.175, 0.18), "head": (0.56, 0.55, 0.53), "pale": (0.50, 0.49, 0.47), "hard": (0.055, 0.057, 0.06), "soft": (0.045, 0.047, 0.05),
    "inlay": (0.06, 0.20, 0.21), "stitch": (0.15, 0.45, 0.46), "carpet": (0.04, 0.04, 0.042), "mat": (0.05, 0.05, 0.052), "gap": (0.005, 0.005, 0.005), "deep": (0.01, 0.01, 0.01),
    "lamp_lit": (0.5, 0.05, 0.05), "lamp_red": (0.3, 0.02, 0.02), "lamp_back": (0.3, 0.05, 0.05), "amber": (0.6, 0.25, 0.05), "lamp_white": (0.7, 0.7, 0.7), "drl": (0.8, 0.8, 0.8), "label": (0.7, 0.7, 0.7), "lamp_milk": (0.7, 0.7, 0.68), "buckle": (0.5, 0.03, 0.03),
}
CLEAR = {"glass": 0.80, "lamp_clear": 0.9, "lens": 0.8, "lamp_red": 0.3, "amber_clear": 0.5}


def _outside(h):
    car = Car()
    exterior.build(car, h)
    return car


def _wheel():
    car = Car()
    wheel.build(car)
    return car


def _inside(step, h):
    car = Car()
    if step == "lining":
        cabin.upper_lining(car)
        cabin.reveals(car, shell.panels(h), None)
        cabin.floor(car)
        cabin.above(car)
        cabin.belts(car)
    elif step == "dash":
        cabin.dash(car)
        cabin.steering(car)
        cabin.pedals(car)
    else:
        getattr(cabin, step)(car)
    return car


def model(h=0.009) -> Car:
    """All parts of the car, not lit yet."""
    with ProcessPoolExecutor(4) as pool:
        jobs = [pool.submit(_outside, h), pool.submit(_wheel)] + [pool.submit(_inside, step, h) for step in ("dash", "lining", "doors", "seats", "console")]
        car = Car()
        for job in jobs:
            for (group, material), sheets in job.result().parts.items():
                car.add(group, material, *sheets)
    # Light changes along big triangles, so none may be too big. Flat panels under an overhang need the smallest.
    for (group, material), sheets in car.parts.items():
        reach = 0.10 if group in ("body", "single") else {"inlay": 0.026, "weave": 0.04}.get(material, 0.065)
        car.parts[(group, material)] = [fine(join(sheets), reach)]
    return car


def main():
    draft = "--draft" in sys.argv
    began = time.time()
    car = model(0.011 if draft else 0.009)
    count = car.count()
    print(f"{sum(count.values())} triangles, {time.time() - began:.0f} s")
    for key, n in sorted(count.items(), key=lambda kv: -kv[1])[:14]:
        print("  ", *key, n)
    hall = showroom.build()
    light, room, share = bake.light(car, WHEELS, hall, TONES, CLEAR, rays=64 if draft else 400, rounds=3 if draft else 4)
    OUT.mkdir(parents=True, exist_ok=True)
    floor = (np.rint(share * 255).astype("u1").tobytes(), {"wide": share.shape[1], "long": share.shape[0], "half": [2.1, 3.4]})
    print("merrow-dart.glb", glb.write(OUT / "merrow-dart.glb", car.joined(), light, {"shadow": floor}, FACTS))
    print("showroom.glb", glb.write(OUT / "showroom.glb", hall.joined(), room))


if __name__ == "__main__":
    main()
