"""The outer panels of the Dart: lines cut into the skin, gaps, glass, and what sits right behind."""

from __future__ import annotations

import numpy as np
from scipy.interpolate import PchipInterpolator

import body
from carkit.field import curve, gradient, inside_polygon, rounded, settle, smax, smin, spline_outline
from carkit.kernel import thin
from carkit.mesh import Car, Sheet, cut, join, outward, pick, raw, rolled

GAP = 0.0022  # half the width of a gap between two panels
ROLL = 0.0022

# ------------------------------------------------------------ the line where the side meets the roof


def _rail():
    z = np.linspace(-1.9, 0.98, 120)
    y = np.linspace(0.93, 1.5, 1200)
    zz, yy = np.meshgrid(z, y, indexing="ij")
    h = yy - 0.97
    ax = body.cabin(zz) - 0.36 * h - 0.22 * h * np.abs(h)
    top = np.maximum(yy - body.screen(ax, zz), yy - body.roof(zz) + 0.055 * ax**2 + 0.20 * ax**6)
    first = (top > 0).argmax(1)
    return PchipInterpolator(z, y[first]), PchipInterpolator(z, ax[np.arange(len(z)), first])


rail_y, rail_x = _rail()


def along_rail(z, off):
    """Points `off` metres below the rail, measured across it."""
    y = rail_y(z)
    slope = rail_y.derivative()(z)
    k = np.sqrt(1 + slope**2)
    return np.stack([z + off * slope / k, y - off / k], 1)


# ------------------------------------------------------------ outlines. Side ones are (z, y), lamps are (way round the corner, y)
belt = curve((0.95, 0.948), (0.4, 0.950), (-0.4, 0.958), (-1.0, 0.972), (-1.3, 0.990))


def window_line():
    """The opening of the three side windows. It ends in a point behind the back door."""
    top = along_rail(np.linspace(0.70, -1.42, 60), 0.064)
    low = np.linspace(-1.16, 0.90, 40)
    bottom = np.stack([low, belt(low)], 1)
    tip = np.array([[-1.625, 1.226]])
    return rounded(np.vstack([top[::1], tip, bottom]), np.r_[np.full(60, 0.0), 0.05, 0.09, np.full(38, 0.0), 0.02], 8)


WINDOWS = window_line()


def door_front():
    frame = along_rail(np.linspace(0.80, -0.165, 40), 0.026)
    low = [[-0.118, 0.95], [-0.100, 0.80], [-0.098, 0.60], [-0.105, 0.345], [0.915, 0.335], [0.945, 0.50], [0.972, 0.70], [0.975, 0.86], [0.935, 0.935]]
    pts = np.vstack([frame, low])
    return rounded(pts, np.r_[np.full(39, 0), 0.03, 0.2, 0.1, 0.1, 0.045, 0.06, 0.3, 0.2, 0.05, 0.03], 8)


def door_back():
    frame = along_rail(np.linspace(-0.165, -1.12, 40), 0.026)
    low = [[-1.235, 1.215], [-1.205, 1.05], [-1.120, 0.86], [-0.985, 0.655], [-0.925, 0.50], [-0.905, 0.348], [-0.105, 0.345], [-0.098, 0.60], [-0.100, 0.80], [-0.118, 0.95]]
    return rounded(np.vstack([frame, low]), np.r_[0.03, np.full(38, 0), 0.06, 0.08, 0.15, 0.3, 0.3, 0.1, 0.045, 0.045, 0.1, 0.1, 0.2], 8)


DOOR_F, DOOR_B = door_front(), door_back()

