"""The inside of the Halden Regent: cream hide in soft pillows, one sweep of walnut, and two armchairs at the back."""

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
from carkit.panels import evenly, strike, turned_to
from carkit.parts import slab, stand

SEAT = 0.40
EYE = np.array([SEAT, 1.195, -0.075])
TOP = lambda z: shell.belt(z) - 0.010

# ------------------------------------------------------------ roof


def _roof(x, z):
    """The headlining over a place."""
    f = lambda p: -(body.upper(soft_abs(p[:, 0], 1e-4), p[:, 1], p[:, 2]) + 0.036)
    return strike(f, [[x, 1.15, z]], [[0, 1, 0]], 0.45)[0]


def roof(car):
    found = shell.panels(0.012)
    win = lambda p: np.maximum(np.maximum(shell.CUTS["windows"](p) - 0.004, -shell.pillar(p) - 0.004), -shell.pillar_c(p) - 0.002)
    line = lambda p: np.where(p[:, 2] > -1.33, p[:, 1] - np.maximum(shell.rail_y(p[:, 2]) - 0.062, 1.28), -1.0)
    sky = lambda p: np.where(p[:, 1] > 1.25, within(p[:, [0, 2]], shell.SKY) - 0.012, 1.0)
    kit.lining(car, body.upper, [win, lambda p: shell.windscreen(p) - 0.006, lambda p: shell.CUTS["backlight"](p) - 0.008], lambda z: TOP(z) - 0.006, line, high=(0.88, 1.51, 1.12), low=(-0.012, 0.94, -2.20), opening=sky)
    for name in ("glass_f", "glass_c"):
        kit.reveal(car, body.skin, found[name], "seal_in")
    kit.reveal(car, body.skin, found["windscreen"], "hard")
    kit.reveal(car, body.skin, found["backlight"], "pale")
    o = shell.SKY
    kit.reveal(car, body.skin, shell.on.top(o[:, 0], o[:, 1]), "head", ((-0.010, 0.004), (-0.022, 0.006), (-0.034, 0.007), (-0.046, 0.016)), 0.03)
    kit.visor(car, _roof, 0.160, 0.580, 0.225, 0.385, "head")
    for z, group in ((0.10, "off"), (-0.84, "trim")):
        kit.grab_handle(car, _roof, z, lambda t: shell.rail_x(t) - 0.085, group=group)
    mid, turn = kit.roof_frame(_roof, 0.0, 0.240, 0.350)
    o = rounded([(-0.110, -0.055), (0.110, -0.055), (0.095, 0.055), (-0.095, 0.055)], 0.020, 8)
    car.add("cab", "pale", fix(plate(o, 0.018, 0.007, 3).moved(mid - turn[:, 2] * 0.004, turn)))
    for e in (1, -1):
        car.add("cab", "lamp_milk", fix(plate(rounded([(-0.030, -0.014), (0.030, -0.014), (0.030, 0.014), (-0.030, 0.014)], 0.013, 7), 0.0165, 0.002, 2).moved(mid + turn[:, 0] * 0.055 * e - turn[:, 1] * 0.016, turn)))
        car.add("cab", "satin", fix(block((0, 0, 0), (0.040, 0.010, 0.006), 0.0025, 3).moved(mid + turn[:, 0] * 0.055 * e + turn[:, 1] * 0.022 + turn[:, 2] * 0.0145, turn)))
    # Lamps and a looking glass over each armchair
    at, turn = kit.roof_frame(_roof, 0.500, -1.03, -0.97)
    car.add("trim", "pale", fix(plate(rounded([(-0.032, -0.060), (0.032, -0.060), (0.032, 0.060), (-0.032, 0.060)], 0.014, 7), 0.009, 0.003).moved(at, turn)))
    for k in (-0.030, 0.030):
        car.add("trim", "lamp_milk", fix(plate(rounded([(-0.017, -0.017), (0.017, -0.017), (0.017, 0.017), (-0.017, 0.017)], 0.0165, 8), 0.0115, 0.0015).moved(at + turn[:, 1] * k, turn)))
    at, turn = kit.roof_frame(_roof, 0.420, -0.62, -0.48)
    car.add("trim", "head", fix(plate(rounded([(-0.130, -0.065), (0.130, -0.065), (0.130, 0.065), (-0.130, 0.065)], 0.022, 7), 0.011, 0.004).moved(at, turn)))
    top = strike(body.skin, [[0, 1.42, 1.1]], [[0, -0.18, -1]])[0]
    kit.inner_mirror(car, (0.0, 1.302, 0.345), EYE, (0.122, 0.033, 7, 5), top + [0, -0.034, -0.030], "gloss")
    car.add("cab", "hard", fix(block(top + [0, -0.030, -0.034], (0.085, 0.028, 0.065), 0.012, 3)))


# ------------------------------------------------------------ doors

_FACE = [
    (0.24, flow((1.2, 0.755), (0.7, 0.764), (0.0, 0.768), (-0.9, 0.764), (-1.20, 0.72), (-1.5, 0.66)), None),
    (0.58, flow((1.2, 0.772), (0.7, 0.786), (0.0, 0.794), (-0.9, 0.790), (-1.20, 0.74), (-1.5, 0.66)), 0.24),
    (0.800, flow((1.2, 0.770), (0.7, 0.786), (0.0, 0.794), (-0.9, 0.790), (-1.20, 0.765), (-1.5, 0.70)), 0.08),
    (0.845, flow((1.2, 0.752), (0.7, 0.766), (0.0, 0.772), (-0.9, 0.768), (-1.20, 0.750), (-1.5, 0.71)), 0.030),
    (0.935, flow((1.2, 0.760), (0.7, 0.774), (0.0, 0.780), (-0.9, 0.776), (-1.20, 0.758), (-1.5, 0.72)), 0.07),
    (1.06, flow((1.2, 0.800), (0.7, 0.812), (0.0, 0.816), (-0.9, 0.812), (-1.20, 0.795), (-1.5, 0.74)), None),
]
face = lambda y, z: across(y, z, _FACE)
ARM_F = Arm(flow((-0.10, 0.672), (0.15, 0.676), (0.40, 0.706), (0.62, 0.762), (0.75, 0.80)), lambda z: 0.082 * step(z, -0.030, 0.06) * (1 - step(z, 0.42, 0.72)), flow((-0.1, 0.032), (0.4, 0.030), (0.72, 0.014)), 0.026)
ARM_B = Arm(flow((-1.1, 0.680), (-0.75, 0.682), (-0.45, 0.706), (-0.20, 0.755)), lambda z: 0.080 * step(z, -1.06, -0.96) * (1 - step(z, -0.44, -0.16)), flow((-1.1, 0.032), (-0.5, 0.030), (-0.15, 0.016)), 0.026)
SPEAKERS = ((0.475, 0.800, 0.084), (0.485, -0.240, 0.070))


