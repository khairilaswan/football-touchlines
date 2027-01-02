"""The inside of the Vantello GT: two cowls of black hide over cognac, bare metal to touch, and dials in tubes of their own."""

from __future__ import annotations

import numpy as np

import body
import shell
from badge import sign
from carkit import cabin as kit
from carkit.cabin import SIGNS, Arm, Leaning, Pad, Steering, dent, fix, pocket, put, solid, split, stitch, to_driver, zones
from carkit.field import rounded
from carkit.fit import within
from carkit.form import across, bump, flow, gradient, rbox, rrect, smax, smin, soft_abs, step
from carkit.mesh import Car, block, lathe, plate, strip, sweep, tube
from carkit.panels import strike, turned_to
from carkit.parts import slab, stand

SEAT = 0.385
EYE = np.array([SEAT, 1.045, -0.290])
TOP = lambda z: shell.belt(z) - 0.010
FLOOR = 0.186

# ------------------------------------------------------------ roof


def _roof(x, z):
    """The headlining over a place."""
    f = lambda p: -(body.upper(soft_abs(p[:, 0], 1e-4), p[:, 1], p[:, 2]) + 0.032)
    return strike(f, [[x, 1.00, z]], [[0, 1, 0]], 0.45)[0]


def roof(car):
    found = shell.panels(0.012)
    win = lambda p: np.maximum(shell.CUTS["windows"](p) - 0.004, -shell.pillar(p) - 0.004)
    line = lambda p: np.where(p[:, 2] > -1.02, p[:, 1] - np.maximum(shell.rail_y(p[:, 2]) - 0.054, 1.09), -1.0)
    kit.lining(car, body.upper, [win, lambda p: shell.windscreen(p) - 0.006, lambda p: shell.CUTS["backlight"](p) - 0.008], lambda z: TOP(z) - 0.006, line, high=(0.86, 1.33, 0.80), low=(-0.012, 0.85, -2.05), deep=0.032, pillar=0.012, where=1.16)
    for name in ("glass_f", "glass_c"):
        kit.reveal(car, body.skin, found[name], "seal_in")
    kit.reveal(car, body.skin, found["windscreen"], "hard")
    kit.reveal(car, body.skin, found["backlight"], "pale")
    kit.visor(car, _roof, 0.150, 0.520, -0.140, -0.005, "head", thick=0.014)
    mid, turn = kit.roof_frame(_roof, 0.0, -0.135, -0.040)
    o = rounded([(-0.080, -0.050), (0.080, -0.050), (0.066, 0.050), (-0.066, 0.050)], 0.022, 8)
    car.add("cab", "pale", fix(plate(o, 0.016, 0.006, 3).moved(mid - turn[:, 2] * 0.004, turn)))
    for e in (1, -1):
        car.add("cab", "lamp_milk", fix(plate(rounded([(-0.016, -0.016), (0.016, -0.016), (0.016, 0.016), (-0.016, 0.016)], 0.0155, 8), 0.0145, 0.002, 2).moved(mid + turn[:, 0] * 0.040 * e - turn[:, 1] * 0.014, turn)))
        _toggle(car, mid + turn[:, 0] * 0.040 * e + turn[:, 1] * 0.024 + turn[:, 2] * 0.0115, turn, 0.55)
    top = strike(body.skin, [[0, 1.22, 0.8]], [[0, -0.14, -1]])[0]
    kit.inner_mirror(car, (0.0, 1.118, -0.020), EYE, (0.108, 0.029, 3.2, 2.8), top + [0, -0.034, -0.030], "gloss")
    car.add("cab", "hard", fix(block(top + [0, -0.030, -0.034], (0.070, 0.026, 0.055), 0.011, 3)))


def _toggle(car, at, turn, size=1.0, group="cab", material="satin"):
    """A small metal lever in a collar."""
    t = np.asarray(turn)
    lay = np.stack([t[:, 0], t[:, 2], -t[:, 1]], 1)
    k = size
    car.add(group, material, lathe([(0.0098 * k, -0.002), (0.0098 * k, 0.0022 * k), (0.0084 * k, 0.0036 * k), (0.0052 * k, 0.0040 * k)], 28).moved(at, lay))
    way = t[:, 2] * 0.93 + t[:, 1] * 0.37
    line = np.asarray(at) + way * np.array([[0.0], [0.006], [0.013], [0.0195], [0.0225], [0.0240]]) * k
    car.add(group, material, sweep(line, np.column_stack([np.cos(np.linspace(0, 2 * np.pi, 15)[:-1]), np.sin(np.linspace(0, 2 * np.pi, 15)[:-1])]) * 0.0030 * k, t[:, 1], angle=60, scale=np.array([0.85, 0.85, 1.05, 1.35, 1.25, 0.70])))


# ------------------------------------------------------------ doors and the sides at the back

_FACE = [
    (0.17, flow((0.9, 0.740), (0.4, 0.752), (-0.3, 0.756), (-0.60, 0.735), (-0.85, 0.585), (-1.10, 0.520), (-1.6, 0.520)), None),
    (0.47, flow((0.9, 0.762), (0.4, 0.782), (-0.3, 0.786), (-0.60, 0.760), (-0.85, 0.610), (-1.10, 0.545), (-1.6, 0.540)), 0.24),
    (0.700, flow((0.9, 0.762), (0.4, 0.784), (-0.3, 0.788), (-0.60, 0.772), (-0.85, 0.700), (-1.10, 0.630), (-1.6, 0.560)), 0.10),
    (0.790, flow((0.9, 0.744), (0.4, 0.758), (-0.3, 0.762), (-0.60, 0.756), (-0.85, 0.735), (-1.10, 0.690), (-1.6, 0.580)), 0.060),
    (0.880, flow((0.9, 0.750), (0.4, 0.764), (-0.3, 0.768), (-0.60, 0.764), (-0.85, 0.748), (-1.10, 0.705), (-1.6, 0.590)), 0.07),
    (1.02, flow((0.9, 0.780), (0.4, 0.794), (-0.3, 0.796), (-0.60, 0.790), (-0.85, 0.770), (-1.10, 0.725), (-1.6, 0.600)), None),
]
face = lambda y, z: across(y, z, _FACE)
ARM = Arm(flow((-0.62, 0.560), (-0.30, 0.565), (0.00, 0.600), (0.24, 0.680), (0.42, 0.765)), lambda z: 0.074 * step(z, -0.560, -0.440) * (1 - step(z, 0.10, 0.44)), flow((-0.6, 0.030), (0.0, 0.028), (0.42, 0.012)), 0.024)
SPEAKERS = ((0.395, 0.440, 0.084),)
SWEEP_TOP = flow((-1.5, 0.850), (-0.9, 0.836), (-0.45, 0.806), (0.0, 0.795), (0.5, 0.806), (0.9, 0.820))
SWEEP_LOW = flow((-1.5, 0.470), (-0.9, 0.450), (-0.45, 0.405), (0.0, 0.440), (0.35, 0.560), (0.60, 0.720), (0.9, 0.900))


