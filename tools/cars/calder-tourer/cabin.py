"""The inside of the Calder Tourer: wool and dark hide, a shelf of ash wood right across, and a long, light load bay."""

from __future__ import annotations

import numpy as np

import body
import shell
from badge import sign
from carkit import cabin as kit
from carkit.cabin import SIGNS, Arm, Leaning, Pad, Steering, dent, fix, pocket, put, solid, split, stitch, to_driver, zones
from carkit.field import rounded, spline_outline
from carkit.fit import within
from carkit.form import flow, gradient, rbox, rrect, smax, smin, soft_abs, step
from carkit.mesh import Car, block, lathe, plate, strip, sweep, tube
from carkit.panels import evenly, rings, strike, turned_to
from carkit.parts import slab, stand

EYE = np.array([0.38, 1.185, -0.14])
SEAT = 0.38
TOP = lambda z: shell.belt(z) - 0.010

# ------------------------------------------------------------ roof


under = lambda ax, y, z: body.upper(ax, y, z, lip=False)


def _roof(x, z):
    """The headlining over a place."""
    f = lambda p: -(under(soft_abs(p[:, 0], 1e-4), p[:, 1], p[:, 2]) + 0.036)
    return strike(f, [[x, 1.15, z]], [[0, 1, 0]], 0.45)[0]


def roof(car):
    found = shell.panels(0.012)
    win = lambda p: np.maximum(np.maximum(shell.CUTS["windows"](p) - 0.004, -shell.pillar(p) - 0.004), -shell.pillar_c(p) - 0.004)
    line = lambda p: np.where(p[:, 2] > -1.98, p[:, 1] - np.maximum(shell.rail_y(p[:, 2]) - 0.066, 1.30), -1.0)
    sky = lambda p: np.where(p[:, 1] > 1.25, within(p[:, [0, 2]], shell.SKY) - 0.012, 1.0)
    # The rear window is a hole in the back only, not in the roof before it
    rear = lambda p: np.maximum(shell.CUTS["backlight"](p) + 0.001, p[:, 2] + 2.020 + 0.30 * (1.40 - p[:, 1]) - 0.15 * p[:, 0] ** 2 - 0.5 * p[:, 0] ** 6)
    kit.lining(car, under, [win, lambda p: shell.windscreen(p) - 0.006, rear], lambda z: TOP(z) - 0.006, line, high=(0.86, 1.50, 1.02), low=(-0.012, 0.92, -2.34), opening=sky)
    for name in ("glass_f", "glass_b", "glass_c"):
        kit.reveal(car, body.skin, found[name], "seal_in")
    kit.reveal(car, body.skin, found["windscreen"], "hard")
    # Inside, the rear window lies under the end of the roof
    plain = lambda p: under(soft_abs(p[:, 0], 1e-4), p[:, 1], p[:, 2])
    for ring, _ in rings(found["backlight"], 0.25):
        kit.reveal(car, plain, strike(plain, ring * [1, 1, 0] + [0, 0, -2.6], [[0, 0, 1]]), "pale")
    o = shell.SKY
    ring = shell.on.top(o[:, 0], o[:, 1])
    kit.reveal(car, body.skin, ring, "head", ((-0.010, 0.004), (-0.022, 0.006), (-0.034, 0.007), (-0.046, 0.016)), 0.03)
    # The blind of the glass roof, rolled up at its back
    a = np.linspace(0, 0.44, 10)
    car.add("trim", "pale", sweep(np.array([_roof(x, -1.155) - [0, 0.004, 0] for x in a]), slab(0.050, 0.020, 0.006, 4), (0, 1, 0), angle=60, capped=False))
    kit.visor(car, _roof, 0.150, 0.560, 0.165, 0.335)
    for z, group in ((0.02, "off"), (-0.80, "trim")):
        kit.grab_handle(car, _roof, z, lambda t: shell.rail_x(t) - 0.088, group=group)
    # Reading lamps in front, and one over each place at the back
    mid, turn = kit.roof_frame(_roof, 0.0, 0.185, 0.300)
    o = rounded([(-0.100, -0.060), (0.100, -0.060), (0.082, 0.060), (-0.082, 0.060)], 0.024, 8)
    car.add("cab", "pale", fix(plate(o, 0.018, 0.007, 3).moved(mid - turn[:, 2] * 0.004, turn)))
    for e in (1, -1):
        car.add("cab", "lamp_milk", fix(plate(rounded([(-0.022, -0.022), (0.022, -0.022), (0.022, 0.022), (-0.022, 0.022)], 0.0215, 9), 0.0165, 0.002, 2).moved(mid + turn[:, 0] * 0.052 * e - turn[:, 1] * 0.014, turn)))
        for k in (0.020, 0.058):
            car.add("cab", "hard", fix(block((0, 0, 0), (0.030, 0.013, 0.006), 0.0025, 3).moved(mid + turn[:, 0] * k * e + turn[:, 1] * 0.034 + turn[:, 2] * 0.0145, turn)))
    for z in (-0.98,):
        at, turn = kit.roof_frame(_roof, 0.545, z - 0.03, z + 0.03)
        car.add("trim", "pale", fix(plate(rounded([(-0.030, -0.042), (0.030, -0.042), (0.030, 0.042), (-0.030, 0.042)], 0.016, 7), 0.008, 0.003).moved(at, turn)))
        car.add("trim", "lamp_milk", fix(plate(rounded([(-0.018, -0.020), (0.018, -0.020), (0.018, 0.020), (-0.018, 0.020)], 0.010, 6), 0.0105, 0.0015).moved(at + turn[:, 1] * 0.010, turn)))
    top = strike(body.skin, [[0, 1.42, 1.0]], [[0, -0.18, -1]])[0]
    kit.inner_mirror(car, (0.0, 1.300, 0.290), EYE, (0.118, 0.034, 5, 4), top + [0, -0.034, -0.030])
    car.add("cab", "hard", fix(block(top + [0, -0.030, -0.034], (0.080, 0.028, 0.060), 0.012, 3)))


# ------------------------------------------------------------ doors and side walls

