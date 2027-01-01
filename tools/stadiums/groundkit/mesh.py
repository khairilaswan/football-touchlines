"""Triangles by node and material, and the small shapes that grounds are made of.

Everything is in canonical bundle space: metres, Y up, the pitch centre at the
origin, X along the pitch and +Z towards the dugouts. Materials are drawn from
both sides, so winding only has to agree with the normals, and it always does:
normals are worked out from it.
"""

from __future__ import annotations

import math
from collections import defaultdict

import numpy as np


class Mesh:
    def __init__(self, materials: dict[str, dict]):
        self.materials = materials
        self.parts: dict[tuple[str, str], list] = defaultdict(list)
        self.node = "Bowl_Structure"

    # -- bookkeeping -------------------------------------------------------
    def at(self, node: str) -> "Mesh":
        """Send the shapes that follow to this node."""
        self.node = node
        return self

    def add(self, material: str, points, normals, uvs, shades, faces):
        if material not in self.materials:
            raise KeyError(f"unknown material {material}")
        points = np.asarray(points, float).reshape(-1, 3)
        n = len(points)
        shades = np.broadcast_to(np.asarray(shades, float).reshape(-1), (n,)) if np.ndim(shades) else np.full(n, float(shades))
        self.parts[(self.node, material)].append(
            (
                points,
                np.asarray(normals, float).reshape(-1, 3),
                np.asarray(uvs, float).reshape(-1, 2),
                shades,
                np.asarray(faces, int).reshape(-1, 3),
            )
        )

    def tile(self, material: str) -> tuple[float, float]:
        """Metres that one repeat of the material's picture covers."""
        t = self.materials[material].get("tile", 1.0)
        return (t, t) if np.isscalar(t) else t

    def triangles(self, node: str | None = None) -> int:
        return sum(len(p[4]) for (n, _), ps in self.parts.items() for p in ps if node in (None, n))

    # -- shapes ------------------------------------------------------------
    def grid(self, material: str, points, uv=None, shade=1.0, smooth=False):
        """A sheet of quads through points[rows][columns]. UVs default to metres walked."""
        p = np.asarray(points, float)
        rows, cols = p.shape[:2]
        tu, tv = self.tile(material)
        if uv is None:
            along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p[0], axis=0), axis=1))])
            up = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p[:, 0], axis=0), axis=1))])
            uv = np.stack(np.meshgrid(along / tu, -up / tv), -1)
        uv = np.asarray(uv, float)
        shade = np.broadcast_to(np.asarray(shade, float), (rows, cols)) if np.ndim(shade) else np.full((rows, cols), float(shade))
        if smooth:
            du = np.gradient(p, axis=1) if cols > 1 else None
            dv = np.gradient(p, axis=0)
            nrm = np.cross(du, dv)
            nrm /= np.maximum(np.linalg.norm(nrm, axis=-1, keepdims=True), 1e-9)
            i = np.arange(rows * cols).reshape(rows, cols)
            a, b, c, d = i[:-1, :-1].ravel(), i[:-1, 1:].ravel(), i[1:, 1:].ravel(), i[1:, :-1].ravel()
            self.add(material, p, nrm, uv, shade.ravel(), np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]))
            return
        quads = np.stack([p[:-1, :-1], p[:-1, 1:], p[1:, 1:], p[1:, :-1]], 2).reshape(-1, 4, 3)
        quv = np.stack([uv[:-1, :-1], uv[:-1, 1:], uv[1:, 1:], uv[1:, :-1]], 2).reshape(-1, 4, 2)
        qs = np.stack([shade[:-1, :-1], shade[:-1, 1:], shade[1:, 1:], shade[1:, :-1]], 2).reshape(-1, 4)
        self.quads(material, quads, quv, qs)

    def quads(self, material: str, quads, uvs, shades=1.0):
        """Flat quads, each with corners in order round its edge."""
        q = np.asarray(quads, float).reshape(-1, 4, 3)
        n = len(q)
        if not n:
            return
        nrm = np.cross(q[:, 2] - q[:, 0], q[:, 3] - q[:, 1])
        nrm /= np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-9)
        i = np.arange(n)[:, None] * 4
        faces = np.concatenate([i + [0, 1, 2], i + [0, 2, 3]], 0)
        shades = np.broadcast_to(np.asarray(shades, float), (n, 4)) if np.ndim(shades) else np.full((n, 4), float(shades))
        self.add(material, q.reshape(-1, 3), np.repeat(nrm, 4, 0), np.asarray(uvs, float).reshape(-1, 2), shades.ravel(), faces)

    def quad(self, material: str, a, b, c, d, uv=None, shade=1.0):
        """One quad: a to b is its width, a to d its height. V runs down, as glTF pictures do."""
        a, b, c, d = (np.asarray(v, float) for v in (a, b, c, d))
        if uv is None:
            tu, tv = self.tile(material)
            w, h = np.linalg.norm(b - a) / tu, np.linalg.norm(d - a) / tv
            uv = [(0, h), (w, h), (w, 0), (0, 0)]
        elif len(uv) == 4 and np.isscalar(uv[0]):
            u0, v0, u1, v1 = uv
            uv = [(u0, v1), (u1, v1), (u1, v0), (u0, v0)]
        self.quads(material, [[a, b, c, d]], [uv], shade if np.isscalar(shade) else [shade])

    def wall(self, material: str, path, y0, y1, shade=1.0, uv_u0=0.0, foot=None):
        """An upright sheet over a plan path [(x, z), ...]; y0 and y1 may vary along it."""
        path = np.asarray(path, float)
        n = len(path)
        y0, y1 = np.broadcast_to(y0, n).astype(float), np.broadcast_to(y1, n).astype(float)
        seg = np.linalg.norm(np.diff(path, axis=0), axis=1)
        u = (np.concatenate([[0], np.cumsum(seg)]) + uv_u0) / self.tile(material)[0]
        tv = self.tile(material)[1]
        q, t, s = [], [], []
        for i in range(n - 1):
            if seg[i] < 1e-6:
                continue
            (x0, z0), (x1, z1) = path[i], path[i + 1]
            q.append([(x0, y0[i], z0), (x1, y0[i + 1], z1), (x1, y1[i + 1], z1), (x0, y1[i], z0)])
            t.append([(u[i], -y0[i] / tv), (u[i + 1], -y0[i + 1] / tv), (u[i + 1], -y1[i + 1] / tv), (u[i], -y1[i] / tv)])
            s.append([shade * (foot if foot is not None else 1)] * 2 + [shade] * 2)
        self.quads(material, q, t, s)

    def box(self, material: str, lo, hi, shade=1.0, skip=""):
        """An axis-aligned box. `skip` names faces to leave out, from xXyYzZ."""
        (x0, y0, z0), (x1, y1, z1) = lo, hi
        self.block(material, [(x0, z0), (x1, z0), (x1, z1), (x0, z1)], y0, y1, shade, skip={"z": 0, "X": 1, "Z": 2, "x": 3}, drop=skip)

    def block(self, material: str, plan, y0, y1, shade=1.0, skip=None, drop="", top=None):
        """A plan polygon (convex) pulled up from y0 to y1. y1 may be one height per corner."""
        plan = np.asarray(plan, float)
        n = len(plan)
        y1s = np.broadcast_to(y1, n).astype(float)
        y0s = np.broadcast_to(y0, n).astype(float)
        out = {v for k, v in (skip or {}).items() if k in drop}
        for i in range(n):
            if i in out:
                continue
            j = (i + 1) % n
            self.wall(material, [plan[i], plan[j]], [y0s[i], y0s[j]], [y1s[i], y1s[j]], shade)
        if "Y" not in drop:
            self.slab(top or material, plan, y1s, shade)
        if "y" not in drop:
            self.slab(material, plan, y0s, shade)

    def slab(self, material: str, plan, y, shade=1.0):
        """A flat or tilted convex polygon over a plan outline."""
        plan = np.asarray(plan, float)
        n = len(plan)
        ys = np.broadcast_to(y, n).astype(float)
        p = np.stack([plan[:, 0], ys, plan[:, 1]], 1)
        nrm = np.cross(p[1] - p[0], p[2] - p[0]) if n == 3 else np.cross(p[2] - p[0], p[3] - p[1])
        nrm = nrm / max(np.linalg.norm(nrm), 1e-9)
        # Seen from above far more often than from below.
        if nrm[1] < 0:
            p, plan, nrm = p[::-1], plan[::-1], -nrm
        tu, tv = self.tile(material)
        faces = [(0, i, i + 1) for i in range(1, n - 1)]
        self.add(material, p, np.repeat(nrm[None], n, 0), plan / (tu, tv), shade, faces)

    def polygon(self, material: str, points, uv=None, shade=1.0):
        """A flat convex polygon in space."""
        p = np.asarray(points, float)
        nrm = np.cross(p[1] - p[0], p[-1] - p[0])
        for i in range(1, len(p) - 1):
            c = np.cross(p[i] - p[0], p[i + 1] - p[0])
            if np.linalg.norm(c) > np.linalg.norm(nrm):
                nrm = c
        nrm = nrm / max(np.linalg.norm(nrm), 1e-9)
        if uv is None:
            u = p[1] - p[0]
            u = u / max(np.linalg.norm(u), 1e-9)
            v = np.cross(nrm, u)
            tu, tv = self.tile(material)
            uv = np.stack([(p - p[0]) @ u / tu, -(p - p[0]) @ v / tv], 1)
        self.add(material, p, np.repeat(nrm[None], len(p), 0), uv, shade, [(0, i, i + 1) for i in range(1, len(p) - 1)])

    def beam(self, material: str, a, b, r: float, sides=4, shade=1.0, r1=None, round_=True):
        """A bar or tube from a to b. Round ones share their corners, so they shade smoothly."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        axis = b - a
        length = np.linalg.norm(axis)
        if length < 1e-6:
            return
        axis /= length
        side = np.cross(axis, (0, 1, 0))
        if np.linalg.norm(side) < 1e-3:
            side = np.array([1.0, 0, 0])
        side /= np.linalg.norm(side)
        up = np.cross(side, axis)
        t = (np.arange(sides) + (0.5 if sides == 4 else 0)) * 2 * math.pi / sides
        ring = np.cos(t)[:, None] * side + np.sin(t)[:, None] * up
        r1 = r if r1 is None else r1
        tv = self.tile(material)[1]
        if round_:
            p = np.concatenate([a + ring * r, b + ring * r1])
            uv = np.concatenate([np.stack([t / math.pi, np.zeros(sides)], 1), np.stack([t / math.pi, np.full(sides, length / tv)], 1)])
            i = np.arange(sides)
            j = (i + 1) % sides
            # In the order that makes the outside the front: the game turns a normal round on the back of a face.
            faces = np.concatenate([np.stack([i, j + sides, j], 1), np.stack([i, i + sides, j + sides], 1)])
            self.add(material, p, np.concatenate([ring, ring]), uv, shade, faces)
            return
        q = [[a + ring[i] * r, a + ring[(i + 1) % sides] * r, b + ring[(i + 1) % sides] * r1, b + ring[i] * r1] for i in range(sides)]
        self.quads(material, q, [[(0, length / tv), (1, length / tv), (1, 0), (0, 0)]] * sides, shade)

    def tube(self, material: str, points, r: float, sides=6, shade=1.0, radii=None):
        """A round pipe through several points."""
        p = np.asarray(points, float)
        n = len(p)
        tan = np.gradient(p, axis=0)
        tan /= np.maximum(np.linalg.norm(tan, axis=1, keepdims=True), 1e-9)
        ref = np.array([0, 1.0, 0]) if abs(tan[:, 1]).max() < 0.95 else np.array([1.0, 0, 0])
        t = np.arange(sides + 1) * 2 * math.pi / sides
        rings, normals = [], []
        for i in range(n):
            side = np.cross(tan[i], ref)
            side /= max(np.linalg.norm(side), 1e-9)
            up = np.cross(side, tan[i])
            d = np.cos(t)[:, None] * side + np.sin(t)[:, None] * up
            normals.append(d)
            rings.append(p[i] + d * (r if radii is None else radii[i]))
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
        tv = self.tile(material)[1]
        uv = np.stack(np.meshgrid(t / math.pi, run / tv), -1)
        i = np.arange(n * (sides + 1)).reshape(n, sides + 1)
        a, b, c, d = i[:-1, :-1].ravel(), i[:-1, 1:].ravel(), i[1:, 1:].ravel(), i[1:, :-1].ravel()
        self.add(material, np.array(rings), np.array(normals), uv, shade, np.concatenate([np.stack([a, c, b], 1), np.stack([a, d, c], 1)]))

    def cone(self, material: str, centre, r0: float, r1: float, y0: float, y1: float, sides=24, shade=1.0, smooth=True):
        """The side of an upright cylinder or cone."""
        cx, cz = centre
        t = np.linspace(0, 2 * math.pi, sides + 1)
        rows = [np.stack([cx + np.cos(t) * r, np.full_like(t, y), cz + np.sin(t) * r], 1) for r, y in ((r0, y0), (r1, y1))]
        self.grid(material, rows, shade=shade, smooth=smooth)

    def disc(self, material: str, centre, r: float, y: float, sides=24, shade=1.0):
        t = np.arange(sides) * 2 * math.pi / sides
        self.slab(material, np.stack([centre[0] + np.cos(t) * r, centre[1] + np.sin(t) * r], 1), y, shade)

    def tree(self, x: float, z: float, y: float, height: float, rng, trunk="Tree_Trunk", leaves="Tree_Canopy"):
        """A low trunk under two lumpy crowns."""
        self.beam(trunk, (x, y, z), (x, y + height * 0.5, z), height * 0.028, 4)
        for k, (r, h) in enumerate(((0.32, 0.55), (0.23, 0.82))):
            c = np.array([x + rng.uniform(-0.05, 0.05) * height, y + height * h, z + rng.uniform(-0.05, 0.05) * height])
            # The poles stop short of a point, where a triangle would have no normal.
            phi = np.array([-0.97, -0.35, 0.4, 0.97]) * math.pi / 2
            t = np.arange(7) * 2 * math.pi / 6 + rng.uniform(0, 1)
            rows = []
            for a in phi:
                rad = math.cos(a) * r * height * (1 + 0.16 * np.sin(t * 2 + k + x))
                rows.append(np.stack([c[0] + np.cos(t) * rad, np.full_like(t, c[1] + math.sin(a) * r * height * 0.95), c[2] + np.sin(t) * rad], 1))
            self.grid(leaves, rows, shade=np.linspace(0.55, 1.1, 4)[:, None].repeat(7, 1), smooth=True)