def walls(p):
    """Below zero further out than the inside of the doors."""
    ax, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    x = face(y, z)
    d = smax(x - ax, y - TOP(z), 0.032) * 0.90
    a = ARM.solid(ax, y, z, x)
    a = smax(a, -rbox(ax - x + 0.035, y - 0.612, z + 0.110, 0.0140, 0.036, 0.070, 0.012), 0.005)
    d = smin(d, a, 0.028)
    d = smin(d, pocket(ax, y, z, x, -0.42, 0.30, FLOOR - 0.016, flow((-0.5, 0.310), (0.0, 0.300), (0.35, 0.325)), 0.040), 0.006)
    return d + dent(_door(p), 0.006, 0.0035) + dent(_edge(p), 0.0024, 0.004)


def _door(p):
    return shell.CUTS["door_f"](p) + 0.022


def _edge(p):
    """Zero around the cognac field."""
    z = p[:, 2]
    return np.maximum(p[:, 1] - SWEEP_TOP(z), SWEEP_LOW(z) - p[:, 1])


def doors(car, h=0.0068):
    g = 0.0016
    floor = lambda p: FLOOR + 0.008 - p[:, 1]
    out = lambda p: np.maximum(p[:, 0] - 0.850, body.skin(p) + 0.012)
    spk = lambda p: np.min([np.hypot(p[:, 1] - y, p[:, 2] - z) - r for y, z, r in SPEAKERS], 0)
    off = lambda p: 0.007 - face(p[:, 1], p[:, 2]) + p[:, 0]
    arm = lambda p: smax(np.maximum(np.abs(p[:, 1] - ARM.y(p[:, 2])) - ARM.thick(p[:, 2]) - 0.032, 0.006 - ARM.reach(p[:, 2])), off(p), 0.004)

    def label(m):
        name = np.where(_edge(m) < 0, "cognac", "night").astype("U8")
        name[arm(m) < 0] = "night"
        name[spk(m) < 0] = "speaker"
        name[np.abs(_door(m)) < g] = "gap"
        name[(floor(m) > 0) | (out(m) > 0) | (m[:, 2] < -1.34) | (m[:, 2] > 0.82)] = ""
        return name

    put(car, "trim", zones(walls, (0.45, 0.17, -1.35), (0.865, 0.99, 0.83), h, [floor, out, *split(_door, -g, g), _edge, arm, spk], label, 0.7))
    on = lambda z, y: strike(walls, np.column_stack([np.full(len(z), 0.35), y, z]), [[1, 0, 0]])
    for z0, z1 in ((0.52, -0.535), (-0.590, -1.05)):
        z = np.linspace(z0, z1, 44)
        line = on(z, SWEEP_TOP(z))
        n = gradient(walls, line)
        car.add("trim", "brushed", sweep(line + n * 0.0010, slab(0.0125, 0.0044, 0.0018, 3), n, angle=50))
        line = on(z, SWEEP_TOP(z) + 0.0150)
        car.add("trim", "stitch", stitch(line, gradient(walls, line)))
    z = np.linspace(0.46, -0.535, 60)
    line = on(z, SWEEP_LOW(z) + 0.0095)
    car.add("trim", "stitch", stitch(line, gradient(walls, line)))
    for y, z, r in SPEAKERS:
        a = np.linspace(0, 2 * np.pi, 60, endpoint=False)
        line = on(z + np.cos(a) * r, y + np.sin(a) * r)
        car.add("trim", "copper", tube(line, 0.0018, 7, True, up=(1, 0, 0)))
    # The handle is a loop of hide between two metal ends
    at = on(np.array([0.255]), np.array([0.752]))[0]
    n = gradient(walls, at[None])[0]
    u = np.cross([0, 1.0, 0], n)
    kit.lever(car, at - n * 0.001, np.stack([u, np.cross(n, u), n], 1), 0.110, "brushed", "gloss", "satin", high=0.0165)
    z = np.linspace(-0.315, -0.475, 16)
    base = on(z, np.full(16, 0.700) + 0.02 * np.linspace(0, 1, 16))
    n = gradient(walls, base)
    k = np.linspace(0, 1, 16)
    line = base + n * (0.0030 + 0.030 * np.sin(np.pi * k) ** 0.8)[:, None]
    car.add("trim", "cognac", sweep(line, slab(0.026, 0.0052, 0.0022, 3), n, angle=60))
    for i in (0, -1):
        t = np.stack([np.cross([0, 1.0, 0], n[i]), [0, 1.0, 0], n[i]], 1)
        car.add("trim", "brushed", fix(block((0, 0, 0), (0.022, 0.032, 0.012), 0.004, 3).moved(base[i] + n[i] * 0.004, t)))

    def switch(group, z, dx=0.0):
        x = float(face(ARM.y(z), z)) - 0.038 + dx
        at = strike(walls, [[x, 0.84, z]], [[0, -1, 0]])[0]
        n = gradient(walls, at[None])[0]
        w = np.array([0, 0, 1.0]) - n * n[2]
        w /= np.linalg.norm(w)
        turn = np.stack([np.cross(w, n), w, n], 1)
        car.add(group, "gloss", fix(plate(rounded([(-0.0135, -0.0175), (0.0135, -0.0175), (0.0135, 0.0175), (-0.0135, 0.0175)], 0.004, 4), 0.0022, 0.0006).moved(at, turn)))
        line = at + n * np.array([[0.003], [0.0054], [0.0042], [0.0070]]) + w * np.array([[-0.012], [-0.002], [0.005], [0.013]])
        car.add(group, "brushed", sweep(line, slab(0.018, 0.0046, 0.0014, 2), n, angle=50))

    for dx in (-0.0165, 0.0165):
        switch("cab", 0.030, dx)
    switch("off", 0.030)
    kit.sill(car, 0.762, 0.74, -0.52, FLOOR + 0.014, "brushed", "night")


