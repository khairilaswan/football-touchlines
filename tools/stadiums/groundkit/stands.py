"""Rows, aisles, ways in and the seats that go on them."""

from __future__ import annotations

import math
import struct
from dataclasses import dataclass, field
from typing import Callable

import numpy as np

from .mesh import Mesh

SEAT = 0.62  # metres of row for each seat


@dataclass
class Row:
    d: float  # metres behind the stand's front line
    y: float  # height of the tread
    go: float  # depth of the row
    rise: float  # step up to the row behind


def rake(n: int, go: float, y0: float, first: float, last: float, d0=0.0) -> list[Row]:
    """n rows whose steps grow evenly from `first` to `last`, as sight lines need."""
    rows, d, y = [], d0, y0
    for i in range(n):
        rise = first + (last - first) * i / max(1, n - 1)
        rows.append(Row(d, y, go, rise))
        d, y = d + go, y + rise
    return rows


def back(rows: list[Row]) -> tuple[float, float]:
    """Where the last row ends: depth and height."""
    r = rows[-1]
    return r.d + r.go, r.y


def underlay(m: Mesh, front, a: float, b: float, rows: list[Row]):
    """A dark slope just below the rows. The light model has no treads, and from above the sky would show between them."""
    d, y = back(rows)
    band(m, front, a, b, rows[0].d, rows[0].y - rows[0].rise - 0.3, d, y - 0.3, "Concrete_Dark", shade=0.6)


class Straight:
    """A front line from `start`, running along a level direction. Depth is to its outside."""

    def __init__(self, origin, along, out):
        self.o, self.t, self.n = np.asarray(origin, float), np.asarray(along, float), np.asarray(out, float)
        self.yaw_ = math.atan2(-self.n[0], -self.n[1])

    def at(self, s, d):
        return self.o + self.t * s + self.n * d

    def yaw(self, s):
        return self.yaw_

    def stretch(self, s, d):
        return 1.0

    def cuts(self, a, b):
        return [a, b]


class Ring:
    """A closed front line through knots, measured in metres walked. It carries on past its start.

    Between knots it runs straight, so knots go close together on the bends and nowhere else.
    `normals` point outwards and may be longer than one where two straights meet at an angle.
    """

    def __init__(self, points, normals):
        self.p, self.n = np.asarray(points, float), np.asarray(normals, float)
        self.k = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(self.p, axis=0), axis=1))])
        self.length = float(self.k[-1])

    def _find(self, s):
        s = s % self.length
        i = min(int(np.searchsorted(self.k, s, "right")) - 1, len(self.k) - 2)
        return i, (s - self.k[i]) / (self.k[i + 1] - self.k[i])

    def at(self, s, d):
        i, f = self._find(s)
        return (self.p[i] + self.n[i] * d) * (1 - f) + (self.p[i + 1] + self.n[i + 1] * d) * f

    def yaw(self, s):
        i, f = self._find(s)
        n = self.n[i] * (1 - f) + self.n[i + 1] * f
        return math.atan2(-n[0], -n[1])

    def stretch(self, s, d):
        """How much longer a row is here than the front line, d metres behind it."""
        i, _ = self._find(s + 1e-6)
        wide = self.p[i + 1] + self.n[i + 1] * d - self.p[i] - self.n[i] * d
        return float(np.linalg.norm(wide) / (self.k[i + 1] - self.k[i]))

    def cuts(self, a, b):
        turns = range(math.floor(a / self.length), math.floor(b / self.length) + 1)
        inner = [k + t * self.length for t in turns for k in self.k[:-1] if a + 0.2 < k + t * self.length < b - 0.2]
        return [a, *sorted(inner), b]


@dataclass
class Block:
    """Seats between two aisles. Its sides may move with depth, for stands that splay."""

    a: Callable[[float], float] | float
    b: Callable[[float], float] | float
    section: int = 0
    away: int = 0  # 0x10 first choice for visiting fans, 0x20 for bigger allocations
    seat: str | None = None
    steps: Callable[[float], bool] | None = None  # says at which depths the aisle on its far side is there

    def side(self, which: str, d: float) -> float:
        v = getattr(self, which)
        return v(d) if callable(v) else v