_FACE = [
    (0.24, flow((1.1, 0.735), (0.6, 0.742), (-0.1, 0.746), (-0.9, 0.742), (-1.10, 0.66), (-1.30, 0.545), (-1.5, 0.530), (-2.3, 0.560)), None),
    (0.60, flow((1.1, 0.752), (0.6, 0.768), (-0.1, 0.774), (-0.9, 0.768), (-1.10, 0.68), (-1.30, 0.550), (-1.5, 0.535), (-2.3, 0.580)), 0.20),
    (0.775, flow((1.1, 0.758), (0.6, 0.776), (-0.1, 0.782), (-0.9, 0.776), (-1.10, 0.72), (-1.30, 0.610), (-1.5, 0.590), (-2.3, 0.610)), 0.10),
    (0.872, flow((1.1, 0.748), (0.6, 0.762), (-0.1, 0.767), (-0.9, 0.762), (-1.10, 0.750), (-1.30, 0.725), (-1.5, 0.710), (-2.3, 0.640)), 0.050),
    (0.95, flow((1.1, 0.760), (0.6, 0.775), (-0.1, 0.780), (-0.9, 0.775), (-1.10, 0.768), (-1.30, 0.752), (-1.5, 0.740), (-2.3, 0.660)), 0.05),
    (1.05, flow((1.1, 0.790), (0.6, 0.800), (-0.1, 0.800), (-0.9, 0.795), (-1.10, 0.790), (-1.30, 0.775), (-1.5, 0.760), (-2.3, 0.670)), None),
]


def face(y, z):
    from carkit.form import across

    return across(y, z, _FACE)


ARM_F = Arm(flow((-0.15, 0.668), (0.05, 0.670), (0.25, 0.690), (0.45, 0.735), (0.6, 0.76)), lambda z: 0.070 * step(z, -0.075, 0.0) * (1 - step(z, 0.34, 0.58)), flow((-0.1, 0.026), (0.3, 0.025), (0.6, 0.015)))
ARM_B = Arm(flow((-0.9, 0.672), (-0.6, 0.674), (-0.35, 0.700), (-0.15, 0.735)), lambda z: 0.064 * step(z, -0.86, -0.78) * (1 - step(z, -0.38, -0.20)), flow((-0.9, 0.025), (-0.2, 0.018)))
SPEAKERS = ((0.515, 0.735, 0.080), (0.520, -0.265, 0.066))


def walls(p):
    """Below zero further out than the inside of the doors."""
    ax, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    x = face(y, z)
    d = smax(x - ax, y - TOP(z), 0.030) * 0.93
    a, b = ARM_F.solid(ax, y, z, x), ARM_B.solid(ax, y, z, x)
    for (cy, cz), which in (((0.694, 0.150), 0), ((0.698, -0.600), 1)):
        # A cup to pull the door shut
        cup = rbox(ax - x + 0.032, y - cy - 0.012, z - cz, 0.0135, 0.036, 0.070, 0.012)
        if which:
            b = smax(b, -cup, 0.005)
        else:
            a = smax(a, -cup, 0.005)
    d = smin(smin(d, a, 0.022), b, 0.022)
    d = smin(d, pocket(ax, y, z, x, -0.07, 0.66, 0.238, flow((-0.1, 0.420), (0.3, 0.405), (0.7, 0.430))), 0.006)
    d = smin(d, pocket(ax, y, z, x, -0.80, -0.35, 0.238, flow((-0.8, 0.425), (-0.3, 0.405))), 0.006)
    # Shallow lines between the pieces
    s = np.minimum(np.abs(_door(p, "f")), np.abs(_door(p, "b")))
    d = d + dent(s, 0.006, 0.0035) + dent(_strip(p)[0], 0.0022, 0.004) + dent(_strip(p)[1], 0.0022, 0.004)
    return d


def _door(p, which):
    return shell.CUTS["door_" + which](p) + 0.024


def _strip(p):
    """The two edges of the band of ash."""
    z = p[:, 2]
    top = flow((-1.1, 0.882), (0.0, 0.872), (0.6, 0.868))(z)
    low = flow((-1.1, 0.866), (-0.6, 0.846), (0.0, 0.838), (0.6, 0.808))(z)
    return p[:, 1] - top, p[:, 1] - low


def doors(car, h=0.0068):
    g = 0.0016
    fd, bd = (lambda p: _door(p, "f")), (lambda p: _door(p, "b"))
    floor = lambda p: 0.262 - p[:, 1]
    out = lambda p: np.maximum(p[:, 0] - 0.845, body.skin(p) + 0.012)
    top, low = (lambda p: _strip(p)[0]), (lambda p: _strip(p)[1])
    off = lambda p: 0.007 - face(p[:, 1], p[:, 2]) + p[:, 0]
    arm = lambda p: smax(np.minimum(*[np.maximum(np.abs(p[:, 1] - a.y(p[:, 2])) - a.thick(p[:, 2]) - 0.030, 0.006 - a.reach(p[:, 2])) for a in (ARM_F, ARM_B)]), off(p), 0.004)
    cloth = lambda p: flow((-1.0, 0.560), (-0.15, 0.575), (0.2, 0.575), (0.7, 0.640))(p[:, 2]) - p[:, 1]
    spk = lambda p: np.min([np.hypot(p[:, 1] - y, p[:, 2] - z) - r for y, z, r in SPEAKERS], 0)
    bay = lambda p: p[:, 2] + 1.13

    def label(m):
        a, b = fd(m), bd(m)
        door = (a < 0) | (b < 0)
        name = np.full(len(m), "hard", dtype="U8")
        name[(cloth(m) < 0) & door] = "wool"
        name[(top(m) < 0) & (low(m) > 0) & door] = "ash"
        name[(top(m) > 0) & (bay(m) > 0)] = "hide"
        name[(arm(m) < 0) & door] = "hide"
        name[(spk(m) < 0) & door] = "speaker"
        name[(np.abs(a) < g) | (np.abs(b) < g)] = "gap"
        name[(floor(m) > 0) | (out(m) > 0) | (m[:, 2] < -2.29) | (m[:, 2] > 1.02)] = ""
        return name

    cuts = [floor, out, *split(fd, -g, g), *split(bd, -g, g), top, low, arm, cloth, spk, bay]
    put(car, "trim", zones(walls, (0.44, 0.25, -2.30), (0.86, 1.07, 1.03), h, cuts, label, 0.7))
    on = lambda z, y: strike(walls, np.column_stack([np.full(len(z), 0.40), y, z]), [[1, 0, 0]])
    # A bright line under the ash, and stitches along the pad
    for z0, z1 in ((0.60, -0.070), (-0.165, -1.000)):
        z = np.linspace(z0, z1, 40)
        low_y = flow((-1.1, 0.866), (-0.6, 0.846), (0.0, 0.838), (0.6, 0.808))(z)
        line = on(z, low_y)
        car.add("trim", "satin", sweep(line, slab(0.0042, 0.0034, 0.0011, 2), gradient(walls, line), angle=50))
        line = on(z, flow((-1.1, 0.882), (0.0, 0.872), (0.6, 0.868))(z) + 0.0085)
        car.add("trim", "stitch", stitch(line, gradient(walls, line)))
    for y, z, r in SPEAKERS:
        a = np.linspace(0, 2 * np.pi, 56, endpoint=False)
        line = on(z + np.cos(a) * r, y + np.sin(a) * r)
        car.add("trim", "satin", tube(line, 0.0015, 6, True, up=(1, 0, 0)))
    # Handles
    for z, y in ((0.470, 0.795), (-0.290, 0.802)):
        at = on(np.array([z]), np.array([y]))[0]
        n = gradient(walls, at[None])[0]
        kit.lever(car, at - n * 0.001, np.stack([np.cross([0, 1.0, 0], n), np.cross(n, np.cross([0, 1.0, 0], n)), n], 1), 0.105, high=0.019)
    # Window keys on the arm rests
    def switch(group, z, dx=0.0, arm_=ARM_F):
        x = float(face(arm_.y(z), z)) - 0.036 + dx
        at = strike(walls, [[x, 0.82, z]], [[0, -1, 0]])[0]
        n = gradient(walls, at[None])[0]
        u = np.array([0, 0, 1.0]) - n * n[2]
        u /= np.linalg.norm(u)
        turn = np.stack([np.cross(u, n), u, n], 1)
        car.add(group, "gloss", fix(plate(rounded([(-0.014, -0.0165), (0.014, -0.0165), (0.014, 0.0165), (-0.014, 0.0165)], 0.003, 4), 0.0022, 0.0006).moved(at, turn)))
        line = at + n * np.array([[0.003], [0.0052], [0.0042], [0.0066]]) + u * np.array([[-0.011], [-0.002], [0.005], [0.012]])
        car.add(group, "hard", sweep(line, slab(0.020, 0.0050, 0.0012, 2), n, angle=50))

    for z in (0.300, 0.262):
        switch("cab", z, -0.016)
        switch("cab", z, 0.016)
    switch("off", 0.285)
    switch("trim", -0.430, 0.0, ARM_B)
    for z0, z1 in ((0.86, -0.06), (-0.17, -0.90)):
        kit.sill(car, 0.775, z0, z1)


