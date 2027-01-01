"""Pieces for the inside of a car, each to its own measure: seats, belts, steering wheels, doors, vents, keys and lamps.

The driver sits on the left (+x) and looks along +z. The game mirrors what it has to for countries that drive on the left."""

from __future__ import annotations

import numpy as np

from .field import rounded, spline_outline
from .form import bump, gradient, net, settle, smax, smin, soft_abs, step
from .mesh import Sheet, block, fill, lathe, outward, pick, plate, rotation, strip, sweep, tube
from .panels import cut, evenly, refine, rings, turned_to
from .parts import board, frame_of, ribbon, slab, stand

_read = lambda line, t: line(t) if callable(line) else np.full_like(np.asarray(t, float), float(line))


def solid(f, low, high, h):
    """The surface where `f` is zero."""
    p, t = net(f, low, high, h)
    return Sheet(p, gradient(f, p), t)


def zones(f, low, high, h, cuts, label, near=0.9, fine=0.75):
    """Mesh a solid, cut it along lines and name each piece. `label(points)` returns names, and '' drops a piece."""
    p, t = net(f, low, high, h)
    if near and cuts:
        close = lambda q: np.min([np.abs(c(q)) for c in cuts], 0) < h * near
        p, t = refine(p, t, close, h * fine, f)
    for c in cuts:
        p, t, _ = cut(p, t, c, f)
    n = gradient(f, p)
    names = np.asarray(label(p[t].mean(1)))
    return {str(k): pick(p, n, t, names == k) for k in np.unique(names) if k}


def put(car, group, found, move=None, names=None):
    for name, s in found.items():
        car.add(group, (names or {}).get(name, name), s if move is None else move(s))


def split(line, *by):
    """A line as a groove `by` metres wide: the cuts on both sides of it."""
    return [lambda p, o=o: line(p) - o for o in by]


def dent(d, deep, reach):
    """A crease: as deep as `deep` at 0, and gone `reach` metres away."""
    return deep * np.clip(1 - np.abs(d) / reach, 0, 1) ** 4


def to_driver(tilt, turn=0.0):
    """A frame that faces the people in the car: x to their right, y up, z towards them, leaning back by `tilt`.
    `turn` swings it round to the driver. Leave that out for a screen: in a car with the wheel on the right, its picture is moved over
    and not mirrored, so it would stand askew."""
    n = np.array([0, np.sin(tilt), -np.cos(tilt)])
    u = np.array([-1.0, 0, 0])
    f = np.stack([u, np.cross(n, u), n], 1)
    return rotation([0, 1, 0], turn) @ f if turn else f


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


def stitch(line, normal, step_=0.0064, size=0.0038, wide=0.0011, lift=0.0004):
    """Single stitches along a line, as one sheet."""
    line = np.asarray(line, float)
    normal = np.broadcast_to(np.asarray(normal, float), line.shape)
    line, normal = evenly(line, step_, False, normal)
    d = np.gradient(line, axis=0)
    d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
    side = np.cross(normal, d)
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
    w, k = wide / 2, len(line)
    a, b = line - d * size / 2 + normal * (lift - 0.0005), line + d * size / 2 + normal * (lift - 0.0005)
    top = normal * (lift + 0.0006)
    q = [a, line + side * w + normal * lift, b, line - side * w + normal * lift, line - d * size * 0.28 + top, line + d * size * 0.28 + top]
    p = np.stack(q, 1).reshape(-1, 3)
    t = np.array([[0, 4, 1], [1, 4, 5], [1, 5, 2], [2, 5, 3], [3, 5, 4], [3, 4, 0]])
    t = (t[None] + np.arange(k)[:, None, None] * 6).reshape(-1, 3)
    n = np.repeat(normal, 6, 0) + 0.8 * np.stack([-d, side, d, -side, 0 * d, 0 * d], 1).reshape(-1, 3)
    return outward(Sheet(p, n / np.linalg.norm(n, axis=1, keepdims=True), t))


class Leaning:
    """A frame for a piece of a seat: x across, s along it, n out of its face."""

    def __init__(self, at, up, out):
        self.at, self.up, self.out = (np.asarray(v, float) for v in (at, up, out))

    @classmethod
    def back(cls, at, angle):
        """A seat back that leans by `angle`."""
        c, s = np.cos(angle), np.sin(angle)
        return cls(at, (0, c, -s), (0, s, c))

    @classmethod
    def flat(cls, at, rise):
        """A cushion that goes up towards the front by `rise`."""
        c, s = np.cos(rise), np.sin(rise)
        return cls(at, (0, s, c), (0, c, -s))

    def into(self, p):
        q = p - self.at
        return q[:, 0], q @ self.up, q @ self.out

    def point(self, x, s, n):
        x, s, n = np.broadcast_arrays(np.asarray(x, float), np.asarray(s, float), np.asarray(n, float))
        return self.at + x[..., None] * np.array([1.0, 0, 0]) + s[..., None] * self.up + n[..., None] * self.out

    @property
    def turn(self):
        """Columns for a flat piece that lies on the face: x, along, out."""
        x = np.cross(self.up, self.out)
        return np.stack([x, self.up, self.out], 1)


