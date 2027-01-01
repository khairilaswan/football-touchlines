"""Everything of the Dart that can be seen from outside."""

from __future__ import annotations

import numpy as np

import body
import shell
from badge import letters, pill
from carkit.field import box, capsule, curve, ellipsoid, gradient, rounded, settle, smax, smin, spaced, strike
from carkit.mesh import Car, Sheet, block, cut, fill, join, lathe, outlines, outward, pick, plate, rolled, rotation, smooth, solid, strip, sweep, tube

skin = body.skin
facing = lambda p: gradient(skin, p)
# Paint is a mirror. This is how far, in radians, a panel may face from where the skin faces there.
SHINE = 0.0003
PAINT = ("", "bonnet", "door_f", "door_b", "bumper_f", "bumper_b", "gate", "sill")


def on_front(x, y):
    return strike(skin, np.column_stack([x, y, np.full(len(x), 3.0)]), [[0, 0, -1]])


def on_back(x, y):
    return strike(skin, np.column_stack([x, y, np.full(len(x), -3.0)]), [[0, 0, 1]])


def on_side(z, y):
    return strike(skin, np.column_stack([np.full(len(z), 1.6), y, z]), [[-1, 0, 0]])


def on_top(x, z):
    return strike(skin, np.column_stack([x, np.full(len(x), 2.0), z]), [[0, -1, 0]])


def rings(sheet, step=0.014):
    """The edges of a sheet as even lines on the skin."""
    return [settle(skin, spaced(q, step, True), 2) for q in outlines(sheet)]


def halves(ring):
    """A ring that touches the middle of the car becomes a line from the middle to the middle."""
    on = ring[:, 0] < 0.004
    if not on.any():
        return ring, True
    first = np.flatnonzero(on & ~np.roll(on, -1))[0]
    line = np.roll(ring, -first, 0)
    line = line[: np.flatnonzero(line[1:, 0] < 0.004)[0] + 2]
    line[[0, -1], 0] = 0
    return line, False


def seal(car, sheet, material, width, height, lift=0.0, group="body", step=0.014):
    """A rubber lip around an opening."""
    a = np.linspace(0, 2 * np.pi, 9)[:-1] + 0.3
    section = np.stack([np.cos(a) * width / 2, np.sin(a) * height / 2], 1)
    for ring in rings(sheet, step):
        line, closed = halves(ring)
        n = facing(line)
        car.add(group, material, sweep(line + n * lift, section, n, closed, 70, capped=False))


def panels(car: Car, h):
    found = shell.panels(h)
    for name, sheet in found.items():
        if name in PAINT:
            car.add("body", "paint", rolled(shell.light(sheet, turn=SHINE), shell.ROLL, 0.012, keep=shell.not_middle))
    flat = shell.light(found["all"], 1e-3, 0.12, 0.8)
    middle = flat.p[flat.t].mean(1)
    hidden = np.stack([f(middle) < 0.012 for f in (shell.windows, shell.windscreen, shell.backlight, shell.mouth, shell.vent, shell.headlamp, shell.taillamp)]).any(0)
    car.add("body", "gap", shell.offset(pick(flat.p, flat.n, flat.t, ~hidden), -0.0145))

    # ------------------------------------------------ glass
    for name, edge, f in (("windscreen", 0.045, shell.windscreen), ("backlight", 0.040, shell.backlight)):
        s = found[name]
        # The black edge is wider at the foot of the screen, and hides the mirror's foot at the top
        def band(q, f=f, edge=edge, name=name):
            more = 0.035 * np.clip((1.02 - q[:, 1]) / 0.03, 0, 1) if name == "windscreen" else 0
            tab = smax(np.abs(q[:, 0]) - 0.085, 1.338 - q[:, 1], 0.03) if name == "windscreen" else 1
            return np.minimum(-f(q) - edge - more, tab)

        p, t, v = cut(s.p, s.t, band, skin)
        n = facing(p)
        for label, mask in (("frit", v < 0), ("glass", v > 0)):
            car.add("body", label, shell.offset(shell.light(pick(p, n, t, mask), 1e-4), -0.003))
        seal(car, s, "rubber", 0.009, 0.007, -0.0025)
    for name in ("glass_f", "glass_b", "glass_c"):
        s = shell.light(found[name], 1e-4)
        car.add("body", "glass", shell.offset(s, -0.0065))
        seal(car, found[name], "rubber", 0.010, 0.008, -0.0035)
    for name in ("pillar_b", "bar"):
        car.add("body", "gloss", rolled(shell.offset(shell.light(found[name]), -0.0015), 0.001, 0.004))
    # A bright strip along the foot of the side windows, up to the point at the back
    low = np.linspace(0.905, -1.20, 60)
    line = on_side(low, shell.belt(low) - 0.0075)
    up = np.linspace(0, 1, 16)[1:]
    rise = on_side(-1.20 - 0.425 * up, shell.belt(-1.20) - 0.0075 + (1.222 - shell.belt(-1.20)) * up**1.02)
    line = settle(skin, spaced(np.vstack([line, rise]), 0.03), 3)
    car.add("body", "satin", sweep(line, rounded([(-0.0048, -0.002), (0.0048, -0.002), (0.0035, 0.0028), (-0.0035, 0.0028)], 0.001, 3), facing(line), angle=50))

    # ------------------------------------------------ black plastic
    for name in ("front_black", "back_black", "ditch", "cowl"):
        s = shell.light(found[name], 3e-4)
        car.add("body", "plastic", rolled(shell.offset(s, -0.0008 if name != "ditch" else -0.005), 0.0015, 0.01, keep=shell.not_middle))
    return found


