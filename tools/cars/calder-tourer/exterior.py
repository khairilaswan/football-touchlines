"""Everything of the Tourer that can be seen from outside."""

from __future__ import annotations

import numpy as np

import body
import shell
from badge import sign
from carkit import parts
from carkit.field import rounded
from carkit.form import smax, smin, step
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
    open_ = np.stack([shell.CUTS[k](middle) < 0.012 for k in ("windows", "windscreen", "backlight", "grille", "mouth", "curtain", "headlamp", "taillamp", "plate", "sky")]).any(0)
    near = np.stack([np.abs(shell.CUTS[k](middle)) < 0.03 for k in shell.JOINTS]).any(0)
    car.add("body", "gap", offset(pick(flat.p, flat.n, flat.t, near & ~open_), -0.0135))

    # ------------------------------------------------ glass
    tab = lambda q: smax(np.abs(q[:, 0]) - 0.110, 1.345 - q[:, 1], 0.03)
    wide = lambda q: 0.042 + 0.045 * step(-q[:, 1], -1.065, -1.02) + 0.05 * step(-tab(q), -0.01, 0.01)
    parts.glazing(car, found["windscreen"], body.skin, shell.CUTS["windscreen"], wide)
    parts.glazing(car, found["backlight"], body.skin, shell.CUTS["backlight"], lambda q: 0.036 + 0.03 * step(q[:, 1], 1.34, 1.38), glass="tint")
    for name, glass in (("glass_f", "glass"), ("glass_b", "tint"), ("glass_c", "tint")):
        car.add("body", glass, offset(found[name], -0.0060))
        along_edge(car, found[name], "rubber", bead(0.010, 0.008), lift=-0.0032)
    for name in ("pillar_b", "pillar_c"):
        car.add("body", "gloss", rolled(offset(found[name], -0.0012), 0.001, 0.004))
    car.add("body", "gloss", rolled(offset(found["sky_bar"], -0.0006), 0.001, 0.004, keep=not_middle))
    parts.glazing(car, found["sky"], body.skin, shell.CUTS["sky"], 0.030, 0.0012, glass="tint", lip=(0.006, 0.005))
    # A bright line all the way round the side windows
    edge = shell.WINDOWS
    line = on.side(edge[:, 0], edge[:, 1])
    line, n = parts.evenly(line, 0.022, True), None
    line = on.side(line[:, 2], line[:, 1])
    n = on.facing(line)
    car.add("body", "satin", sweep(line + n * 0.0006, slab(0.0095, 0.0050, 0.0016), n, True, 50))

    # ------------------------------------------------ black plastic
    for name in ("front_black", "back_black", "cowl"):
        car.add("body", "plastic", rolled(offset(found[name], -0.0008), 0.0015, 0.01, keep=not_middle))
    car.add("body", "paint", rolled(found["lip"], 0.0015, 0.008, keep=not_middle))
    car.add("body", "rubber", rolled(offset(found["ditch"], -0.005), 0.001, 0.004))
    return found


# ------------------------------------------------------------ the face


def grille(car, found):
    s = found["grille"]
    parts.recess(car, s, "gloss", 0.046, (0, 0, -1), "gap", 0.003)
    along_edge(car, s, "satin", slab(0.0062, 0.0055, 0.0018), lift=0.0002, into=0.0022)
    # Bricks in rows, each row moved by half a brick, like water over a weir
    edge = shell.GRILLE
    wide, tall = 0.0640, 0.0165
    for row in range(5):
        y = 0.6180 + row * 0.0215
        for k in range(-7, 8):
            x = (k + 0.5 * (row % 2)) * (wide + 0.006)
            if x < -1e-6:
                continue
            q = on.front(np.array([max(x - wide / 2, 0), x, x + wide / 2]), np.full(3, y))
            reach = shell.within(on.s_front(q), edge)
            if reach[1] > -0.012:
                continue
            right = x + wide / 2 if reach[2] < -0.004 else x + 0.010
            left = -right if x < 1e-6 else x - wide / 2
            mid = (left + right) / 2
            a, b = on.front(np.array([abs(left) if x < 1e-6 else left, right]), np.full(2, y))
            slope = 0.0 if x < 1e-6 else (b[2] - a[2]) / (right - left)
            z = (a[2] + b[2]) / 2 - 0.014
            w = (right - left) / 2
            face = rounded([(-0.018, -tall / 2), (0.000, -tall / 2), (-0.010, tall / 2), (-0.018, tall / 2)], [0.001, 0.0016, 0.0016, 0.001], 3)
            line = np.column_stack([np.linspace(-w, w, 4) + mid, np.full(4, y), z + np.linspace(-w, w, 4) * slope])
            section = np.column_stack([face[:, 1], face[:, 0]])
            brick = sweep(line, section, (0, 0, 1), angle=30)
            car.add("single" if x < 1e-6 else "body", "grille", brick)
            foot = line + [0, -tall / 2 - 0.0002, 0.0012]
            car.add("single" if x < 1e-6 else "body", "satin", sweep(foot, slab(0.0016, 0.0030, 0.0005, 2), (0, 0, 1), angle=50))