# ------------------------------------------------------------ floor and load bay


def floor(car):
    kit.carpet(car, 0.775, -1.10, 0.72, 1.12, top=0.90, hump=(0.035, 0.16))
    kit.mat(car, 0.165, 0.615, -0.02, 0.740)
    kit.mat(car, 0.150, 0.620, -0.66, -0.29)
    # The load bay: a flat floor, a step of metal at its end, rails, nets and hooks
    flat = np.array([[(x, 0.588, z) for x in np.linspace(0, 0.60, 10)] for z in np.linspace(-2.300, -1.14, 16)])
    car.add("trim", "carpet", turned_to(strip(flat), (0, 1, 0)))
    tail = np.array([[(x, y, -2.275 + 0.020 * np.clip((y - 0.62) / 0.3, 0, 1) + 0.055 * x**2 + 0.5 * x**8) for x in np.linspace(0, 0.68, 14)] for y in np.linspace(0.585, 1.075, 8)])
    car.add("trim", "hard", turned_to(strip(tail, angle=60), (0, 0, 1)))
    x = np.linspace(0, 0.56, 16)
    line = np.column_stack([x, np.full(16, 0.5925), -2.262 + 0.055 * x**2])
    car.add("trim", "satin", sweep(line, slab(0.050, 0.006, 0.002, 3), (0, 1, 0), angle=50, capped=False))
    for k in range(5):
        car.add("trim", "rubber", sweep(line + [0, 0.0032, 0.016 - 0.008 * k], slab(0.0030, 0.0016, 0.0005, 2), (0, 1, 0), angle=50, capped=False))
    for x0 in (0.385,):
        line = np.array([[x0, 0.5895, z] for z in np.linspace(-2.20, -1.25, 12)])
        car.add("trim", "satin", sweep(line, slab(0.030, 0.004, 0.0012, 2), (0, 1, 0), angle=50))
        car.add("trim", "deep", sweep(line + [0, 0.0022, 0], slab(0.0075, 0.0008, 0.0002, 1), (0, 1, 0), angle=50))
    for z in (-2.12, -1.36):
        loop = np.array([[0.385 + 0.017 * np.cos(a), 0.595 + 0.017 * np.sin(a), z] for a in np.linspace(0, np.pi, 12)])
        car.add("trim", "chrome", tube(loop, 0.0032, 8, up=(0, 0, 1)))
        car.add("trim", "satin", block((0.385, 0.5945, z), (0.026, 0.008, 0.030), 0.002))
    # Seams in the floor: the lid over the spare wheel
    o = rounded([(-0.355, -2.215), (0.355, -2.215), (0.355, -1.245), (-0.355, -1.245)], 0.03, 6)
    ring = np.column_stack([o[:, 0], np.full(len(o), 0.5888), o[:, 1]])
    car.add("cab", "gap", sweep(evenly(ring, 0.03, True), slab(0.0030, 0.0008, 0.0002, 1), (0, 1, 0), True, 40))
    car.add("cab", "satin", fix(plate(rounded([(-0.035, -0.012), (0.035, -0.012), (0.035, 0.012), (-0.035, 0.012)], 0.004, 4), 0.003, 0.001).moved((0, 0.5885, -2.170), np.stack([[1, 0, 0], [0, 0, -1], [0, 1, 0]], 1).astype(float))))
    # A net against each wall, over a cubby behind the wheel
    on = lambda y, z: strike(walls, [[0.30, y, z]], [[1, 0, 0]])[0]
    z = np.linspace(-1.68, -2.16, 13)
    y = np.linspace(0.625, 0.775, 6)
    bulge = lambda k, j: 0.030 * np.sin(np.pi * k / 12) ** 0.6 * (0.55 + 0.45 * j / 5)
    grid = np.array([[on(b, a) - [bulge(k, j) + 0.004, 0, 0] for k, a in enumerate(z)] for j, b in enumerate(y)])
    for j in range(6):
        for k in range(12):
            a, b, c, d = grid[j, k], grid[j, k + 1], grid[min(j + 1, 5), k], grid[min(j + 1, 5), k + 1]
            if j < 5:
                car.add("trim", "belt", tube([a, (a + d) / 2, d], 0.0012, 5, up=(1, 0, 0)), tube([b, (b + c) / 2, c], 0.0012, 5, up=(1, 0, 0)))
    car.add("trim", "belt", tube(grid[5], 0.0050, 8, up=(1, 0, 0)), tube(grid[0], 0.0036, 8, up=(1, 0, 0)))
    for z0 in (-1.56, -2.20):
        at = on(0.905, z0)
        car.add("trim", "hard", block(at - [0.012, 0, 0], (0.030, 0.036, 0.020), 0.005, 3))
        car.add("trim", "hard", block(at - [0.026, 0.006, 0], (0.008, 0.040, 0.016), 0.003, 3))
    at = on(0.84, -1.95)
    car.add("trim", "lamp_milk", block(at - [0.001, 0, 0], (0.008, 0.026, 0.070), 0.003))
    # The cover is rolled up behind the seats
    x = np.linspace(0, 0.655, 8)
    line = np.column_stack([x, np.full(8, 0.985), np.full(8, -1.345)])
    a = np.linspace(0, 2 * np.pi, 25)[:-1]
    car.add("trim", "hard", sweep(line, np.column_stack([np.cos(a) * 0.030, np.sin(a) * 0.026]), (0, 1, 0), angle=60))
    car.add("trim", "belt", sweep(line + [0, 0.006, -0.032], slab(0.005, 0.030, 0.002, 3), (0, 1, 0), angle=60))