# ------------------------------------------------------------ the face


def recess(sheet, depth, way, inset=0.0, steps=4, curl=0.004):
    """Walls that go in from the edge of an opening."""
    out = []
    way = np.asarray(way, float) / np.linalg.norm(way)
    for ring in rings(sheet, 0.012):
        line, closed = halves(ring)
        n = facing(line)
        along = np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0)
        into = np.cross(n, along)
        into /= np.maximum(np.linalg.norm(into, axis=1, keepdims=True), 1e-9)
        rows = [line]
        for a in np.linspace(0, np.pi / 2, 4)[1:]:
            rows.append(line + into * curl * np.sin(a) - n * curl * (1 - np.cos(a)))
        for s in np.linspace(0, 1, steps + 1)[1:]:
            rows.append(rows[3] + way * depth * s + into * inset * s)
        s = strip(np.array(rows), closed, 50)
        # It faces the opening
        centre = line.mean(0)
        if np.einsum("ij,ij->i", s.n, centre - s.p).mean() < 0:
            s = s.turned()
        out.append(s)
    return join(out)


def mouth(car, found):
    s = found["mouth"]
    car.add("body", "gloss", recess(s, 0.050, (0, 0, -1), 0.004))
    back = shell.light(s, 1e-3, 0.1, 0.8)
    car.add("body", "gap", Sheet(back.p - [0, 0, 0.052], back.n, back.t))
    # A satin line along the lower lip of the opening
    edge = shell.MOUTH
    # Darts: long diamonds in rows, each tilted a little so that they catch the light in turn
    for row in range(10):
        y = 0.2765 + row * 0.0245
        for k in range(-9, 10):
            x = (k + (row % 2) / 2) * 0.073
            if x < -1e-6:
                continue
            centre = np.array([[x, y]])
            if shell.inside_polygon(centre, edge)[0] > -0.006:
                continue
            at = on_front(np.array([x]), np.array([y]))[0] - [0, 0, 0.019]
            w, hgt, d = 0.0325, 0.0088, 0.008
            slope = (on_front(np.array([x + 0.03]), np.array([y]))[0][2] - on_front(np.array([max(x - 0.03, 0)]), np.array([y]))[0][2]) / (0.06 if x > 0.03 else x + 0.03)
            ring = np.array([[-w, 0, 0], [0, -hgt, 0], [w, 0, 0], [0, hgt, 0]])
            tip = np.array([[w * 0.28, 0, d]])
            p = np.vstack([ring, tip, ring * [0.96, 0.9, 1] - [0, 0, 0.007]])
            p[:, 2] += p[:, 0] * slope
            t = np.array([[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]] + [q for i in range(4) for q in ([i, 5 + i, 5 + (i + 1) % 4], [i, 5 + (i + 1) % 4, (i + 1) % 4])])
            piece = smooth(p + at, t, 20)
            if x < 1e-6:
                car.add("single", "grille", piece)
            else:
                car.add("body", "grille", piece)
    # Bars that carry them
    for row in range(10):
        y = 0.2765 + row * 0.0245
        x = np.linspace(0, 0.56, 24)
        x = x[shell.inside_polygon(np.column_stack([x, np.full(24, y)]), edge) < 0.004]
        line = on_front(x, np.full(len(x), y)) - [0, 0, 0.030]
        car.add("body", "plastic", sweep(line, np.array([(-0.002, -0.006), (0.002, -0.006), (0.002, 0.006), (-0.002, 0.006)])[:, ::-1], capped=False))
    for side in ("vent",):
        v = found[side]
        car.add("body", "gloss", recess(v, 0.055, (-0.35, 0, -1), 0.002))
        b = shell.light(v, 1e-3, 0.1, 0.7)
        car.add("body", "gap", Sheet(b.p - [0.019, 0, 0.055], b.n, b.t))


