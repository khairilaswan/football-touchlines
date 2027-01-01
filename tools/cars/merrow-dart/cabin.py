"""The inside of the Merrow Dart. The driver sits on the left here (+x); the game mirrors it for countries that drive on the left."""

from __future__ import annotations

import numpy as np

import body
import shell
from badge import pill
from carkit.field import box, capsule, curve, ellipsoid, gradient, inside_polygon, rounded, settle, smax, smin, spaced, spline_outline, strike
from carkit.kernel import thin
from exterior import halves
from carkit.mesh import Car, Sheet, block, cut, faced, fill, fine, join, lathe, outlines, outward, pick, plate, raw, rolled, rotation, smooth, solid, strip, sweep, tube

EYE = np.array([0.37, 1.165, -0.19])
SEAT_X = 0.37
bump = lambda d, w: np.exp(-((d / w) ** 2))
# How far the covers of roof and pillars stand off the skin. Pillars are thicker than the roof.
COVER = lambda y: 0.036 + 0.012 * np.clip((1.36 - y) / 0.1, 0, 1)


def within(d, p, room=0.014):
    """Keep a solid of the cabin that far inside the skin."""
    close = np.abs(p[:, 0]) > 0.60
    close |= p[:, 1] > 0.90
    d = d.copy()
    d[close] = smax(d[close], body.skin(p[close]) + room, 0.01)
    return d


def zones(f, low, high, h, cuts, label, error=2e-4, reach=0.05, bend=0.9, rounds=4):
    """Mesh a solid, cut it along lines and name each piece. `label(points, values)` returns names, '' drops a piece."""
    p, t = raw(f, low, high, h, rounds)
    for c in cuts:
        p, t, _ = cut(p, t, c, f)
    n = gradient(f, p)
    s = outward(Sheet(p, n, t))
    middle = s.p[s.t].mean(1)
    names = np.asarray(label(middle))
    out = {}
    for name in np.unique(names):
        if name:
            q = pick(s.p, s.n, s.t, names == name)
            out[str(name)] = Sheet(*thin(q.p, q.n, q.t, error, reach, bend))
    return out


def stitch(car, group, line, normal, step=0.0062, size=0.0036, material="stitch", lift=0.0006):
    """Single stitches along a line."""
    line = spaced(line, step)
    normal = np.asarray(normal)
    if normal.ndim == 2:
        normal = normal[np.linspace(0, len(normal) - 1, len(line)).round().astype(int)]
    else:
        normal = np.broadcast_to(normal, line.shape)
    d = np.gradient(line, axis=0)
    d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
    side = np.cross(normal, d)
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
    w = 0.00062
    k = len(line)
    a, b = line - d * size / 2, line + d * size / 2
    up = normal * 0.0009
    base = normal * lift
    ring = [a + base, (a * 3 + b) / 4 + side * w + base, (a + b * 3) / 4 + side * w + base, b + base, (a + b * 3) / 4 - side * w + base, (a * 3 + b) / 4 - side * w + base, (a + b) / 2 + up + base]
    p = np.stack(ring, 1).reshape(-1, 3)
    o = np.arange(k)[:, None, None] * 7
    t = np.array([[i, (i + 1) % 6, 6] for i in range(6)])[None] + o
    n = np.repeat(normal, 7, 0) + np.stack([-d, side, side, d, -side, -side, 0 * d], 1).reshape(-1, 3) * 0.7
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    car.add(group, material, outward(Sheet(p, n, t.reshape(-1, 3))))


# ------------------------------------------------------------ roof and pillars


def upper_lining(car: Car, h=0.011):
    """The skin again, a hand further in: headlining and pillar covers, with the windows cut out."""

    def f(p):
        return body.upper(np.sqrt(p[:, 0] ** 2 + 1e-8), p[:, 1], p[:, 2]) + COVER(p[:, 1])

    # The windows are drawn on the skin, so look from each point straight out to it
    out = lambda p: p + gradient(f, p) * COVER(p[:, 1:2])
    win = lambda p: np.maximum(np.maximum(shell.windows(p) - 0.004, -shell.pillar(p) - 0.003), -shell.quarter(p))
    openings = [lambda p, g=g: g(out(p)) for g in (win, lambda p: shell.windscreen(p) - 0.006, lambda p: shell.backlight(p) - 0.008)]
    roof_line = lambda p: np.where(p[:, 2] > -1.50, 1.317 + 0.045 * np.clip(-p[:, 2] / 1.0, 0, 1) - 0.04 * np.clip((-p[:, 2] - 1.0) / 0.5, 0, 1) - p[:, 1], 1.0)
    floor = lambda p: 0.935 - p[:, 1]
    middle = lambda p: -p[:, 0]

    def label(m):
        name = np.full(len(m), "pale", dtype="U8")
        name[roof_line(m) < 0] = "head"
        name[np.any([g(m) < 0 for g in openings], 0) | (floor(m) > 0) | (middle(m) > 0)] = ""
        return name

    found = zones(f, (-0.012, 0.92, -1.96), (0.80, 1.42, 1.02), h, [middle, floor, *openings, roof_line], label, 4e-4, 0.09, 0.9)
    for name, s in found.items():
        s = s.turned()
        car.add("trim", name, s)
    return f


def reveals(car, found_glass, cover):
    """Frames between the glass and the covers inside. `cover` is the surface of those covers."""
    for names, material in ((("glass_f", "glass_b", "glass_c"), "seal_in"), (("windscreen",), "hard"), (("backlight",), "pale")):
        for name in names:
            for ring in outlines(found_glass[name]):
                line = settle(body.skin, spaced(ring, 0.02, True), 2)
                line, closed = halves(line)
                n = gradient(body.skin, line)
                along = np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0)
                out = np.cross(along, n)
                out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
                # The last edge ends out of sight, just behind the cover
                deep = COVER(line[:, 1:2])
                behind = lambda q, by: settle(lambda p: cover(p) - by, q, 4)
                rows = [line - n * 0.008 - out * 0.004, line - n * 0.020 - out * 0.010, behind(line - n * deep - out * 0.007, 0.006), behind(line - n * deep + out * 0.014, 0.003)]
                s = strip(np.array(rows), closed, 60)
                if np.einsum("ij,ij->i", s.n, s.p - line.mean(0)).mean() > 0:
                    s = s.turned()
                car.add("trim", material, s)


# ------------------------------------------------------------ doors and side walls

wall_x = curve((1.1, 0.735), (0.6, 0.748), (-0.1, 0.752), (-0.85, 0.742), (-1.00, 0.712), (-1.12, 0.630), (-1.25, 0.560), (-1.9, 0.540), kind="tight")
DOOR_PAD = 0.872


def door_solid(p):
    """Everything further out than the inside face of the doors."""
    ax, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    base = wall_x(z)
    front = z > -0.105
    # The pad along the window, soft and rounded
    pad = base - 0.018 * np.clip((z + 1.1) / 0.1, 0, 1)
    top = np.maximum(y - 0.905, 0)
    d = base + 0.006 - ax
    lid = smax(pad + 8.0 * top**2 - ax, DOOR_PAD - y, 0.012)
    d = smin(d, lid, 0.012)
    # A soft swell carries the arm rest
    at, long, arm_y = np.where(front, 0.255, -0.56), np.where(front, 0.262, 0.235), np.where(front, 0.672, 0.682)
    u = (z - at) / long
    lift = 0.030 * np.clip(u, 0, 1) ** 2
    arm = np.stack([ax - base - 0.004, y - arm_y - lift + 0.024, z - at], 1)
    q = np.abs(arm) - np.stack([np.full(len(z), 0.064), np.full(len(z), 0.026), long], 1) + 0.022
    arm = np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(1), 0) - 0.022
    # The cup to pull the door shut
    cup = box(p * [0, 1, 1] + np.stack([ax, 0 * y, 0 * z], 1), (0.716, 0.690, 0), (0.016, 0.045, 0.0), 0.0) * 0 + 1
    c = np.where(front, 0.335, -0.48)
    q = np.abs(np.stack([ax - base + 0.030, y - arm_y - 0.006, z - c], 1)) - np.array([0.0150, 0.030, 0.062]) + 0.012
    cup = np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(1), 0) - 0.012
    arm = smax(arm, -cup, 0.006)
    d = smin(d, arm, 0.020)
    # The pocket below: a lip that stands off the door
    pz, pl = np.where(front, 0.36, -0.53), np.where(front, 0.34, 0.21)
    edge = 0.415 - 0.035 * np.cos((z - pz) / pl * 1.3)
    wall = np.abs(ax - (base - 0.044 + 0.05 * ((z - pz) / pl) ** 6)) - 0.0058
    inside = smax(np.abs(z - pz) - pl, y - edge, 0.02)
    lip = smax(wall, inside, 0.006)
    foot = smax(smax(smax(base - 0.046 - ax, y - 0.300, 0.02), np.abs(z - pz) - pl, 0.02), 0.262 - y, 0.01)
    d = smin(d, smin(lip, foot, 0.01), 0.008)
    # Seams between the parts
    groove = 0.0032 * bump(y - DOOR_PAD - 0.001, 0.0022) * (z > -1.05)
    groove = groove + 0.0028 * bump(y - insert_low(z, front), 0.0022) * np.where(front, z < 0.60, z < -0.14) * (y > 0.6) * (z > -0.98)
    return within((d + groove) * 0.9, p, 0.010)


def insert_low(z, front):
    return np.where(front, 0.712 + 0.045 * np.clip((z - 0.25) / 0.30, 0, 1), 0.716)


