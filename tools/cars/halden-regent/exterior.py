"""Everything of the Regent that can be seen from outside."""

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
    open_ = np.stack([shell.CUTS[k](middle) < 0.012 for k in ("windows", "windscreen", "backlight", "grille", "mouth", "curtain", "headlamp", "taillamp", "plate", "sky")]).any(0)
    near = np.stack([np.abs(shell.CUTS[k](middle)) < 0.03 for k in shell.JOINTS]).any(0)
    car.add("body", "gap", offset(pick(flat.p, flat.n, flat.t, near & ~open_), -0.0135))

    # ------------------------------------------------ glass
    tab = lambda q: smax(np.abs(q[:, 0]) - 0.110, 1.352 - q[:, 1], 0.03)
    wide = lambda q: 0.040 + 0.045 * step(-q[:, 1], -1.072, -1.028) + 0.05 * step(-tab(q), -0.01, 0.01)
    parts.glazing(car, found["windscreen"], body.skin, shell.CUTS["windscreen"], wide)
    parts.glazing(car, found["backlight"], body.skin, shell.CUTS["backlight"], lambda q: 0.034 + 0.03 * step(-q[:, 1], -1.13, -1.09), glass="tint")
    for name, glass in (("glass_f", "glass"), ("glass_c", "tint")):
        car.add("body", glass, offset(found[name], -0.0060))
        along_edge(car, found[name], "rubber", bead(0.010, 0.008), lift=-0.0032)
    for name in ("pillar_b", "pillar_c", "glass_x"):
        if name in found:
            car.add("body", "gloss", rolled(offset(found[name], -0.0012), 0.001, 0.004))
    parts.glazing(car, found["sky"], body.skin, shell.CUTS["sky"], 0.030, 0.0012, glass="tint", lip=(0.006, 0.005))
    # A broad bright frame all the way round the side windows
    edge = shell.WINDOWS
    line = parts.evenly(on.side(edge[:, 0], edge[:, 1]), 0.022, True)
    line = on.side(line[:, 2], line[:, 1])
    n = on.facing(line)
    car.add("body", "chrome", sweep(line + n * 0.0008, slab(0.0150, 0.0060, 0.0022, 4), n, True, 50))

    # ------------------------------------------------ black plastic
    for name in ("front_black", "back_black", "cowl"):
        car.add("body", "plastic", rolled(offset(found[name], -0.0008), 0.0015, 0.01, keep=not_middle))
    return found


# ------------------------------------------------------------ the face


def grille(car, found):
    """Nine tall round arches side by side, each with its own slim frame, in front of dark slats."""
    s = found["grille"]
    parts.recess(car, s, "gloss", 0.060, (0, 0, -1), "gap", 0.004)
    along_edge(car, s, "chrome", slab(0.0190, 0.0100, 0.0035, 4), lift=0.0010, into=0.0075)
    grow = lambda y: 1 + 0.128 * (y - 0.520) / 0.325
    low, spring = 0.5385, 0.7880
    for k in range(5):
        c, half = 0.0925 * k, 0.0400
        a = np.linspace(np.pi, 0, 19)
        x = np.r_[np.full(10, -half), np.cos(a[1:-1]) * half, np.full(10, half)]
        y = np.r_[np.linspace(low, spring, 10), spring + np.sin(a[1:-1]) * half * 0.86, np.linspace(spring, low, 10)]
        x = (c + x) * grow(y) * 0.985
        front = on.front(np.abs(x), y)
        line = np.column_stack([x, y, front[:, 2] - 0.0100])
        group = "body" if k else "single"
        car.add(group, "chrome", sweep(line, slab(0.0052, 0.0150, 0.0017, 3), (0, 0, 1), True, 50))
        line = line - [0, 0, 0.0130]
        car.add(group, "gloss", sweep(line, slab(0.0040, 0.0140, 0.0010, 2), (0, 0, 1), True, 50))
    for y in np.linspace(0.545, 0.825, 15):
        x = np.linspace(0, 0.40 * grow(y), 14)
        line = on.front(x, np.full(14, y)) - [0, 0, 0.036]
        car.add("body", "grille", sweep(line, rounded([(-0.0022, -0.010), (0.0022, -0.010), (0.0014, 0.008), (-0.0014, 0.008)], 0.001, 2), (0, 0, 1), angle=45, capped=False))