# ------------------------------------------------------------ floor and the shelf for bags


def floor(car):
    kit.carpet(car, 0.772, -1.05, 0.40, 0.86, FLOOR, 0.34, 0.80, (0.10, 0.20))
    kit.mat(car, 0.205, 0.640, -0.16, 0.430, FLOOR + 0.0005, edge="cognac", thick=0.009)
    kit.mat(car, 0.190, 0.560, -0.72, -0.44, FLOOR + 0.0005, edge="cognac", thick=0.009)
    # Behind the small seats the floor goes on up to the window, with two straps to hold a bag
    high = lambda z: 0.842 + 0.018 * step(-z, 1.5, 1.9)
    far = -1.985
    inside = lambda p: -body.skin(p)
    z = np.linspace(-1.100, far, 20)
    side = lambda y: strike(inside, np.column_stack([np.full(20, 0.30), y, z]), [[1, 0, 0]])[:, 0] - 0.040
    wide = side(high(z))
    rows = [np.column_stack([x, np.full(12, high(a)), np.full(12, a)]) for a, x in zip(z, np.linspace(0, wide, 12, axis=1))]
    car.add("trim", "carpet", turned_to(strip(np.array(rows)), (0, 1, 0)))
    # Hide stands around it, up to the frame of the window
    lid = strike(inside, np.column_stack([wide - 0.05, high(z), z]), [[0, 1, 0]])[:, 1] - 0.030
    top = np.minimum(TOP(z) + 0.004, lid)
    rows = [np.column_stack([side(y), y, z]) for y in np.linspace(high(z), top, 7)]
    car.add("trim", "night", turned_to(strip(np.array(rows)), (-1, 0, 0)))
    x = np.linspace(0, wide[-1], 14)
    lid = strike(inside, np.column_stack([x, np.full(14, high(far)), np.full(14, far)]), [[0, 1, 0]])[:, 1] - 0.030
    rows = [np.column_stack([x, y, np.full(14, far)]) for y in np.linspace(np.full(14, high(far)), np.maximum(lid, high(far) + 0.01), 5)]
    car.add("trim", "night", turned_to(strip(np.array(rows)), (0, 0, 1)))
    for x in (0.235,):
        z = np.linspace(-1.190, -1.800, 26)
        line = np.column_stack([np.full(26, x), high(z) + 0.006, z])
        car.add("trim", "cognac", sweep(line, slab(0.034, 0.0050, 0.0018, 3), (0, 1, 0), angle=60))
        for e in (1, -1):
            car.add("trim", "stitch", stitch(line + [0.0135 * e, 0.0027, 0], (0, 1, 0)))
        at = line[9] + [0, 0.004, 0]
        o = rounded([(-0.024, -0.016), (0.024, -0.016), (0.024, 0.016), (-0.024, 0.016)], 0.004, 4)
        car.add("trim", "brushed", tube(np.column_stack([o[:, 0] + at[0], np.full(len(o), at[1]), o[:, 1] + at[2]]), 0.0026, 8, True))
        car.add("trim", "brushed", tube([at + [0, 0.001, -0.016], at + [0, 0.002, 0.018]], 0.0020, 8))


# ------------------------------------------------------------ dashboard

HUB = np.array([SEAT, 0.728, 0.226])
bow = lambda x: 0.052 * (x / 0.76) ** 2
PROFILE = rounded(
    [(0.90, 0.852), (0.76, 0.872), (0.62, 0.878), (0.52, 0.874), (0.446, 0.858), (0.430, 0.838), (0.440, 0.822), (0.468, 0.814), (0.462, 0.772), (0.442, 0.738), (0.424, 0.728), (0.406, 0.708), (0.404, 0.668), (0.430, 0.590), (0.50, 0.510), (0.64, 0.465), (0.90, 0.440)],
    [0, 0.1, 0.15, 0.12, 0.030, 0.016, 0.010, 0.006, 0.05, 0.010, 0.014, 0.022, 0.03, 0.08, 0.08, 0.10, 0],
    7,
)
DIALS = ((0.0, 0.0540, 0.0), (0.0960, 0.0360, -0.0080), (-0.0960, 0.0360, -0.0080))
DIAL_Y = 0.780
STACK = flow((0.44, 0.090), (0.52, 0.172), (0.62, 0.262), (0.72, 0.338), (0.80, 0.382), (0.90, 0.42))
stack_half = flow((0.40, 0.118), (0.55, 0.124), (0.70, 0.138), (0.82, 0.146))
# Where the tubes end, behind the dials
FAR_END = 0.437 + bow(SEAT)
SIDE_VENTS = ((0.672, 0.789), (-0.672, 0.789))
GLOVE = rounded([(-0.175, 0.560), (-0.670, 0.560), (-0.670, 0.694), (-0.175, 0.694)], 0.026, 8)


def _lift(x):
    """One cowl before each of the two in front."""
    return 0.046 * bump(soft_abs(x, 0.02) - SEAT, 0.205)