def lamp_point(s, y, back=False):
    """A point on the skin by the way round the corner."""
    x = np.linspace(0.05, 0.868, 500)
    z = (np.maximum(x + 2.0 - s, 0) * -1) if back else (2.1 + x - s)
    line = np.column_stack([x, np.full(500, y), z])
    v = skin(line)
    i = np.flatnonzero((v[:-1] < 0) != (v[1:] < 0)) if not back else np.flatnonzero((v[:-1] < 0) != (v[1:] < 0))
    k = i[-1]
    f = v[k] / (v[k] - v[k + 1])
    return line[k] + (line[k + 1] - line[k]) * f


def lamp_line(points, back=False):
    return np.array([lamp_point(s, y, back) for s, y in points])


def dish(sheet, depth, way, shrink=0.94):
    """The floor of a lamp: the skin again, further in."""
    s = shell.light(sheet, 6e-4, 0.05, 0.8)
    c = s.p.mean(0)
    p = c + (s.p - c) * shrink + np.asarray(way) * depth
    return Sheet(p, s.n, s.t)


def projector(car, at, way, r):
    """A lens like a glass eye in a dark tube with a bright ring."""
    way = np.asarray(way, float) / np.linalg.norm(way)
    side = np.cross([0, 1, 0], way)
    side /= np.linalg.norm(side)
    turn = np.stack([side, way, np.cross(side, way)], 1)
    put = lambda s: s.moved(at, turn)
    car.add("body", "lamp_dark", put(lathe([(r * 1.42, -0.06), (r * 1.42, 0.004), (r * 1.34, 0.010), (r * 1.22, 0.006), (r * 1.14, -0.010), (r * 1.10, -0.03)], 32)))
    car.add("body", "chrome", put(lathe([(r * 1.12, -0.014), (r * 1.10, 0.0015), (r * 1.05, 0.003), (r * 1.0, -0.002), (r * 0.98, -0.012)], 32)))
    a = np.linspace(0, np.pi / 2, 9)
    car.add("body", "lens", put(lathe([(np.cos(t) * r, -0.008 + 0.021 * np.sin(t)) for t in a[:-1]] + [(1e-4, 0.013)], 28, 60)))
    car.add("body", "reflector", put(lathe([(r, -0.022), (r * 0.55, -0.034), (1e-4, -0.036)], 28, 60)))


def headlamp(car, found):
    s = found["headlamp"]
    inward = np.array([-0.30, 0.0, -0.95])
    car.add("body", "lamp_clear", rolled(shell.offset(shell.light(s, 8e-5, 0.03, 0.97), -0.0012), 0.002, 0.006))
    line = settle(skin, spaced(outlines(s, 0)[0], 0.012, True), 2)
    n = facing(line)
    c = line.mean(0)
    deep = lambda d, k: c + (line - c) * k + inward * d
    rows = np.array([line - n * 0.007, deep(0.010, 0.985), deep(0.030, 0.965), deep(0.050, 0.90), deep(0.058, 0.82)])
    wall = strip(rows, True, 45)
    if np.einsum("ij,ij->i", wall.n, c - wall.p).mean() < 0:
        wall = wall.turned()
    car.add("body", "lamp_dark", wall)
    car.add("body", "lamp_dark", dish(s, 0.058, inward, 0.84))
    for q, y, r in ((0.625, 0.647, 0.026), (0.795, 0.663, 0.029)):
        at = lamp_point(q, y) + inward * 0.030
        projector(car, at, (0.10, 0, 1), r)
    # The day light: a bright bar below the lenses that turns up at the outer end
    path = [(0.505, 0.6175), (0.60, 0.6155), (0.70, 0.620), (0.80, 0.630), (0.89, 0.646), (0.965, 0.672), (1.00, 0.696), (0.985, 0.712), (0.93, 0.711)]
    line = spaced(lamp_line(path), 0.012)
    line = line + inward * 0.014
    n = np.tile([0.25, 0, 0.97], (len(line), 1))
    car.add("body", "drl", sweep(line, rounded([(-0.0035, -0.004), (0.0035, -0.004), (0.0035, 0.004), (-0.0035, 0.004)], 0.0015, 3), n, angle=60))
    car.add("body", "chrome", sweep(line + inward * 0.006, rounded([(-0.0075, -0.005), (0.0075, -0.005), (0.006, 0.001), (-0.006, 0.001)], 0.001, 2), n, angle=40))
    # Steps in the outer end, and the amber indicator behind them
    for i, q in enumerate(np.linspace(1.03, 1.11, 4)):
        a = lamp_line([(q, 0.715 + 0.10 * (q - 1.03)), (q + 0.018, 0.738 + 0.08 * (q - 1.03))]) + inward * 0.02
        car.add("body", "amber", sweep(a, rounded([(-0.006, -0.003), (0.006, -0.003), (0.006, 0.003), (-0.006, 0.003)], 0.001, 2), [0.5, 0, 0.86]))


