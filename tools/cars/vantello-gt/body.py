"""The outer skin of the Vantello GT as one function. Front is +z, up is +y, the ground is y = 0."""

from __future__ import annotations

from carkit.form import across, bump, flow, length, smax, smin, soft_abs, step

AXLES = (1.500, -1.290)
WHEEL = 0.362
ARCH = 0.392
TRACK = 0.812

# The middle of each door handle
HANDLES = ((-0.330, 0.800),)

# ------------------------------------------------------------ lines that run along the side: height, and half the width there
SILL = flow((-2.5, 0.19), (-1.3, 0.165), (0, 0.150), (1.5, 0.150), (2.4, 0.16)), flow((-2.5, 0.72), (-2.0, 0.850), (-1.3, 0.905), (0.0, 0.880), (1.4, 0.908), (1.9, 0.828), (2.4, 0.66))
LOW = flow((-2.5, 0.32), (-1.3, 0.290), (0.0, 0.265), (1.5, 0.270), (2.4, 0.27)), flow((-2.5, 0.775), (-2.0, 0.905), (-1.3, 0.956), (0.0, 0.922), (1.4, 0.960), (1.9, 0.880), (2.4, 0.715))
WAIST = flow((-2.5, 0.56), (-1.3, 0.560), (0.0, 0.520), (1.5, 0.510), (2.4, 0.46)), flow((-2.5, 0.790), (-2.0, 0.912), (-1.3, 0.958), (0.0, 0.888), (1.4, 0.952), (1.9, 0.876), (2.4, 0.72))
SHOULDER = flow((-2.5, 0.850), (-1.9, 0.858), (-1.3, 0.848), (0.0, 0.775), (1.5, 0.735), (2.4, 0.610)), flow((-2.5, 0.790), (-2.0, 0.920), (-1.3, 0.984), (-0.2, 0.922), (0.5, 0.922), (1.4, 0.970), (1.9, 0.886), (2.4, 0.70))
BELT = flow((-2.5, 0.945), (-1.3, 0.962), (0.0, 0.908), (1.5, 0.865), (2.4, 0.735)), flow((-2.5, 0.700), (-2.0, 0.830), (-1.3, 0.882), (-0.2, 0.868), (0.5, 0.858), (1.4, 0.862), (1.9, 0.785), (2.4, 0.60))

# ------------------------------------------------------------ lines through the middle
hood = flow((-2.8, 0.930), (-2.3, 0.944), (-1.8, 0.945), (-1.2, 0.925), (0.0, 0.908), (0.5, 0.908), (0.9, 0.893), (1.5, 0.838), (2.0, 0.752), (2.35, 0.668), (2.7, 0.565))
roof = flow((1.0, 1.030), (0.50, 1.190), (0.00, 1.282), (-0.45, 1.308), (-0.95, 1.282), (-1.42, 1.202), (-1.88, 1.085), (-2.4, 0.925))
nose = flow((0.05, 2.09), (0.16, 2.262, 0.14), (0.30, 2.326, 0.16), (0.47, 2.350, 0.22), (0.61, 2.336, 0.12), (0.71, 2.255, 0.10), (0.82, 2.03))
tail = flow((0.05, 2.10), (0.20, 2.262, 0.16), (0.38, 2.318, 0.18), (0.62, 2.335, 0.12), (0.80, 2.362, 0.14), (0.915, 2.408, 0.05), (1.00, 2.36))
# How far forward the windscreen and how far back the rear window are at a height
screen = flow((0.72, 1.170), (0.90, 0.750), (1.08, 0.315), (1.24, -0.100), (1.45, -0.68))
gate = flow((0.75, 2.70), (0.92, 2.250), (1.08, 1.760), (1.24, 1.150), (1.45, 0.25))

# ------------------------------------------------------------ lines seen from above
glass = flow((-2.5, -0.330), (-1.95, -0.190), (-1.45, -0.090), (-0.8, -0.016), (-0.2, 0.0), (0.3, -0.016), (0.7, -0.058), (1.2, -0.140))
front_plan = flow((-0.25, 0.007), (0.0, 0.0), (0.25, 0.007), (0.50, 0.064), (0.72, 0.192), (0.87, 0.385), (0.98, 0.620))
back_plan = flow((-0.3, 0.005), (0.0, 0.0), (0.30, 0.005), (0.58, 0.044), (0.78, 0.142), (0.90, 0.285), (0.99, 0.470))


def side_x(y, z):
    """Half the width of the lower body at a height."""
    lines = [(-0.1, lambda t: SILL[1](t) - 0.12, None), (*SILL, 0.12), (*LOW, 0.08), (*WAIST, 0.42), (*SHOULDER, 0.120), (*BELT, 0.16), (1.25, lambda t: BELT[1](t) - 0.32, None)]
    x = across(y, z, lines)
    for axle in AXLES:
        r = length(z - axle, y - WHEEL)
        x = x + 0.010 * (1 - step(r, 0.410, 0.50)) * (1 - step(y, 0.66, 0.86))
    # Room for fingers behind the handles
    for at, high in HANDLES:
        x = x - 0.014 * bump((z - at) / 0.062, 1.0) * bump((y - high + 0.004) / 0.021, 1.0)
    return x


def lower(ax, y, z):
    top = y - hood(z) + 0.045 * ax**2 + 0.10 * ax**6
    # The wings stand over the bonnet, and a long spine runs down its middle
    ahead = step(z, 0.55, 1.15) * (1 - step(z, 1.75, 2.30))
    top = top - (0.036 * bump(ax - 0.665, 0.170) + 0.008 * bump(ax, 0.10)) * ahead
    # The back rises into a small lip, and the hips stand over it
    top = top - 0.026 * bump(ax - 0.70, 0.20) * step(-z, 0.55, 1.15) * (1 - step(-z, 1.6, 2.2))
    solid = smax(ax - side_x(y, z), top, 0.120)
    solid = smax(solid, (z - nose(y) + front_plan(ax)) * 0.93, 0.110)
    solid = smax(solid, (-z - tail(y) + back_plan(ax)) * 0.95, 0.050)
    return smax(solid, 0.128 - y + 0.06 * (step(z, 1.85, 2.5) + step(-z, 1.75, 2.5)), 0.04)


def glass_x(y, z):
    return across(y, z, [(0.68, 0.915, None), (0.92, 0.872, 0.4), (1.07, 0.806, 0.5), (1.23, 0.690, 0.5), (1.42, 0.530, None)]) + glass(z)


def rest(ax, y, z):
    """Below zero under the roof and between the two screens."""
    front = (z - screen(y) + 0.24 * ax**2 + 0.14 * ax**4) * 0.38
    back = (-z - gate(y) + 0.10 * ax**2 + 0.20 * ax**6) * 0.30
    return y - roof(z) + 0.065 * ax**2 + 0.20 * ax**6, front, back


def upper(ax, y, z):
    top, front, back = rest(ax, y, z)
    solid = smax(smax(top, front, 0.10), back, 0.10)
    solid = smax(solid, (ax - glass_x(y, z)) * 0.90, 0.085)
    return smax(smax(solid, -z - 2.20, 0.06), 0.72 - y, 0.05)


def skin(p):
    ax, y, z = soft_abs(p[:, 0], 1e-4), p[:, 1], p[:, 2]
    return smin(lower(ax, y, z), upper(ax, y, z), 0.045)