def walls(p):
    """Below zero further out than the inside of the doors."""
    ax, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    x = face(y, z)
    d = smax(x - ax, y - TOP(z), 0.034) * 0.93
    a, b = ARM_F.solid(ax, y, z, x), ARM_B.solid(ax, y, z, x)
    a = smax(a, -rbox(ax - x + 0.038, y - 0.712, z - 0.215, 0.0150, 0.036, 0.075, 0.013), 0.005)
    b = smax(b, -rbox(ax - x + 0.037, y - 0.716, z + 0.680, 0.0150, 0.036, 0.075, 0.013), 0.005)
    d = smin(smin(d, a, 0.030), b, 0.030)
    d = smin(d, pocket(ax, y, z, x, 0.00, 0.70, 0.238, flow((0.0, 0.405), (0.4, 0.390), (0.75, 0.415))), 0.006)
    d = smin(d, pocket(ax, y, z, x, -0.92, -0.33, 0.238, flow((-0.9, 0.410), (-0.3, 0.390))), 0.006)
    s = np.minimum(np.abs(_door(p, "f")), np.abs(_door(p, "b")))
    return d + dent(s, 0.006, 0.0035) + dent(_strip(p)[0], 0.0024, 0.004) + dent(_strip(p)[1], 0.0024, 0.004)


def _door(p, which):
    return shell.CUTS["door_" + which](p) + 0.024


WOOD_TOP = flow((-1.3, 0.930), (-0.5, 0.926), (0.2, 0.918), (0.8, 0.908))
WOOD_LOW = flow((-1.3, 0.872), (-0.5, 0.858), (0.2, 0.842), (0.8, 0.812))


def _strip(p):
    """The two edges of the walnut."""
    return p[:, 1] - WOOD_TOP(p[:, 2]), p[:, 1] - WOOD_LOW(p[:, 2])


def doors(car, h=0.0068):
    g = 0.0016
    fd, bd = (lambda p: _door(p, "f")), (lambda p: _door(p, "b"))
    floor = lambda p: 0.262 - p[:, 1]
    out = lambda p: np.maximum(p[:, 0] - 0.870, body.skin(p) + 0.012)
    top, low = (lambda p: _strip(p)[0]), (lambda p: _strip(p)[1])
    foot = lambda p: flow((-1.2, 0.545), (-0.1, 0.555), (0.3, 0.550), (0.8, 0.590))(p[:, 2]) - p[:, 1]
    spk = lambda p: np.min([np.hypot(p[:, 1] - y, p[:, 2] - z) - r for y, z, r in SPEAKERS], 0)
    off = lambda p: 0.007 - face(p[:, 1], p[:, 2]) + p[:, 0]
    arm = lambda p: smax(np.minimum(*[np.maximum(np.abs(p[:, 1] - a.y(p[:, 2])) - a.thick(p[:, 2]) - 0.034, 0.006 - a.reach(p[:, 2])) for a in (ARM_F, ARM_B)]), off(p), 0.004)

    def label(m):
        a, b = fd(m), bd(m)
        door = (a < 0) | (b < 0)
        name = np.full(len(m), "ink", dtype="U8")
        name[(foot(m) < 0) & door] = "cream"
        name[(top(m) < 0) & (low(m) > 0) & door] = "walnut"
        name[top(m) > 0] = "ink"
        name[(arm(m) < 0) & door] = "ink"
        name[(spk(m) < 0) & door] = "speaker"
        name[~door & (m[:, 1] < 0.94)] = "pale"
        name[(np.abs(a) < g) | (np.abs(b) < g)] = "gap"
        name[(floor(m) > 0) | (out(m) > 0) | (m[:, 2] < -1.49) | (m[:, 2] > 1.14)] = ""
        return name

    cuts = [floor, out, *split(fd, -g, g), *split(bd, -g, g), top, low, foot, arm, spk, lambda p: p[:, 1] - 0.94]
    put(car, "trim", zones(walls, (0.55, 0.25, -1.50), (0.885, 1.07, 1.15), h, cuts, label, 0.7))
    on = lambda z, y: strike(walls, np.column_stack([np.full(len(z), 0.45), y, z]), [[1, 0, 0]])
    for z0, z1 in ((0.70, -0.020), (-0.115, -1.180)):
        z = np.linspace(z0, z1, 44)
        for edge, w in ((WOOD_LOW, 0.0052), (WOOD_TOP, 0.0030)):
            line = on(z, edge(z))
            car.add("trim", "chrome", sweep(line, slab(w, 0.0036, 0.0012, 2), gradient(walls, line), angle=50))
        line = on(z, WOOD_TOP(z) + 0.0110)
        car.add("trim", "stitch", stitch(line, gradient(walls, line)))
    for y, z, r in SPEAKERS:
        a = np.linspace(0, 2 * np.pi, 60, endpoint=False)
        for q, w in ((r, 0.0022), (r * 0.42, 0.0010)):
            line = on(z + np.cos(a) * q, y + np.sin(a) * q)
            car.add("trim", "chrome", tube(line, w, 6, True, up=(1, 0, 0)))
    for z, y in ((0.545, 0.868), (-0.330, 0.886)):
        at = on(np.array([z]), np.array([y]))[0]
        n = gradient(walls, at[None])[0]
        u = np.cross([0, 1.0, 0], n)
        kit.lever(car, at - n * 0.001, np.stack([u, np.cross(n, u), n], 1), 0.120, high=0.0155, bowl="gloss", ring="chrome")

    def switch(group, z, dx=0.0, arm_=ARM_F):
        x = float(face(arm_.y(z), z)) - 0.042 + dx
        at = strike(walls, [[x, 0.84, z]], [[0, -1, 0]])[0]
        n = gradient(walls, at[None])[0]
        u = np.array([0, 0, 1.0]) - n * n[2]
        u /= np.linalg.norm(u)
        turn = np.stack([np.cross(u, n), u, n], 1)
        car.add(group, "gloss", fix(plate(rounded([(-0.014, -0.0165), (0.014, -0.0165), (0.014, 0.0165), (-0.014, 0.0165)], 0.003, 4), 0.0022, 0.0006).moved(at, turn)))
        line = at + n * np.array([[0.003], [0.0052], [0.0042], [0.0066]]) + u * np.array([[-0.011], [-0.002], [0.005], [0.012]])
        car.add(group, "chrome", sweep(line, slab(0.020, 0.0046, 0.0014, 2), n, angle=50))

    for z in (0.375, 0.337):
        switch("cab", z, -0.016)
        switch("cab", z, 0.016)
    switch("off", 0.355)
    switch("trim", -0.505, 0.0, ARM_B)
    # A seat in small, to set the real one with
    for z0, group in ((0.455, "trim"), (-0.415, "trim")):
        y0 = 0.800
        at = on(np.array([z0]), np.array([y0]))[0]
        n = gradient(walls, at[None])[0]
        u = np.cross([0, 1.0, 0], n)
        turn = np.stack([u, np.cross(n, u), n], 1)
        car.add(group, "chrome", fix(block((0, 0, 0), (0.030, 0.0085, 0.008), 0.003, 3).moved(at + n * 0.004 - turn[:, 1] * 0.010, turn)), fix(block((0, 0, 0), (0.0085, 0.022, 0.008), 0.003, 3).moved(at + n * 0.004 + turn[:, 1] * 0.006 - u * 0.017, turn)))
    for z0, z1 in ((1.00, 0.00), (-0.12, -0.98)):
        kit.sill(car, 0.800, z0, z1, bright="chrome")


