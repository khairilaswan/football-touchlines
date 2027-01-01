"""Pieces that every car needs, each to its own measure: wheels, lamps, glass, mirrors, wipers and signs."""

from __future__ import annotations

import numpy as np

from .field import rounded, spline_outline
from .form import gradient, net, smax, step
from .mesh import Sheet, block, fill, join, lathe, outward, pick, plate, rotation, smooth, strip, sweep, tube
from .panels import cut, evenly, half_ring, offset, rings, turned_to, wall

# The lathe turns around y. A wheel turns around x.
LAY = np.stack([[0, 0, 1], [1, 0, 0], [0, 1, 0]], 1).astype(float)


def turned(profile, sides=72, angle=35.0):
    """A ring around x from (radius, x) pairs."""
    return lathe(profile, sides, angle).moved((0, 0, 0), LAY)


def frame_of(n, up=(0, 1, 0)):
    """Columns: to the right as one looks at the face, up, and out of it."""
    n = np.asarray(n, float) / np.linalg.norm(n)
    u = np.asarray(up, float) - n * np.dot(up, n)
    u /= np.linalg.norm(u)
    return np.stack([np.cross(u, n), u, n], 1)


def stand(n):
    """Columns for a lathe whose axis points along `n`."""
    f = frame_of(n, (0, 1, 0) if abs(np.asarray(n)[1]) < 0.9 * np.linalg.norm(n) else (0, 0, 1))
    return np.stack([f[:, 0], f[:, 2], -f[:, 1]], 1)


def solid(f, low, high, h):
    """The surface where `f` is zero."""
    p, t = net(f, low, high, h)
    return Sheet(p, gradient(f, p), t)


def zones(f, low, high, h, cuts, label, near=True):
    """Mesh a solid, cut it along lines and name each piece. `label(points)` returns names, and '' drops a piece."""
    from .panels import refine

    p, t = net(f, low, high, h)
    if near and cuts:
        close = lambda q: np.min([np.abs(c(q)) for c in cuts], 0) < h * 0.9
        p, t = refine(p, t, close, h * 0.75, f)
    for c in cuts:
        p, t, _ = cut(p, t, c, f)
    n = gradient(f, p)
    names = np.asarray(label(p[t].mean(1)))
    return {str(k): pick(p, n, t, names == k) for k in np.unique(names) if k}


def put_zones(car, group, found, move=None):
    for name, s in found.items():
        car.add(group, name, s if move is None else move(s))


def slab(w, h, r=0.001, steps=3):
    """A section for a sweep: a flat bar with round edges."""
    return rounded([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], r, steps)


def bead(w, h, sides=9):
    a = np.linspace(0, 2 * np.pi, sides + 1)[:-1]
    return np.stack([np.cos(a) * w / 2, np.sin(a) * h / 2], 1)


# ------------------------------------------------------------ rings along edges


def along_edge(car, sheet, material, section, lift=0.0, into=0.0, group="body", step_=0.012, least=0.2, angle=60):
    """Pull a section along every open edge of a sheet. `into` moves the line towards the middle of the sheet."""
    for ring, n in rings(sheet, least):
        ring, n = evenly(ring, step_, True, n)
        line, closed = half_ring(ring)
        if not closed:
            n = gradient_like(line, ring, n)
        n = n / np.linalg.norm(n, axis=1, keepdims=True)
        d = np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0)
        inside = np.cross(n, d)
        inside /= np.maximum(np.linalg.norm(inside, axis=1, keepdims=True), 1e-9)
        car.add(group, material, sweep(line + n * lift + inside * into, section, n, closed, angle, capped=False))


def gradient_like(line, ring, n):
    near = ((line[:, None] - ring[None]) ** 2).sum(-1).argmin(1)
    return n[near]