def taillamp(car, found):
    inward = np.array([-0.25, 0.0, 0.97])
    both = join([found["taillamp"], found["taillamp_g"]])
    for name in ("taillamp", "taillamp_g"):
        s = found[name]
        car.add("body", "lamp_red", rolled(shell.offset(shell.light(s, 8e-5, 0.03, 0.97), 0.0008), 0.002, 0.008))
        line = settle(skin, spaced(outlines(s, 0)[0], 0.012, True), 2)
        n = facing(line)
        c = line.mean(0)
        rows = np.array([line - n * 0.008, c + (line - c) * 0.97 + inward * 0.03, c + (line - c) * 0.92 + inward * 0.042])
        wall = strip(rows, True, 45)
        if np.einsum("ij,ij->i", wall.n, c - wall.p).mean() < 0:
            wall = wall.turned()
        car.add("body", "lamp_back", wall)
        car.add("body", "lamp_back", dish(s, 0.042, inward, 0.93))
    del both
    # Three bars of light, each a step further in, run round the corner
    for k, (y, s0, s1) in enumerate(((0.868, 0.435, 1.07), (0.836, 0.432, 1.00), (0.804, 0.440, 0.90))):
        for a, b in ((s0, 0.640), (0.674, s1)):
            q = np.linspace(a, b, 14)
            lift = np.maximum(q - 0.66, 0) * 0.105
            line = np.array([lamp_point(u, y + v, True) for u, v in zip(q, lift)])
            n = facing(line)
            line = line - n * (0.014 + 0.005 * k)
            section = rounded([(-0.0085, -0.006), (0.0085, -0.006), (0.0065, 0.004), (-0.0065, 0.004)], 0.002, 3)
            car.add("body", "lamp_lit" if k != 1 or a > 0.65 else "lamp_white", sweep(line, section, n, angle=50))


# ------------------------------------------------------------ on the doors


def handles(car):
    for at in body.HANDLES:
        z = np.linspace(at + 0.118, at - 0.098, 40)
        y = body.crease(z)
        # The skin without the hollow: follow it from the ends
        ends = on_side(np.array([at + 0.125, at - 0.110]), body.crease(np.array([at + 0.125, at - 0.110])))
        k = (z - z[0]) / (z[-1] - z[0])
        base = ends[0][None] + (ends[1] - ends[0])[None] * k[:, None]
        base[:, 1] = y
        bow = 0.022 * np.clip(np.minimum(k, 1 - k) / 0.16, 0, 1) ** 0.5
        line = base + np.column_stack([bow - 0.004, np.zeros(40), np.zeros(40)])
        size = 0.72 + 0.28 * np.clip(np.minimum(k, 1 - k) / 0.12, 0, 1)
        section = rounded([(-0.0145, -0.0065), (0.0145, -0.0065), (0.0115, 0.0065), (-0.0115, 0.0065)], [0.005, 0.005, 0.006, 0.006], 5)
        car.add("body", "paint", sweep(line, section, [1, 0, 0], angle=60, scale=size))
        # The small cap behind it
        cap = on_side(np.array([at - 0.125]), body.crease(np.array([at - 0.125])))[0]
        del cap
    spot = on_side(np.array([body.HANDLES[0] - 0.118]), body.crease(np.array([body.HANDLES[0] - 0.118])))[0]
    turn = np.stack([[0, 0, 1], [1, 0, 0], [0, 1, 0]], 1).astype(float)
    car.add("driver", "satin", lathe([(0.0068, -0.002), (0.0068, 0.0006), (0.0058, 0.0012), (1e-4, 0.0012)], 20).moved(spot, turn))