# ------------------------------------------------------------ floor


def floor(car):
    kit.carpet(car, 0.800, -1.30, 0.80, 1.22, top=0.92, hump=(0.040, 0.18))
    kit.mat(car, 0.185, 0.650, 0.04, 0.830, edge="cream", thick=0.012)
    kit.mat(car, 0.170, 0.655, -0.70, -0.24, edge="cream", thick=0.012)
    # The shelf behind the seats
    z = np.linspace(-1.42, -2.02, 9)
    rows = np.array([[(x, 1.0045 + 0.010 * (1 - (x / 0.78) ** 2), zz + 0.12 * x**2) for x in np.linspace(0, 0.76, 12)] for zz in z])
    car.add("trim", "ink", turned_to(strip(rows), (0, 1, 0)))
    o = rounded([(-0.140, -0.045), (0.140, -0.045), (0.140, 0.045), (-0.140, 0.045)], 0.040, 8)
    lay = np.stack([[1, 0, 0], [0, 0, -1], [0, 1, 0]], 1).astype(float)
    car.add("trim", "speaker", fix(plate(o, 0.006, 0.002, 2).moved((0.43, 1.010, -1.66), lay)))
    ring = np.column_stack([o[:, 0] + 0.43, np.full(len(o), 1.0145), o[:, 1] - 1.66])
    car.add("trim", "chrome", tube(evenly(ring, 0.012, True), 0.0018, 6, True))


# ------------------------------------------------------------ dashboard

HUB = np.array([SEAT, 0.868, 0.452])
bow = lambda x: 0.046 * (x / 0.78) ** 2
PROFILE = rounded(
    [(1.26, 0.925), (1.08, 0.950), (0.88, 0.968), (0.74, 0.967), (0.652, 0.953), (0.636, 0.932), (0.648, 0.918), (0.680, 0.912), (0.676, 0.880), (0.656, 0.796), (0.634, 0.790), (0.604, 0.783), (0.592, 0.764), (0.606, 0.690), (0.655, 0.605), (0.80, 0.550), (1.26, 0.515)],
    [0, 0.1, 0.2, 0.15, 0.026, 0.014, 0.008, 0.005, 0.08, 0.003, 0.004, 0.016, 0.016, 0.10, 0.10, 0.12, 0],
    7,
)
STACK = flow((0.44, 0.330), (0.53, 0.415), (0.62, 0.500), (0.71, 0.560), (0.80, 0.590))
stack_half = flow((0.40, 0.170), (0.55, 0.158), (0.70, 0.170), (0.80, 0.190))
GLOVE = rounded([(-0.205, 0.600), (-0.715, 0.600), (-0.715, 0.752), (-0.205, 0.752)], 0.022, 8)
SIDE_VENTS = ((0.690, 0.856), (-0.690, 0.856))
AIR = ((0.098, 0.737), (-0.098, 0.737))


def _lift(x):
    """The top rises a little over the dials."""
    return 0.030 * bump(x - SEAT, 0.185)


def dash_solid(p):
    x, y, z = p[:, 0], p[:, 1], p[:, 2] - bow(p[:, 0])
    up = _lift(x)
    share = step(y, 0.895, 0.935)
    d = within(np.column_stack([z + up * 0.6 * share, y - up * share]), PROFILE)
    stack = smax(smax(soft_abs(x, 1e-3) - stack_half(y), STACK(y) - z, 0.030), y - 0.785, 0.014)
    d = smin(d, smax(stack, z - 0.95, 0.01), 0.018)
    for cx, cy in SIDE_VENTS:
        d = smax(d, -smax(rrect(x - cx, y - cy, 0.050, 0.034, 0.012), z - 0.735, 0.003), 0.003)
    for cx, cy in AIR:
        d = smax(d, -smax(rrect(x - cx, y - cy, 0.046, 0.031, 0.012), z - 0.640, 0.003), 0.003)
    return d + dent(_lid(p), 0.0045, 0.0032) + dent(_brow(p), 0.0026, 0.005)


def _lid(p):
    return np.where((p[:, 2] < 0.80) & (p[:, 0] < -0.1), within(p[:, :2], GLOVE), 1.0)


def _brow(p):
    return np.where(p[:, 1] > 0.925, p[:, 2] - bow(p[:, 0]) + 0.6 * _lift(p[:, 0]) - 0.676, 1.0)