HEADLAMP = spline_outline([(0.455, 0.622), (0.470, 0.668), (0.60, 0.690), (0.80, 0.716), (1.00, 0.738), (1.165, 0.752), (1.178, 0.744), (1.10, 0.700), (0.98, 0.652), (0.80, 0.612), (0.62, 0.600), (0.49, 0.602)], 8)
TAILLAMP = spline_outline([(0.400, 0.800), (0.405, 0.868), (0.55, 0.886), (0.80, 0.902), (1.00, 0.918), (1.155, 0.930), (1.165, 0.918), (1.06, 0.858), (0.94, 0.802), (0.78, 0.776), (0.60, 0.772), (0.43, 0.780)], 8)
MOUTH = rounded([(-0.56, 0.395), (-0.455, 0.508), (0.455, 0.508), (0.56, 0.395), (0.50, 0.262), (-0.50, 0.262)], [0.04, 0.05, 0.05, 0.04, 0.05, 0.05], 9)
VENT = spline_outline([(0.838, 0.285), (0.828, 0.40), (0.842, 0.505), (0.872, 0.512), (0.905, 0.40), (0.893, 0.29), (0.865, 0.272)], 8)
GATE = curve((0.60, 0.617), (0.66, 0.630), (0.75, 0.643), (0.90, 0.662), (0.96, 0.713), (1.00, 0.758), (1.05, 0.785), (1.12, 0.818), (1.22, 0.868), (1.33, 0.915), kind="tight")
BACKLIGHT = rounded([(-0.535, 1.302), (0.535, 1.302), (0.628, 1.035), (0, 1.012), (-0.628, 1.035)], [0.05, 0.05, 0.06, 0.9, 0.06], 10)
PLATE = rounded([(-0.275, 0.430), (0.275, 0.430), (0.275, 0.566), (-0.275, 0.566)], 0.022, 6)


def split(p):
    return np.abs(p[:, 0]), p[:, 1], p[:, 2]


def s_front(p):
    return np.stack([np.abs(p[:, 0]) + np.maximum(2.10 - p[:, 2], -1), p[:, 1]], 1)


def s_back(p):
    return np.stack([np.abs(p[:, 0]) + np.maximum(2.00 + p[:, 2], -1), p[:, 1]], 1)


def flat(p, a, b):
    return p[:, [a, b]]


far = 1.0


def arch(p, axle):
    """Wheel opening: a circle with a slightly flatter top."""
    ax, y, z = split(p)
    r = np.hypot((z - axle) * 0.985, (y - body.WHEEL) * 1.015) - 0.350
    return np.where(ax > 0.45, r, far)


side_of = lambda outline: lambda p: inside_polygon(flat(p, 2, 1), outline)
windows = side_of(WINDOWS)
door_f, door_b = side_of(DOOR_F), side_of(DOOR_B)
headlamp = lambda p: np.where(p[:, 2] > 1.5, inside_polygon(s_front(p), HEADLAMP), far)
taillamp = lambda p: np.where(p[:, 2] < -1.3, inside_polygon(s_back(p), TAILLAMP), far)
mouth = lambda p: np.where(p[:, 2] > 1.5, inside_polygon(flat(p, 0, 1), MOUTH), far)
vent = lambda p: np.where(p[:, 2] > 1.5, inside_polygon(s_front(p), VENT), far)
backlight = lambda p: np.where((p[:, 2] < -1.45) & (p[:, 1] > 0.9), inside_polygon(flat(p, 0, 1), BACKLIGHT), far)
plate = lambda p: np.where(p[:, 2] < -1.5, inside_polygon(flat(p, 0, 1), PLATE), far)
spoiler_z = lambda p: p[:, 2] + 1.56 + 0.10 * p[:, 0] ** 2


def gate(p):
    """The tailgate: out to a line round the corner, down to the bumper, up to the roof."""
    _, y, z = split(p)
    side = s_back(p)[:, 0] - GATE(y)
    return np.where(z < -1.2, np.maximum(smax(side, 0.638 - y, 0.03), spoiler_z(p)), far)


