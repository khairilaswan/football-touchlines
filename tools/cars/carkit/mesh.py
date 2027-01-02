"""Triangles: from a function, cut along lines, with rolled edges, and the plain shapes that fill in the rest."""

from __future__ import annotations

from dataclasses import dataclass, field

import numpy as np
from skimage.measure import marching_cubes

from .field import gradient, settle
from .kernel import thin


@dataclass
class Sheet:
    """Points, the way each faces, and triangles."""

    p: np.ndarray
    n: np.ndarray
    t: np.ndarray
    uv: np.ndarray | None = None

    def moved(self, offset=(0, 0, 0), turn=None, scale=1.0):
        p, n = self.p * scale, self.n
        if turn is not None:
            p, n = p @ np.asarray(turn).T, n @ np.asarray(turn).T
        return Sheet(p + np.asarray(offset), n, self.t, self.uv)

    def mirrored(self):
        flip = np.array([-1, 1, 1])
        return Sheet(self.p * flip, self.n * flip, self.t[:, ::-1], self.uv)

    def both(self):
        return join([self, self.mirrored()])

    def turned(self):
        """Inside out."""
        return Sheet(self.p, -self.n, self.t[:, ::-1], self.uv)


def join(sheets):
    sheets = [s for s in sheets if s is not None and len(s.t)]
    base = np.cumsum([0] + [len(s.p) for s in sheets[:-1]])
    uv = np.concatenate([s.uv if s.uv is not None else np.zeros((len(s.p), 2)) for s in sheets]) if any(s.uv is not None for s in sheets) else None
    return Sheet(np.concatenate([s.p for s in sheets]), np.concatenate([s.n for s in sheets]), np.concatenate([s.t + b for s, b in zip(sheets, base)]), uv)


def rotation(axis, angle):
    a = np.asarray(axis, float)
    a = a / np.linalg.norm(a)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


# ------------------------------------------------------------ out of a function


def solid(f, low, high, h, error=2e-4, reach=0.06, bend=0.9, rounds=4):
    """The surface where `f` is zero, thinned out. `h` is the size of the cells."""
    p, t = raw(f, low, high, h, rounds)
    s = outward(Sheet(p, gradient(f, p), t))
    return Sheet(*thin(s.p, s.n, s.t, error, reach, bend)) if error else s


def raw(f, low, high, h, rounds=4):
    low, high = np.asarray(low, float), np.asarray(high, float)
    count = np.ceil((high - low) / h).astype(int) + 1
    block = 12
    volume = np.empty(count, np.float32)
    starts = np.stack(np.meshgrid(*[np.arange(0, c, block) for c in count], indexing="ij"), -1).reshape(-1, 3)
    middle = low + (starts + block / 2) * h
    far = f(middle)
    close = np.abs(far) < block * h * 1.25 + 0.01
    for start, value in zip(starts[~close], far[~close]):
        volume[tuple(slice(s, s + block) for s in start)] = value
    cell = np.stack(np.meshgrid(*[np.arange(block)] * 3, indexing="ij"), -1).reshape(-1, 3)
    near = starts[close]
    for i in range(0, len(near), 400):
        some = near[i : i + 400]
        at = (some[:, None] + cell[None]).reshape(-1, 3)
        ok = (at < count).all(1)
        at = at[ok]
        volume[at[:, 0], at[:, 1], at[:, 2]] = f(low + at * h)
    # A hair off zero, so that no corner of a cell lies on the surface
    volume[np.abs(volume) < 1e-7] = 1e-7
    p, t, _, _ = marching_cubes(volume, 0, spacing=(h,) * 3)
    p = settle(f, p.astype(float) + low, rounds)
    # Marching cubes winds towards lower values. Faces here point out.
    return weld(p, t.astype(np.int64), h * 0.02)


def weld(p, t, near):
    key = np.round(p / near).astype(np.int64)
    _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
    t = back.ravel()[t]
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 2] != t[:, 0])]
    return p[first], t