def dash(car, h=0.0068):
    zz = lambda p: p[:, 2] - bow(p[:, 0])
    wood = lambda p: np.where(zz(p) < 0.76, np.abs(p[:, 1] - 0.8535) - 0.0585, 1.0)
    ledge = lambda p: p[:, 1] - 0.770
    vents = lambda p: np.minimum(np.min([np.maximum(rrect(p[:, 0] - a, p[:, 1] - b, 0.0515, 0.0355, 0.0135), zz(p) - 0.76) for a, b in SIDE_VENTS], 0), np.min([np.maximum(rrect(p[:, 0] - a, p[:, 1] - b, 0.0475, 0.0325, 0.0135), zz(p) - 0.66) for a, b in AIR], 0))
    stack = lambda p: np.where((p[:, 1] < 0.772) & (zz(p) < 0.60), smax(np.abs(p[:, 0]) - stack_half(p[:, 1]) + 0.020, 0.686 - p[:, 1], 0.02), 1.0)
    low = lambda p: np.where((p[:, 1] < 0.772) & (zz(p) < 0.60), np.abs(p[:, 0]) - stack_half(p[:, 1]) + 0.020, 1.0)
    ends = lambda p: np.abs(p[:, 0]) - 0.792
    hide = lambda p: np.maximum(p[:, 2] - 1.20, body.skin(p) + 0.012)

    def label(m):
        out = np.where(ledge(m) > 0, "ink", "cream").astype("U8")
        out[low(m) < 0] = "walnut"
        out[stack(m) < 0] = "gloss"
        out[wood(m) < 0] = "walnut"
        out[vents(m) < 0] = "deep"
        out[np.abs(_lid(m)) < 0.0012] = "gap"
        out[(ends(m) > 0) | (hide(m) > 0)] = ""
        return out

    cuts = [ends, hide, ledge, wood, vents, stack, low, *split(_lid, -0.0032, -0.0012, 0.0012, 0.0032), _brow]
    put(car, "cab", zones(dash_solid, (-0.81, 0.40, 0.30), (0.81, 1.02, 1.20), h, cuts, label, 0.8))
    for y, z0, w in ((0.7925, 0.6535, 0.0060), (0.9125, 0.6785, 0.0036)):
        x = np.linspace(-0.785, 0.785, 90)
        car.add("cab", "chrome", sweep(np.column_stack([x, np.full(90, y), z0 + bow(x)]), slab(w, 0.0060, 0.0016, 3), (0, 1, 0), angle=50))
    x = np.linspace(-0.785, 0.785, 130)
    line = strike(dash_solid, np.column_stack([x, np.full(130, 1.2), 0.668 + bow(x) - 0.6 * _lift(x)]), [[0, -1, 0]])
    car.add("cab", "stitch", stitch(line, gradient(dash_solid, line)))
    for a, b in ((-0.77, -0.21), (0.21, 0.77)):
        x = np.linspace(a, b, 50)
        line = strike(dash_solid, np.column_stack([x, np.full(50, 0.7610), np.full(50, 0.2)]), [[0, 0, 1]])
        car.add("cab", "stitch", stitch(line, gradient(dash_solid, line)))
    for cx, cy in SIDE_VENTS:
        air(car, cx, cy, 0.100, 0.068, 0.664 + bow(cx), 0.17)
    for cx, cy in AIR:
        at = strike(dash_solid, [[0.0, cy, 0.2]], [[0, 0, 1]])[0]
        air(car, cx, cy, 0.092, 0.062, at[2] - 0.001, 0.42)
    at = strike(dash_solid, [[-0.46, 0.730, 0.2]], [[0, 0, 1]])[0]
    car.add("cab", "chrome", fix(block(at, (0.120, 0.010, 0.008), 0.003, 3)))
    clock(car)
    middle(car)
    # Two panes in the wood, one line of sight
    kit.display(car, (SEAT, 0.8570, 0.6595 + bow(SEAT)), to_driver(0.15, -0.045), 0.318, 0.092, "cluster", 0.007, 0.012, 0.014, "chrome")
    kit.display(car, (0.0, 0.8570, 0.6550), to_driver(0.15), 0.372, 0.092, "screen", 0.007, 0.012, 0.014, "chrome")


def air(car, cx, cy, w, h, z, tilt):
    """A vent like the front of the car: upright bars that end in round arches."""
    turn = to_driver(tilt)
    at = np.array([cx, cy, z])
    there = lambda s: s.moved(at, turn)
    o = rounded([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], 0.012, 7)
    ring = np.column_stack([o, np.zeros(len(o))])
    car.add("cab", "chrome", there(sweep(ring, slab(0.0062, 0.0080, 0.0022, 3), (0, 0, 1), True, 50)))
    count = 5
    step_ = w / count
    for k in range(count):
        c, half = -w / 2 + (k + 0.5) * step_, step_ * 0.43
        a = np.linspace(np.pi, 0, 11)
        x = np.r_[-half, np.cos(a) * half, half] + c
        y = np.r_[-h / 2, h / 2 - half - 0.002 + np.sin(a) * half, -h / 2]
        line = np.column_stack([x, y, np.full(13, -0.0075)])
        car.add("cab", "satin", there(sweep(line, slab(0.0016, 0.0120, 0.0006, 2), (0, 0, 1), angle=50)))
        car.add("cab", "deep", there(block((c, 0, -0.030), (0.0016, h, 0.014), 0.0005, 1)))
    car.add("cab", "chrome", there(block((0, -h * 0.10, -0.002), (0.0095, 0.020, 0.012), 0.003, 3)))


def _face_of(x, y):
    """A place on the dash, seen from the seats, and a frame that stands on it: to the right, up and out."""
    at = strike(dash_solid, [[x, y, 0.05]], [[0, 0, 1]])[0]
    n = gradient(dash_solid, at[None])[0]
    n = np.array([0, n[1], n[2]]) / np.hypot(n[1], n[2])
    u = np.array([-1.0, 0, 0])
    return at, np.stack([u, np.cross(n, u), n], 1)


def clock(car):
    """A clock with hands, in the middle between the vents."""
    at, turn = _face_of(0.0, 0.737)
    lay = np.stack([turn[:, 0], turn[:, 2], -turn[:, 1]], 1)
    r = 0.0300
    car.add("cab", "chrome", lathe([(r + 0.0060, -0.004), (r + 0.0060, 0.0045), (r + 0.0045, 0.0070), (r + 0.0020, 0.0072), (r, 0.0050), (r - 0.0008, 0.0016)], 60).moved(at, lay))
    car.add("cab_text", "clock", kit.board(r * 2, r * 2, turn, at, r * 0.999, 0.0018))


def middle(car):
    for k, name in enumerate(("seat", "fan", "front", "warn", "rear", "air", "seat")):
        at, turn = _face_of((3 - k) * 0.0400, 0.6560)
        kit.key(car, "cab", at, turn, 0.0375, 0.0170, 0.0048, "chrome" if name == "warn" else "ink", 0.0026, SIGNS[name], 0.0042, "warm" if name == "warn" else "label")


# ------------------------------------------------------------ steering wheel

WHEEL = Steering(HUB, np.radians(23), 0.190)