def glazing(car, sheet, skin, edge, border, inset=0.003, frit="frit", glass="glass", lip=(0.009, 0.007), rubber="rubber"):
    """A pane with a black border. `edge` is zero on the rim of the pane and below zero inside."""
    f = lambda q: np.minimum(-edge(q) - border, 1) if not callable(border) else -edge(q) - border(q)
    p, t, v = cut(sheet.p, sheet.t, f, skin)
    n = gradient(skin, p)
    for label, mask in ((frit, v < 0), (glass, v > 0)):
        if mask.any():
            car.add("body", label, offset(pick(p, n, t, mask), -inset))
    if lip:
        along_edge(car, sheet, rubber, bead(*lip), lift=-inset + 0.0006)


def recess(car, sheet, material, depth, way, floor=None, curl=0.004, inset=0.0, steps=4, group="body"):
    """Walls that go in from the edge of an opening, and a floor at their end."""
    way = np.asarray(way, float) / np.linalg.norm(way)
    for ring, n in rings(sheet):
        ring, n = evenly(ring, 0.011, True, n)
        line, closed = half_ring(ring)
        if not closed:
            n = gradient_like(line, ring, n)
        d = np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0)
        into = np.cross(n, d)
        into /= np.maximum(np.linalg.norm(into, axis=1, keepdims=True), 1e-9)
        if not closed:
            into[[0, -1], 0] = 0
        rows = [line]
        for a in np.linspace(0, np.pi / 2, 4)[1:]:
            rows.append(line + into * curl * np.sin(a) - n * curl * (1 - np.cos(a)))
        start = rows[-1]
        for s in np.linspace(0, 1, steps + 1)[1:]:
            rows.append(start + way * depth * s + into * inset * s)
        car.add(group, material, wall(rows, closed, line.mean(0) if closed else line.mean(0) * [0, 1, 1]))
    if floor:
        car.add(group, floor, Sheet(sheet.p + way * (depth + curl * 0.5), sheet.n, sheet.t))


def light_bar(car, line, n, material, w, h, back=None, group="body", r=0.0016, rim=0.0035):
    """A bar of light along a line, in a bright or a dark channel."""
    car.add(group, material, sweep(line, slab(w, h, r), n, angle=60))
    if back:
        car.add(group, back, sweep(line - n * h * 0.9, slab(w + 2 * rim, h * 0.9, 0.0012, 2), n, angle=45))


def lens(car, at, way, r, group="body", tube_="lamp_dark", ring="chrome"):
    """A projector: an eye of glass in a tube with a bright ring."""
    put = lambda s: s.moved(at, stand(way))
    car.add(group, tube_, put(lathe([(r * 1.42, -0.05), (r * 1.42, 0.002), (r * 1.36, 0.006), (r * 1.24, 0.002), (r * 1.15, -0.010), (r * 1.10, -0.03)], 40)))
    car.add(group, ring, put(lathe([(r * 1.13, -0.014), (r * 1.11, 0.000), (r * 1.06, 0.002), (r * 1.0, -0.002), (r * 0.98, -0.012)], 40)))
    a = np.linspace(0, np.pi / 2, 9)
    car.add(group, "lens", put(lathe([(np.cos(t) * r, -0.008 + 0.50 * r * np.sin(t)) for t in a[:-1]] + [(1e-4, -0.008 + 0.50 * r)], 36, 60)))
    car.add(group, "reflector", put(lathe([(r, -0.020), (r * 0.55, -0.030), (1e-4, -0.032)], 30, 60)))


def cube_lens(car, at, way, w, h, group="body", up=(0, 1, 0), cells=1, dark="lamp_dark"):
    """A square lamp: a frame around small reflectors, each behind a lens with a soft bulge."""
    turn = frame_of(way, up)
    o = rounded([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], min(w, h) * 0.18, 6)
    ring = np.column_stack([o, np.zeros(len(o))])
    shape = [(1.13, 0.0), (1.10, 0.004), (1.03, 0.0045), (1.0, 0.0015), (0.98, -0.012), (0.80, -0.030)]
    rows = np.array([ring * [k, k, 1] + [0, 0, z] for k, z in shape])
    car.add(group, dark, turned_to(strip(rows, True, 40), np.concatenate([np.tile([0, 0, 1.0], (1, 1))])).moved(at, turn))
    for c in range(cells):
        cx = (c + 0.5) * w / cells - w / 2
        cw = w / cells * 0.94
        u, v = np.meshgrid(np.linspace(-1, 1, 11), np.linspace(-1, 1, 9))
        dome = lambda depth, lift: np.stack([cx + u * cw / 2, v * h * 0.48, lift + depth * (1 - u**2) * (1 - v**2)], -1)
        car.add(group, "lens", turned_to(strip(dome(0.008, -0.006), angle=70), (0, 0, 1)).moved(at, turn))
        car.add(group, "reflector", turned_to(strip(dome(-0.022, -0.012), angle=70), (0, 0, 1)).moved(at, turn))


