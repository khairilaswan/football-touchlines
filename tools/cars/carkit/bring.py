"""From the parts of a car to the file that the game opens: an even net for the light, the light, and then only the
triangles that show."""

from __future__ import annotations

import re
import sys
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter

from . import bake, fit, glb, showroom
from .fit import slim
from .kernel import gather, lights, plant
from .mesh import Car, Sheet, fine, join

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "src" / "cars" / "models"
# How many times the game draws each group
TIMES = {"body": 2, "trim": 2, "wheel": 4}


def finishes(*files):
    """What the game says about each surface: its colour and how much light it lets through."""
    found = {}
    for file in ("finishes.ts", *files):
        text = (ROOT / "src" / "cars" / file).read_text()
        for name, colour, rest in re.findall(r"^\s*(\w+): \{ colour: (black|\[[^\]]+\])(.*)$", text.split("hallFinishes")[0], re.M):
            rgb = (0.012, 0.0125, 0.0135) if colour == "black" else tuple(float(v) for v in colour[1:-1].split(","))
            clear = re.search(r"clear: ([\d.]+)", rest)
            shiny = "metal:" in rest or "coat:" in rest or float(re.search(r"rough: ([\d.]+)", rest)[1]) < 0.3
            found[name] = (rgb, float(clear[1]) if clear else 0.0, shiny)
    return found


def weld(s: Sheet):
    key = np.hstack([np.round(s.p / 1e-5), np.round(s.n * 250)]).astype(np.int64)
    _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
    t = back.ravel()[s.t]
    keep = (t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 2] != t[:, 0])
    return Sheet(s.p[first], s.n[first], t[keep]), keep


def _gather(job):
    """One group as a single net, with a number for the surface of each triangle."""
    names, sheets, reach, error, facing = job
    sheets = [fine(s, reach * 1.5) for s in sheets]
    name = np.concatenate([np.full(len(s.t), k, np.int32) for k, s in enumerate(sheets)])
    one, keep = weld(join(sheets))
    p, n, t, name, _ = slim(one.p, one.n, one.t, name[keep], None, error, facing, reach=reach)
    return names, p, n, t, name


def _finish(job):
    names, p, n, t, name, light, weight, error, facing, shade, reach = job
    # Nobody sees a soft shadow on black
    share = np.zeros((len(p), 2))
    for k in range(3):
        np.maximum.at(share, t[:, k], weight[name])
    scaled = np.column_stack([light[:, :3] * share[:, :1], light[:, 3:] * share[:, 1:]])
    p2, n2, t, name, _ = slim(p, n, t, name, scaled, error, facing, shade, reach)
    # The points that are left keep the light they had
    key = {row.tobytes(): i for i, row in enumerate(np.hstack([p, n]))}
    old = np.array([key[row.tobytes()] for row in np.hstack([p2, n2])], int)
    light = light[old]
    out = {}
    for k, name_ in enumerate(names):
        used, back = np.unique(t[name == k], return_inverse=True)
        if len(used):
            out[name_] = (Sheet(p2[used], n2[used], back.reshape(-1, 3)), light[used])
    return out


def groups(car: Car):
    """(names, sheets) for each net. What shows a picture stays as it is."""
    plain, drawn = {}, {}
    for (group, material), s in car.joined().items():
        if s.uv is not None:
            drawn[(group, material)] = s
        else:
            # Paint has no edge in common with anything else
            plain.setdefault((group, material == "paint"), []).append(((group, material), s))
    return plain, drawn


# How far above a surface its light is measured. Right on it, every seam and seal beside it would cast a smear.
LIFT = {"body": 0.006, "single": 0.004, "wheel": 0.002, "trim": 0.003, "cab": 0.0025}


def shine(car: Car, wheels, tones, clear, rays, rounds, sparks=16, floor=(3.4, 2.1), cells=(384, 240), log=print):
    """The light on every point of a car, and how much of it the car leaves to the floor."""
    began = time.time()
    hall = showroom.build()
    corners, tone, glow, through, count = bake.solid_angle_sheets(car, wheels, hall, tones, clear)
    plant(corners)
    lights(glow)
    c = corners.reshape(-1, 3, 3)
    middle = c.mean(1)
    way = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
    way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-20)
    # Twins get the light of the first: the other half of the car, and the other wheels
    first, twin, at = [np.arange(count)], np.arange(len(corners)), count
    for (group, _), s in car.joined().items():
        copies = len(list(bake.placed(group, s, wheels)))
        first.append(np.arange(at, at + len(s.t)))
        twin[at : at + len(s.t) * copies] = np.tile(first[-1], copies)
        at += len(s.t) * copies
    first = np.concatenate(first)
    got = np.zeros_like(corners[:, :3])
    for k in range(rounds):
        got[first], _ = gather(middle[first], way[first], sparks, tone, glow, through, got, count, 11 * k + 1)
        got = got[twin]
    log(f"  {rounds} bounces: {time.time() - began:.0f} s")
    joined, out = car.joined(), {}
    for group in dict.fromkeys(g for g, _ in joined):
        own = [k for k in joined if k[0] == group]
        placed = [next(iter(bake.placed(group, joined[k], wheels))) for k in own]
        p, n = np.concatenate([s.p for s in placed]), np.concatenate([s.n for s in placed])
        rgb, free = gather(p + n * LIFT.get(group, 0.002), n, rays, tone, glow, through, got, count, 77)
        calm = bake.even(p, n, np.column_stack([rgb, free]))
        # Paint is large and plain, and the eye finds every cloud in it
        paint = np.repeat([m == "paint" for _, m in own], [len(s.p) for s in placed])
        if paint.any():
            calm[paint] = bake.even(p[paint], n[paint], calm[paint], 0.030, 48)
        for k, part in zip(own, np.split(calm, np.cumsum([len(s.p) for s in placed])[:-1])):
            out[k] = part
    log(f"  car: {time.time() - began:.0f} s")
    x = (np.arange(cells[1]) + 0.5) / cells[1] * 2 - 1
    z = (np.arange(cells[0]) + 0.5) / cells[0] * 2 - 1
    zz, xx = np.meshgrid(z * floor[0], x * floor[1], indexing="ij")
    at = np.column_stack([xx.ravel(), np.zeros(xx.size), zz.ravel()])
    up = np.tile([0.0, 1, 0], (len(at), 1))
    ground, _ = gather(at, up, 144, tone, glow, through, got, count, 5)
    # The same hall without a car
    plant(corners[:count])
    lights(glow[:count])
    alone = np.zeros_like(corners[:count, :3])
    for k in range(rounds):
        alone, _ = gather(middle[:count], way[:count], 49, tone[:count], glow[:count], through[:count], alone, count, 31 * k + 3)
    empty, _ = gather(at, up, 144, tone[:count], glow[:count], through[:count], alone, count, 5)
    log(f"  floor: {time.time() - began:.0f} s")
    share = (ground.mean(1) / np.maximum(empty.mean(1), 1e-6)).reshape(xx.shape)
    return out, np.clip(gaussian_filter(share, 1.1, mode="nearest"), 0, 1)