@dataclass
class Way:
    """A way in from the concourse: a gap in the rows with walls round it."""

    s: float
    half: float
    first: int
    last: int

    def sides(self, front, d: float) -> tuple[float, float]:
        """Its two edges along the front line, kept the same width however far back it is."""
        h = self.half / front.stretch(self.s, d)
        return self.s - h, self.s + h


@dataclass
class Crowd:
    rows: list = field(default_factory=list)

    def seat(self, x, y, z, yaw, section, row, flags, ao):
        self.rows.append((x, y, z, yaw, section, row, flags, ao))

    def write(self, path, half_l: float, half_w: float, played=()) -> dict:
        """Writes the seat table. `played` lists the pitches that matches use here, as length and width."""
        cameras = [(-length / 2 - 13, -0.14 * width) for length, width in played or [(half_l * 2, half_w * 2)]]
        kept = []
        for x, y, z, yaw, section, row, flags, ao in self.rows:
            if abs(x) < half_l + 2.2 and abs(z) < half_w + 2.2:
                continue
            if 4 <= abs(x) <= 15.2 and half_w + 3 <= z <= half_w + 5.9 and y < 2.45:
                continue
            # The "fan in the stands" camera sits here, so nobody else does, or stands right in front of it.
            if y < 5 and any(
                math.hypot(x - cx, z - cz) < 0.8 or (0 < x - cx < 2.4 and abs(z - cz) < 0.5 + 0.35 * (x - cx) and y + 1.75 > 4.5) for cx, cz in cameras
            ):
                continue
            kept.append(
                struct.pack(
                    "<hhhhBBBB",
                    round(x * 100),
                    round((y + 0.35) * 100),
                    round(z * 100),
                    round(((math.degrees(yaw) + 180) % 360 - 180) * 100),
                    section,
                    min(255, row),
                    flags,
                    max(0, min(255, round(ao * 255))),
                )
            )
        sections = max(r[4] for r in self.rows) + 1
        with open(path, "wb") as f:
            f.write(struct.pack("<4sHHIHH", b"FSWS", 1, 0, len(kept), sections, 12) + b"".join(kept))
        away = sorted({r[4] for r in self.rows if r[6] & 0x10})
        return {"count": len(kept), "sections": sections, "away_sections": away}


def _spread(front, a, b, d):
    """Points along a row, with the metres walked to each."""
    s = front.cuts(a, b)
    p = np.array([front.at(v, d) for v in s])
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    return s, p, run


def _lift(p, y):
    return np.stack([p[:, 0], np.broadcast_to(y, len(p)), p[:, 1]], 1)