class Pad:
    """A stuffed piece of a seat.

    `half(s)` is half its width, `span` where it begins and ends, `face(x, s)` how high its face lies without the sides, and
    `back(x, s)` its rear. `middle(s)` is half the width of the plain middle, which ends at `end`. Outside that the sides
    rise by `rise(s)` over `over` metres. `folds` are creases: functions of (x, s), each with a depth, a reach and whether it
    runs over the middle only."""

    def __init__(self, frame, half, span, face, back, middle=None, end=None, rise=0.0, over=0.075, folds=(), edge=(0.055, 0.060, 0.030), seam=(0.0065, 0.032), crown=0.0, skirt=None, corner=0.05, start=None):
        self.frame, self.half, self.span, self.face, self.back = frame, half, span, face, back
        self.middle, self.end, self.rise, self.over, self.folds = middle, end, rise, over, folds
        self.edge, self.seam, self.crown, self.skirt, self.corner, self.start = edge, seam, crown, skirt, corner, start

    def inside(self, x, s):
        """Below zero in the plain middle."""
        if self.middle is None:
            return np.full(x.shape, -1.0)
        m = soft_abs(x, 1e-3) - _read(self.middle, s)
        if self.end is not None:
            m = smax(m, s - self.end, self.corner)
        if self.start is not None:
            m = smax(m, self.start - s, self.corner)
        return m

    def high(self, x, s):
        m = self.inside(x, s)
        y = self.face(x, s)
        if self.middle is not None:
            y = y + _read(self.rise, s) * step(m, -0.004, self.over) - dent(m, *self.seam)
        if self.crown:
            y = y + self.crown * np.clip(-m / 0.1, 0, 1) ** 0.7
        for fold, deep, reach, only in self.folds:
            d = dent(fold(x, s), deep, reach)
            y = y - (d * step(-m, 0.0, 0.014) if only else d)
        return y

    def solid(self, p):
        x, s, n = self.frame.into(p)
        side, ends, rear = self.edge
        d = smax(n - self.high(x, s), soft_abs(x, 1e-3) - _read(self.half, s), side)
        d = smax(d, smax(s - _read(self.span[1], x), _read(self.span[0], x) - s, 0.02), ends)
        d = smax(d, self.back(x, s) - n, rear)
        if self.skirt is not None:
            d = d + dent(n - _read(self.skirt, s), 0.0035, 0.010)
        return d

    def sheets(self, h=0.0068):
        """Its pieces by name: middle, side, fold (the thin line in the seam)."""
        low, high = self.box()
        on = lambda p: self.frame.into(p)
        front = lambda x, s, n: n > self.face(x, s) - 0.045
        cuts = []
        if self.middle is not None:
            # Far from the face there is nothing to cut
            seam = lambda p: (lambda x, s, n: np.where(front(x, s, n), self.inside(x, s), 1.0))(*on(p))
            cuts += [seam]
        for fold, _, _, only in self.folds:
            cuts.append(lambda p, fold=fold, only=only: (lambda x, s, n: np.where(front(x, s, n) & (~only | (self.inside(x, s) < 0.002)), fold(x, s), 1.0))(*on(p)))
        if self.skirt is not None:
            cuts.append(lambda p: (lambda x, s, n: np.where(~front(x, s, n) | (np.abs(x) > _read(self.half, s) - 0.02), n - _read(self.skirt, s), 1.0))(*on(p)))

        def label(m):
            x, s, n = on(m)
            return np.where(front(x, s, n) & (self.inside(x, s) < 0), "middle", np.where(n < (_read(self.skirt, s) if self.skirt is not None else -9), "rear", "side"))

        return zones(self.solid, low, high, h, cuts, label, 0.9, 0.8)

    def box(self):
        s = np.linspace(-0.2, 1.1, 60)
        s0, s1 = float(np.min(_read(self.span[0], np.zeros(1)))) - 0.05, float(np.max(_read(self.span[1], np.zeros(1)))) + 0.05
        s = np.clip(s, s0, s1)
        w = float(_read(self.half, s).max()) + 0.01
        x = np.linspace(-w, w, 9)
        xx, ss = np.meshgrid(x, s)
        top = self.high(xx.ravel(), ss.ravel()).max() + 0.01
        low = self.back(xx.ravel(), ss.ravel()).min() - 0.01
        c = self.frame.point(np.repeat([-w, w], 4), np.tile(np.repeat([s0, s1], 2), 2), np.tile([low, top], 4))
        return c.min(0) - 0.008, c.max(0) + 0.008

    def on(self, x, s):
        """Points on the face, and the way it faces there."""
        x, s = np.broadcast_arrays(np.atleast_1d(np.asarray(x, float)), np.asarray(s, float))
        p = self.frame.point(x, s, self.high(x, s))
        p = settle(self.solid, p, 3)
        return p, gradient(self.solid, p)

    def seam_line(self, s, e=1, off=0.0):
        """Points beside the seam around the middle, `off` metres outside it."""
        return self.on(e * (_read(self.middle, s) + off), s)


def pillow(frame, at, half, tall, deep, face=0.0, square=(3.4, 3.2), curve=0.0, seam=None):
    """A head rest as a solid: `at` is (x, s, n) in the frame of the seat back."""

    def f(p):
        x, s, n = frame.into(p)
        x, s, n = x - at[0], s - at[1], n - at[2]
        n = n - curve * x**2
        w = half * (1 - face * (s / tall))
        d = ((np.abs(x) / w) ** square[0] + (np.abs(s) / tall) ** square[1]) ** (1 / ((square[0] + square[1]) / 2)) - 1
        d = smax(d * min(half, tall), np.abs(n) - deep, deep * 0.95)
        return d if seam is None else d + dent(n - seam, 0.0035, 0.010)

    c = frame.point(*at)
    r = np.array([half + 0.02, tall + deep + 0.02, tall + deep + 0.02])
    return f, c - r, c + r