def steering(car):
    WHEEL.rim(car, 0.0270, 0.0310, "wrap", "walnut", lambda a: np.abs(a) < 0.62, thumbs=0.08)

    def arms(p):
        x, y, z = p.T
        ax = soft_abs(x, 1e-3)
        r = np.hypot(x, y)
        # Two slim bars to each side with air between them, and one below
        lift = 0.20 * np.clip(ax - 0.05, 0, 1)
        tilt_ = np.abs(z + 0.020 - 0.16 * np.clip(ax - 0.07, 0, 1))
        d = np.full(len(x), 9.0)
        for c in (0.0175, -0.0215):
            d = np.minimum(d, smax(np.abs(y - c - lift * (1 if c > 0 else 0.15)) - 0.0078, tilt_ - 0.0070, 0.005))
        low = smax(smax(ax - 0.0150 - 0.10 * np.clip(-y - 0.06, 0, 1), np.abs(z + 0.020 - 0.14 * np.clip(-y - 0.07, 0, 1)) - 0.0075, 0.005), y + 0.03, 0.01)
        d = smin(d, low, 0.010)
        hold = smax(rrect(ax - 0.093, y - 0.0040 - 0.10 * (ax - 0.05), 0.024, 0.0290, 0.012), tilt_ - 0.0072, 0.005)
        d = smin(d, hold, 0.006)
        d = smax(d, r - WHEEL.r + 0.008, 0.004)
        return smin(d, smax(r - 0.060, np.abs(z + 0.045) - 0.030, 0.012), 0.02)

    keys = lambda p: np.where(p[:, 2] > -0.026, rrect(np.abs(p[:, 0]) - 0.093, p[:, 1] - 0.0040 - 0.10 * (np.abs(p[:, 0]) - 0.05), 0.0240, 0.0285, 0.012), 1.0)
    hub = lambda p: np.hypot(p[:, 0], p[:, 1]) - 0.0655
    kit.spokes(car, WHEEL, arms, (-0.195, -0.195, -0.08), (0.195, 0.075, 0.025), [keys, hub], lambda m: np.where(keys(m) < 0, "gloss", np.where(hub(m) < 0, "hard", "satin")))

    def pad(p):
        x, y, z = p.T
        r = np.hypot(x, y)
        return smax(smax(r - 0.0640, z - 0.010 + 1.7 * r**2, 0.012), -z - 0.03, 0.006)

    car.add("cab", "ink", WHEEL.put(solid(pad, (-0.08, -0.08, -0.035), (0.08, 0.08, 0.025), 0.0042)))
    a = np.linspace(0, 2 * np.pi, 70, endpoint=False)
    car.add("cab", "chrome", WHEEL.put(tube(np.column_stack([np.cos(a) * 0.0648, np.sin(a) * 0.0648, np.full(70, -0.0040)]), 0.0017, 7, True, up=(0, 0, 1))))
    for material, s in sign(0.052, 0.0030, back=False):
        car.add("cab_text", material, WHEEL.put(s.moved((0, 0.002, 0.0072))))
    for e in (1, -1):
        for row, names in ((0.0135, ("last", "next") if e < 0 else ("minus", "plus")), (-0.0095, ("talk", "list") if e < 0 else ("home", "car"))):
            for k, name in enumerate(names):
                x = (0.093 + 0.0112 * (k * 2 - 1)) * e
                y = 0.0060 + 0.10 * (abs(x) - 0.05) + row
                z = -0.020 + 0.16 * (abs(x) - 0.07) + 0.0072
                kit.key(car, "cab", WHEEL.hub + WHEEL.turn @ np.array([x, y, z]), WHEEL.turn, 0.0212, 0.0200, 0.0026, "hard", 0.0016, SIGNS[name], 0.0034)
    kit.column(car, WHEEL, "hard", bright="chrome", paddle="satin")


# ------------------------------------------------------------ front seats

LEAN = np.radians(23)
BACK = Leaning.back((0, 0.468, -0.085), LEAN)
SIT = Leaning.flat((0, 0.492, -0.010), np.radians(8))
PILLOW = 0.108


def _pillows(first, count):
    """Creases across the middle, one pillow after the other."""
    return tuple((lambda x, s, at=first + k * PILLOW: s - at, 0.0100, 0.046, True) for k in range(count))


cushion = Pad(
    SIT,
    flow((-0.15, 0.255), (0.1, 0.272), (0.45, 0.274)),
    (-0.160, lambda x: 0.425 - 0.45 * x**2),
    lambda x, s: flow((-0.2, 0.012), (0.0, 0.000), (0.2, 0.004), (0.45, 0.012))(s),
    lambda x, s: -0.140 + 0.10 * np.clip((s - 0.27) / 0.2, 0, 1) ** 2,
    middle=flow((-0.15, 0.165), (0.1, 0.176), (0.45, 0.190)),
    rise=flow((-0.15, 0.020), (0.1, 0.030), (0.3, 0.018), (0.45, 0.004)),
    folds=_pillows(-0.045, 4),
    crown=0.004,
    skirt=-0.056,
    edge=(0.060, 0.080, 0.03),
)
rest = Pad(
    BACK,
    flow((-0.1, 0.238), (0.08, 0.268), (0.26, 0.274), (0.46, 0.252), (0.68, 0.205)),
    (-0.075, lambda x: 0.668 - 0.8 * np.abs(x) ** 2.6),
    lambda x, s: flow((-0.1, 0.044), (0.05, 0.056), (0.17, 0.068), (0.36, 0.056), (0.68, 0.036))(s),
    lambda x, s: -0.068 + 0.25 * np.clip(np.abs(x) - 0.11, 0, 1) ** 1.5 + 0.030 * step(s, 0.42, 0.70),
    middle=flow((-0.1, 0.152), (0.1, 0.168), (0.35, 0.182), (0.6, 0.166)),
    rise=flow((-0.1, 0.014), (0.08, 0.034), (0.28, 0.036), (0.48, 0.014), (0.62, 0.002)),
    folds=_pillows(0.055, 5),
    crown=0.004,
    skirt=-0.014,
    edge=(0.060, 0.065, 0.03),
)
HIDE = {"middle": "creamsoft", "side": "cream", "rear": "ink"}


def _cushion_on_top(car, group, frame, x, s, half, tall, material="cream"):
    """A loose cushion that hangs over a head rest."""
    f, lo, hi = kit.pillow(frame, (x, s, 0.066), half, tall, 0.030, 0.0, (3.2, 2.8), 0.5)
    car.add(group, material, solid(f, lo, hi, 0.0066))


