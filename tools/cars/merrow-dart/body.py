"""The outer skin of the Merrow Dart as one function. Front is +z, up is +y, the ground is y = 0."""

from __future__ import annotations

import numpy as np

from carkit.field import curve, smax, smin, step

AXLES = (1.32, -1.32)
WHEEL = 0.317
TRACK = 0.775
# Middle of each door handle along the car
HANDLES = (0.045, -0.935)

# ------------------------------------------------------------ lines seen from the side
hood = curve((2.16, 0.716), (1.95, 0.792), (1.7, 0.853), (1.4, 0.905), (1.1, 0.944), (0.9, 0.962), (0.5, 0.97), (-0.5, 0.985), (-1.4, 1.005), (-1.95, 0.995), give=0.005)
roof = curve((0.5, 1.352), (0.1, 1.418), (-0.3, 1.447), (-0.7, 1.447), (-1.1, 1.426), (-1.5, 1.384), (-1.8, 1.343), give=0.003)
crease = curve((2.05, 0.705), (1.6, 0.752), (1.2, 0.778), (0.5, 0.805), (-0.5, 0.836), (-1.3, 0.862), (-2.05, 0.885), give=0.003)
# ------------------------------------------------------------ lines seen from above
widest = curve((2.1, 0.765), (1.8, 0.832), (1.5, 0.868), (1.2, 0.880), (0.5, 0.878), (-0.4, 0.880), (-1.1, 0.890), (-1.5, 0.884), (-1.8, 0.858), (-2.1, 0.800), give=0.003)
cabin = curve((1.2, 0.690), (0.9, 0.742), (0.5, 0.778), (0.0, 0.790), (-0.5, 0.786), (-1.0, 0.764), (-1.5, 0.716), (-1.9, 0.655), give=0.002)
# ------------------------------------------------------------ the nose and the tail from the side
nose = curve((0.16, 2.060), (0.24, 2.118), (0.34, 2.150), (0.46, 2.166), (0.57, 2.168), (0.66, 2.150), (0.74, 2.098), (0.82, 2.0), give=0.003)
gate = curve((0.50, 2.032), (0.62, 2.032), (0.75, 2.022), (0.88, 2.000), (1.0, 1.960), give=0.002)
tail = curve((0.16, 1.930), (0.26, 2.022), (0.36, 2.064), (0.48, 2.080), (0.58, 2.076), (0.66, 2.045), give=0.003)


def bend(x, a, b):
    """How far the nose or the tail falls back towards the sides."""
    return a * x**2 + b * x**8


def side(ax, y, z):
    """Distance past the side of the lower body."""
    ys, xs = crease(z), widest(z)
    up = y - ys
    # Two faces meet in the shoulder line
    above = xs - 0.34 * up - 0.85 * up * np.abs(up)
    below = xs + 0.13 * up + 0.16 * up**2
    face = smin(above, below, 0.030)
    # The sill comes out again below the doors
    line = 0.395 - 0.045 * np.clip((z + 0.95) / 1.9, 0, 1)
    sill = xs - 0.010 - 0.30 * (y - line + 0.06)
    face = smax(face, sill, 0.022)
    # Flanks swell around the wheels
    for axle in AXLES:
        r = np.hypot(z - axle, y - WHEEL)
        swell = np.maximum(r - 0.335, 0) / 0.15
        face = smax(face, xs + 0.008 - 0.030 * swell**2, 0.03)
    # Room for fingers behind the handles
    for at in HANDLES:
        t = ((z - at + 0.01) / 0.088) ** 2 + ((y - ys + 0.004) / 0.036) ** 2
        face = face - 0.019 * np.maximum(1 - t, 0) ** 3
    return ax - face


def lower(ax, y, z):
    top = y - hood(z) + 0.055 * ax**2 + 0.10 * ax**6
    # Two soft ridges run up the bonnet to the pillars
    ridge = ax - (0.44 + 0.10 * (1.9 - z))
    top = top - 0.010 * (1 / (1 + np.exp(-ridge / 0.06)) - 1) * step((z - 0.6) / 0.4) * step((2.16 - z) / 0.7) - 0.004
    solid = smax(side(ax, y, z), top, 0.085)
    solid = smax(solid, z - nose(y) + bend(ax, 0.155, 0.95), 0.10)
    back = -z - gate(y) + bend(ax, 0.10, 0.62)
    bumper = smax(-z - tail(y) + bend(ax, 0.105, 0.66), y - 0.612 - 0.02 * ax**2, 0.050)
    back = smin(back, bumper, 0.03)
    solid = smax(solid, back, 0.085)
    return smax(solid, 0.175 - y + 0.05 * np.clip(np.abs(z) - 1.75, 0, 1), 0.06)


def screen(ax, z):
    """How high the plane of the windscreen is."""
    lean = 1.0 - z - 0.20 * ax**2
    return 0.962 + 0.528 * lean - 0.05 * lean**2


def upper(ax, y, z):
    # Below the belt the cabin goes straight down inside the doors
    h = smax(y - 0.97, -0.05, 0.06)
    sides = ax - cabin(z) + 0.36 * h + 0.22 * h * np.abs(h)
    top = smax((y - screen(ax, z)) / 1.11, y - roof(z) + 0.055 * ax**2 + 0.20 * ax**6, 0.16)
    solid = smax(sides, top, 0.085)
    rise = smax(y, 0.88, 0.12) - 1.0
    glass = (-z - (1.925 - 0.62 * rise - 0.10 * rise**2) + bend(ax, 0.13, 0.9)) / 1.17
    return smax(smax(solid, glass, 0.10), z - 1.25, 0.1)


def skin(p):
    ax, y, z = np.sqrt(p[:, 0] ** 2 + 1e-8), p[:, 1], p[:, 2]
    # The screen meets the bonnet in a tight corner, hidden below the wipers. Elsewhere the cabin flows into the body.
    corner = step((z - 0.75) / 0.2) * step((0.76 - ax) / 0.12)
    soft = 0.028 - 0.016 * corner + 0.016 * step((z - 0.55) / 0.3) * (1 - corner) + 0.072 * step((-1.25 - z) / 0.45)
    return smin(lower(ax, y, z), upper(ax, y, z), soft)
