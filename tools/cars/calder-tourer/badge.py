"""The sign of a maker that does not exist: a bridge with two arches over a river, on a dark plate."""

from __future__ import annotations

import numpy as np

from carkit.field import rounded
from carkit.mesh import plate


def sign(w, rim=0.0034):
    """(material, sheet) pairs in a flat frame: x to the right, y up, z out."""
    h = w * 0.50
    o = lambda g: rounded([(-w / 2 + g, -h / 2 + g), (w / 2 - g, -h / 2 + g), (w / 2 - g, h / 2 - g), (-w / 2 + g, h / 2 - g)], h * 0.28 - g * 0.6, 8)
    k = w / 0.100
    a, top, low, pier = 0.0365 * k, 0.0125 * k, -0.0095 * k, 0.0062 * k
    r = (a - 1.5 * pier) / 2
    arc = np.linspace(0, np.pi, 15)
    arch = lambda c: [(c + np.cos(t) * r, low + 0.0035 * k + np.sin(t) * r * 0.86) for t in arc]
    c = pier / 2 + r
    bridge = [(-a, low), (-a, top), (a, top), (a, low), (c + r, low), *arch(c), (c - r, low), (-c + r, low), *arch(-c), (-c - r, low)]
    river = [(-a, low - 0.0052 * k), (a, low - 0.0052 * k), (a, low - 0.0026 * k), (-a, low - 0.0026 * k)]
    return [("chrome", plate(o(0), 0.0044, 0.0016)), ("gloss", plate(o(rim * k), 0.0048, 0.0003)), ("chrome", plate(bridge, 0.0062, 0.0006)), ("chrome", plate(river, 0.0062, 0.0005))]
