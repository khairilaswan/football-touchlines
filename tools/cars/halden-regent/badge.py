"""The sign of a maker that does not exist: a porch of three columns under a round arch."""

from __future__ import annotations

import numpy as np

from carkit.field import rounded
from carkit.mesh import plate


def sign(w, thick=0.0052, back=True):
    """(material, sheet) pairs in a flat frame: x to the right, y up, z out."""
    k = w / 0.1
    a = np.linspace(0, np.pi, 33)
    ring = lambda r, q: [(np.cos(t) * r * k, (0.006 + np.sin(t) * q) * k) for t in a]
    arch = ring(0.050, 0.046) + ring(0.0425, 0.0385)[::-1]
    out = []
    if back:
        field = ring(0.0440, 0.0405) + [(-0.0440 * k, -0.034 * k), (0.0440 * k, -0.034 * k)]
        out.append(("enamel", plate(np.array(field), thick * 0.72, 0.0004)))
    out.append(("chrome", plate(np.array(arch), thick, 0.0007)))
    column = lambda c, half, low, high: plate(rounded([((c - half) * k, low * k), ((c + half) * k, low * k), ((c + half * 0.82) * k, high * k), ((c - half * 0.82) * k, high * k)], 0.0004, 2), thick, 0.0006)
    out.append(("chrome", column(0.0, 0.0052, -0.034, 0.0345)))
    for e in (1, -1):
        out.append(("chrome", column(0.0235 * e, 0.0048, -0.034, 0.0270)))
        out.append(("chrome", plate(np.array([(e * 0.0425 * k, -0.034 * k), (e * 0.050 * k, -0.034 * k), (e * 0.050 * k, 0.0065 * k), (e * 0.0425 * k, 0.0065 * k)][:: e]), thick, 0.0006)))
    out.append(("chrome", plate(rounded([(-0.056 * k, -0.0425 * k), (0.056 * k, -0.0425 * k), (0.056 * k, -0.0355 * k), (-0.056 * k, -0.0355 * k)], 0.0005, 2), thick, 0.0006)))
    return out
