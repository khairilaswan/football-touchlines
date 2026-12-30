"""Bowls that bend all the way round, and what lies outside them."""

from __future__ import annotations

import math

import numpy as np

from .mesh import Mesh
from .stands import Block, Ring


class Oval(Ring):
    """A closed front line of arcs, from the tunnel: near side leftwards, left end, far side, right end.

    `side_bow` and `end_bow` are how far the middle of a side or an end stands behind its corners.
    `parts` gives where each side, corner and end starts and stops along the line.
    """

    def __init__(self, half_x, half_z, corner, side_bow, end_bow, pieces=(8, 6, 6)):
        a, b = half_x - corner, half_z - corner
        for _ in range(60):
            alpha, beta = 2 * math.atan2(side_bow, a), 2 * math.atan2(end_bow, b)
            a = half_x - end_bow - corner * (math.cos(beta) - math.sin(alpha))
            b = half_z - side_bow - corner * (math.cos(alpha) - math.sin(beta))
        side, end = a / math.sin(alpha), b / math.sin(beta)
        q = math.pi / 2
        along, across, bend = pieces
        turns = [(side, 0, alpha, along // 2, "near_left"), (corner, alpha, q - beta, bend, "corner_nl"), (end, q - beta, q + beta, across, "left")]
        turns += [(corner, q + beta, 2 * q - alpha, bend, "corner_fl"), (side, 2 * q - alpha, 2 * q + alpha, along, "far")]
        turns += [(corner, 2 * q + alpha, 3 * q - beta, bend, "corner_fr"), (end, 3 * q - beta, 3 * q + beta, across, "right")]
        turns += [(corner, 3 * q + beta, 4 * q - alpha, bend, "corner_nr"), (side, 4 * q - alpha, 4 * q, along // 2, "near_right")]
        out = lambda t: np.array([-math.sin(t), math.cos(t)])
        p, n, ends = [np.array([0.0, half_z])], [out(0)], []
        for r, t0, t1, count, name in turns:
            for k in range(count):
                u, v = t0 + (t1 - t0) * k / count, t0 + (t1 - t0) * (k + 1) / count
                p.append(p[-1] + r * (out(v) - out(u)))
                n.append(out(v))
            ends.append((name, len(p) - 1))
        super().__init__(p, n)
        self.parts, start = {}, 0
        for name, stop in ends:
            self.parts[name] = (float(self.k[start]), float(self.k[stop]))
            start = stop

    def even(self, count: int) -> list[float]:
        """Places the same way apart all round. The tunnel is halfway between two of them."""
        return [(k + 0.5) * self.length / count for k in range(count)]


def ringed(front: Ring, edges, half, sections, away=lambda s: 0) -> list[Block]:
    """Seats between aisles all the way round, and one empty piece that closes the ring."""
    turn = front.length
    out = []
    for i, a in enumerate(edges):
        b = edges[i + 1] if i + 1 < len(edges) else edges[0] + turn
        lo = lambda d, a=a: a + half / front.stretch(a, d)
        hi = lambda d, b=b: b - half / front.stretch(b - 1e-3, d)
        out.append(Block(lo, hi, int(i * sections / len(edges)), away((a + b) / 2)))
    end = lambda d: edges[0] + turn + half / front.stretch(edges[0], d)
    return [*out, Block(end, end, 0)]


def apron(m: Mesh, material: str, rings, y, shade=1.0):
    """Flat ground between closed plan lines with as many points each, from the inside out."""
    p = np.asarray(rings, float)
    ys = np.broadcast_to(np.asarray(y, float).reshape(-1, 1), p.shape[:2])
    uv = p / np.array(m.tile(material))
    m.grid(material, np.stack([p[..., 0], ys, p[..., 1]], -1), uv=uv, shade=shade)


def outline(front: Ring, d, step=1):
    """The plan line that runs `d` metres behind the front, closed. `d` may be one depth for each knot."""
    knots = front.p[::step], front.n[::step]
    d = np.broadcast_to(d, len(front.p))[::step]
    return knots[0] + knots[1] * np.asarray(d, float)[:, None]


def verge(m: Mesh, front: Ring, y=-0.06):
    """Green carpet between the wall in front of the first row and the game's own turf, which reaches 8 m past the lines."""
    apron(m, "Verge", [outline(front, -3.5), outline(front, 0.1)], y)


def flats(m: Mesh, front: str, roof: str, x, z, w, d, y, high, turn=0.0, shade=1.0):
    """A block of flats with a low parapet, turned about its middle."""
    c, s = math.cos(turn), math.sin(turn)
    plan = [(x + u * c - v * s, z + u * s + v * c) for u, v in ((-w / 2, -d / 2), (w / 2, -d / 2), (w / 2, d / 2), (-w / 2, d / 2))]
    m.block(front, plan, y, y + high, shade, drop="yY", skip={})
    m.slab(roof, plan, y + high - 0.5, shade)


def shell(m: Mesh, material: str, rings, i0=0, i1=None, shade=1.0, along=None):
    """A smooth sheet through closed rings of points, or the stretch of it from place `i0` to `i1`.

    Shading and pattern come from the whole rings, so stretches in different nodes meet without a seam.
    `along` gives how often the picture has repeated at each place, where it has to follow ribs.
    """
    p = np.asarray(rings, float)[:, :-1]
    count = p.shape[1]
    i = np.arange(i0, (count if i1 is None else i1) + 1)
    normal = np.cross(np.roll(p, -1, 1) - np.roll(p, 1, 1), np.gradient(p, axis=0))
    normal /= np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-9)
    tu, tv = m.tile(material)
    step = np.linalg.norm(np.roll(p[0], -1, 0) - p[0], axis=1)
    whole = max(1, round(step.sum() / tu))
    u = (np.concatenate([[0], np.cumsum(step)])[i % count] / step.sum() + i // count) * whole
    if along is not None:
        u = np.asarray(along, float)[i % count] + i // count * along[-1]
    v = -np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p[:, 0], axis=0), axis=1))]) / tv
    rows, cols = len(p), len(i)
    k = np.arange(rows * cols).reshape(rows, cols)
    a, b, c, d = k[:-1, :-1].ravel(), k[:-1, 1:].ravel(), k[1:, 1:].ravel(), k[1:, :-1].ravel()
    shades = np.broadcast_to(np.asarray(shade, float).reshape(-1, 1), (rows, cols)).ravel()
    m.add(material, p[:, i % count], normal[:, i % count], np.stack(np.meshgrid(u, v), -1), shades, np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]))
