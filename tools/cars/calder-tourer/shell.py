"""The lines on the skin of the Tourer: doors, lids, lamps and glass."""

from __future__ import annotations

import numpy as np

import body
from carkit.field import rounded
from carkit.fit import within
from carkit.form import flow, smax, step
from carkit.panels import Places, Shell, rail

on = Places(body.skin, 2.30, 2.30)
FAR = 1.0


def _rest(ax, y, z):
    front = (z - body.screen(y) + 0.20 * ax**2 + 0.10 * ax**4) * 0.46
    back = (-z - body.gate(y) + 0.085 * ax**2 + 0.30 * ax**6) * 0.88
    return np.maximum(np.maximum(y - body.roof(z) + 0.050 * ax**2 + 0.14 * ax**6, front), back)


_z = np.linspace(-2.12, 0.94, 240)
_y, _x = rail(body.glass_x, _rest, _z, 0.95, 1.55)
rail_y = lambda z: np.interp(z, _z, _y)
rail_x = lambda z: np.interp(z, _z, _x)


def along_rail(z, off):
    """Points `off` metres below the rail, measured across it."""
    slope = (rail_y(z + 0.01) - rail_y(z - 0.01)) / 0.02
    k = np.sqrt(1 + slope**2)
    return np.stack([z + off * slope / k, rail_y(z) - off / k], 1)


# ------------------------------------------------------------ outlines: on the side (z, y), on the face (x, y), on lamps (way round the corner, y)
belt = flow((-2.5, 1.066), (-1.4, 1.022), (-0.5, 0.998), (0.3, 0.985), (1.0, 0.975))
corner = lambda pts, r, n=8: rounded(pts, r, n)


def _windows():
    top = along_rail(np.linspace(0.70, -1.72, 90), 0.062)
    low = np.linspace(-1.995, 0.855, 50)
    end = np.array([[-1.905, float(rail_y(-1.905)) - 0.064]])
    pts = np.vstack([top, end, np.stack([low, belt(low)], 1)])
    r = np.zeros(len(pts))
    r[90], r[91], r[-1] = 0.045, 0.040, 0.018
    return corner(pts, r, 10)


WINDOWS = _windows()


def _door_front():
    frame = along_rail(np.linspace(0.80, -0.165, 50), 0.026)
    low = [[-0.122, 0.97], [-0.106, 0.82], [-0.104, 0.62], [-0.110, 0.345], [0.930, 0.330], [0.958, 0.50], [0.985, 0.70], [0.985, 0.88], [0.935, 0.952]]
    pts = np.vstack([frame, low])
    return corner(pts, np.r_[np.zeros(49), 0.03, 0.2, 0.1, 0.1, 0.045, 0.065, 0.3, 0.2, 0.05, 0.03])


def _door_back():
    frame = along_rail(np.linspace(-0.165, -1.13, 50), 0.026)
    low = [[-1.285, 1.24], [-1.250, 1.06], [-1.155, 0.90], [-1.030, 0.72], [-0.965, 0.54], [-0.945, 0.352], [-0.110, 0.345], [-0.104, 0.62], [-0.106, 0.82], [-0.122, 0.97]]
    return corner(np.vstack([frame, low]), np.r_[0.03, np.zeros(48), 0.07, 0.10, 0.2, 0.3, 0.3, 0.15, 0.045, 0.045, 0.1, 0.1, 0.2])


