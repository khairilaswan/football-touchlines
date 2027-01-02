"""One wheel of the Tourer, standing at the origin. Its outside faces +x. The car uses it four times."""

from __future__ import annotations

import numpy as np

import body
from badge import sign
from carkit import parts
from carkit.form import smax, smin
from carkit.mesh import Car

R, RIM, HALF = body.WHEEL, 0.2455, 0.1125
FRONT = 0.082
BLADES = 9


def spokes(p):
    """One of nine blades that lean like those of a mill."""
    x, y, z = p.T
    r, a = np.hypot(y, z), np.arctan2(z, y)
    t = np.clip((r - 0.060) / (RIM - 0.066), 0, 1)
    middle = 0.19 * t**1.5 - 0.06
    half = 0.0150 + 0.0085 * t**1.6
    u = (a - middle) * r
    face = FRONT - 0.030 * (1 - t) ** 1.8 - 0.0035 * t**4
    # One edge of each blade stands a little higher than the other
    top = x - face - 0.16 * u
    blade = smax(smax(np.abs(u) - half, top, 0.006), face - 0.034 + 0.012 * t - x, 0.008)
    hub = smax(smax(r - 0.074, x - (FRONT - 0.0315), 0.010), FRONT - 0.066 - x, 0.006)
    ring = smax(smax(RIM - 0.0165 - r, r - RIM, 0.003), smax(x - FRONT + 0.0006, FRONT - 0.028 - x, 0.004), 0.004)
    d = smin(smin(blade, hub, 0.016), ring, 0.016)
    bore = smax(r - 0.0335, FRONT - 0.040 - x, 0.002)
    return smax(d, -bore, 0.002)


def bright(p, n):
    """Above zero on the faces of the blades, which are turned on a lathe."""
    r, a = np.hypot(p[:, 1], p[:, 2]), np.arctan2(p[:, 2], p[:, 1])
    t = np.clip((r - 0.060) / (RIM - 0.066), 0, 1)
    u = (a - 0.19 * t**1.5 + 0.06) * r
    top = p[:, 0] - (FRONT - 0.030 * (1 - t) ** 1.8 - 0.0035 * t**4) - 0.16 * u
    return np.minimum(np.minimum(0.0150 + 0.0085 * t**1.6 - 0.0026 - np.abs(u), top + 0.0045), np.minimum(r - 0.088, RIM - 0.0185 - r))


def build(car: Car, h=0.0034):
    parts.tyre(car, R, RIM, HALF)
    parts.spoked(car, spokes, BLADES, RIM, FRONT, h, bright)
    parts.rim_ring(car, RIM, FRONT, HALF)
    parts.bolts(car, 5, 0.054, FRONT - 0.034, 0.0088)
    parts.centre_cap(car, 0.0325, FRONT - 0.0295, sign(0.040))
    parts.valve(car, RIM, FRONT, 0.10)
    parts.brakes(car, 0.158, "caliper")