# ------------------------------------------------------------ dashboard

HUB = np.array([0.38, 0.862, 0.392])
bow = lambda x: 0.036 * (x / 0.75) ** 2
PROFILE = rounded(
    [(1.14, 0.915), (1.00, 0.938), (0.82, 0.955), (0.68, 0.954), (0.606, 0.945), (0.594, 0.924), (0.606, 0.905), (0.655, 0.901), (0.658, 0.872), (0.630, 0.868), (0.618, 0.803), (0.560, 0.798), (0.545, 0.786), (0.552, 0.762), (0.585, 0.680), (0.640, 0.590), (0.78, 0.535), (1.14, 0.50)],
    [0, 0.1, 0.2, 0.15, 0.022, 0.014, 0.010, 0.004, 0.004, 0.003, 0.010, 0.012, 0.010, 0.02, 0.10, 0.08, 0.10, 0],
    7,
)
POD = np.array([SEAT, 0.880])
GLOVE = rounded([(-0.165, 0.585), (-0.690, 0.585), (-0.690, 0.748), (-0.165, 0.748)], 0.024, 8)
STACK = flow((0.44, 0.330), (0.50, 0.395), (0.58, 0.470), (0.68, 0.522), (0.80, 0.548))
stack_half = flow((0.40, 0.150), (0.55, 0.136), (0.70, 0.150), (0.80, 0.165))


def _pod(p, grow=0.0):
    return rrect(p[:, 0] - POD[0], p[:, 1] - POD[1], 0.170 + grow, 0.073 + grow, 0.038 + grow)


def dash_solid(p):
    x, y, z = p[:, 0], p[:, 1], p[:, 2] - bow(p[:, 0])
    d = within(np.column_stack([z, y]), PROFILE)
    stack = smax(smax(soft_abs(x, 1e-3) - stack_half(y), STACK(y) - z, 0.024), y - 0.790, 0.010)
    d = smin(d, smax(stack, z - 0.9, 0.01), 0.014)
    # The pod of the dials: a soft square tube, cut off on a slope
    front = 0.572 - 0.16 * (y - POD[1]) + 0.25 * (x - POD[0]) ** 2
    shell_ = smax(smax(_pod(p), front - z, 0.011), z - 0.80, 0.05)
    d = smin(d, shell_, 0.016)
    d = smax(d, -smax(_pod(p, -0.0105), z - 0.652, 0.004), 0.004)
    # Lines: the lid of the glove box and the seam of the top
    d = d + dent(_lid(p), 0.0045, 0.0032) + dent(_brow(p), 0.0030, 0.006)
    return d


def _lid(p):
    return np.where((p[:, 2] < 0.75) & (p[:, 0] < -0.1), within(p[:, :2], GLOVE), 1.0)


def _brow(p):
    z = p[:, 2] - bow(p[:, 0])
    return np.where((p[:, 1] > 0.925) & (_pod(p) > 0.010), z - 0.640, 1.0)


def dash(car, h=0.0068):
    zz = lambda p: p[:, 2] - bow(p[:, 0])
    clear = lambda p: np.maximum(-_pod(p, 0.004), -0.158 + np.abs(p[:, 0]) * 0 - 1)
    slot = lambda p: np.where((zz(p) < 0.70) & (clear(p) < 0), np.abs(p[:, 1] - 0.8865) - 0.0165, 1.0)
    wood = lambda p: np.where((zz(p) < 0.70) & (clear(p) < 0), np.abs(p[:, 1] - 0.8375) - 0.0315, 1.0)
    ledge = lambda p: p[:, 1] - 0.7745
    nest = lambda p: np.maximum(_pod(p, -0.006), 0.562 - 0.16 * (p[:, 1] - POD[1]) - zz(p))
    stack = lambda p: np.where((p[:, 1] < 0.772) & (zz(p) < 0.60), np.abs(p[:, 0]) - stack_half(p[:, 1]) + 0.016, 1.0)
    ends = lambda p: np.abs(p[:, 0]) - 0.772
    hide = lambda p: np.maximum(p[:, 2] - 1.10, body.skin(p) + 0.012)

    def label(m):
        out = np.where(ledge(m) > 0, "hide", "hard").astype("U8")
        out[stack(m) < 0] = "gloss"
        out[wood(m) < 0] = "ash"
        out[slot(m) < 0] = "deep"
        out[nest(m) < 0] = "deep"
        out[np.abs(_lid(m)) < 0.0012] = "gap"
        out[(ends(m) > 0) | (hide(m) > 0)] = ""
        return out

    cuts = [ends, hide, ledge, slot, wood, nest, stack, *split(_lid, -0.0032, -0.0012, 0.0012, 0.0032), _brow]
    put(car, "cab", zones(dash_solid, (-0.79, 0.40, 0.30), (0.79, 0.98, 1.10), h, cuts, label, 0.8))
    # Blades in the long slot, and a bright line over the wood
    for a, b in ((-0.752, -0.005), (0.005, 0.192), (0.566, 0.752)):
        x = np.linspace(a, b, max(4, int((b - a) * 30)))
        for y, dz in ((0.8935, 0.626), (0.8805, 0.628)):
            car.add("cab", "satin" if y < 0.89 else "hard", sweep(np.column_stack([x, np.full(len(x), y), dz + bow(x)]), slab(0.0030, 0.020, 0.0010, 2)[:, ::-1], (0, 1, 0), angle=50))
        n = max(2, int((b - a) / 0.030))
        for k in range(n):
            xx = a + (k + 0.5) * (b - a) / n
            car.add("cab", "deep", block((xx, 0.887, 0.650 + bow(xx)), (0.0018, 0.030, 0.014), 0.0005, 1))
    for a, b in ((-0.765, -0.162), (0.162, 0.203), (0.556, 0.765)):
        x = np.linspace(a, b, max(4, int((b - a) * 30)))
        line = np.column_stack([x, np.full(len(x), 0.8035), 0.6165 + bow(x)])
        car.add("cab", "satin", sweep(line, slab(0.0045, 0.0045, 0.0014, 2), (0, 1, 0), angle=50))
    for a, b in ((-0.765, 0.185), (0.575, 0.765)):
        x = np.linspace(a, b, 60)
        line = strike(dash_solid, np.column_stack([x, np.full(60, 1.2), 0.632 + bow(x)]), [[0, -1, 0]])
        car.add("cab", "stitch", stitch(line, gradient(dash_solid, line)))
    at = strike(dash_solid, [[-0.4275, 0.722, 0.2]], [[0, 0, 1]])[0]
    car.add("cab", "satin", fix(block(at, (0.100, 0.013, 0.008), 0.003, 3)))
    middle(car)
    screen(car)
    # The dials are one picture in the pod
    kit.display(car, (POD[0], POD[1] - 0.010, 0.630 + bow(POD[0])), to_driver(0.10), 0.284, 0.0995, "cluster", 0.012, 0.006, 0.018, None)


