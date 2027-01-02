"""The outer skin of the Halden Regent as one function. Front is +z, up is +y, the ground is y = 0."""

from __future__ import annotations

from carkit.form import across, bump, flow, length, smax, smin, soft_abs, step

AXLES = (1.655, -1.465)
WHEEL = 0.360
ARCH = 0.393
TRACK = 0.826

# The middle of each door handle
HANDLES = ((0.040, 0.868), (-1.055, 0.890))

# ------------------------------------------------------------ lines that run along the side: height, and half the width there
SILL = flow((-2.7, 0.23), (-1.5, 0.20), (0, 0.185), (1.7, 0.19), (2.6, 0.22)), flow((-2.7, 0.70), (-2.1, 0.845), (-1.5, 0.892), (0.0, 0.890), (1.5, 0.890), (2.1, 0.830), (2.6, 0.68))
LOW = flow((-2.7, 0.37), (-1.5, 0.345), (0.0, 0.325), (1.6, 0.325), (2.6, 0.34)), flow((-2.7, 0.765), (-2.1, 0.900), (-1.5, 0.938), (0.0, 0.930), (1.5, 0.936), (2.1, 0.880), (2.6, 0.735))
WAIST = flow((-2.7, 0.62), (-1.5, 0.610), (0.0, 0.600), (1.6, 0.600), (2.6, 0.60)), flow((-2.7, 0.785), (-2.1, 0.908), (-1.5, 0.938), (0.0, 0.922), (1.5, 0.932), (2.1, 0.882), (2.6, 0.745))
SHOULDER = flow((-2.7, 0.922), (-1.5, 0.902), (0.0, 0.876), (1.6, 0.852), (2.6, 0.828)), flow((-2.7, 0.795), (-2.1, 0.918), (-1.5, 0.962), (0.0, 0.966), (1.5, 0.957), (2.1, 0.896), (2.6, 0.755))
BELT = flow((-2.7, 1.038), (-1.5, 1.012), (0.0, 0.980), (1.6, 0.948), (2.6, 0.915)), flow((-2.7, 0.725), (-2.1, 0.850), (-1.5, 0.898), (0.0, 0.910), (1.5, 0.888), (2.1, 0.822), (2.6, 0.68))

# ------------------------------------------------------------ lines through the middle
hood = flow((-3.1, 0.950), (-2.55, 1.018), (-2.1, 1.045), (-1.6, 1.034), (-0.8, 1.006), (0.6, 1.006), (1.2, 0.998), (1.8, 0.966), (2.3, 0.912), (2.7, 0.850))
roof = flow((1.2, 1.325), (0.70, 1.428), (0.10, 1.486), (-0.55, 1.490), (-1.20, 1.438), (-1.75, 1.322), (-2.3, 1.15))
nose = flow((0.05, 2.34), (0.19, 2.500, 0.16), (0.34, 2.555, 0.18), (0.60, 2.590, 0.30), (0.80, 2.580, 0.14), (0.895, 2.535, 0.10), (1.02, 2.28))
tail = flow((0.05, 2.36), (0.21, 2.505, 0.16), (0.38, 2.560, 0.18), (0.66, 2.585, 0.20), (0.83, 2.580, 0.12), (0.97, 2.600, 0.10), (1.09, 2.50))
# How far forward the windscreen and how far back the rear window are at a height
screen = flow((0.80, 1.510), (1.00, 1.100), (1.20, 0.700), (1.40, 0.275), (1.60, -0.20))
gate = flow((0.80, 2.580), (1.00, 2.230), (1.20, 1.860), (1.40, 1.420), (1.60, 0.90))

# ------------------------------------------------------------ lines seen from above
glass = flow((-2.5, -0.170), (-2.0, -0.090), (-1.4, -0.030), (-0.5, 0.0), (0.4, -0.006), (1.0, -0.050), (1.5, -0.110))
front_plan = flow((-0.25, 0.005), (0.0, 0.0), (0.25, 0.005), (0.50, 0.036), (0.72, 0.135), (0.87, 0.310), (0.97, 0.53))
back_plan = flow((-0.3, 0.004), (0.0, 0.0), (0.30, 0.004), (0.58, 0.034), (0.78, 0.112), (0.90, 0.240), (0.98, 0.41))


def side_x(y, z):
    """Half the width of the lower body at a height."""
    lines = [(-0.1, lambda t: SILL[1](t) - 0.12, None), (*SILL, 0.14), (*LOW, 0.08), (*WAIST, 0.46), (*SHOULDER, 0.060), (*BELT, 0.16), (1.36, lambda t: BELT[1](t) - 0.28, None)]
    x = across(y, z, lines)
    for axle in AXLES:
        r = length(z - axle, y - WHEEL)
        x = x + 0.008 * (1 - step(r, 0.415, 0.50)) * (1 - step(y, 0.70, 0.90))
    # Room for fingers behind the handles
    for at, high in HANDLES:
        x = x - 0.015 * bump((z - at) / 0.070, 1.0) ** 1.0 * bump((y - high + 0.006) / 0.024, 1.0)
    return x


def lower(ax, y, z):
    top = y - hood(z) + 0.040 * ax**2 + 0.10 * ax**6
    # A low spine along the bonnet, and a hollow on each side of it
    top = top - 0.0055 * (bump(ax, 0.13) - 0.55 * bump(ax - 0.40, 0.15)) * step(z, 1.0, 1.4) * (1 - step(z, 2.35, 2.6))
    solid = smax(ax - side_x(y, z), top, 0.095)
    solid = smax(solid, (z - nose(y) + front_plan(ax)) * 0.97, 0.10)
    solid = smax(solid, (-z - tail(y) + back_plan(ax)) * 0.97, 0.075)
    return smax(solid, 0.160 - y + 0.06 * (step(z, 2.05, 2.75) + step(-z, 1.95, 2.75)), 0.05)


def glass_x(y, z):
    return across(y, z, [(0.74, 0.930, None), (0.99, 0.900, 0.5), (1.20, 0.826, 0.6), (1.42, 0.708, 0.6), (1.62, 0.570, None)]) + glass(z)


def rest(ax, y, z):
    """Below zero under the roof and between the two screens."""
    front = (z - screen(y) + 0.20 * ax**2 + 0.10 * ax**4) * 0.44
    back = (-z - gate(y) + 0.16 * ax**2 + 0.20 * ax**6) * 0.45
    return y - roof(z) + 0.050 * ax**2 + 0.14 * ax**6, front, back


def upper(ax, y, z):
    top, front, back = rest(ax, y, z)
    solid = smax(smax(top, front, 0.13), back, 0.16)
    solid = smax(solid, (ax - glass_x(y, z)) * 0.93, 0.080)
    return smax(solid, 0.86 - y, 0.05)


def skin(p):
    ax, y, z = soft_abs(p[:, 0], 1e-4), p[:, 1], p[:, 2]
    return smin(lower(ax, y, z), upper(ax, y, z), 0.030)
