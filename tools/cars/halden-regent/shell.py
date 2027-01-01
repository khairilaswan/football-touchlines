"""The lines on the skin of the Regent: doors, lids, lamps and glass."""

from __future__ import annotations

import numpy as np

import body
from carkit.field import rounded
from carkit.fit import within
from carkit.form import flow, smax, step
from carkit.panels import Places, Shell, rail

on = Places(body.skin, 2.46, 2.46)
FAR = 1.0


def _rest(ax, y, z):
    top, front, back = body.rest(ax, y, z)
    return np.maximum(np.maximum(top, front), back)


_z = np.linspace(-1.95, 1.00, 240)
_y, _x = rail(body.glass_x, _rest, _z, 0.95, 1.55)
rail_y = lambda z: np.interp(z, _z, _y)
rail_x = lambda z: np.interp(z, _z, _x)


def along_rail(z, off):
    """Points `off` metres below the rail, measured across it."""
    slope = (rail_y(z + 0.01) - rail_y(z - 0.01)) / 0.02
    k = np.sqrt(1 + slope**2)
    return np.stack([z + off * slope / k, rail_y(z) - off / k], 1)


# ------------------------------------------------------------ outlines: on the side (z, y), on the face (x, y), on lamps (way round the corner, y)
belt = flow((-2.5, 1.060), (-1.4, 1.022), (-0.5, 1.004), (0.3, 0.994), (1.1, 0.982))
corner = lambda pts, r, n=8: rounded(pts, r, n)


def _windows():
    top = along_rail(np.linspace(0.80, -1.36, 90), 0.058)
    low = np.linspace(-1.490, 0.955, 50)
    end = np.array([[-1.475, float(belt(-1.49)) + 0.085]])
    pts = np.vstack([top, end, np.stack([low, belt(low)], 1)])
    r = np.zeros(len(pts))
    r[89], r[90], r[91], r[-1] = 0.05, 0.08, 0.030, 0.016
    return corner(pts, r, 10)


WINDOWS = _windows()


def _door_front():
    frame = along_rail(np.linspace(0.90, -0.115, 50), 0.024)
    low = [[-0.072, 0.97], [-0.056, 0.82], [-0.054, 0.62], [-0.060, 0.345], [1.080, 0.330], [1.110, 0.50], [1.128, 0.70], [1.120, 0.86], [1.055, 0.955]]
    return corner(np.vstack([frame, low]), np.r_[np.zeros(49), 0.03, 0.2, 0.1, 0.1, 0.045, 0.065, 0.3, 0.2, 0.06, 0.03])


def _door_back():
    frame = along_rail(np.linspace(-0.115, -1.40, 50), 0.024)
    low = [[-1.530, 1.11], [-1.480, 0.99], [-1.350, 0.90], [-1.140, 0.74], [-1.050, 0.56], [-1.020, 0.352], [-0.060, 0.345], [-0.054, 0.62], [-0.056, 0.82], [-0.072, 0.97]]
    return corner(np.vstack([frame, low]), np.r_[0.03, np.zeros(48), 0.10, 0.06, 0.08, 0.2, 0.25, 0.2, 0.045, 0.045, 0.1, 0.1, 0.2])