def front_seat():
    """One front seat around x = 0, as the one on the left: its outside is at +x."""
    car = Car()
    put(car, "s", cushion.sheets(), None, HIDE | {"rear": "cream"})
    put(car, "s", rest.sheets(), None, HIDE)
    f, lo, hi = kit.pillow(BACK, (0, 0.768, 0.014), 0.142, 0.080, 0.046, 0.04, (4.2, 3.4), 0.6, seam=-0.014)
    car.add("s", "cream", solid(f, lo, hi, 0.0066))
    kit.posts(car, "s", BACK, 0.055, 0.620, 0.725, 0.002)
    for e in (1, -1):
        for pad, span in ((cushion, (-0.10, 0.36)), (rest, (-0.01, 0.58))):
            p, _ = pad.seam_line(np.linspace(*span, 60), e, 0.0)
            car.add("s", "piping", tube(p, 0.0026, 7))
    side = rounded([(-0.210, 0.285), (0.330, 0.295), (0.375, 0.380), (0.20, 0.412), (-0.02, 0.415), (-0.110, 0.485), (-0.200, 0.500), (-0.225, 0.36)], [0.02, 0.03, 0.03, 0.1, 0.06, 0.03, 0.03, 0.03], 7)
    car.add("s", "ink", fix(plate(side, 0.024, 0.009, 3, lambda p: np.column_stack([0.252 + p[:, 2], p[:, 1], p[:, 0]]))))
    car.add("s", "ink", fix(plate(side, 0.020, 0.008, 3, lambda p: np.column_stack([-0.252 - p[:, 2], p[:, 1], p[:, 0]]))))
    line = np.array([(0.2765, 0.392 - 0.06 * (t - 0.5) ** 2, 0.345 - 0.50 * t) for t in np.linspace(0, 1, 16)])
    car.add("s", "chrome", sweep(line, slab(0.0065, 0.004, 0.0014, 2), (1, 0, 0), angle=50))
    for x in (-0.20, 0.20):
        car.add("s", "steel_dark", block((x, 0.277, 0.10), (0.045, 0.020, 0.62), 0.004))
        car.add("s", "hard", block((x, 0.33, 0.08), (0.03, 0.10, 0.42), 0.006))
    # The back: a folding table of walnut over a pocket
    turn = np.stack([[-1.0, 0, 0], BACK.up, -BACK.out], 1)
    base = strike(rest.solid, BACK.point(0.0, 0.40, -0.3)[None], [BACK.out])[0]
    o = rounded([(-0.165, -0.115), (0.165, -0.115), (0.155, 0.095), (-0.155, 0.095)], 0.030, 8)
    car.add("s", "ink", fix(plate(o * 1.07, 0.014, 0.005, 3).moved(base - turn[:, 2] * 0.006, turn)))
    car.add("s", "chrome", fix(plate(o * 1.012, 0.0165, 0.002, 2).moved(base - turn[:, 2] * 0.006, turn)))
    car.add("s", "walnut", fix(plate(o * 0.985, 0.0185, 0.0025, 3).moved(base - turn[:, 2] * 0.006, turn)))
    car.add("s", "chrome", fix(block((0, 0, 0), (0.046, 0.010, 0.010), 0.004, 3).moved(base + turn[:, 2] * 0.014 + turn[:, 1] * 0.078, turn)))
    rows = []
    for s in np.linspace(0.02, 0.24, 7):
        x = np.linspace(-0.185, 0.185, 11)
        q = strike(rest.solid, BACK.point(x, np.full(11, s), np.full(11, -0.3)), [BACK.out])
        rows.append(q - BACK.out * (0.0035 + 0.014 * (s - 0.02) / 0.22 * (1 - (x / 0.19) ** 4))[:, None])
    s = strip(np.array(rows), angle=70)
    car.add("s", "ink", s, s.turned())
    car.add("s", "piping", tube(rows[-1], 0.0042, 8))
    return car


# ------------------------------------------------------------ the back: two armchairs with a long arm rest between them

REAR_X = 0.445
REAR = Leaning.back((0, 0.505, -1.140), np.radians(29))
REAR_SIT = Leaning.flat((0, 0.512, -1.030), np.radians(10))


def _armchair():
    move = lambda f: Leaning(f.at + [REAR_X, 0, 0], f.up, f.out)
    sit = Pad(move(REAR_SIT), flow((-0.2, 0.262), (0.45, 0.266)), (-0.14, 0.470), lambda x, s: flow((-0.2, 0.014), (0.05, 0.000), (0.25, 0.008), (0.5, 0.016))(s), lambda x, s: 0 * s - 0.160, middle=0.178, rise=flow((-0.1, 0.026), (0.2, 0.026), (0.45, 0.006)), over=0.065, folds=_pillows(-0.035, 5), crown=0.004, edge=(0.045, 0.085, 0.02))
    back = Pad(move(REAR), flow((0.0, 0.262), (0.35, 0.262), (0.66, 0.236)), (-0.07, 0.640), lambda x, s: flow((-0.1, 0.066), (0.15, 0.080), (0.38, 0.064), (0.66, 0.046))(s), lambda x, s: 0 * s - 0.045, middle=flow((0.0, 0.178), (0.4, 0.178), (0.65, 0.158)), rise=flow((-0.1, 0.024), (0.3, 0.032), (0.55, 0.010), (0.65, 0.0)), over=0.065, folds=_pillows(0.060, 5), crown=0.004, edge=(0.045, 0.060, 0.02))
    return sit, back


