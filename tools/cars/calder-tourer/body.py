"""The outer skin of the Calder Tourer as one function. Front is +z, up is +y, the ground is y = 0."""

from __future__ import annotations

import numpy as np

from carkit.form import across, flow, length, smax, smin, soft_abs, step

AXLES = (1.49, -1.37)
WHEEL = 0.347
ARCH = 0.384
TRACK = 0.802

# The middle of each door handle
HANDLES = ((0.020, 0.862), (-1.010, 0.898))

# ------------------------------------------------------------ lines that run along the side: height, and half the width there
SILL = flow((-2.5, 0.21), (-1.4, 0.19), (0, 0.18), (1.5, 0.185), (2.4, 0.20)), flow((-2.5, 0.70), (-2.0, 0.826), (-1.4, 0.868), (0.0, 0.868), (1.3, 0.866), (2.0, 0.800), (2.45, 0.66))
LOW = flow((-2.5, 0.40), (-1.4, 0.365), (0.0, 0.325), (1.4, 0.300), (2.4, 0.30)), flow((-2.5, 0.765), (-2.0, 0.884), (-1.4, 0.912), (0.0, 0.904), (1.3, 0.908), (2.0, 0.848), (2.45, 0.72))
WAIST = flow((-2.5, 0.62), (-1.4, 0.590), (0.0, 0.560), (1.4, 0.535), (2.4, 0.53)), flow((-2.5, 0.780), (-2.0, 0.882), (-1.4, 0.902), (0.0, 0.886), (1.3, 0.896), (2.0, 0.846), (2.45, 0.735))
SHOULDER = flow((-2.5, 0.915), (-1.4, 0.880), (0.0, 0.832), (1.4, 0.778), (2.4, 0.738)), flow((-2.5, 0.797), (-2.0, 0.903), (-1.4, 0.935), (0.0, 0.930), (1.3, 0.930), (2.0, 0.868), (2.45, 0.728))
BELT = flow((-2.5, 1.060), (-1.4, 1.015), (0.0, 0.972), (1.4, 0.930), (2.4, 0.895)), flow((-2.5, 0.750), (-2.0, 0.848), (-1.4, 0.876), (0.0, 0.872), (1.3, 0.862), (2.0, 0.787), (2.45, 0.63))

# ------------------------------------------------------------ lines through the middle
hood = flow((-2.9, 1.20), (-2.4, 1.11), (-1.8, 1.015), (-1.0, 0.992), (0.0, 0.990), (0.6, 0.990), (1.1, 0.977), (1.7, 0.913), (2.2, 0.812), (2.6, 0.690))
roof = flow((0.9, 1.36), (0.45, 1.442), (-0.2, 1.482), (-0.9, 1.478), (-1.7, 1.445), (-2.5, 1.388))
nose = flow((0.05, 2.24), (0.17, 2.370, 0.16), (0.32, 2.424, 0.20), (0.56, 2.436, 0.07), (0.72, 2.400, 0.12), (0.86, 2.27), (0.98, 2.03))
tail = flow((0.05, 2.25), (0.20, 2.385, 0.16), (0.36, 2.430, 0.16), (0.60, 2.424, 0.10), (0.68, 2.398, 0.10), (0.96, 2.386, 0.16), (1.10, 2.335, 0.16), (1.25, 2.26))
# How far forward the windscreen and how far back the rear window are at a height
screen = flow((0.80, 1.375), (1.00, 1.000), (1.20, 0.618), (1.40, 0.225), (1.60, -0.20))
gate = flow((0.80, 2.42), (1.00, 2.345), (1.20, 2.243), (1.40, 2.120), (1.60, 1.97))

# ------------------------------------------------------------ lines seen from above
glass = flow((-2.5, -0.120), (-2.0, -0.058), (-1.4, -0.016), (-0.5, 0.0), (0.3, -0.010), (0.9, -0.055), (1.3, -0.110))
front_plan = flow((-0.25, 0.006), (0.0, 0.0), (0.25, 0.006), (0.50, 0.050), (0.70, 0.155), (0.84, 0.330), (0.94, 0.55))
back_plan = flow((-0.3, 0.004), (0.0, 0.0), (0.30, 0.004), (0.58, 0.040), (0.76, 0.118), (0.88, 0.250), (0.96, 0.42))
bonnet_line = flow((0.9, 0.610), (1.5, 0.565), (2.1, 0.475), (2.5, 0.40))


def side_x(y, z):
    """Half the width of the lower body at a height."""
    lines = [(-0.1, lambda t: SILL[1](t) - 0.12, None), (*SILL, 0.14), (*LOW, 0.07), (*WAIST, 0.50), (*SHOULDER, 0.050), (*BELT, 0.20), (1.3, lambda t: BELT[1](t) - 0.30, None)]
    x = across(y, z, lines)
    # Flanks swell around the wheels
    for axle in AXLES:
        r = length(z - axle, y - WHEEL)
        x = x + 0.012 * (1 - step(r, 0.405, 0.475)) * (1 - step(y, 0.66, 0.88))
    # Room for fingers behind the handles
    for at, high in HANDLES:
        x = x - 0.017 * np.exp(-(((z - at + 0.008) / 0.060) ** 4) - ((y - high + 0.004) / 0.026) ** 2)
    return x


def lower(ax, y, z):
    top = y - hood(z) + 0.045 * ax**2 + 0.11 * ax**6
    # The middle of the bonnet lies a little higher
    top = top - 0.0060 * (1 - np.tanh((ax - bonnet_line(z)) / 0.020)) * step(z, 0.9, 1.3) * (1 - step(z, 1.9, 2.4))
    solid = smax(ax - side_x(y, z), top, 0.115)
    solid = smax(solid, (z - nose(y) + front_plan(ax)) * 0.95, 0.13)
    solid = smax(solid, (-z - tail(y) + back_plan(ax)) * 0.95, 0.10)
    return smax(solid, 0.160 - y + 0.06 * (step(z, 1.9, 2.6) + step(-z, 1.8, 2.6)), 0.05)


def glass_x(y, z):
    return across(y, z, [(0.70, 0.898, None), (0.95, 0.868, 0.5), (1.18, 0.805, 0.6), (1.40, 0.703, 0.6), (1.62, 0.570, None)]) + glass(z)


def upper(ax, y, z, lip=True):
    """Above the belt. Without `lip`, the roof ends at the rear window."""
    sides = (ax - glass_x(y, z)) * 0.93
    front = (z - screen(y) + 0.20 * ax**2 + 0.10 * ax**4) * 0.46
    top = y - roof(z) + 0.050 * ax**2 + 0.14 * ax**6
    back = (-z - gate(y) + 0.085 * ax**2 + 0.30 * ax**6) * 0.88
    solid = smax(top, front, 0.13)
    solid = smax(solid, back, 0.055)
    solid = smax(solid, sides, 0.085)
    solid = smax(solid, 0.80 - y, 0.05)
    if not lip:
        return solid
    # The roof goes on over the rear window
    high = roof(z) - 0.050 * ax**2 - 0.14 * ax**6
    edge = smax(smax(y - high + 0.001, high - 0.030 + 0.16 * (z + 2.20) - y, 0.012), smax(-z - 2.262 + 0.11 * ax**2 + 0.5 * ax**6, ax - 0.585, 0.05), 0.014)
    return smin(solid, smax(edge, z + 1.99, 0.05), 0.022)


def skin(p):
    ax, y, z = soft_abs(p[:, 0], 1e-4), p[:, 1], p[:, 2]
    return smin(lower(ax, y, z), upper(ax, y, z), 0.035)