DOOR_F, DOOR_B = _door_front(), _door_back()
GRILLE = corner([(-0.415, 0.520), (0.415, 0.520), (0.470, 0.845), (-0.470, 0.845)], [0.035, 0.035, 0.045, 0.045], 10)
LAMP = corner([(0.560, 0.712), (0.560, 0.838), (0.84, 0.846), (1.120, 0.850), (1.150, 0.830), (1.115, 0.738), (1.02, 0.716), (0.80, 0.708)], [0.018, 0.022, 0.3, 0.022, 0.016, 0.05, 0.07, 0.3])
MOUTH = corner([(-0.480, 0.235), (0.480, 0.235), (0.455, 0.335), (-0.455, 0.335)], 0.022)
CURTAIN = corner([(0.600, 0.246), (0.930, 0.262), (0.905, 0.345), (0.580, 0.335)], [0.02, 0.022, 0.02, 0.02])
TAIL = corner([(0.455, 0.800), (0.455, 0.948), (0.80, 0.958), (1.060, 0.955), (1.085, 0.930), (1.030, 0.822), (0.960, 0.792), (0.72, 0.794)], [0.018, 0.018, 0.3, 0.025, 0.018, 0.05, 0.06, 0.3])
PLATE = corner([(-0.290, 0.655), (0.290, 0.655), (0.290, 0.792), (-0.290, 0.792)], 0.022)
SKY = corner([(-0.430, 0.190), (0.430, 0.190), (0.430, -0.285), (-0.430, -0.285)], 0.05, 10)
lid_x = flow((-2.75, 0.700), (-2.45, 0.738), (-2.1, 0.772), (-1.7, 0.790))


def _split(p):
    return np.abs(p[:, 0]), p[:, 1], p[:, 2]


def arch(p, axle):
    """A wheel opening: a circle with a slightly flatter top."""
    ax, y, z = _split(p)
    return np.where(ax > 0.45, np.hypot((z - axle) * 0.99, (y - body.WHEEL) * 1.01) - body.ARCH, FAR)


side = lambda outline: lambda p: within(p[:, [2, 1]], outline)
front = lambda outline, flat=False: lambda p: np.where(p[:, 2] > 1.7, within(np.stack([np.abs(p[:, 0]), p[:, 1]], 1) if flat else on.s_front(p), outline), FAR)
back = lambda outline, flat=False: lambda p: np.where(p[:, 2] < -1.9, within(np.stack([np.abs(p[:, 0]), p[:, 1]], 1) if flat else on.s_back(p), outline), FAR)


def bonnet(p):
    ax, y, z = _split(p)
    ahead = flow((0.0, 0.8700), (0.4, 0.8690), (0.8, 0.8640), (1.2, 0.868))(on.s_front(p)[:, 0]) - y
    beside = ax - flow((0.9, 0.800), (1.4, 0.800), (1.9, 0.778), (2.3, 0.726), (2.6, 0.67))(z)
    behind = 1.190 - 0.20 * ax**2 - z
    return np.where((y > 0.62) & (z > 0.6), smax(smax(np.where(z > 1.7, ahead, -FAR), beside, 0.03), behind, 0.03), FAR)


def windscreen(p):
    ax, y, z = _split(p)
    edge = ax - (rail_x(z) - 0.040)
    top = 0.305 - 0.17 * ax**2 - z
    low = z - (1.085 - 0.20 * ax**2)
    return np.where((y > 0.92) & (z > -0.3) & (z < 1.4), smax(smax(edge, top, 0.06), low, 0.03), FAR)


def backlight(p):
    ax, y, z = _split(p)
    edge = ax - (rail_x(np.maximum(z, -1.90)) - 0.075)
    return np.where((y > 1.03) & (z < -0.9), smax(smax(edge, z + 1.355 + 0.14 * ax**2, 0.07), -2.075 + 0.17 * ax**2 - z, 0.05), FAR)


def cowl(p):
    """The black panel with the wipers, between the screen and the bonnet."""
    ax, y, z = _split(p)
    return np.where((y > 0.90) & (z > 0.5) & (z < 1.4), np.maximum(np.maximum(1.085 - 0.20 * ax**2 - z, z - (1.190 - 0.20 * ax**2)), ax - 0.780), FAR)


def bumper_f(p):
    _, y, z = _split(p)
    return np.where(z > 0.9, 1.985 + (y - 0.46) * 0.42 - z, FAR)


def bumper_b(p):
    s = on.s_back(p)[:, 0]
    return np.where(p[:, 2] < -1.35, p[:, 1] - flow((0.3, 0.622), (0.7, 0.622), (1.1, 0.632), (1.5, 0.640))(s), FAR)