def outward(sheet: Sheet):
    """Turn triangles so that they agree with the directions of their points."""
    a, b, c = (sheet.p[sheet.t[:, k]] for k in range(3))
    wrong = (np.cross(b - a, c - a) * sheet.n[sheet.t].sum(1)).sum(1) < 0
    t = sheet.t.copy()
    t[wrong] = t[wrong][:, ::-1]
    return Sheet(sheet.p, sheet.n, t, sheet.uv)


# ------------------------------------------------------------ cutting


def cut(p, t, f, surface=None):
    """Split triangles along the line where `f` is zero. Returns points, triangles and the value of `f` per triangle."""
    value = f(p)
    value = np.where(np.abs(value) < 1e-6, 1e-6, value)
    side = value > 0
    mixed = side[t].any(1) & ~side[t].all(1)
    keep, todo = t[~mixed], t[mixed]
    if not len(todo):
        return p, t, value[t].mean(1)
    edges = np.sort(np.concatenate([todo[:, [0, 1]], todo[:, [1, 2]], todo[:, [2, 0]]]), 1)
    edges = np.unique(edges[side[edges[:, 0]] != side[edges[:, 1]]], axis=0)
    a, b = edges.T
    low, high = np.zeros(len(a)), np.ones(len(a))
    share = value[a] / (value[a] - value[b])
    best, off = share, np.full(len(a), np.inf)
    for _ in range(5):
        at = p[a] + (p[b] - p[a]) * share[:, None]
        v = f(at)
        best, off = np.where(np.abs(v) < off, share, best), np.minimum(np.abs(v), off)
        same = (v > 0) == side[a]
        low, high = np.where(same, share, low), np.where(same, high, share)
        va, vb = np.where(same, v, value[a]), np.where(same, value[b], v)
        share = np.clip(low + (high - low) * np.clip(va / np.where(va == vb, 1, va - vb), 0.05, 0.95), 0.001, 0.999)
    fresh = p[a] + (p[b] - p[a]) * best[:, None]
    if surface is not None:
        fresh = settle(surface, fresh, 2)
    n = len(p)
    table = {(int(x), int(y)): n + i for i, (x, y) in enumerate(edges)}
    out = []
    for tri in todo.tolist():
        s = [side[v] for v in tri]
        lone = [i for i in range(3) if s[i] != s[(i + 1) % 3] and s[i] != s[(i + 2) % 3]][0]
        u, v, w = tri[lone], tri[(lone + 1) % 3], tri[(lone + 2) % 3]
        x, y = table[(min(u, v), max(u, v))], table[(min(u, w), max(u, w))]
        out += [(u, x, y), (x, v, w), (x, w, y)]
    p = np.vstack([p, fresh])
    t = np.vstack([keep, np.array(out)])
    value = np.concatenate([value, np.zeros(len(fresh))])
    return p, t, value[t][np.arange(len(t)), np.abs(value[t]).argmax(1)]


def loops(t):
    """The open edges of a sheet, each as a ring of points with the sheet on its left."""
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    count = int(t.max()) + 1
    key = e[:, 0].astype(np.int64) * count + e[:, 1]
    back = e[:, 1].astype(np.int64) * count + e[:, 0]
    open_ = e[~np.isin(key, back)]
    after: dict[int, list[int]] = {}
    for a, b in open_.tolist():
        after.setdefault(a, []).append(b)
    rings = []
    while after:
        start = next(iter(after))
        ring, at = [start], start
        while at in after:
            nexts = after[at]
            to = nexts.pop()
            if not nexts:
                del after[at]
            if to == start:
                rings.append(np.array(ring))
                break
            ring.append(to)
            at = to
    return [r for r in rings if len(r) > 2]