def tier(
    m: Mesh,
    front,
    rows: list[Row],
    blocks: list[Block],
    crowd: Crowd | None,
    *,
    seat: str | Callable[[int, int], str],
    tread="Concrete_Step",
    aisle="Aisle_Step",
    ways: list[Way] = (),
    index=0,
    ao: Callable[[float], float] = lambda k: 1.0,
    low=False,
    rise: Callable[[float], float] | None = None,
    pitch=SEAT,
    row0=0,
    skip_every=0,
    slide: Callable[[int, int], int] | None = None,
):
    """Lays the rows of one tier. `rise(s)` lifts whole rows by the place along the front.

    A picture of seats in several colours looks scattered when `slide(block, row)` moves it along by some seats.
    """
    lift = rise or (lambda s: 0.0)
    for i, r in enumerate(rows):
        k = i / max(1, len(rows) - 1)
        light = ao(k)
        for j, block in enumerate(blocks):
            a, b = block.side("a", r.d + r.go / 2), block.side("b", r.d + r.go / 2)
            pieces = [(a, b)]
            for w in ways:
                if w.first <= i <= w.last:
                    cut = []
                    w0, w1 = w.sides(front, r.d + r.go / 2)
                    for x0, x1 in pieces:
                        if w1 <= x0 or w0 >= x1:
                            cut.append((x0, x1))
                            continue
                        cut += [q for q in ((x0, w0), (w1, x1)) if q[1] - q[0] > 0.3]
                    pieces = cut
            name = block.seat or (seat(j, i) if callable(seat) else seat)
            for x0, x1 in pieces:
                if x1 - x0 < 0.3:
                    continue
                s, p0, run = _spread(front, x0, x1, r.d)
                if run[-1] < 0.8:
                    continue
                up = np.array([lift(v) for v in s])
                p1 = np.array([front.at(v, r.d + r.go * (0.5 if not low else 0.12)) for v in s])
                p2 = np.array([front.at(v, r.d + r.go * 0.9) for v in s])
                p3 = np.array([front.at(v, r.d + r.go) for v in s])
                mid = (p1 + p2) / 2
                walk = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(mid, axis=0), axis=1))])
                n = max(1, int(walk[-1] / pitch + 0.15))
                u = (walk / walk[-1] * n + (slide(j, i) if slide else 0)) / m.materials[name].get("seats", 8)
                foot = r.y + up + (0.0 if not low else 0.1)
                q, t, c = [], [], []
                for g in range(len(s) - 1):
                    q.append([(*_xz(p1[g], foot[g]),), (*_xz(p1[g + 1], foot[g + 1]),), (*_xz(p2[g + 1], r.y + up[g + 1] + 0.82),), (*_xz(p2[g], r.y + up[g] + 0.82),)])
                    t.append([(u[g], 1), (u[g + 1], 1), (u[g + 1], 0), (u[g], 0)])
                    c.append([light * 0.78, light * 0.78, light, light])
                m.quads(name, q, t, c)
                if not low:
                    m.grid(tread, [_lift(p0, r.y + up), _lift(p3, r.y + up)], shade=light * 0.8)
                if crowd is not None:
                    for g in range(n):
                        if skip_every and (g + i) % skip_every == 0:
                            continue
                        w = (g + 0.5) / n * walk[-1]
                        at = float(np.interp(w, walk, np.array(s)))
                        x, z = front.at(at, r.d + r.go * 0.62)
                        crowd.seat(x, r.y + lift(at), z, front.yaw(at), block.section, i + row0, index | block.away, light)
            # The aisle on this block's far side.
            if j + 1 < len(blocks):
                a1 = blocks[j + 1].side("a", r.d + r.go / 2)
                taken = any(w.first <= i <= w.last and b < w.s < a1 for w in ways)
                if block.steps and not block.steps(r.d + r.go / 2):
                    continue
                if 0.15 < a1 - b < 6 and (not low or i % 2 == 0) and not taken:
                    deep = r.go * (2 if low else 1)
                    high = r.rise * (2 if low else 1)
                    if low and i + 1 >= len(rows):
                        deep, high = r.go, r.rise
                    e0, e1 = front.at(b, r.d), front.at(a1, r.d)
                    e2, e3 = front.at(a1, r.d + deep), front.at(b, r.d + deep)
                    y0, y1 = r.y + lift(b), r.y + lift(a1)
                    m.quads(aisle, [[_xz(e0, y0), _xz(e1, y1), _xz(e2, y1 + high), _xz(e3, y0 + high)]], [[(0, 1), (1, 1), (1, 0), (0, 0)]], light)


def _xz(p, y):
    return float(p[0]), float(y), float(p[1])


def way_in(m: Mesh, front, rows: list[Row], w: Way, *, frame: str, dark="Void", inside="Concrete_Dark", lift=0.0, high=2.5, parapet=0.9, shade=1.0):
    """The walls, floor and doorway of a way in."""
    r0, r1 = rows[w.first], rows[w.last]
    y0 = r0.y + lift - 0.05
    d0, d1 = r0.d, r1.d + r1.go
    (a0, b0), (a, b) = w.sides(front, d0), w.sides(front, d1)
    p = lambda s, d, y: _xz(front.at(s, d), y)
    m.quad(inside, p(a0, d0, y0), p(b0, d0, y0), p(b, d1, y0), p(a, d1, y0), shade=0.8 * shade)
    door = min(high, r1.y + lift + r1.rise + parapet - y0)
    top = r1.y + lift + r1.rise + parapet
    for s0, s1, t in ((a0, a, 0.16), (b0, b, -0.16)):
        q = [p(s0, d0, y0), p(s1, d1, y0), p(s1, d1, top), p(s0, d0, r0.y + lift + parapet)]
        m.polygon(frame, q, shade=0.86 * shade)
        # A cap that catches the light, so the box reads from across the pitch.
        m.quad(frame, q[3], q[2], p(s1 + t, d1, top), p(s0 + t, d0, q[3][1]), shade=shade)
    m.quad(dark, p(a, d1 - 0.02, y0), p(b, d1 - 0.02, y0), p(b, d1 - 0.02, y0 + door), p(a, d1 - 0.02, y0 + door))
    if top - (y0 + door) > 0.05:
        m.quad(frame, p(a, d1 - 0.03, y0 + door), p(b, d1 - 0.03, y0 + door), p(b, d1 - 0.03, top), p(a, d1 - 0.03, top), shade=shade)
    m.quad(frame, p(a, d1 - 0.03, top), p(b, d1 - 0.03, top), p(b, d1 + 0.2, top), p(a, d1 + 0.2, top), shade=shade)