def mirrors(car, h=0.0055):
    c = np.array([0.958, 1.012, 0.688])

    def shellf(p):
        q = p - c
        # Blunt in front, flat behind, lower outside than inside
        lean = q[:, 1] + 0.10 * (q[:, 0])
        r = ((np.abs(q[:, 0] + 0.1 * q[:, 2]) / 0.112) ** 3.2 + (np.abs(lean) / 0.069) ** 2.8 + (np.abs(q[:, 2]) / 0.098) ** 2.2) ** (1 / 2.8)
        d = (r - 1) * 0.07
        return smax(d, -q[:, 2] - 0.040, 0.014)

    def whole(p):
        q = p - c
        hollow = box(p, c + [0, 0, -0.047], (0.098, 0.056, 0.020), 0.03)
        return smax(shellf(p), -hollow, 0.006)

    def foot(p):
        a = capsule(p, (0.80, 0.938, 0.735), (0.885, 0.966, 0.712), 0.021)
        b = capsule(p, (0.885, 0.966, 0.712), (0.94, 0.985, 0.695), 0.024)
        return smin(smin(a, b, 0.02), box(p, (0.800, 0.936, 0.735), (0.022, 0.013, 0.052), 0.012), 0.022)

    low, high = c - [0.14, 0.09, 0.10], c + [0.14, 0.09, 0.12]
    s = solid(whole, low, high, h, None)
    line = lambda q: q[:, 1] - c[1] + 0.012 + 0.05 * (q[:, 0] - c[0]) - 0.10 * (q[:, 2] - c[2])
    p, t, v = cut(s.p, s.t, line, whole)
    p, t, _ = cut(p, t, lambda q: np.abs(line(q)) - 0.0016, whole)
    p, t, back = cut(p, t, lambda q: q[:, 2] - c[2] + 0.030, whole)
    mid = p[t].mean(1)
    v, back = line(mid), mid[:, 2] - c[2] + 0.030
    n = gradient(whole, p)
    top = (v > 0.0016) & (back > 0)
    from carkit.kernel import thin

    light = lambda q: Sheet(*thin(q.p, q.n, q.t, 1e-4, 0.04, 0.93))
    car.add("body", "paint", rolled(light(pick(p, n, t, top)), 0.001, 0.005))
    strip_ = (v < 0.0016) & (v > -0.0016)
    car.add("body", "gloss", light(pick(p, n, t, ((v < -0.0016) & (back > 0)) | ((back <= 0) & ~strip_) | strip_)))
    f = solid(foot, (0.76, 0.90, 0.66), (0.98, 1.02, 0.80), h, 1.5e-4)
    car.add("body", "gloss", f)
    # The indicator in the cap
    x = np.linspace(-0.02, 0.098, 20)
    line_p = strike(shellf, np.column_stack([c[0] + x, c[1] - 0.014 - 0.05 * x, np.full(20, c[2] + 0.2)]), [[0, 0, -1]])
    car.add("body", "amber_clear", sweep(line_p, rounded([(-0.0042, -0.002), (0.0042, -0.002), (0.0036, 0.0016), (-0.0036, 0.0016)], 0.001, 3), gradient(shellf, line_p), angle=60))
    # The glass itself
    o = rounded([(-0.094, -0.048), (0.088, -0.050), (0.092, 0.040), (-0.092, 0.050)], [0.022, 0.03, 0.03, 0.022], 7)
    turn = np.stack([[1, 0, 0], [0, 1, 0], [0, 0, -1]], 1).astype(float)
    tilt = rotation([0, 1, 0], 0.10)
    g = plate(o[:, ::1] * [1, 1], 0.003, 0.001, place=lambda q: q)
    car.add("body", "mirror", outward_from(g.moved(c + [0, 0, -0.030], tilt @ turn), (0, 0, -1)))


def outward_from(s, way):
    """Make sure that most of a piece faces `way`."""
    a = s.p[s.t]
    area = np.cross(a[:, 1] - a[:, 0], a[:, 2] - a[:, 0])
    good = np.einsum("ij,ij->i", area, s.n[s.t].sum(1)) > 0
    return s if good.mean() > 0.5 else Sheet(s.p, s.n, s.t[:, ::-1], s.uv)


# ------------------------------------------------------------ the roof and the back