# ------------------------------------------------------------ wheels


def tyre(car, R, rim, half, cuts=72):
    """A road tyre: its side with a raised band, four grooves around it, and sipes over the shoulder."""
    face = half - 0.0235
    side = [(rim, face + 0.004), (rim + 0.004, face + 0.0125), (rim + 0.010, face + 0.0165), (rim + 0.014, face + 0.0150), (rim + 0.018, face + 0.0185)]
    tall = R - rim
    for u, v in ((0.36, 0.0225), (0.52, 0.0235), (0.63, 0.0222)):
        side.append((rim + tall * u, face + v))
    a = rim + tall * 0.66
    side += [(a, face + 0.0230), (a + 0.0018, face + 0.0229), (a + 0.003, face + 0.0212), (rim + tall * 0.80, face + 0.0168), (rim + tall * 0.885, face + 0.0105), (rim + tall * 0.945, face + 0.0015), (rim + tall * 0.975, face - 0.0075)]
    flat = face - 0.0075
    tread = []
    y = lambda x: R - 0.0042 * (abs(x) / flat) ** 2.4
    for centre, w in ((flat * 0.66, 0.0050), (flat * 0.24, 0.0060)):
        tread += [(y(centre + w), centre + w), (y(centre + w) - 0.0065, centre + w * 0.7), (y(centre - w) - 0.0065, centre - w * 0.7), (y(centre - w), centre - w)]
    half_ = side + tread
    profile = half_ + [(r, -x) for r, x in half_[::-1]]
    car.add("wheel", "tyre", turned(profile[::-1], 120, 32))
    out = []
    for k in range(cuts):
        a = 2 * np.pi * k / cuts
        for e in (1, -1):
            x = np.array([flat * 0.76, flat * 0.9, flat + 0.002, flat + 0.009])
            r = np.array([y(flat * 0.76), y(flat * 0.9), rim + tall * 0.968, rim + tall * 0.944]) + 0.0003
            skew, w = 0.05 * np.linspace(0, 1, 4), 0.0011 / R
            row = lambda d: np.column_stack([x * e, np.cos(a + skew + d) * r, np.sin(a + skew + d) * r])
            q = strip(np.array([row(-w), row(w)]))
            out.append(turned_to(q, q.p * [0, 1, 1]))
    car.add("wheel", "gap", join(out))


def spoked(car, spokes, count, rim, front, h=0.0034, bright=None, paint="rim", cut_="rim_cut", back=0.075):
    """The face of a rim: one of `count` equal parts around +y, given as a solid, then turned. Where `bright(points, normals)` is
    above zero the metal is turned bright."""
    wide = np.sin(np.pi / count) * (rim + 0.004) + 0.006
    p, t = net(spokes, (front - back, -0.006, -wide), (front + 0.016, rim + 0.005, wide), h)
    for e in (1, -1):
        cutter = lambda q, e=e: np.sin(np.pi / count) * q[:, 1] - e * np.cos(np.pi / count) * q[:, 2] + 1e-9
        p, t, v = cut(p, t, cutter, None)
        t = t[v > 0]
    if bright is not None:
        f = lambda q: bright(q, gradient(spokes, q))
        p, t, v = cut(p, t, f, spokes)
        lit = v > 0
    else:
        lit = np.zeros(len(t), bool)
    n = gradient(spokes, p)
    for name, mask in ((cut_, lit), (paint, ~lit)):
        if mask.any():
            q = outward(pick(p, n, t, mask))
            car.add("wheel", name, *[q.moved((0, 0, 0), rotation([1, 0, 0], 2 * np.pi * k / count)) for k in range(count)])


