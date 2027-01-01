"""Everything of the GT that can be seen from outside."""

from __future__ import annotations

import numpy as np

import body
import shell
from badge import sign
from carkit import parts
from carkit.field import capsule, rounded
from carkit.form import rbox, smax, smin, step
from carkit.mesh import Car, block, lathe, rolled, sweep
from carkit.panels import not_middle, offset, pick
from carkit.parts import along_edge, bead, slab

on = shell.on


def panels(car: Car, h):
    found = shell.panels(h)
    for name in shell.PAINT:
        car.add("body", "paint", rolled(found[name], 0.0022, 0.012, keep=not_middle))
    # Dark behind the gaps
    flat = found["all"]
    middle = flat.p[flat.t].mean(1)
    open_ = np.stack([shell.CUTS[k](middle) < 0.012 for k in ("windows", "windscreen", "backlight", "grille", "mouth", "curtain", "vent", "headlamp", "taillamp", "plate")]).any(0)
    near = np.stack([np.abs(shell.CUTS[k](middle)) < 0.03 for k in shell.JOINTS]).any(0)
    car.add("body", "gap", offset(pick(flat.p, flat.n, flat.t, near & ~open_), -0.0135))

    # ------------------------------------------------ glass
    tab = lambda q: smax(np.abs(q[:, 0]) - 0.100, 1.188 - q[:, 1], 0.03)
    wide = lambda q: 0.038 + 0.040 * step(-q[:, 1], -0.965, -0.925) + 0.05 * step(-tab(q), -0.01, 0.01)
    parts.glazing(car, found["windscreen"], body.skin, shell.CUTS["windscreen"], wide)
    parts.glazing(car, found["backlight"], body.skin, shell.CUTS["backlight"], lambda q: 0.032 + 0.03 * step(-q[:, 1], -1.075, -1.035), glass="tint")
    for name, glass in (("glass_f", "glass"), ("glass_c", "tint")):
        car.add("body", glass, offset(found[name], -0.0050))
        along_edge(car, found[name], "rubber", bead(0.009, 0.007), lift=-0.0026)
    car.add("body", "gloss", rolled(offset(found["pillar_b"], -0.0012), 0.001, 0.004))
    # A dark frame around the side windows, and a bright blade along their foot
    edge = shell.WINDOWS
    line = parts.evenly(on.side(edge[:, 0], edge[:, 1]), 0.020, True)
    line = on.side(line[:, 2], line[:, 1])
    n = on.facing(line)
    car.add("body", "gloss", sweep(line + n * 0.0004, slab(0.0085, 0.0046, 0.0016), n, True, 50))
    z = np.linspace(0.600, -1.300, 70)
    line = on.side(z, shell.belt(z) - 0.0085)
    n = on.facing(line)
    car.add("body", "satin", sweep(line + n * 0.0010, slab(0.0075, 0.0048, 0.0018, 3), n, angle=50, scale=step(np.minimum(np.linspace(0, 1, 70), np.linspace(1, 0, 70)), -0.02, 0.08)))

    # ------------------------------------------------ black parts
    for name in ("front_black", "back_black", "sill_black", "cowl"):
        car.add("body", "plastic" if name == "cowl" else "gloss", rolled(offset(found[name], -0.0008), 0.0015, 0.01, keep=not_middle))
    return found


# ------------------------------------------------------------ the face: lines that fan out from the middle like a feather


def _quill(k, s):
    """The height of each line, from the sign in the middle round to the corner."""
    return 0.5985 + (0.0080 + 0.0130 * k) * step(s, 0.02, 0.62) + 0.0745 * np.maximum(s - 0.60, 0) * (0.82 + 0.10 * k)