DOOR_F, DOOR_B = _door_front(), _door_back()
LAMP = corner([(0.405, 0.630), (0.395, 0.722), (0.72, 0.742), (1.075, 0.768), (1.125, 0.748), (1.060, 0.672), (0.96, 0.640), (0.70, 0.626)], [0.016, 0.016, 0.3, 0.02, 0.012, 0.06, 0.08, 0.3])
GRILLE = corner([(-0.358, 0.606), (0.358, 0.606), (0.350, 0.716), (-0.350, 0.716)], 0.022)
MOUTH = corner([(-0.625, 0.240), (0.625, 0.240), (0.545, 0.402), (-0.545, 0.402)], [0.03, 0.03, 0.035, 0.035])
CURTAIN = corner([(0.800, 0.262), (0.880, 0.262), (0.935, 0.480), (0.855, 0.492)], [0.02, 0.02, 0.018, 0.018])
TAIL = corner([(0.300, 0.806), (0.300, 0.905), (0.62, 0.926), (1.005, 0.962), (1.040, 0.948), (0.985, 0.862), (0.900, 0.812), (0.62, 0.800)], [0.014, 0.014, 0.3, 0.02, 0.012, 0.06, 0.06, 0.3])
WINDOW = corner([(-0.622, 1.100), (0.622, 1.100), (0.558, 1.400), (-0.558, 1.400)], [0.05, 0.05, 0.05, 0.05], 10)
PLATE = corner([(-0.285, 0.640), (0.285, 0.640), (0.285, 0.776), (-0.285, 0.776)], 0.022)
SKY = corner([(-0.445, 0.150), (0.445, 0.150), (0.445, -1.180), (-0.445, -1.180)], [0.09, 0.09, 0.05, 0.05], 10)
_gate = flow((0.55, 0.585), (0.66, 0.592), (0.80, 0.606), (0.95, 0.655), (1.06, 0.735), (1.20, 0.760), (1.45, 0.735))


def _split(p):
    return np.abs(p[:, 0]), p[:, 1], p[:, 2]


def arch(p, axle):
    """A wheel opening: a circle with a slightly flatter top."""
    ax, y, z = _split(p)
    return np.where(ax > 0.45, np.hypot((z - axle) * 0.99, (y - body.WHEEL) * 1.01) - body.ARCH, FAR)


side = lambda outline: lambda p: within(p[:, [2, 1]], outline)
front = lambda outline, flat=False: lambda p: np.where(p[:, 2] > 1.5, within(np.stack([np.abs(p[:, 0]), p[:, 1]], 1) if flat else on.s_front(p), outline), FAR)
back = lambda outline, flat=False, low=0.0: lambda p: np.where((p[:, 2] < -1.3) & (p[:, 1] > low), within(np.stack([np.abs(p[:, 0]), p[:, 1]], 1) if flat else on.s_back(p), outline), FAR)


def bonnet(p):
    ax, y, z = _split(p)
    ahead = flow((0.0, 0.7560), (0.4, 0.7590), (0.8, 0.7735), (1.2, 0.800))(on.s_front(p)[:, 0]) - y
    beside = ax - flow((0.8, 0.775), (1.2, 0.772), (1.7, 0.752), (2.1, 0.705), (2.4, 0.66))(z)
    behind = 1.078 - 0.20 * ax**2 - z
    return np.where((y > 0.62) & (z > 0.6), smax(smax(np.where(z > 1.5, ahead, -FAR), beside, 0.03), behind, 0.03), FAR)


def windscreen(p):
    ax, y, z = _split(p)
    edge = ax - (rail_x(z) - 0.040)
    top = 0.245 - 0.17 * ax**2 - z
    low = z - (0.985 - 0.20 * ax**2)
    return np.where((y > 0.92) & (z > -0.3) & (z < 1.3), smax(smax(edge, top, 0.06), low, 0.03), FAR)


def cowl(p):
    """The black panel with the wipers, between the screen and the bonnet."""
    ax, y, z = _split(p)
    return np.where((y > 0.90) & (z > 0.5) & (z < 1.3), np.maximum(np.maximum(0.985 - 0.20 * ax**2 - z, z - (1.078 - 0.20 * ax**2)), ax - 0.765), FAR)


def bumper_f(p):
    """Everything ahead of a line from the lamp down to the wheel."""
    _, y, z = _split(p)
    return np.where(z > 0.9, 1.800 + (y - 0.46) * 0.50 - z, FAR)


def bumper_b(p):
    s = on.s_back(p)[:, 0]
    return np.where(p[:, 2] < -1.25, p[:, 1] - flow((0.3, 0.618), (0.7, 0.618), (1.1, 0.630), (1.5, 0.640))(s), FAR)


def gate(p):
    """The tailgate, as far as the line round the corner."""
    _, y, z = _split(p)
    return np.where(z < -1.2, np.maximum(smax(on.s_back(p)[:, 0] - _gate(y), 0.600 - y, 0.03), z + 2.062 + 0.10 * p[:, 0] ** 2), FAR)