def posts(car, group, frame, x, s0, s1, n=0.0, r=0.0055, material="chrome"):
    for e in (1, -1):
        a, b = frame.point(x * e, s0, n), frame.point(x * e, s1, n)
        car.add(group, material, tube([a, (a + b) / 2, b], r, 12, up=(1, 0, 0)))
        car.add(group, "hard", lathe([(0.0135, -0.004), (0.0135, 0.007), (0.010, 0.0095), (0.006, 0.0095)], 18).moved(frame.point(x * e, s0 + (s1 - s0) * 0.42, n), stand(frame.up)))


# ------------------------------------------------------------ belts


STRAP = np.array([(-0.0235, -0.0007), (0.0235, -0.0007), (0.0235, 0.0007), (-0.0235, 0.0007)])


def front_belt(car, ring, foot, material="belt", group="trim"):
    """A belt at rest on the pillar: from its loop down to the sill."""
    ring, foot = np.asarray(ring, float), np.asarray(foot, float)
    t = np.linspace(0, 1, 22)[:, None]
    down = ring + (foot - ring) * t + np.array([0.030, 0, 0]) * np.sin(t * np.pi) + [0.006, 0, 0]
    car.add(group, material, sweep(down, STRAP[:, ::-1], up=(1, 0, 0.1), angle=40))
    front = ring + (foot + [-0.01, 0, 0] - ring) * t + np.array([0.020, 0, 0.014]) * np.sin(t * np.pi) + [-0.010, -0.002, 0.003]
    car.add(group, material, sweep(front, STRAP[:, ::-1], up=(1, 0, -0.1), angle=40))
    lay = np.stack([[0, 0, 1], [0, 1, 0], [-1, 0, 0]], 1).astype(float)
    car.add(group, "hard", plate(rounded([(-0.036, -0.022), (0.036, -0.022), (0.028, 0.030), (-0.028, 0.030)], 0.012, 6), 0.016, 0.005, 3).moved(ring + [0.004, 0.012, 0], lay))
    tongue = front[9]
    car.add(group, "chrome", plate(rounded([(-0.016, -0.045), (0.016, -0.045), (0.016, 0.0), (-0.016, 0.0)], 0.004, 4), 0.0022, 0.0006).moved(tongue + [-0.004, 0, 0], lay))
    car.add(group, "hard", block(tongue + [-0.003, 0.008, 0], (0.010, 0.030, 0.062), 0.004))


def buckle(car, group, at, way, long=0.13, material="belt"):
    way = np.asarray(way, float) / np.linalg.norm(way)
    side = np.cross(way, [0, 0, 1.0])
    side /= np.linalg.norm(side)
    turn = np.stack([side, way, np.cross(side, way)], 1)
    there = lambda s: s.moved(at, turn)
    car.add(group, material, there(block((0, -long / 2 - 0.02, 0), (0.006, long, 0.034), 0.002)))
    car.add(group, "hard", there(block((0, 0, 0), (0.020, 0.062, 0.046), 0.005, 3)))
    car.add(group, "buckle", there(block((0.0015, 0.030, 0.008), (0.014, 0.006, 0.026), 0.002)))


def strap(car, group, points, up, material="belt"):
    line = spline_outline(np.asarray(points, float), 8, False)
    car.add(group, material, sweep(line, STRAP, up=up, angle=40))


# ------------------------------------------------------------ roof and pillars


def lining(car, upper, holes, floor, line, h=0.011, low=(-0.012, 0.92, -2.4), high=(0.86, 1.5, 1.02), deep=0.036, pillar=0.014, head="head", pale="pale", where=1.36, opening=None):
    """The skin again, a hand further in: headlining and pillar covers, with the windows cut out.

    `holes` are functions that are below zero in the windows, and `line` is above zero on the headlining."""

    def f(p):
        ax = np.sqrt(p[:, 0] ** 2 + 1e-8)
        # Pillars are thicker than the roof
        thick = step(-p[:, 1], -where, -where + 0.12)
        return upper(ax, p[:, 1], p[:, 2]) + deep + pillar * thick

    bottom = lambda p: _read(floor, p[:, 2]) - p[:, 1]
    middle = lambda p: -p[:, 0]
    cuts = [middle, bottom, *holes, line] + ([opening] if opening else [])

    def label(m):
        out = np.where(line(m) > 0, head, pale).astype("U16")
        gone = (middle(m) > 0) | (bottom(m) > 0)
        for hole in holes:
            gone |= hole(m) < 0
        if opening:
            gone |= opening(m) < 0
        out[gone] = ""
        return out

    for name, s in zones(f, low, high, h, cuts, label, 0.6).items():
        car.add("trim", name, s.turned())
    return f


def half_of(ring):
    """A ring that touches the middle of the car becomes a line from the middle to the middle."""
    from .panels import half_ring

    return half_ring(ring)


def reveal(car, skin, pane, material, rows=((-0.008, -0.004), (-0.020, -0.010), (-0.034, -0.006), (-0.052, 0.012)), step_=0.02, group="trim"):
    """The frame between a pane and the covers inside. Each row is (how far in, how far past the edge of the pane). `pane` is a
    sheet, or the ring of points around one, with the pane on its left."""
    for ring in [r for r, _ in rings(pane, 0.25)] if isinstance(pane, Sheet) else [pane]:
        line, closed = half_of(settle(skin, evenly(ring, step_, True), 2))
        n = gradient(skin, line)
        along = np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0)
        out = np.cross(along, n)
        out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
        s = strip(np.array([line + n * a + out * b for a, b in rows]), closed, 60)
        car.add(group, material, turned_to(s, line.mean(0) * (1 if closed else np.array([0, 1, 1])) - s.p))