def visor(car, found):
    s = found["grille"]
    parts.recess(car, s, "gloss", 0.052, (0, 0, -1), "gap", 0.003)
    along_edge(car, s, "gloss", slab(0.0070, 0.0060, 0.0018), lift=0.0002, into=0.0026)
    for k in range(3):
        q = np.linspace(0.075, 0.592, 34)
        line = on.front(q, _quill(k, q)) - [0, 0, 0.0120]
        car.add("body", "satin", sweep(line, slab(0.0026, 0.0150, 0.0009, 2), (0, 0, 1), angle=50))
    for y in (0.5525, 0.5650, 0.5775):
        q = np.linspace(0, 0.588, 30)
        line = on.front(q, np.full(30, y)) - [0, 0, 0.0240]
        car.add("body", "grille", sweep(line, slab(0.0040, 0.0180, 0.0012, 2), (0, 0, 1), angle=45, capped=False))
    at = on.front([0.0], [0.5915])[0]
    o = rounded([(-0.075, -0.044), (0.075, -0.044), (0.064, 0.044), (-0.064, 0.044)], 0.020, 8)
    from carkit.mesh import plate

    car.add("single", "gloss", plate(o, 0.012, 0.003, 3).moved(at - [0, 0, 0.016], parts.frame_of((0, 0, 1))))
    for material, s_ in sign(0.088):
        car.add("single", material, s_.moved(at + [0, 0.004, -0.0045], parts.frame_of((0, 0, 1))))


def mouth(car, found):
    s = found["mouth"]
    parts.recess(car, s, "gloss", 0.070, (0, 0, -1), "gap", 0.006)
    for y in np.linspace(0.232, 0.328, 5):
        x = np.linspace(0, 0.55, 34)
        x = x[shell.within(np.column_stack([x, np.full(34, y)]), shell.MOUTH) < 0.002]
        line = on.front(x, np.full(len(x), y)) - [0, 0, 0.026]
        car.add("body", "grille", sweep(line, rounded([(-0.0036, -0.014), (0.0036, -0.014), (0.0022, 0.012), (-0.0022, 0.012)], 0.0016, 3), (0, 0, 1), angle=45, capped=False))
    for x in np.linspace(0.075, 0.45, 6):
        line = on.front(np.full(6, x), np.linspace(0.212, 0.346, 6)) - [0, 0, 0.044]
        car.add("body", "grille", sweep(line, slab(0.004, 0.016, 0.001, 2), (0, 0, 1), angle=45))
    z = on.front([0.0], [0.278])[0][2]
    car.add("single", "gloss", block((0, 0.278, z - 0.020), (0.100, 0.072, 0.014), 0.006, 3))
    s = found["curtain"]
    parts.recess(car, s, "gloss", 0.080, (-0.45, 0, -0.9), "gap", 0.005)
    for k in range(3):
        q = np.linspace(0.705 - 0.030 * k, 0.962 - 0.016 * k, 18)
        line = on.corner(q, 0.352 - 0.046 * k + 0.22 * (q - 0.70))
        m = on.facing(line)
        car.add("body", "satin" if k == 0 else "grille", sweep(line - m * 0.018, slab(0.0040, 0.0200, 0.0014, 2), m, angle=45))
    # The blade under the nose
    q = np.linspace(0, 0.940, 64)
    line = on.corner(q, np.full(64, 0.1630) + 0.010 * step(q, 0.5, 1.0))
    m = on.facing(line)
    line[0, 0] = 0
    car.add("body", "gloss", sweep(line + m * 0.010, rounded([(-0.0060, -0.012), (0.0060, -0.012), (0.0026, 0.018), (-0.0026, 0.018)], 0.002, 3), m, angle=50, capped=False, scale=1 - 0.75 * step(q, 0.78, 0.94)))
    at = on.front([0.0], [0.443])[0]
    parts.number_plate(car, at + [0, 0, 0.006], (0, 0.03, 1))