def ditch(p):
    """The lines along the roof that the rails stand on."""
    ax, y, z = _split(p)
    return np.where((y > 1.2) & (z < 0.15), np.maximum(np.abs(ax - rail_x(z) + 0.048) - 0.0050, -z - 2.00), FAR)


sill = lambda p: np.where(np.abs(p[:, 2]) < 1.25, p[:, 1] - 0.320, FAR)
front_black = lambda p: np.where(p[:, 2] > 1.5, p[:, 1] - 0.222 - 0.07 * step(np.abs(p[:, 0]), 0.62, 0.95), FAR)
back_black = lambda p: np.where(p[:, 2] < -1.4, p[:, 1] - 0.395 + 0.13 * step(np.abs(p[:, 0]), 0.60, 0.80), FAR)
pillar = lambda p: np.where((p[:, 1] > 0.9) & (np.abs(p[:, 2]) < 0.6), np.abs(p[:, 2] + 0.172 + (p[:, 1] - 0.95) * 0.07) - 0.064, FAR)
pillar_c = lambda p: np.where(p[:, 1] > 0.9, np.abs(p[:, 2] + 1.222 + (p[:, 1] - 1.00) * 0.16) - 0.052, FAR)
lip = lambda p: np.where((p[:, 1] > 1.28) & (p[:, 2] < -2.0), p[:, 2] + 2.062 + 0.10 * p[:, 0] ** 2, FAR)
sky = lambda p: np.where(p[:, 1] > 1.3, within(p[:, [0, 2]], SKY), FAR)
sky_bar = lambda p: np.where(p[:, 1] > 1.3, np.abs(p[:, 2] + 0.455) - 0.030, FAR)

CUTS = {
    "foot": lambda p: p[:, 1] - 0.172,
    "arch_f": lambda p: arch(p, body.AXLES[0]),
    "arch_b": lambda p: arch(p, body.AXLES[1]),
    "windows": side(WINDOWS),
    "door_f": side(DOOR_F),
    "door_b": side(DOOR_B),
    "headlamp": front(LAMP),
    "grille": front(GRILLE),
    "mouth": front(MOUTH, True),
    "curtain": front(CURTAIN),
    "taillamp": back(TAIL),
    "bonnet": bonnet,
    "windscreen": windscreen,
    "cowl": cowl,
    "backlight": back(WINDOW, True, 0.95),
    "gate": gate,
    "lip": lip,
    "plate": back(PLATE, True),
    "bumper_f": bumper_f,
    "bumper_b": bumper_b,
    "sill": sill,
    "ditch": ditch,
    "front_black": front_black,
    "back_black": back_black,
    "pillar": pillar,
    "pillar_c": pillar_c,
    "sky": sky,
    "sky_bar": sky_bar,
}
PARTS = [
    ("gone", lambda i: i["foot"] | i["arch_f"] | i["arch_b"]),
    ("windscreen", lambda i: i["windscreen"]),
    ("sky_bar", lambda i: i["sky"] & i["sky_bar"]),
    ("sky", lambda i: i["sky"]),
    ("pillar_b", lambda i: i["windows"] & i["pillar"]),
    ("pillar_c", lambda i: i["windows"] & i["pillar_c"]),
    ("glass_f", lambda i: i["windows"] & i["door_f"]),
    ("glass_b", lambda i: i["windows"] & i["door_b"]),
    ("glass_c", lambda i: i["windows"]),
    ("headlamp", lambda i: i["headlamp"]),
    ("taillamp_g", lambda i: i["taillamp"] & i["gate"]),
    ("taillamp", lambda i: i["taillamp"]),
    ("grille", lambda i: i["grille"]),
    ("mouth", lambda i: i["mouth"]),
    ("curtain", lambda i: i["curtain"]),
    ("lip", lambda i: i["lip"] & ~i["backlight"]),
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
    ("ditch", lambda i: i["ditch"]),
    ("wing", lambda i: ~i["foot"]),
]
JOINTS = ("door_f", "door_b", "bonnet", "cowl", "gate", "bumper_f", "bumper_b", "sill")
PAINT = ("wing", "bonnet", "door_f", "door_b", "bumper_f", "bumper_b", "gate", "sill")


def panels(h=0.010):
    return Shell(body.skin, (-0.015, 0.155, -2.50), (0.99, 1.53, 2.50), CUTS, PARTS, JOINTS, h).panels()
