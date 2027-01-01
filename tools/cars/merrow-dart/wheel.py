"""One wheel of the Dart, standing at the origin. Its outside faces +x. The car uses it four times."""

from __future__ import annotations

import numpy as np

from badge import pill
from carkit.field import gradient, smax, smin
from carkit.kernel import thin
from carkit.mesh import Car, Sheet, block, cut, join, lathe, pick, raw, rotation, solid, strip

R = 0.317  # 205/55 R16
RIM = 0.2115
FACE = 0.072  # how far the face of the rim stands out from the middle of the tyre
HALF = 0.103

# The lathe turns around y. A wheel turns around x.
LAY = np.stack([[0, 0, 1], [1, 0, 0], [0, 1, 0]], 1).astype(float)
turned = lambda profile, sides, angle=35.0: lathe(profile, sides, angle).moved((0, 0, 0), LAY)


def tyre():
    side = [
        (0.2105, 0.083), (0.2150, 0.0925), (0.2215, 0.0955), (0.2255, 0.0945), (0.2290, 0.0975), (0.2480, 0.1025), (0.2660, 0.1032), (0.2800, 0.1015),
        (0.2815, 0.1028), (0.2835, 0.1026), (0.2850, 0.1006), (0.2950, 0.0975), (0.3030, 0.0925), (0.3095, 0.0850), (0.3130, 0.0770),
    ]
    tread = []
    # Four grooves run all the way round
    for centre, w in ((0.052, 0.0045), (0.019, 0.0055)):
        y = lambda x: R - 0.0040 * (abs(x) / 0.077) ** 2.2
        tread += [(y(centre + w), centre + w), (y(centre + w) - 0.0065, centre + w * 0.7), (y(centre - w) - 0.0065, centre - w * 0.7), (y(centre - w), centre - w)]
    half = side + tread
    profile = half + [(r, -x) for r, x in half[::-1]]
    s = turned([(r, x) for r, x in profile[::-1]], 96, 32)
    out = [s]
    # Short cuts across the shoulder
    n = 64
    for k in range(n):
        a = 2 * np.pi * k / n
        for e in (1, -1):
            x = np.array([0.060, 0.072, 0.082, 0.090]) * e
            r = np.array([0.3152, 0.3138, 0.3108, 0.3064])
            w = 0.0021
            skew = 0.05 * np.linspace(0, 1, 4)
            left = np.column_stack([x, np.cos(a + skew - w / R) * (r + 0.0003), np.sin(a + skew - w / R) * (r + 0.0003)])
            right = np.column_stack([x, np.cos(a + skew + w / R) * (r + 0.0003), np.sin(a + skew + w / R) * (r + 0.0003)])
            q = strip(np.array([left, right]))
            mid = np.column_stack([0 * q.p[:, 0], q.p[:, 1], q.p[:, 2]])
            out.append(q if np.einsum("ij,ij->i", q.n, mid).mean() > 0 else q.turned())
    return s, join(out[1:])


def spokes(p):
    """A fifth of the wheel's face, around the direction +y. Two blades leave the hub as one and part towards the rim."""
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    r = np.hypot(y, z)
    a = np.arctan2(z, y)
    t = np.clip((r - 0.055) / (RIM - 0.060), 0, 1)
    # The face falls towards the hub
    front = FACE - 0.026 * (1 - t) ** 1.6 - 0.004 * t**4
    thick = 0.030 - 0.010 * t
    # Each blade leans a little: one edge stands higher than the other
    split = 0.155 * t**0.9 + 0.01
    half = np.abs(a) - split
    wide = (0.0165 - 0.0055 * t) / np.maximum(r, 0.02)
    across = (np.abs(half) - wide) * r
    top = x - front - 0.10 * half * r
    blade = smax(smax(across, top, 0.006), front - thick - x, 0.006)
    # The hub and the rim's inner step join them
    hub = smax(smax(r - 0.071, x - (FACE - 0.0265), 0.008), (FACE - 0.062) - x, 0.006)
    ring = smax(smax((RIM - 0.0145) - r, r - RIM, 0.003), smax(x - FACE + 0.001, FACE - 0.026 - x, 0.004), 0.004)
    solid_ = smin(smin(blade, hub, 0.014), ring, 0.012)
    # Five bolts in wells, each between two pairs of blades
    b = np.pi / 5
    for s in (1, -1):
        well = np.hypot(y - 0.050 * np.cos(b * s), z - 0.050 * np.sin(b * s)) - 0.0125
        solid_ = smax(solid_, -smax(well, FACE - 0.045 - x, 0.002), 0.003)
    bore = np.hypot(y, z) - 0.0315
    return smax(solid_, -smax(bore, FACE - 0.034 - x, 0.002), 0.002)


