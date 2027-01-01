"""Light for a car in the showroom, worked out once and kept with each point.

What is kept is how bright white paper would be there, and how much of the hall the point can see.
The game multiplies the first with the colour and the second with what mirrors."""

from __future__ import annotations

import time

import numpy as np

from scipy.ndimage import gaussian_filter
from scipy.spatial import cKDTree

from .kernel import gather, lights, plant
from .mesh import Car, Sheet
from .showroom import GLOW, TONE


def solid_angle_sheets(car: Car, wheels, room: Car, tones, clear):
    """All triangles of the scene, the hall first: corners, colour, glow and share of light let through."""
    corners, tone, glow, through, owner = [], [], [], [], []

    def add(s: Sheet, colour, shine, pass_):
        corners.append(s.p[s.t].reshape(-1, 9))
        n = len(s.t)
        tone.append(np.tile(colour, (n, 1)))
        glow.append(np.tile(shine, (n, 1)))
        through.append(np.full(n, pass_))

    for (_, m), s in room.joined().items():
        add(s, TONE.get(m, (0.0, 0.0, 0.0)), GLOW.get(m, (0.0, 0.0, 0.0)), 0.0)
    count = sum(len(c) for c in corners)
    for (g, m), s in car.joined().items():
        for q in placed(g, s, wheels):
            add(q, tones.get(m, (0.05, 0.05, 0.05)), (0.0, 0.0, 0.0), clear.get(m, 0.0))
    del owner
    return np.concatenate(corners), np.concatenate(tone), np.concatenate(glow), np.concatenate(through), count


def placed(group, s, wheels):
    """Where the parts of a group stand in the whole car."""
    if group == "wheel":
        for x, y, z in wheels:
            q = s.moved((x, y, z)) if x > 0 else s.mirrored().moved((x, y, z))
            yield q
    elif group in ("body", "trim"):
        yield s
        yield s.mirrored()
    elif group == "off":
        yield s.mirrored()
    elif group == "pedals":
        yield s.moved((0.37, 0, 0))
    else:
        yield s


def even(p, n, values, near=0.012, count=14):
    """Take the grain out: each point gets the mean of those beside it that lie in the same face."""
    far, beside = cKDTree(p).query(p, count, distance_upper_bound=3 * near)
    beside = np.where(np.isfinite(far), beside, 0)
    off = p[beside] - p[:, None]
    lift = np.abs(np.einsum("ijk,ik->ij", off, n))
    same = np.clip(np.einsum("ijk,ik->ij", n[beside], n), 0, 1) ** 7
    weight = np.where(np.isfinite(far), np.exp(-0.5 * (np.where(np.isfinite(far), far, 0) / near) ** 2) * same * np.exp(-((lift / (0.3 * near)) ** 2)), 0)
    return np.einsum("ij,ijk->ik", weight, values[beside]) / weight.sum(1, keepdims=True)


def light(car: Car, wheels, room: Car, tones, clear, rays=196, rounds=3, floor=(3.4, 2.1), cells=(384, 240), log=print):
    """Returns {part: (points, 4)} and a picture of the floor around the car."""
    began = time.time()
    corners, tone, glow, through, count = solid_angle_sheets(car, wheels, room, tones, clear)
    plant(corners)
    lights(glow)
    c = corners.reshape(-1, 3, 3)
    middle = c.mean(1)
    way = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
    way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-20)
    got = np.zeros_like(corners[:, :3])
    for k in range(rounds):
        got, _ = gather(middle, way, 36, tone, glow, through, got, count, 11 * k + 1)
        log(f"  bounce {k + 1}: {time.time() - began:.0f} s")
    out = {}
    for (g, m), s in car.joined().items():
        q = next(iter(placed(g, s, wheels)))
        rgb, free = gather(q.p, q.n, rays, tone, glow, through, got, count, 77)
        # Where points stand far apart, `even` finds no others to lean on. They get more rays instead.
        alone = cKDTree(q.p).query(q.p, 7)[0][:, 6] > 0.022 if len(q.p) > 7 else np.ones(len(q.p), bool)
        if alone.any():
            more, more_free = gather(q.p[alone], q.n[alone], rays * 3, tone, glow, through, got, count, 78)
            rgb[alone], free[alone] = (rgb[alone] + 3 * more) / 4, (free[alone] + 3 * more_free) / 4
        out[(g, m)] = np.column_stack([rgb, free])
    for group in dict.fromkeys(g for g, _ in out):
        own = [k for k in out if k[0] == group]
        every = [car.joined()[k] for k in own]
        calm = even(np.concatenate([s.p for s in every]), np.concatenate([s.n for s in every]), np.concatenate([out[k] for k in own]))
        for k, part in zip(own, np.split(calm, np.cumsum([len(s.p) for s in every])[:-1])):
            out[k] = part
    hall = {}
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
        alone, _ = gather(middle[:count], way[:count], 64, tone[:count], glow[:count], through[:count], alone, count, 31 * k + 3)
    empty, _ = gather(at, up, 144, tone[:count], glow[:count], through[:count], alone, count, 5)
    for (g, m), s in room.joined().items():
        rgb, free = gather(s.p, s.n, 256, tone[:count], glow[:count], through[:count], alone, count, 9)
        hall[(g, m)] = np.column_stack([rgb, free])
    log(f"  floor and hall: {time.time() - began:.0f} s")
    share = (ground.mean(1) / np.maximum(empty.mean(1), 1e-6)).reshape(xx.shape)
    return out, hall, np.clip(gaussian_filter(share, 1.1, mode="nearest"), 0, 1)
