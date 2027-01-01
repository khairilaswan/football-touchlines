"""The lines on the skin of the GT: doors, lids, lamps and glass."""

from __future__ import annotations

import numpy as np

import body
from carkit.field import rounded
from carkit.fit import within
from carkit.form import flow, smax, step
from carkit.panels import Places, Shell, rail

on = Places(body.skin, 2.20, 2.24)
FAR = 1.0


def _rest(ax, y, z):
    top, front, back = body.rest(ax, y, z)
    return np.maximum(np.maximum(top, front), back)


_z = np.linspace(-1.90, 0.66, 240)
_y, _x = rail(body.glass_x, _rest, _z, 0.86, 1.36)
rail_y = lambda z: np.interp(z, _z, _y)
rail_x = lambda z: np.interp(z, _z, _x)


def along_rail(z, off):
    """Points `off` metres below the rail, measured across it."""
    slope = (rail_y(z + 0.01) - rail_y(z - 0.01)) / 0.02
    k = np.sqrt(1 + slope**2)
    return np.stack([z + off * slope / k, rail_y(z) - off / k], 1)


# ------------------------------------------------------------ outlines: on the side (z, y), on the face (x, y), on lamps (way round the corner, y)
belt = flow((-1.6, 1.010), (-1.1, 0.974), (-0.5, 0.942), (0.1, 0.926), (0.8, 0.912))
corner = lambda pts, r, n=8: rounded(pts, r, n)


def _windows():
    top = along_rail(np.linspace(0.50, -1.02, 80), 0.050)
    low = np.linspace(-1.230, 0.610, 50)
    pts = np.vstack([top, [[-1.335, float(belt(-1.335)) + 0.026]], np.stack([low, belt(low)], 1)])
    r = np.zeros(len(pts))
    r[79], r[80], r[81], r[-1] = 0.05, 0.020, 0.060, 0.014
    return corner(pts, r, 10)


WINDOWS = _windows()


def _door():
    frame = along_rail(np.linspace(0.58, -0.480, 50), 0.018)
    low = [[-0.560, 0.960], [-0.580, 0.80], [-0.560, 0.60], [-0.480, 0.320], [0.800, 0.300], [0.850, 0.46], [0.862, 0.64], [0.830, 0.80], [0.745, 0.890]]
    return corner(np.vstack([frame, low]), np.r_[np.zeros(49), 0.05, 0.05, 0.2, 0.25, 0.06, 0.07, 0.25, 0.25, 0.08, 0.03])


DOOR = _door()
VISOR = corner([(-0.585, 0.543), (0.585, 0.543), (0.600, 0.640), (-0.600, 0.640)], [0.012, 0.012, 0.014, 0.014])
LAMP = corner([(0.600, 0.545), (0.612, 0.642), (0.86, 0.655), (1.085, 0.676), (1.115, 0.662), (1.030, 0.600), (0.90, 0.562), (0.74, 0.547)], [0.012, 0.014, 0.3, 0.020, 0.012, 0.10, 0.12, 0.2])
MOUTH = corner([(-0.470, 0.205), (0.470, 0.205), (0.540, 0.352), (-0.540, 0.352)], [0.03, 0.03, 0.035, 0.035])
CURTAIN = corner([(0.635, 0.205), (0.930, 0.222), (0.985, 0.408), (0.935, 0.428), (0.690, 0.352)], [0.03, 0.03, 0.022, 0.03, 0.05])
VENT = corner([(1.020, 0.440), (1.060, 0.640), (1.035, 0.676), (0.985, 0.668), (0.960, 0.470), (0.985, 0.430)], [0.02, 0.02, 0.02, 0.02, 0.03, 0.02])
TAIL = corner([(0.400, 0.720), (0.400, 0.772), (0.72, 0.800), (1.065, 0.826), (1.090, 0.812), (1.010, 0.758), (0.86, 0.722), (0.62, 0.714)], [0.012, 0.012, 0.3, 0.018, 0.010, 0.10, 0.12, 0.2])
PLATE = corner([(-0.290, 0.508), (0.290, 0.508), (0.290, 0.644), (-0.290, 0.644)], 0.022)
lid_x = flow((-2.5, 0.640), (-2.25, 0.680), (-1.9, 0.700), (-1.5, 0.700))


def _split(p):
    return np.abs(p[:, 0]), p[:, 1], p[:, 2]


def arch(p, axle):
    """A wheel opening: a circle with a slightly flatter top."""
    ax, y, z = _split(p)
    return np.where(ax > 0.45, np.hypot((z - axle) * 0.99, (y - body.WHEEL) * 1.01) - body.ARCH, FAR)


side = lambda outline: lambda p: within(p[:, [2, 1]], outline)
front = lambda outline, flat=False: lambda p: np.where(p[:, 2] > 1.45, within(np.stack([np.abs(p[:, 0]), p[:, 1]], 1) if flat else on.s_front(p), outline), FAR)
back = lambda outline, flat=False: lambda p: np.where(p[:, 2] < -1.75, within(np.stack([np.abs(p[:, 0]), p[:, 1]], 1) if flat else on.s_back(p), outline), FAR)


def vent(p):
    return np.where(np.abs(p[:, 0]) > 0.5, within(p[:, [2, 1]], VENT), FAR)


def bonnet(p):
    """One large lid that takes the tops of the wings with it."""
    ax, y, z = _split(p)
    ahead = flow((0.0, 0.6640), (0.5, 0.6660), (0.8, 0.6760), (1.1, 0.700), (1.4, 0.740))(on.s_front(p)[:, 0]) - y
    beside = ax - flow((0.5, 0.772), (0.9, 0.782), (1.4, 0.792), (1.8, 0.760), (2.2, 0.68))(z)
    behind = 0.850 - 0.24 * ax**2 - z
    return np.where((y > 0.55) & (z > 0.3), smax(smax(np.where(z > 1.4, ahead, -FAR), beside, 0.04), behind, 0.03), FAR)