def headlamp(car, found):
    s = found["headlamp"]
    inward = np.array([-0.22, 0.0, -0.975])
    car.add("body", "lamp_clear", rolled(offset(s, -0.0010), 0.0018, 0.006))
    parts.recess(car, s, "lamp_dark", 0.050, inward, "lamp_dark", 0.002)
    for k, (a, b) in enumerate(((0.614, 0.968), (0.616, 1.042), (0.618, 1.098))):
        q = np.linspace(a, b, 34)
        line = on.corner(q, _quill(k, q))
        n = on.facing(line)
        size = 1 - 0.55 * np.linspace(0, 1, 34) ** 2
        car.add("body", "drl", sweep(line - n * 0.0100, slab(0.0066, 0.0060, 0.0018), n, angle=60, scale=size))
        car.add("body", "chrome", sweep(line - n * 0.0150, slab(0.0104, 0.0050, 0.0012, 2), n, angle=45, scale=size))
    for q in (0.668, 0.738, 0.808):
        at = on.corner(q, 0.5725 + 0.055 * (q - 0.66))[0] + inward * 0.018
        parts.cube_lens(car, at, (0.20, 0.0, 1), 0.056, 0.030, cells=1, up=(0.05, 1, 0))


def taillamp(car, found):
    inward = np.array([-0.18, 0.0, 0.98])
    for name in ("taillamp", "taillamp_g"):
        s = found[name]
        car.add("body", "lamp_red", rolled(offset(s, 0.0006), 0.0018, 0.008))
        parts.recess(car, s, "lamp_back", 0.036, inward, "lamp_back", 0.002)
    for k, end in enumerate((0.930, 1.010, 1.070)):
        q = np.linspace(0.412, end, 60)
        y = 0.7310 + 0.0155 * k + (0.030 + 0.020 * k) * np.clip((q - 0.41) / 0.66, 0, 1) ** 1.2
        line = on.corner(q, y, True)
        gap = np.abs(np.abs(line[:, 0]) - shell.lid_x(line[:, 2])) < 0.0075
        for run in np.split(np.arange(60), np.flatnonzero(np.diff(gap.astype(int))) + 1):
            if len(run) < 3 or gap[run[0]]:
                continue
            n = on.facing(line[run])
            white = k == 0 and q[run[-1]] < 0.75
            parts.light_bar(car, line[run] - n * 0.0100, n, "lamp_white" if white else "lamp_lit", 0.0074, 0.0070, "lamp_back", r=0.0022, rim=0.0024)


# ------------------------------------------------------------ on the sides


def sides(car, found):
    s = found["vent"]
    parts.recess(car, s, "gloss", 0.055, (-0.75, 0, -0.66), "gap", 0.004)
    for k in range(4):
        y = np.linspace(0.462 + 0.046 * k, 0.480 + 0.046 * k, 2)
        z = np.array([1.045, 0.972]) + 0.10 * (0.046 * k)
        line = on.side(z, y[::-1]) - [0.020, 0, 0]
        car.add("body", "grille", sweep(np.linspace(line[0], line[1], 5), slab(0.0040, 0.0200, 0.0012, 2), (1, 0, 0), angle=45))
    y = np.linspace(0.440, 0.668, 20)
    z = np.interp(y, [0.430, 0.470, 0.668], [0.976, 0.9625, 0.9870]) + 0.0040
    line = on.side(z, y)
    n = on.facing(line)
    car.add("body", "satin", sweep(line + n * 0.0030, slab(0.0062, 0.0130, 0.0024, 3), n, angle=50))
    for at, y0 in body.HANDLES:
        z = np.linspace(at + 0.104, at - 0.098, 40)
        ends = on.side(np.array([at + 0.122, at - 0.116]), np.full(2, y0))
        k = (z - z[0]) / (z[-1] - z[0])
        base = ends[0] + (ends[1] - ends[0]) * k[:, None]
        edge = np.minimum(k, 1 - k)
        line = np.column_stack([base[:, 0] + 0.0075 * step(edge, -0.02, 0.14) - 0.003, np.full(40, y0), z])
        car.add("body", "satin", sweep(line, rounded([(-0.0085, -0.0036), (0.0085, -0.0036), (0.0072, 0.0036), (-0.0072, 0.0036)], 0.0028, 5), [1, 0, 0], angle=70, scale=0.70 + 0.30 * step(edge, 0, 0.14)))