def roof_frame(roof, x, z0, z1):
    """A flat place under the roof: its middle, and columns to the side, forwards and down."""
    a, b = roof(x, z1), roof(x, z0)
    d = (a - b) / np.linalg.norm(a - b)
    c = roof(x + 0.06, (z0 + z1) / 2) - roof(x - 0.06, (z0 + z1) / 2)
    c /= np.linalg.norm(c)
    n = np.cross(c, d)
    n = n if n[1] < 0 else -n
    d = np.cross(n, c) * (1 if np.dot(np.cross(n, c), d) > 0 else -1)
    return (a + b) / 2, np.stack([np.cross(d, n), d, n], 1)


def visor(car, roof, x0, x1, z0, z1, material="head", lift=0.007, group="trim", thick=0.017):
    """A sun visor, flat against the roof."""
    mid, turn = roof_frame(roof, (x0 + x1) / 2, z0, z1)
    w, l = (x1 - x0) / 2, (z1 - z0) / 2
    e = 1 if turn[0, 0] > 0 else -1
    o = rounded([(-w, -l), (w * 0.94, -l), (w, l * 0.72), (-w, l)], [0.03, 0.03, 0.035, 0.03], 7) * [e, 1]
    car.add(group, material, fix(plate(o, thick, 0.007, 3).moved(mid + turn[:, 2] * lift, turn)))
    at = mid + turn[:, 0] * e * (w - 0.012) + turn[:, 1] * (l * 0.72 - 0.010) + turn[:, 2] * (lift + thick / 2)
    car.add(group, "chrome", tube([at, at + turn[:, 0] * e * 0.022, at + turn[:, 0] * e * 0.030 - turn[:, 2] * 0.010], 0.0042, 8, up=(0, 0, 1)))
    # A clip at the inner end
    at = mid - turn[:, 0] * e * (w - 0.004) + turn[:, 1] * (l * 0.72) + turn[:, 2] * (lift * 0.5 + 0.004)
    car.add(group, "pale", fix(block((0, 0, 0), (0.020, 0.016, 0.016), 0.004).moved(at, turn)))


def grab_handle(car, roof, z, x, material="pale", group="trim", half=0.092, drop=0.032):
    """A handle over a door. `x(z)` is how far out it sits."""
    k = np.linspace(0, 1, 26)
    zz = z + half - 2 * half * k
    base = np.array([roof(float(a), float(b)) for a, b in zip(_read(x, zz), zz)])
    d = drop * step(np.minimum(k, 1 - k), -0.02, 0.17)
    line = base - np.column_stack([d * 0.4, d, 0 * d])
    car.add(group, material, sweep(line, rounded([(-0.007, -0.0085), (0.007, -0.0085), (0.007, 0.0085), (-0.007, 0.0085)], 0.006, 5), angle=70, scale=1.15 - 0.25 * step(np.minimum(k, 1 - k), 0, 0.12)))


def inner_mirror(car, at, eye, shape=(0.122, 0.036, 4, 3), stem=None, frame="hard", h=0.0048, slim=1.0):
    """The mirror on the screen, turned to the driver."""
    at, eye = np.asarray(at, float), np.asarray(eye, float)
    look = eye - at
    look = look / np.linalg.norm(look) + np.array([0, -0.05, -1.0])
    turn = frame_of(look)
    n = turn[:, 2]
    w, t, a, b = shape
    m = 2 / (1 / a + 1 / b)

    def case(p):
        q = (p - at) @ turn
        d = (((np.abs(q[:, 0]) / w) ** a + (np.abs(q[:, 1]) / t) ** b) ** (1 / m) - 1) * 0.045
        dome = -q[:, 2] - 0.024 * slim + 1.2 * q[:, 0] ** 2 * slim + 5 * q[:, 1] ** 2
        return smax(smax(d, dome, 0.012), q[:, 2] - 0.006, 0.004)

    car.add("cab", frame, solid(case, at - 0.14, at + 0.14, h))
    u = np.linspace(0, 2 * np.pi, 56, endpoint=False)
    bend = lambda v, k: np.sign(v) * np.abs(v) ** k
    o = np.column_stack([bend(np.cos(u), 2 / a) * (w - 0.0055), bend(np.sin(u), 2 / b) * (t - 0.0042)])
    car.add("cab", "mirror", outward(Sheet(np.column_stack([o, np.full(56, 0.0064)]), np.tile([0.0, 0, 1], (56, 1)), fill(o))).moved(at, turn))
    if stem is not None:
        top = np.asarray(stem, float)
        car.add("cab", "hard", tube(spline_outline(np.array([at - n * 0.018, at - n * 0.040 + [0, 0.014, 0], top + [0, -0.012, -0.012], top]), 6, False), 0.0085, 12))


# ------------------------------------------------------------ doors


class Arm:
    """A rest that swells out of a door: its height along the car, how far it stands off and half its thickness."""

    def __init__(self, y, reach, thick, r=0.018):
        self.y, self.reach, self.thick, self.r = y, reach, thick, r

    def solid(self, ax, y, z, face):
        t = _read(self.thick, z)
        d = smax(np.abs(y - _read(self.y, z)) - t, face - _read(self.reach, z) - ax, self.r)
        # Where it ends it sinks into the door
        return np.where(_read(self.reach, z) < 0.0015, np.maximum(d, 0.004), d)