def mouth(car, found):
    s = found["mouth"]
    parts.recess(car, s, "plastic", 0.060, (0, 0, -1), "gap", 0.005)
    for y in np.linspace(0.256, 0.315, 4):
        x = np.linspace(0, 0.48, 30)
        x = x[shell.within(np.column_stack([x, np.full(30, y)]), shell.MOUTH) < 0.002]
        line = on.front(x, np.full(len(x), y)) - [0, 0, 0.020]
        car.add("body", "grille", sweep(line, rounded([(-0.0040, -0.012), (0.0040, -0.012), (0.0026, 0.010), (-0.0026, 0.010)], 0.002, 3), (0, 0, 1), angle=45, capped=False))
    s = found["curtain"]
    parts.recess(car, s, "gloss", 0.060, (-0.35, 0, -1), "gap", 0.003)
    for y in (0.276, 0.302):
        q = np.linspace(0.615, 0.895, 16)
        line = on.corner(q, y + 0.03 * (q - 0.6)) - [0, 0, 0.016]
        car.add("body", "grille", sweep(line, slab(0.0060, 0.0160, 0.0015, 2), on.facing(line), angle=45))
    # One bright line under all three openings
    q = np.linspace(0, 0.955, 60)
    line = on.corner(q, 0.2215 + 0.028 * np.clip(q - 0.5, 0, 1))
    n = on.facing(line)
    line[0, 0] = 0
    car.add("body", "chrome", sweep(line + n * 0.0015, slab(0.0115, 0.0065, 0.0026, 4), n, angle=50, capped=False))
    z = on.front([0.0], [0.285])[0][2]
    car.add("single", "gloss", block((0, 0.285, z - 0.012), (0.105, 0.074, 0.014), 0.006, 3))
    at = on.front([0.0], [0.425])[0]
    parts.number_plate(car, at + [0, 0, 0.006], (0, 0.02, 1))


def headlamp(car, found):
    """Two square lamps, and beside them five upright blades of light that get shorter towards the corner."""
    s = found["headlamp"]
    inward = np.array([-0.20, 0.0, -0.98])
    car.add("body", "lamp_clear", rolled(offset(s, -0.0010), 0.0018, 0.006))
    parts.recess(car, s, "lamp_dark", 0.054, inward, "lamp_dark", 0.002)
    along_edge(car, s, "satin", slab(0.0045, 0.0030, 0.0010, 2), lift=-0.0030, into=0.0030)
    for q in (0.640, 0.772):
        at = on.corner(q, 0.779)[0] + inward * 0.020
        parts.cube_lens(car, at, (0.10, 0.0, 1), 0.104, 0.080, cells=1, up=(0, 1, 0))
        for e in (1, -1):
            a = on.corner([q - 0.050, q + 0.050], np.full(2, 0.779 + 0.050 * e)) + inward * 0.014
            car.add("body", "chrome", sweep(a, slab(0.0030, 0.0030, 0.0010, 2), on.facing(a), angle=50))
    for k in range(5):
        q = 0.874 + 0.0475 * k
        y = np.linspace(0.736 + 0.0115 * k, 0.832, 8)
        line = on.corner(np.full(8, q), y)
        n = on.facing(line)
        parts.light_bar(car, line - n * 0.012, n, "drl", 0.0125, 0.0080, "chrome", r=0.0030, rim=0.0030)


def taillamp(car, found):
    """Upright pipes of light, long at the middle of the car and shorter towards its sides."""
    inward = np.array([-0.16, 0.0, 0.98])
    for name in ("taillamp", "taillamp_g"):
        s = found[name]
        car.add("body", "lamp_red", rolled(offset(s, 0.0006), 0.0018, 0.008))
        parts.recess(car, s, "lamp_back", 0.040, inward, "lamp_back", 0.002)
        along_edge(car, s, "chrome", slab(0.0050, 0.0036, 0.0012, 2), lift=0.0010, into=0.0010)
    for k in range(17):
        q = 0.479 + 0.0340 * k
        low = 0.8180 + 0.0042 * k
        y = np.linspace(low, 0.9370 - 0.0007 * k, 8)
        line = on.corner(np.full(8, q), y, True)
        if np.abs(np.abs(line[:, 0]) - shell.lid_x(line[:, 2])).min() < 0.0155:
            continue
        n = on.facing(line)
        white = k == 1
        parts.light_bar(car, line - n * 0.012, n, "lamp_white" if white else "lamp_lit", 0.0150, 0.0080, "lamp_back", r=0.0035, rim=0.0030)


# ------------------------------------------------------------ on the doors