def _tubes(p, grow, front):
    """The dials stand in three tubes, cut off on a slope."""
    x, y, z = p[:, 0] - SEAT, p[:, 1] - DIAL_Y, p[:, 2] - bow(SEAT)
    out = np.full(len(p), 9.0)
    for dx, r, dy in DIALS:
        q = np.hypot(x - dx, y - dy) - r - grow
        out = smin(out, smax(q, front - 0.20 * (y - dy) - z, 0.005), 0.008) if grow > 0 else np.minimum(out, q)
    return out


def dash_solid(p):
    x, y, z = p[:, 0], p[:, 1], p[:, 2] - bow(p[:, 0])
    up = _lift(x)
    share = step(y, 0.800, 0.850)
    d = within(np.column_stack([z + up * 0.55 * share, y - up * share]), PROFILE)
    stack = smax(smax(soft_abs(x, 1e-3) - stack_half(y), STACK(y) - z, 0.026), y - 0.846 + 0.9 * np.maximum(0.40 - z, 0) ** 2, 0.020)
    d = smin(d, smax(stack, z - 0.70, 0.01), 0.026)
    d = smin(d, smax(_tubes(p, 0.0085, 0.392), z - 0.62, 0.03), 0.014)
    d = smax(d, -smax(_tubes(p, 0.0, 0), p[:, 2] - FAR_END, 0.003), 0.003)
    for cx, cy in SIDE_VENTS:
        d = smax(d, -smax(rrect(x - cx, y - cy, 0.060, 0.0165, 0.0155), z - 0.540, 0.003), 0.003)
    return d + dent(_lid(p), 0.0045, 0.0032) + dent(_brow(p), 0.0028, 0.005)


def _lid(p):
    return np.where((p[:, 2] < 0.56) & (p[:, 0] < -0.1), within(p[:, :2], GLOVE), 1.0)


def _brow(p):
    return np.where((p[:, 1] > 0.835) & (_tubes(p, 0.0, 0) > 0.022), p[:, 2] - bow(p[:, 0]) + 0.55 * _lift(p[:, 0]) - 0.482, 1.0)


def dash(car, h=0.0066):
    zz = lambda p: p[:, 2] - bow(p[:, 0])
    clear = lambda p: _tubes(p, 0.0, 0) - 0.0100
    band = lambda p: np.where((zz(p) < 0.60) & (np.abs(p[:, 0]) > 0.10), np.maximum(np.abs(p[:, 1] - 0.7770) - 0.0385, stack_half(p[:, 1]) + 0.004 - np.abs(p[:, 0])), 1.0)
    vents = lambda p: np.min([np.maximum(rrect(p[:, 0] - a, p[:, 1] - b, 0.0615, 0.0180, 0.0170), zz(p) - 0.58) for a, b in SIDE_VENTS], 0)
    nest = lambda p: np.maximum(_tubes(p, 0.0, 0) + 0.0004, 0.386 - 0.20 * (p[:, 1] - DIAL_Y) - zz(p))
    soft = lambda p: p[:, 1] - 0.7180
    stack = lambda p: np.where((zz(p) < 0.44) & (p[:, 1] < 0.86), np.maximum(smax(np.abs(p[:, 0]) - stack_half(p[:, 1]) + 0.016, p[:, 1] - 0.836, 0.02), 0.475 - p[:, 1]), 1.0)
    flank = lambda p: np.where((zz(p) < 0.44) & (p[:, 1] < 0.74), np.abs(p[:, 0]) - stack_half(p[:, 1]) - 0.010, 1.0)
    ends = lambda p: np.abs(p[:, 0]) - 0.772
    hide = lambda p: np.maximum(p[:, 2] - 0.86, body.skin(p) + 0.012)

    def label(m):
        out = np.where(soft(m) > 0, "night", "cognac").astype("U8")
        out[(band(m) < 0) & (clear(m) > 0)] = "brushed"
        out[flank(m) < 0] = "night"
        out[stack(m) < 0] = "brushed"
        out[clear(m) < 0] = "night"
        out[(vents(m) < 0) | (nest(m) < 0)] = "deep"
        out[np.abs(_lid(m)) < 0.0012] = "gap"
        out[(ends(m) > 0) | (hide(m) > 0)] = ""
        return out

    cuts = [ends, hide, soft, band, clear, vents, nest, stack, flank, *split(_lid, -0.0032, -0.0012, 0.0012, 0.0032), _brow]
    put(car, "cab", zones(dash_solid, (-0.79, 0.40, 0.05), (0.79, 0.96, 0.87), h, cuts, label, 0.8))
    for a, b in ((-0.765, 0.215), (0.560, 0.765)):
        x = np.linspace(a, b, 90)
        line = strike(dash_solid, np.column_stack([x, np.full(90, 1.1), 0.474 + bow(x) - 0.55 * _lift(x)]), [[0, -1, 0]])
        car.add("cab", "stitch", stitch(line, gradient(dash_solid, line)))
    for a, b in ((-0.765, -0.175), (0.175, 0.765)):
        x = np.linspace(a, b, 50)
        line = strike(dash_solid, np.column_stack([x, np.full(50, 0.7070), np.full(50, 0.05)]), [[0, 0, 1]])
        car.add("cab", "stitch", stitch(line, gradient(dash_solid, line)))
    for cx, cy in SIDE_VENTS:
        kit.vent(car, (cx, cy, 0.4625 + bow(cx)), to_driver(0.10), 0.120, 0.033, 2, 7, 0.030, ring="copper", r=0.0155, tab="satin", lean=0.15)
    for dx, r, dy in DIALS:
        at = np.array([SEAT + dx, DIAL_Y + dy, FAR_END - 0.0045])
        name = "rev" if dx == 0 else "trip" if dx > 0 else "tank"
        turn = to_driver(0.0)
        car.add("cab_text", name, kit.board(r * 2, r * 2, turn, at, r * 0.9995))
        lay = np.stack([turn[:, 0], turn[:, 2], -turn[:, 1]], 1)
        car.add("cab", "satin", lathe([(r + 0.0004, 0.0), (r + 0.0004, 0.0040), (r - 0.0016, 0.0052), (r - 0.0032, 0.0040), (r - 0.0036, 0.0006)], 64).moved(at, lay))
        # A bright ring on the mouth of the tube
        a = np.linspace(0, 2 * np.pi, 72, endpoint=False)
        y = np.sin(a) * (r + 0.0042)
        line = np.column_stack([SEAT + dx + np.cos(a) * (r + 0.0042), DIAL_Y + dy + y, 0.3918 + bow(SEAT) - 0.20 * y])
        car.add("cab", "satin", sweep(line, slab(0.0052, 0.0044, 0.0018, 3), (0, 0, -1), True, 60))
    passenger(car)
    middle(car)