def _face_of(x, y):
    """A place on the dash, seen from the seats, and a frame that stands on it: to the right, up and out."""
    at = strike(dash_solid, [[x, y, 0.05]], [[0, 0, 1]])[0]
    n = gradient(dash_solid, at[None])[0]
    n = np.array([0, n[1], n[2]]) / np.hypot(n[1], n[2])
    u = np.array([-1.0, 0, 0])
    return at, np.stack([u, np.cross(n, u), n], 1)


def screen(car):
    """The wide screen stands on the shelf and reaches up through the edge of the dash."""
    turn = to_driver(0.17)
    at = np.array([0.0, 0.876, 0.573])
    kit.display(car, at, turn, 0.296, 0.138, "screen", 0.0065, 0.011, 0.014, "satin")
    back = at - turn[:, 2] * 0.040
    car.add("cab", "hard", fix(block((0, 0, 0), (0.270, 0.120, 0.060), 0.014, 3).moved(back, turn)))


def middle(car):
    """Rocker keys in a row, two drums for the warmth and a small screen between them."""
    for k, name in enumerate(("seat", "front", "rear", "warn", "air", "car", "seat")):
        at, turn = _face_of((3 - k) * 0.0338, 0.752)
        kit.key(car, "cab", at, turn, 0.0318, 0.0200, 0.0050, "hard", 0.0022, SIGNS[name], 0.0046, "warm" if name == "warn" else "label")
    for e in (1, -1):
        at, turn = _face_of(0.0865 * e, 0.700)
        car.add("cab", "deep", fix(plate(rounded([(-0.034, -0.018), (0.034, -0.018), (0.034, 0.018), (-0.034, 0.018)], 0.006, 5), 0.0012, 0.0004).moved(at, turn)))
        kit.drum(car, at - turn[:, 2] * 0.0065, turn, 0.0165, 0.054, lit="label")
    at, turn = _face_of(0.0, 0.700)
    kit.display(car, at + turn[:, 2] * 0.0022, turn, 0.094, 0.030, "climate", 0.002, 0.003, 0.004, None)
    for k, name in enumerate(("fan", "cold", "air", "power")):
        at, turn = _face_of((1.5 - k) * 0.040, 0.655)
        kit.key(car, "cab", at, turn, 0.036, 0.0165, 0.0036, "gloss", 0.0016, SIGNS[name], 0.0040)


# ------------------------------------------------------------ steering wheel

WHEEL = Steering(HUB, np.radians(23), 0.186, flat=0.166)


def steering(car):
    WHEEL.rim(car, 0.0300, 0.0340, "wrap", "hide", lambda a: np.abs(a) > 2.45)

    def arms(p):
        x, y, z = p.T
        ax = soft_abs(x, 1e-3)
        r = np.hypot(x, y)
        # One wide arm to each side that gets thinner, and a low one as broad as a hand
        wide = 0.0330 - 0.085 * np.clip(ax - 0.06, 0, 1)
        side = smax(np.abs(y + 0.004 - 0.16 * np.clip(ax - 0.06, 0, 1)) - wide, np.abs(z + 0.019 - 0.16 * np.clip(ax - 0.07, 0, 1)) - 0.0085, 0.007)
        low = smax(smax(np.abs(ax - 0.047) - 0.0100 + 0.03 * np.clip(-y - 0.06, 0, 1), np.abs(z + 0.019 - 0.15 * np.clip(-y - 0.07, 0, 1)) - 0.0080, 0.006), y + 0.03, 0.01)
        bar = smax(smax(np.abs(y + 0.118) - 0.0085, ax - 0.050, 0.006), np.abs(z + 0.012) - 0.0060, 0.004)
        d = smin(smin(side, low, 0.012), bar, 0.010)
        d = smax(d, smax(r - WHEEL.r + 0.008, -y - 0.160, 0.02), 0.004)
        return smin(d, smax(r - 0.060, np.abs(z + 0.045) - 0.030, 0.012), 0.02)

    keys = lambda p: np.where(p[:, 2] > -0.024, rrect(np.abs(p[:, 0]) - 0.1085, p[:, 1] - 0.16 * (np.abs(p[:, 0]) - 0.06) + 0.004, 0.0290, 0.0215, 0.010), 1.0)
    kit.spokes(car, WHEEL, arms, (-0.195, -0.175, -0.08), (0.195, 0.075, 0.025), [keys], lambda m: np.where(keys(m) < 0, "gloss", "hard"))

    def pad(p):
        x, y, z = p.T
        w = 0.076 - 0.10 * np.clip(-y - 0.01, 0, 1)
        d = rrect(x * 0.076 / w, y + 0.006, 0.076, 0.050, 0.030)
        return smax(smax(d, z - 0.007 + 1.5 * (x**2 + (y + 0.006) ** 2), 0.014), -z - 0.03, 0.006)

    car.add("cab", "hide", WHEEL.put(solid(pad, (-0.1, -0.075, -0.035), (0.1, 0.06, 0.02), 0.0042)))
    for material, s in sign(0.050, 0.0026):
        car.add("cab_text", material, WHEEL.put(s.moved((0, 0.0, 0.0038))))
    for e in (1, -1):
        for row, names in ((0.0098, ("last", "next") if e < 0 else ("minus", "plus")), (-0.0098, ("talk", "list") if e < 0 else ("home", "car"))):
            for k, name in enumerate(names):
                x = (0.1085 + 0.0140 * (k * 2 - 1)) * e
                y = -0.004 + 0.16 * (abs(x) - 0.06) + row
                z = -0.019 + 0.16 * (abs(x) - 0.07) + 0.0086
                kit.key(car, "cab", WHEEL.hub + WHEEL.turn @ np.array([x, y, z]), WHEEL.turn, 0.0262, 0.0180, 0.0028, "hard", 0.0016, SIGNS[name], 0.0036)
    kit.column(car, WHEEL)