def doors(car: Car, h=0.0068):
    seam_f = lambda p: np.abs(p[:, 2] - 0.425) - 0.468 - 0.0 * p[:, 1]
    back_edge = curve((0.2, -0.860), (0.45, -0.890), (0.60, -0.925), (0.80, -1.005), (0.96, -1.090))
    seam_b = lambda p: np.maximum(p[:, 2] + 0.166, back_edge(p[:, 1]) - p[:, 2])
    gap = 0.002
    floor = lambda p: 0.262 - p[:, 1]
    pad = lambda p: DOOR_PAD - p[:, 1]
    ins = lambda p: insert_low(p[:, 2], p[:, 2] > -0.105) - p[:, 1]
    arm = lambda p: np.maximum(np.abs(p[:, 0]) - wall_x(p[:, 2]) + 0.014, np.abs(p[:, 1] - 0.672) - 0.075)
    spk = lambda p: np.hypot(p[:, 1] - np.where(p[:, 2] > -0.105, 0.535, 0.545), p[:, 2] - np.where(p[:, 2] > -0.105, 0.735, -0.30)) - np.where(p[:, 2] > -0.105, 0.078, 0.066)
    ends = lambda p: p[:, 2] - 0.60
    top = lambda p: p[:, 1] - 0.9455

    def label(m):
        a, b = seam_f(m), seam_b(m)
        door = (a < -gap) | (b < -gap)
        out = np.full(len(m), "hard", dtype="U8")
        out[pad(m) < 0] = "soft"
        out[(pad(m) > 0) & (ins(m) < 0) & door & (ends(m) < 0) & (arm(m) > 0)] = "inlay"
        out[(arm(m) < 0) & door] = "soft"
        out[(spk(m) < 0) & door] = "speaker"
        out[(np.abs(a) < gap) | ((np.abs(b) < gap))] = "gap"
        # The far side, just below the skin, would only hide the lamps
        far = (body.skin(m) > -0.0125) & ((m[:, 1] < 0.90) | (m[:, 2] < 0.80))
        out[far | (floor(m) > 0) | (top(m) > 0) | (m[:, 2] < -1.93) | (m[:, 2] > 1.0) | (m[:, 0] > 0.80)] = ""
        return out

    cuts = [floor, top, lambda p: seam_f(p) - gap, lambda p: seam_f(p) + gap, lambda p: seam_b(p) - gap, lambda p: seam_b(p) + gap, pad, ins, arm, spk, ends]
    found = zones(door_solid, (0.50, 0.25, -1.95), (0.80, 0.96, 1.02), h, cuts, label, 2.5e-4, 0.07, 0.9)
    for name, s in found.items():
        car.add("trim", {"speaker": "speaker"}.get(name, name), s)
    # Stitches along the pad
    for z0, z1 in ((0.885, -0.040), (-0.170, -1.03)):
        z = np.linspace(z0, z1, 60)
        y = np.full(60, DOOR_PAD + 0.0075)
        line = strike(door_solid, np.column_stack([np.full(60, 0.60), y, z]), [[1, 0, 0]])
        stitch(car, "trim", line, gradient(door_solid, line))
    # Rings round the speakers
    for y, z, r in ((0.535, 0.735, 0.079), (0.545, -0.30, 0.067)):
        a = np.linspace(0, 2 * np.pi, 48, endpoint=False)
        line = strike(door_solid, np.column_stack([np.full(48, 0.60), y + np.sin(a) * r, z + np.cos(a) * r]), [[1, 0, 0]])
        car.add("trim", "satin", tube(line, 0.0016, 6, True, up=(1, 0, 0)))
    # Inner handles: a bright lever in a dark bowl
    for z, y in ((0.475, 0.806), (-0.315, 0.812)):
        x = float(wall_x(z)) + 0.006
        turn = np.stack([[0, 0, 1], [0, 1, 0], [-1, 0, 0]], 1).astype(float)
        o = rounded([(-0.060, -0.020), (0.060, -0.024), (0.060, 0.024), (-0.060, 0.020)], 0.019, 7)
        car.add("trim", "satin", plate(o * 1.09, 0.003, 0.0012).moved((x, y, z), turn))
        car.add("trim", "gloss", plate(o, 0.0034, 0.0006).moved((x, y, z), turn))
        t = np.linspace(0, 1, 14)
        line = np.column_stack([x - 0.006 - 0.013 * np.sin(np.clip(t * 1.25, 0, 1) * np.pi / 2), np.full(14, y), z + 0.050 - 0.092 * t])
        car.add("trim", "chrome", sweep(line, rounded([(-0.0032, -0.0105), (0.0032, -0.0105), (0.0032, 0.0105), (-0.0032, 0.0105)], 0.0028, 4), angle=60, scale=1.0 - 0.15 * t))
    # Window switches: four for the driver, one in every other door
    def switch(group, z, x_in=0.0):
        on = strike(door_solid, [[0.708 + x_in, 0.80, z]], [[0, -1, 0]])[0]
        car.add(group, "gloss", block(on + [0, 0.001, 0], (0.030, 0.003, 0.034), 0.001))
        s = sweep(on + np.array([[0, 0.004, -0.011], [0, 0.0062, -0.002], [0, 0.0050, 0.005], [0, 0.0072, 0.011]]), rounded([(-0.0095, -0.0025), (0.0095, -0.0025), (0.0095, 0.0025), (-0.0095, 0.0025)], 0.001, 2), angle=50)
        car.add(group, "hard", s)

    for z in (0.455, 0.418):
        switch("cab", z, -0.014)
        switch("cab", z, 0.019)
    knob = strike(door_solid, [[0.708, 0.80, 0.492]], [[0, -1, 0]])[0]
    car.add("cab", "gloss", lathe([(0.0115, -0.002), (0.0115, 0.006), (0.0095, 0.0085), (1e-4, 0.009)], 24).moved(knob))
    for z, g in ((0.440, "off"), (-0.40, "trim")):
        switch(g, z)
    # Bright sills under the doors
    for z0, z1 in ((0.86, -0.07), (-0.16, -0.86)):
        line = np.array([[0.755, 0.268, z] for z in np.linspace(z0, z1, 8)])
        car.add("trim", "hard", sweep(line, rounded([(-0.05, -0.006), (0.045, -0.006), (0.045, 0.006), (-0.05, 0.002)], 0.003, 3), angle=50))
        car.add("trim", "satin", sweep(line + [0.012, 0.0062, 0], rounded([(-0.016, -0.0006), (0.016, -0.0006), (0.016, 0.0006), (-0.016, 0.0006)], 0.0003, 1), angle=50))


# ------------------------------------------------------------ floor


def floor(car: Car):
    """Carpet, mats, the wall towards the engine and the boot."""
    u = np.linspace(0, 1, 14)
    z = np.concatenate([np.linspace(-1.05, 0.70, 20), np.linspace(0.76, 1.12, 9)])
    y = 0.252 + 0.30 * np.clip((z - 0.74) / 0.34, 0, 1) ** 1.2 + 0.085 * np.clip((-0.62 - z) / 0.1, 0, 1)
    y = y + 0.0
    rows = [np.column_stack([u * 0.765, yy + 0.05 * np.clip((u * 0.765 - 0.70) / 0.06, 0, 1) ** 2, np.full(14, zz)]) for zz, yy in zip(z, y)]
    s = strip(np.array(rows), angle=70)
    car.add("trim", "carpet", s if s.n[:, 1].mean() > 0 else s.turned())
    across = np.linspace(0, 0.765, 16)
    # Up to just below the bonnet, which falls off to the sides
    lid = strike(body.skin, np.column_stack([across, np.full(16, 1.2), np.full(16, 1.09)]), [[0, -1, 0]])[:, 1] - 0.016
    wall = np.array([[(x, 0.50 + (top - 0.50) * k, 1.10 - 0.02 * (top - 0.50) * k) for x, top in zip(across, lid)] for k in np.linspace(0, 1, 6)])
    s = strip(wall)
    car.add("trim", "carpet", s if s.n[:, 2].mean() < 0 else s.turned())
    # Boot floor, and its back wall under the tailgate
    boot = np.array([[(x, 0.560, zz) for x in np.linspace(0, 0.60, 8)] for zz in np.linspace(-1.95, -1.20, 8)])
    s = strip(boot)
    car.add("trim", "carpet", s if s.n[:, 1].mean() > 0 else s.turned())
    tail = np.array([[(x, yy, -1.905 + 0.10 * x**2 + 0.9 * x**8) for x in np.linspace(0, 0.64, 12)] for yy in np.linspace(0.55, 0.995, 6)])
    s = strip(tail, angle=60)
    car.add("trim", "hard", s if s.n[:, 2].mean() > 0 else s.turned())
    # The cover over the boot
    o = rounded([(0, -1.255), (0.600, -1.255), (0.612, -1.50), (0.560, -1.800), (0.40, -1.845), (0, -1.872)], [0, 0.03, 0.1, 0.08, 0.1, 0], 6)
    lay = lambda p: np.column_stack([p[:, 0], 0.962 + p[:, 2] - 0.02 * np.clip((-1.6 - p[:, 1]) / 0.3, 0, 1), p[:, 1]])
    s = plate(o, 0.016, 0.005, 3, lay)
    car.add("trim", "cloth", fine(fix(s), 0.07))
    # Mats with a stitched edge
    for box_, zz in (((0.155, 0.600), (-0.02, 0.735)), ((0.145, 0.610), (-0.60, -0.28))):
        o = rounded([(box_[0], zz[0]), (box_[1], zz[0]), (box_[1], zz[1]), (box_[0] + 0.03, zz[1])], 0.045, 7)
        lay = lambda p: np.column_stack([p[:, 0], 0.2525 + p[:, 2], p[:, 1]])
        car.add("trim", "mat", fine(fix(plate(o, 0.006, 0.002, 2, lay)), 0.06))
        line = np.column_stack([o[:, 0], np.full(len(o), 0.2565), o[:, 1]])
        car.add("trim", "belt", tube(spaced(line, 0.03, True), 0.0034, 6, True))