def outlines(sheet, least=0.25):
    """The open edges that are long enough to matter, longest first, as points."""
    found = [sheet.p[r] for r in loops(sheet.t)]
    size = lambda q: np.linalg.norm(np.roll(q, -1, 0) - q, axis=1).sum()
    return sorted((q for q in found if size(q) > least), key=size, reverse=True)


def pick(p, n, t, mask):
    used, back = np.unique(t[mask], return_inverse=True)
    return Sheet(p[used], n[used], back.reshape(-1, 3))


def rolled(sheet: Sheet, radius=0.002, depth=0.012, steps=3, back=0.0, keep=None):
    """Bend the open edges of a panel inwards like pressed steel. `keep(p)` is false where an edge stays as it is."""
    parts = [sheet]
    for ring in loops(sheet.t):
        p, n = sheet.p[ring], sheet.n[ring]
        if len(ring) < 4:
            continue
        along = np.roll(p, -1, 0) - np.roll(p, 1, 0)
        e0, e1 = p - np.roll(p, 1, 0), np.roll(p, -1, 0) - p
        o0, o1 = np.cross(e0, n), np.cross(e1, n)
        o0 /= np.maximum(np.linalg.norm(o0, axis=1, keepdims=True), 1e-12)
        o1 /= np.maximum(np.linalg.norm(o1, axis=1, keepdims=True), 1e-12)
        out = o0 + o1
        size = np.linalg.norm(out, axis=1, keepdims=True)
        out = np.where(size > 1e-6, out / np.maximum(size, 1e-6), o0)
        reach = 1 / np.clip((out * o0).sum(1, keepdims=True), 0.5, 1)
        rows_p, rows_n = [p], [n]
        for a in np.linspace(0, np.pi / 2, steps + 1)[1:]:
            rows_p.append(p + out * reach * radius * np.sin(a) - n * radius * (1 - np.cos(a)))
            rows_n.append(out * np.sin(a) + n * np.cos(a))
        if depth > radius:
            rows_p.append(rows_p[-1] - n * (depth - radius) - out * back)
            rows_n.append(out)
        m, k = len(ring), len(rows_p)
        P, N = np.concatenate(rows_p), np.concatenate(rows_n)
        N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
        i = np.arange(m)
        j = (i + 1) % m
        ok = np.ones(m, bool) if keep is None else keep(p) | keep(p[j])
        i, j = i[ok], j[ok]
        t = np.concatenate([np.concatenate([np.stack([r * m + i, (r + 1) * m + i, r * m + j], 1), np.stack([r * m + j, (r + 1) * m + i, (r + 1) * m + j], 1)]) for r in range(k - 1)])
        parts.append(outward(Sheet(P, N, t)))
        del along
    return join(parts)


# ------------------------------------------------------------ plain shapes


def smooth(p, t, angle=40.0, uv=None):
    """Directions for triangles that came without: soft across flat edges, hard across sharp ones."""
    a, b, c = (p[t[:, k]] for k in range(3))
    face = np.cross(b - a, c - a)
    size = np.linalg.norm(face, axis=1, keepdims=True)
    ok = size[:, 0] > 1e-14
    t, face, size = t[ok], face[ok], size[ok]
    unit = face / size
    corners = p[t]
    key = np.round(corners.reshape(-1, 3) / 2e-6).astype(np.int64)
    _, spot = np.unique(key, axis=0, return_inverse=True)
    spot = spot.ravel()
    order = np.argsort(spot, kind="stable")
    owner = np.repeat(np.arange(len(t)), 3)
    # The corner's angle weighs each face
    e1 = corners[:, [1, 2, 0]] - corners
    e2 = corners[:, [2, 0, 1]] - corners
    w = np.arccos(np.clip((e1 * e2).sum(-1) / np.maximum(np.linalg.norm(e1, axis=-1) * np.linalg.norm(e2, axis=-1), 1e-20), -1, 1)).ravel()
    bounds = np.flatnonzero(np.diff(spot[order])) + 1
    normal = np.empty((len(t) * 3, 3))
    limit = np.cos(np.radians(angle))
    for group in np.split(order, bounds):
        u = unit[owner[group]]
        near = (u @ u.T) > limit
        normal[group] = (near * w[group][None]) @ u
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
    flat = np.round(np.hstack([corners.reshape(-1, 3) / 2e-6, normal * 500] + ([uv[t].reshape(-1, 2) * 1e5] if uv is not None else []))).astype(np.int64)
    _, first, back = np.unique(flat, axis=0, return_index=True, return_inverse=True)
    return Sheet(corners.reshape(-1, 3)[first], normal[first], back.reshape(-1, 3), None if uv is None else uv[t].reshape(-1, 2)[first])


