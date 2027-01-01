"""The hall that every car stands in. Both sides are the same, so that half a car is enough to light."""

from __future__ import annotations

import numpy as np

from .field import rounded
from .mesh import Car, Sheet, block, fine, lathe, patch, plate, sweep, tube

WIDE, TALL, LONG = 7.0, 3.9, 8.5  # half the width, the height, half the length

# The light that lamps give off, and the colour that everything throws back. The game reads the same table.
GLOW = {"strip": (15.0, 15.0, 15.3), "pane": (1.35, 1.42, 1.5), "cove": (5.0, 4.2, 3.2), "sign": (3.0, 3.0, 3.0)}
TONE = {
    "floor": (0.34, 0.34, 0.345),
    "ceiling": (0.16, 0.165, 0.175),
    "wall": (0.52, 0.52, 0.51),
    "panel": (0.085, 0.092, 0.10),
    "wood": (0.27, 0.165, 0.095),
    "metal": (0.10, 0.105, 0.11),
    "leaf": (0.06, 0.14, 0.05),
    "pot": (0.30, 0.30, 0.30),
    "seat": (0.14, 0.17, 0.18),
    "desk": (0.55, 0.55, 0.54),
}


def sheet(a, u, v, n, m):
    """A flat piece from a corner along two sides."""
    a, u, v = (np.asarray(x, float) for x in (a, u, v))
    return patch(lambda s, t: a + u * s[:, None] + v * t[:, None], n, m, uv=False)


def build() -> Car:
    hall = Car()
    add = lambda material, *s: hall.add("hall", material, *s)
    add("floor", sheet((-WIDE, 0, LONG), (2 * WIDE, 0, 0), (0, 0, -2 * LONG), 57, 69))
    add("ceiling", sheet((-WIDE, TALL, -LONG), (2 * WIDE, 0, 0), (0, 0, 2 * LONG), 15, 18))
    # Long lamps along the car
    for x in (-4.6, -2.35, 2.35, 4.6):
        add("strip", sheet((x - 0.09, TALL - 0.30, -5.6), (0.18, 0, 0), (0, 0, 11.2), 2, 13))
        add("metal", block((x, TALL - 0.245, 0), (0.24, 0.10, 11.3), 0.01, 1))
        for z in (-4.5, 0, 4.5):
            add("metal", tube([(x, TALL - 0.2, z), (x, TALL, z)], 0.006, 6, up=(1, 0, 0)))
    add("strip", sheet((-0.07, TALL - 0.30, -5.6), (0.14, 0, 0), (0, 0, 11.2), 2, 13))
    add("metal", block((0, TALL - 0.245, 0), (0.20, 0.10, 11.3), 0.01, 1))
    # Tall milky windows on both sides, in dark frames
    for e in (1, -1):
        x = e * WIDE
        out = (0, 0, 1) if e > 0 else (0, 0, -1)
        for k in range(5):
            z = -6.0 + 3.0 * k
            a = (x - e * 0.02, 0.42, z - 1.38 * e) if e > 0 else (x + 0.02, 0.42, z + 1.38)
            add("pane", sheet(a, np.array(out) * 2.76, (0, 2.70, 0), 7, 7))
            add("metal", block((x - e * 0.04, 1.77, z - 1.44), (0.12, 2.82, 0.10), 0.004, 1))
            add("metal", block((x - e * 0.04, 2.42, z), (0.10, 0.05, 2.80), 0.004, 1))
        add("metal", block((x - e * 0.04, 1.77, 7.56), (0.12, 2.82, 0.10), 0.004, 1))
        for y in (0.39, 3.15):
            add("metal", block((x - e * 0.04, y, 0.06), (0.14, 0.07, 15.1), 0.004, 1))
        for a, h in (((x, 0, -LONG * e), 0.40), ((x, 3.15, -LONG * e), TALL - 3.15)):
            add("wall", sheet(a, (0, 0, 2 * LONG * e), (0, h, 0), 18, 3))
        for z0, z1 in ((-LONG, -7.44), (7.60, LONG)):
            a, b = (z0, z1) if e > 0 else (z1, z0)
            add("wall", sheet((x, 0.35, a), (0, 0, b - a), (0, 2.85, 0), 3, 8))
    # Both ends: a dark wall with wooden slats, washed by a hidden lamp
    for e in (1, -1):
        z = e * LONG
        add("panel", sheet((e * WIDE, 0, z), (-2 * WIDE * e, 0, 0), (0, TALL, 0), 29, 12))
        for k in range(61):
            x = (k - 30) * 0.105
            add("wood", block((x, 1.62, z - e * 0.045), (0.052, 2.60, 0.05), 0.004, 1))
        add("metal", block((0, 2.97, z - e * 0.10), (6.6, 0.06, 0.20), 0.004, 1))
        add("cove", sheet((-e * 3.2, 2.938, z - e * 0.06), (e * 6.4, 0, 0), (0, 0, e * 0.04), 13, 2) if e < 0 else sheet((3.2, 2.938, z - 0.06), (-6.4, 0, 0), (0, 0, 0.04), 13, 2))
        add("metal", block((0, 0.26, z - e * 0.05), (6.5, 0.10, 0.10), 0.004, 1))
    # A desk and two chairs in front, a bench and plants behind
    z = LONG - 1.75
    top = rounded([(-1.25, -0.36), (1.25, -0.36), (1.25, 0.36), (-1.25, 0.36)], 0.06, 5)
    lay = lambda q: np.column_stack([q[:, 0], 0.72 + q[:, 2], q[:, 1] + z])
    add("desk", fixed(fine(plate(top, 0.035, 0.008, 2, lay), 0.25)))
    for e in (1, -1):
        add("desk", block((e * 1.12, 0.36, z), (0.05, 0.72, 0.62), 0.01, 1))
        chair(add, np.array([e * 0.62, 0, z - 0.85]), np.pi)
        plant(add, np.array([e * 4.6, 0, LONG - 0.9]), 7 + e)
        plant(add, np.array([e * 4.3, 0, -LONG + 0.9]), 3 + e)
    add("desk", fixed(fine(block((0, 0.40, z - 0.05), (2.19, 0.62, 0.03), 0.004, 1), 0.3)))
    add("metal", block((0.34, 0.765, z + 0.02), (0.20, 0.015, 0.16), 0.004, 1), block((0.34, 0.86, z + 0.06), (0.035, 0.18, 0.02), 0.004, 1), block((0.34, 1.02, z + 0.045), (0.54, 0.33, 0.025), 0.008, 2))
    for e in (1, -1):
        add("seat", block((e * 0.62, 0.40, -LONG + 0.95), (1.20, 0.16, 0.62), 0.05, 3), block((e * 0.62, 0.66, -LONG + 0.68), (1.20, 0.44, 0.15), 0.05, 3))
    for x in (-1.1, 0, 1.1):
        add("metal", block((x, 0.17, -LONG + 0.92), (0.04, 0.34, 0.55), 0.004, 1))
    return hall