def light_and_save(car: Car, file, wheels, facts, looks, paint, reach=0.030, rays=196, rounds=3, far=0.16, sparks=16, log=print):
    began = time.time()
    plain, drawn = groups(car)
    with ProcessPoolExecutor(4) as pool:
        jobs = [([k for k, _ in v], [s for _, s in v], reach if g[0] != "wheel" else 0.02, 7e-5, 0.0025 if g[1] else 0.007) for g, v in sorted(plain.items(), key=lambda kv: -sum(len(s.t) for _, s in kv[1]))]
        nets = list(pool.map(_gather, jobs))
    even = Car()
    for names, p, n, t, name in nets:
        for k, key in enumerate(names):
            used, back = np.unique(t[name == k], return_inverse=True)
            if len(used):
                even.parts[key] = [Sheet(p[used], n[used], back.reshape(-1, 3))]
    for key, s in drawn.items():
        even.parts[key] = [fine(s, 0.03)]
    log(f"  {sum(even.count().values())} triangles to light, {time.time() - began:.0f} s")
    tones = {name: look[0] for name, look in looks.items()} | {"paint": paint, "plate": (0.7, 0.7, 0.68)}
    clear = {name: look[1] for name, look in looks.items() if look[1]}
    light, share = shine(even, wheels, tones, clear, rays, rounds, sparks, log=log)
    code = lambda v: np.column_stack([np.cbrt(np.clip(v[:, :3] / glb.LIGHT_TOP, 0, 1)), np.clip(v[:, 3], 0, 1)])
    jobs = []
    for names, p, n, t, name in nets:
        # Each point has one light, whichever surface asks
        v = np.zeros((len(p), 4))
        for k, key in enumerate(names):
            used = np.unique(t[name == k])
            if len(used):
                v[used] = code(light[key])
        gloss = lambda m: 0.55 if m == "paint" or looks.get(m, ((0,) * 3, 0, True))[2] else 0.25
        weight = np.array([[np.cbrt(np.mean(tones.get(m, (0.1,) * 3))) + 0.08, gloss(m)] for _, m in names])
        group, own = names[0][0], names[0][1] == "paint"
        error, facing = (1.5e-4, 0.0030) if own else (3.5e-4, 0.036) if group == "wheel" else (3.2e-4, 0.034)
        jobs.append((names, p, n, t, name, v, weight, error, facing, 0.020, far))
    parts, shades = {}, {}
    with ProcessPoolExecutor(4) as pool:
        for got in pool.map(_finish, jobs):
            for key, (s, v) in got.items():
                parts[key] = s
                shades[key] = np.column_stack([v[:, :3] ** 3 * glb.LIGHT_TOP, v[:, 3]])
    lit = even.joined()
    for key in drawn:
        parts[key], shades[key] = lit[key], light[key]
    shown = sum(len(s.t) * TIMES.get(g, 1) for (g, _), s in parts.items())
    floor = (np.rint(share * 255).astype("u1").tobytes(), {"wide": share.shape[1], "long": share.shape[0], "half": [2.1, 3.4]})
    OUT.mkdir(parents=True, exist_ok=True)
    size = glb.write(OUT / file, parts, shades, {"shadow": floor}, facts)
    log(f"{file}: {size / 1e6:.1f} MB, {shown} triangles in the hall, {time.time() - began:.0f} s")
    return parts, shades


def _alone():
    """The processes share the work already, so the C code in each keeps to one thread."""
    fit.one_thread()


def _make(step):
    car = Car()
    step(car)
    return car


def run(name, look, steps, wheels, facts, paint):
    """Builds a car from its steps and writes its file. `--draft` on the command line is quicker and a little rougher."""
    began = time.time()
    car = Car()
    with ProcessPoolExecutor(4, initializer=_alone) as pool:
        for part in pool.map(_make, steps):
            for key, sheets in part.parts.items():
                car.add(*key, *sheets)
    print(f"{sum(car.count().values())} triangles, {time.time() - began:.0f} s")
    draft = "--draft" in sys.argv
    light_and_save(car, f"{name}.glb", wheels, facts, finishes(f"looks/{look}.ts"), paint, rays=64 if draft else 324, rounds=2 if draft else 4)