def spoiler(car):
    """Carries on the line of the roof over the rear window."""
    wide = 0.548
    u = np.linspace(0, 1, 26)
    front = on_top(u * wide, -1.515 - 0.10 * (u * wide) ** 2)
    x = u * wide
    # Past the skin the roof line goes on
    z = lambda v: -1.515 - 0.10 * x**2 - v * (0.285 - 0.10 * x**2 * 2.2)
    roof = lambda zz: body.roof(zz) - 0.055 * x**2 - 0.20 * x**6
    rows = []
    for v in np.linspace(0, 1, 12):
        zz = z(v)
        y = roof(zz) + 0.0035 * np.minimum(v / 0.12, 1) - 0.0005 - 0.012 * v**3
        edge = np.clip((x - 0.485) / 0.063, 0, 1)
        y = np.where(v < 0.02, np.minimum(y, front[:, 1]), y) - 0.012 * edge**2
        rows.append(np.column_stack([x, y, zz]))
    top = np.array(rows)
    lip = []
    for a in np.linspace(0, np.pi, 6)[1:]:
        lip.append(top[-1] + np.array([0, -0.007 * (1 - np.cos(a)), -0.006 * np.sin(a)]))
    under = [lip[-1] + np.array([0, -s * 0.004, s * 0.13]) for s in np.linspace(0, 1, 5)[1:]]
    sheet = strip(np.array(rows + lip + under), False, 40)
    # Its end
    ring = np.array([r[-1] for r in rows] + [r[-1] for r in lip] + [r[-1] for r in under])
    flat = fill(ring[:, [2, 1]])
    end = smooth(ring, flat, 30)
    if end.n[:, 0].mean() < 0:
        end = end.turned()
    if sheet.n[: len(x) * 4, 1].mean() < 0:
        sheet = sheet.turned()
    car.add("body", "paint", sheet, end)
    # The third brake light, a slim bar in its edge
    xs = np.linspace(0, 0.145, 10)
    zz = -1.515 - 0.10 * xs**2 - (0.285 - 0.22 * xs**2) - 0.0035
    y = body.roof(zz) - 0.055 * xs**2 - 0.0195
    car.add("body", "lamp_red", sweep(np.column_stack([xs, y, zz]), rounded([(-0.0042, -0.003), (0.0042, -0.003), (0.0036, 0.0025), (-0.0036, 0.0025)], 0.001, 3), [0, 0, -1], angle=60))


def fin(car):
    """The aerial."""
    z = np.linspace(0, 1, 16)
    rows = []
    base = on_top(np.zeros(16), -1.20 - z * 0.15)
    for k in np.linspace(0, 1, 9):
        half = 0.019 * np.sqrt(np.clip(z * (1 - z) * 4, 0, 1)) * (1 - k) ** 0.6
        top = 0.052 * np.clip(z, 0, 1) ** 0.8 * np.clip((1 - z) * 7, 0, 1) ** 0.5
        rows.append(np.column_stack([half, base[:, 1] - 0.003 + top * k, base[:, 2]]))
    s = strip(np.array(rows), False, 60)
    if s.n[:, 0].mean() < 0:
        s = s.turned()
    car.add("body", "gloss", s)


def wipers(car):
    black = "plastic"
    # Two arms lie along the foot of the screen
    for x0, x1, xa in ((0.60, 0.02, 0.50), (-0.06, -0.60, -0.12)):
        x = np.linspace(x0, x1, 26)
        z = 0.915 - 0.20 * x**2 + 0.018 * np.sin((x - x1) / (x0 - x1) * np.pi)
        blade = on_top(x, z)
        n = facing(blade)
        car.add("single", "rubber", sweep(blade + n * 0.005, np.array([(-0.0012, -0.007), (0.0012, -0.007), (0.0022, 0.003), (-0.0022, 0.003)]), n))
        car.add("single", black, sweep(blade + n * 0.014, rounded([(-0.0075, -0.005), (0.0075, -0.005), (0.003, 0.005), (-0.003, 0.005)], 0.002, 3), n, angle=60))
        foot = on_top(np.array([xa]), np.array([0.998 - 0.20 * xa**2]))[0] + [0, 0.016, 0]
        mid = blade[13] + n[13] * 0.024
        bend = (foot * 0.62 + mid * 0.38) + [0, 0.012, 0]
        t = np.linspace(0, 1, 14)[:, None]
        arm = (1 - t) ** 2 * foot + 2 * t * (1 - t) * bend + t**2 * mid
        car.add("single", black, sweep(arm, rounded([(-0.008, -0.003), (0.008, -0.003), (0.006, 0.004), (-0.006, 0.004)], 0.002, 3), angle=60, scale=np.linspace(1.15, 0.7, 14)))
        car.add("single", black, lathe([(0.016, -0.014), (0.016, 0.006), (0.012, 0.011), (1e-4, 0.012)], 18).moved(foot))
    # One at the back
    hub = on_back(np.array([0.0]), np.array([0.985]))[0]
    n = facing(hub[None])[0]
    side = np.array([1.0, 0, 0])
    turn = np.stack([side, n, np.cross(side, n)], 1)
    car.add("single", black, lathe([(0.021, -0.004), (0.021, 0.014), (0.015, 0.022), (1e-4, 0.023)], 20).moved(hub, turn))
    x = np.linspace(0.05, 0.40, 18)
    blade = on_back(x, np.full(18, 1.072))
    nb = facing(blade)
    car.add("single", "rubber", sweep(blade + nb * 0.004, np.array([(-0.0012, -0.007), (0.0012, -0.007), (0.0022, 0.003), (-0.0022, 0.003)]), nb))
    car.add("single", black, sweep(blade + nb * 0.012, rounded([(-0.008, -0.005), (0.008, -0.005), (0.004, 0.005), (-0.004, 0.005)], 0.002, 3), nb, angle=60))
    a, c = hub + n * 0.018, blade[9] + nb[9] * 0.020
    t = np.linspace(0, 1, 12)[:, None]
    b = np.array([0.03, 1.068, a[2] - 0.006])
    arm = (1 - t) ** 2 * a + 2 * t * (1 - t) * b + t**2 * c
    car.add("single", black, sweep(arm, rounded([(-0.010, -0.004), (0.010, -0.004), (0.007, 0.004), (-0.007, 0.004)], 0.002, 3), [0, 0, -1], angle=60, scale=np.linspace(1.1, 0.7, 12)))


