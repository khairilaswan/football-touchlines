"""Cuts the skin of a car into panels, glass and openings, and finds places on it."""

from __future__ import annotations

from collections.abc import Callable

import numpy as np

from .form import gradient, net, settle
from .mesh import Sheet, loops, pick, strip


def near_zero(v):
    return np.where(np.abs(v) < 1e-7, 1e-7, v)


def split_edges(p, t, edges, fresh):
    """Put a point on each of these edges. `edges` are sorted pairs, `fresh` the new points."""
    n = len(p)
    code = edges[:, 0].astype(np.int64) * n + edges[:, 1]
    order = np.argsort(code)
    code = code[order]
    e = np.sort(np.stack([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]], 1), -1)
    own = e[..., 0].astype(np.int64) * n + e[..., 1]
    at = np.clip(np.searchsorted(code, own), 0, len(code) - 1)
    hit = code[at] == own
    index = np.where(hit, n + order[at], -1)
    p = np.vstack([p, fresh])
    count = hit.sum(1)
    out, origin = [t[count == 0]], [np.flatnonzero(count == 0)]
    put = lambda who, *tris: (out.extend(np.stack(x, 1) for x in tris), origin.extend([who] * len(tris)))
    for k in range(3):
        m = np.flatnonzero((count == 1) & hit[:, k])
        u, v, w, x = t[m, k], t[m, (k + 1) % 3], t[m, (k + 2) % 3], index[m, k]
        put(m, (u, x, w), (x, v, w))
        m = np.flatnonzero((count == 2) & ~hit[:, k])
        u, v, w, x, y = t[m, k], t[m, (k + 1) % 3], t[m, (k + 2) % 3], index[m, (k + 1) % 3], index[m, (k + 2) % 3]
        # The shorter way across the rest
        short = np.linalg.norm(p[u] - p[x], axis=1) <= np.linalg.norm(p[v] - p[y], axis=1)
        put(m[short], (u[short], v[short], x[short]), (u[short], x[short], y[short]), (x[short], w[short], y[short]))
        s = ~short
        put(m[s], (u[s], v[s], y[s]), (v[s], x[s], y[s]), (x[s], w[s], y[s]))
    m = np.flatnonzero(count == 3)
    a, b, c = t[m].T
    x, y, z = index[m].T
    put(m, (a, x, z), (x, b, y), (z, y, c), (x, y, z))
    return p, np.concatenate(out), np.concatenate(origin)