def rim_ring(car, rim, front, half, lip="rim_cut", barrel="rim"):
    """The outer lip and the barrel behind the spokes."""
    car.add("wheel", lip, turned([(rim - 0.0155, front - 0.006), (rim - 0.0125, front - 0.0006), (rim - 0.0060, front + 0.0030), (rim - 0.001, front + 0.0068), (rim + 0.0035, front + 0.0120), (rim + 0.0045, front + 0.0140), (rim + 0.0020, front + 0.0152), (rim - 0.002, front + 0.0135)], 112, 50))
    inside = [(rim - 0.0150, front - 0.004), (rim - 0.018, front - 0.030), (rim - 0.026, 0.0), (rim - 0.026, -half * 0.4), (rim - 0.014, -half * 0.72), (rim - 0.006, -half * 0.86), (rim + 0.006, -half * 0.88)]
    s = turned(inside, 84, 50)
    car.add("wheel", barrel, turned_to(s, -s.p * [0, 1, 1]))
    # It is dark behind a wheel
    car.add("wheel", "gap", turned_to(turned([(rim - 0.012, -half * 0.84), (0.05, -half * 0.84)], 48), (1, 0, 0)))


def brakes(car, r, caliper="caliper", size=1.0, holes=0, sign=None):
    """A vented disc, its bell, a shield and a calliper that grips it from the front."""
    a, b = r * 0.53, r
    disc = [(a, 0.012), (a + 0.002, 0.000), (b - 0.002, 0.000), (b, -0.002), (b, -0.011), (b - 0.002, -0.0115), (b - 0.002, -0.0185), (b, -0.019), (b, -0.028), (b - 0.002, -0.030), (a, -0.030)]
    car.add("wheel", "disc", turned(disc[::-1], 84, 30))
    vanes = [block((0, 0, 0), (0.007, r * 0.16, 0.004), 0.0005, 1).moved((-0.015, r - 0.0865 * r, 0), None).moved((0, 0, 0), rotation([1, 0, 0], 2 * np.pi * k / 48)) for k in range(48)]
    car.add("wheel", "gap", *vanes)
    for k in range(holes):
        u = 2 * np.pi * k / holes
        q = a + (b - a) * (0.22 + 0.28 * (k % 3))
        car.add("wheel", "gap", turned([(1e-4, 0.0003), (0.0032, 0.0003)][::-1], 12).moved((0, q * np.cos(u), q * np.sin(u))))
    car.add("wheel", "hub", turned_to(turned([(0.0745, -0.02), (0.0745, 0.016), (0.071, 0.020), (0.03, 0.022), (1e-4, 0.022)], 44), (1, 0, 0)))
    s = turned([(0.05, -0.046), (r + 0.016, -0.046), (r + 0.021, -0.034)], 48)
    car.add("wheel", "under", s, s.turned())
    mid, half = r - 0.018, 0.5 * size

    def grip(p):
        y, z = p[:, 1], p[:, 2]
        q, u = np.hypot(y, z), np.arctan2(y, -z)
        f = smax(np.abs(q - mid) - 0.036, (np.abs(u - 0.50) - half) * mid, 0.016)
        f = smax(f, np.abs(p[:, 0] + 0.015) - 0.044 + 0.5 * np.clip(q - mid, 0, 1), 0.016)
        slot = smax(np.abs(p[:, 0] + 0.015) - 0.0175, q - b - 0.003, 0.004)
        window = smax((np.abs(u - 0.50) - 0.30 * size) * mid, np.abs(q - mid - 0.012) - 0.011, 0.006)
        # A rib on each side of the window
        rib = 0.0022 * np.cos(np.clip((u - 0.50) / half, -1, 1) * np.pi * 3.0) * (q < mid)
        return smax(smax(f + rib, -slot, 0.003), -smax(window, 0.012 - p[:, 0], 0.003), 0.004)

    car.add("wheel", caliper, solid(grip, (-0.065, -0.04, -r - 0.03), (0.036, r + 0.03, r * 0.5), 0.0048))
    if sign:
        u = 0.50
        turn = np.stack([[0, 0, -1.0], [0, 1.0, 0], [1.0, 0, 0]], 1) @ rotation([0, 0, 1], np.pi / 2 - u - np.pi / 2 + 0.0)
        for material, s in sign:
            car.add("wheel", material, s.moved((0.0295, (mid - 0.012) * np.sin(u), -(mid - 0.012) * np.cos(u)), turn))