def back(car, found):
    # The hollow for the plate, with a light above it
    s = found["plate"]
    car.add("body", "plastic", recess(s, 0.022, (0, 0, 1), 0.002))
    b = shell.light(s, 1e-3, 0.1, 0.7)
    car.add("body", "plastic", Sheet(b.p + [0, 0, 0.022], b.n, b.t))
    at = on_back(np.array([0.0]), np.array([0.497]))[0]
    board = plate_board(0.52, 0.112)
    spin = np.stack([[-1, 0, 0], [0, 1, 0], [0, 0, -1]], 1).astype(float)
    car.add("plates", "plate", board[0].moved(at + [0, 0, 0.010], spin))
    car.add("single", "plastic", board[1].moved(at + [0, 0, 0.010], spin))
    for x in (0.10,):
        car.add("body", "lamp_clear", block((x, 0.563, at[2] + 0.010), (0.04, 0.005, 0.012), 0.002))
    # Red reflectors low in the bumper
    line = lamp_line([(q, 0.372) for q in np.linspace(0.655, 0.80, 10)], True)
    n = facing(line)
    car.add("body", "lamp_red", sweep(line + n * 0.0005, rounded([(-0.009, -0.003), (0.009, -0.003), (0.008, 0.002), (-0.008, 0.002)], 0.001, 3), n, angle=50))
    # Fins under the bumper, and the exhaust on the left
    for x in (0.0, 0.16, 0.32):
        y = np.linspace(0.20, 0.318, 8)
        fl = on_back(np.full(8, x), y)
        sec = rounded([(-0.004, -0.004), (0.004, -0.004), (0.002, 0.012), (-0.002, 0.012)], 0.001, 2)
        car.add("body" if x else "single", "plastic", sweep(fl, sec, facing(fl), angle=50))
    a = np.linspace(0, 2 * np.pi, 28, endpoint=False)
    for r0, r1, z0, z1, m in ((0.030, 0.030, -1.70, -2.018, "steel"), (0.0275, 0.0275, -2.018, -1.85, "soot")):
        rows = [np.column_stack([0.43 + np.cos(a) * r * 1.25, 0.212 + np.sin(a) * r, np.full(28, z)]) for r, z in ((r0, z0), (r1, z1))]
        q = strip(np.array(rows), True)
        out = ((q.p - [0.43, 0.212, 0]) * q.n)[:, :2].sum() > 0
        car.add("single", m, q if out == (m == "steel") else q.turned())
    rim = np.array([np.column_stack([0.43 + np.cos(a) * r * 1.25, 0.212 + np.sin(a) * r, np.full(28, z)]) for r, z in ((0.030, -2.018), (0.0288, -2.0205), (0.0275, -2.018))])
    q = strip(rim, True)
    car.add("single", "steel", q if q.n[:, 2].mean() < 0 else q.turned())


def plate_board(w, h):
    """A number plate: the printed face, and its frame."""
    o = rounded([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], 0.010, 5)
    t = fill(o)
    face = Sheet(np.column_stack([o, np.full(len(o), 0.0035)]), np.tile([0.0, 0, 1], (len(o), 1)), t, np.column_stack([o[:, 0] / w + 0.5, 0.5 + o[:, 1] / h]))
    a = np.cross(face.p[t[:, 1]] - face.p[t[:, 0]], face.p[t[:, 2]] - face.p[t[:, 0]])
    face = Sheet(face.p, face.n, np.where(a[:, 2:] > 0, t, t[:, ::-1]), face.uv)
    grow = rounded([(-w / 2 - 0.006, -h / 2 - 0.010), (w / 2 + 0.006, -h / 2 - 0.010), (w / 2 + 0.006, h / 2 + 0.006), (-w / 2 - 0.006, h / 2 + 0.006)], 0.008, 5)
    return face, plate(grow, 0.003, 0.001)