def fixed(s):
    return s


def chair(add, at, turn):
    c, s = np.cos(turn), np.sin(turn)
    spin = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
    put = lambda q: q.moved(at, spin)
    add("seat", put(block((0, 0.46, 0), (0.48, 0.09, 0.46), 0.04, 3)), put(block((0, 0.74, 0.23), (0.44, 0.44, 0.06), 0.03, 3)))
    for x in (-0.20, 0.20):
        add("metal", put(tube([(x, 0.42, 0.18), (x * 1.1, 0.0, 0.24)], 0.010, 8, up=(1, 0, 0))), put(tube([(x, 0.42, -0.18), (x * 1.1, 0.0, -0.22)], 0.010, 8, up=(1, 0, 0))))


def plant(add, at, seed):
    luck = np.random.default_rng(seed)
    add("pot", lathe([(1e-4, 0.0), (0.17, 0.0), (0.21, 0.42), (0.20, 0.43), (0.185, 0.40), (1e-4, 0.39)], 28).moved(at))
    for k in range(26):
        a, lean, size = luck.uniform(0, 2 * np.pi), luck.uniform(0.15, 1.0), luck.uniform(0.7, 1.15)
        t = np.linspace(0, 1, 9)
        out = np.array([np.cos(a), 0, np.sin(a)])
        line = at + np.array([0, 0.38, 0]) + out * (0.03 + t[:, None] ** 1.5 * 0.55 * lean) + np.array([0, 1, 0]) * (t * (1.15 - 0.45 * lean) * size - 0.25 * lean * t**3)[:, None]
        wide = 0.045 * np.sin(np.clip(t * 0.93 + 0.07, 0, 1) * np.pi) ** 0.7
        side = np.cross(out, [0, 1, 0]) * wide[:, None]
        fold = np.array([0, 0.012, 0])
        from .mesh import strip

        leaf = strip(np.array([line - side + fold, line, line + side + fold]), angle=50)
        add("leaf", leaf, leaf.turned())