def handles(car):
    for at, y in body.HANDLES:
        z = np.linspace(at + 0.138, at - 0.126, 46)
        ends = on.side(np.array([at + 0.155, at - 0.145]), np.full(2, y))
        k = (z - z[0]) / (z[-1] - z[0])
        base = ends[0] + (ends[1] - ends[0]) * k[:, None]
        edge = np.minimum(k, 1 - k)
        line = np.column_stack([base[:, 0] + 0.0200 * step(edge, -0.02, 0.14) - 0.005, np.full(46, y), z])
        size = 0.74 + 0.26 * step(edge, 0, 0.14)
        car.add("body", "chrome", sweep(line, rounded([(-0.0110, -0.0060), (0.0110, -0.0060), (0.0095, 0.0060), (-0.0095, 0.0060)], [0.0048, 0.0048, 0.0055, 0.0055], 6), [1, 0, 0], angle=70, scale=size))
    # A bright line low on the doors
    for z0, z1 in ((1.100, -0.052), (-0.068, -1.010)):
        z = np.linspace(z0, z1, 40)
        line = on.side(z, 0.420 + 0.012 * (1.1 - z) / 2.1)
        n = on.facing(line)
        car.add("body", "chrome", sweep(line + n * 0.0012, slab(0.0125, 0.0055, 0.0024, 4), n, angle=50))


def mirrors(car):
    c = np.array([0.998, 1.062, 0.790])

    def cap(q):
        x, y, z = q.T
        y = y + 0.05 * x
        r = ((np.abs(x + 0.05 * z) / 0.120) ** 3.6 + (np.abs(y) / 0.0735) ** 3.0 + (np.abs(z) / 0.102) ** 2.4) ** (1 / 3.0)
        d = smax((r - 1) * 0.072, -z - 0.042, 0.012)
        hollow = smax(smax(np.abs(x) - 0.107, np.abs(y) - 0.061, 0.04), -z - 0.060, 0.01)
        return smax(d, -smax(hollow, z + 0.026, 0.004), 0.005)

    foot = lambda p: smin(smin(capsule(p, (0.872, 0.998, 0.830), (0.930, 1.008, 0.812), 0.019), capsule(p, (0.930, 1.008, 0.812), (0.975, 1.024, 0.800), 0.022), 0.02), rbox(p[:, 0] - 0.880, p[:, 1] - 0.994, p[:, 2] - 0.835, 0.020, 0.0120, 0.055, 0.011), 0.022)
    glass = rounded([(-0.102, -0.054), (0.100, -0.056), (0.103, 0.046), (-0.100, 0.053)], [0.020, 0.026, 0.026, 0.020], 8)
    line = lambda q: q[:, 1] + 0.030 + 0.03 * q[:, 0]
    parts.mirror(car, c, cap, (foot, (0.84, 0.95, 0.76), (1.02, 1.07, 0.91)), glass, (-0.14, -0.10, -0.06), (0.14, 0.10, 0.12), under="chrome", split_=line, signal=(np.linspace(0.0, 0.108, 24), 0.004, -0.03))


# ------------------------------------------------------------ the roof and the back


def roof(car):
    parts.fin(car, on, -1.02, 0.140, 0.040, 0.017, "paint")
    # The third brake light behind the top of the rear window
    x = np.linspace(0, 0.130, 8)
    z = -1.400 - 0.14 * x**2
    line = on.top(x, z)
    n = on.facing(line)
    car.add("body", "lamp_red", sweep(line - n * 0.014, slab(0.010, 0.004, 0.0012), n, angle=60, capped=False))


def wipers(car):
    at = lambda x: 1.037 - 0.20 * x**2
    parts.wiper(car, on, 0.625, 0.010, at, (0.480, 1.130 - 0.20 * 0.48**2))
    parts.wiper(car, on, -0.075, -0.615, at, (-0.150, 1.128))