def mirrors(car):
    c = np.array([1.006, 1.002, 0.480])

    def cap(q):
        x, y, z = q.T
        y = y + 0.10 * x
        r = ((np.abs(x + 0.16 * z) / 0.112) ** 2.6 + (np.abs(y) / (0.0610 - 0.07 * x)) ** 2.5 + (np.abs(z) / 0.112) ** 2.1) ** (1 / 2.4)
        d = smax((r - 1) * 0.060, -z - 0.042, 0.012)
        hollow = smax(smax(np.abs(x) - 0.096, np.abs(y) - 0.047, 0.05), -z - 0.060, 0.01)
        return smax(d, -smax(hollow, z + 0.026, 0.004), 0.005)

    foot = lambda p: smin(smin(capsule(p, (0.865, 0.905, 0.500), (0.935, 0.930, 0.492), 0.0115), capsule(p, (0.935, 0.930, 0.492), (0.985, 0.962, 0.486), 0.0125), 0.02), rbox(p[:, 0] - 0.868, p[:, 1] - 0.904, p[:, 2] - 0.500, 0.018, 0.0095, 0.050, 0.009), 0.018)
    glass = rounded([(-0.092, -0.040), (0.088, -0.046), (0.094, 0.030), (-0.090, 0.044)], [0.022, 0.030, 0.030, 0.022], 8)
    line = lambda q: q[:, 1] + 0.022 + 0.10 * q[:, 0] - 0.05 * q[:, 2]
    parts.mirror(car, c, cap, (foot, (0.83, 0.87, 0.43), (1.02, 1.00, 0.57)), glass, (-0.14, -0.09, -0.06), (0.14, 0.09, 0.13), split_=line, signal=(np.linspace(-0.02, 0.094, 22), -0.006, -0.10))


# ------------------------------------------------------------ on top and at the back


def top(car):
    parts.fin(car, on, -0.84, 0.115, 0.030, 0.015, "gloss")
    # Warm air leaves the bonnet through two sets of slats
    for k in range(4):
        x = np.linspace(0.255 + 0.006 * k, 0.420 - 0.010 * k, 14)
        z = 1.300 - 0.045 * k - 0.16 * (x - 0.25)
        line = on.top(x, z)
        n = on.facing(line)
        car.add("body", "gap", sweep(line + n * 0.0002, slab(0.0170, 0.0008, 0.0003, 1), n, angle=40))
        car.add("body", "gloss", sweep(line + n * 0.0016 + [0, 0, 0.0075], slab(0.0060, 0.0040, 0.0014, 2), n, angle=50))
    at = lambda x: 0.690 - 0.24 * x**2
    parts.wiper(car, on, 0.600, 0.005, at, (0.455, 0.792 - 0.24 * 0.455**2), 0.014)
    parts.wiper(car, on, -0.070, -0.590, at, (-0.145, 0.790), 0.014)
    x = np.linspace(0, 0.120, 8)
    line = on.top(x, -1.088 - 0.10 * x**2)
    n = on.facing(line)
    car.add("body", "lamp_red", sweep(line - n * 0.012, slab(0.0080, 0.004, 0.0012), n, angle=60, capped=False))