def face(h=0.0032):
    low, high = (0.0, -0.005, -0.135), (FACE + 0.01, RIM + 0.004, 0.135)
    p, t = raw(spokes, low, high, h)
    s = Sheet(p, gradient(spokes, p), t)
    # Exactly one fifth
    for e in (1, -1):
        cutter = lambda q, e=e: np.sin(np.pi / 5) * q[:, 1] - e * np.cos(np.pi / 5) * q[:, 2] + 1e-9
        p, t, v = cut(s.p, s.t, cutter, spokes)
        t = t[v > 0]
        s = Sheet(p, gradient(spokes, p), t)
    # The front of the blades and of the rim is turned bright, the rest is dark paint
    flat = lambda q: (gradient(spokes, q)[:, 0] - 0.90) * 0.01
    p, t, v = cut(s.p, s.t, flat, spokes)
    n = gradient(spokes, p)
    m = p[t].mean(1)
    bright = (v > 0) & (np.hypot(m[:, 1], m[:, 2]) > 0.079)
    from carkit.mesh import outward

    out = {}
    for name, mask in (("rim_cut", bright), ("rim", ~bright)):
        q = outward(pick(p, n, t, mask))
        q = Sheet(*thin(q.p, q.n, q.t, 2.0e-4 if name == "rim_cut" else 3.5e-4, 0.05, 0.9 if name == "rim_cut" else 0.8))
        out[name] = join([q.moved((0, 0, 0), rotation([1, 0, 0], 2 * np.pi * k / 5)) for k in range(5)])
    return out


def build(car: Car, h=0.0032):
    rubber, cuts = tyre()
    car.add("wheel", "tyre", rubber)
    car.add("wheel", "gap", cuts)
    for name, s in face(h).items():
        car.add("wheel", name, s)
    # The lip of the rim and the barrel behind the blades
    car.add("wheel", "rim_cut", turned([(RIM - 0.0125, FACE - 0.0015), (RIM - 0.004, FACE + 0.002), (RIM + 0.001, FACE + 0.006), (RIM + 0.0045, FACE + 0.0115), (RIM + 0.0045, FACE + 0.0135), (RIM + 0.001, FACE + 0.0145), (RIM - 0.002, FACE + 0.0125)][::-1], 80, 50).turned())
    barrel = turned([(RIM - 0.012, FACE - 0.020), (RIM - 0.016, 0.03), (RIM - 0.022, -0.01), (RIM - 0.014, -0.07), (RIM - 0.006, -0.088)][::-1], 64, 50).turned()
    car.add("wheel", "rim", barrel)
    # Bolts, and the cap with the maker's sign
    for k in range(5):
        a = np.pi / 5 + 2 * np.pi * k / 5
        hexes = lathe([(0.0095, 0), (0.0095, 0.011), (0.0078, 0.0135), (1e-4, 0.0135)], 6, 20)
        car.add("wheel", "steel", hexes.moved((0, 0, 0), LAY).moved((FACE - 0.046, 0.050 * np.cos(a), 0.050 * np.sin(a))))
    car.add("wheel", "gloss", turned([(0.0305, FACE - 0.036), (0.0305, FACE - 0.0285), (0.029, FACE - 0.0268), (1e-4, FACE - 0.0262)], 36))
    car.add("wheel", "chrome", turned([(0.0318, FACE - 0.036), (0.0318, FACE - 0.0276), (0.0308, FACE - 0.0268), (0.0300, FACE - 0.0276)], 36))
    sign = np.stack([[0, 0, -1], [0, 1, 0], [1, 0, 0]], 1).astype(float)
    for material, s in pill(0.041, 0.0175, 0.0018):
        s = Sheet(s.p * [1, 1, 0.45], s.n, s.t)
        car.add("wheel", material, s.moved((FACE - 0.0262, 0, 0), sign))
    # A valve
    from carkit.mesh import tube

    car.add("wheel", "rubber", tube([(FACE - 0.030, RIM - 0.017, 0.012), (FACE - 0.012, RIM - 0.024, 0.012), (FACE - 0.004, RIM - 0.026, 0.012)], 0.0032, 8))
    # Brakes do not turn: they have a group of their own, but every corner has the same
    disc = [(0.070, 0.014), (0.072, 0.002), (0.138, 0.002), (0.140, 0.000), (0.140, -0.008), (0.139, -0.0085), (0.139, -0.0135), (0.140, -0.014), (0.140, -0.022), (0.138, -0.024), (0.070, -0.024)]
    car.add("wheel", "disc", turned(disc[::-1], 64, 30))
    car.add("wheel", "hub", turned([(0.0745, -0.02), (0.0745, 0.018), (0.070, 0.022), (0.03, 0.024), (1e-4, 0.024)], 36))
    shield = turned([(0.05, -0.040), (0.155, -0.040), (0.160, -0.030), (0.160, -0.040), (1e-4, -0.046)], 40)
    car.add("wheel", "under", shield, shield.turned())

    def calliper(p):
        y, z = p[:, 1], p[:, 2]
        r, a = np.hypot(y, z), np.arctan2(y, -z)
        body_ = smax(np.abs(r - 0.128) - 0.033, (np.abs(a - 0.55) - 0.46) * 0.128, 0.012)
        body_ = smax(body_, np.abs(p[:, 0] + 0.011) - 0.040, 0.012)
        slot = smax(np.abs(p[:, 0] + 0.011) - 0.0155, r - 0.1455, 0.004)
        window = smax((np.abs(a - 0.55) - 0.17) * 0.128, np.abs(r - 0.140) - 0.016, 0.006)
        return smax(smax(body_, -slot, 0.003), -smax(window, -p[:, 0] - 0.02, 0.004), 0.005)

    car.add("wheel", "caliper", solid(calliper, (-0.06, -0.06, -0.18), (0.04, 0.18, 0.06), 0.005, 2.5e-4, 0.05, 0.86))