# ------------------------------------------------------------ seats

LEAN = np.radians(22)
BACK = Leaning.back((0, 0.462, -0.140), LEAN)
SIT = Leaning.flat((0, 0.486, -0.070), np.radians(8.5))

cushion = Pad(
    SIT,
    flow((-0.15, 0.245), (0.1, 0.262), (0.4, 0.264)),
    (-0.155, lambda x: 0.405 - 0.55 * x**2),
    lambda x, s: flow((-0.2, 0.010), (0.0, -0.002), (0.2, 0.004), (0.4, 0.010))(s),
    lambda x, s: -0.135 + 0.10 * np.clip((s - 0.25) / 0.2, 0, 1) ** 2,
    middle=flow((-0.15, 0.142), (0.1, 0.152), (0.4, 0.172)),
    end=0.335,
    rise=flow((-0.15, 0.030), (0.1, 0.042), (0.3, 0.026), (0.45, 0.004)),
    folds=((lambda x, s: s - 0.055, 0.006, 0.030, True), (lambda x, s: s - 0.200, 0.006, 0.030, True)),
    crown=0.006,
    skirt=-0.052,
    edge=(0.055, 0.075, 0.03),
)
rest = Pad(
    BACK,
    flow((-0.1, 0.225), (0.08, 0.256), (0.24, 0.262), (0.42, 0.238), (0.64, 0.188)),
    (-0.075, lambda x: 0.648 - 0.9 * np.abs(x) ** 2.6),
    lambda x, s: flow((-0.1, 0.040), (0.05, 0.052), (0.16, 0.066), (0.34, 0.052), (0.65, 0.030))(s),
    lambda x, s: -0.064 + 0.25 * np.clip(np.abs(x) - 0.10, 0, 1) ** 1.5 + 0.030 * step(s, 0.40, 0.68),
    middle=flow((-0.1, 0.132), (0.1, 0.144), (0.35, 0.158), (0.6, 0.142)),
    end=0.535,
    rise=flow((-0.1, 0.020), (0.08, 0.046), (0.26, 0.050), (0.45, 0.020), (0.6, 0.002)),
    folds=((lambda x, s: s - 0.175, 0.006, 0.030, True), (lambda x, s: s - 0.360, 0.006, 0.030, True)),
    crown=0.006,
    skirt=-0.012,
)
WOOL = {"middle": "wool", "side": "hide", "rear": "hide"}


def front_seat():
    """One front seat around x = 0, as the one on the left: its outside is at +x."""
    car = Car()
    put(car, "s", cushion.sheets(), None, WOOL)
    put(car, "s", rest.sheets(), None, WOOL | {"rear": "shellhide"})
    f, lo, hi = kit.pillow(BACK, (0, 0.742, 0.018), 0.130, 0.080, 0.045, 0.05, (4.0, 3.0), 0.7, seam=-0.014)
    car.add("s", "hide", solid(f, lo, hi, 0.0066))
    kit.posts(car, "s", BACK, 0.052, 0.600, 0.700, 0.002)
    for e in (1, -1):
        p, n = cushion.seam_line(np.linspace(-0.10, 0.31, 50), e, 0.0095)
        car.add("s", "stitch", stitch(p, n))
        p, n = rest.seam_line(np.linspace(0.00, 0.50, 60), e, 0.0095)
        car.add("s", "stitch", stitch(p, n))
    # Covers, rails and levers
    side = rounded([(-0.225, 0.285), (0.285, 0.295), (0.330, 0.375), (0.16, 0.405), (-0.06, 0.408), (-0.150, 0.478), (-0.225, 0.490), (-0.245, 0.36)], [0.02, 0.03, 0.03, 0.1, 0.06, 0.03, 0.03, 0.03], 7)
    car.add("s", "hard", fix(plate(side, 0.024, 0.009, 3, lambda p: np.column_stack([0.243 + p[:, 2], p[:, 1], p[:, 0]]))))
    car.add("s", "hard", fix(plate(side, 0.020, 0.008, 3, lambda p: np.column_stack([-0.243 - p[:, 2], p[:, 1], p[:, 0]]))))
    for x in (-0.19, 0.19):
        car.add("s", "steel_dark", block((x, 0.277, 0.07), (0.045, 0.020, 0.62), 0.004))
        car.add("s", "hard", block((x, 0.33, 0.05), (0.03, 0.10, 0.42), 0.006))
    # Keys in the shape of a seat
    car.add("s", "gloss", fix(plate(rounded([(-0.02, 0.330), (0.175, 0.330), (0.175, 0.378), (-0.02, 0.378)], 0.02, 7), 0.003, 0.001).moved((0.2665, 0, 0), np.stack([[0, 0, 1], [0, 1, 0], [1, 0, 0]], 1).astype(float))))
    car.add("s", "satin", fix(block((0.2735, 0.350, 0.095), (0.011, 0.012, 0.086), 0.005, 3)), fix(block((0.2735, 0.358, 0.012), (0.011, 0.034, 0.012), 0.005, 3)))
    bar = np.array([(-0.16, 0.310, 0.340), (-0.15, 0.305, 0.360), (0, 0.303, 0.365), (0.15, 0.305, 0.360), (0.16, 0.310, 0.340)])
    car.add("s", "steel_dark", tube(spline_outline(bar, 6, False), 0.006, 10))
    # A pocket on the back
    rows = []
    for s in np.linspace(0.03, 0.36, 8):
        x = np.linspace(-0.180, 0.180, 11)
        q = strike(rest.solid, BACK.point(x, np.full(11, s), np.full(11, -0.3)), [BACK.out])
        rows.append(q - BACK.out * (0.0035 + 0.012 * (s - 0.03) / 0.33 * (1 - (x / 0.185) ** 4))[:, None])
    s = strip(np.array(rows), angle=70)
    car.add("s", "wool", s, s.turned())
    car.add("s", "belt", tube(rows[-1], 0.0050, 8))
    return car


