"""One wheel of the Regent, standing at the origin. Its outside faces +x. The car uses it four times."""

from __future__ import annotations

import numpy as np

import body
from badge import sign
from carkit import parts
from carkit.form import smax, smin, step
from carkit.mesh import Car

R, RIM, HALF = body.WHEEL, 0.2625, 0.1225
FRONT = 0.088
SPOKES = 16


def spokes(p):
    """One of sixteen straight spokes that open like a reed towards the rim."""
    x, y, z = p.T
    r, a = np.hypot(y, z), np.arctan2(z, y)
    t = np.clip((r - 0.070) / (RIM - 0.076), 0, 1)
    u = np.abs(a) * r
    half = 0.0098 + 0.0075 * step(t, 0.35, 1.0) - 0.0015 * t
    face = FRONT - 0.026 * (1 - t) ** 1.6 - 0.0030 * t**4
    spoke = smax(smax(u - half, x - face + 7.0 * u**2, 0.005), face - 0.036 + 0.010 * t - x, 0.008)
    # A slot splits each spoke near the rim
    slot = smax(smax(u - 0.0052 * step(t, 0.46, 0.72), 0.168 - r, 0.004), r - RIM + 0.030, 0.006)
    spoke = smax(spoke, -slot, 0.003)
    hub = smax(smax(r - 0.084, x - (FRONT - 0.0270), 0.010), FRONT - 0.066 - x, 0.006)
    ring = smax(smax(RIM - 0.0185 - r, r - RIM, 0.003), smax(x - FRONT + 0.0006, FRONT - 0.030 - x, 0.004), 0.004)
    d = smin(smin(spoke, hub, 0.010), ring, 0.010)
    bore = smax(r - 0.0415, FRONT - 0.040 - x, 0.002)
    return smax(d, -bore, 0.002)


def build(car: Car, h=0.0038):
    parts.tyre(car, R, RIM, HALF, 80)
    parts.spoked(car, spokes, SPOKES, RIM, FRONT, h, None, "rim_cut", "rim_cut")
    parts.rim_ring(car, RIM, FRONT, HALF, "rim_cut", "rim")
    parts.bolts(car, 5, 0.060, FRONT - 0.0285, 0.0090, np.pi / 16)
    parts.centre_cap(car, 0.0405, FRONT - 0.0225, sign(0.050, back=False), "enamel")
    parts.valve(car, RIM, FRONT, np.pi / 16)
    parts.brakes(car, 0.172, "caliper", 1.05)