def pocket(ax, y, z, face, z0, z1, low, edge, off=0.052, wall=0.0140, r=0.02):
    """A tray in the foot of a door, open at the top. `edge(z)` is the height of its lip."""
    mid, half = (z0 + z1) / 2, abs(z1 - z0) / 2
    u = np.clip(np.abs(z - mid) / half, 0, 1.1)
    stand_off = off * (1 - u**7) + 0.0005
    outer = smax(smax(smax(face - stand_off - ax, np.abs(z - mid) - half, r), y - _read(edge, z), 0.006), low - y, 0.016)
    hollow = smax(smax(face - stand_off + wall - ax, np.abs(z - mid) - half + 0.020, r), low + 0.040 - y, 0.012)
    return smax(outer, -hollow, 0.0025)


def lever(car, at, turn, long=0.10, material="chrome", bowl="gloss", ring="satin", group="trim", high=0.024, e=1):
    """A bright inner handle in a dark bowl. `turn` has the way along the handle in its first column and out of the door in its third."""
    o = rounded([(-long * 0.60, -high * 0.9), (long * 0.60, -high), (long * 0.60, high), (-long * 0.60, high * 0.9)], high * 0.8, 7)
    car.add(group, ring, plate(o * 1.07, 0.0030, 0.0012).moved(at, turn))
    car.add(group, bowl, plate(o, 0.0034, 0.0006).moved(at, turn))
    t = np.linspace(0, 1, 16)
    line = np.column_stack([e * long * (0.48 - 0.92 * t), 0 * t, 0.004 + 0.015 * np.sin(np.clip(t * 1.25, 0, 1) * np.pi / 2)]) @ np.asarray(turn).T + at
    n = np.asarray(turn)[:, 2]
    car.add(group, material, sweep(line, slab(high * 0.92, 0.0062, 0.0028, 4), n, angle=60, scale=1.0 - 0.16 * t))


def key(car, group, at, turn, w, h, high=0.0045, material="gloss", r=0.0014, sign=None, size=0.0042, tone="label"):
    """A key that stands a little proud, with a sign made of lines."""
    car.add(group, material, block((0, 0, high * 0.35), (w, h, high * 1.3), r).moved(at, turn))
    for path in sign or ():
        car.add("cab_text", tone, ribbon(np.array(path, float) * size, size * 0.17, high + 0.0003).moved(at, turn))


SIGNS = {
    "seat": [[(-0.8, 1), (-0.5, -0.4), (0.9, -0.4)], [(-0.1, 0.9), (0.1, 0.3)], [(0.5, 0.9), (0.7, 0.3)]],
    "rear": [[(-1.2, -0.7), (1.2, -0.7), (0.8, 0.8), (-0.8, 0.8), (-1.2, -0.7)], [(-0.4, -0.3), (-0.2, 0.4)], [(0.3, -0.3), (0.4, 0.4)]],
    "front": [[(-1.1, -0.7), (1.1, -0.7), (1.3, 0.5), (0.7, 0.8), (-0.7, 0.8), (-1.3, 0.5), (-1.1, -0.7)], [(-0.4, -0.3), (-0.3, 0.4)], [(0.4, -0.3), (0.5, 0.4)]],
    "warn": [[(0, 1.1), (-1.15, -0.8), (1.15, -0.8), (0, 1.1)], [(0, 0.45), (-0.55, -0.45), (0.55, -0.45), (0, 0.45)]],
    "fan": [[(0, 0), (0.2, 0.9), (-0.5, 0.7), (0, 0)], [(0, 0), (0.7, -0.6), (0.9, 0.1), (0, 0)], [(0, 0), (-0.8, -0.3), (-0.3, -0.9), (0, 0)]],
    "cold": [[(-1, 0), (1, 0)], [(0, -1), (0, 1)], [(-0.7, -0.7), (0.7, 0.7)], [(-0.7, 0.7), (0.7, -0.7)]],
    "car": [[(-1.2, -0.4), (-1.1, 0.1), (-0.5, 0.2), (-0.2, 0.7), (0.5, 0.7), (0.9, 0.2), (1.2, 0.0), (1.2, -0.4), (-1.2, -0.4)]],
    "home": [[(-0.9, 0), (0, 0.9), (0.9, 0)], [(-0.6, 0.1), (-0.6, -0.8), (0.6, -0.8), (0.6, 0.1)]],
    "map": [[(0, -1), (-0.6, 0.1), (-0.5, 0.7), (0, 0.95), (0.5, 0.7), (0.6, 0.1), (0, -1)]],
    "note": [[(-0.4, -0.7), (-0.4, 0.8), (0.6, 0.9), (0.6, -0.4)], [(-0.8, -0.8), (-0.4, -0.7)], [(0.2, -0.5), (0.6, -0.4)]],
    "park": [[(-0.45, -1), (-0.45, 1), (0.2, 1), (0.6, 0.55), (0.2, 0.1), (-0.45, 0.1)]],
    "power": [[(np.sin(a) * 0.9, np.cos(a) * 0.9) for a in np.linspace(0.6, 2 * np.pi - 0.6, 15)], [(0, 0.3), (0, 1.1)]],
    "air": [[(-1, 0.5), (-0.5, 0.8), (0, 0.5), (0.5, 0.2), (1, 0.5)], [(-1, -0.2), (-0.5, 0.1), (0, -0.2), (0.5, -0.5), (1, -0.2)]],
    "up": [[(-0.8, -0.4), (0, 0.5), (0.8, -0.4)]],
    "down": [[(-0.8, 0.4), (0, -0.5), (0.8, 0.4)]],
    "plus": [[(-1, 0), (1, 0)], [(0, -1), (0, 1)]],
    "minus": [[(-1, 0), (1, 0)]],
    "next": [[(-0.6, -1), (0.7, 0), (-0.6, 1)]],
    "last": [[(0.6, -1), (-0.7, 0), (0.6, 1)]],
    "list": [[(-1, -0.6), (1, -0.6)], [(-1, 0), (1, 0)], [(-1, 0.6), (1, 0.6)]],
    "talk": [[(-0.9, 0.7), (0.9, 0.7), (0.9, -0.4), (0, -0.4), (-0.5, -0.9), (-0.5, -0.4), (-0.9, -0.4), (-0.9, 0.7)]],
}