def mouth(car, found):
    s = found["mouth"]
    parts.recess(car, s, "plastic", 0.060, (0, 0, -1), "gap", 0.005)
    for y in np.linspace(0.266, 0.378, 5):
        x = np.linspace(0, 0.63, 40)
        x = x[shell.within(np.column_stack([x, np.full(40, y)]), shell.MOUTH) < 0.002]
        line = on.front(x, np.full(len(x), y)) - [0, 0, 0.022]
        car.add("body", "grille", sweep(line, rounded([(-0.0045, -0.012), (0.0045, -0.012), (0.0030, 0.010), (-0.0030, 0.010)], 0.002, 3), (0, 0, 1), angle=45, capped=False))
    for x in np.linspace(0.10, 0.50, 5):
        y = np.linspace(0.245, 0.398, 6)
        line = on.front(np.full(6, x), y) - [0, 0, 0.038]
        car.add("body", "grille", sweep(line, slab(0.005, 0.016, 0.001, 2), (0, 0, 1), angle=45))
    # The eye of the cruise control
    z = on.front([0.0], [0.30])[0][2]
    car.add("single", "gloss", block((0, 0.318, z - 0.012), (0.115, 0.088, 0.014), 0.006, 3))
    s = found["curtain"]
    parts.recess(car, s, "gloss", 0.060, (-0.45, 0, -1), "gap", 0.003)
    along_edge(car, s, "gloss", slab(0.0050, 0.0040, 0.0012), lift=0.0002, into=0.0018)
    at = on.front([0.0], [0.498])[0]
    parts.number_plate(car, at + [0, 0, 0.006], (0, 0.02, 1))


def headlamp(car, found):
    s = found["headlamp"]
    inward = np.array([-0.24, 0.0, -0.97])
    car.add("body", "lamp_clear", rolled(offset(s, -0.0010), 0.0018, 0.006))
    parts.recess(car, s, "lamp_dark", 0.052, inward, "lamp_dark", 0.002)
    up = lambda q: 0.0385 * (q - 0.40) / 0.70
    for q, w in ((0.545, 0.112), (0.705, 0.112)):
        at = on.corner(q, 0.679 + up(q))[0] + inward * 0.020
        parts.cube_lens(car, at, (0.16, 0.0, 1), w, 0.046, cells=2, up=(0.06, 1, 0))
    # The day light: a long line on top, and two short ones that step down at the end
    bars = [((0.415, 1.090), 0.7135, 0.0068)] + [((0.825 + 0.012 * k, 1.035 - 0.035 * k), 0.6905 - 0.0190 * k, 0.0085) for k in range(2)]
    for (a, b), y, w in bars:
        q = np.linspace(a, b, max(8, int((b - a) * 50)))
        line = on.corner(q, y + up(q) * 0.94)
        n = on.facing(line)
        parts.light_bar(car, line - n * 0.011, n, "drl", w, 0.007, "chrome")
    for q in (0.86, 0.91, 0.96):
        a = on.corner([q, q], [0.648 + up(q), 0.662 + up(q)]) + inward * 0.018
        car.add("body", "chrome", sweep(a, slab(0.030, 0.003, 0.001, 2), on.facing(a), angle=50))