def gate(p):
    """The lid of the boot."""
    ax, y, z = _split(p)
    return np.where((z < -1.5) & (y > 0.5), smax(smax(ax - lid_x(z), 0.606 - y, 0.03), z + 2.165 - 0.17 * ax**2, 0.03), FAR)


sill = lambda p: np.where(np.abs(p[:, 2]) < 1.35, p[:, 1] - 0.320, FAR)
front_black = lambda p: np.where(p[:, 2] > 1.5, p[:, 1] - 0.214, FAR)
back_black = lambda p: np.where(p[:, 2] < -1.4, p[:, 1] - 0.315 + 0.06 * step(np.abs(p[:, 0]), 0.62, 0.86), FAR)
pillar = lambda p: np.where((p[:, 1] > 0.9) & (np.abs(p[:, 2]) < 0.6), np.abs(p[:, 2] + 0.120 + (p[:, 1] - 0.95) * 0.07) - 0.064, FAR)
pillar_c = lambda p: np.where(p[:, 1] > 0.9, np.abs(p[:, 2] + 1.150 + (p[:, 1] - 1.00) * 0.10) - 0.014, FAR)
sky = lambda p: np.where(p[:, 1] > 1.3, within(p[:, [0, 2]], SKY), FAR)

CUTS = {
    "foot": lambda p: p[:, 1] - 0.172,
    "arch_f": lambda p: arch(p, body.AXLES[0]),
    "arch_b": lambda p: arch(p, body.AXLES[1]),
    "windows": side(WINDOWS),
    "door_f": side(DOOR_F),
    "door_b": side(DOOR_B),
    "headlamp": front(LAMP),
    "grille": front(GRILLE, True),
    "mouth": front(MOUTH, True),
    "curtain": front(CURTAIN),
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
    "front_black": front_black,
    "back_black": back_black,
    "pillar": pillar,
    "pillar_c": pillar_c,
    "sky": sky,
}
PARTS = [
    ("gone", lambda i: i["foot"] | i["arch_f"] | i["arch_b"]),
    ("windscreen", lambda i: i["windscreen"]),
    ("sky", lambda i: i["sky"]),
    ("pillar_b", lambda i: i["windows"] & i["pillar"]),
    ("pillar_c", lambda i: i["windows"] & i["pillar_c"]),
    ("glass_f", lambda i: i["windows"] & i["door_f"]),
    ("glass_c", lambda i: i["windows"] & i["door_b"]),
    ("glass_x", lambda i: i["windows"]),
    ("headlamp", lambda i: i["headlamp"]),
    ("taillamp_g", lambda i: i["taillamp"] & i["gate"]),
    ("taillamp", lambda i: i["taillamp"]),
    ("grille", lambda i: i["grille"]),
    ("mouth", lambda i: i["mouth"]),
    ("curtain", lambda i: i["curtain"]),
    ("backlight", lambda i: i["backlight"]),
    ("plate", lambda i: i["plate"]),
    ("cowl", lambda i: i["cowl"]),
    ("bonnet", lambda i: i["bonnet"]),
    ("door_f", lambda i: i["door_f"]),
    ("door_b", lambda i: i["door_b"]),
    ("front_black", lambda i: i["bumper_f"] & i["front_black"]),
    ("bumper_f", lambda i: i["bumper_f"]),
    ("back_black", lambda i: i["bumper_b"] & i["back_black"]),
    ("bumper_b", lambda i: i["bumper_b"]),
    ("gate", lambda i: i["gate"]),
    ("sill", lambda i: i["sill"]),
    ("wing", lambda i: ~i["foot"]),
]
JOINTS = ("door_f", "door_b", "bonnet", "cowl", "gate", "bumper_f", "bumper_b", "sill")
PAINT = ("wing", "bonnet", "door_f", "door_b", "bumper_f", "bumper_b", "gate", "sill")


def panels(h=0.010):
    return Shell(body.skin, (-0.015, 0.155, -2.64), (1.00, 1.53, 2.64), CUTS, PARTS, JOINTS, h).panels()