def fix(s):
    """Turn a closed piece so that its directions point out."""
    c = s.p.mean(0)
    a = s.p[s.t]
    area = np.cross(a[:, 1] - a[:, 0], a[:, 2] - a[:, 0])
    volume = np.einsum("ij,ij->i", a[:, 0] - c, area).sum()
    agree = np.einsum("ij,ij->i", area, s.n[s.t].sum(1)).sum() > 0
    if volume < 0:
        s = Sheet(s.p, s.n, s.t[:, ::-1], s.uv)
        agree = not agree
    return s if agree else Sheet(s.p, -s.n, s.t, s.uv)


# ------------------------------------------------------------ dashboard
PROFILE = rounded(
    [(1.08, 0.925), (0.98, 0.942), (0.80, 0.957), (0.645, 0.952), (0.566, 0.930), (0.572, 0.900), (0.596, 0.893), (0.600, 0.818), (0.566, 0.806), (0.545, 0.775), (0.552, 0.690), (0.600, 0.585), (0.75, 0.535), (1.08, 0.51)],
    [0, 0.1, 0.2, 0.1, 0.020, 0.006, 0.004, 0.004, 0.008, 0.03, 0.05, 0.05, 0.1, 0],
    6,
)
DIALS = np.array([0.37, 0.868, 0.632])
bow = lambda x: 0.040 * (x / 0.74) ** 2
VENTS = ((0.655, 0.856, 0.046, 0.030), (-0.655, 0.856, 0.046, 0.030), (0.064, 0.856, 0.052, 0.030), (-0.064, 0.856, 0.052, 0.030))


def dash_solid(p):
    x, y, z = p[:, 0], p[:, 1], p[:, 2] - bow(p[:, 0])
    d = inside_polygon(np.column_stack([z, y]), PROFILE)
    # The middle stands forward and runs down into the console
    stack = smax(smax(np.abs(x) - 0.135 + 0.10 * np.clip(0.80 - y, 0, 0.3), 0.532 + 0.10 * np.clip(0.70 - y, 0, 1) - z + 0.10 * np.clip(y - 0.78, 0, 1), 0.018), smax(y - 0.806, 0.46 - y, 0.01), 0.012)
    d = smin(d, smax(stack, z - 0.9, 0.01), 0.010)
    # A hood shades the instruments
    u, v = (x - DIALS[0]) / 0.196, (y - 0.845) / 0.142
    hood = ((np.abs(u) ** 3.0 + np.abs(v) ** 2.6) ** (1 / 2.8) - 1) * 0.15
    front = 0.515 + 0.10 * np.clip(0.95 - y, 0, 0.3) + 0.035 * np.abs(u) ** 2
    shell_ = smax(hood, front - z, 0.012)
    shell_ = smax(shell_, z - 0.80 - 0.35 * (0.97 - y), 0.08)
    d = smin(d, smax(shell_, 0.80 - y, 0.01), 0.022)
    hollow = ((np.abs(u / 0.925) ** 3.0 + np.abs((y - 0.852) / 0.118) ** 2.6) ** (1 / 2.8) - 1) * 0.14
    hollow = smax(smax(hollow, 0.806 - y, 0.012), z - 0.640 + 0.10 * (y - 0.868), 0.004)
    d = smax(d, -hollow, 0.006)
    for cx, cy, w, hgt in VENTS:
        q = np.column_stack([x - cx, y - cy])
        hole = np.maximum(np.abs(q[:, 0]) - w + 0.008, 0) ** 2 + np.maximum(np.abs(q[:, 1]) - hgt + 0.008, 0) ** 2
        hole = np.sqrt(hole) + np.minimum(np.maximum(np.abs(q[:, 0]) - w, np.abs(q[:, 1]) - hgt) + 0.008, 0) - 0.008
        d = smax(d, -smax(hole, z - 0.640, 0.003), 0.002)
    # A tray under the climate controls
    tray = box(np.column_stack([x, y, z]), (0, 0.645, 0.57), (0.085, 0.030, 0.085), 0.012)
    d = smax(d, -tray, 0.006)
    # Lines: glove box, a seam along the brow
    lid = inside_polygon(np.column_stack([x, y]), GLOVE)
    d = d + 0.0045 * np.maximum(1 - np.abs(lid) / 0.0022, 0) * (z < 0.66) + 0.004 * np.maximum(1 - np.abs(brow(p)) / 0.0022, 0)
    return within(d, p)


def brow(p):
    """The seam along the front of the soft top."""
    z = p[:, 2] - bow(p[:, 0])
    return np.where(p[:, 1] > 0.925, smax(z - 0.606, 0.206 - np.abs(p[:, 0] - DIALS[0]), 0.002), 1.0)


GLOVE = rounded([(-0.185, 0.566), (-0.650, 0.566), (-0.650, 0.776), (-0.185, 0.776)], 0.022, 8)


def dash(car: Car, h=0.0068):
    band = lambda p: np.where((p[:, 2] - bow(p[:, 0]) < 0.612) & (np.abs(p[:, 1] - 0.855) < 0.06), np.maximum(0.8205 - p[:, 1], p[:, 1] - 0.8905), 1.0)
    under = lambda p: p[:, 1] - 0.806
    vent = lambda p: np.min([np.maximum(np.abs(p[:, 0] - cx) - w - 0.0015, np.abs(p[:, 1] - cy) - hh - 0.0015) for cx, cy, w, hh in VENTS], 0) + np.where(p[:, 2] - bow(p[:, 0]) < 0.66, 0, 1)
    nest = lambda p: np.maximum(np.maximum(0.552 - p[:, 2] + 0.05 * np.clip(0.95 - p[:, 1], 0, 1), ((np.abs((p[:, 0] - DIALS[0]) / 0.186) ** 3.0 + np.abs((p[:, 1] - 0.852) / 0.124) ** 2.6) ** (1 / 2.8) - 1) * 0.14), 0.800 - p[:, 1])
    lid = lambda p: np.where((p[:, 2] < 0.70) & (p[:, 0] < 0), inside_polygon(p[:, :2], GLOVE), 1.0)
    ends = lambda p: np.abs(p[:, 0]) - 0.742
    hide = lambda p: p[:, 2] - 1.05

    def label(m):
        out = np.where(under(m) > 0, "soft", "hard").astype("U8")
        out[(band(m) < 0) & (np.abs(m[:, 0] - DIALS[0]) > 0.17)] = "inlay"
        out[(vent(m) < 0)] = "deep"
        out[(nest(m) < 0) | (np.abs(lid(m)) < 0.0013) | (np.abs(brow(m)) < 0.0013)] = "deep"
        out[(ends(m) > 0) | (hide(m) > 0)] = ""
        return out

    found = zones(dash_solid, (-0.76, 0.42, 0.46), (0.76, 1.01, 1.08), h, [ends, hide, under, band, vent, nest] + [lambda p, f=f, o=o: f(p) - o for f in (lid, brow) for o in (-0.0022, -0.0013, 0.0013, 0.0022)], label, 2.2e-4, 0.07, 0.9)
    for name, s in found.items():
        car.add("cab", name, s)
    # A bright line under the coloured band
    for a, b in ((-0.73, -0.142), (0.142, 0.178), (0.56, 0.73)):
        x = np.linspace(a, b, max(4, int((b - a) * 40)))
        line = np.column_stack([x, np.full(len(x), 0.8195), 0.598 + bow(x)])
        car.add("cab", "satin", sweep(line, rounded([(-0.003, -0.0032), (0.003, -0.0032), (0.003, 0.0032), (-0.003, 0.0032)], 0.0012, 3), up=(0, 1, 0), angle=50))
    for a, b in ((-0.735, -0.15), (0.575, 0.735)):
        x = np.linspace(a, b, 40)
        line = strike(dash_solid, np.column_stack([x, np.full(40, 1.3), np.full(40, 0.5965) + bow(x)]), [[0, -1, 0]])
        stitch(car, "cab", line, gradient(dash_solid, line))
    for cx, cy, w, hh in VENTS:
        air_vent(car, cx, cy, w, hh)
    # Glove box catch
    at = strike(dash_solid, [[-0.417, 0.742, 0.2]], [[0, 0, 1]])[0]
    car.add("cab", "hard", block(at + [0, 0, -0.002], (0.095, 0.020, 0.010), 0.004))
    climate(car)
    screen(car)
    instruments(car)


def air_vent(car, cx, cy, w, hh):
    z = 0.598 + bow(cx)
    o = rounded([(-w, -hh), (w, -hh), (w, hh), (-w, hh)], 0.008, 6)
    ring = np.column_stack([cx + o[:, 0], cy + o[:, 1], np.full(len(o), z - 0.0015)])
    car.add("cab", "satin", sweep(ring, rounded([(-0.0022, -0.003), (0.0022, -0.003), (0.0022, 0.003), (-0.0022, 0.003)], 0.001, 3), up=(0, 0, 1), closed=True, angle=50))
    for k in range(4):
        y = cy - hh + (k + 0.5) * 2 * hh / 4
        line = np.column_stack([np.linspace(cx - w, cx + w, 3), np.full(3, y), np.full(3, z + 0.014)])
        blade = rounded([(-0.0012, -0.011), (0.0012, -0.011), (0.0012, 0.011), (-0.0012, 0.011)], 0.0009, 2)
        turn = np.array([[np.cos(0.25), -np.sin(0.25)], [np.sin(0.25), np.cos(0.25)]])
        car.add("cab", "hard", sweep(line, blade[:, ::-1] @ turn, angle=50))
    for k in range(7):
        x = cx - w + (k + 0.5) * 2 * w / 7
        car.add("cab", "deep", block((x, cy, z + 0.034), (0.0016, 2 * hh, 0.012), 0.0005, 1))
    car.add("cab", "satin", block((cx, cy - hh + 2.5 * 2 * hh / 4, z + 0.002), (0.016, 0.0085, 0.012), 0.002))


