"""One wheel of the GT, standing at the origin. Its outside faces +x. The car uses it four times."""

from __future__ import annotations

import numpy as np

import body
from badge import sign
from carkit import parts
from carkit.form import smax, smin, soft_abs
from carkit.mesh import Car

R, RIM, HALF = body.WHEEL, 0.2745, 0.1375
FRONT = 0.094
SPOKES = 7


def _shape(p):
    """Each of seven spokes parts in two on its way out. Returns how far beside an arm a point is, its half width and its face."""
    r, a = np.hypot(p[:, 1], p[:, 2]), np.arctan2(p[:, 2], p[:, 1])
    t = np.clip((r - 0.055) / (RIM - 0.061), 0, 1)
    spread = 0.168 * np.clip((t - 0.26) / 0.74, 0, 1) ** 1.15
    u = (soft_abs(a, 0.006) - spread) * r
    half = 0.0135 - 0.0030 * t
    face = FRONT - 0.040 * (1 - t) ** 1.7 - 0.0020 * t**4
    return r, t, u, half, face


def spokes(p):
    x = p[:, 0]
    r, t, u, half, face = _shape(p)
    arm = smax(smax(np.abs(u) - half, x - face - 0.22 * smin(u, 0 * u, 0.006), 0.0055), face - 0.040 + 0.016 * t - x, 0.008)
    hub = smax(smax(r - 0.071, x - (FRONT - 0.0420), 0.010), FRONT - 0.076 - x, 0.006)
    ring = smax(smax(RIM - 0.0125 - r, r - RIM, 0.003), smax(x - FRONT + 0.0006, FRONT - 0.026 - x, 0.004), 0.004)
    d = smin(smin(arm, hub, 0.014), ring, 0.009)
    bore = smax(r - 0.0335, FRONT - 0.050 - x, 0.002)
    return smax(d, -bore, 0.002)


def bright(p, n):
    """The faces of the arms are turned on a lathe, and their sides stay dark."""
    r, t, u, half, face = _shape(p)
    return np.minimum(p[:, 0] - face - 0.22 * smin(u, 0 * u, 0.006) + 0.0024, np.minimum(r - 0.100, RIM - 0.0150 - r))


def build(car: Car, h=0.0030):
    parts.tyre(car, R, RIM, HALF, 80)
    parts.spoked(car, spokes, SPOKES, RIM, FRONT, h, bright)
    parts.rim_ring(car, RIM, FRONT, HALF, "rim", "rim")
    parts.bolts(car, 5, 0.052, FRONT - 0.0440, 0.0090, 0.3, "copper")
    parts.centre_cap(car, 0.0325, FRONT - 0.0400, sign(0.046), "gloss", "satin")
    parts.valve(car, RIM, FRONT, np.pi / 7)
    parts.brakes(car, 0.190, "copper", 1.25, 72)