def strip(rows, closed=False, angle=40.0, capped=False, uv=None):
    """A sheet through rows of points. It faces the side from which the rows go up while the points go to the right."""
    rows = np.asarray(rows, float)
    k, m = rows.shape[:2]
    i = np.arange(m if closed else m - 1)
    j = (i + 1) % m
    t = np.concatenate([np.concatenate([np.stack([r * m + i, r * m + j, (r + 1) * m + j], 1), np.stack([r * m + i, (r + 1) * m + j, (r + 1) * m + i], 1)]) for r in range(k - 1)])
    p = rows.reshape(-1, 3)
    if capped:
        p = np.vstack([p, rows[0].mean(0), rows[-1].mean(0)])
        a, b = k * m, k * m + 1
        t = np.vstack([t, np.stack([np.full(len(i), a), j, i], 1), np.stack([np.full(len(i), b), (k - 1) * m + i, (k - 1) * m + j], 1)])
    return smooth(p, t, angle, uv)


def lathe(profile, sides=48, angle=35.0, span=2 * np.pi, start=0.0):
    """Turn (radius, height) pairs around the y axis. The outside is on the right of the line as it goes up."""
    profile = np.asarray(profile, float)
    closed = span >= 2 * np.pi - 1e-6
    a = start + np.linspace(0, span, sides + 1)[: sides if closed else None]
    rows = np.stack([np.stack([r * np.sin(a), np.full(len(a), y), r * np.cos(a)], 1) for r, y in profile])
    return strip(rows, closed, angle)


def frame(path, up=(0, 1, 0), closed=False):
    """A side and an up direction at each point of a line."""
    path = np.asarray(path, float)
    d = np.roll(path, -1, 0) - np.roll(path, 1, 0) if closed else np.gradient(path, axis=0)
    d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-12)
    up = np.broadcast_to(np.asarray(up, float), path.shape)
    side = np.cross(up, d)
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
    return side, np.cross(d, side), d


def sweep(path, section, up=(0, 1, 0), closed=False, angle=40.0, capped=True, scale=None):
    """Pull a closed section (side, up) along a line."""
    path = np.asarray(path, float)
    side, over, _ = frame(path, up, closed)
    section = np.asarray(section, float)
    scale = np.ones(len(path)) if scale is None else np.asarray(scale)
    rows = path[:, None] + side[:, None] * (section[None, :, :1] * scale[:, None, None]) + over[:, None] * (section[None, :, 1:] * scale[:, None, None])
    if closed:
        rows = np.concatenate([rows, rows[:1]])
    s = strip(rows, True, angle, capped and not closed)
    return faced(s, path)


def faced(s, path):
    """Make a closed tube face outwards."""
    a = s.p[s.t]
    volume = np.einsum("ij,ij->i", a[:, 0] - path[0], np.cross(a[:, 1] - path[0], a[:, 2] - path[0])).sum()
    return s if volume > 0 else s.turned()


def tube(path, radius, sides=10, closed=False, up=(0, 1, 0)):
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    return sweep(path, np.stack([np.cos(a), np.sin(a)], 1) * radius, up, closed, 60.0)


