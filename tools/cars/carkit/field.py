"""Solids as functions: below zero inside, above zero outside, close to metres.

A body drawn this way has no seams. Two faces that meet share one rounded edge, and the direction
that a point faces comes from the function itself, so a reflection runs over the car without a kink
no matter how the triangles lie."""

from __future__ import annotations

import numpy as np
from scipy.interpolate import BSpline, CubicSpline, PchipInterpolator


def smax(a, b, k):
    """The larger of both, with a soft change `k` metres wide. Two solids that cut each other get a rounded edge."""
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.maximum(a, b) + h * h * h * k / 6


def smin(a, b, k):
    return -smax(-a, -b, k)


def step(t):
    """From 0 to 1, without a corner where it starts or ends."""
    t = np.clip(t, 0, 1)
    return t * t * t * (t * (t * 6 - 15) + 10)


def fair(at, value, give):
    """The calmest line that passes within `give` of every point. A lamp in the paint shows each wobble in how a line
    bends, and a line that has to meet each point wobbles."""
    size, k = 3 * len(at), 5
    knots = np.r_[[at[0]] * k, np.linspace(at[0], at[-1], size - k + 1), [at[-1]] * k]
    meet = BSpline.design_matrix(at, knots, k).toarray()
    along = np.linspace(at[0], at[-1], 400)
    change = BSpline(knots, np.eye(size), k).derivative(3)(along) * np.sqrt((at[-1] - at[0]) / 400)
    low, high = -14.0, 4.0
    for _ in range(40):
        calm = (low + high) / 2
        c = np.linalg.solve(meet.T @ meet + 10**calm * change.T @ change + 1e-13 * np.eye(size), meet.T @ value)
        low, high = (low, calm) if np.abs(meet @ c - value).max() > give else (calm, high)
    return BSpline(knots, c, k)


def curve(*points, kind="smooth", give=0.0):
    """A line through (at, value) pairs that goes on straight past its ends. With `give` it only passes near them."""
    at, value = np.array(sorted(points), float).T
    if give:
        spline = fair(at, value, give)
    else:
        spline = PchipInterpolator(at, value) if kind == "tight" else CubicSpline(at, value, bc_type="natural")
    slope = spline.derivative()
    low, high = at[0], at[-1]
    a, b, sa, sb = spline(low), spline(high), slope(low), slope(high)

    def read(t):
        t = np.asarray(t, float)
        return np.where(t < low, a + (t - low) * sa, np.where(t > high, b + (t - high) * sb, spline(np.clip(t, low, high))))

    return read


def box(p, centre, half, r=0.0):
    """A box with rounded edges."""
    q = np.abs(p - np.asarray(centre)) - np.asarray(half) + r
    return np.linalg.norm(np.maximum(q, 0), axis=-1) + np.minimum(q.max(-1), 0) - r


def capsule(p, a, b, r):
    a, b = np.asarray(a, float), np.asarray(b, float)
    ab = b - a
    t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
    return np.linalg.norm(p - a - t[..., None] * ab, axis=-1) - r


def ellipsoid(p, centre, radii):
    q = (p - np.asarray(centre)) / np.asarray(radii)
    k0 = np.linalg.norm(q, axis=-1)
    k1 = np.linalg.norm(q / np.asarray(radii), axis=-1)
    return k0 * (k0 - 1) / np.maximum(k1, 1e-9)


def gradient(f, p, step=2e-4):
    """The way the surface faces at each point."""
    out = np.empty_like(p)
    for axis in range(3):
        d = np.zeros(3)
        d[axis] = step
        out[:, axis] = f(p + d) - f(p - d)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


def settle(f, p, rounds=6, step=2e-4, limit=0.02):
    """Move points onto the surface."""
    for _ in range(rounds):
        value = f(p)
        slope = np.stack([(f(p + d) - f(p - d)) / (2 * step) for d in np.eye(3) * step], 1)
        square = np.maximum((slope * slope).sum(1), 1e-6)
        p = p - np.clip(value / square, -limit, limit)[:, None] * slope
    return p


