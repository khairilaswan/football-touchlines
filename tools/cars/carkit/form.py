"""Lines and faces that bend evenly, and the net of triangles over them.

Everything here is smooth at least up to how fast it bends. The eye follows a reflection over a car, and it sees every
place where that changes at once, so there are no clips, no absolute values and no joints in a body made of these."""

from __future__ import annotations

from functools import lru_cache
from math import comb

import numpy as np

STEP = 0.001


def _ramp(x, h):
    """max(x, 0), rounded over 2h to both sides."""
    out = np.where(x >= 2 * h, x, 0.0)
    near = np.abs(x) < 2 * h
    if near.any():
        q, r = x[near], np.broadcast_to(h, x.shape)[near] if np.ndim(h) else h
        total = 0.0
        for k in range(5):
            total = total + (-1) ** k * comb(4, k) * np.maximum(q / r + 2 - k, 0) ** 5
        out[near] = total * r / 120
    return out


class Flow:
    """A line through a few (at, value) marks, drawn with a soft hand: straight between them and rounded at each.

    `soft` is the length over which a corner is rounded, and a mark can bring its own as a third number. Without one, each
    corner takes twice the way between its neighbours, which makes the whole line bend as evenly as it can."""

    def __init__(self, marks, soft=None):
        rows = sorted((m[0], m[1], m[2] if len(m) > 2 else soft or 0) for m in marks)
        at, value, wide = np.array(rows, float).T
        gap = np.diff(at)
        even = 2 * (np.r_[gap[0], gap] + np.r_[gap, gap[-1]])
        wide = np.where(wide > 0, wide, even)
        self.marks = at, value
        slope = np.diff(value) / np.diff(at)
        low, high = at[0] - wide.max() - 0.3, at[-1] + wide.max() + 0.3
        x = np.arange(low, high + STEP, STEP)
        y = value[0] + slope[0] * (x - at[0])
        for a, turn, w in zip(at[1:-1], np.diff(slope), wide[1:-1]):
            y = y + turn * _ramp(x - a, w / 4)
        self.low, self.y = low, y
        self.slope = np.gradient(y, STEP)

    def __call__(self, t):
        t = np.asarray(t, float)
        u = (t - self.low) / STEP
        i = np.clip(np.floor(u).astype(np.int64), 0, len(self.y) - 2)
        f = u - i
        a, b, da, db = self.y[i], self.y[i + 1], self.slope[i] * STEP, self.slope[i + 1] * STEP
        # Past the ends it goes on straight
        g = np.clip(f, 0, 1)
        inside = ((2 * g - 3) * g * g + 1) * a + ((g - 2) * g + 1) * g * da + (3 - 2 * g) * g * g * b + (g - 1) * g * g * db
        return inside + np.minimum(f, 0) * da + np.maximum(f - 1, 0) * db


@lru_cache(4096)
def flow(*marks, soft=None):
    """See `Flow`. The same marks give the same line."""
    return Flow(marks, soft)


def _read(line, t):
    return line(t) if callable(line) else float(line)


def across(at, along, lines):
    """A face drawn by lines that run along the car: a section through them, straight from line to line and rounded at each.

    Each line is (where, how far, soft): `where` and `how far` are numbers or functions of `along`. Without `soft` the
    section bends evenly there."""
    where = [_read(w, along) for w, _, _ in lines]
    value = [_read(v, along) for _, v, _ in lines]
    slope = [(value[k + 1] - value[k]) / (where[k + 1] - where[k]) for k in range(len(lines) - 1)]
    out = value[0] + slope[0] * (at - where[0])
    for k in range(1, len(lines) - 1):
        soft = (2 * (where[k + 1] - where[k - 1]) if lines[k][2] is None else _read(lines[k][2], along)) / 4
        out = out + (slope[k] - slope[k - 1]) * _ramp(at - where[k], soft)
    return out


def soft_abs(x, r):
    """The distance from 0, round within `r`."""
    return np.sqrt(x * x + r * r) - r


def step(x, a=0.0, b=1.0):
    """From 0 at `a` to 1 at `b`, without a corner."""
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * t * (t * (6 * t - 15) + 10)


def bump(x, wide):
    return np.exp(-((x / wide) ** 2))


def smax(a, b, k):
    """The larger of both with a soft change `k` metres wide: two solids that cut each other get a rounded edge."""
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.maximum(a, b) + h * h * h * k / 6


def smin(a, b, k):
    return -smax(-a, -b, k)


def length(*parts):
    return np.sqrt(sum(p * p for p in parts) + 1e-18)


def rbox(x, y, z, hx, hy, hz, r):
    """Distance to a box around the origin with rounded edges."""
    qx, qy, qz = np.abs(x) - hx + r, np.abs(y) - hy + r, np.abs(z) - hz + r
    return length(np.maximum(qx, 0), np.maximum(qy, 0), np.maximum(qz, 0)) + np.minimum(np.maximum(np.maximum(qx, qy), qz), 0) - r