TILT = 0.16
CLIMATE = np.array([0.0, 0.752, 0.5300])


def climate(car):
    """Three turning knobs with ribbed rings, and a row of keys."""
    face = lambda x, y: strike(dash_solid, [[x, y, 0.30]], [[0, 0, 1]])[0]
    for k, x in enumerate((-0.080, 0.0, 0.080)):
        at = face(x, 0.760)
        n = gradient(dash_solid, at[None])[0]
        side = np.array([1.0, 0, 0])
        turn = np.stack([side, n, np.cross(side, n)], 1)
        put = lambda s: s.moved(at, turn)
        car.add("cab", "gloss", put(lathe([(0.0315, -0.004), (0.0315, 0.0018), (0.0305, 0.0030), (0.022, 0.0030)], 40)))
        ribs = 48
        a = np.linspace(0, 2 * np.pi, ribs * 2, endpoint=False)
        r = np.where(np.arange(ribs * 2) % 2, 0.0228, 0.0236)
        rows = [np.column_stack([np.sin(a) * r * q, np.full(len(a), y), np.cos(a) * r * q]) for q, y in ((1, 0.002), (1, 0.017), (0.955, 0.0185))]
        car.add("cab", "satin", put(strip(np.array(rows), True, 25)))
        car.add("cab", "hard", put(lathe([(0.0226, 0.0182), (0.0200, 0.0176), (0.0190, 0.0166), (1e-4, 0.0166)], 40)))
        car.add("cab", "label", put(block((0, 0.0168, -0.0125), (0.0016, 0.0008, 0.0075), 0.0003, 1)))
        # Marks around the knob
        for j in range(11):
            b = -2.3 + 4.6 * j / 10
            dot = block((np.sin(b) * 0.0272, 0.0031, -np.cos(b) * 0.0272), (0.0015, 0.0005, 0.0015), 0.0002, 1)
            car.add("cab", "label" if k != 0 else ("cold" if j < 5 else "warm" if j > 5 else "label"), put(dot))
    for k in range(6):
        x = (k - 2.5) * 0.0335
        at = face(x, 0.707)
        n = gradient(dash_solid, at[None])[0]
        side = np.array([1.0, 0, 0])
        turn = np.stack([side, np.cross(n, side), n], 1)
        car.add("cab", "gloss", block((0, 0, 0.0018), (0.0310, 0.0165, 0.0052), 0.0014).moved(at, turn))
        for line in KEYS[k]:
            q = np.array(line) * 0.0042
            car.add("cab_text", "label", ribbon(q, 0.0007, 0.0046).moved(at, turn))


KEYS = [
    [[(-1.2, -0.7), (1.2, -0.7), (0.8, 0.8), (-0.8, 0.8), (-1.2, -0.7)], [(-0.4, -0.3), (-0.2, 0.4)], [(0.3, -0.3), (0.4, 0.4)]],
    [[(-1.2, -0.8), (1.2, -0.8), (1.2, 0.8), (-1.2, 0.8), (-1.2, -0.8)], [(-0.5, -0.4), (-0.3, 0.4)], [(0.3, -0.4), (0.5, 0.4)]],
    [[(0, 1.1), (-1.15, -0.8), (1.15, -0.8), (0, 1.1)], [(0, 0.45), (-0.55, -0.45), (0.55, -0.45), (0, 0.45)]],
    [[(-1, 0), (1, 0)], [(0, -1), (0, 1)], [(-0.7, -0.7), (0.7, 0.7)], [(-0.7, 0.7), (0.7, -0.7)]],
    [[(-1.2, 0), (-0.4, 0.8), (1.0, 0.8), (1.0, -0.8), (-0.4, -0.8)], [(-0.4, -0.3), (-0.4, -1.3)]],
    [[(-0.8, -1), (-0.8, 1), (0.1, 1), (0.6, 0.55), (0.1, 0.1), (-0.8, 0.1)]],
]


def ribbon(path, width, z):
    """A thin flat line for a sign on a key."""
    from badge import stroke

    left, right, closed = stroke(path, width)
    n = len(left)
    p = np.vstack([np.column_stack([left, np.full(n, z)]), np.column_stack([right, np.full(n, z)])])
    i = np.arange(n if closed else n - 1)
    j = (i + 1) % n
    t = np.concatenate([np.stack([n + i, n + j, j], 1), np.stack([n + i, j, i], 1)])
    return outward(Sheet(p, np.tile([0.0, 0, 1], (2 * n, 1)), t))


def board(w, h, turn, at, r=0.0, lift=0.0):
    """A flat picture of `w` by `h` metres. The picture's x runs along the first column of `turn`."""
    o = rounded([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], r, 5) if r else np.array([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)])
    t = fill(o)
    s = Sheet(np.column_stack([o, np.full(len(o), lift)]), np.tile([0.0, 0, 1], (len(o), 1)), t, np.column_stack([o[:, 0] / w + 0.5, o[:, 1] / h + 0.5]))
    return outward(s.moved(at, turn))


def to_driver(tilt):
    """A frame that faces the people in the car: x to their right, y up, z towards them, leaning back by `tilt`."""
    n = np.array([0, np.sin(tilt), -np.cos(tilt)])
    u = np.array([-1.0, 0, 0])
    return np.stack([u, np.cross(n, u), n], 1)


def screen(car):
    """The screen in the middle stands free above the brow."""
    turn, at = to_driver(0.20), np.array([0.0, 0.962, 0.560])
    o = rounded([(-0.116, -0.068), (0.116, -0.068), (0.116, 0.068), (-0.116, 0.068)], 0.011, 8)
    car.add("cab", "gloss", plate(o, 0.011, 0.003, 3).moved(at - turn[:, 2] * 0.011, turn))
    car.add("cab", "satin", plate(o * 1.008, 0.006, 0.002, 2).moved(at - turn[:, 2] * 0.0125, turn))
    car.add("cab_text", "screen", board(0.198, 0.111, turn, at, 0.003, 0.0004))
    car.add("cab", "hard", block(at + [0, -0.045, 0.045], (0.10, 0.06, 0.07), 0.012))


def instruments(car):
    """Two dials and a small screen between them, behind the wheel."""
    turn = to_driver(0.16)
    car.add("cab_text", "cluster", board(0.300, 0.118, turn, DIALS + [0, 0, -0.004]))
    for dx in (-0.088, 0.088):
        at = DIALS + [0, 0, -0.004] + turn[:, 0] * dx
        lay = np.stack([turn[:, 0], turn[:, 2], np.cross(turn[:, 0], turn[:, 2])], 1)
        car.add("cab", "chrome", lathe([(0.0540, 0.0), (0.0540, 0.005), (0.0532, 0.0062), (0.0520, 0.0050), (0.0505, 0.0005)], 56).moved(at, lay))


# ------------------------------------------------------------ wheel, column, pedals

HUB = np.array([0.37, 0.868, 0.395])
WHEEL_TURN = to_driver(np.radians(24))
RIM = 0.183


def rim_line(n=120):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    x, y = np.sin(a) * RIM, np.cos(a) * RIM
    # Flatter at the bottom
    y = smax(y, -0.149, 0.075)
    return a, spaced(np.column_stack([x, y, np.zeros(n)]), 2 * np.pi * RIM / n, True)