# The back seats: two places with their own sides, and a narrow one between them
REAR = Leaning.back((0, 0.500, -1.030), np.radians(26))
REAR_SIT = Leaning.flat((0, 0.508, -0.930), np.radians(9))


def _rear_pads():
    out = []
    for x0, half, mid, rise, top in ((0.400, 0.246, 0.160, 0.024, 0.560), (0.0, 0.158, 0.118, 0.008, 0.545)):
        sit = Leaning(REAR_SIT.at + [x0, 0, 0], REAR_SIT.up, REAR_SIT.out)
        back = Leaning(REAR.at + [x0, 0, 0], REAR.up, REAR.out)
        lift = 0.0 if x0 else 0.014
        out.append(Pad(sit, half, (-0.14, 0.425), lambda x, s, lift=lift: flow((-0.2, 0.014), (0.05, 0.000), (0.25, 0.010), (0.45, 0.012))(s) + lift, lambda x, s: 0 * s - 0.150, middle=mid, end=0.355, rise=rise, over=0.06, folds=((lambda x, s: s - 0.10, 0.006, 0.030, True), (lambda x, s: s - 0.235, 0.006, 0.030, True)), crown=0.005, edge=(0.030, 0.07, 0.02)))
        out.append(Pad(back, flow((0.0, half), (0.35, half), (0.60, half - 0.012)), (-0.07, top), lambda x, s, lift=lift: flow((-0.1, 0.060), (0.15, 0.072), (0.35, 0.058), (0.6, 0.040))(s) + lift, lambda x, s: 0 * s - 0.045, middle=mid, end=0.465, rise=rise, over=0.06, folds=((lambda x, s: s - 0.165, 0.006, 0.030, True), (lambda x, s: s - 0.325, 0.006, 0.030, True)), crown=0.005, edge=(0.030, 0.05, 0.02), skirt=-0.030))
    return out


def seats(car):
    one = front_seat()
    for (_, m), sheets in one.parts.items():
        car.add("trim", m, *[s.moved((SEAT, 0, 0)) for s in sheets])
    sit, back, sit_mid, back_mid = _rear_pads()
    carpeted = WOOL | {"rear": "carpet"}
    put(car, "trim", sit.sheets(), None, WOOL)
    put(car, "trim", back.sheets(), None, carpeted)
    put(car, "cab", sit_mid.sheets(), None, WOOL)
    put(car, "cab", back_mid.sheets(), None, carpeted)
    for pad, e in ((sit, 1), (sit, -1), (back, 1), (back, -1)):
        p, n = pad.seam_line(np.linspace(-0.05, 0.40, 50), e, 0.0085)
        car.add("trim", "stitch", stitch(p, n))
    # What the cushions lie on, and the shell behind them
    car.add("trim", "hard", block((0.325, 0.400, -0.790), (0.650, 0.110, 0.540), 0.03, 3))
    for x, half, tall, at in ((0.400, 0.122, 0.072, 0.632), (0.0, 0.110, 0.052, 0.600)):
        f, lo, hi = kit.pillow(REAR, (x, at, 0.020), half, tall, 0.042, 0.04, (4, 3), 0.8, seam=-0.010)
        group = "trim" if x else "cab"
        car.add(group, "hide", solid(f, lo, hi, 0.0068))
        frame = Leaning(REAR.at + [x, 0, 0], REAR.up, REAR.out)
        kit.posts(car, group, frame, 0.045, 0.520, 0.600, 0.005, 0.005)
    # Loops for child seats
    for x in (0.28, 0.52):
        at = REAR.point(x, 0.055, 0.078)
        car.add("trim", "satin", fix(block(at, (0.030, 0.014, 0.010), 0.003, 2)))


def belts(car):
    kit.front_belt(car, (0.700, 1.155, -0.190), (0.752, 0.320, -0.120))
    kit.buckle(car, "trim", (0.118, 0.560, -0.130), (0.05, 1, 0.12))
    kit.buckle(car, "trim", (0.170, 0.565, -0.965), (0.0, 1, 0.55), 0.06)
    a, b = REAR.point(0.600, 0.560, 0.030), REAR.point(0.560, 0.10, 0.105)
    kit.strap(car, "trim", [REAR.point(0.615, 0.60, -0.03), a, (a + b) / 2 + REAR.out * 0.012, b, REAR.point(0.625, -0.02, 0.085)], REAR.out)
    at = REAR.point(0.610, 0.585, 0.0)
    car.add("trim", "hard", fix(block((0, 0, 0), (0.075, 0.030, 0.060), 0.010, 3).moved(at, REAR.turn)))


# ------------------------------------------------------------ between the seats

console_top = flow((-0.50, 0.570), (-0.20, 0.575, 0.06), (-0.135, 0.572, 0.03), (-0.100, 0.520, 0.03), (0.10, 0.513), (0.26, 0.520), (0.36, 0.545), (0.46, 0.60))
CUPS = ((0.051, -0.020), (-0.051, -0.020))
TRAY = rounded([(-0.090, 0.245), (0.090, 0.245), (0.100, 0.385), (-0.100, 0.385)], 0.018, 7)


def console_solid(p):
    x, y, z = p.T
    half = 0.112 + 0.016 * step(z, 0.1, 0.42) - 0.010 * step(-z, 0.3, 0.52) + 0.05 * np.clip(0.45 - y, 0, 0.25)
    d = smax(soft_abs(x, 1e-3) - half, y - console_top(z) + 0.5 * x**2, 0.024)
    d = smax(smax(d, -0.505 - z - 0.25 * (y - 0.45), 0.03), z - 0.56, 0.01)
    for cx, cz in CUPS:
        d = smax(d, -smax(np.hypot(x - cx, z - cz) - 0.0385, 0.445 - y, 0.005), 0.003)
    d = smax(d, -smax(np.where(y > 0.3, within(p[:, [0, 2]], TRAY), 1.0), console_top(z) - 0.022 - y, 0.008), 0.004)
    return d + dent(_lid2(p), 0.0045, 0.0034)