def taillamp(car, found):
    inward = np.array([-0.20, 0.0, 0.98])
    for name in ("taillamp", "taillamp_g"):
        s = found[name]
        car.add("body", "lamp_red", rolled(offset(s, 0.0006), 0.0018, 0.008))
        parts.recess(car, s, "lamp_back", 0.040, inward, "lamp_back", 0.002)
    up = lambda q: 0.045 * np.maximum(q - 0.32, 0) ** 1.15
    for k, (y, end) in enumerate(((0.8985, 1.000), (0.8735, 0.965), (0.8485, 0.925), (0.8235, 0.870))):
        for a, b in ((0.318, 0.580), (0.626, end)):
            q = np.linspace(a, b, 20)
            line = on.corner(q, y + up(q), True)
            n = on.facing(line)
            lit = "lamp_lit" if k in (0, 1) else ("lamp_white" if b < 0.6 and k == 2 else "lamp_back")
            parts.light_bar(car, line - n * (0.010 + 0.0035 * k), n, lit, 0.0125, 0.008, "lamp_back", r=0.0025, rim=0.003)


# ------------------------------------------------------------ on the doors


def handles(car):
    for at, y in body.HANDLES:
        z = np.linspace(at + 0.122, at - 0.112, 46)
        ends = on.side(np.array([at + 0.135, at - 0.125]), np.full(2, y))
        k = (z - z[0]) / (z[-1] - z[0])
        base = ends[0] + (ends[1] - ends[0]) * k[:, None]
        edge = np.minimum(k, 1 - k)
        bow = 0.0245 * step(edge, -0.03, 0.17) - 0.006
        line = np.column_stack([base[:, 0] + bow, np.full(46, y), z])
        size = 0.70 + 0.30 * step(edge, 0, 0.16)
        car.add("body", "paint", sweep(line, rounded([(-0.0150, -0.0065), (0.0150, -0.0065), (0.0115, 0.0070), (-0.0115, 0.0070)], [0.005, 0.005, 0.0065, 0.0065], 6), [1, 0, 0], angle=70, scale=size))
        inner = slice(6, -6)
        car.add("body", "satin", sweep(line[inner] + [0.0066, -0.0035, 0], slab(0.0042, 0.0016, 0.0006, 2), [1, 0, 0], angle=60))
    at, y = body.HANDLES[0]
    spot = on.side([at - 0.138], [y])[0]
    car.add("driver", "satin", lathe([(0.0068, -0.002), (0.0068, 0.0006), (0.0058, 0.0012), (1e-4, 0.0012)], 24).moved(spot, parts.stand((1, 0, 0))))


def mirrors(car):
    c = np.array([0.985, 1.046, 0.690])

    def cap(q):
        x, y, z = q.T
        y = y + 0.07 * x
        r = ((np.abs(x + 0.08 * z) / 0.118) ** 3.0 + (np.abs(y) / (0.0745 - 0.05 * x)) ** 2.7 + (np.abs(z) / 0.100) ** 2.3) ** (1 / 2.7)
        d = smax((r - 1) * 0.072, -z - 0.042, 0.014)
        hollow = smax(smax(np.abs(x) - 0.104, np.abs(y) - 0.060, 0.05), -z - 0.060, 0.01)
        return smax(d, -smax(hollow, z + 0.026, 0.004), 0.005)

    from carkit.field import capsule
    from carkit.form import rbox

    foot = lambda p: smin(smin(capsule(p, (0.845, 0.982, 0.735), (0.915, 1.000, 0.712), 0.019), capsule(p, (0.915, 1.000, 0.712), (0.960, 1.012, 0.700), 0.022), 0.02), rbox(p[:, 0] - 0.856, p[:, 1] - 0.980, p[:, 2] - 0.735, 0.020, 0.0125, 0.055, 0.011), 0.022)
    glass = rounded([(-0.100, -0.052), (0.096, -0.056), (0.100, 0.040), (-0.098, 0.053)], [0.024, 0.032, 0.032, 0.024], 8)
    line = lambda q: q[:, 1] + 0.016 + 0.05 * q[:, 0] - 0.08 * q[:, 2]
    parts.mirror(car, c, cap, (foot, (0.82, 0.94, 0.66), (1.00, 1.05, 0.81)), glass, (-0.14, -0.10, -0.06), (0.14, 0.10, 0.12), split_=line, signal=(np.linspace(-0.01, 0.104, 24), -0.004, -0.05))


# ------------------------------------------------------------ the roof and the back