def bolts(car, count, ring, at, r=0.0092, start=0.0, material="steel"):
    for k in range(count):
        a = start + 2 * np.pi * k / count
        car.add("wheel", material, lathe([(r, 0), (r, 0.010), (r * 0.82, 0.0125), (r * 0.5, 0.0125), (r * 0.45, 0.009), (1e-4, 0.009)], 6, 20).moved((0, 0, 0), LAY).moved((at, ring * np.cos(a), ring * np.sin(a))))


def centre_cap(car, r, at, sign, face="gloss", rim="chrome", scale=1.0):
    car.add("wheel", face, turned_to(turned([(r, at - 0.010), (r, at - 0.002), (r - 0.0015, at - 0.0004), (1e-4, at)], 44), (1, 0, 0)))
    car.add("wheel", rim, turned([(r + 0.0015, at - 0.010), (r + 0.0015, at - 0.0008), (r + 0.0004, at + 0.0004), (r - 0.0012, at - 0.0006)], 44))
    turn = np.stack([[0, 0, -1], [0, 1, 0], [1, 0, 0]], 1).astype(float)
    for material, s in sign:
        car.add("wheel", material, Sheet(s.p * [scale, scale, 0.5], s.n, s.t).moved((at, 0, 0), turn))


def valve(car, rim, front, a=0.35):
    at = lambda x, r: (x, r * np.cos(a), r * np.sin(a))
    car.add("wheel", "rubber", tube([at(front - 0.034, rim - 0.020), at(front - 0.016, rim - 0.027), at(front - 0.006, rim - 0.029)], 0.0032, 8))


# ------------------------------------------------------------ on the body


def plate_board(w, h, r=0.010):
    """A number plate: the printed face, and its frame."""
    o = rounded([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], r, 5)
    t = fill(o)
    face = outward(Sheet(np.column_stack([o, np.full(len(o), 0.0035)]), np.tile([0.0, 0, 1], (len(o), 1)), t, np.column_stack([o[:, 0] / w + 0.5, 0.5 + o[:, 1] / h])))
    grow = rounded([(-w / 2 - 0.005, -h / 2 - 0.007), (w / 2 + 0.005, -h / 2 - 0.007), (w / 2 + 0.005, h / 2 + 0.005), (-w / 2 - 0.005, h / 2 + 0.005)], r - 0.002, 5)
    return face, plate(grow, 0.003, 0.001)


def number_plate(car, at, n, w=0.52, h=0.112, frame="plastic"):
    face, rim = plate_board(w, h)
    turn = frame_of(n)
    car.add("plates", "plate", face.moved(at, turn))
    car.add("single", frame, rim.moved(at, turn))


def board(w, h, turn, at, r=0.0, lift=0.0, uv=((0, 0), (1, 1))):
    """A flat picture of `w` by `h` metres."""
    o = rounded([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], r, 5) if r else np.array([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)])
    (u0, v0), (u1, v1) = uv
    at_uv = np.column_stack([u0 + (o[:, 0] / w + 0.5) * (u1 - u0), v0 + (o[:, 1] / h + 0.5) * (v1 - v0)])
    return outward(Sheet(np.column_stack([o, np.full(len(o), lift)]), np.tile([0.0, 0, 1], (len(o), 1)), fill(o), at_uv)).moved(at, turn)


def split_solid(car, group, f, low, high, h, lines, names):
    put_zones(car, group, zones(f, low, high, h, lines, names))


