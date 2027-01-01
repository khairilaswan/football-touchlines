"""The sign of a maker that does not exist: a comet with three tails that fan out behind it."""

from __future__ import annotations

import numpy as np

from carkit.field import rounded
from carkit.mesh import plate


def sign(w, thick=0.0050):
    """(material, sheet) pairs in a flat frame: x to the right, y up, z out."""
    k = w / 0.1
    a = np.linspace(0, 2 * np.pi, 40, endpoint=False)
    out = [("copper", plate(np.column_stack([np.cos(a) * 0.0115 - 0.0375, np.sin(a) * 0.0115]) * k, thick * 1.1, 0.0012))]
    for e, long in ((1, 0.040), (0, 0.050), (-1, 0.040)):
        t = np.linspace(0, 1, 12)
        x = -0.0195 + (long + 0.0195) * t
        y = e * (0.0066 + 0.0125 * t**1.5)
        half = 0.0031 * (1 - 0.72 * t)
        pts = np.vstack([np.column_stack([x, y + half]), np.column_stack([x, y - half])[::-1]]) * k
        out.append(("chrome", plate(rounded(pts, 0.0004 * k, 2), thick, 0.0007)))
    return out