def steering(car: Car, h=0.0042):
    put = lambda s: s.moved(HUB, WHEEL_TURN)
    _, line = rim_line()
    a = np.arctan2(line[:, 0], line[:, 1])
    # Room for thumbs at ten and two
    thumb = bump(np.abs(a) - 1.05, 0.20)
    k = np.linspace(0, 2 * np.pi, 15)[:-1]
    section = np.column_stack([np.cos(k) * 0.0150, np.sin(k) * 0.0168])
    car.add("cab", "wrap", put(sweep(line, section, (0, 0, 1), True, 70, scale=1 + 0.11 * thumb)))
    inner = line * [1 - 0.0150 / RIM, 1 - 0.0150 / RIM, 1]
    n = -inner / np.linalg.norm(inner, axis=1, keepdims=True)
    st = Car()
    for dz in (-0.0022, 0.0022):
        stitch(st, "cab", np.vstack([inner, inner[:1]]) + [0, 0, dz], np.vstack([n, n[:1]]), 0.0075, 0.0045)
    car.add("cab", "stitch", put(join(st.parts[("cab", "stitch")])))

    def arms(p):
        x, y, z = p[:, 0], p[:, 1], p[:, 2]
        r = np.hypot(x, y)
        ax = np.abs(x)
        # Two broad arms to the sides, and one below that splits in two
        side = smax(np.abs(y + 0.012 + 0.10 * np.clip(ax - 0.07, 0, 1)) - 0.0270 + 0.05 * np.clip(ax - 0.06, 0, 1), np.abs(z + 0.018 - 0.16 * np.clip(ax - 0.07, 0, 1)) - 0.0085, 0.006)
        low = smax(smax(np.abs(ax - 0.026 - 0.05 * np.clip(-y - 0.06, 0, 1)) - 0.0105, np.abs(z + 0.018 - 0.15 * np.clip(-y - 0.07, 0, 1)) - 0.0080, 0.005), y + 0.03, 0.01)
        d = smin(side, low, 0.010)
        reach = np.where(y < -0.10, 0.150 + 0 * r, RIM - 0.008)
        d = smax(d, np.where(y < -0.10, -y - reach, r - reach), 0.004)
        back = smax(r - 0.060, np.abs(z + 0.045) - 0.030, 0.012)
        return smin(d, back, 0.02)

    def pad(p):
        x, y, z = p[:, 0], p[:, 1], p[:, 2]
        w = 0.078 - 0.16 * np.clip(-y - 0.01, 0, 1)
        d = ((np.abs(x) / w) ** 3.4 + (np.abs(y + 0.010) / 0.060) ** 3.0) ** (1 / 3.2) - 1
        d = d * 0.055
        dome = z - 0.006 + 1.6 * (x**2 + (y + 0.01) ** 2)
        return smax(smax(d, dome, 0.014), -z - 0.03, 0.006)

    keys = lambda p: smax(np.abs(np.abs(p[:, 0]) - 0.108) - 0.027, np.abs(p[:, 1] + 0.013 + 0.10 * (np.abs(p[:, 0]) - 0.07)) - 0.0200, 0.012)
    low, high = (-0.19, -0.17, -0.08), (0.19, 0.06, 0.025)
    found = zones(arms, low, high, h, [lambda p: np.where(p[:, 2] > -0.022, keys(p), 1.0)], lambda m: np.where((keys(m) < 0) & (m[:, 2] > -0.022), "gloss", "hard"), 1.8e-4, 0.04, 0.88)
    for name, s in found.items():
        car.add("cab", name, put(s))
    car.add("cab", "soft", put(solid(pad, (-0.1, -0.08, -0.035), (0.1, 0.06, 0.02), h, 1.5e-4, 0.03, 0.9)))
    for material, s in pill(0.056, 0.024, 0.0022):
        q = s.moved((0, 0.004, 0.0052))
        car.add("cab_text", material, put(q))
    # Keys on the arms
    for e in (1, -1):
        cx = 0.108 * e
        z = -0.018 + 0.16 * 0.038 + 0.0085
        for dx, dy, w, hh in ((-0.0135, 0.0065, 0.022, 0.0125), (0.0135, 0.0065, 0.022, 0.0125), (-0.0135, -0.0085, 0.022, 0.0125), (0.0135, -0.0085, 0.022, 0.0125)):
            y = -0.0168 + dy
            car.add("cab", "hard", put(block((cx + dx, y, z + 0.0005), (w, hh, 0.005), 0.0016)))
        for lines, dx, dy in (([[(-1, 0), (1, 0)], [(0, -1), (0, 1)]] if e > 0 else [[(-0.6, -1), (0.7, 0), (-0.6, 1)]], 0.0135, 0.0065), ([[(-1, 0), (1, 0)]] if e > 0 else [[(0.6, -1), (-0.7, 0), (0.6, 1)]], -0.0135, 0.0065), ([[(-1, -0.6), (1, -0.6)], [(-1, 0), (1, 0)], [(-1, 0.6), (1, 0.6)]], 0.0135, -0.0085), ([[(-0.8, 0.8), (-0.8, -0.2), (0.8, -0.2), (0.8, 0.8)], [(0, -0.2), (0, -1)]], -0.0135, -0.0085)):
            for path in lines:
                car.add("cab_text", "label", put(ribbon(np.array(path) * 0.0026, 0.0006, 0.0).moved((cx + dx, -0.0168 + dy, z + 0.0033))))
    column(car)


def column(car):
    axis = WHEEL_TURN[:, 2]

    def f(p):
        q = (p - HUB) @ WHEEL_TURN
        t = np.clip((-q[:, 2] - 0.06) / 0.16, 0, 1)
        d = smax(smax(np.abs(q[:, 0]) - 0.050 - 0.012 * t, q[:, 1] - 0.036 - 0.01 * t, 0.03), -q[:, 1] - 0.060 - 0.02 * t, 0.035)
        d = smax(d, q[:, 2] + 0.060, 0.008)
        return smax(d, -q[:, 2] - 0.24, 0.01) + 0.0022 * bump(q[:, 1] + 0.004, 0.0016)

    car.add("cab", "hard", solid(f, HUB + [-0.09, -0.16, 0.0], HUB + [0.09, 0.10, 0.30], 0.006, 2e-4, 0.05, 0.88))
    for e in (1, -1):
        t = np.linspace(0, 1, 16)[:, None]
        a, b = HUB - axis * 0.095 + [0.045 * e, 0.012, 0], HUB - axis * 0.082 + [0.158 * e, 0.032, 0]
        line = a + (b - a) * t + np.array([0, 0.010, 0]) * np.sin(t * np.pi)
        size = np.interp(t[:, 0], [0, 0.15, 0.6, 0.97, 1], [0.8, 0.72, 0.95, 1.12, 0.9])
        car.add("cab", "hard", sweep(line, rounded([(-0.0055, -0.0085), (0.0055, -0.0085), (0.0055, 0.0085), (-0.0055, 0.0085)], 0.0050, 4), axis, angle=70, scale=size))
        car.add("cab", "satin", sweep(line[11:13], rounded([(-0.0060, -0.0092), (0.0060, -0.0092), (0.0060, 0.0092), (-0.0060, 0.0092)], 0.0052, 4), axis, angle=70, scale=size[11:13]))
    # Start button beside the wheel
    at = strike(dash_solid, [[0.185, 0.770, 0.3]], [[0, 0, 1]])[0]
    n = gradient(dash_solid, at[None])[0]
    side = np.array([1.0, 0, 0])
    turn = np.stack([side, n, np.cross(side, n)], 1)
    car.add("cab", "satin", lathe([(0.0172, -0.003), (0.0172, 0.0030), (0.0155, 0.0042), (0.0145, 0.0030)], 36).moved(at, turn))
    car.add("cab", "gloss", lathe([(0.0146, 0.0), (0.0146, 0.0032), (0.0135, 0.0040), (1e-4, 0.0036)], 36).moved(at, turn))
    face = np.stack([-side, np.cross(n, -side), n], 1)
    a = np.linspace(0.7, 2 * np.pi - 0.7, 16)
    car.add("cab_text", "label", ribbon(np.column_stack([np.sin(a), np.cos(a)]) * 0.0048, 0.0008, 0.0044).moved(at, face))
    car.add("cab_text", "label", ribbon(np.array([(0, 0.001), (0, 0.0062)]), 0.0008, 0.0044).moved(at, face))


def pedals(car):
    """Clutch, brake and accelerator. Their order is the same wherever the wheel is, so the game only moves them across."""
    for dx, w, hh, y, z in ((0.090, 0.056, 0.052, 0.405, 0.845), (0.0, 0.058, 0.052, 0.405, 0.845)):
        turn = to_driver(0.55)
        at = np.array([dx, y, z])
        o = rounded([(-w / 2, -hh / 2), (w / 2, -hh / 2), (w / 2, hh / 2), (-w / 2, hh / 2)], 0.008, 5)
        car.add("pedals", "rubber", plate(o, 0.012, 0.003).moved(at, turn))
        for k in range(4):
            car.add("pedals", "rubber", block((0, (k - 1.5) * 0.011, 0.0125), (w * 0.8, 0.005, 0.004), 0.0015).moved(at, turn))
        arm = np.array([at - turn[:, 2] * 0.004, at + [0, 0.06, 0.045], at + [0, 0.17, 0.075], at + [0, 0.28, 0.080]])
        car.add("pedals", "steel_dark", sweep(spline_outline(arm, 6, False), rounded([(-0.005, -0.011), (0.005, -0.011), (0.005, 0.011), (-0.005, 0.011)], 0.002, 2), (0, 0, -1)))
    turn = to_driver(0.75)
    at = np.array([-0.095, 0.345, 0.850])
    o = rounded([(-0.024, -0.075), (0.024, -0.075), (0.026, 0.075), (-0.022, 0.075)], 0.010, 5)
    car.add("pedals", "rubber", plate(o, 0.012, 0.004).moved(at, turn))
    for k in range(9):
        car.add("pedals", "rubber", block((0.001, (k - 4) * 0.0155, 0.0125), (0.036, 0.005, 0.004), 0.0015).moved(at, turn))
    # Foot rest
    at = np.array([0.205, 0.345, 0.835])
    car.add("pedals", "rubber", plate(rounded([(-0.032, -0.09), (0.032, -0.09), (0.032, 0.09), (-0.032, 0.09)], 0.012, 5), 0.014, 0.004).moved(at, to_driver(0.8)))


# ------------------------------------------------------------ seats


def turned_about(p, at, angle):
    """Points in the frame of a seat back that leans by `angle`: x across, y up along it, z out of its face."""
    q = p - at
    c, s = np.cos(angle), np.sin(angle)
    return np.column_stack([q[:, 0], q[:, 1] * c - q[:, 2] * s, q[:, 1] * s + q[:, 2] * c])


LEAN = np.radians(23)
HIP = np.array([0.0, 0.445, -0.185])
SEAM = 0.0036


def seam(d, width=0.0038, deep=0.005):
    return deep * np.maximum(1 - np.abs(d) / width, 0) ** 1.3


def cushion_middle(p):
    """Inside the plain middle of the cushion, from above."""
    half = 0.148 + 0.018 * np.clip((p[:, 2] + 0.1) / 0.4, 0, 1)
    return smax(np.abs(p[:, 0]) - half, p[:, 2] - 0.262, 0.05)


def cushion_side(p):
    return p[:, 1] - 0.437 - 0.04 * np.clip((p[:, 2] + 0.05) / 0.35, 0, 1)


def cushion(p):
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    top = 0.492 + 0.05 * np.clip((z + 0.05) / 0.35, 0, 1.2) ** 1.5
    m = cushion_middle(p)
    # The middle is soft between its seams, the sides rise
    rise = 0.040 * np.clip(m / 0.075, 0, 1) ** 1.5 * np.clip((0.34 - z) / 0.12, 0.25, 1)
    d = smax(y - top - rise, np.abs(x) - 0.262 + 0.05 * np.clip((0.40 - y) / 0.1, 0, 1), 0.060)
    d = smax(d, z - 0.335 + 0.35 * np.clip(0.50 - y, 0, 1) ** 1.3 * 0.6 + 0.16 * x**2, 0.075)
    d = smax(d, -0.235 - z, 0.03)
    d = smax(d, 0.345 - y + 0.06 * np.clip((z - 0.1) / 0.2, 0, 1), 0.02)
    return d + seam(m) * (y > 0.43)