def _face_of(x, y):
    """A place on the dash, seen from the seats, and a frame that stands on it: to the right, up and out."""
    at = strike(dash_solid, [[x, y, -0.20]], [[0, 0, 1]])[0]
    n = gradient(dash_solid, at[None])[0]
    n = np.array([0, n[1], n[2]]) / np.hypot(n[1], n[2])
    u = np.array([-1.0, 0, 0])
    return at, np.stack([u, np.cross(n, u), n], 1)


def passenger(car):
    """A bar to hold on to, and the catch of the glove box."""
    x = np.linspace(-0.270, -0.560, 30)
    k = np.linspace(0, 1, 30)
    base = strike(dash_solid, np.column_stack([x, np.full(30, 0.7765), np.full(30, -0.2)]), [[0, 0, 1]])
    line = base - np.array([0, 0, 1.0]) * (0.032 * step(np.minimum(k, 1 - k), -0.02, 0.12) - 0.003)[:, None]
    car.add("cab", "brushed", tube(line, 0.0078, 14))
    for i in (0, -1):
        car.add("cab", "satin", lathe([(0.0135, -0.004), (0.0135, 0.002), (0.0110, 0.0040), (0.0078, 0.0045)], 28).moved(base[i], stand((0, 0, -1))))
    at, turn = _face_of(-0.4225, 0.668)
    car.add("cab", "brushed", fix(block(at, (0.060, 0.013, 0.009), 0.003, 3)))


def middle(car):
    """A panel of bare metal: the screen, a row of levers, the button for the engine and three turning knobs."""
    at, turn = _face_of(0.0, 0.7720)
    kit.display(car, at + turn[:, 2] * 0.0065, turn, 0.206, 0.104, "screen", 0.006, 0.010, 0.012, "copper")
    for k in range(5):
        at, turn = _face_of((2 - k) * 0.0405, 0.6760)
        if k == 2:
            lay = np.stack([turn[:, 0], turn[:, 2], -turn[:, 1]], 1)
            car.add("cab", "copper", lathe([(0.0200, -0.003), (0.0200, 0.0040), (0.0184, 0.0062), (0.0164, 0.0050)], 44).moved(at, lay))
            car.add("cab", "gloss", lathe([(0.0166, 0.0), (0.0166, 0.0048), (0.0152, 0.0058), (1e-4, 0.0052)], 44).moved(at, lay))
            for path in SIGNS["power"]:
                car.add("cab_text", "label", kit.ribbon(np.array(path) * 0.0064, 0.0010, 0.0062).moved(at, turn))
        else:
            _toggle(car, at, turn, 1.15)
            for path in SIGNS[("car", "warn", "", "air", "seat")[k]]:
                car.add("cab_text", "ink_sign", kit.ribbon(np.array(path) * 0.0034, 0.0006, 0.0004).moved(at - turn[:, 1] * 0.0205, turn))
    for k, x in enumerate((0.064, 0.0, -0.064)):
        at, turn = _face_of(x, 0.6080)
        kit.knob(car, at, turn, 0.0205, 0.0185, 48, "gloss", "brushed", "gloss")


# ------------------------------------------------------------ steering wheel

WHEEL = Steering(HUB, np.radians(20), 0.180, flat=0.158)


def steering(car):
    WHEEL.rim(car, 0.0320, 0.0345, "wrap", "copper", lambda a: np.abs(a) < 0.050, thumbs=0.15, thread="stitch", double=0.0)

    def arms(p):
        x, y, z = p.T
        ax = soft_abs(x, 1e-3)
        r = np.hypot(x, y)
        tilt_ = np.abs(z + 0.022 - 0.17 * np.clip(r - 0.07, 0, 1)) - 0.0042
        wide = 0.0235 - 0.05 * np.clip(ax - 0.06, 0, 1)
        side = smax(np.abs(y + 0.002 - 0.10 * np.clip(ax - 0.05, 0, 1)) - wide, tilt_, 0.004)
        low = smax(smax(ax - 0.0235 + 0.04 * np.clip(-y - 0.06, 0, 1), tilt_, 0.004), y + 0.03, 0.01)
        d = smin(side, low, 0.020)
        # A slot in each arm
        slot = np.minimum(rrect(ax - 0.136, y - 0.0065, 0.0165, 0.0052, 0.005), rrect(x, y + 0.112, 0.0062, 0.0200, 0.006))
        d = smax(d, -slot, 0.002)
        d = smax(d, smax(r - WHEEL.r + 0.008, -y - 0.152, 0.02), 0.004)
        hold = smax(rrect(ax - 0.090, y - 0.0010 - 0.10 * (ax - 0.05), 0.0265, 0.0275, 0.012), np.abs(z + 0.021 - 0.17 * np.clip(r - 0.07, 0, 1)) - 0.0085, 0.005)
        d = smin(d, hold, 0.003)
        return smin(d, smax(r - 0.054, np.abs(z + 0.045) - 0.030, 0.012), 0.014)

    hold = lambda p: np.where(p[:, 2] > -0.034, rrect(np.abs(p[:, 0]) - 0.090, p[:, 1] - 0.0010 - 0.10 * (np.abs(p[:, 0]) - 0.05), 0.0285, 0.0295, 0.013), 1.0)
    hub = lambda p: np.hypot(p[:, 0], p[:, 1]) - 0.0585
    kit.spokes(car, WHEEL, arms, (-0.185, -0.170, -0.08), (0.185, 0.070, 0.025), [hold, hub], lambda m: np.where(hold(m) < 0, "gloss", np.where(hub(m) < 0, "hard", "brushed")))

    def pad(p):
        x, y, z = p.T
        a = np.arctan2(x, -y)
        r = np.hypot(x, y)
        edge = 0.0560 + 0.0040 * np.cos(3 * a)
        return smax(smax(r - edge, z - 0.008 + 1.9 * r**2, 0.012), -z - 0.03, 0.006)

    car.add("cab", "night", WHEEL.put(solid(pad, (-0.07, -0.07, -0.035), (0.07, 0.07, 0.025), 0.0040)))
    for material, s in sign(0.062, 0.0028):
        car.add("cab_text", material, WHEEL.put(s.moved((0, 0.0, 0.0052))))
    for e in (1, -1):
        x, y = 0.0905 * e, 0.0070
        z = -0.021 + 0.17 * (np.hypot(x, y) - 0.07) + 0.0085
        kit.knob(car, WHEEL.hub + WHEEL.turn @ np.array([x, y + 0.0045, z]), WHEEL.turn, 0.0105, 0.0100, 26, "gloss", "copper" if e > 0 else "brushed", None)
        for k, name in enumerate(("minus", "plus") if e > 0 else ("last", "next")):
            kit.key(car, "cab", WHEEL.hub + WHEEL.turn @ np.array([x + 0.0125 * (k * 2 - 1), y - 0.0165, z]), WHEEL.turn, 0.0225, 0.0120, 0.0026, "hard", 0.0016, SIGNS[name], 0.0032)
    kit.column(car, WHEEL, "hard", bright="copper", start=0.060, long=0.20, paddle="brushed", reach=0.150)