def windscreen(p):
    ax, y, z = _split(p)
    edge = ax - (rail_x(z) - 0.036)
    top = -0.060 - 0.20 * ax**2 - z
    low = z - (0.735 - 0.24 * ax**2)
    return np.where((y > 0.84) & (z > -0.6) & (z < 1.0), smax(smax(edge, top, 0.06), low, 0.03), FAR)


def backlight(p):
    ax, y, z = _split(p)
    edge = ax - (rail_x(np.maximum(z, -1.88)) - 0.095)
    return np.where((y > 0.90) & (z < -0.7), smax(smax(edge, z + 1.045 + 0.10 * ax**2, 0.08), -1.830 + 0.14 * ax**2 - z, 0.07), FAR)


def cowl(p):
    """The black panel with the wipers, between the screen and the bonnet."""
    ax, y, z = _split(p)
    return np.where((y > 0.82) & (z > 0.3) & (z < 1.1), np.maximum(np.maximum(0.735 - 0.24 * ax**2 - z, z - (0.850 - 0.24 * ax**2)), ax - 0.755), FAR)


def bumper_f(p):
    _, y, z = _split(p)
    return np.where(z > 0.9, 1.800 + (y - 0.46) * 0.42 - z, FAR)


def bumper_b(p):
    s = on.s_back(p)[:, 0]
    return np.where(p[:, 2] < -1.30, p[:, 1] - flow((0.3, 0.668), (0.7, 0.668), (1.1, 0.690), (1.5, 0.715))(s), FAR)


def gate(p):
    """The lid of the boot."""
    ax, y, z = _split(p)
    return np.where((z < -1.5) & (y > 0.6), smax(smax(ax - lid_x(z), 0.650 - y, 0.03), z + 1.895 - 0.14 * ax**2, 0.03), FAR)


sill = lambda p: np.where(np.abs(p[:, 2]) < 1.20, p[:, 1] - 0.290, FAR)
sill_black = lambda p: np.where(np.abs(p[:, 2]) < 1.20, p[:, 1] - 0.196, FAR)
front_black = lambda p: np.where(p[:, 2] > 1.4, p[:, 1] - 0.178, FAR)
back_black = lambda p: np.where(p[:, 2] < -1.3, p[:, 1] - 0.400 + 0.18 * step(np.abs(p[:, 0]), 0.60, 0.88), FAR)
pillar = lambda p: np.where((p[:, 1] > 0.85) & (p[:, 2] < 0) & (p[:, 2] > -1.0), np.abs(p[:, 2] + 0.535 + (p[:, 1] - 0.95) * 0.20) - 0.034, FAR)

CUTS = {
    "foot": lambda p: p[:, 1] - 0.138,
    "arch_f": lambda p: arch(p, body.AXLES[0]),
    "arch_b": lambda p: arch(p, body.AXLES[1]),
    "windows": side(WINDOWS),
    "door_f": side(DOOR),
    "headlamp": front(LAMP),
    "grille": front(VISOR, True),
    "mouth": front(MOUTH, True),
    "curtain": front(CURTAIN),
    "vent": vent,
    "taillamp": back(TAIL),
    "bonnet": bonnet,
    "windscreen": windscreen,
    "cowl": cowl,
    "backlight": backlight,
    "gate": gate,
    "plate": back(PLATE, True),
    "bumper_f": bumper_f,
    "bumper_b": bumper_b,
    "sill": sill,
    "sill_black": sill_black,
    "front_black": front_black,
    "back_black": back_black,
    "pillar": pillar,
}
PARTS = [
    ("gone", lambda i: i["foot"] | i["arch_f"] | i["arch_b"]),
    ("windscreen", lambda i: i["windscreen"]),
    ("pillar_b", lambda i: i["windows"] & i["pillar"]),
    ("glass_f", lambda i: i["windows"] & i["door_f"]),
    ("glass_c", lambda i: i["windows"]),
    ("headlamp", lambda i: i["headlamp"]),
    ("taillamp_g", lambda i: i["taillamp"] & i["gate"]),
    ("taillamp", lambda i: i["taillamp"]),
    ("grille", lambda i: i["grille"]),
    ("mouth", lambda i: i["mouth"]),
    ("curtain", lambda i: i["curtain"]),
    ("vent", lambda i: i["vent"]),
    ("backlight", lambda i: i["backlight"]),
    ("plate", lambda i: i["plate"]),
    ("cowl", lambda i: i["cowl"]),
    ("bonnet", lambda i: i["bonnet"]),
    ("door_f", lambda i: i["door_f"]),
    ("front_black", lambda i: i["bumper_f"] & i["front_black"]),
    ("bumper_f", lambda i: i["bumper_f"]),
    ("back_black", lambda i: i["bumper_b"] & i["back_black"]),
    ("bumper_b", lambda i: i["bumper_b"]),
    ("gate", lambda i: i["gate"]),
    ("sill_black", lambda i: i["sill"] & i["sill_black"]),
    ("sill", lambda i: i["sill"]),
    ("wing", lambda i: ~i["foot"]),
]
JOINTS = ("door_f", "bonnet", "cowl", "gate", "bumper_f", "bumper_b", "sill")
PAINT = ("wing", "bonnet", "door_f", "bumper_f", "bumper_b", "gate", "sill")


def panels(h=0.010):
    return Shell(body.skin, (-0.015, 0.120, -2.48), (1.02, 1.36, 2.42), CUTS, PARTS, JOINTS, h).panels()