def roof(car):
    # Rails: two long bars that touch the roof at both ends
    z = np.linspace(0.055, -1.945, 90)
    x = shell.rail_x(z) - 0.048
    x = np.convolve(np.pad(x, 12, mode="reflect", reflect_type="odd"), np.ones(25) / 25, "valid")
    foot = on.top(x, z)
    k = np.minimum(np.linspace(0, 1, 90), np.linspace(1, 0, 90))
    lift = 0.0385 * step(k, -0.015, 0.085) - 0.004
    line = foot + np.column_stack([-0.002 * step(k, 0, 0.08), lift, np.zeros(90)])
    car.add("body", "satin", sweep(line, rounded([(-0.0125, -0.0085), (0.0125, -0.0085), (0.0095, 0.0085), (-0.0095, 0.0085)], [0.005, 0.005, 0.006, 0.006], 6), (0, 1, 0), angle=70, scale=0.8 + 0.2 * step(k, 0, 0.1)))
    for a in (-0.60, -1.25):
        p = on.top([float(np.interp(-a, -z, x))], [a])[0]
        car.add("body", "satin", block(p + [0, 0.013, 0], (0.016, 0.034, 0.085), 0.006, 3))
    parts.fin(car, on, -1.60, 0.155, 0.046, 0.018, "paint")
    # The third brake light in the edge over the window
    xs = np.linspace(0, 0.155, 10)
    zz = -2.260 + 0.11 * xs**2
    y = body.roof(zz) - 0.05 * xs**2 - 0.0165
    car.add("body", "lamp_red", sweep(np.column_stack([xs, y, zz - 0.0012]), slab(0.0085, 0.005, 0.0015), (0, 0, -1), angle=60, capped=False))


def wipers(car):
    at = lambda x: 0.935 - 0.20 * x**2
    parts.wiper(car, on, 0.615, 0.010, at, (0.475, 1.022 - 0.20 * 0.475**2))
    parts.wiper(car, on, -0.075, -0.605, at, (-0.150, 1.020))
    # One at the back
    hub = on.back([0.0], [1.083])[0]
    n = on.facing(hub)[0]
    car.add("single", "plastic", lathe([(0.021, -0.004), (0.021, 0.014), (0.016, 0.022), (1e-4, 0.023)], 24).moved(hub, parts.stand(n)))
    x = np.linspace(0.055, 0.425, 20)
    blade = on.back(x, 1.128 - 0.02 * x)
    nb = on.facing(blade)
    car.add("single", "rubber", sweep(blade + nb * 0.004, np.array([(-0.0011, -0.006), (0.0011, -0.006), (0.0020, 0.003), (-0.0020, 0.003)]), nb))
    car.add("single", "plastic", sweep(blade + nb * 0.012, slab(0.016, 0.009, 0.003), nb, angle=60))
    a, c = hub + n * 0.018, blade[10] + nb[10] * 0.018
    t = np.linspace(0, 1, 14)[:, None]
    b = np.array([0.045, 1.120, a[2] - 0.004])
    arm = (1 - t) ** 2 * a + 2 * t * (1 - t) * b + t**2 * c
    car.add("single", "plastic", sweep(arm, slab(0.020, 0.008, 0.003), n, angle=60, scale=np.linspace(1.1, 0.7, 14)))