def back_middle(q):
    half = 0.140 + 0.030 * np.clip(q[:, 1] / 0.5, 0, 1)
    return smax(np.abs(q[:, 0]) - half, q[:, 1] - 0.535, 0.06)


def backrest(p):
    q = turned_about(p, HIP, LEAN)
    x, y, z = q.T
    m = back_middle(q)
    face = 0.052 + 0.020 * bump(y - 0.14, 0.12) - 0.012 * np.clip((y - 0.3) / 0.3, 0, 1)
    side = 0.052 * np.clip(m / 0.072, 0, 1) ** 1.5 * np.clip((0.60 - y) / 0.16, 0, 1)
    wide = 0.258 - 0.055 * np.clip((y - 0.30) / 0.32, 0, 1) ** 1.6 - 0.02 * np.clip((0.08 - y) / 0.1, 0, 1)
    d = smax(z - face - side, np.abs(x) - wide, 0.055)
    d = smax(d, -z - 0.060 + 0.25 * np.clip(np.abs(x) - 0.10, 0, 1) ** 1.5 + 0.03 * np.clip((y - 0.45) / 0.2, 0, 1), 0.045)
    d = smax(d, y - 0.655 + 0.9 * np.abs(x) ** 2.6, 0.075)
    d = smax(d, -0.065 - y, 0.03)
    return d + seam(m) * (z > 0)


HEAD_AT = np.array([0.0, 0.762, 0.020])


def headrest(p, half=0.138, tall=0.093):
    q = turned_about(p, HIP, LEAN) - HEAD_AT
    x, y, z = q.T
    d = ((np.abs(x) / half) ** 3.4 + (np.abs(y) / tall) ** 3.2) ** (1 / 3.3) - 1
    d = smax(d * 0.09, np.abs(z + 0.006 * np.cos(x * 9)) - 0.046, 0.045)
    return d


def panelled(car, group, f, low, high, h, middle, side, turn=None, cloth="cloth", weave="weave", error=6.0e-4):
    """A cushion in two cloths with a stitched line between them. `side` is zero on the piped edge around it."""
    lines = [lambda p, o=o: middle(p) - o for o in (-SEAM, -0.0012, 0.0012, SEAM)]
    p, t = raw(f, low, high, 0.011)
    p, t, v = cut(p, t, side, f)
    for ring in outlines(pick(p, p, t, v < 0)):
        line = settle(f, spaced(ring, 0.014, True), 3)
        car.add(group, "wrap", tube(line - gradient(f, line) * 0.0006, 0.0022, 7, True))

    def label(m):
        v = middle(m)
        return np.where(np.abs(v) < 0.0012, "deep", np.where(v < 0, weave, cloth)).astype("U8")

    found = zones(f, low, high, h, lines, label, error, 0.055, 0.87)
    for name, s in found.items():
        car.add(group, name, s if turn is None else turn(s))
    return found


def front_seat(h=0.0062):
    """One front seat around x = 0, as the one on the left: its outside is at +x."""
    car = Car()
    panelled(car, "s", cushion, (-0.29, 0.32, -0.26), (0.29, 0.60, 0.37), h, lambda p: np.where(p[:, 1] > 0.455, cushion_middle(p), 1.0), cushion_side)
    bm = lambda p: np.where(turned_about(p, HIP, LEAN)[:, 2] > 0, back_middle(turned_about(p, HIP, LEAN)), 1.0)
    panelled(car, "s", backrest, (-0.29, 0.34, -0.60), (0.29, 1.10, 0.02), h, bm, lambda p: turned_about(p, HIP, LEAN)[:, 2] - 0.004)
    panelled(car, "s", headrest, (-0.17, 1.02, -0.62), (0.17, 1.27, -0.36), h, lambda p: np.full(len(p), 1.0), lambda p: turned_about(p, HIP, LEAN)[:, 2] - HEAD_AT[2] + 0.012)
    # Stitches beside the seams
    for m, f, up, span in ((cushion_middle, cushion, "y", (-0.17, 0.24)), (None, backrest, "z", (0.08, 0.50))):
        for e in (1, -1):
            t = np.linspace(*span, 50)
            if m is not None:
                half = 0.148 + 0.018 * np.clip((t + 0.1) / 0.4, 0, 1) + 0.0075
                line = strike(f, np.column_stack([e * half, np.full(50, 0.8), t]), [[0, -1, 0]])
            else:
                half = 0.140 + 0.030 * np.clip(t / 0.5, 0, 1) + 0.0075
                n = np.array([0, np.sin(LEAN), np.cos(LEAN)])
                d = np.array([0, np.cos(LEAN), -np.sin(LEAN)])
                line = strike(f, HIP + np.column_stack([e * half, 0 * t, 0 * t]) + d * t[:, None] + n * 0.3, [-n])
            stitch(car, "s", line, gradient(f, line), 0.0068, 0.0042)
    # Posts of the head rest
    d = np.array([0, np.cos(LEAN), -np.sin(LEAN)])
    for x in (-0.055, 0.055):
        a = HIP + [x, 0, 0] + d * 0.60
        car.add("s", "chrome", tube([a, a + d * 0.05, a + d * 0.10], 0.0055, 12, up=(1, 0, 0)))
        car.add("s", "hard", lathe([(0.013, -0.004), (0.013, 0.010), (0.010, 0.0125), (0.006, 0.0125)], 18).moved(HIP + [x, 0, 0] + d * 0.648, rotation([1, 0, 0], -LEAN)))
    # Base: covers, rails, levers
    side = rounded([(-0.245, 0.285), (0.235, 0.300), (0.275, 0.385), (0.10, 0.418), (-0.10, 0.425), (-0.190, 0.500), (-0.265, 0.505), (-0.275, 0.36)], [0.02, 0.03, 0.03, 0.1, 0.06, 0.03, 0.03, 0.03], 7)
    place = lambda p: np.column_stack([0.244 + p[:, 2], p[:, 1], p[:, 0]])
    car.add("s", "hard", fix(plate(side, 0.022, 0.008, 3, place)))
    inner = lambda p: np.column_stack([-0.244 - p[:, 2], p[:, 1], p[:, 0]])
    car.add("s", "hard", fix(plate(side, 0.018, 0.006, 3, inner)))
    for x in (-0.19, 0.19):
        car.add("s", "steel_dark", block((x, 0.277, 0.04), (0.045, 0.020, 0.62), 0.004))
        car.add("s", "hard", block((x, 0.33, 0.02), (0.03, 0.10, 0.42), 0.006))
    line = spline_outline(np.array([[0.276, 0.395, 0.22], [0.282, 0.398, 0.12], [0.280, 0.402, 0.02], [0.272, 0.402, -0.03]]), 6, False)
    car.add("s", "hard", sweep(line, rounded([(-0.006, -0.011), (0.006, -0.011), (0.006, 0.011), (-0.006, 0.011)], 0.005, 4), angle=70))
    dial = np.stack([[0, 0, 1], [1, 0, 0], [0, 1, 0]], 1).astype(float)
    car.add("s", "hard", lathe([(0.032, 0.0), (0.030, 0.018), (0.026, 0.021), (1e-4, 0.021)], 14, 20).moved((0.264, 0.455, -0.215), dial))
    bar = np.array([(-0.16, 0.305, 0.335), (-0.15, 0.300, 0.355), (0, 0.298, 0.360), (0.15, 0.300, 0.355), (0.16, 0.305, 0.335)])
    car.add("s", "steel_dark", tube(spline_outline(bar, 6, False), 0.006, 10))
    # The back of the seat: a pocket
    u, v = 9, 7
    rows = []
    for yy in np.linspace(0.06, 0.36, v):
        x = np.linspace(-0.175, 0.175, u)
        start = HIP + np.column_stack([x, 0 * x, 0 * x]) + d * yy - np.array([0, np.sin(LEAN), np.cos(LEAN)]) * 0.3
        line = strike(backrest, start, [[0, np.sin(LEAN), np.cos(LEAN)]])
        rows.append(line - np.array([0, np.sin(LEAN), np.cos(LEAN)]) * (0.004 + 0.010 * (yy - 0.06) / 0.30))
    s = strip(np.array(rows), angle=70)
    car.add("s", "cloth", s, s.turned())
    car.add("s", "belt", tube(rows[-1], 0.0045, 8))
    return car


def seats(car: Car):
    one = front_seat()
    for (_, m), sheets in one.parts.items():
        car.add("trim", m, *[s.moved((SEAT_X, 0, 0)) for s in sheets])
    bench(car)


REAR = np.array([0.0, 0.50, -1.015])
REAR_LEAN = np.radians(25)


def rear_mid(x):
    """Distance past the two sitting places of the back seat."""
    return np.abs(np.abs(x) - 0.345) - 0.185


def rear_cushion(p):
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    m = smax(rear_mid(x), z + 0.585, 0.05)
    top = 0.515 + 0.035 * np.clip((z + 0.95) / 0.35, 0, 1)
    fall = 0.020 * np.clip(-m / 0.09, 0, 1) ** 0.8
    d = smax(y - top + fall - 0.010, np.abs(x) - 0.655, 0.05)
    d = smax(d, z + 0.505 + 0.5 * np.clip(0.50 - y, 0, 1) ** 1.5, 0.06)
    d = smax(d, -1.10 - z, 0.03)
    return smax(d, 0.335 - y, 0.02) + seam(m) * (y > 0.45)