def back(car, found):
    s = found["plate"]
    parts.recess(car, s, "gloss", 0.020, (0, -0.1, 1), "gloss", 0.004)
    at = on.back([0.0], [0.576])[0]
    n = on.facing(at)[0]
    parts.number_plate(car, at - n * 0.012, n)
    p = on.back([0.11], [0.636])[0]
    car.add("body", "lamp_milk", block(p + [0, 0, 0.008], (0.042, 0.005, 0.012), 0.002))
    p = on.back([0.0], [0.6560])[0]
    car.add("single", "gloss", lathe([(0.008, -0.01), (0.008, 0.004), (0.006, 0.007), (1e-4, 0.0075)], 20).moved(p, parts.stand((0, -0.2, -1))))
    q = np.linspace(0.640, 0.820, 14)
    line = on.corner(q, 0.480, True)
    m = on.facing(line)
    car.add("body", "lamp_red", sweep(line + m * 0.0005, slab(0.010, 0.006, 0.002), m, angle=50))
    # Fins that guide the air out from under the car
    for x in (0.0, 0.110, 0.220, 0.330):
        y = np.linspace(0.160, 0.372, 12)
        fl = on.back(np.full(12, x), y)
        m = on.facing(fl)
        car.add("body" if x else "single", "gloss", sweep(fl, rounded([(-0.0045, -0.006), (0.0045, -0.006), (0.0020, 0.026), (-0.0020, 0.026)], 0.001, 2), m, angle=50, scale=0.45 + 0.55 * np.linspace(1, 0, 12)))
    for x, r in ((0.475, 0.0480), (0.590, 0.0480)):
        z = on.back([x], [0.262])[0][2]
        parts.exhaust(car, (x, 0.262, z - 0.006 - 0.02 * (x - 0.45)), r, r * 0.92, 0.30, 2.0, bright="chrome", wall_=0.0060)


def sensors(car):
    """Small round eyes for parking."""
    for spots, e in ((((0.34, 0.420), (0.610, 0.455)), 1), (((0.34, 0.452), (0.66, 0.560)), -1)):
        for x, y in spots:
            p = (on.front if e > 0 else on.back)([x], [y])[0]
            n = on.facing(p)[0]
            car.add("body", "gap", lathe([(0.0112, -0.002), (0.0112, 0.0002), (0.0098, 0.0002)], 24).moved(p, parts.stand(n)))
            car.add("body", "paint", lathe([(0.0097, -0.002), (0.0097, 0.0004), (0.0085, 0.0008), (1e-4, 0.0010)], 24).moved(p, parts.stand(n)))


def names(car):
    at = on.back([0.0], [0.8480])[0]
    n = on.facing(at)[0]
    for material, s in sign(0.080):
        car.add("single", material, s.moved(at - n * 0.0006, parts.frame_of(n)))
    s, wide = parts.letters("VANTELLO", 0.0220, 0.0250, 0.13)
    car.add("single", "chrome", parts.lay_on(s, on, wide / 2, 0.7430))
    s, wide = parts.letters("GT", 0.0240, 0.0060, 0.15)
    car.add("single", "chrome", parts.lay_on(s, on, 0.560, 0.6050))


def flap(car):
    """The round lid of the tank on one hip."""
    a = np.linspace(0, 2 * np.pi, 60, endpoint=False)
    for r, w in ((0.072, 0.0030),):
        line = on.side(-1.600 + np.cos(a) * r, 0.800 + np.sin(a) * r)
        n = on.facing(line)
        s = sweep(line + n * 0.0002, np.array([(-w / 2, -0.0004), (w / 2, -0.0004), (w / 2, 0.0004), (-w / 2, 0.0004)]), n, True)
        car.add("single", "gap", s.mirrored())


def below(car):
    outline = [(0.0, 2.22), (0.45, 2.16), (0.72, 2.00), (0.74, 1.945), (0.50, 1.945), (0.50, 1.06), (0.860, 1.06), (0.860, -0.85), (0.50, -0.85), (0.50, -1.735), (0.74, -1.735), (0.74, -1.98), (0.5, -2.18), (0.0, -2.24)]
    parts.under_body(car, on, body.AXLES, body.ARCH, body.WHEEL, 0.50, outline, 0.142, room=0.004)


def build(car: Car, h=0.010):
    found = panels(car, h)
    visor(car, found)
    mouth(car, found)
    headlamp(car, found)
    taillamp(car, found)
    sides(car, found)
    mirrors(car)
    top(car)
    back(car, found)
    sensors(car)
    names(car)
    flap(car)
    below(car)
    return found