# ------------------------------------------------------------ seats

LEAN = np.radians(25)
BACK = Leaning.back((0, 0.322, -0.262), LEAN)
SIT = Leaning.flat((0, 0.352, -0.180), np.radians(13))
FLUTES = 6


def _flutes(middle):
    """Creases that run along the seat and come closer together where it gets narrow."""
    return tuple((lambda x, s, k=k: x - middle(s) * (2 * k / FLUTES - 1), 0.0080, 0.0230, True) for k in range(1, FLUTES))


_sit_mid = flow((-0.15, 0.124), (0.1, 0.140), (0.3, 0.152), (0.45, 0.158))
_rest_mid = flow((-0.1, 0.118), (0.1, 0.134), (0.3, 0.146), (0.48, 0.118), (0.62, 0.086))
cushion = Pad(
    SIT,
    flow((-0.15, 0.238), (0.1, 0.262), (0.45, 0.264)),
    (-0.150, lambda x: 0.415 - 0.60 * x**2),
    lambda x, s: flow((-0.2, 0.014), (0.0, 0.000), (0.2, 0.002), (0.45, 0.010))(s),
    lambda x, s: -0.130 + 0.10 * np.clip((s - 0.25) / 0.2, 0, 1) ** 2,
    middle=_sit_mid,
    end=0.345,
    rise=flow((-0.15, 0.040), (0.1, 0.060), (0.3, 0.046), (0.45, 0.010)),
    over=0.070,
    folds=_flutes(_sit_mid),
    skirt=-0.030,
    edge=(0.046, 0.065, 0.03),
    seam=(0.0080, 0.030),
)
rest = Pad(
    BACK,
    flow((-0.1, 0.215), (0.08, 0.248), (0.26, 0.268), (0.44, 0.246), (0.56, 0.185), (0.66, 0.142), (0.82, 0.118)),
    (-0.070, lambda x: 0.815 - 1.6 * np.abs(x) ** 2.4),
    lambda x, s: flow((-0.1, 0.034), (0.05, 0.048), (0.17, 0.064), (0.38, 0.046), (0.58, 0.034), (0.70, 0.044), (0.82, 0.036))(s),
    lambda x, s: flow((-0.1, -0.058), (0.3, -0.064), (0.55, -0.044), (0.82, -0.030))(s) + 0.30 * np.clip(np.abs(x) - 0.10, 0, 1) ** 1.5,
    middle=_rest_mid,
    end=0.575,
    rise=flow((-0.1, 0.022), (0.08, 0.058), (0.26, 0.072), (0.42, 0.050), (0.56, 0.008), (0.7, 0.0)),
    over=0.070,
    folds=_flutes(_rest_mid),
    skirt=-0.012,
    edge=(0.046, 0.055, 0.026),
    seam=(0.0080, 0.030),
)
HIDE = {"middle": "cognac", "side": "night", "rear": "night"}


