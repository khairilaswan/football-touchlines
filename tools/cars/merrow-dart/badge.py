"""The signs of a maker that does not exist: a flat pill with one wave through it, and plain letters."""

from __future__ import annotations

import numpy as np

from carkit.field import rounded
from carkit.mesh import Sheet, join, plate


def pill(w, h, rim=0.0042):
    """(material, sheet) pairs in a flat frame: x to the right, y up, z out."""
    r = h / 2
    a = np.linspace(-np.pi / 2, np.pi / 2, 17)
    shape = lambda g: np.vstack([np.column_stack([w / 2 - r + np.cos(a) * (r - g), np.sin(a) * (r - g)]), np.column_stack([-w / 2 + r - np.cos(a) * (r - g), -np.sin(a) * (r - g)])])
    out = [("chrome", plate(shape(0), 0.0045, 0.0018)), ("gloss", plate(shape(rim), 0.0049, 0.0003))]
    # Below the wave the pill is bright
    inner = w / 2 - rim - 0.0025
    x = np.linspace(-inner, inner, 40)
    wave = 0.17 * h * np.sin(x / inner * np.pi * 0.98) * np.cos(x / inner * 0.9)
    ri = r - rim - 0.0025
    edge = -np.sqrt(np.maximum(ri**2 - np.maximum(np.abs(x) - (w / 2 - r), 0) ** 2, 0))
    low = np.column_stack([x, np.minimum(edge, wave - 1e-4)])
    high = np.column_stack([x, np.clip(wave - 0.0016, edge + 2e-4, None)])
    out.append(("chrome", plate(np.vstack([low, high[::-1]]), 0.0062, 0.0007)))
    return out


# Each letter is a set of strokes on a field 1 high
STROKES = {
    "M": (0.95, [[(0, 0), (0, 1), (0.475, 0.28), (0.95, 1), (0.95, 0)]]),
    "E": (0.62, [[(0.62, 1), (0, 1), (0, 0), (0.62, 0)], [(0, 0.5), (0.54, 0.5)]]),
    "R": (0.68, [[(0, 0), (0, 1), (0.48, 1), (0.66, 0.86), (0.66, 0.60), (0.48, 0.46), (0, 0.46)], [(0.36, 0.46), (0.68, 0)]]),
    "O": (0.84, [[(0.26, 0), (0, 0.24), (0, 0.76), (0.26, 1), (0.58, 1), (0.84, 0.76), (0.84, 0.24), (0.58, 0), (0.26, 0)]]),
    "W": (1.15, [[(0, 1), (0.28, 0), (0.575, 0.78), (0.87, 0), (1.15, 1)]]),
    "D": (0.78, [[(0, 0), (0, 1), (0.48, 1), (0.78, 0.72), (0.78, 0.28), (0.48, 0), (0, 0)]]),
    "A": (0.84, [[(0, 0), (0.36, 1), (0.48, 1), (0.84, 0)], [(0.15, 0.34), (0.69, 0.34)]]),
    "T": (0.72, [[(0, 1), (0.72, 1)], [(0.36, 1), (0.36, 0)]]),
}


def stroke(path, width):
    """The outline of a line of even width with mitred corners."""
    p = np.asarray(path, float)
    closed = np.allclose(p[0], p[-1])
    if closed:
        p = p[:-1]
    d0 = p - np.roll(p, 1, 0)
    d1 = np.roll(p, -1, 0) - p
    if not closed:
        d0[0], d1[-1] = d1[0], d0[-1]
    unit = lambda d: d / np.linalg.norm(d, axis=1, keepdims=True)
    a, b = unit(d0), unit(d1)
    m = unit(np.stack([-(a + b)[:, 1], (a + b)[:, 0]], 1))
    k = 1 / np.clip((m * np.stack([-a[:, 1], a[:, 0]], 1)).sum(1), 0.45, 1)
    left, right = p + m * (width / 2 * k)[:, None], p - m * (width / 2 * k)[:, None]
    return left, right, closed


def letters(text, height, gap, weight=0.17, thick=0.0028):
    parts, x = [], 0.0
    for c in text:
        w, lines = STROKES[c]
        for path in lines:
            pts = np.array(path) * height * [1, 1] + [x, 0]
            left, right, closed = stroke(pts, weight * height)
            n = len(left)
            # One small plate for each piece, so that no outline has a hole
            for i in range(n if closed else n - 1):
                j = (i + 1) % n
                parts.append(plate(np.array([right[i], right[j], left[j], left[i]]), thick, 0.0005, 1))
        x += w * height + gap
    return join(parts)