def mirror(car, c, shape, foot, glass, low, high, h=0.0048, cap="paint", under="gloss", split_=None, signal=None, tilt=0.10):
    """A door mirror. `shape(q)` is its shell around its own middle `c`, hollow for the glass behind."""
    c = np.asarray(c, float)
    f = lambda p: shape(p - c)
    line = split_ or (lambda q: q[:, 1] + 0.012)
    back = lambda q: q[:, 2] + 0.030

    def label(m):
        q = m - c
        v = line(q)
        return np.where((v > 0.0014) & (back(q) > 0), cap, np.where(np.abs(v) <= 0.0014, "gap", under))

    put_zones(car, "body", zones(f, c + low, c + high, h, [lambda p: line(p - c) - 0.0014, lambda p: line(p - c) + 0.0014, lambda p: back(p - c)], label))
    lo, hi = foot[1], foot[2]
    car.add("body", under, solid(foot[0], lo, hi, h))
    if signal is not None:
        x, y0, drop = signal
        p = np.column_stack([c[0] + x, c[1] + y0 + drop * x, np.full(len(x), c[2] + 0.25)])
        from .panels import strike

        q = strike(f, p, [[0, 0, -1]], 0.4)
        car.add("body", "amber_clear", sweep(q, slab(0.0062, 0.003, 0.001), gradient(f, q), angle=60))
    o = np.asarray(glass, float)
    turn = rotation([0, 1, 0], tilt) @ np.stack([[-1, 0, 0], [0, 1, 0], [0, 0, -1]], 1).astype(float)
    s = plate(o * [-1, 1], 0.003, 0.001)
    car.add("body", "mirror", turned_to(s, (0, 0, 1)).moved(c + [0, 0, -0.030], turn))


def wiper(car, places, x0, x1, z_at, foot, sag=0.016, group="single", up=0.0):
    """One arm with its blade along the foot of the screen."""
    x = np.linspace(x0, x1, 30)
    z = z_at(x) + sag * np.sin((x - x1) / (x0 - x1) * np.pi)
    blade = places.top(x, z)
    n = places.facing(blade)
    car.add(group, "rubber", sweep(blade + n * 0.0045, np.array([(-0.0011, -0.006), (0.0011, -0.006), (0.0020, 0.003), (-0.0020, 0.003)]), n))
    car.add(group, "plastic", sweep(blade + n * 0.013, rounded([(-0.0085, -0.0045), (0.0085, -0.0045), (0.0025, 0.0055), (-0.0025, 0.0055)], 0.002, 3), n, angle=60, scale=np.interp(np.linspace(0, 1, 30), [0, 0.04, 0.96, 1], [0.6, 1, 1, 0.6])))
    hub = places.top(np.array([foot[0]]), np.array([foot[1]]))[0] + [0, 0.010 + up, 0]
    k = 13
    mid = blade[k] + n[k] * 0.022
    t = np.linspace(0, 1, 18)[:, None]
    bend = hub * 0.58 + mid * 0.42 + [0, 0.010, 0]
    arm = (1 - t) ** 2 * hub + 2 * t * (1 - t) * bend + t**2 * mid
    car.add(group, "plastic", sweep(arm, rounded([(-0.0085, -0.003), (0.0085, -0.003), (0.006, 0.004), (-0.006, 0.004)], 0.002, 3), angle=60, scale=np.linspace(1.15, 0.65, 18)))
    car.add(group, "plastic", lathe([(0.0165, -0.016), (0.0165, 0.004), (0.013, 0.010), (1e-4, 0.011)], 24).moved(hub))


def fin(car, places, z0, long=0.15, tall=0.050, half=0.018, material="paint"):
    """The aerial on the roof."""
    z = np.linspace(0, 1, 22)
    base = places.top(np.zeros(22), z0 - z * long)
    rows = []
    for k in np.linspace(0, 1, 11):
        w = half * np.sqrt(np.clip(z * (1 - z) * 4, 0, 1)) * (1 - k**1.6) ** 0.9 + 0.0
        top = tall * step(z, -0.12, 0.92) * np.clip((1 - z) * 9, 0, 1) ** 0.5
        rows.append(np.column_stack([w, base[:, 1] - 0.003 + top * k, base[:, 2] - 0.02 * k * z]))
    s = strip(np.array(rows), False, 70)
    car.add("body", material, turned_to(s, (1, 0.2, 0)))