def _lid2(p):
    """The line around the lid of the arm rest."""
    return np.where(p[:, 2] < -0.05, np.maximum(0.545 - p[:, 1], np.abs(p[:, 2] + 0.325) - 0.165), 1.0)


def console(car, h=0.0064):
    low = lambda p: 0.262 - p[:, 1]
    top = lambda p: np.where((p[:, 1] > console_top(p[:, 2]) - 0.014 - 0.5 * p[:, 0] ** 2) & (p[:, 2] > -0.085), np.maximum(np.abs(p[:, 0]) - 0.104 - 0.016 * step(p[:, 2], 0.1, 0.42), -0.082 - p[:, 2]), 1.0)
    hole = lambda p: np.minimum(np.min([np.maximum(np.hypot(p[:, 0] - cx, p[:, 2] - cz) - 0.0390, p[:, 1] - console_top(p[:, 2]) + 0.5 * p[:, 0] ** 2 + 0.0030) for cx, cz in CUPS], 0), np.maximum(within(p[:, [0, 2]], TRAY) + 0.001, p[:, 1] - console_top(p[:, 2]) + 0.012))

    def label(m):
        out = np.full(len(m), "hard", dtype="U8")
        out[_lid2(m) < 0] = "hide"
        out[top(m) < 0] = "ash"
        out[hole(m) < 0] = "deep"
        out[low(m) > 0] = ""
        return out

    put(car, "cab", zones(console_solid, (-0.15, 0.25, -0.54), (0.15, 0.62, 0.57), h, [low, top, hole, *split(_lid2, -0.0034, 0.0, 0.0034)], label, 0.8))
    for cx, cz in CUPS:
        a = np.linspace(0, 2 * np.pi, 44, endpoint=False)
        x, z = cx + np.cos(a) * 0.0400, cz + np.sin(a) * 0.0400
        car.add("cab", "satin", tube(np.column_stack([x, console_top(z) - 0.5 * x**2 + 0.0004, z]), 0.0017, 6, True))
    car.add("cab", "rubber", fix(plate(TRAY * 0.93 + [0, 0.022], 0.003, 0.001, 2, lambda q: np.column_stack([q[:, 0], console_top(q[:, 1]) - 0.022 + q[:, 2], q[:, 1]]))))
    # A short lever for the gears in a round plate, and keys around it
    on = lambda x, z: np.array([x, float(console_top(z)) - 0.5 * x * x, z])
    z0 = 0.130
    n = np.array([0, 0.9945, -0.105])
    lay = stand(n)
    car.add("cab", "gloss", lathe([(0.0440, -0.004), (0.0440, 0.0022), (0.0425, 0.0034), (0.030, 0.0030), (1e-4, 0.0026)], 52).moved(on(0, z0), lay))
    car.add("cab", "satin", lathe([(0.0462, -0.004), (0.0462, 0.0016), (0.0450, 0.0028), (0.0438, 0.0016)], 52).moved(on(0, z0), lay))
    at = on(0, z0) + n * 0.034

    def grip(p):
        q = p - at
        t = np.clip((q[:, 1] + 0.032) / 0.05, 0, 1)
        d = rrect(q[:, 0], q[:, 2] + 0.10 * (q[:, 1] + 0.03), 0.0125 + 0.0070 * t, 0.0150 + 0.0090 * t, 0.0120)
        return smax(smax(d, q[:, 1] - 0.018 - 0.20 * q[:, 2], 0.009), -0.036 - q[:, 1], 0.004)

    low_ = lambda p: (p - at)[:, 1] + 0.006
    put(car, "cab", zones(grip, at - 0.045, at + 0.045, 0.0032, [low_], lambda m: np.where(low_(m) < 0, "satin", "hide"), 0.9))
    face = np.stack([[-1, 0, 0], np.cross(n, [-1.0, 0, 0]), n], 1).astype(float)
    for k, name in enumerate(("park", "up", "down", "car")):
        x = (1.5 - k) * 0.041
        zz = 0.205
        kit.key(car, "cab", on(x, zz) + n * 0.0004, face, 0.0345, 0.0185, 0.0036, "gloss", 0.0018, SIGNS[name], 0.0042)
    # The button that starts the engine
    car.add("cab", "satin", lathe([(0.0165, -0.002), (0.0165, 0.0042), (0.0150, 0.0056), (0.0140, 0.0044)], 36).moved(on(0.078, z0), lay))
    car.add("cab", "gloss", lathe([(0.0141, 0.0), (0.0141, 0.0046), (0.0130, 0.0054), (1e-4, 0.0050)], 36).moved(on(0.078, z0), lay))
    for path in SIGNS["power"]:
        car.add("cab_text", "label", kit.ribbon(np.array(path) * 0.0055, 0.0009, 0.0059).moved(on(0.078, z0), face))
    x, z = np.linspace(-0.112, 0.112, 30) * 0.86, np.full(30, -0.170)
    p = strike(console_solid, np.column_stack([x, np.full(30, 0.8), z]), [[0, -1, 0]])
    car.add("cab", "stitch", stitch(p, gradient(console_solid, p)))
    # Air and sockets for the back
    for e in (1, -1):
        zb = float(strike(console_solid, [[0.045 * e, 0.475, -0.9]], [[0, 0, 1]])[0][2])
        at_ = np.array([0.045 * e, 0.475, zb - 0.0015])
        car.add("cab", "deep", fix(block(at_ + [0, 0, 0.0015], (0.072, 0.050, 0.004), 0.001)))
        kit.vent(car, at_, np.stack([[-1.0, 0, 0], [0, 1, 0], [0, 0, -1]], 1), 0.070, 0.048, 2, 4, 0.006)
    zb = float(strike(console_solid, [[0.0, 0.405, -0.9]], [[0, 0, 1]])[0][2])
    car.add("cab", "gloss", fix(block((0, 0.405, zb), (0.110, 0.036, 0.006), 0.002)))
    for x in (-0.026, 0.0, 0.026):
        car.add("cab", "deep", fix(block((x, 0.405, zb - 0.003), (0.0130, 0.0065, 0.002), 0.0008, 1)))


def pedals(car):
    kit.pedals(car)


STEPS = (roof, dash, seats, doors, console, floor, steering, belts, pedals)