def rrect(x, y, hx, hy, r):
    qx, qy = np.abs(x) - hx + r, np.abs(y) - hy + r
    return length(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r


def gradient(f, p, step_=2e-4):
    """The way the surface faces at each point."""
    out = np.empty_like(p)
    for axis in range(3):
        d = np.zeros(3)
        d[axis] = step_
        out[:, axis] = f(p + d) - f(p - d)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


def settle(f, p, rounds=4, step_=2e-4, limit=0.02):
    """Move points onto the surface."""
    for _ in range(rounds):
        value = f(p)
        slope = np.stack([(f(p + d) - f(p - d)) / (2 * step_) for d in np.eye(3) * step_], 1)
        square = np.maximum((slope * slope).sum(1), 1e-6)
        p = p - np.clip(value / square, -limit, limit)[:, None] * slope
    return p


def net(f, low, high, h, rounds=4):
    """The surface where `f` is zero as an even net: one point in each cell of `h` metres that it runs through."""
    low, high = np.asarray(low, float), np.asarray(high, float)
    count = np.ceil((high - low) / h).astype(int) + 1
    block = 10
    starts = np.stack(np.meshgrid(*[np.arange(0, c, block) for c in count], indexing="ij"), -1).reshape(-1, 3)
    middle = low + (starts + block / 2) * h
    far = f(middle)
    e = 0.02
    steep = np.sqrt(sum(((f(middle + d) - f(middle - d)) / (2 * e)) ** 2 for d in np.eye(3) * e))
    close = np.abs(far) < (block * h * 0.95 + 0.006) * np.maximum(steep, 1) * 1.15
    volume = np.empty(count, np.float32)
    for start, value in zip(starts[~close], far[~close]):
        volume[tuple(slice(s, s + block) for s in start)] = value
    cell = np.stack(np.meshgrid(*[np.arange(block)] * 3, indexing="ij"), -1).reshape(-1, 3)
    near = starts[close]
    for i in range(0, len(near), 500):
        at = (near[i : i + 500][:, None] + cell[None]).reshape(-1, 3)
        at = at[(at < count).all(1)]
        volume[at[:, 0], at[:, 1], at[:, 2]] = f(low + at * h)
    inside = volume < 0
    # Cells with corners on both sides
    total = np.zeros(count - 1, np.int8)
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                total += inside[dx : count[0] - 1 + dx, dy : count[1] - 1 + dy, dz : count[2] - 1 + dz]
    at = np.argwhere((total > 0) & (total < 8))
    if not len(at):
        return np.zeros((0, 3)), np.zeros((0, 3), np.int64)
    number = np.full(count - 1, -1, np.int32)
    number[tuple(at.T)] = np.arange(len(at))
    # The mean of the places where its edges are cut
    spot, hits = np.zeros((len(at), 3)), np.zeros(len(at))
    corner = lambda o: volume[at[:, 0] + o[0], at[:, 1] + o[1], at[:, 2] + o[2]].astype(float)
    for axis in range(3):
        u, v = [k for k in range(3) if k != axis]
        for a in (0, 1):
            for b in (0, 1):
                o = [0, 0, 0]
                o[u], o[v] = a, b
                start = corner(o)
                o[axis] = 1
                end = corner(o)
                cut = (start < 0) != (end < 0)
                share = np.where(cut, start / np.where(cut, start - end, 1), 0)
                q = np.zeros((len(at), 3))
                q[:, u], q[:, v], q[:, axis] = a, b, share
                spot += q * cut[:, None]
                hits += cut
    p = low + (at + spot / hits[:, None]) * h
    quads = []
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        a = [slice(None)] * 3
        b = [slice(None)] * 3
        a[axis], b[axis] = slice(0, -1), slice(1, None)
        change = inside[tuple(a)] != inside[tuple(b)]
        e_ = np.argwhere(change)
        ok = (e_[:, u] > 0) & (e_[:, v] > 0) & (e_[:, u] < count[u] - 1) & (e_[:, v] < count[v] - 1)
        e_ = e_[ok]
        out = inside[tuple(e_.T)]  # goes from inside to outside along the axis
        ring = []
        for du, dv in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
            c = e_.copy()
            c[:, u] += du
            c[:, v] += dv
            ring.append(number[tuple(c.T)])
        ring = np.stack(ring, 1)
        ring[~out] = ring[~out][:, ::-1]
        quads.append(ring)
    quads = np.concatenate(quads)
    p = settle(f, p, rounds, limit=h * 0.7)
    # Cut each cell along its shorter way
    d0 = np.linalg.norm(p[quads[:, 0]] - p[quads[:, 2]], axis=1)
    d1 = np.linalg.norm(p[quads[:, 1]] - p[quads[:, 3]], axis=1)
    a, b, c, d = quads.T
    first = d0 <= d1
    t = np.concatenate([np.stack([a, b, c], 1)[first], np.stack([a, c, d], 1)[first], np.stack([a, b, d], 1)[~first], np.stack([b, c, d], 1)[~first]])
    return p, t.astype(np.int64)