def under_body(car, places, axles, arch, wheel, inner, outline, floor=0.18, group="body", room=0.018):
    """Arches and floor: dark and closed. `room` is how far the liner goes up behind the edge of the arch."""
    r = arch + room
    a = np.linspace(-0.95, np.pi + 0.95, 56)
    for axle in axles:
        zz, yy = axle + (arch + 0.001) * np.cos(a), np.maximum(wheel + (arch + 0.001) * np.sin(a), floor + 0.01)
        outer = places.side(zz, yy)[:, 0] - 0.010
        ring = lambda x, q: np.column_stack([np.broadcast_to(x, a.shape), np.maximum(wheel + q * np.sin(a), floor - 0.012), axle + q * np.cos(a)])
        rows = [ring(outer, arch + 0.0005), ring(outer - 0.012, r)]
        for x in np.linspace(0.74, inner + 0.015, 4):
            rows.append(ring(x, r + room * 0.2))
        rows += [ring(inner + 0.004, r * 0.9), ring(inner, r * 0.45), ring(inner, 0.001)]
        s = strip(np.array(rows), False, 45)
        car.add(group, "liner", turned_to(s, np.array([0.7, wheel, axle]) - s.p))
    t = fill(outline)
    s = smooth(np.array([(x, floor, z) for x, z in outline]), t)
    car.add(group, "under", turned_to(s, (0, -1, 0)))


def exhaust(car, at, rx, ry, long=0.30, square=2.0, group="body", bright="steel", wall_=0.0025):
    """A tail pipe with a rolled end, open at the back."""
    a = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    c, s = np.cos(a), np.sin(a)
    k = (np.abs(c) ** square + np.abs(s) ** square) ** (-1 / square)
    at = np.asarray(at, float)
    ring = lambda g, z: at + np.column_stack([c * k * (rx - g), s * k * (ry - g), np.full(48, z)])
    shell = strip(np.array([ring(0, long), ring(0, 0.004), ring(0.0008, 0.0008), ring(wall_ / 2, 0), ring(wall_ - 0.0004, 0.001), ring(wall_, 0.006), ring(wall_, 0.05)]), True, 50)
    q = turned_to(Sheet(shell.p[: 48 * 2], shell.n[: 48 * 2], shell.t[:1]), ((shell.p - at) * [1, 1, 0])[: 48 * 2])
    flip = not np.allclose(q.n, shell.n[: 48 * 2])
    car.add(group, bright, shell.turned() if flip else shell)
    dark = strip(np.array([ring(wall_, 0.04), ring(wall_ + 0.002, long * 0.9)]), True)
    car.add(group, "soot", turned_to(dark, at * [1, 1, 0] - dark.p * [1, 1, 0]))
    end = strip(np.array([ring(wall_ + 0.002, long * 0.85), ring(rx * 0.999, long * 0.85)]), True)
    car.add(group, "soot", turned_to(end, (0, 0, -1)))


def lay_on(s: Sheet, places, x, y, side="back", lift=0.0):
    """Bend a flat sign onto the nose or the tail. It reads from the left for somebody who stands before it."""
    q = s.p
    e = -1 if side == "back" else 1
    base = (places.back if side == "back" else places.front)(x + e * q[:, 0], y + q[:, 1])
    m = places.facing(base)
    return Sheet(base + m * (q[:, 2:] + lift), s.n * [e, 1, e], s.t)


def sweep_line(points, per=10):
    return spline_outline(np.asarray(points, float), per, False)