WAY_OUT = 2.85  # half the width of the players' way out, walls included


def way_out(front, rows: list[Row]) -> list[Way]:
    """The gap in the rows over the players' way out, for `tier`. The front line starts over there, in the middle of the main stand."""
    last = next(i for i, r in enumerate(rows) if r.y >= 3.3) - 1
    return [Way(0.0, WAY_OUT, 0, last), Way(front.length, WAY_OUT, 0, last)]


def players_way_out(m: Mesh, front, rows: list[Row], door: float, material: str, *, low=False, shade=1.0):
    """The way out itself: a cutting through the first rows, and a room under a flat deck where the players come from.

    The game puts its covered tunnel in here. That ends at most 17.2 m behind the touchline, so `door`, the depth
    behind the front line where the deck begins, has to be a little less than that. Otherwise its end stands among the fans.
    """
    z0 = float(front.at(0, 0)[1])
    top = next(r for r in rows if r.y >= 3.3)
    a, b, roof, high = WAY_OUT - 0.3, WAY_OUT, 3.0, top.y + 0.35
    z1, z2, end = z0 + door, z0 + top.d, z0 + door + 2.6
    row = lambda z: float(np.interp(z - z0, [r.d for r in rows], [r.y for r in rows]))
    cutting = [z0, *(z0 + r.d for r in rows if 0 < r.d < door - 0.2), z1]
    deck = [z1, *(z0 + r.d for r in rows if door + 0.2 < r.d < top.d - 0.2), z2]
    line = lambda x, zs, y: [(x, y(z) if callable(y) else y, z) for z in zs]
    wall = lambda z: row(z) + 0.6
    m.quad("Concrete_Dark", (-a, -0.04, end), (a, -0.04, end), (a, -0.04, z0 - 0.1), (-a, -0.04, z0 - 0.1), shade=0.75)
    for s in (-1, 1):
        m.grid(material, [line(s * a, cutting, -0.1), line(s * a, cutting, wall)], shade=0.75 * shade)
        m.grid(material, [line(s * a, cutting, wall), line(s * b, cutting, wall)], shade=shade)
        m.grid(material, [line(s * b, cutting, lambda z: row(z) - 0.5), line(s * b, cutting, wall)], shade=0.8 * shade)
        m.quad(material, (s * a, -0.1, z0), (s * b, -0.1, z0), (s * b, wall(z0), z0), (s * a, wall(z0), z0), shade=0.9 * shade)
        m.quad(material, (s * a, wall(z1), z1), (s * b, wall(z1), z1), (s * b, roof, z1), (s * a, roof, z1), shade=0.9 * shade)
        # The sides of the deck, with a low edge all round.
        m.grid(material, [line(s * b, deck, lambda z: row(z) - 0.5), line(s * b, deck, high)], shade=0.8 * shade)
        m.grid(material, [line(s * b, deck, high), line(s * (b - 0.2), deck, high)], shade=shade)
        m.grid(material, [line(s * (b - 0.2), deck, high), line(s * (b - 0.2), deck, top.y)], shade=0.7 * shade)
        m.quad("Concrete_Dark", (s * a, -0.1, z1), (s * a, -0.1, end), (s * a, roof, end), (s * a, roof, z1), shade=0.5)
        if not low:
            edge = [(s * (b - 0.1), y, z) for y in (high, top.y + 1.05) for z in (z1 + 0.1, z2)]
            m.beam("Rail", edge[2], edge[3], 0.045, 4)
            for k in range(5):
                z = z1 + 0.1 + (z2 - z1 - 0.1) * k / 4
                m.beam("Rail", (s * (b - 0.1), high, z), (s * (b - 0.1), top.y + 1.05, z), 0.035, 4)
    m.quad(material, (-b, roof, z1), (b, roof, z1), (b, high, z1), (-b, high, z1), shade=0.95 * shade)
    m.quad(material, (-b, high, z1), (b, high, z1), (b, high, z1 + 0.2), (-b, high, z1 + 0.2), shade=shade)
    m.quad(material, (-b, top.y, z1 + 0.2), (b, top.y, z1 + 0.2), (b, high, z1 + 0.2), (-b, high, z1 + 0.2), shade=0.7 * shade)
    m.quad("Concrete_Light", (-b, top.y, z1), (b, top.y, z1), (b, top.y, z2 + 0.02), (-b, top.y, z2 + 0.02), shade=0.8 * shade)
    m.quad("Concrete_Dark", (-a, roof, z1), (a, roof, z1), (a, roof, end), (-a, roof, end), shade=0.45)
    m.quad("Void", (-a, -0.1, end), (a, -0.1, end), (a, roof, end), (-a, roof, end))
    if not low:
        m.beam("Rail", (0.1 - b, top.y + 1.05, z1 + 0.1), (b - 0.1, top.y + 1.05, z1 + 0.1), 0.045, 4)