def inside_polygon(points, outline):
    """Signed distance in a plane to a closed outline: below zero inside."""
    a = np.asarray(outline, float)
    b = np.roll(a, -1, 0)
    best = np.full(len(points), np.inf)
    within = np.zeros(len(points), bool)
    for (ax, ay), (bx, by) in zip(a, b):
        ex, ey = bx - ax, by - ay
        wx, wy = points[:, 0] - ax, points[:, 1] - ay
        t = np.clip((wx * ex + wy * ey) / max(ex * ex + ey * ey, 1e-18), 0, 1)
        best = np.minimum(best, (wx - ex * t) ** 2 + (wy - ey * t) ** 2)
        if ay != by:
            crosses = (ay > points[:, 1]) != (by > points[:, 1])
            within ^= crosses & (points[:, 0] < (bx - ax) * (points[:, 1] - ay) / (by - ay) + ax)
    return np.where(within, -1, 1) * np.sqrt(best)


def rounded(outline, radii, steps=7):
    """Round the corners of a closed outline. `radii` is one number or one for each corner."""
    pts = np.asarray(outline, float)
    n = len(pts)
    radii = np.broadcast_to(np.asarray(radii, float), n)
    out = []
    for i in range(n):
        p, a, b = pts[i], pts[i - 1], pts[(i + 1) % n]
        u, v = a - p, b - p
        lu, lv = np.linalg.norm(u), np.linalg.norm(v)
        u, v = u / lu, v / lv
        half = np.arccos(np.clip(u @ v, -1, 1)) / 2
        if radii[i] <= 0 or abs(half - np.pi / 2) < 1e-3:
            out.append(p)
            continue
        cut = min(radii[i] / np.tan(half), lu * 0.49, lv * 0.49)
        for t in np.linspace(0, 1, steps):
            # A curve that bends slowest at its ends, like a real cut line
            out.append((1 - t) ** 2 * (p + u * cut) + 2 * t * (1 - t) * p + t * t * (p + v * cut))
    return np.array(out)


def spline_outline(points, per=12, closed=True):
    """A smooth line through points."""
    pts = np.asarray(points, float)
    if closed:
        pts = np.vstack([pts, pts[:1]])
    t = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1) ** 0.5)])
    s = CubicSpline(t, pts, bc_type="periodic" if closed else "natural")
    at = np.concatenate([np.linspace(t[i], t[i + 1], per, endpoint=False) for i in range(len(t) - 1)])
    return s(at) if closed else np.vstack([s(at), pts[-1:]])


def strike(f, start, way, far=3.0, steps=240):
    """Where rays from outside first meet a solid."""
    start, way = np.atleast_2d(np.asarray(start, float)), np.atleast_2d(np.asarray(way, float))
    way = np.broadcast_to(way / np.linalg.norm(way, axis=1, keepdims=True), start.shape)
    at = np.linspace(0, far, steps)
    value = np.stack([f(start + way * t) for t in at], 1)
    first = np.maximum((value < 0).argmax(1), 1)
    low, high = at[first - 1], at[first]
    for _ in range(24):
        mid = (low + high) / 2
        inside = f(start + way * mid[:, None]) < 0
        low, high = np.where(inside, low, mid), np.where(inside, mid, high)
    return start + way * low[:, None]


def spaced(path, step, closed=False):
    """The same line with points `step` metres apart."""
    path = np.asarray(path, float)
    if closed:
        path = np.vstack([path, path[:1]])
    d = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
    ok = np.concatenate([[True], np.diff(d) > 1e-9])
    n = max(3, int(round(d[-1] / step)))
    at = np.linspace(0, d[-1], n + 1)[: -1 if closed else None]
    return np.stack([np.interp(at, d[ok], path[ok, k]) for k in range(path.shape[1])], 1)