def front_seat():
    """One front seat around x = 0, as the one on the left: its outside is at +x."""
    car = Car()
    put(car, "s", cushion.sheets(0.0062), None, HIDE)
    put(car, "s", rest.sheets(0.0062), None, HIDE)
    for e in (1, -1):
        for pad, span in ((cushion, (-0.09, 0.325)), (rest, (0.00, 0.555))):
            p, n = pad.seam_line(np.linspace(*span, 60), e, 0.0100)
            car.add("s", "stitch", stitch(p, n))
    # A slot for a racing belt, framed in metal, and the sign of the maker in the head rest
    for e in (1, -1):
        x0 = 0.048 * e
        o = rounded([(-0.030, -0.0085), (0.030, -0.0085), (0.030, 0.0085), (-0.030, 0.0085)], 0.008, 6)
        p, n = rest.on(o[:, 0] + x0, 0.622 + o[:, 1] + 0.10 * np.abs(o[:, 0] + x0))
        car.add("s", "copper", tube(p + n * 0.0006, 0.0022, 7, True, up=n.mean(0)))
        p, n = rest.on(np.linspace(-0.026, 0.026, 8) + x0, 0.622 + 0.10 * np.abs(np.linspace(-0.026, 0.026, 8) + x0))
        car.add("s", "deep", sweep(p + n * 0.0004, slab(0.0135, 0.0010, 0.0004, 1), n, angle=50))
    # Its back is a shell with a pocket of hide and the sign
    behind = lambda x, s: strike(rest.solid, BACK.point(x, s, np.full(len(x), -0.3)), [BACK.out])
    x = np.linspace(-0.165, 0.165, 13)
    rows = [behind(x, np.full(13, s)) - BACK.out * (0.0040 + 0.014 * (s - 0.05) / 0.30 * (1 - (x / 0.170) ** 4))[:, None] for s in np.linspace(0.05, 0.35, 8)]
    s = strip(np.array(rows), angle=70)
    car.add("s", "cognac", s, s.turned())
    car.add("s", "night", tube(rows[-1], 0.0048, 8))
    car.add("s", "stitch", stitch(rows[-1] * 0.955 + rows[-2] * 0.045 + [0, -0.008, 0], -BACK.out))
    at = behind(np.zeros(1), np.full(1, 0.640))[0]
    n = -gradient(rest.solid, at[None])[0]
    n = n * np.sign(n @ -BACK.out)
    u = np.cross([0, 1.0, 0], n) / np.linalg.norm(np.cross([0, 1.0, 0], n))
    for material, s in sign(0.070, 0.0030):
        car.add("s", material, s.moved(at - n * 0.0004, np.stack([u, np.cross(n, u), n], 1)))
    side = rounded([(-0.290, FLOOR + 0.035), (0.215, FLOOR + 0.040), (0.255, 0.290), (0.10, 0.300), (-0.10, 0.285), (-0.220, 0.330), (-0.300, 0.345), (-0.320, 0.250)], [0.02, 0.03, 0.03, 0.1, 0.06, 0.03, 0.03, 0.03], 7)
    car.add("s", "night", fix(plate(side, 0.022, 0.009, 3, lambda p: np.column_stack([0.236 + p[:, 2], p[:, 1], p[:, 0]]))))
    car.add("s", "night", fix(plate(side, 0.018, 0.008, 3, lambda p: np.column_stack([-0.236 - p[:, 2], p[:, 1], p[:, 0]]))))
    for z in (-0.02, 0.03):
        car.add("s", "brushed", lathe([(0.0135, 0.0), (0.0135, 0.008), (0.0115, 0.0105), (1e-4, 0.0108)], 30).moved((0.2570, 0.262, z), stand((1, 0, 0))))
    for x in (-0.18, 0.18):
        car.add("s", "steel_dark", block((x, FLOOR + 0.020, -0.02), (0.045, 0.020, 0.58), 0.004))
        car.add("s", "hard", block((x, FLOOR + 0.070, -0.02), (0.03, 0.10, 0.40), 0.006))
    return car


REAR_X = 0.335
REAR = Leaning.back((0, 0.385, -0.945), np.radians(23))
REAR_SIT = Leaning.flat((0, 0.398, -0.865), np.radians(13))


def _small_seat():
    move = lambda f: Leaning(f.at + [REAR_X, 0, 0], f.up, f.out)
    mid = flow((-0.1, 0.112), (0.3, 0.118), (0.5, 0.100))
    sit = Pad(move(REAR_SIT), flow((-0.2, 0.186), (0.45, 0.192)), (-0.12, 0.335), lambda x, s: flow((-0.2, 0.018), (0.05, 0.000), (0.2, 0.008), (0.4, 0.018))(s), lambda x, s: 0 * s - 0.140, middle=mid, end=0.285, rise=flow((-0.1, 0.034), (0.15, 0.034), (0.35, 0.006)), over=0.055, folds=_flutes(mid)[::1], edge=(0.040, 0.070, 0.02), seam=(0.0075, 0.028))
    back = Pad(move(REAR), flow((0.0, 0.186), (0.30, 0.190), (0.50, 0.150), (0.60, 0.128)), (-0.07, 0.560), lambda x, s: flow((-0.1, 0.056), (0.12, 0.070), (0.35, 0.056), (0.6, 0.048))(s), lambda x, s: 0 * s - 0.040, middle=mid, end=0.400, rise=flow((-0.1, 0.030), (0.2, 0.040), (0.42, 0.008), (0.6, 0.0)), over=0.055, folds=_flutes(mid), edge=(0.040, 0.050, 0.02), seam=(0.0075, 0.028))
    return sit, back


def seats(car):
    one = front_seat()
    for (_, m), sheets in one.parts.items():
        car.add("trim", m, *[s.moved((SEAT, 0, 0)) for s in sheets])
    sit, back = _small_seat()
    put(car, "trim", sit.sheets(), None, HIDE)
    put(car, "trim", back.sheets(), None, HIDE)
    for pad, span in ((sit, (-0.03, 0.27)), (back, (0.03, 0.385))):
        for e in (1, -1):
            p, n = pad.seam_line(np.linspace(*span, 40), e, 0.0095)
            car.add("trim", "stitch", stitch(p, n))
    # Night between and beside them
    car.add("trim", "night", block((0.300, 0.290, -0.755), (0.600, 0.130, 0.500), 0.03, 3))
    rows = []
    for s in np.linspace(-0.02, 0.500, 8):
        x = np.linspace(0, 0.64, 14)
        rows.append(REAR.point(x, np.full(14, s), np.full(14, -0.020)))
    car.add("trim", "night", turned_to(strip(np.array(rows), angle=70), REAR.out))
    top = np.array([[REAR.point(x, 0.500 + 0.03 * k, -0.020 - 0.065 * k) for x in np.linspace(0, 0.66, 10)] for k in np.linspace(0, 1, 4)])
    car.add("trim", "night", turned_to(strip(top, angle=70), (0, 1, 0.4)))


def belts(car):
    kit.front_belt(car, (0.722, 1.045, -0.560), (0.735, 0.262, -0.500))
    kit.buckle(car, "trim", (0.118, 0.430, -0.215), (0.05, 1, 0.12))
    kit.buckle(car, "trim", (0.112, 0.450, -0.890), (0.0, 1, 0.50), 0.05)
    a, b = REAR.point(0.540, 0.480, 0.040), REAR.point(0.520, 0.10, 0.118)
    kit.strap(car, "trim", [REAR.point(0.550, 0.520, -0.02), a, (a + b) / 2 + REAR.out * 0.012, b, REAR.point(0.560, -0.02, 0.095)], REAR.out)