def block(centre, size, r=0.002, steps=2):
    """A box with rounded edges, light on triangles."""
    half = np.asarray(size, float) / 2
    r = min(r, half.min() * 0.999)
    a = np.concatenate([np.linspace(0, np.pi / 2, steps + 1) + q * np.pi / 2 for q in range(4)])
    corner = np.repeat(np.array([[1, 1], [-1, 1], [-1, -1], [1, -1]]), steps + 1, 0)
    ring = lambda inset: np.stack([corner[:, 0] * (half[0] - r) + np.cos(a) * (r - inset), corner[:, 1] * (half[2] - r) + np.sin(a) * (r - inset)], 1)
    rows = []
    for s in np.linspace(0, np.pi / 2, steps + 1):
        q = ring(r - r * np.sin(s))
        rows.append(np.stack([q[:, 0], np.full(len(q), -half[1] + r - r * np.cos(s)), q[:, 1]], 1))
    for s in np.linspace(0, np.pi / 2, steps + 1):
        q = ring(r - r * np.cos(s))
        rows.append(np.stack([q[:, 0], np.full(len(q), half[1] - r + r * np.sin(s)), q[:, 1]], 1))
    return faced(strip(np.array(rows), True, 50.0, True), [[0, 0, 0]]).moved(centre)


def fill(outline):
    """Triangles for a flat outline, by cutting off ears. Counter-clockwise."""
    pts = np.asarray(outline, float)
    n = len(pts)
    idx = list(range(n))
    if np.sum(pts[:, 0] * np.roll(pts[:, 1], -1) - np.roll(pts[:, 0], -1) * pts[:, 1]) < 0:
        idx.reverse()
    out = []
    guard = 0
    while len(idx) > 3 and guard < 20000:
        best, at = -2.0, None
        for i in range(len(idx)):
            guard += 1
            a, b, c = pts[idx[i - 1]], pts[idx[i]], pts[idx[(i + 1) % len(idx)]]
            area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
            if area <= 1e-14:
                continue
            others = pts[[k for k in idx if k not in (idx[i - 1], idx[i], idx[(i + 1) % len(idx)])]]
            s = lambda p, q: (q[0] - p[0]) * (others[:, 1] - p[1]) - (q[1] - p[1]) * (others[:, 0] - p[0])
            if len(others) and ((s(a, b) >= 0) & (s(b, c) >= 0) & (s(c, a) >= 0)).any():
                continue
            sides = [np.linalg.norm(b - a), np.linalg.norm(c - b), np.linalg.norm(a - c)]
            shape = area / max(sides) ** 2
            if shape > best:
                best, at = shape, i
        if at is None:
            break
        out.append((idx[at - 1], idx[at], idx[(at + 1) % len(idx)]))
        idx.pop(at)
    if len(idx) == 3:
        out.append(tuple(idx))
    return np.array(out)


def plate(outline, thick, r=0.0015, steps=2, place=None):
    """A flat piece with a soft edge: an outline in x and y, thick in z. `place` maps points (n, 3) into the car."""
    o = np.asarray(outline, float)
    if np.sum(o[:, 0] * np.roll(o[:, 1], -1) - np.roll(o[:, 0], -1) * o[:, 1]) < 0:
        o = o[::-1]
    e = np.roll(o, -1, 0) - np.roll(o, 1, 0)
    out = np.stack([e[:, 1], -e[:, 0]], 1)
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)
    rows = [np.column_stack([o, np.zeros(len(o))])]
    rows.append(np.column_stack([o, np.full(len(o), thick - r)]))
    for a in np.linspace(0, np.pi / 2, steps + 1)[1:]:
        rows.append(np.column_stack([o - out * r * (1 - np.cos(a)), np.full(len(o), thick - r + r * np.sin(a))]))
    rows = np.array(rows)
    k, m = rows.shape[:2]
    i = np.arange(m)
    j = (i + 1) % m
    t = [np.stack([q * m + i, q * m + j, (q + 1) * m + j], 1) for q in range(k - 1)] + [np.stack([q * m + i, (q + 1) * m + j, (q + 1) * m + i], 1) for q in range(k - 1)]
    lid = fill(o)
    t += [lid + (k - 1) * m, lid[:, ::-1]]
    p = rows.reshape(-1, 3)
    if place is not None:
        p = place(p)
    return smooth(p, np.concatenate(t), 50.0)