# ------------------------------------------------------------ air


def vent(car, at, turn, w, h, blades=3, fins=6, deep=0.034, group="cab", ring="satin", tab="satin", lean=0.22, rim=0.0024, r=0.006, blade="hard", edge_="satin"):
    """An air vent in a hole: a bright frame, blades across it, fins behind them and a small tab."""
    there = lambda s: s.moved(at, turn)
    if ring:
        o = rounded([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], r, 6)
        line = np.column_stack([o, np.zeros(len(o))])
        car.add(group, ring, there(sweep(line, slab(rim * 2, 0.006, 0.001, 2), (0, 0, 1), True, 50)))
    step_ = h / (blades + 1)
    tip = rotation([1, 0, 0], lean)
    for k in range(blades):
        y = -h / 2 + (k + 1) * step_
        car.add(group, blade, there(block((0, 0, 0), (w, 0.0021, 0.022), 0.0009, 2).moved((0, y, -0.012), tip)))
    for k in range(fins):
        x = -w / 2 + (k + 0.5) * w / fins
        car.add(group, "deep", there(block((x, 0, -deep), (0.0016, h, 0.014), 0.0005, 1)))
    if tab:
        y = -h / 2 + ((blades + 1) // 2) * step_
        car.add(group, tab, there(block((0, y, -0.002), (min(0.016, w * 0.3), 0.0078, 0.010), 0.002)))


def knob(car, at, turn, r, high, ribs=44, cap="hard", side="satin", ring="gloss", group="cab", mark=True):
    """A turning knob with a ribbed rim. `turn` has its axis in the third column."""
    t = np.asarray(turn)
    lay = np.stack([t[:, 0], t[:, 2], -t[:, 1]], 1)
    there = lambda s: s.moved(at, lay)
    if ring:
        car.add(group, ring, there(lathe([(r * 1.28, -0.004), (r * 1.28, 0.0016), (r * 1.24, 0.0026), (r * 0.9, 0.0026)], 44)))
    a = np.linspace(0, 2 * np.pi, ribs * 2, endpoint=False)
    q = np.where(np.arange(ribs * 2) % 2, r * 0.965, r)
    rows = [np.column_stack([np.sin(a) * q * k, np.full(len(a), y), np.cos(a) * q * k]) for k, y in ((1, 0.0015), (1, high - 0.0015), (0.955, high))]
    s = strip(np.array(rows), True, 25)
    car.add(group, side, there(turned_to(s, s.p * [1, 0, 1])))
    car.add(group, cap, there(lathe([(r * 0.955, high - 0.0002), (r * 0.84, high - 0.0008), (r * 0.80, high - 0.0018), (1e-4, high - 0.0018)], 40)))
    if mark:
        car.add(group, "label", there(block((0, high - 0.0014, -r * 0.55), (0.0015, 0.0008, r * 0.32), 0.0003, 1)))


def drum(car, at, turn, r, w, group="cab", material="satin", ribs=40, cheeks="gloss", lit=None):
    """A roller that lies across: a turning drum half sunk into the dash."""
    a = np.linspace(0, 2 * np.pi, ribs * 2, endpoint=False)
    q = np.where(np.arange(ribs * 2) % 2, r * 0.975, r)
    rows = [np.column_stack([np.full(len(a), x), np.cos(a) * q * k, np.sin(a) * q * k]) for x, k in ((-w / 2, 0.93), (-w / 2 + 0.0015, 1), (w / 2 - 0.0015, 1), (w / 2, 0.93))]
    s = strip(np.array(rows), True, 25, True)
    car.add(group, material, turned_to(s, s.p).moved(at, turn))
    for e in (1, -1):
        s = strip(np.array([np.column_stack([np.full(40, e * x), np.cos(b) * q_, np.sin(b) * q_]) for x, q_ in ((w / 2 + 0.0005, r * 0.985), (w / 2 + 0.005, r * 0.985), (w / 2 + 0.0055, r * 0.90)) for b in [np.linspace(0, 2 * np.pi, 40, endpoint=False)]]), True, 40, True)
        car.add(group, cheeks, turned_to(s, s.p).moved(at, turn))
    if lit:
        car.add(group, lit, block((0, r * 0.05, r * 0.995), (w * 0.30, 0.0012, 0.0012), 0.0004, 1).moved(at, turn))


def display(car, at, turn, w, h, name, edge=0.008, thick=0.010, r=0.010, rim="satin", glass="gloss", group="cab", lift=0.0005, sides=(0, 0), uv=((0, 0), (1, 1))):
    """A screen: dark glass with a picture behind it, in a thin frame."""
    a, b = w / 2 + edge + sides[0], h / 2 + edge + sides[1]
    o = rounded([(-a, -b), (a, -b), (a, b), (-a, b)], r, 8)
    n = np.asarray(turn)[:, 2]
    car.add(group, glass, plate(o, thick, 0.0022, 3).moved(at - n * thick, turn))
    if rim:
        car.add(group, rim, plate(o + np.sign(o) * 0.0014, thick * 0.6, 0.0016, 2).moved(at - n * (thick + 0.0012), turn))
    car.add("cab_text", name, board(w, h, turn, at, min(r * 0.5, 0.004), lift, uv))


# ------------------------------------------------------------ wheel, column, pedals


class Steering:
    """The steering wheel in its own frame: x to the driver's right, y up, z towards the driver."""

    def __init__(self, hub, tilt, r, flat=None, top=None):
        self.hub, self.turn, self.r, self.flat, self.top = np.asarray(hub, float), to_driver(tilt), r, flat, top

    def put(self, s):
        return s.moved(self.hub, self.turn)

    def line(self, n=132, grow=0.0):
        a = np.linspace(0, 2 * np.pi, n, endpoint=False)
        x, y = np.sin(a) * (self.r + grow), np.cos(a) * (self.r + grow)
        if self.flat is not None:
            y = smax(y, -(self.flat + grow), 0.075)
        if self.top is not None:
            y = smin(y, self.top + grow, 0.075)
        return evenly(np.column_stack([x, y, np.zeros(n)]), 2 * np.pi * self.r / n, True)

    def rim(self, car, wide=0.0300, deep=0.0336, material="wrap", other=None, where=None, thumbs=0.11, thread="stitch", double=0.0022):
        """The rim in leather, with a part in something `other` where `where(angle from the top)` is true."""
        line = self.line()
        a = np.arctan2(line[:, 0], line[:, 1])
        swell = 1 + thumbs * bump(np.abs(a) - 1.05, 0.20)
        k = np.linspace(0, 2 * np.pi, 15)[:-1]
        section = np.column_stack([np.cos(k) * wide / 2, np.sin(k) * deep / 2])
        if other is None:
            car.add("cab", material, self.put(sweep(line, section, (0, 0, 1), True, 70, scale=swell)))
        else:
            mask = where(a)
            edge = np.flatnonzero(mask != np.roll(mask, 1))
            line, swell = np.roll(line, -edge[0], 0), np.roll(swell, -edge[0])
            edge = np.append(edge - edge[0], len(line))
            line, swell = np.vstack([line, line[:1]]), np.append(swell, swell[0])
            a = np.arctan2(line[:, 0], line[:, 1])
            for i, j in zip(edge[:-1], edge[1:]):
                mid = (i + j) // 2
                name = other if where(a[mid : mid + 1])[0] else material
                car.add("cab", name, self.put(sweep(line[i : j + 1], section * (1.0 if name == material else 0.985), (0, 0, 1), False, 70, scale=swell[i : j + 1])))
                seam = np.array([line[i], line[i] + (line[i + 1] - line[i]) * 0.25])
                car.add("cab", "satin", self.put(sweep(seam, section * 1.02, (0, 0, 1), False, 60, scale=swell[[i, i]])))
            line = line[:-1]
        if thread:
            inner = line * [1 - wide / 2 / self.r, 1 - wide / 2 / self.r, 1]
            n = -inner / np.linalg.norm(inner, axis=1, keepdims=True)
            keep = np.ones(len(inner), bool) if other is None else ~where(np.arctan2(inner[:, 0], inner[:, 1]))
            runs = np.split(np.arange(len(inner) + 1) % len(inner), np.flatnonzero(np.diff(np.append(keep, keep[0]).astype(int))) + 1)
            for run in runs:
                if len(run) > 4 and keep[run[len(run) // 2]]:
                    for dz in (-double, double) if double else (0.0,):
                        car.add("cab", thread, self.put(stitch(inner[run] + [0, 0, dz], n[run], 0.0078, 0.0046)))
        return line


def column(car, wheel, material="hard", stalks=True, bright="satin", start=0.060, size=(0.050, 0.036, 0.060), long=0.24, paddle=None, reach=0.158):
    """The covers behind the steering wheel, with a stalk on each side."""
    hub, turn = wheel.hub, wheel.turn
    axis = turn[:, 2]
    w, up, down = size

    def f(p):
        q = (p - hub) @ turn
        t = np.clip((-q[:, 2] - start) / 0.16, 0, 1)
        d = smax(smax(np.abs(q[:, 0]) - w - 0.012 * t, q[:, 1] - up - 0.01 * t, 0.03), -q[:, 1] - down - 0.02 * t, 0.035)
        d = smax(d, q[:, 2] + start, 0.008)
        return smax(d, -q[:, 2] - long, 0.01) + dent(q[:, 1] + 0.004, 0.0022, 0.004)

    car.add("cab", material, solid(f, hub + [-0.09, -0.17, 0.0], hub + [0.09, 0.11, 0.30], 0.0062))
    if stalks:
        for e in (1, -1):
            t = np.linspace(0, 1, 18)[:, None]
            a, b = hub - axis * 0.100 + [(w - 0.005) * e, 0.010, 0], hub - axis * 0.086 + [reach * e, 0.032, 0]
            line = a + (b - a) * t + np.array([0, 0.010, 0]) * np.sin(t * np.pi)
            s = np.interp(t[:, 0], [0, 0.15, 0.6, 0.97, 1], [0.8, 0.72, 0.95, 1.12, 0.9])
            car.add("cab", material, sweep(line, slab(0.012, 0.017, 0.005, 4), axis, angle=70, scale=s))
            car.add("cab", bright, sweep(line[12:14], slab(0.0130, 0.0184, 0.0052, 4), axis, angle=70, scale=s[12:14]))
    if paddle:
        for e in (1, -1):
            o = rounded([(0.0, -0.034), (0.030, -0.040), (0.040, 0.050), (0.006, 0.052)], [0.01, 0.014, 0.014, 0.01], 6) * [e, 1]
            s = plate(o, 0.0042, 0.0016, 2)
            car.add("cab", paddle, wheel.put(fix(s).moved((e * 0.098, 0.004, -0.052))))


def spokes(car, wheel, f, low, high, cuts, label, h=0.0042):
    """The arms and the middle of a steering wheel out of a function in its own frame."""
    put(car, "cab", zones(f, low, high, h, cuts, label), wheel.put)


def pedals(car, metal=False, shift=(0, 0, 0)):
    """Brake and accelerator. Their order is the same wherever the wheel is, so the game only moves them across."""
    face, grip = ("steel", "rubber") if metal else ("rubber", "rubber")
    turn = to_driver(0.55)
    at = np.array([0.030, 0.405, 0.850]) + shift
    o = rounded([(-0.052, -0.028), (0.052, -0.028), (0.052, 0.028), (-0.052, 0.028)], 0.009, 5)
    car.add("pedals", face, plate(o, 0.012, 0.003).moved(at, turn))
    for k in range(4):
        car.add("pedals", grip, block((0, (k - 1.5) * 0.0115, 0.0125), (0.084, 0.0052, 0.004), 0.0015).moved(at, turn))
    arm = np.array([at - turn[:, 2] * 0.004, at + [0, 0.06, 0.045], at + [0, 0.17, 0.075], at + [0, 0.28, 0.080]])
    car.add("pedals", "steel_dark", sweep(spline_outline(arm, 6, False), slab(0.010, 0.022, 0.002, 2), (0, 0, -1)))
    turn = to_driver(0.75)
    at = np.array([-0.095, 0.345, 0.855]) + shift
    o = rounded([(-0.025, -0.078), (0.025, -0.078), (0.027, 0.078), (-0.023, 0.078)], 0.010, 5)
    car.add("pedals", face, plate(o, 0.012, 0.004).moved(at, turn))
    for k in range(9):
        car.add("pedals", grip, block((0.001, (k - 4) * 0.0160, 0.0125), (0.037, 0.0052, 0.004), 0.0015).moved(at, turn))
    at = np.array([0.205, 0.345, 0.840]) + shift
    car.add("pedals", face, plate(rounded([(-0.032, -0.09), (0.032, -0.09), (0.032, 0.09), (-0.032, 0.09)], 0.012, 5), 0.014, 0.004).moved(at, to_driver(0.8)))
    for k in range(6):
        car.add("pedals", grip, block((0, (k - 2.5) * 0.026, 0.0148), (0.050, 0.006, 0.004), 0.0015).moved(at, to_driver(0.8)))


# ------------------------------------------------------------ floor


def carpet(car, half, back, front=0.70, wall=1.12, floor=0.252, rise=0.30, top=0.98, hump=(0.0, 0.0), material="carpet"):
    """The floor, as far back as `back`, and the wall towards the engine."""
    u = np.linspace(0, 1, 18)
    z = np.concatenate([np.linspace(back, front, 26), np.linspace(front + 0.06, wall, 9)])
    lift = rise * np.clip((z - front - 0.04) / (wall - front - 0.08), 0, 1) ** 1.2
    rows = []
    for zz, up in zip(z, lift):
        x = u * half
        side = 0.05 * np.clip((x - half + 0.065) / 0.06, 0, 1) ** 2
        mid = hump[0] * (1 - step(x, hump[1] * 0.45, hump[1]))if hump[0] else 0.0
        rows.append(np.column_stack([x, floor + up + side + mid, np.full(18, zz)]))
    car.add("trim", material, turned_to(strip(np.array(rows), angle=70), (0, 1, -0.3)))
    wall_ = np.array([[(x, yy, wall - 0.02 - 0.02 * (yy - 0.5)) for x in np.linspace(0, half, 10)] for yy in np.linspace(floor + rise - 0.05, top, 6)])
    car.add("trim", material, turned_to(strip(wall_), (0, 0, -1)))


def mat(car, x0, x1, z0, z1, floor=0.2525, material="mat", edge="belt", skew=0.03, thick=0.007):
    o = rounded([(x0, z0), (x1, z0), (x1, z1), (x0 + skew, z1)], 0.045, 7)
    from .mesh import fine

    lay = lambda p: np.column_stack([p[:, 0], floor + p[:, 2], p[:, 1]])
    car.add("trim", material, fine(fix(plate(o, thick, 0.002, 2, lay)), 0.06))
    line = np.column_stack([o[:, 0], np.full(len(o), floor + thick - 0.0015), o[:, 1]])
    car.add("trim", edge, tube(evenly(line, 0.03, True), 0.0034, 6, True))


def sill(car, half, z0, z1, y=0.268, bright="satin", dark="hard"):
    """A tread plate under a door."""
    line = np.array([[half, y, z] for z in np.linspace(z0, z1, 8)])
    car.add("trim", dark, sweep(line, rounded([(-0.05, -0.006), (0.045, -0.006), (0.045, 0.006), (-0.05, 0.002)], 0.003, 3), angle=50))
    car.add("trim", bright, sweep(line + [0.012, 0.0062, 0], slab(0.032, 0.0012, 0.0003, 1), angle=50))