def seats(car):
    one = front_seat()
    for (_, m), sheets in one.parts.items():
        car.add("trim", m, *[s.moved((SEAT, 0, 0)) for s in sheets])
    loose = Car()
    _cushion_on_top(loose, "s", BACK, 0.0, 0.765, 0.128, 0.060)
    car.add("trim", "cream", *[s.moved((SEAT, 0, 0)) for s in loose.parts[("s", "cream")]])
    sit, back = _armchair()
    put(car, "trim", sit.sheets(), None, HIDE | {"rear": "cream"})
    put(car, "trim", back.sheets(), None, HIDE | {"rear": "cream"})
    for pad, e, span in ((sit, 1, (-0.04, 0.40)), (sit, -1, (-0.04, 0.40)), (back, 1, (0.02, 0.56)), (back, -1, (0.02, 0.56))):
        p, _ = pad.seam_line(np.linspace(*span, 60), e, 0.0)
        car.add("trim", "piping", tube(p, 0.0026, 7))
    car.add("trim", "ink", block((0.355, 0.380, -0.870), (0.710, 0.150, 0.600), 0.03, 3))
    frame = Leaning(REAR.at + [REAR_X, 0, 0], REAR.up, REAR.out)
    f, lo, hi = kit.pillow(frame, (0, 0.706, 0.016), 0.145, 0.076, 0.044, 0.03, (4.2, 3.4), 0.6)
    car.add("trim", "cream", solid(f, lo, hi, 0.0068))
    kit.posts(car, "trim", frame, 0.050, 0.590, 0.680, 0.004, 0.005)
    _cushion_on_top(car, "trim", frame, 0.0, 0.700, 0.132, 0.064)
    # Behind the arm rest the back goes on
    wide = Pad(Leaning(REAR.at, REAR.up, REAR.out), 0.190, (0.16, 0.620), lambda x, s: 0 * s + 0.034, lambda x, s: 0 * s - 0.045, middle=0.118, rise=0.004, over=0.05, folds=(), edge=(0.030, 0.045, 0.02))
    put(car, "cab", wide.sheets(), None, HIDE | {"rear": "cream"})
    # The outer sides, up to the door
    car.add("trim", "cream", fix(block((0, 0, 0), (0.090, 0.62, 0.11), 0.030, 3).moved(REAR.point(0.742, 0.27, -0.010), np.stack([[1.0, 0, 0], REAR.up, REAR.out], 1))))
    long_rest(car)


def rest_solid(p):
    x, y, z = p.T
    top = flow((-1.35, 0.700), (-1.05, 0.700, 0.05), (-0.98, 0.696, 0.05), (-0.94, 0.676, 0.04), (-0.60, 0.664))(z)
    d = smax(soft_abs(x, 1e-3) - 0.176, y - top + 0.4 * x**2, 0.026)
    d = smax(smax(d, -1.38 - z, 0.02), z + 0.560 - 0.10 * (0.66 - y), 0.035)
    d = smax(d, 0.30 - y, 0.02)
    for cx in (0.048, -0.048):
        d = smax(d, -smax(np.hypot(x - cx, z + 0.655) - 0.0375, 0.590 - y, 0.005), 0.003)
    return d + dent(_rest_line(p), 0.0040, 0.0036)


_rest_line = lambda p: np.where(p[:, 1] > 0.63, p[:, 2] + 0.955, 1.0)


def long_rest(car, h=0.0066):
    low = lambda p: 0.305 - p[:, 1]
    wood = lambda p: np.where(p[:, 2] > -0.955, smax(smax(np.abs(p[:, 0]) - 0.152, 0.640 - p[:, 1], 0.003), p[:, 2] + 0.585, 0.03), 1.0)
    hole = lambda p: np.min([np.maximum(np.hypot(p[:, 0] - c, p[:, 2] + 0.655) - 0.0380, p[:, 1] - 0.6600) for c in (0.048, -0.048)], 0)

    def label(m):
        out = np.full(len(m), "cream", dtype="U8")
        out[wood(m) < 0] = "walnut"
        out[hole(m) < 0] = "deep"
        out[low(m) > 0] = ""
        return out

    put(car, "cab", zones(rest_solid, (-0.20, 0.29, -1.40), (0.20, 0.73, -0.52), h, [low, _rest_line, wood, hole], label, 0.8))
    for c in (0.048, -0.048):
        a = np.linspace(0, 2 * np.pi, 44, endpoint=False)
        p = np.column_stack([c + np.cos(a) * 0.0390, np.full(44, 0.9), -0.655 + np.sin(a) * 0.0390])
        car.add("cab", "chrome", tube(strike(rest_solid, p, [[0, -1, 0]]) + [0, 0.0006, 0], 0.0019, 7, True))
    at = strike(rest_solid, [[0, 0.9, -0.825]], [[0, -1, 0]])[0]
    n = gradient(rest_solid, at[None])[0]
    lay = np.stack([[-1.0, 0, 0], np.cross(n, [-1.0, 0, 0]), n], 1)
    kit.display(car, at + n * 0.0050, lay, 0.158, 0.094, "remote", 0.006, 0.007, 0.010, "chrome")


def belts(car):
    kit.front_belt(car, (0.722, 1.170, -0.140), (0.775, 0.320, -0.060))
    kit.buckle(car, "trim", (0.132, 0.560, -0.070), (0.05, 1, 0.12))
    kit.buckle(car, "trim", (0.186, 0.575, -1.055), (0.0, 1, 0.55), 0.05)
    a, b = REAR.point(0.655, 0.600, 0.050), REAR.point(0.620, 0.12, 0.118)
    kit.strap(car, "trim", [REAR.point(0.665, 0.650, -0.02), a, (a + b) / 2 + REAR.out * 0.012, b, REAR.point(0.690, -0.02, 0.095)], REAR.out)


# ------------------------------------------------------------ between the front seats

console_top = flow((-0.56, 0.606), (-0.16, 0.612, 0.05), (-0.105, 0.608, 0.03), (-0.080, 0.584, 0.03), (0.12, 0.572), (0.28, 0.588), (0.40, 0.628), (0.50, 0.70))


def console_solid(p):
    x, y, z = p.T
    half = 0.134 + 0.030 * step(z, 0.12, 0.50) + 0.05 * np.clip(0.50 - y, 0, 0.25)
    d = smax(soft_abs(x, 1e-3) - half, y - console_top(z) + 0.45 * x**2, 0.028)
    d = smax(smax(d, -0.565 - z - 0.25 * (y - 0.45), 0.03), z - 0.62, 0.01)
    return d + dent(_lids(p), 0.0050, 0.0040)


def _lids(p):
    """The line between the two lids that open like doors."""
    return np.where((p[:, 2] < -0.120) & (p[:, 1] > 0.53), np.abs(p[:, 0]), 1.0)