# ------------------------------------------------------------ the spine between the seats

console_top = flow((-1.05, 0.545), (-0.66, 0.548), (-0.560, 0.552, 0.05), (-0.200, 0.560, 0.05), (-0.150, 0.556, 0.03), (-0.125, 0.520, 0.03), (0.00, 0.506), (0.08, 0.514), (0.16, 0.534), (0.25, 0.56))


def console_solid(p):
    x, y, z = p.T
    half = 0.108 + 0.010 * step(z, -0.1, 0.2) - 0.020 * step(-z, 0.55, 0.95) + 0.06 * np.clip(0.40 - y, 0, 0.25)
    d = smax(soft_abs(x, 1e-3) - half, y - console_top(z) + 0.8 * x**2, 0.026)
    d = smax(smax(d, -1.02 - z, 0.03), z - 0.40, 0.01)
    d = smax(d, -smax(np.hypot(x - 0.038, z + 0.070) - 0.0375, 0.440 - y, 0.005), 0.003)
    return d + dent(_lid2(p), 0.0045, 0.0036)


_lid2 = lambda p: np.where(p[:, 1] > 0.520, np.abs(p[:, 2] + 0.345) - 0.175, 1.0)


def console(car, h=0.0064):
    low = lambda p: FLOOR + 0.008 - p[:, 1]
    lid = lambda p: np.where(p[:, 1] > 0.518, np.abs(p[:, 2] + 0.345) - 0.175, 1.0)
    metal = lambda p: np.where((p[:, 1] > console_top(p[:, 2]) - 0.030 - 0.8 * p[:, 0] ** 2) & (p[:, 2] > -0.140), np.maximum(np.abs(p[:, 0]) - 0.096 - 0.010 * step(p[:, 2], -0.1, 0.2), -0.1335 - p[:, 2]), 1.0)
    hole = lambda p: np.maximum(np.hypot(p[:, 0] - 0.038, p[:, 2] + 0.070) - 0.0380, p[:, 1] - 0.5060)

    def label(m):
        out = np.full(len(m), "night", dtype="U8")
        out[lid(m) < 0] = "cognac"
        out[metal(m) < 0] = "brushed"
        out[hole(m) < 0] = "deep"
        out[low(m) > 0] = ""
        return out

    put(car, "cab", zones(console_solid, (-0.15, 0.17, -1.05), (0.15, 0.66, 0.41), h, [low, lid, metal, hole], label, 0.8))
    down = lambda x, z: strike(console_solid, np.column_stack(np.broadcast_arrays(np.atleast_1d(x), 0.9, np.atleast_1d(z))).astype(float), [[0, -1, 0]])
    a = np.linspace(0, 2 * np.pi, 44, endpoint=False)
    car.add("cab", "copper", tube(down(0.038 + np.cos(a) * 0.0392, -0.070 + np.sin(a) * 0.0392) + [0, 0.0005, 0], 0.0018, 7, True))
    for z0 in (-0.184, -0.506):
        x = np.linspace(-0.088, 0.088, 26)
        p = down(x, np.full(26, z0))
        car.add("cab", "stitch", stitch(p, gradient(console_solid, p)))
    # The lever for the gears is turned from one piece of metal, with a cap of hide
    z0 = 0.052
    at = down(-0.040, z0)[0]
    n = gradient(console_solid, at[None])[0]
    lay = stand(n)
    face_ = np.stack([[-1.0, 0, 0], np.cross(n, [-1.0, 0, 0]), n], 1)
    o = rounded([(-0.021, -0.048), (0.021, -0.048), (0.021, 0.048), (-0.021, 0.048)], 0.020, 9)
    car.add("cab", "gloss", fix(plate(o, 0.0030, 0.001).moved(at, face_)))
    car.add("cab", "copper", tube(np.column_stack([o, np.full(len(o), 0.0022)]) @ face_.T + at, 0.0016, 7, True, up=n))
    car.add("cab", "brushed", lathe([(0.0062, 0.000), (0.0062, 0.030), (0.0080, 0.038), (0.0150, 0.046), (0.0165, 0.052), (0.0165, 0.058)], 36).moved(at, lay))
    car.add("cab", "cognac", lathe([(0.0168, 0.0575), (0.0172, 0.064), (0.0150, 0.0725), (0.0095, 0.0770), (1e-4, 0.0782)], 36, 60).moved(at, lay))
    for k, name in enumerate(("park", "up", "down")):
        p = down(0.040, 0.020 + 0.036 * k)[0]
        m = gradient(console_solid, p[None])[0]
        t = np.stack([[-1.0, 0, 0], np.cross(m, [-1.0, 0, 0]), m], 1)
        kit.key(car, "cab", p + m * 0.0004, t, 0.0400, 0.0300, 0.0036, "gloss", 0.0020, SIGNS[name], 0.0050)
    # Small vents for the seats at the back, on top of the spine
    for e in (1, -1):
        p = down(0.040 * e, -0.620)[0]
        m = gradient(console_solid, p[None])[0]
        t = np.stack([[-1.0, 0, 0], np.cross(m, [-1.0, 0, 0]), m], 1)
        car.add("cab", "deep", fix(plate(rounded([(-0.026, -0.018), (0.026, -0.018), (0.026, 0.018), (-0.026, 0.018)], 0.016, 7), 0.0016, 0.0005).moved(p, t)))
        kit.vent(car, p + m * 0.0030, t, 0.050, 0.034, 3, 0, ring="copper", tab=None, r=0.0155, blade="brushed", lean=0.5)


def pedals(car):
    kit.pedals(car, True, (0, -0.085, -0.275))


STEPS = (roof, dash, seats, doors, console, floor, steering, belts, pedals)