bonnet_side = curve((0.9, 0.742), (1.1, 0.744), (1.5, 0.738), (1.75, 0.716), (1.9, 0.690), (2.1, 0.64))
bonnet_edge = curve((0.0, 0.700), (0.3, 0.7045), (0.55, 0.7125), (0.8, 0.7285), (1.0, 0.747), (1.2, 0.764), kind="tight")


def bonnet_back(ax):
    """Where the bonnet ends, just before the skin turns up into the windscreen."""
    return 1.066 - 0.13 * ax**2


def bonnet(p):
    ax, y, z = split(p)
    s = s_front(p)[:, 0]
    front = np.where(z > 1.3, bonnet_edge(np.clip(s, 0, 1.2)) - y, -far)
    side = ax - bonnet_side(z)
    back = bonnet_back(ax) - z
    return np.where((y > 0.62) & (z > 0.6), smax(smax(front, side, 0.03), back, 0.03), far)


def windscreen(p):
    ax, y, z = split(p)
    edge = ax - (rail_x(np.clip(z, -1.8, 0.97)) - 0.040)
    top = 0.205 - 0.17 * ax**2 - z
    low = z - (0.965 - 0.20 * ax**2)
    return np.where((y > 0.90) & (z > -0.3) & (z < 1.3), smax(smax(edge, top, 0.05), low, 0.03), far)


def cowl(p):
    """The black panel with the wipers, between the screen and the bonnet."""
    ax, y, z = split(p)
    low = 0.965 - 0.20 * ax**2 - z
    high = z - bonnet_back(ax)
    return np.where((y > 0.88) & (z > 0.5) & (z < 1.3), np.maximum(np.maximum(low, high), ax - 0.735), far)


def bumper_f(p):
    """Everything in front of a line from the lamp down to the wheel."""
    _, y, z = split(p)
    line = 1.665 + (y - 0.45) * 0.62 + 0.05 * np.clip(y - 0.45, 0, 1) ** 2
    return np.where(z > 0.9, line - z, far)


def bumper_b(p):
    ax, y, z = split(p)
    line = curve((0.3, 0.50), (0.8, 0.585), (1.2, 0.600), (1.6, 0.622))(s_back(p)[:, 0])
    return np.where(z < -1.25, y - np.where(ax + (2 + z) < 0.62, 0.632, smax(line, 0.0 * line + 0.616, 0.02)), far)


def sill(p):
    _, y, z = split(p)
    return np.where(np.abs(z) < 1.2, y - 0.325, far)


def ditch(p):
    """The black strips along the roof."""
    ax, y, z = split(p)
    centre = rail_x(np.clip(z, -1.88, 0.97)) - 0.050
    return np.where((y > 1.2) & (z < 0.15), np.maximum(np.abs(ax - centre) - 0.0065, -z - 1.56), far)


front_black = lambda p: np.where(p[:, 2] > 1.5, p[:, 1] - 0.232 - 0.10 * np.clip(np.abs(p[:, 0]) - 0.55, 0, 1), far)
back_black = lambda p: np.where(p[:, 2] < -1.4, p[:, 1] - curve((0, 0.345), (0.5, 0.345), (0.62, 0.325), (0.75, 0.25), (0.9, 0.20), kind="tight")(np.abs(p[:, 0])), far)
pillar = lambda p: np.where((p[:, 1] > 0.9) & (np.abs(p[:, 2]) < 0.6), np.abs(p[:, 2] + 0.163 + (p[:, 1] - 0.95) * 0.06) - 0.062, far)
quarter = lambda p: np.where(p[:, 1] > 0.9, np.abs(p[:, 2] + 1.170 + (p[:, 1] - 0.97) * 0.22) - 0.020, far)


def skin_sheet(h=0.009):
    p, t = raw(body.skin, (-0.012, 0.16, -2.12), (0.93, 1.47, 2.2), h)
    s = outward(Sheet(p, gradient(body.skin, p), t))
    p, t = s.p, s.t
    # Exactly half a car
    p, t, v = cut(p, t, lambda q: q[:, 0] - 0.0)
    return p, t[v > 0]