def edges_of(t):
    e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1).astype(np.int64)
    n = int(e.max()) + 1 if len(e) else 1
    code = np.unique(e[:, 0] * n + e[:, 1])
    return np.stack([code // n, code % n], 1)


def split_some(p, t, mask, edges, fresh):
    """The same as `split_edges`, when only the triangles of `mask` have such edges."""
    p, new, origin = split_edges(p, t[mask], edges, fresh)
    which = np.flatnonzero(mask)
    return p, np.concatenate([t[~mask], new]), np.concatenate([np.flatnonzero(~mask), which[origin]])


def refine(p, t, close: Callable, size, surface=None, rounds=2):
    """Smaller triangles where `close(points)` is true, down to edges of `size` metres."""
    for _ in range(rounds):
        mask = close(p)
        e = edges_of(t[mask[t].any(1)])
        e = e[mask[e].any(1)]
        e = e[np.linalg.norm(p[e[:, 0]] - p[e[:, 1]], axis=1) > size]
        if not len(e):
            break
        mid = (p[e[:, 0]] + p[e[:, 1]]) / 2
        p, t, _ = split_some(p, t, mask[t].any(1), e, settle(surface, mid, 2) if surface else mid)
    return p, t


def cut(p, t, f, surface=None, snap=0.12):
    """Split triangles along the line where `f` is zero. Returns points, triangles and on which side each lies.

    A point that is almost on the line moves onto it, so that no splinters are left."""
    value = near_zero(f(p))

    def mixed():
        v = value[t]
        return (v > 0).any(1) & (v < 0).any(1)

    def places(e):
        a, b = e.T
        low, high = np.zeros(len(a)), np.ones(len(a))
        side = value[a] > 0
        va, vb = value[a].copy(), value[b].copy()
        share = va / (va - vb)
        for _ in range(6):
            v = near_zero(f(p[a] + (p[b] - p[a]) * share[:, None]))
            same = (v > 0) == side
            low, va = np.where(same, share, low), np.where(same, v, va)
            high, vb = np.where(same, high, share), np.where(same, vb, v)
            share = low + (high - low) * np.clip(va / (va - vb), 0.03, 0.97)
        return share

    some = mixed()
    if some.any():
        e = edges_of(t[some])
        e = e[value[e[:, 0]] * value[e[:, 1]] < 0]
        share = places(e)
        # Pull the nearest points onto the line
        who = np.concatenate([e[share < snap, 0], e[share > 1 - snap, 1]])
        if len(who):
            p = p.copy()
            other = np.concatenate([share[share < snap], 1 - share[share > 1 - snap]])
            to = np.concatenate([e[share < snap, 1], e[share > 1 - snap, 0]])
            order = np.argsort(-other)
            m, first = np.unique(who[order][::-1], return_index=True)
            k = order[::-1][first]
            p[m] = p[m] + (p[to[k]] - p[m]) * other[k][:, None]
            if surface is not None:
                p[m] = settle(surface, p[m], 1)
            value[m] = 0
            some = mixed()
        if some.any():
            e = edges_of(t[some])
            e = e[value[e[:, 0]] * value[e[:, 1]] < 0]
            share = places(e)
            fresh = p[e[:, 0]] + (p[e[:, 1]] - p[e[:, 0]]) * share[:, None]
            if surface is not None:
                fresh = settle(surface, fresh, 1)
            p, t, _ = split_some(p, t, some, e, fresh)
            value = np.concatenate([value, np.zeros(len(fresh))])
    v = value[t]
    return p, t, v[np.arange(len(t)), np.abs(v).argmax(1)]


class Shell:
    """The skin of a car with lines on it. `cuts` are functions of points that are below zero inside their part, `parts` says
    which part each place belongs to, and the first that fits wins. Between two parts of `joints` a gap stays open."""

    def __init__(self, skin, low, high, cuts, parts, joints, h=0.010, fine=0.0045, gap=0.0019, roll=0.0022):
        self.skin, self.cuts, self.names, self.joints = skin, cuts, parts, joints
        self.low, self.high, self.h, self.fine, self.gap, self.roll = low, high, h, fine, gap, roll

    def whole(self):
        p, t = net(self.skin, self.low, self.high, self.h)
        p, t, v = cut(p, t, lambda q: q[:, 0], self.skin)
        on = np.abs(p[:, 0]) < 1e-5
        p[on, 0] = 0
        return p, t[v > 0]

    def names_of(self, inside, count):
        name = np.full(count, "", dtype="U20")
        for label, test in self.names:
            mask = test(inside)
            name[(name == "") & mask] = label
        return name

    def panels(self):
        """Every part as a sheet of its own, for the left half of the car."""
        p, t = self.whole()
        shrink = self.gap + self.roll
        lines = [(f, o) for name, f in self.cuts.items() for o in ((-shrink, shrink) if name in self.joints else (0.0,))]
        width = self.h * 0.75

        def close(q):
            mask = np.zeros(len(q), bool)
            for f in self.cuts.values():
                left = ~mask
                mask[left] = np.abs(f(q[left])) < width
            return mask

        p, t = refine(p, t, close, self.fine * 1.5, self.skin)
        for f, o in lines:
            p, t, _ = cut(p, t, lambda q, f=f, o=o: f(q) - o, self.skin)
        middle = p[t].mean(1)
        value = {name: f(middle) for name, f in self.cuts.items()}
        inside = {name: v < 0 for name, v in value.items()}
        name = self.names_of(inside, len(t))
        open_ = np.zeros(len(t), bool)
        for joint in self.joints:
            near = np.abs(value[joint]) < shrink
            other = self.names_of({**inside, joint: ~inside[joint]}, len(t))
            open_ |= near & (other != name)
        n = gradient(self.skin, p)
        found = {str(k): pick(p, n, t, (name == k) & ~open_) for k in np.unique(name) if k not in ("gone", "")}
        found["all"] = pick(p, n, t, (name != "gone") & (name != ""))
        return found


def strike(f, start, way, far=3.0, steps=160):
    """Where rays from outside first meet a solid."""
    start, way = np.atleast_2d(np.asarray(start, float)), np.atleast_2d(np.asarray(way, float))
    way = np.broadcast_to(way / np.linalg.norm(way, axis=1, keepdims=True), start.shape)
    at = np.linspace(0, far, steps)
    value = np.stack([f(start + way * t) for t in at], 1)
    first = np.maximum((value < 0).argmax(1), 1)
    low, high = at[first - 1], at[first]
    for _ in range(26):
        mid = (low + high) / 2
        inside = f(start + way * mid[:, None]) < 0
        low, high = np.where(inside, low, mid), np.where(inside, mid, high)
    return start + way * low[:, None]


class Places:
    """Points on the skin, by how one looks at it."""

    def __init__(self, skin, front=2.3, back=2.3):
        self.skin, self.f, self.b = skin, front, back

    def facing(self, p):
        return gradient(self.skin, np.atleast_2d(p))

    def front(self, x, y):
        x, y = np.broadcast_arrays(np.atleast_1d(np.asarray(x, float)), np.asarray(y, float))
        return strike(self.skin, np.column_stack([x, y, np.full(len(x), 3.2)]), [[0, 0, -1]])

    def back(self, x, y):
        x, y = np.broadcast_arrays(np.atleast_1d(np.asarray(x, float)), np.asarray(y, float))
        return strike(self.skin, np.column_stack([x, y, np.full(len(x), -3.2)]), [[0, 0, 1]])

    def side(self, z, y):
        z, y = np.broadcast_arrays(np.atleast_1d(np.asarray(z, float)), np.asarray(y, float))
        return strike(self.skin, np.column_stack([np.full(len(z), 1.6), y, z]), [[-1, 0, 0]], 1.8)

    def top(self, x, z):
        x, z = np.broadcast_arrays(np.atleast_1d(np.asarray(x, float)), np.asarray(z, float))
        return strike(self.skin, np.column_stack([x, np.full(len(x), 2.0), z]), [[0, -1, 0]], 1.9)

    # A lamp runs round a corner. These say how far round, and how high.
    def s_front(self, p):
        return np.stack([np.abs(p[:, 0]) + np.maximum(self.f - p[:, 2], -1), p[:, 1]], 1)

    def s_back(self, p):
        return np.stack([np.abs(p[:, 0]) + np.maximum(self.b + p[:, 2], -1), p[:, 1]], 1)

    def corner(self, s, y, back=False):
        """The points that lie `s` round the corner at the height `y`."""
        s, y = np.broadcast_arrays(np.atleast_1d(np.asarray(s, float)), np.asarray(y, float))
        e = -1 if back else 1
        ref = self.b if back else self.f
        # Along this line x - s stays ref - z
        x = np.linspace(-0.05, 1.05, 420)
        p = np.stack([np.repeat(x[None], len(s), 0), np.repeat(y[:, None], 420, 1), e * (ref + x[None] - s[:, None])], -1)
        v = self.skin(p.reshape(-1, 3)).reshape(len(s), 420)
        flip = (v[:, :-1] < 0) != (v[:, 1:] < 0)
        k = 418 - flip[:, ::-1].argmax(1)
        i = np.arange(len(s))
        f = (v[i, k] / (v[i, k] - v[i, k + 1]))[:, None]
        return settle(self.skin, p[i, k] + (p[i, k + 1] - p[i, k]) * f, 2)


def rail(side, rest, z, low, high, steps=1500):
    """Where the side of the cabin meets the roof and the screens: the height and the half width for each place along the car.

    `side(y, z)` is half the width, and `rest(ax, y, z)` is below zero under the roof and behind the screens."""
    y = np.linspace(low, high, steps)
    zz, yy = np.meshgrid(z, y, indexing="ij")
    ax = side(yy, zz)
    over = rest(ax, yy, zz) > 0
    first = np.where(over.any(1), over.argmax(1), steps - 1)
    return y[first], ax[np.arange(len(z)), first]


def rings(sheet, least=0.10):
    """The open edges of a sheet, longest first, as rings of points and the directions they face."""
    found = [(sheet.p[r], sheet.n[r]) for r in loops(sheet.t)]
    size = lambda q: np.linalg.norm(np.roll(q[0], -1, 0) - q[0], axis=1).sum()
    return sorted((q for q in found if size(q) > least), key=size, reverse=True)


def evenly(path, step, closed=False, other=None):
    """The same line with points `step` metres apart."""
    path = np.asarray(path, float)
    q = np.vstack([path, path[:1]]) if closed else path
    d = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))])
    ok = np.concatenate([[True], np.diff(d) > 1e-9])
    n = max(3, int(round(d[-1] / step)))
    at = np.linspace(0, d[-1], n + 1)[: -1 if closed else None]
    read = lambda v: np.stack([np.interp(at, d[ok], v[ok, k]) for k in range(v.shape[1])], 1)
    if other is None:
        return read(q)
    o = np.vstack([other, other[:1]]) if closed else other
    return read(q), read(o)


def half_ring(ring):
    """A ring that touches the middle of the car becomes a line from the middle to the middle."""
    on = ring[:, 0] < 0.004
    if not on.any():
        return ring, True
    first = np.flatnonzero(on & ~np.roll(on, -1))[0]
    line = np.roll(ring, -first, 0)
    line = line[: np.flatnonzero(line[1:, 0] < 0.004)[0] + 2].copy()
    line[[0, -1], 0] = 0
    return line, False


def turned_to(s, way):
    """Make sure that a sheet faces one way, or the way of each of its points."""
    good = np.einsum("ij,ij->i", s.n, np.broadcast_to(np.asarray(way, float), s.p.shape)).mean()
    return s if good > 0 else s.turned()


def wall(rows, closed, inward=None, angle=50):
    """A sheet through rows of points that faces the middle of its first row."""
    rows = np.asarray(rows)
    s = strip(rows, closed, angle)
    centre = rows[0].mean(0) if inward is None else np.asarray(inward)
    return turned_to(s, centre - s.p)


not_middle = lambda p: p[:, 0] > 1e-5


def offset(sheet: Sheet, by):
    """The same sheet, `by` metres further out."""
    return Sheet(sheet.p + sheet.n * by, sheet.n, sheet.t, sheet.uv)