def patch(f, u, v, uv=True):
    """A sheet from a function of two numbers, each from 0 to 1."""
    a, b = np.meshgrid(np.linspace(0, 1, u), np.linspace(0, 1, v))
    flat = np.stack([a.ravel(), b.ravel()], 1)
    return strip(f(flat[:, 0], flat[:, 1]).reshape(v, u, 3), angle=60.0, uv=flat if uv else None)


def fine(s: Sheet, reach=0.06):
    """Split long edges in the middle, so that light can change along them."""
    p, n, t = s.p, s.n, s.t
    uv = s.uv
    for _ in range(8):
        e = np.stack([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]], 1)
        size = np.linalg.norm(p[e[..., 0]] - p[e[..., 1]], axis=-1)
        # Only the longest edge of a triangle, and the same edge on the other side
        key = np.sort(e, -1)
        code = key[..., 0].astype(np.int64) * len(p) + key[..., 1]
        # Points at the same place count as one, or a seam would open
        place = np.unique(np.round(p / 1e-6).astype(np.int64), axis=0, return_inverse=True)[1].ravel()
        long_ = size > reach
        if not long_.any():
            break
        found, back = np.unique(code[long_], return_inverse=True)
        a, b = found // len(p), found % len(p)
        fresh = (p[a] + p[b]) / 2
        mid = n[a] + n[b]
        mid /= np.maximum(np.linalg.norm(mid, axis=1, keepdims=True), 1e-12)
        index = np.full(e.shape[:2], -1)
        index[long_] = back + len(p)
        p, n = np.vstack([p, fresh]), np.vstack([n, mid])
        if uv is not None:
            uv = np.vstack([uv, (uv[a] + uv[b]) / 2])
        out = [t[~long_.any(1)]]
        for k in range(3):
            one = long_.sum(1) == 1
            m = one & long_[:, k]
            u, v, w, x = t[m, k], t[m, (k + 1) % 3], t[m, (k + 2) % 3], index[m, k]
            out += [np.stack([u, x, w], 1), np.stack([x, v, w], 1)]
            two = long_.sum(1) == 2
            m = two & ~long_[:, k]
            # Edge k stays: u to v. The other two are split at x (v, w) and y (w, u)
            u, v, w, x, y = t[m, k], t[m, (k + 1) % 3], t[m, (k + 2) % 3], index[m, (k + 1) % 3], index[m, (k + 2) % 3]
            out += [np.stack([u, v, x], 1), np.stack([u, x, y], 1), np.stack([x, w, y], 1)]
        m = long_.all(1)
        a0, a1, a2 = t[m].T
        x, y, z = index[m].T
        out += [np.stack([a0, x, z], 1), np.stack([x, a1, y], 1), np.stack([z, y, a2], 1), np.stack([x, y, z], 1)]
        t = np.concatenate(out)
        del place
    return Sheet(p, n, t, uv)


@dataclass
class Car:
    """Sheets by group and material."""

    parts: dict[tuple[str, str], list[Sheet]] = field(default_factory=dict)

    def add(self, group: str, material: str, *sheets: Sheet):
        self.parts.setdefault((group, material), []).extend(s for s in sheets if s is not None and len(s.t))

    def joined(self):
        return {key: join(sheets) for key, sheets in self.parts.items() if sheets}

    def count(self):
        return {key: sum(len(s.t) for s in sheets) for key, sheets in self.parts.items()}