CUTS = [
    ("foot", lambda p: p[:, 1] - 0.186),
    ("arch_f", lambda p: arch(p, 1.32)),
    ("arch_b", lambda p: arch(p, -1.32)),
    ("windows", windows),
    ("door_f", door_f),
    ("door_b", door_b),
    ("headlamp", headlamp),
    ("taillamp", taillamp),
    ("mouth", mouth),
    ("vent", vent),
    ("bonnet", bonnet),
    ("windscreen", windscreen),
    ("cowl", cowl),
    ("backlight", backlight),
    ("gate", gate),
    ("plate", plate),
    ("bumper_f", bumper_f),
    ("bumper_b", bumper_b),
    ("sill", sill),
    ("ditch", ditch),
    ("front_black", front_black),
    ("back_black", back_black),
    ("pillar", pillar),
    ("quarter", quarter),
]


def regions(inside, count):
    """Which panel each triangle belongs to. The first that fits wins."""
    name = np.full(count, "", dtype="U16")

    def put(label, mask):
        name[(name == "") & mask] = label

    i = inside
    put("gone", i["foot"] | i["arch_f"] | i["arch_b"])
    put("windscreen", i["windscreen"])
    put("backlight", i["backlight"])
    put("pillar_b", i["windows"] & i["pillar"])
    put("bar", i["windows"] & i["quarter"])
    put("glass_f", i["windows"] & i["door_f"])
    put("glass_b", i["windows"] & i["door_b"])
    put("glass_c", i["windows"])
    put("headlamp", i["headlamp"])
    put("taillamp_g", i["taillamp"] & i["gate"])
    put("taillamp", i["taillamp"])
    put("mouth", i["mouth"])
    put("vent", i["vent"])
    put("plate", i["plate"])
    put("cowl", i["cowl"])
    put("bonnet", i["bonnet"])
    put("door_f", i["door_f"])
    put("door_b", i["door_b"])
    put("front_black", i["bumper_f"] & i["front_black"])
    put("bumper_f", i["bumper_f"])
    put("back_black", i["bumper_b"] & i["back_black"])
    put("bumper_b", i["bumper_b"])
    put("gate", i["gate"])
    put("sill", i["sill"])
    put("ditch", i["ditch"])
    return name


JOINTS = ("door_f", "door_b", "bonnet", "cowl", "gate", "bumper_f", "bumper_b", "sill")


def panels(h=0.009):
    """Every panel as its own sheet, for the left half of the car. Between two panels is a gap."""
    p, t = skin_sheet(h)
    shrink = GAP + ROLL
    for name, f in CUTS:
        for o in (-shrink, shrink) if name in JOINTS else (0.0,):
            p, t, _ = cut(p, t, lambda q, f=f, o=o: f(q) - o, body.skin)
    middle = p[t].mean(1)
    value = {name: f(middle) for name, f in CUTS}
    inside = {name: v < 0 for name, v in value.items()}
    name = regions(inside, len(t))
    gap = np.zeros(len(t), bool)
    for joint in JOINTS:
        near = np.abs(value[joint]) < shrink
        other = regions({**inside, joint: ~inside[joint]}, len(t))
        gap |= near & (other != name)
    n = gradient(body.skin, p)
    found = {str(k): pick(p, n, t, (name == k) & ~gap) for k in np.unique(name) if k != "gone"}
    found["all"] = pick(p, n, t, name != "gone")
    return found


def offset(sheet, by):
    """The same sheet, `by` metres further out."""
    return Sheet(sheet.p + sheet.n * by, sheet.n, sheet.t, sheet.uv)


def light(sheet, error=3.2e-4, reach=0.085, bend=0.90, turn=0.0):
    """Fewer triangles."""
    return Sheet(*thin(sheet.p, sheet.n, sheet.t, error, reach, bend, turn))


not_middle = lambda p: p[:, 0] > 1e-5