def back(car, found):
    s = found["plate"]
    parts.recess(car, s, "plastic", 0.020, (0, -0.1, 1), "plastic", 0.004)
    at = on.back([0.0], [0.7235])[0]
    n = on.facing(at)[0]
    parts.number_plate(car, at - n * 0.012, n)
    p = on.back([0.11], [0.783])[0]
    car.add("body", "lamp_milk", block(p + [0, 0, 0.008], (0.042, 0.005, 0.012), 0.002))
    # A bright bar from lamp to lamp, with the handle and a camera under it
    x = np.linspace(0, 0.566, 30)
    line = on.back(x, np.full(30, 0.8150))
    m = on.facing(line)
    car.add("body", "chrome", sweep(line + m * 0.0025, rounded([(-0.0095, -0.005), (0.0095, -0.005), (0.0080, 0.006), (-0.0080, 0.006)], 0.003, 4), m, angle=50, capped=False))
    p = on.back([0.130], [0.7990])[0]
    car.add("single", "gloss", lathe([(0.008, -0.01), (0.008, 0.004), (0.006, 0.007), (1e-4, 0.0075)], 20).moved(p, parts.stand((0, -0.2, -1))))
    q = np.linspace(0.520, 0.735, 14)
    line = on.corner(q, 0.440, True)
    m = on.facing(line)
    car.add("body", "lamp_red", sweep(line + m * 0.0005, slab(0.015, 0.006, 0.002), m, angle=50))
    # A bright line along the foot of the bumper, and two wide pipes
    q = np.linspace(0.0, 0.860, 50)
    line = on.corner(np.maximum(q - 0.10, -0.2), 0.3270, True)
    line = on.back(np.linspace(0, 0.66, 40), np.full(40, 0.3270))
    m = on.facing(line)
    line[0, 0] = 0
    car.add("body", "chrome", sweep(line + m * 0.0012, slab(0.0095, 0.0060, 0.0022, 4), m, angle=50, capped=False))
    z = on.back([0.56], [0.268])[0][2]
    parts.exhaust(car, (0.560, 0.268, z - 0.001), 0.098, 0.0300, 0.30, 5.0, bright="chrome")
    for x in np.linspace(0.05, 0.40, 8):
        fl = on.back(np.full(6, x), np.linspace(0.215, 0.300, 6))
        m = on.facing(fl)
        car.add("body", "grille", sweep(fl, slab(0.004, 0.008, 0.001, 2), m, angle=50))


def sensors(car):
    """Small round eyes for parking."""
    for spots, e in ((((0.40, 0.430), (0.700, 0.430)), 1), (((0.26, 0.520), (0.62, 0.520)), -1)):
        for x, y in spots:
            p = (on.front if e > 0 else on.back)([x], [y])[0]
            n = on.facing(p)[0]
            car.add("body", "gap", lathe([(0.0112, -0.002), (0.0112, 0.0002), (0.0098, 0.0002)], 24).moved(p, parts.stand(n)))
            car.add("body", "paint", lathe([(0.0097, -0.002), (0.0097, 0.0004), (0.0085, 0.0008), (1e-4, 0.0010)], 24).moved(p, parts.stand(n)))


def names(car):
    at = on.front([0.0], [0.885])[0]
    at = on.top([0.0], [at[2] - 0.060])[0]
    n = on.facing(at)[0]
    for material, s in sign(0.076):
        car.add("single", material, s.moved(at - n * 0.0006, parts.frame_of(n)))
    at = on.back([0.0], [0.930])[0]
    n = on.facing(at)[0]
    for material, s in sign(0.074):
        car.add("single", material, s.moved(at - n * 0.0006, parts.frame_of(n)))
    s, wide = parts.letters("HALDEN", 0.0200, 0.0330, 0.13)
    car.add("single", "chrome", parts.lay_on(s, on, wide / 2, 0.8420))
    s, wide = parts.letters("REGENT", 0.0165, 0.0060, 0.14)
    car.add("single", "chrome", parts.lay_on(s, on, 0.560, 0.6800))


def flap(car):
    """The line of the fuel door, on one side only."""
    c = np.array([-1.870, 0.800])
    o = rounded([(-0.080, -0.072), (0.080, -0.072), (0.080, 0.072), (-0.080, 0.072)], 0.020, 9) + c
    line = parts.evenly(on.side(o[:, 0], o[:, 1]), 0.010, True)
    n = on.facing(line)
    s = sweep(line + n * 0.0002, np.array([(-0.0015, -0.0004), (0.0015, -0.0004), (0.0015, 0.0004), (-0.0015, 0.0004)]), n, True)
    car.add("single", "gap", s.mirrored())


def below(car):
    outline = [(0.0, 2.45), (0.50, 2.40), (0.76, 2.22), (0.76, 2.10), (0.50, 2.10), (0.50, 1.22), (0.870, 1.22), (0.870, -1.02), (0.50, -1.02), (0.50, -1.91), (0.76, -1.91), (0.76, -2.20), (0.5, -2.40), (0.0, -2.46)]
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