def flank(m: Mesh, front, rows: list[Row], side: Callable[[float], float] | float, material: str, *, y0=0.0, parapet=1.0, shade=1.0, lift=0.0, every=1):
    """The side wall of a tier, following its rows."""
    at = side if callable(side) else (lambda d: side)
    q, t = [], []
    tu, tv = m.tile(material)
    for i in range(0, len(rows), every):
        r = rows[i]
        last = rows[min(i + every, len(rows)) - 1]
        d1 = last.d + last.go
        a, b = front.at(at(r.d), r.d), front.at(at(d1), d1)
        ya, yb = r.y + parapet + lift, last.y + last.rise + parapet + lift
        base = y0(r.d) if callable(y0) else y0
        base1 = y0(d1) if callable(y0) else y0
        q.append([_xz(a, base), _xz(b, base1), _xz(b, yb), _xz(a, ya)])
        t.append([(r.d / tu, -base / tv), (d1 / tu, -base1 / tv), (d1 / tu, -yb / tv), (r.d / tu, -ya / tv)])
    m.quads(material, q, t, shade)


def band(m: Mesh, front, a: float, b: float, d0: float, y0: float, d1: float, y1: float, material: str, *, shade=1.0, uv=None, lift=None):
    """A sheet along the front line between two (depth, height) lines: fascias, soffits, walkways."""
    s = front.cuts(a, b)
    up = np.array([lift(v) for v in s]) if lift else np.zeros(len(s))
    p0 = np.array([front.at(v, d0) for v in s])
    p1 = np.array([front.at(v, d1) for v in s])
    if uv is not None:
        # `uv` repeats across the whole band, one picture high.
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p0, axis=0), axis=1))])
        u = run / run[-1] * uv
        uv = [np.stack([u, np.ones(len(s))], 1), np.stack([u, np.zeros(len(s))], 1)]
    m.grid(material, [_lift(p0, y0 + up), _lift(p1, y1 + up)], uv=uv, shade=shade)