def rear_back(p):
    q = turned_about(p, REAR, REAR_LEAN)
    x, y, z = q.T
    m = smax(rear_mid(x), y - 0.455, 0.06)
    fall = 0.020 * np.clip(-m / 0.09, 0, 1) ** 0.8
    d = smax(z - 0.072 + fall, np.abs(x) - 0.625 + 0.05 * np.clip((y - 0.4) / 0.2, 0, 1), 0.05)
    d = smax(d, -z - 0.050, 0.03)
    d = smax(d, y - 0.545 - 0.02 * bump(np.abs(x) - 0.345, 0.15), 0.055)
    d = smax(d, -0.08 - y, 0.03)
    # Folds in two parts
    return d + seam(m) * (z > 0) + 0.02 * np.maximum(1 - np.abs(x - 0.135) / 0.005, 0) * (z > -0.02)


def bench(car: Car, h=0.0068):
    half = lambda p: -p[:, 0]
    for f, low, high, mid in (
        (rear_cushion, (-0.012, 0.31, -1.14), (0.69, 0.58, -0.46), lambda p: np.where(p[:, 1] > 0.47, smax(rear_mid(p[:, 0]), p[:, 2] + 0.585, 0.05), 1.0)),
        (rear_back, (-0.012, 0.40, -1.36), (0.66, 1.06, -0.90), lambda p: np.where(turned_about(p, REAR, REAR_LEAN)[:, 2] > 0, smax(rear_mid(p[:, 0]), turned_about(p, REAR, REAR_LEAN)[:, 1] - 0.455, 0.06), 1.0)),
    ):
        # The fold line is on the left side only, so both halves are drawn
        g = lambda p, f=f: f(p)
        lines = [half] + [lambda p, o=o, mid=mid: mid(p) - o for o in (-SEAM, -0.0012, 0.0012, SEAM)]
        label = lambda m, mid=mid: np.where(half(m) > 0, "", np.where(np.abs(mid(m)) < 0.0012, "deep", np.where(mid(m) < 0, "weave", "cloth"))).astype("U8")
        for name, s in zones(g, low, high, h, lines, label, 5e-4, 0.05, 0.93).items():
            car.add("trim", name, s)
    d = np.array([0, np.cos(REAR_LEAN), -np.sin(REAR_LEAN)])
    for x, w in ((0.345, 0.118), (0.0, 0.10)):
        def rest(p, x=x, w=w):
            q = turned_about(p, REAR, REAR_LEAN) - [x, 0.618, 0.012]
            k = ((np.abs(q[:, 0]) / w) ** 3.4 + (np.abs(q[:, 1]) / 0.068) ** 3.2) ** (1 / 3.3) - 1
            return smax(k * 0.07, np.abs(q[:, 2]) - 0.040, 0.04)

        at = REAR + [x, 0, 0] + d * 0.618
        s = solid(rest, at - [0.15, 0.10, 0.09], at + [0.15, 0.10, 0.09], h, 3e-4, 0.05, 0.9)
        car.add("trim" if x else "cab", "cloth", s)
        for dx in (-0.045, 0.045):
            a = REAR + [x + dx, 0, 0] + d * 0.52
            car.add("trim" if x else "cab", "chrome", tube([a, a + d * 0.07], 0.005, 10, up=(1, 0, 0)))


# ------------------------------------------------------------ between the seats


def console_top(z):
    return curve((-0.50, 0.505), (-0.36, 0.515), (-0.22, 0.500), (-0.10, 0.462), (0.05, 0.462), (0.20, 0.472), (0.33, 0.486), (0.46, 0.530), (0.60, 0.62))(z)


def console_solid(p):
    x, y, z = p.T
    half = 0.094 + 0.014 * np.clip((z - 0.2) / 0.3, 0, 1) + 0.10 * np.clip(0.46 - y, 0, 0.25) ** 1.1
    d = smax(np.abs(x) - half, y - console_top(z) + 0.5 * x**2, 0.022)
    d = smax(smax(d, -0.50 - z, 0.03), z - 0.62, 0.01)
    # Two holders for cups
    for cz in (0.082, -0.004):
        hole = np.hypot(x - 0.034, z - cz) - 0.0365
        d = smax(d, -smax(hole, 0.400 - y, 0.004), 0.003)
    # The slot of the hand brake
    slot = smax(smax(np.abs(x + 0.048) - 0.019, np.abs(z + 0.085) - 0.150, 0.008), 0.415 - y, 0.004)
    d = smax(d, -slot, 0.004)
    # The tray in front of the gear lever
    tray = smax(smax(np.abs(x) - 0.074, np.abs(z - 0.415) - 0.050, 0.02), console_top(z) - 0.030 - y, 0.01)
    d = smax(d, -tray, 0.005)
    lid = np.abs(z + 0.375) - 0.118
    return d + 0.0035 * np.maximum(1 - np.abs(lid) / 0.0022, 0) * (y > 0.43)


def console(car: Car, h=0.0062):
    lid = lambda p: np.where(p[:, 1] > 0.475, np.abs(p[:, 2] + 0.375) - 0.118, 1.0)
    trim_ = lambda p: np.where(p[:, 1] > console_top(p[:, 2]) - 0.012, inside_polygon(p[:, [0, 2]], PANEL), 1.0)
    low = lambda p: 0.256 - p[:, 1]
    deep = lambda p: p[:, 1] - console_top(p[:, 2]) + 0.013 + 0.5 * p[:, 0] ** 2
    inner = lambda p: np.maximum(deep(p), np.abs(p[:, 0]) - 0.080)

    def label(m):
        out = np.full(len(m), "hard", dtype="U8")
        out[trim_(m) < 0] = "gloss"
        out[lid(m) < 0] = "soft"
        out[inner(m) < 0] = "deep"
        out[low(m) > 0] = ""
        return out

    cuts = [low, trim_, inner] + [lambda p, o=o: lid(p) - o for o in (-0.0022, 0, 0.0022)]
    found = zones(console_solid, (-0.15, 0.245, -0.52), (0.15, 0.66, 0.62), h, cuts, label, 2.2e-4, 0.06, 0.9)
    for name, s in found.items():
        car.add("cab", name, s)
    for cz in (0.082, -0.004):
        a = np.linspace(0, 2 * np.pi, 40, endpoint=False)
        x, z = 0.034 + np.cos(a) * 0.0375, cz + np.sin(a) * 0.0375
        car.add("cab", "satin", tube(np.column_stack([x, console_top(z) - 0.5 * x**2 + 0.0005, z]), 0.0015, 6, True))
    gear(car)
    brake(car)


PANEL = rounded([(-0.084, 0.190), (0.084, 0.190), (0.086, 0.345), (-0.086, 0.345)], 0.016, 8)


def gear(car):
    """A lever in a leather sleeve with folds, and a knob with the gears on it."""
    foot, knob = np.array([0.0, 0.482, 0.268]), np.array([0.0, 0.607, 0.252])
    rows = []
    a = np.linspace(0, 2 * np.pi, 44, endpoint=False)
    for t in np.linspace(0, 1, 20):
        c = foot + (knob - foot) * (t * 0.80)
        w, l = 0.050 * (1 - t) ** 1.5 + 0.0115, 0.056 * (1 - t) ** 1.5 + 0.0115
        fold = 1 + (0.055 * np.sin(t * 24) * (1 - t) + 0.05 * np.cos(4 * a + 0.8) * np.sin(np.pi * t))
        k = (np.abs(np.cos(a)) ** 3 + np.abs(np.sin(a)) ** 3) ** (-1 / 3) * (1 - t) + t
        rows.append(np.column_stack([c[0] + np.cos(a) * w * fold * k, np.full(44, c[1]), c[2] - np.sin(a) * l * fold * k]))
    s = strip(np.array(rows), True, 70)
    car.add("cab", "wrap", s if ((s.p - foot) * s.n)[:, [0, 2]].sum() > 0 else s.turned())
    ring = rows[0] + [0, 0.0015, 0]
    car.add("cab", "satin", tube(ring, 0.0028, 8, True))
    for k in (0, 11, 22, 33):
        line = np.array([r[k] for r in rows[1:15]])
        out = line - (foot + (knob - foot) * np.linspace(0.04, 0.6, 14)[:, None])
        out[:, 1] = 0
        out /= np.linalg.norm(out, axis=1, keepdims=True)
        stitch(car, "cab", line, out, 0.006, 0.0036)

    def ball(p):
        q = p - knob
        d = ((np.abs(q[:, 0]) / 0.0235) ** 2.6 + (np.abs(q[:, 1] + 0.004) / 0.031) ** 2.4 + (np.abs(q[:, 2]) / 0.0270) ** 2.6) ** (1 / 2.5) - 1
        d = d * 0.024
        return smax(d, q[:, 1] - 0.0225, 0.005)

    car.add("cab", "wrap", solid(ball, knob - 0.045, knob + 0.045, 0.0035, 1e-4, 0.02, 0.9))
    lay = np.stack([[1, 0, 0], [0, 1, 0], [0, 0, 1]], 1).astype(float)
    car.add("cab", "satin", lathe([(0.0148, 0.0), (0.0148, 0.0012), (0.0138, 0.0018), (1e-4, 0.0018)], 32).moved(knob + [0, 0.0222, 0], lay))
    top = np.stack([[-1, 0, 0], [0, 0, 1], [0, 1, 0]], 1).astype(float)
    car.add("cab_text", "knob", board(0.024, 0.024, top, knob + [0, 0.02425, 0], 0.0118))
    car.add("cab", "satin", lathe([(0.0135, -0.006), (0.0145, 0.0), (0.0135, 0.007)], 28).moved(knob + [0, -0.036, 0]))


def brake(car):
    a, b = np.array([-0.048, 0.462, -0.205]), np.array([-0.048, 0.515, 0.030])
    t = np.linspace(0, 1, 18)[:, None]
    line = a + (b - a) * t
    line[:, 1] += 0.010 * np.sin(t[:, 0] * np.pi)
    size = np.interp(t[:, 0], [0, 0.3, 0.45, 0.9, 1], [0.75, 0.8, 1.05, 1.0, 0.72])
    car.add("cab", "wrap", sweep(line, rounded([(-0.0125, -0.014), (0.0125, -0.014), (0.0125, 0.014), (-0.0125, 0.014)], 0.011, 5), angle=75, scale=size))
    d = (b - a) / np.linalg.norm(b - a)
    car.add("cab", "chrome", tube([b - d * 0.002, b + d * 0.009], 0.0062, 14))