def back(car, found):
    s = found["plate"]
    parts.recess(car, s, "plastic", 0.020, (0, -0.1, 1), "plastic", 0.004)
    at = on.back([0.0], [0.708])[0]
    n = on.facing(at)[0]
    parts.number_plate(car, at - n * 0.012, n)
    for x in (0.11,):
        p = on.back([x], [0.768])[0]
        car.add("body", "lamp_milk", block(p + [0, 0, 0.008], (0.042, 0.005, 0.012), 0.002))
    # The handle of the tailgate above the plate, and a small camera beside it
    p = on.back([0.0], [0.786])[0]
    car.add("single", "gloss", block(p + [0, 0.0, -0.001], (0.200, 0.012, 0.012), 0.004, 3))
    car.add("single", "gloss", lathe([(0.008, -0.01), (0.008, 0.004), (0.006, 0.007), (1e-4, 0.0075)], 20).moved(p + [0.135, 0.001, 0], parts.stand((0, -0.2, -1))))
    # A bright line that ties the lamps together
    x = np.linspace(0, 0.345, 24)
    line = on.back(x, np.full(24, 0.8035))
    m = on.facing(line)
    car.add("body", "satin", sweep(line + m * 0.0010, slab(0.0060, 0.0050, 0.0016), m, angle=50, capped=False))
    # Reflectors low in the bumper
    q = np.linspace(0.560, 0.735, 14)
    line = on.corner(q, 0.440, True)
    m = on.facing(line)
    car.add("body", "lamp_red", sweep(line + m * 0.0005, slab(0.017, 0.006, 0.002), m, angle=50))
    # Fins under the bumper
    for x in (0.0, 0.13, 0.26):
        y = np.linspace(0.19, 0.335, 10)
        fl = on.back(np.full(10, x), y)
        m = on.facing(fl)
        car.add("body" if x else "single", "plastic", sweep(fl, rounded([(-0.005, -0.004), (0.005, -0.004), (0.002, 0.014), (-0.002, 0.014)], 0.001, 2), m, angle=50))
    z = on.back([0.47], [0.262])[0][2]
    parts.exhaust(car, (0.470, 0.258, z + 0.002), 0.066, 0.0270, 0.30, 4.0)


def sensors(car):
    """Small round eyes for parking."""
    for spots, e in ((((0.30, 0.452), (0.655, 0.455)), 1), (((0.24, 0.520), (0.60, 0.520)), -1)):
        for x, y in spots:
            p = (on.front if e > 0 else on.back)([x], [y])[0]
            n = on.facing(p)[0]
            car.add("body", "gap", lathe([(0.0112, -0.002), (0.0112, 0.0002), (0.0098, 0.0002)], 24).moved(p, parts.stand(n)))
            car.add("body", "paint", lathe([(0.0097, -0.002), (0.0097, 0.0004), (0.0085, 0.0008), (1e-4, 0.0010)], 24).moved(p, parts.stand(n)))


def names(car):
    at = on.front([0.0], [0.790])[0]
    at = on.top([0.0], [at[2] - 0.045])[0]
    n = on.facing(at)[0]
    for material, s in sign(0.098):
        car.add("single", material, s.moved(at - n * 0.0004, parts.frame_of(n)))
    at = on.back([0.0], [0.930])[0]
    n = on.facing(at)[0]
    for material, s in sign(0.098):
        car.add("single", material, s.moved(at - n * 0.0004, parts.frame_of(n)))
    s, wide = parts.letters("CALDER", 0.0240, 0.0270)
    car.add("single", "chrome", parts.lay_on(s, on, wide / 2, 0.8330))
    s, wide = parts.letters("TOURER", 0.0165, 0.0055)
    car.add("single", "chrome", parts.lay_on(s, on, 0.52, 0.6600))


def flap(car):
    """The line of the fuel door, on one side only."""
    c = np.array([-1.700, 0.765])
    o = rounded([(-0.080, -0.075), (0.080, -0.075), (0.080, 0.075), (-0.080, 0.075)], 0.030, 9) + c
    line = parts.evenly(on.side(o[:, 0], o[:, 1]), 0.010, True)
    n = on.facing(line)
    s = sweep(line + n * 0.0002, np.array([(-0.0015, -0.0004), (0.0015, -0.0004), (0.0015, 0.0004), (-0.0015, 0.0004)]), n, True)
    car.add("single", "gap", s.mirrored())


def below(car):
    outline = [(0.0, 2.30), (0.50, 2.24), (0.74, 2.06), (0.74, 1.93), (0.50, 1.93), (0.50, 1.06), (0.845, 1.06), (0.845, -0.94), (0.50, -0.94), (0.50, -1.80), (0.74, -1.80), (0.74, -2.05), (0.5, -2.24), (0.0, -2.30)]
    parts.under_body(car, on, body.AXLES, body.ARCH, body.WHEEL, 0.50, outline, 0.176)


def build(car: Car, h=0.010):
    found = panels(car, h)
    grille(car, found)
    mouth(car, found)
    headlamp(car, found)
    taillamp(car, found)
    handles(car)
    mirrors(car)
    roof(car)
    wipers(car)
    back(car, found)
    sensors(car)
    names(car)
    flap(car)
    below(car)
    return found