def console(car, h=0.0064):
    low = lambda p: 0.262 - p[:, 1]
    cap = lambda p: np.where(p[:, 2] < 0.05, np.maximum(0.553 - p[:, 1], p[:, 2] + 0.094), 1.0)
    wood = lambda p: np.where((p[:, 1] > console_top(p[:, 2]) - 0.030 - 0.45 * p[:, 0] ** 2) & (p[:, 2] > -0.090), np.abs(p[:, 0]) - 0.122 - 0.030 * step(p[:, 2], 0.12, 0.50), 1.0)
    mid = lambda p: np.where((p[:, 2] < -0.094) & (p[:, 1] > 0.55), p[:, 0], 1.0)

    def label(m):
        out = np.full(len(m), "cream", dtype="U8")
        out[(wood(m) < 0) & (cap(m) > 0)] = "walnut"
        out[low(m) > 0] = ""
        return out

    put(car, "cab", zones(console_solid, (-0.19, 0.25, -0.60), (0.19, 0.72, 0.63), h, [low, cap, wood, mid], label, 0.8))
    down = lambda x, z: strike(console_solid, np.column_stack(np.broadcast_arrays(np.atleast_1d(x), 0.9, np.atleast_1d(z))).astype(float), [[0, -1, 0]])
    for e in (1, -1):
        z = np.linspace(-0.13, -0.53, 40)
        p = down(np.full(40, e * 0.0085), z)
        car.add("cab", "stitch", stitch(p, gradient(console_solid, p)))
    x = np.linspace(-0.118, 0.118, 24)
    p = down(x, np.full(24, -0.0915))
    car.add("cab", "chrome", sweep(p + [0, 0.0006, 0], slab(0.0062, 0.0050, 0.0016, 3), (0, 1, 0), angle=50))
    # A round control of cut glass, a short bar for the gears, and keys
    z0 = 0.085
    at = down(0.0, z0)[0]
    n = gradient(console_solid, at[None])[0]
    lay = stand(n)
    car.add("cab", "chrome", lathe([(0.0330, -0.004), (0.0330, 0.0030), (0.0315, 0.0045), (0.0280, 0.0045)], 56).moved(at, lay))
    sides = 20
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    rows = [np.column_stack([np.sin(a + t) * r, np.full(sides, y), np.cos(a + t) * r]) for r, y, t in ((0.0265, 0.004, 0), (0.0275, 0.012, np.pi / sides), (0.0255, 0.0215, 0), (0.0215, 0.0250, np.pi / sides))]
    s = strip(np.array(rows), True, 8)
    car.add("cab", "crystal", turned_to(s, s.p * [1, 0, 1]).moved(at, lay))
    car.add("cab", "chrome", lathe([(0.0220, 0.0240), (0.0215, 0.0262), (0.0200, 0.0268), (1e-4, 0.0262)], 40).moved(at, lay))
    at = down(0.0, 0.195)[0]
    n = gradient(console_solid, at[None])[0]
    turn = np.stack([[-1.0, 0, 0], np.cross(n, [-1.0, 0, 0]), n], 1)
    car.add("cab", "gloss", fix(plate(rounded([(-0.020, -0.046), (0.020, -0.046), (0.020, 0.046), (-0.020, 0.046)], 0.018, 8), 0.0030, 0.001).moved(at, turn)))
    car.add("cab", "chrome", fix(block((0, 0, 0), (0.026, 0.036, 0.024), 0.008, 4).moved(at + n * 0.013, turn)))
    for e in (1, -1):
        for k, name in enumerate((("park", "car"), ("up", "down"))[e > 0]):
            at = down(0.066 * e, 0.170 + 0.044 * k)[0]
            m = gradient(console_solid, at[None])[0]
            t = np.stack([np.cross([0, 1.0, 0], m) * 0 + [-1.0, 0, 0], np.cross(m, [-1.0, 0, 0]), m], 1)
            kit.key(car, "cab", at + m * 0.0004, t, 0.0380, 0.0300, 0.0040, "gloss", 0.0024, SIGNS[name], 0.0050)
    at = down(0.078, 0.090)[0]
    m = gradient(console_solid, at[None])[0]
    lay = stand(m)
    car.add("cab", "chrome", lathe([(0.0175, -0.002), (0.0175, 0.0042), (0.0160, 0.0056), (0.0150, 0.0044)], 36).moved(at, lay))
    car.add("cab", "gloss", lathe([(0.0151, 0.0), (0.0151, 0.0046), (0.0140, 0.0054), (1e-4, 0.0050)], 36).moved(at, lay))
    t = np.stack([[-1.0, 0, 0], np.cross(m, [-1.0, 0, 0]), m], 1)
    for path in SIGNS["power"]:
        car.add("cab_text", "label", kit.ribbon(np.array(path) * 0.0058, 0.0009, 0.0059).moved(at, t))
    # The lid over the cups: a line in the wood and a small handle
    o = rounded([(-0.098, 0.262), (0.098, 0.262), (0.104, 0.392), (-0.104, 0.392)], 0.014, 6)
    ring = evenly(np.column_stack([o[:, 0], np.zeros(len(o)), o[:, 1]]), 0.012, True)
    ring = down(ring[:, 0], ring[:, 2])
    car.add("cab", "gap", sweep(ring, slab(0.0022, 0.0009, 0.0002, 1), gradient(console_solid, ring), True, 40))
    p = down(np.linspace(-0.030, 0.030, 8), np.full(8, 0.278))
    car.add("cab", "chrome", sweep(p + [0, 0.0025, 0], slab(0.0090, 0.0070, 0.0028, 3), (0, 1, 0), angle=50))
    # Air, warmth and sockets for the back
    zb = float(strike(console_solid, [[0.0, 0.50, -0.95]], [[0, 0, 1]])[0][2])
    for e in (1, -1):
        car.add("cab", "deep", fix(block((0.058 * e, 0.505, zb + 0.001), (0.092, 0.060, 0.006), 0.002)))
        air_back(car, 0.058 * e, 0.505, 0.088, 0.056, zb - 0.0035)
    zb = float(strike(console_solid, [[0.0, 0.420, -0.95]], [[0, 0, 1]])[0][2])
    car.add("cab", "gloss", fix(block((0, 0.420, zb), (0.150, 0.048, 0.008), 0.003)))
    for e in (1, -1):
        turn = np.stack([[-1.0, 0, 0], [0, 1.0, 0], [0, 0, -1.0]], 1)
        kit.knob(car, np.array([0.046 * e, 0.420, zb - 0.004]), turn, 0.0135, 0.0130, 30, "gloss", "chrome", None)


def air_back(car, cx, cy, w, h, z):
    """The same vent, for the people at the back."""
    one = Car()
    air(one, 0.0, 0.0, w, h, 0.0, 0.0)
    for (group, m), sheets in one.parts.items():
        car.add(group, m, *[s.moved((cx, cy, z)) for s in sheets])


def pedals(car):
    kit.pedals(car, True, (0, 0, 0.065))


STEPS = (roof, dash, seats, doors, console, floor, steering, belts, pedals)