# ------------------------------------------------------------ above


def above(car: Car):
    """Mirror, visors, lamps and handles."""
    roof_in = lambda x, z: strike(lambda p: -(body.upper(np.sqrt(p[:, 0] ** 2 + 1e-8), p[:, 1], p[:, 2]) + 0.036), np.column_stack([x, np.full(len(x), 1.2), z]), [[0, 1, 0]], 0.4)
    # Mirror on the screen, turned to the driver
    at = np.array([0.0, 1.240, 0.308])
    look = EYE - at
    look = look / np.linalg.norm(look) + np.array([0, -0.05, -1.0])
    n = look / np.linalg.norm(look)
    u = np.cross([0, 1, 0], n)
    u /= np.linalg.norm(u)
    turn = np.stack([u, np.cross(n, u), n], 1)

    def case(p):
        q = (p - at) @ turn
        d = ((np.abs(q[:, 0]) / 0.122) ** 4 + (np.abs(q[:, 1]) / 0.036) ** 3) ** (1 / 3.5) - 1
        d = d * 0.045
        dome = -q[:, 2] - 0.026 + 1.2 * q[:, 0] ** 2 + 5 * q[:, 1] ** 2
        return smax(smax(d, dome, 0.012), q[:, 2] - 0.006, 0.004)

    car.add("cab", "hard", solid(case, at - 0.14, at + 0.14, 0.005, 1.6e-4, 0.04, 0.9))
    w = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    o = np.column_stack([np.sign(np.cos(w)) * np.abs(np.cos(w)) ** 0.5 * 0.1165, np.sign(np.sin(w)) * np.abs(np.sin(w)) ** 0.62 * 0.0318])
    t = fill(o)
    car.add("cab", "mirror", outward(Sheet(np.column_stack([o, np.full(48, 0.0065)]), np.tile([0.0, 0, 1], (48, 1)), t).moved(at, turn)))
    # Its foot sticks to the glass above it, where the black print widens
    top = strike(body.skin, [[0, 1.325, 1.2]], [[0, 0, -1]])[0] + [0, -0.016, -0.008]
    car.add("cab", "hard", tube(spline_outline(np.array([at - n * 0.018, at - n * 0.036 + [0, 0.016, 0], (at + top) / 2 + [0, 0.008, 0.006], top]), 6, False), 0.009, 12))
    foot = lambda p: smax(box(p, top + [0, 0.004, -0.014], (0.038, 0.028, 0.024), 0.012), body.skin(p) + 0.007, 0.004)
    car.add("cab", "hard", solid(foot, top - 0.06, top + 0.06, 0.004, 2e-4, 0.03, 0.9))
    # Visors
    for e in (1,):
        x = np.array([0.155, 0.525])
        o = rounded([(x[0], 0.150), (x[1], 0.085), (x[1] - 0.02, 0.255), (x[0], 0.300)], 0.03, 7)

        def lay(p):
            r = roof_in(p[:, 0], p[:, 1])
            return r - np.column_stack([0 * p[:, 0], 0.008 + p[:, 2], 0 * p[:, 0]])

        s = plate(o, 0.016, 0.006, 3)
        # Follow the roof at the front edge only, so that it stays flat
        corners = lay(np.column_stack([[x[0], x[1], x[0]], [0.15, 0.15, 0.27], [0, 0, 0]]))
        ex = corners[1] - corners[0]
        ez = corners[2] - corners[0]
        ex /= np.linalg.norm(ex)
        nrm = np.cross(ez, ex)
        nrm /= np.linalg.norm(nrm)
        nrm = nrm if nrm[1] < 0 else -nrm
        q = s.p
        p = corners[0] + ex * (q[:, 0:1] - x[0]) + ez / np.linalg.norm(ez) * (q[:, 1:2] - 0.15) + nrm * q[:, 2:3]
        car.add("trim", "head", fix(smooth(p, s.t, 50)))
        car.add("trim", "chrome", tube([corners[1] + nrm * 0.008 + [0.0, 0, 0.0], corners[1] + nrm * 0.008 + [0.018, 0.004, 0.0]], 0.004, 8))
    # The panel with the reading lamps
    a = roof_in(np.array([0.0]), np.array([0.170]))[0]
    b = roof_in(np.array([0.0]), np.array([0.050]))[0]
    d = (a - b) / np.linalg.norm(a - b)
    nn = np.cross([1.0, 0, 0], d)
    nn = nn if nn[1] < 0 else -nn
    turn = np.stack([np.cross(d, nn), d, nn], 1)
    mid = (a + b) / 2
    o = rounded([(-0.095, -0.062), (0.095, -0.062), (0.080, 0.062), (-0.080, 0.062)], 0.022, 7)
    car.add("cab", "pale", fix(plate(o, 0.016, 0.006, 3).moved(mid - nn * 0.004, turn)))
    for e in (1, -1):
        o = rounded([(-0.030, -0.018), (0.030, -0.018), (0.028, 0.018), (-0.028, 0.018)], 0.008, 5)
        car.add("cab", "lamp_milk", fix(plate(o, 0.0145, 0.002, 2).moved(mid + turn[:, 0] * 0.046 * e - turn[:, 1] * 0.006, turn)))
        car.add("cab", "hard", fix(block((0, 0, 0), (0.020, 0.011, 0.005), 0.002).moved(mid + turn[:, 0] * 0.046 * e + turn[:, 1] * 0.030 + nn * 0.0125, turn)))
    # Handles over the doors
    for z0 in (-0.02, -0.78):
        z = np.linspace(z0 + 0.088, z0 - 0.088, 22)
        x = shell.rail_x(z) - 0.082
        base = roof_in(x, z)
        k = np.linspace(0, 1, 22)
        drop = 0.030 * np.clip(np.minimum(k, 1 - k) / 0.14, 0, 1) ** 0.6
        line = base - np.column_stack([drop * 0.35, drop, 0 * drop])
        if z0 > -0.5:
            car.add("off", "pale", sweep(line, rounded([(-0.006, -0.008), (0.006, -0.008), (0.006, 0.008), (-0.006, 0.008)], 0.0055, 4), angle=70))
        else:
            car.add("trim", "pale", sweep(line, rounded([(-0.006, -0.008), (0.006, -0.008), (0.006, 0.008), (-0.006, 0.008)], 0.0055, 4), angle=70))


def belts(car: Car):
    """Belts at rest: down the pillar from a loop, and buckles beside the seats."""
    strap = np.array([(-0.0235, -0.0007), (0.0235, -0.0007), (0.0235, 0.0007), (-0.0235, 0.0007)])
    ring = np.array([0.660, 1.130, -0.185])
    t = np.linspace(0, 1, 20)
    down = np.column_stack([0.668 + 0.052 * t**0.7, 1.130 - 0.815 * t, -0.185 + 0.075 * t])
    car.add("trim", "belt", sweep(down, strap[:, ::-1] * [1, 1], up=(1, 0, 0.1), angle=40))
    front = np.column_stack([0.652 + 0.046 * t**0.8, 1.128 - 0.760 * t, -0.187 + 0.012 * np.sin(t * np.pi) - 0.02 * t])
    car.add("trim", "belt", sweep(front, strap[:, ::-1], up=(1, 0, -0.1), angle=40))
    lay = np.stack([[0, 0, 1], [0, 1, 0], [-1, 0, 0]], 1).astype(float)
    car.add("trim", "hard", plate(rounded([(-0.036, -0.022), (0.036, -0.022), (0.028, 0.030), (-0.028, 0.030)], 0.012, 6), 0.016, 0.005, 3).moved(ring + [0.004, 0.012, 0], lay))
    tongue = front[9]
    car.add("trim", "chrome", plate(rounded([(-0.016, -0.045), (0.016, -0.045), (0.016, 0.0), (-0.016, 0.0)], 0.004, 4), 0.0022, 0.0006).moved(tongue + [-0.004, 0, 0], lay))
    car.add("trim", "hard", block(tongue + [-0.003, 0.008, 0], (0.010, 0.030, 0.062), 0.004))

    def buckle(group, at, way):
        way = np.asarray(way, float) / np.linalg.norm(way)
        side = np.cross(way, [0, 0, 1.0])
        side /= np.linalg.norm(side)
        turn = np.stack([side, way, np.cross(side, way)], 1)
        put = lambda s: s.moved(at, turn)
        car.add(group, "belt", put(block((0, -0.085, 0), (0.006, 0.13, 0.034), 0.002)))
        car.add(group, "hard", put(block((0, 0, 0), (0.020, 0.062, 0.046), 0.005, 3)))
        car.add(group, "buckle", put(block((0.0015, 0.030, 0.008), (0.014, 0.006, 0.026), 0.002)))

    buckle("trim", np.array([0.108, 0.545, -0.165]), (0.05, 1, 0.12))
    buckle("trim", np.array([0.175, 0.545, -0.975]), (0.0, 1, 0.55))
    # Back seat belts come over the shoulder of the seat
    t = np.linspace(0, 1, 16)
    line = np.column_stack([0.588 - 0.02 * t, 1.080 - 0.55 * t, -1.315 + 0.05 * np.sin(t * np.pi / 2) + 0.285 * t])
    car.add("trim", "belt", sweep(line, strap, up=(0, 0.4, 1), angle=40))


def build(car: Car, found):
    upper_lining(car)
    reveals(car, found, None)
    doors(car)
    floor(car)
    dash(car)
    steering(car)
    pedals(car)
    seats(car)
    console(car)
    above(car)
    belts(car)