def lettering(m: Mesh, front, rows: list[Row], a, b, first: int, last: int, node: str, material="Seats_Letters", aisles=(), half=0.7, rise=None, low=False, onto=None, reach=None):
    """A clear patch over seat backs, for the game to paint a word on. The picture covers the patch once.

    `onto(point)` gives another place on the picture, for words that run over several tiers.
    `reach(row)` limits how far along the front a row goes.
    """
    keep = m.node
    m.at(node)
    lift = rise or (lambda s: 0.0)
    n = last - first + 1
    spans, at = [], a
    for s in sorted(aisles):
        if a < s < b:
            spans.append((at, s - half))
            at = s + half
    spans.append((at, b))
    q, t = [], []
    base = 0.0 if not low else 0.1
    for i in range(first, last + 1):
        r = rows[i]
        lo, hi = r.d + r.go * (0.5 if not low else 0.12) - 0.05, r.d + r.go * 0.9 - 0.05
        v1, v0 = 1 - (i - first) / n, 1 - (i - first + 1) / n
        for x0, x1 in spans:
            if reach:
                x0, x1 = max(x0, -reach(r)), min(x1, reach(r))
                if x1 - x0 < 0.3:
                    continue
            s = front.cuts(x0, x1)
            for s0, s1 in zip(s[:-1], s[1:]):
                u0, u1 = (s0 - a) / (b - a), (s1 - a) / (b - a)
                q.append(
                    [
                        _xz(front.at(s0, lo), r.y + lift(s0) + base),
                        _xz(front.at(s1, lo), r.y + lift(s1) + base),
                        _xz(front.at(s1, hi), r.y + lift(s1) + 0.83),
                        _xz(front.at(s0, hi), r.y + lift(s0) + 0.83),
                    ]
                )
                t.append([onto(c) for c in q[-1]] if onto else [(u0, v1), (u1, v1), (u1, v0), (u0, v0)])
    m.quads(material, q, t)
    m.at(keep)
    return n


def lattice(m: Mesh, material: str, a, b, high: float, *, wide=0.0, bays=8, r=0.12, web=0.07, sides=4, across=None, ends=True):
    """A truss between a and b (its lower line), with chords, posts and zigzag. `wide` makes it a box."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    axis = (b - a) / np.linalg.norm(b - a)
    if across is None:
        across = np.cross(axis, (0, 1, 0))
        across /= max(np.linalg.norm(across), 1e-9)
    across = np.asarray(across, float)
    up = np.array([0, high, 0])
    faces = [across * wide / 2, -across * wide / 2] if wide else [np.zeros(3)]
    for f in faces:
        m.beam(material, a + f, b + f, r, sides)
        m.beam(material, a + f + up, b + f + up, r, sides)
        for i in range(bays):
            p, q = a + (b - a) * i / bays + f, a + (b - a) * (i + 1) / bays + f
            if i % 2 == 0:
                m.beam(material, p, q + up, web, 3)
            else:
                m.beam(material, p + up, q, web, 3)
            if i or ends:
                m.beam(material, p, p + up, web, 3)
        if ends:
            m.beam(material, b + f, b + f + up, web, 3)
    if wide:
        for i in range(bays + 1):
            p = a + (b - a) * i / bays
            for h in (np.zeros(3), up):
                m.beam(material, p + faces[0] + h, p + faces[1] + h, web, 3)


def pitch_boards(m: Mesh, name: str, path, height=0.92, y=0.02, repeat=1):
    """An advertising board that the game paints. Its picture runs `repeat` times along it."""
    keep = m.node
    m.at(f"Hook_LED_{name}")
    path = np.asarray(path, float)
    seg = np.linalg.norm(np.diff(path, axis=0), axis=1)
    run = np.concatenate([[0], np.cumsum(seg)]) / seg.sum() * repeat
    q, t = [], []
    for i in range(len(path) - 1):
        (x0, z0), (x1, z1) = path[i], path[i + 1]
        q.append([(x0, y, z0), (x1, y, z1), (x1, y + height, z1), (x0, y + height, z0)])
        t.append([(run[i], 1), (run[i + 1], 1), (run[i + 1], 0), (run[i], 0)])
    m.quads("LED_Perimeter", q, t)
    m.at(keep)


def screen(m: Mesh, name: str, a, b, c, d):
    """A scoreboard the game draws on: bottom left, bottom right, top right, top left."""
    keep = m.node
    m.at(f"Hook_Scoreboard_{name}")
    m.quads("Scoreboard_Screen", [[a, b, c, d]], [[(0, 1), (1, 1), (1, 0), (0, 0)]])
    m.at(keep)