def names(car):
    """The maker's sign on the nose and the tail, and the names on the tailgate. None of it belongs to a real maker."""
    at = on_front(np.array([0.0]), np.array([0.598]))[0]
    n = facing(at[None])[0]
    up = np.array([0.0, 1, 0]) - n * n[1]
    up /= np.linalg.norm(up)
    turn = np.stack([np.cross(up, n), up, n], 1)
    for material, s in pill(0.118, 0.050):
        car.add("single", material, s.moved(at + n * 0.0005, turn))
    at = on_back(np.array([0.0]), np.array([0.862]))[0]
    n = facing(at[None])[0]
    up = np.array([0.0, 1, 0]) - n * n[1]
    up /= np.linalg.norm(up)
    turn = np.stack([np.cross(up, n), up, n], 1)
    for material, s in pill(0.108, 0.046):
        car.add("single", material, s.moved(at + n * 0.0005, turn))

    def lay(text, x, y, height, gap):
        s = letters(text, height, gap)
        q = s.p.copy()
        # Letters run from the left as one stands behind the car
        base = on_back(x - q[:, 0], y + q[:, 1])
        m = facing(base)
        flip = s.n * [-1, 1, -1]
        car.add("single", "chrome", Sheet(base + m * q[:, 2:], flip, s.t))

    lay("DART", 0.385 + 0.0, 0.695, 0.027, 0.011)
    lay("MERROW", 0.118, 0.795, 0.019, 0.020)


def flap(car):
    """The line of the fuel door, on one side only."""
    c = np.array([-1.505, 0.745])
    o = rounded([(-0.075, -0.068), (0.070, -0.072), (0.078, 0.066), (-0.070, 0.072)], 0.030, 9) + c
    line = on_side(o[:, 0], o[:, 1])
    line = spaced(line, 0.010, True)
    n = facing(line)
    s = sweep(line + n * 0.0002, np.array([(-0.0017, -0.0004), (0.0017, -0.0004), (0.0017, 0.0004), (-0.0017, 0.0004)]), n, True)
    car.add("single", "gap", s.mirrored())


def front_plate(car):
    at = on_front(np.array([0.0]), np.array([0.345]))[0]
    board = plate_board(0.52, 0.112)
    car.add("plates", "plate", board[0].moved(at + [0, 0, 0.012]))
    car.add("single", "plastic", board[1].moved(at + [0, 0, 0.012]))
    for x in (0.14,):
        car.add("body", "plastic", block((x, 0.345, at[2] - 0.016), (0.03, 0.05, 0.05), 0.004))


def below(car):
    """Arches and floor: dark, closed, and only as good as one sees them."""
    r = 0.372
    a = np.linspace(-0.42, np.pi + 0.42, 34)
    for axle in body.AXLES:
        ring = lambda x, rr: np.column_stack([np.full(len(a), x), body.WHEEL + rr * np.sin(a), axle + rr * np.cos(a)])
        outer = on_side(axle + 0.352 * np.cos(a), np.maximum(body.WHEEL + 0.352 * np.sin(a), 0.19))[:, 0] - 0.010
        edge = ring(0, 0.3505)
        edge[:, 0] = outer
        rows = [edge, ring(0, r)]
        rows[1][:, 0] = outer - 0.014
        for x in (0.72, 0.60, 0.515):
            rows.append(ring(x, r + 0.004))
        rows += [ring(0.505, r * 0.9), ring(0.50, r * 0.45), ring(0.50, 0.001)]
        s = strip(np.array(rows), False, 45)
        centre = np.array([0.7, body.WHEEL, axle])
        if np.einsum("ij,ij->i", s.n, centre - s.p).mean() < 0:
            s = s.turned()
        car.add("body", "liner", s)
    floor = [(0.0, 2.03), (0.50, 1.98), (0.70, 1.90), (0.70, 1.72), (0.50, 1.70), (0.50, 0.93), (0.845, 0.93), (0.845, -0.93), (0.50, -0.93), (0.50, -1.72), (0.70, -1.72), (0.72, -1.88), (0.5, -1.95), (0.0, -1.98)]
    t = fill(floor)
    p = np.array([(x, 0.187, z) for x, z in floor])
    s = smooth(p, t)
    car.add("body", "under", s if s.n[0, 1] < 0 else s.turned())


def build(car: Car, h=0.009):
    found = panels(car, h)
    mouth(car, found)
    headlamp(car, found)
    taillamp(car, found)
    handles(car)
    mirrors(car)
    spoiler(car)
    fin(car)
    wipers(car)
    back(car, found)
    names(car)
    flap(car)
    front_plate(car)
    below(car)
    return found