def stroke(path, width):
    """The outline of a line of even width with mitred corners."""
    p = np.asarray(path, float)
    closed = np.allclose(p[0], p[-1])
    if closed:
        p = p[:-1]
    d0, d1 = p - np.roll(p, 1, 0), np.roll(p, -1, 0) - p
    if not closed:
        d0[0], d1[-1] = d1[0], d0[-1]
    unit = lambda d: d / np.linalg.norm(d, axis=1, keepdims=True)
    a, b = unit(d0), unit(d1)
    m = unit(np.stack([-(a + b)[:, 1], (a + b)[:, 0]], 1))
    k = 1 / np.clip((m * np.stack([-a[:, 1], a[:, 0]], 1)).sum(1), 0.45, 1)
    return p + m * (width / 2 * k)[:, None], p - m * (width / 2 * k)[:, None], closed


# Each letter is a set of strokes on a field 1 high: its width, then its lines
_round = lambda cx, cy, rx, ry, a, b, n=9: [(cx + rx * np.cos(t), cy + ry * np.sin(t)) for t in np.radians(np.linspace(a, b, n))]
LETTERS = {
    "A": (0.84, [[(0, 0), (0.42, 1), (0.84, 0)], [(0.15, 0.32), (0.69, 0.32)]]),
    "C": (0.80, [_round(0.44, 0.5, 0.44, 0.5, 48, 312, 17)]),
    "D": (0.80, [[(0, 0), (0, 1), (0.34, 1), *_round(0.34, 0.5, 0.46, 0.5, 80, -80, 11), (0.34, 0), (0, 0)]]),
    "E": (0.62, [[(0.62, 1), (0, 1), (0, 0), (0.62, 0)], [(0, 0.5), (0.54, 0.5)]]),
    "G": (0.86, [[*_round(0.44, 0.5, 0.44, 0.5, 48, 340, 17), (0.86, 0.46), (0.50, 0.46)]]),
    "H": (0.74, [[(0, 0), (0, 1)], [(0.74, 0), (0.74, 1)], [(0, 0.5), (0.74, 0.5)]]),
    "L": (0.58, [[(0, 1), (0, 0), (0.58, 0)]]),
    "N": (0.76, [[(0, 0), (0, 1), (0.76, 0), (0.76, 1)]]),
    "O": (0.90, [[*_round(0.45, 0.5, 0.45, 0.5, 90, 450, 25)]]),
    "R": (0.70, [[(0, 0), (0, 1), (0.42, 1), *_round(0.42, 0.74, 0.27, 0.26, 80, -80, 8), (0.42, 0.48), (0, 0.48)], [(0.36, 0.48), (0.70, 0)]]),
    "T": (0.74, [[(0, 1), (0.74, 1)], [(0.37, 1), (0.37, 0)]]),
    "U": (0.74, [[(0, 1), (0, 0.36), *_round(0.37, 0.36, 0.37, 0.36, 190, 350, 11), (0.74, 0.36), (0.74, 1)]]),
    "V": (0.82, [[(0, 1), (0.41, 0), (0.82, 1)]]),
}


def letters(text, height, gap, weight=0.15, thick=0.0026, slant=0.0):
    """Raised letters, from the left along x, one plate for each stroke."""
    parts, x = [], 0.0
    for c in text:
        wide, lines = LETTERS[c]
        for path in lines:
            pts = np.array(path, float)
            pts[:, 0] += slant * pts[:, 1]
            left, right, closed = stroke(pts * height + [x, 0], weight * height)
            n = len(left)
            for i in range(n if closed else n - 1):
                j = (i + 1) % n
                parts.append(plate(np.array([right[i], right[j], left[j], left[i]]), thick, thick * 0.2, 1))
        x += wide * height + gap
    return join(parts), x - gap


def ribbon(path, width, z=0.0):
    """A thin flat line for a sign on a key."""
    left, right, closed = stroke(path, width)
    n = len(left)
    p = np.vstack([np.column_stack([left, np.full(n, z)]), np.column_stack([right, np.full(n, z)])])
    i = np.arange(n if closed else n - 1)
    j = (i + 1) % n
    t = np.concatenate([np.stack([n + i, n + j, j], 1), np.stack([n + i, j, i], 1)])
    return outward(Sheet(p, np.tile([0.0, 0, 1], (2 * n, 1)), t))

