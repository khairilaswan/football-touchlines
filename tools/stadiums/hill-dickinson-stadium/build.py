#!/usr/bin/env python3
"""Builds the Hill Dickinson Stadium bundle: `python3 tools/stadiums/hill-dickinson-stadium/build.py`.

The Everton ground on the docks: a bowl of blue seats in a base of brick piers, under a smooth shell of pale metal
that ends in a wall of glass to the north and one to the south. Its lines come from the architects' plans, section
and elevations, and from photos that were only looked at and measured. The cameras sit in the west, by the river, so
the far side of the TV picture is the east, the left end is north and the right end is the single bank in the south.
"""

from __future__ import annotations

import math
import sys
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from groundkit import bundle, textures  # noqa: E402
from groundkit.materials import COMMON, SEATED  # noqa: E402
from groundkit.mesh import Mesh  # noqa: E402
from groundkit.oval import apron  # noqa: E402
from groundkit.stands import WAY_OUT, Block, Crowd, Ring, Row, Way, back, band, flank, pitch_boards, players_way_out, rake, screen, tier, underlay, way_in, way_out  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Blue": {**SEATED, "colour": "#2147bd"},
    "Seats_Lounge": {**SEATED, "colour": "#3d4f78"},
    "Aisle_Pale": {"map": "aisle_plain", "rough": 0.85, "colour": "#c9c6bd", "tile": 1.0},
    "Parapet": {"map": "concrete", "rough": 0.75, "colour": "#e3e4e1", "tile": 6.0},
    "Wall_Front": {"rough": 0.6, "colour": "#3d4147"},
    "Front_Blue": {"rough": 0.6, "colour": "#1f46b5"},
    "Ribbon": {"rough": 0.3, "colour": "#10162c", "glow": "#1b2f77"},
    "Rail": {"rough": 0.4, "metal": 0.3, "colour": "#b9c0c6"},
    "Glass_Dark": {"map": "box_windows", "rough": 0.15, "metal": 0.15, "glow": "#ffffff", "glow_map": "box_windows_lit", "tile": (12.0, 2.0)},
    "Back_Dark": {"rough": 0.8, "colour": "#2f3237"},
    "Panel_Black": {"map": "black_panels", "rough": 0.5, "metal": 0.2, "colour": "#3a3d42", "tile": (6.0, 4.2)},
    "Panel_Ribbed": {"map": "ribbed", "rough": 0.5, "metal": 0.2, "colour": "#34373c", "tile": 1.6},
    "Brick_Pier": {"map": "bricks", "rough": 0.92, "colour": "#e2a587", "tile": 2.7},
    "Glass_Blue": {"map": "curtain_wall", "rough": 0.1, "metal": 0.25, "colour": "#9cc4d6", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (8.0, 8.4)},
    "Glass_Gallery": {"map": "box_windows", "rough": 0.12, "metal": 0.2, "colour": "#a9cddd", "glow": "#ffffff", "glow_map": "box_windows_lit", "tile": (18.6, 4.0)},
    "Screen_Side": {"rough": 0.35, "colour": "#121936", "glow": "#22346f"},
    "Glass_North": {"map": "mullions", "rough": 0.5, "metal": 0.1, "colour": "#d4e3e4", "alpha": 0.36, "tile": (4.66, 7.6)},
    "Glass_South": {"map": "mullions", "rough": 0.4, "metal": 0.15, "colour": "#9dbfb2", "alpha": 0.62, "tile": (4.66, 7.6)},
    "Louvres": {"map": "louvres", "rough": 0.5, "metal": 0.2, "colour": "#7f8f8c", "tile": 2.0},
    "Skin": {"map": "scales", "rough": 0.34, "metal": 0.45, "colour": "#d5d9dc", "glow": "#9db0d2", "glow_map": "scales", "tile": (8.0, 6.4)},
    "Skin_In": {"map": "slats", "rough": 0.7, "colour": "#c3c9cc", "glow": "#ffffff", "glow_map": "slats", "tile": (6.0, 6.0)},
    "Skin_Edge": {"rough": 0.4, "metal": 0.3, "colour": "#e6e8e9"},
    "Mesh_Pale": {"map": "scales", "rough": 0.4, "metal": 0.35, "colour": "#b9bdbf", "tile": (5.0, 4.0)},
    "Roof_Pale": {"map": "seams", "rough": 0.5, "metal": 0.15, "colour": "#cdd3d8", "tile": (9.0, 9.0)},
    "Roof_Under": {"map": "ribbed", "rough": 0.8, "colour": "#585d62", "tile": 5.0},
    "Roof_Clear": {"map": "slat_glass", "rough": 0.15, "metal": 0.05, "colour": "#dfe7ea", "alpha": 0.42, "tile": (9.3, 6.4)},
    "Edge_Lamp": {"rough": 0.5, "colour": "#8f9bb8", "glow": "#2b5cff"},
    "Foot_Light": {"rough": 0.5, "colour": "#6a5a48", "glow": "#ffb45e"},
    "Solar": {"map": "solar", "rough": 0.3, "metal": 0.3, "colour": "#3a4150", "tile": 3.0},
    "Steel_Truss": {"rough": 0.5, "metal": 0.35, "colour": "#8a9096"},
    "Steel_Deep": {"rough": 0.6, "metal": 0.3, "colour": "#565b60"},
    "Column_White": {"rough": 0.45, "metal": 0.1, "colour": "#e2e4e4"},
    "Lamp_Case": {"rough": 0.6, "metal": 0.3, "colour": "#2b2e33"},
    "Flat_Grey": {"map": "tarmac", "rough": 0.9, "colour": "#6f7376", "tile": 12.0},
    "Plaza": {"map": "paving", "rough": 0.9, "colour": "#cdc6ba", "tile": 9.0},
    "Steps": {"map": "concrete", "rough": 0.9, "colour": "#d2cdc3", "tile": 6.0},
    "Dock_Stone": {"map": "blocks", "rough": 0.95, "colour": "#9a8f7c", "tile": 7.0},
    "Water": {"map": "ripples", "rough": 0.5, "metal": 0.1, "colour": "#4f6470", "tile": 60.0},
    "Street": {"map": "tarmac", "rough": 0.95, "colour": "#5d5f63", "tile": 14.0},
    "Yard": {"map": "tarmac", "rough": 0.95, "colour": "#77787a", "tile": 18.0},
    "Road_Line": {"rough": 0.9, "colour": "#dddcd6"},
    "Brick_Old": {"map": "bricks", "rough": 0.95, "colour": "#9a5a48", "tile": 2.7},
    "Warehouse": {"map": "warehouse", "rough": 0.9, "tile": (14.0, 12.0)},
    "Shed_Roof": {"map": "ribbed", "rough": 0.6, "colour": "#b4babd", "tile": 4.0},
    "House_Slate": {"map": "slates", "rough": 0.85, "colour": "#77747a", "tile": 5.0},
    "Tank": {"map": "concrete", "rough": 0.85, "colour": "#a59a88", "tile": 8.0},
}

FOOT = -0.6  # where the outer walls end, just under the paving
LEVEL = -0.05  # the paving round the ground, which lies as high as the pitch

# --------------------------------------------------------------------------
# The front of the lower rows, with a tight bend in each corner.
NEAR, FAR, NORTH, SOUTH, BEND = 40.0, -40.0, -59.5, 57.8, 6.0
HUB_N, HUB_S, HUB_Z = NORTH + BEND, SOUTH - BEND, NEAR - BEND


def loop(near, south, north, steps):
    """A closed line round four corners that share their hubs, from the tunnel: near side, north, far side, south."""
    p, n = [(0.0, near)], [(0.0, 1.0)]
    for k, (hx, hz, edge) in enumerate(((HUB_N, HUB_Z, north), (HUB_N, -HUB_Z, north), (HUB_S, -HUB_Z, south), (HUB_S, HUB_Z, south))):
        rx, rz = abs(edge - hx), near - HUB_Z
        for t in np.linspace(k * math.pi / 2, (k + 1) * math.pi / 2, steps):
            u = np.array([-math.sin(t), math.cos(t)])
            p.append((hx + u[0] * rx, hz + u[1] * rz))
            v = u / (rx, rz)
            n.append(tuple(v / np.linalg.norm(v)))
    p.append((0.0, near))
    n.append((0.0, 1.0))
    return Ring(p, n)


class Line(Ring):
    """One of the two closed lines round the pitch, with names for the places along it."""

    def __init__(self, near, south, north, steps):
        ring = loop(near, south, north, steps)
        super().__init__(ring.p, ring.n)
        k = self.k
        self.bends = {name: k[1 + i * steps : 1 + (i + 1) * steps] for i, name in enumerate(("NW", "NE", "SE", "SW"))}
        self.NW0, self.NW1, self.NE0, self.NE1, self.SE0, self.SE1, self.SW0, self.SW1 = (float(self.bends[c][e]) for c in ("NW", "NE", "SE", "SW") for e in (0, -1))

    def near(self, x):
        return -x

    def far(self, x):
        return self.NE1 + (x - HUB_N)

    def north(self, z):
        return self.NW1 + (HUB_Z - z)

    def south(self, z):
        return self.SE1 + (z + HUB_Z)

    def turn(self, corner, degrees):
        """A place in a corner, by how far the line has turned there on its way round."""
        knots = self.bends[corner]
        return float(np.interp(degrees / 90, np.linspace(0, 1, len(knots)), knots))


FRONT = Line(NEAR, SOUTH, NORTH, 9)
# The upper rows share one datum all round: a row 13.15 m up lies on this line.
UP = Line(63.3, 80.0, -79.0, 13)
L, UL = FRONT.length, UP.length


def north_line():
    """The north end with both its corners. Its rows are as high as the long sides' but less deep, so they fan out on the way round."""
    wide = 1.27
    p, n = [(-29.0, NEAR), (HUB_N, NEAR)], [(0.0, wide)] * 2
    for s, turn in ((1, np.linspace(0, math.pi / 2, 9)), (-1, np.linspace(math.pi / 2, 0, 9))):
        for t in turn:
            p.append((HUB_N - math.sin(t) * BEND, s * (HUB_Z + math.cos(t) * BEND)))
            n.append((-math.sin(t), s * math.cos(t) * wide))
    p, n = [*p[:1], *p[2:]], [*n[:1], *n[2:]]
    return Ring([*p, (-29.0, FAR)], [*n, (0.0, -wide)])


END = north_line()
END_NW0, END_NW1, END_NE0, END_NE1 = (float(END.k[i]) for i in (1, 9, 10, 18))
end_north = lambda z: END_NW1 + (HUB_Z - z)
end_nw = lambda degrees: float(np.interp(degrees / 90, np.linspace(0, 1, 9), END.k[1:10]))
end_ne = lambda degrees: float(np.interp(degrees / 90, np.linspace(0, 1, 9), END.k[10:19]))


def seam(front, lo, hi, p, q):
    """Where rows meet a straight wall from p to q on the plan: how far along the front that is, by depth."""
    p, q = np.asarray(p, float), np.asarray(q, float)

    @lru_cache(maxsize=None)
    def at(d):
        side = lambda s: float((q - p)[0] * (front.at(s, d) - p)[1] - (q - p)[1] * (front.at(s, d) - p)[0])
        a, b = lo, hi
        if side(a) * side(b) > 0:
            return a if abs(side(a)) < abs(side(b)) else b
        for _ in range(40):
            c = (a + b) / 2
            a, b = (c, b) if side(a) * side(c) > 0 else (a, c)
        return (a + b) / 2

    return lambda d: at(round(float(d), 4))


def aside(front, side, metres):
    """The same seam, moved along the front by some metres at any depth."""
    return lambda d: side(d) + metres / front.stretch(side(d) + 1e-3, d)


# --------------------------------------------------------------------------
# Rows, from the front wall back.
STEP = 0.755
LONG = rake(33, STEP, 0.45, 0.24, 0.41, d0=1.0)  # the west and the east
LONG_A, LONG_B = LONG[:20], rake(11, STEP, 7.5, 0.32, 0.36, d0=17.6)  # with a gangway across
MID = rake(6, STEP, 8.95, 0.4, 0.4, d0=22.3)  # over the lounge in the west
NORTH_ROWS = rake(25, STEP, 0.5, 0.37, 0.5, d0=1.0)
NORTH_A, NORTH_B = NORTH_ROWS[:16], rake(7, STEP, 7.7, 0.48, 0.5, d0=14.5)
SOUTH_ROWS = rake(26, STEP, 0.35, 0.33, 0.53, d0=1.2)
UPPER = rake(32, STEP, 13.15, 0.527, 0.527, d0=0.0)
FIRST, SHORT = 4, 19  # the upper tier starts at the fifth row but for the south, and the north has no more than nineteen
TOP_WALL = 31.3

HALF = 0.55  # half an aisle

# The walls that part the lower stands. Each follows a line on the plan.
SW_SEAM = seam(FRONT, FRONT.SW0 + 2.0, FRONT.SW1, (55.8, 41.6), (63.1, 66.0))
SE_SEAM = seam(FRONT, FRONT.SE0, FRONT.SE1 - 2.0, (55.8, -41.6), (63.1, -66.0))
MID_S = seam(FRONT, -34.0, -24.0, (28.5, 40.0), (29.2, 66.0))
MID_N = seam(FRONT, 24.0, 38.0, (-29.3, 40.0), (-32.3, 66.0))
NE_SEAM = seam(END, END_NE0 + 4.0, float(END.k[-1]) - 1.0, (-55.0, -40.0), (-45.9, -66.0))
NE_SEAM_EAST = seam(FRONT, FRONT.NE0 + 4.0, FRONT.far(-40.0), (-55.0, -40.0), (-45.9, -66.0))
HOME_N, HOME_S = end_north(24.2), end_north(-22.6)  # the home end between the two corners


def p3(front, s, d, y):
    x, z = front.at(s(d) if callable(s) else s, d)
    return (float(x), float(y), float(z))


def bays(front, edges, sections, away=lambda x, z: 0, d=10):
    """Seats between aisles. The outer two edges are walls, and may move with depth."""
    out = []
    for i, (a, b) in enumerate(zip(edges[:-1], edges[1:])):
        lo = a if i == 0 else (lambda v, a=a: a + HALF / front.stretch(a + 1e-3, v))
        hi = b if i == len(edges) - 2 else (lambda v, b=b: b - HALF / front.stretch(b - 1e-3, v))
        mid = ((a(d) if callable(a) else a) + (b(d) if callable(b) else b)) / 2
        out.append(Block(lo, hi, sections[i], away(*front.at(mid, d))))
    return out


class Numbers:
    """Hands out section numbers in order."""

    def __init__(self):
        self.next = 0

    def take(self, n):
        self.next += n
        return range(self.next - n, self.next)


def rails(m: Mesh, front, a, b, d, y, low, high=0.9, post=2.6):
    if low:
        return
    s = np.array(front.cuts(a, b))
    for u, v in zip(s[:-1], s[1:]):
        m.beam("Rail", p3(front, u, d, y + high), p3(front, v, d, y + high), 0.04, 3)
    for v in np.linspace(a, b, max(2, int((b - a) / post))):
        m.beam("Rail", p3(front, v, d, y), p3(front, v, d, y + high), 0.04, 3)


def fronted(m: Mesh, front, a, b, d, y0, y1, ways, material="Parapet", cap=0.22):
    """A low wall in front of a bank of rows, open where a way in comes out."""
    s = a
    for w in [*sorted(ways, key=lambda w: w.s), None]:
        w0, w1 = w.sides(front, d) if w else (b, b)
        if w0 - s > 0.2:
            band(m, front, s, w0, d, y0, d, y1, material, shade=0.95)
            band(m, front, s, w0, d, y1, d + cap, y1, material)
        s = w1


def stairs(m: Mesh, front, rows, a, b, low):
    """Half an aisle where two stands meet, each with rows of its own."""
    for i, r in enumerate(rows[:: 2 if low else 1]):
        k = 2 if low and r is not rows[-1] else 1
        q = (r.d, r.y), (r.d + k * r.go, r.y + k * r.rise)
        m.quads("Aisle_Pale", [[p3(front, a, *q[0]), p3(front, b, *q[0]), p3(front, b, *q[1]), p3(front, a, *q[1])]], [[(0, 1), (0.5, 1), (0.5, 0), (0, 0)]], 0.9)


def skirt(m: Mesh, x, one, two, low):
    """Closes the gap on a line across the pitch where two banks meet whose rows are not as high. Each is a front line and its banks."""

    def profile(front, place, banks):
        knots = [(float(front.at(place, d)[1]), y) for rows in banks for d, y in [(r.d, r.y) for r in rows] + [(rows[-1].d + rows[-1].go, rows[-1].y + rows[-1].rise)]]
        return lambda z: np.interp(z, *zip(*knots))

    first, second = profile(*one), profile(*two)
    z = np.linspace(NEAR + 1.0, 66.0, 9 if low else 27)
    for u, v in zip(z[:-1], z[1:]):
        q = np.array([[first(u), second(u)], [first(v), second(v)]])
        lo, hi = q.min(axis=1) - 0.5, q.max(axis=1) + 0.04
        m.quad("Parapet", (x, lo[0], u), (x, lo[1], v), (x, hi[1], v), (x, hi[0], u), shade=0.85)


def raking_wall(m: Mesh, front, rows, side, *, y0=0.0, parapet=0.95, wide=0.16, low=False):
    """A white wall that climbs with the rows, between two stands."""
    for e in (-wide, wide):
        flank(m, front, rows, aside(front, side, e) if callable(side) else side + e, "Parapet", y0=y0, parapet=parapet, every=6 if low else 3, shade=0.9)
    line = [rows[0], *rows[3:-2:6], rows[-1]]
    top = [p3(front, side, r.d + (r.go if r is rows[-1] else 0), r.y + parapet + 0.02 + (r.rise if r is rows[-1] else 0)) for r in line]
    for u, v in zip(top[:-1], top[1:]):
        m.beam("Parapet", u, v, wide * 1.25, 4)


def platform(m: Mesh, front, rows, s0, s1, first, last, crowd, section, low, away=0):
    """A white deck for wheelchairs in place of a few rows, with pairs of seats on it. Gives the gap to cut from the rows."""
    floor = rows[first].y + 0.35
    d0, d1 = rows[first].d - (0.75 if first == 0 else 0.0), rows[last].d + STEP
    band(m, front, s0, s1, d0, floor, d1, floor, "Concrete_Light")
    band(m, front, s0, s1, d1, floor, d1, rows[last].y + rows[last].rise + 0.45, "Parapet")
    band(m, front, s0, s1, d1, rows[last].y + rows[last].rise + 0.45, d1 + 0.2, rows[last].y + rows[last].rise + 0.45, "Parapet")
    if first:
        band(m, front, s0, s1, d0, rows[first].y - 0.3, d0, floor + 0.25, "Parapet", shade=0.9)
    for s in (s0, s1):
        m.polygon("Parapet", [p3(front, s, d0, rows[first].y - 0.1), p3(front, s, d1, rows[last].y), p3(front, s, d1, rows[last].y + 1.0), p3(front, s, d0, rows[first].y + 0.9)], shade=0.85)
    row = [Row(d0 + 0.9, floor, STEP, 0.0)]
    spots = [Block(float(s), float(s) + 1.0, section, away) for s in np.arange(s0 + 1.2, s1 - 1.6, 2.5)]
    for b in spots:
        tier(m, front, row, [b], crowd, seat="Seats_Blue", aisle="Aisle_Pale", low=low, pitch=0.5)
    return Way((s0 + s1) / 2, (s1 - s0) / 2 * front.stretch((s0 + s1) / 2, 0), first, last)


def bank(m: Mesh, crowd, low, front, rows, edges, sections, ways=(), gaps=(), *, seat="Seats_Blue", ao=(0.97, 0.16), row0=0, index=0, away=lambda x, z: 0, high=2.1, parapet=0.45, shade=1.0):
    """Rows with their aisles, ways in and platforms."""
    for w in ways:
        way_in(m, front, rows, w, frame="Parapet", high=high, parapet=parapet, shade=shade)
    tier(m, front, rows, bays(front, edges, sections, away), crowd, seat=seat, aisle="Aisle_Pale", ways=[*ways, *gaps], index=index, ao=lambda k: ao[0] - ao[1] * k, low=low, pitch=0.5, row0=row0)
    if low:
        a, b = (e(rows[0].d) if callable(e) else e for e in (edges[0], edges[-1]))
        underlay(m, front, a, b, rows)


# --------------------------------------------------------------------------
def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    number = Numbers()
    apron(m, "Verge", [[FRONT.at(s, -3.4) for s in FRONT.k], [FRONT.at(s, 0.1) for s in FRONT.k]], -0.06)
    for a, b in ((-WAY_OUT, FRONT.SW0 - L), (WAY_OUT, FRONT.SW0)):
        a, b = min(a, b), max(a, b)
        band(m, FRONT, a, b, 0, -0.1, 0, 0.95, "Wall_Front")
        band(m, FRONT, a, b, 0, 0.95, 0.16, 0.95, "Parapet", shade=0.9)
        band(m, FRONT, a, b, 0.16, 0.95, 0.16, 0.2, "Parapet", shade=0.8)
        band(m, FRONT, a, b, 0.16, 0.25, 1.1, 0.32, "Front_Blue", shade=0.9)
    west(m, crowd, low, number)
    north_end(m, crowd, low, number)
    east(m, crowd, low, number)
    south_bank(m, crowd, low, number)
    upper(m, crowd, low, number)


def back_wall(m: Mesh, front, a, b, rows, top=12.1):
    """The white parapet behind the last of the lower rows."""
    d, y = back(rows)
    band(m, front, a, b, d, y - 0.1, d, top, "Parapet", shade=0.92)
    band(m, front, a, b, d, top, d + 0.35, top, "Parapet")


def west(m: Mesh, crowd: Crowd, low: bool, number):
    """The main stand: a lounge behind dark glass over the players' way out, and plain banks on both sides of it."""
    n = FRONT.near
    # Beside the south bank.
    a, b = SW_SEAM, MID_S
    a_ = lambda d: SW_SEAM(d) - L
    edges = [aside(FRONT, a_, 0.2), n(51.4), n(35.7), aside(FRONT, b, -0.2)]
    bank(m, crowd, low, FRONT, LONG, edges, number.take(3), [Way(n(x), 1.3, 4, 8) for x in (51.4, 35.7)])
    back_wall(m, FRONT, a_(25.9), b(25.9), LONG)
    # The middle, with the press and the guests' seats in front of the glass.
    out = way_out(FRONT, LONG)
    edges = [aside(FRONT, MID_S, 0.2), n(19.5), n(9.6), n(-9.6), n(-19.5), aside(FRONT, MID_N, -0.2)]
    lo, hi = LONG[:15], LONG[15:21]
    tier(m, FRONT, lo, bays(FRONT, edges, number.take(5)), crowd, seat="Seats_Blue", aisle="Aisle_Pale", ways=out, ao=lambda k: 0.97 - 0.1 * k, low=low, pitch=0.5)
    tier(m, FRONT, hi, bays(FRONT, edges, number.take(5)), crowd, seat="Seats_Lounge", aisle="Aisle_Pale", ao=lambda k: 0.88 - 0.08 * k, low=low, pitch=0.62, row0=15)
    players_way_out(m, FRONT, LONG, 8.8, "Parapet", low=low)
    if low:
        last = out[0].last
        for u, v in ((MID_S(8), -WAY_OUT), (WAY_OUT, MID_N(8))):
            underlay(m, FRONT, u, v, LONG[: last + 1])
        underlay(m, FRONT, MID_S(14), MID_N(14), LONG[last + 1 : 21])
    d, y = back(hi)
    y += hi[-1].rise
    u, v = MID_S(20) + 0.1, MID_N(20) - 0.1
    band(m, FRONT, u, v, d, y, 23.2, y, "Concrete_Dark", shade=0.9)
    for r in hi[::2]:
        band(m, FRONT, MID_S(14) + 0.6, MID_N(14) - 0.6, r.d + 0.02, r.y, r.d + 0.02, r.y + 0.72, "Back_Dark", shade=0.9)
    band(m, FRONT, u, v, 23.2, y, 23.2, 8.25, "Glass_Dark", shade=1.0)
    band(m, FRONT, u, v, 21.9, 8.2, 23.2, 8.2, "Back_Dark", shade=0.7)
    band(m, FRONT, u, v, 21.9, 8.2, 21.9, 8.85, "Parapet")
    band(m, FRONT, u, v, 21.9, 8.85, 22.3, 8.85, "Parapet")
    for x in np.arange(-28, 28.1, 7.0):
        m.beam("Parapet", p3(FRONT, n(x), 22.6, y), p3(FRONT, n(x), 22.6, 8.2), 0.16, 4)
    edges = [aside(FRONT, MID_S, 0.2), *(n(x) for x in (17.5, 6.0, -6.0, -17.5)), aside(FRONT, MID_N, -0.2)]
    bank(m, crowd, low, FRONT, MID, edges, number.take(5), row0=21, ao=(0.85, 0.1))
    back_wall(m, FRONT, MID_S(26.5), MID_N(26.5), MID)
    # Beside the north end, with a gangway across.
    a, b = MID_N, FRONT.NW0
    edges = [aside(FRONT, a, 0.2), n(-36.0), n(-44.3), b - HALF]
    bank(m, crowd, low, FRONT, LONG_A, edges, number.take(3))
    gangway(m, FRONT, LONG_A, LONG_B, a(17), b, [], low)
    bank(m, crowd, low, FRONT, LONG_B, [aside(FRONT, a, 0.2), n(-36.0), n(-51.0), b], number.take(3), [Way(n(-36.0), 1.3, 0, 3)], row0=20, ao=(0.82, 0.1))
    back_wall(m, FRONT, a(25.9), b, LONG_B)
    for rows in (LONG_A, LONG_B):
        stairs(m, FRONT, rows, b - HALF if rows is LONG_A else b - 0.1, b, low)
    raking_wall(m, FRONT, LONG, MID_S, low=low)
    raking_wall(m, FRONT, LONG, MID_N, low=low)


def gangway(m: Mesh, front, one, two, a, b, ways, low):
    """The level way between two banks, and the white wall in front of the second one."""
    d, y = back(one)
    y += one[-1].rise
    band(m, front, a, b, d, y, two[0].d - 0.05, y, "Concrete_Light", shade=0.9)
    fronted(m, front, a, b, two[0].d - 0.05, y, two[0].y + 0.3, ways)
    rails(m, front, a, b, two[0].d + 0.05, two[0].y + 0.3, low, 0.5)


def visitors(x, z):
    """Visiting fans have the lower corner between the north and the east, and the one above it when they get more tickets."""
    if x < -44 and z < -22.6:
        return 0x10
    return 0


def north_end(m: Mesh, crowd: Crowd, low: bool, number):
    """The north end: one bank behind the goal, and two corners that have a gangway across."""
    z = end_north
    # North-west corner, with the vehicles' way in.
    gate = Way(end_nw(47), 2.5, 0, 12)
    edges = [END_NW0 + HALF, end_nw(23), end_nw(74), z(30.5), HOME_N]
    bank(m, crowd, low, END, NORTH_A, edges, number.take(4), [gate], high=3.5, parapet=0.3)
    ways = [Way(end_nw(34), 1.3, 0, 3), Way(z(30.3), 1.3, 0, 3)]
    gangway(m, END, NORTH_A, NORTH_B, END_NW0, HOME_N, [], low)
    bank(m, crowd, low, END, NORTH_B, [END_NW0 + 0.2, end_nw(34), end_nw(62), z(30.3), HOME_N], number.take(4), ways, row0=16, ao=(0.82, 0.1))
    back_wall(m, END, END_NW0, HOME_N, NORTH_B)
    stairs(m, END, NORTH_A, END_NW0, END_NW0 + HALF, low)
    # Behind the goal.
    decks = [platform(m, END, NORTH_ROWS, z(u), z(v), 0, 2, crowd, number.take(1)[0], low) for u, v in ((23.4, 12.4), (-11.8, -21.8))]
    edges = [HOME_N, *(z(v) for v in (20.0, 7.1, -6.9, -19.0)), HOME_S]
    ways = [Way(z(7.1), 1.3, 4, 8), Way(z(-6.9), 1.3, 4, 8)]
    bank(m, crowd, low, END, NORTH_ROWS, edges, number.take(5), ways, decks)
    back_wall(m, END, HOME_N, HOME_S, NORTH_ROWS)
    skirt(m, HUB_N, (FRONT, FRONT.NW0, (LONG_A, LONG_B)), (END, END_NW0, (NORTH_A, NORTH_B)), low)
    for s, t in ((HOME_N, -1), (HOME_S, 1)):
        raking_wall(m, END, NORTH_ROWS, s, low=low)
        # The bank in the middle stands a little higher than the gangway beside it.
        d = NORTH_B[0].d
        m.quad("Parapet", p3(END, s + t * 0.17, d - 1.5, 5.5), p3(END, s + t * 0.17, d + 0.2, 5.5), p3(END, s + t * 0.17, d + 0.2, 8.6), p3(END, s + t * 0.17, d - 1.5, 8.2), shade=0.85)
    # North-east corner, where the visiting fans sit.
    edges = [HOME_S + 0.2, z(-30.2), end_ne(22), end_ne(58), aside(END, NE_SEAM, -0.2)]
    bank(m, crowd, low, END, NORTH_A, edges, number.take(4), away=visitors)
    ways = [Way(z(-30.2), 1.3, 0, 3), Way(end_ne(47), 1.3, 0, 3)]
    gangway(m, END, NORTH_A, NORTH_B, HOME_S, NE_SEAM(13.5), [], low)
    bank(m, crowd, low, END, NORTH_B, [HOME_S + 0.2, z(-30.2), end_ne(20), end_ne(47), aside(END, NE_SEAM, -0.2)], number.take(4), ways, row0=16, ao=(0.82, 0.1), away=visitors)
    back_wall(m, END, HOME_S, NE_SEAM(19.5), NORTH_B)
    raking_wall(m, END, NORTH_ROWS, NE_SEAM, low=low)


def east(m: Mesh, crowd: Crowd, low: bool, number):
    """The east: one deep bank, with a white deck at the front and another one halfway up."""
    f = FRONT.far
    decks = [platform(m, FRONT, LONG, f(-14.2), f(18.6), 0, 2, crowd, number.take(1)[0], low), platform(m, FRONT, LONG, f(-12.6), f(14.8), 19, 22, crowd, number.take(1)[0], low)]
    ways = [Way(f(x), 1.3, 4, 8) for x in (-34.6, -20.1, 22.2, 36.7, 50.6)]
    ways += [Way(f(x), 1.3, 3, 6) for x in (-5.8, 7.9)] + [Way(f(x), 1.3, 23, 26) for x in (-5.2, 7.9)] + [Way(f(21.7), 1.3, 21, 24)]
    aisles = [-41.5, -34.6, -27.4, -20.1, -13.0, 1.0, 15.0, 22.2, 29.5, 36.7, 43.8, 50.6]
    edges = [aside(FRONT, NE_SEAM_EAST, 0.2), *(f(x) for x in aisles), aside(FRONT, SE_SEAM, -0.2)]
    bank(m, crowd, low, FRONT, LONG, edges, number.take(len(edges) - 1), ways, decks)
    back_wall(m, FRONT, NE_SEAM_EAST(25.9), SE_SEAM(25.9), LONG)


def south_bank(m: Mesh, crowd: Crowd, low: bool, number):
    """The south: one single bank. The lower part runs round both corners and ends at a walk."""
    a, b, s = SE_SEAM, SW_SEAM, FRONT.south
    aisles = [FRONT.turn("SE", 45), FRONT.turn("SE", 80), *(s(z) for z in (-22.5, -7.5, 7.5, 22.5)), FRONT.turn("SW", 10), FRONT.turn("SW", 45)]
    ways = [Way(v, 1.35, 7, 11) for v in aisles]
    bank(m, crowd, low, FRONT, SOUTH_ROWS, [aside(FRONT, a, 0.2), *aisles, aside(FRONT, b, -0.2)], number.take(len(aisles) + 1), ways)
    for side in (a, b):
        raking_wall(m, FRONT, SOUTH_ROWS, side, low=low)
    # The walk between its two parts.
    d, y = back(SOUTH_ROWS)
    y = 11.6
    turns = [("SE", t) for t in np.linspace(30, 90, 6)] + [("SW", t) for t in np.linspace(0, 60, 6)]
    inner, outer = [FRONT.at(FRONT.turn(c, t), d) for c, t in turns], [UP.at(UP.turn(c, t), 0.0) for c, t in turns]
    lay = lambda line, h: [(float(x), h, float(z_)) for x, z_ in line]
    m.grid("Concrete_Light", [lay(inner, y), lay(outer, y)], shade=0.9)
    m.grid("Parapet", [lay(inner, y - 0.6), lay(inner, y)], shade=0.8)


def up_edge(corner, d):
    """The top rows of the long sides end at a slope in the northern corners, where the glass of the north begins."""
    t = float(np.interp(d, [UPPER[SHORT].d, 24.2], [67.5, 52.4]))
    return UP.turn("NW", t) if corner == "NW" else UP.turn("NE", 90 - t)


DECK = (-24.6, 21.6)  # where the long sides have a deck for cameras in the upper tier


def upper(m: Mesh, crowd: Crowd, low: bool, number):
    """The upper tier: one datum all round. It hangs over the lower rows, but for the south, where it goes on from them."""
    near_x, far_x = [49.8, 34.9, 21.0, 6.5, -8.3, -23.3, -38.2, -52.6], [-51.9, -38.1, -23.1, -8.3, 6.5, 21.0, 34.9, 49.8]
    south_z = [-37.5, -22.5, -7.5, 7.5, 22.5, 37.5]
    north_z = [35.5, 21.4, 7.3, -7.1, -21.3, -35.3]
    # From the slope in the north-east all the way round to the one in the north-west.
    aisles = [UP.turn("NE", 22.5 + 24), UP.turn("NE", 72), *(UP.far(x) for x in far_x), UP.turn("SE", 24), UP.turn("SE", 50), UP.turn("SE", 74)]
    aisles += [*(UP.south(z) for z in south_z[1:-1]), UP.turn("SW", 16), UP.turn("SW", 40), UP.turn("SW", 66)]
    aisles += [UP.near(x) + UL for x in near_x] + [UP.turn("NW", 18) + UL, UP.turn("NW", 43.5) + UL]
    start, stop = (lambda d: up_edge("NE", d) + 0.3), (lambda d: up_edge("NW", d) + UL - 0.3)
    rows = UPPER[FIRST:]
    mids = [*(UP.near(x) + UL for x in near_x[2:6]), *(UP.far(x) for x in far_x[2:6])]
    ways = [Way(s, 1.35, 8, 11) if any(abs(s - v) < 0.1 for v in mids) else Way(s, 1.35, 2, 6) for s in aisles]
    decks = [camera_deck(m, UP.near(DECK[1]) + UL, UP.near(DECK[0]) + UL, low), camera_deck(m, UP.far(DECK[0]), UP.far(DECK[1]), low)]
    bank(m, crowd, low, UP, rows, [start, *aisles, stop], number.take(len(aisles) + 1), ways, decks, index=1, ao=(0.93, 0.22), away=lambda x, z: 0x20 if x < -44 and z < 0 else 0)
    # The first rows of the south, which the other sides don't have.
    a, b = UP.turn("SE", 24), UP.turn("SW", 66)
    inner = [s for s in aisles if a + 1 < s < b - 1]
    bank(m, crowd, low, UP, UPPER[:FIRST], [a + 0.2, *inner, b - 0.2], number.take(len(inner) + 1), index=1, ao=(0.95, 0.02))
    for u, v, name in ((a, UP.turn("SE", 74), "Front_Blue"), (UP.turn("SE", 74), UP.turn("SW", 16), "Parapet"), (UP.turn("SW", 16), b, "Front_Blue")):
        fronted(m, UP, u, v, -0.05, 11.6, 13.55, [], name)
    for s in (a, b):
        raking_wall(m, UP, UPPER[:FIRST], s, y0=11.0, low=True)
        m.quad("Parapet", p3(UP, s, 0, 11.0), p3(UP, s, 3.0, 11.0), p3(UP, s, 3.0, 15.4), p3(UP, s, 0, 13.6), shade=0.85)
    # The north, with fewer rows.
    a, b = UP.turn("NW", 67.5), UP.turn("NE", 22.5)
    rows = UPPER[FIRST:SHORT]
    edges = [a, *(UP.north(z) for z in north_z), b]
    ways = [Way(UP.north(z), 1.35, 0, 3) for z in north_z]
    bank(m, crowd, low, UP, rows, edges, number.take(len(edges) - 1), ways, index=1, ao=(0.93, 0.14))
    d, y = back(rows)
    band(m, UP, a, b, d, y - 0.1, d, 24.5, "Parapet", shade=0.95)
    band(m, UP, a, b, d, 24.5, d + 0.35, 24.5, "Parapet")
    band(m, UP, a, b, d + 0.35, 24.5, d + 0.35, 20.0, "Back_Dark")
    for corner, t in (("NW", 1), ("NE", -1)):
        end = UP.turn(corner, 67.5 if t > 0 else 22.5)
        stairs(m, UP, rows, *sorted((end, end - t * 0.3)), low)
        tall = UPPER[SHORT:]
        side = lambda d, corner=corner: up_edge(corner, d)
        raking_wall(m, UP, tall, side, y0=22.0, parapet=1.3, low=low)
        # Behind the slope a wall closes the gap to the shell.
        q = [p3(UP, side, r.d + r.go, r.y + 1.4) for r in tall[::3]] + [p3(UP, side, 24.3, TOP_WALL)]
        for u, v in zip(q[:-1], q[1:]):
            m.quad("Parapet", u, v, (v[0], 22.5, v[2]), (u[0], 22.5, u[2]), shade=0.8)
            u, v = (np.subtract(e, (0.25, 0.0, 0.0)) for e in (u, v))
            m.quad("Back_Dark", u, v, (v[0], 20.0, v[2]), (u[0], 20.0, u[2]), shade=0.8)
    # The white wall behind the last rows.
    d, y = back(UPPER)
    a, b = up_edge("NE", 24.2), up_edge("NW", 24.2) + UL
    band(m, UP, a, b, d, y - 0.1, d, TOP_WALL, "Parapet", shade=0.9)
    band(m, UP, a, b, d, TOP_WALL, d + 0.4, TOP_WALL, "Parapet")
    band(m, UP, a, b, d + 0.4, TOP_WALL, d + 0.4, 22.0, "Back_Dark", shade=0.8)
    # The ribbon of boards along the front of the tier, and the glass rooms under it.
    a, b = UP.turn("SW", 66) - UL, UP.turn("SE", 24)
    band(m, UP, a, b, 2.95, 13.9, 2.95, 15.3, "Ribbon")
    band(m, UP, a, b, 2.95, 15.3, 3.1, 15.3, "Parapet")
    band(m, UP, a, b, 3.1, 15.3, 3.1, 14.9, "Parapet", shade=0.8)
    rails(m, UP, a, b, 3.0, 15.3, low, 0.45)
    band(m, UP, a, b, 2.95, 13.9, 5.4, 13.9, "Back_Dark", shade=0.7)
    band(m, UP, a, b, 5.3, 11.9, 5.3, 13.9, "Glass_Dark")
    band(m, UP, a, b, 1.6, 11.85, 5.3, 11.85, "Concrete_Dark", shade=0.7)
    if not low:
        for s in np.arange(a + 2, b - 1, 7.0):
            m.beam("Parapet", p3(UP, float(s), 4.9, 11.9), p3(UP, float(s), 4.9, 13.9), 0.16, 4)


def camera_deck(m: Mesh, a, b, low):
    """A level deck for cameras in the middle of a long side, and the white walls behind it."""
    k0, k1 = FIRST + 2, FIRST + 7
    y = UPPER[k0].y
    d0, d1 = UPPER[k0].d, UPPER[k1].d + STEP
    band(m, UP, a, b, d0, y, d1, y, "Concrete_Light", shade=0.9)
    top = UPPER[k1 + 1].y + 0.4
    band(m, UP, a, b, d1, y, d1, top, "Parapet")
    band(m, UP, a, b, d1, top, d1 + 0.25, top, "Parapet")
    for s in (a, b):
        m.polygon("Parapet", [p3(UP, s, d0, y - 0.2), p3(UP, s, d1, y - 0.2), p3(UP, s, d1, top), p3(UP, s, d0, y + 0.9)], shade=0.85)
    n = 4
    for i in range(n):
        u, v = a + (b - a) * (i + 0.08) / n, a + (b - a) * (i + 0.92) / n
        band(m, UP, u, v, d0 + 1.0, y, d0 + 1.0, y + 0.8, "Front_Blue", shade=0.9)
        band(m, UP, u, v, d0 + 1.0, y + 0.8, d0 + 1.5, y + 0.8, "Front_Blue")
    rails(m, UP, a, b, d0 + 0.1, y, low, 0.9)
    return Way((a + b) / 2, (b - a) / 2, 2, 7)


# --------------------------------------------------------------------------
# The shell: it bulges outwards on both long sides, and its edge runs in a long curve on the plan.
EAVE = 103.3
OPEN_X, OPEN_Z = 58.7, 40.0  # the opening over the pitch
GLASS_X, GLASS_Z = 71.5, 52.8  # where the clear strip round it starts
NORTH_X = -98.0
widest = lambda x: EAVE - 0.0021 * x * x
# Places across it: metres inside its widest line, and height.
SKIN = [(3.7, 23.0), (1.5, 26.4), (0.25, 29.4), (0.0, 31.4), (0.55, 33.6), (1.9, 35.6), (3.8, 37.0), (6.2, 38.0)]


def roof_y(x, e):
    """The top of the roof, by place along the pitch and by metres inside the widest line."""
    rise = float(np.interp(x, [-98, -71.5, 71.5, 92.5, 116], [0, 0, 1.0, 0.45, -0.5]))
    return float(np.interp(e, [6.2, 14, 25.6, 44.4, 83.4], [38.0, 39.3, 40.7, 42.1, 43.0])) + rise * min(1.0, max(0.0, e - 6.2) / 40)


south_x = lambda y: 107.0 + (y - 24.0) * 0.475  # the south end leans out


def shell_strip(m: Mesh, name, x0, x1, side, rows, low, *, shade=1.0, inset=0.0):
    """One stretch of the shell's side, smooth across its height."""
    xs = np.linspace(x0, x1, max(3, int((x1 - x0) / (16 if low else 7))))
    grid = []
    for e, y in rows:
        line = []
        for x in xs:
            # Towards the south the sheets follow the lean of the end.
            px = x if x1 < 100 else x0 + (x - x0) / (x1 - x0) * (south_x(y) - x0)
            line.append((px, y, side * (widest(px) - e - inset)))
        grid.append(line)
    m.grid(name, grid, shade=shade, smooth=True)


PARTS = [("Left", NORTH_X, -GLASS_X), ("Side", -GLASS_X, GLASS_X), ("Right", GLASS_X, 110.0)]


def shell(m: Mesh, low: bool):
    """Scales of pale metal outside, a lining that lets the day through inside, and the roof with its clear strip."""
    side_node = {1: "Cutaway_Near_Roof", -1: "Cutaway_Far_Roof"}
    for part, x0, x1 in PARTS:
        for side in (1, -1):
            m.at(side_node[side] if part == "Side" else f"Cutaway_{part}_Roof")
            shell_strip(m, "Skin", x0, x1, side, SKIN, low)
            inner = [(4.6, 23.2), (2.4, 27.5), (1.2, 31.4), (2.6, 35.0), (7.0, 37.2)]
            shell_strip(m, "Skin_In", x0, x1, side, inner, low)
            shell_strip(m, "Back_Dark", x0, x1, side, [(3.7, 23.0), (16.0, 22.2)], low, shade=0.8)
            # The roof itself.
            xs = np.linspace(x0, x1 if x1 < 100 else south_x(42.0), max(3, int((x1 - x0) / (16 if low else 7))))
            reach = (lambda x: GLASS_Z) if part == "Side" else (lambda x: 0.0)
            f = np.linspace(0, 1, 4 if low else 7) ** 1.15
            top, under = [], []
            for g in f:
                row, lower = [], []
                for x in xs:
                    out = widest(x) - 6.2
                    z = out + (reach(x) - out) * g
                    y = roof_y(x, widest(x) - z)
                    row.append((x, y, side * z))
                    lower.append((x, y - 1.1, side * z))
                top.append(row)
                under.append(lower)
            m.grid("Roof_Pale", top, uv=[[(p[0] / 9.0, abs(p[2]) / 9.0) for p in row] for row in top], smooth=True)
            m.grid("Roof_Under", under, uv=[[(p[0] / 5.0, abs(p[2]) / 5.0) for p in row] for row in under], shade=0.62)
    clear_strip(m, low)
    # Small lamps under the lower edge, blue after dark.
    for part, x0, x1 in PARTS:
        for side in (1, -1):
            m.at(side_node[side] if part == "Side" else f"Cutaway_{part}_Roof")
            for x in np.arange(x0 + 2.2, min(x1, 106.0), 14.1 if low else 4.7):
                c = (x, 22.75, side * (widest(x) - 4.2))
                h = 0.75 if low else 0.5
                m.quad("Edge_Lamp", (c[0] - h, c[1] - h, c[2]), (c[0] + h, c[1] - h, c[2]), (c[0] + h, c[1] + h, c[2]), (c[0] - h, c[1] + h, c[2]))
    # A few small vents in the shoulder of the shell.
    for side in (1, -1):
        for x in () if low else (-62.0, -50.0, -24.0, -12.0, 0.0, 12.0, 24.0, 50.0, 62.0):
            m.at(side_node[side])
            e = [(float(np.interp(y, [h for _, h in SKIN], [v for v, _ in SKIN])), y) for y in (35.9, 36.6)]
            p = lambda u, k: (u, e[k][1], side * (widest(u) - e[k][0] + 0.06))
            m.quad("Lamp_Case", p(x, 0), p(x + 3.6, 0), p(x + 4.6, 1), p(x + 1.0, 1))
    # A walkway with rails runs along the shoulder of the roof.
    for side in (1, -1):
        m.at(side_node[side])
        line = [(x, roof_y(x, 9.0) + 0.5, side * (widest(x) - 9.0)) for x in np.linspace(-GLASS_X, GLASS_X, 9)]
        for a, b in zip(line[:-1], line[1:]):
            m.beam("Skin_Edge", a, b, 0.09, 3)
    # Solar panels over the south.
    m.at("Cutaway_Right_Roof")
    for k in range(15):
        x = 75.6 + k * 2.24
        cuts = np.linspace(-53, 53, 3 if low else 7)
        row = lambda u: [(u, roof_y(u, widest(u) - abs(z)) + 0.28, z) for z in cuts]
        m.grid("Solar", [row(x), row(x + 1.5)])


def edge_y(x):
    """The lip of the opening, which climbs towards the south."""
    return float(np.interp(x, [-OPEN_X, OPEN_X], [44.0, 45.0]))


def clear_strip(m: Mesh, low: bool):
    """Glass between slats all round the opening, mitred at its corners, with a slim steel lip."""
    foot = lambda x, z: roof_y(x, widest(x) - abs(z))
    runs = [("Near", (-1, 1), (1, 1)), ("Right", (1, 1), (1, -1)), ("Far", (1, -1), (-1, -1)), ("Left", (-1, -1), (-1, 1))]
    for node, a, b in runs:
        m.at(f"Cutaway_{node}_Roof")
        n = 4 if low else 12
        out = [(GLASS_X * (a[0] + (b[0] - a[0]) * f), GLASS_Z * (a[1] + (b[1] - a[1]) * f)) for f in np.linspace(0, 1, n + 1)]
        inn = [(OPEN_X * (a[0] + (b[0] - a[0]) * f), OPEN_Z * (a[1] + (b[1] - a[1]) * f)) for f in np.linspace(0, 1, n + 1)]
        outer, inner = [(x, foot(x, z), z) for x, z in out], [(x, edge_y(x), z) for x, z in inn]
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.array(out), axis=0), axis=1))]) / 9.3
        m.grid("Roof_Clear", [outer, inner], uv=[[(u, 2) for u in run], [(u, 0) for u in run]])
        for p, q in zip(inner[:-1], inner[1:]):
            m.beam("Steel_Truss", p, q, 0.26, 4)
            m.beam("Steel_Truss", np.subtract(p, (0, 1.2, 0)), np.subtract(q, (0, 1.2, 0)), 0.12, 3)
        for p, q in zip(outer[:-1], outer[1:]):
            m.beam("Steel_Truss", p, q, 0.2, 4)
        # The slats lie along the strip, one above the other.
        count = 5 if low else 13
        for k in range(1, count):
            g = k / count
            a0, a1, b0, b1 = (np.add(p, np.subtract(q, p) * h) + (0, 0.12, 0) for p, q in ((outer[0], inner[0]), (outer[-1], inner[-1])) for h in (g, g + 0.026))
            m.quad("Steel_Truss", a0, b0, b1, a1)
        if not low:
            for p, q in zip(outer[1:-1], inner[1:-1]):
                m.beam("Steel_Truss", np.subtract(p, (0, 0.25, 0)), np.subtract(q, (0, 0.25, 0)), 0.11, 3)


def side_trusses(m: Mesh, low: bool):
    """Twelve trusses on each long side reach out over the seats, with lamps in rows between them."""
    for side, node in ((1, "Near"), (-1, "Far")):
        m.at(f"Cutaway_{node}_Roof")
        xs = [54.1 - 9.3 * k for k in range(12)]
        for x in xs:
            top = lambda z: (edge_y(x) - 0.3 - (z - OPEN_Z) * 0.11) if z < GLASS_Z else roof_y(x, widest(x) - z) - 1.3
            low_y = lambda z: float(np.interp(z, [OPEN_Z, GLASS_Z, 88.0, 94.0], [edge_y(x) - 1.2, 39.1, 32.2, 31.8]))
            p = lambda z, y: (x, y, side * z)
            knots = [OPEN_Z, 46.4, GLASS_Z, 61.5, 70.5, 79.5, 88.0, 94.0]
            for a, b in zip(knots[:-1], knots[1:]):
                m.beam("Steel_Truss", p(a, low_y(a)), p(b, low_y(b)), 0.17, 4)
                if a >= GLASS_Z:
                    m.beam("Steel_Deep", p(a, top(a)), p(b, top(b)), 0.2, 4)
                if not low:
                    mid = (a + b) / 2
                    m.beam("Steel_Truss", p(a, low_y(a)), p(mid, top(mid)), 0.09, 3)
                    m.beam("Steel_Truss", p(mid, top(mid)), p(b, low_y(b)), 0.09, 3)
            m.beam("Steel_Deep", p(94.0, 31.8), p(90.5, 24.0), 0.24, 4)
        for z, drop in ((GLASS_Z, 0.0), (70.5, 0.0), (88.0, 0.0)):
            h = float(np.interp(z, [GLASS_Z, 88.0], [39.1, 32.2])) - drop
            m.beam("Steel_Truss", (-60.0, h, side * z), (60.0, h, side * z), 0.13, 4)
        for z, h in ((54.4, 39.0), (63.0, 37.1)):
            m.beam("Lamp_Case", (-50.0, h, side * z), (55.0, h, side * z), 0.08, 3)
            for x in np.arange(-48, 54, 3.1 if not low else 9.3):
                lamp(m, (x, h - 0.3, side * z), (0, -0.85, -side), 0.3 if not low else 0.75)


def lamp(m: Mesh, c, aim, half):
    """One lamp: a bright face turned to the pitch, with its case behind."""
    c, aim = np.asarray(c, float), np.asarray(aim, float)
    aim = aim / np.linalg.norm(aim)
    side = np.cross(aim, (0, 1, 0))
    side /= np.linalg.norm(side)
    up = np.cross(side, aim)
    q = [c - side * half * 1.5 - up * half, c + side * half * 1.5 - up * half, c + side * half * 1.5 + up * half, c - side * half * 1.5 + up * half]
    m.quad("Floodlight_Emissive", *q)
    m.quad("Lamp_Case", *(v - aim * 0.1 for v in q))


def end_trusses(m: Mesh, low: bool):
    """The long trusses that carry the roof over both ends, from one side of the shell to the other."""
    for node, x, half, y0, y1 in (("Left", -60.2, 80.0, 31.2, 43.0), ("Left", -75.0, 76.0, 31.2, 41.4), ("Right", 62.5, 82.0, 32.5, 43.6), ("Right", 74.8, 78.0, 32.5, 42.4), ("Right", 86.8, 72.0, 32.5, 42.0)):
        m.at(f"Cutaway_{node}_Roof")
        first = abs(x) < 63
        count = 8 if low else 16
        z = np.linspace(-half, half, count + 1)
        # The upper line follows the roof down to both sides.
        top = [min(y1, roof_y(x, max(0.0, widest(x) - abs(v))) - 1.3) for v in z]
        name = "Steel_Truss" if first else "Steel_Deep"
        m.beam(name, (x, y0, -half), (x, y0, half), 0.24, 4)
        m.beam(name, (x - 0.9, y0 + 0.1, -half), (x - 0.9, y0 + 0.1, half), 0.1, 3)
        for k in range(count):
            a, b = (x, top[k], z[k]), (x, top[k + 1], z[k + 1])
            m.beam(name, a, b, 0.22, 4)
            inwards = abs(z[k + 1]) < abs(z[k])
            u, v = ((a, (x, y0, z[k + 1])) if inwards else ((x, y0, z[k]), b))
            m.beam(name, u, v, 0.14, 3)
            m.beam(name, (x, y0, z[k]), a, 0.11, 3)
        step = 3.2 if not low else 9.6
        for v in np.arange(-44, 44.1, step):
            if x in (-75.0, 74.8):
                lamp(m, (x + math.copysign(0.9, x), y0 - 0.1, v), (-math.copysign(1, x), -0.85, 0.0), 0.3 if not low else 0.75)


def outline(x, y):
    """How far out the shell reaches at a height, for the glass that closes its ends."""
    e, h = zip(*SKIN)
    if y <= h[-1]:
        return widest(x) - float(np.interp(y, h, e))
    lo, hi = 0.0, widest(x) - 6.2
    for _ in range(30):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if roof_y(x, widest(x) - mid) > y else (lo, mid)
    return lo


def glass_ends(m: Mesh, low: bool):
    """The walls of glass in the north and the south, with their frames."""
    for node, name, plane in (("Left", "Glass_North", lambda y: -96.8), ("Right", "Glass_South", lambda y: south_x(y) - 1.0)):
        m.at(f"Cutaway_{node}_Roof")
        levels = [23.5, 27.3, 31.1, 34.9, 37.6, 39.6, 41.0, 41.9]
        edge = NORTH_X if node == "Left" else 110.0
        half = [max(0.5, outline(edge, y) - 0.4) for y in levels]
        n = 4 if low else 8
        rows = [[(plane(y), y, h * f) for f in np.linspace(-1, 1, n + 1)] for y, h in zip(levels, half)]
        m.grid(name, rows, uv=[[(p[2] / 4.66, -p[1] / 7.6) for p in row] for row in rows])
        # Frames: level rails and posts.
        for y, h in zip(levels[:4], half[:4]):
            m.beam("Steel_Truss", (plane(y) + 0.3, y, -h), (plane(y) + 0.3, y, h), 0.13, 3)
        if not low:
            for z in np.arange(-69.9, 70, 9.32):
                y1 = next((y for y, h in zip(reversed(levels), reversed(half)) if h >= abs(z)), 31.1)
                m.beam("Steel_Truss", (plane(23.5) + 0.3, 23.5, z), (plane(y1) + 0.3, y1, z), 0.12, 3)
        # The rim of the shell round the glass.
        rim = [(edge if node == "Left" else south_x(y), y, outline(edge, y)) for y in (23.0, 26.4, 29.4, 31.4, 33.6, 35.6, 37.0, 38.0, 39.3, 40.6, 41.6)]
        for side in (1, -1):
            pts = [(x, y, z * side) for x, y, z in rim]
            for a, b in zip(pts[:-1], pts[1:]):
                m.beam("Skin_Edge", a, b, 0.42, 4)
        last = rim[-1]
        mid = (last[0], roof_y(last[0], widest(last[0])), 0.0)
        m.beam("Skin_Edge", last, mid, 0.42, 4)
        m.beam("Skin_Edge", (last[0], last[1], -last[2]), mid, 0.42, 4)
        if node == "Right":
            # Bands of slats stand in front of the glass.
            for y in (26.6, 30.4, 34.2):
                h = outline(edge, y) - 3.0
                m.quad("Louvres", (south_x(y) + 0.5, y, -h), (south_x(y) + 0.5, y, h), (south_x(y + 1.1) + 0.5, y + 1.1, h), (south_x(y + 1.1) + 0.5, y + 1.1, -h))


def screens(m: Mesh):
    """The two wide screens hang in front of the trusses at both ends. The game's picture is two to one, so it fills the middle."""
    y0, y1, wide = 32.3, 41.6, 16.2
    half = (y1 - y0)
    for node, name, x in (("Left", "NW", -59.3), ("Right", "SE", 61.5)):
        m.at(f"Cutaway_{node}_Roof")
        s = 1 if x < 0 else -1  # towards the pitch
        m.box("Lamp_Case", (min(x, x - s * 0.9), y0 - 0.25, -wide - 0.25), (max(x, x - s * 0.9), y1 + 0.25, wide + 0.25))
        f = x + s * 0.04
        m.quad("Screen_Side", (f, y0, s * wide), (f, y0, s * half), (f, y1, s * half), (f, y1, s * wide))
        m.quad("Screen_Side", (f, y0, -s * half), (f, y0, -s * wide), (f, y1, -s * wide), (f, y1, -s * half))
        screen(m, name, (f, y0, s * half), (f, y0, -s * half), (f, y1, -s * half), (f, y1, s * half))


# --------------------------------------------------------------------------
def piers(m: Mesh, a, b, y0, y1, low, seed, out=0.45):
    """A wall of brick piers of many widths, with black ribbed panels between them. Seen from outside a is on the left."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    size = np.linalg.norm(b - a)
    t = (b - a) / size
    n = np.array([-t[1], t[0]])
    if n @ ((a + b) / 2) < 0:
        n = -n
    p = lambda s, e, y: (a[0] + t[0] * s + n[0] * e, y, a[1] + t[1] * s + n[1] * e)
    m.quad("Panel_Ribbed", p(0, 0, y0), p(size, 0, y0), p(size, 0, y1 - 0.25), p(0, 0, y1 - 0.25))
    m.quad("Panel_Black", p(0, -0.6, y1 - 0.25), p(size, -0.6, y1 - 0.25), p(size, 0, y1 - 0.25), p(0, 0, y1 - 0.25))
    if y0 == FOOT:
        m.quad("Foot_Light", p(0, 0.06, LEVEL), p(size, 0.06, LEVEL), p(size, 0.06, LEVEL + 0.35), p(0, 0.06, LEVEL + 0.35))
    rng = np.random.default_rng(seed)
    s, w = 0.0, 4.2  # a broad pier at each corner
    while s < size - 0.6:
        e = min(size, s + w)
        if size - e < 4.6:
            e = size if size - s < 9 else e
        high = y1 + (0.3 if rng.random() < 0.5 else 0.0)
        m.quad("Brick_Pier", p(s, out, y0), p(e, out, y0), p(e, out, high), p(s, out, high))
        m.quad("Brick_Pier", p(s, out, high), p(e, out, high), p(e, -0.3, high), p(s, -0.3, high), shade=0.95)
        if not low:
            for u in (s, e):
                m.quad("Brick_Pier", p(u, out, y0), p(u, 0, y0), p(u, 0, high), p(u, out, high), shade=0.85)
        if e >= size:
            break
        gap = rng.choice([0.7, 0.9, 1.3, 1.8])
        s, w = e + gap, rng.choice([0.9, 1.3, 1.8, 2.6], p=[0.3, 0.35, 0.25, 0.1])
        if size - s < 5.4:
            s, w = min(s, size - 4.2), 9.0


def base(m: Mesh, low: bool):
    """The brick base, the black storey on top of it, and the glass boxes that stand out to the east and the west."""
    m.at("Bowl_Structure")
    x0, x1, zz, top = -87.6, 87.8, 105.0, 17.7
    for side in (1, -1):
        gap = 23.8 if side > 0 else 11.5
        box_lo, box_hi = (6.0, 17.0) if side > 0 else (FOOT, 12.1)
        for k, (u, v) in enumerate(((x0, -gap), (gap, x1))):
            piers(m, (u, side * zz), (v, side * zz), FOOT, top, low, 7 + k + (10 if side > 0 else 0))
        piers(m, (-gap, side * zz), (gap, side * zz), box_hi, top, low, 31 + side)
        if box_lo > 1:
            piers(m, (-gap, side * zz), (gap, side * zz), FOOT, box_lo, low, 41)
        # The box: a black frame round a wall of blue glass.
        z1 = side * 111.4
        for u in (-gap, gap):
            m.quad("Panel_Black", (u, box_lo, side * zz), (u, box_lo, z1), (u, box_hi, z1), (u, box_hi, side * zz), shade=0.95)
        m.quad("Panel_Black", (-gap, box_hi, side * zz), (gap, box_hi, side * zz), (gap, box_hi, z1), (-gap, box_hi, z1))
        m.quad("Back_Dark", (-gap, box_lo, side * zz), (gap, box_lo, side * zz), (gap, box_lo, z1), (-gap, box_lo, z1), shade=0.7)
        f = 0.9
        m.quad("Glass_Blue", (-gap + f, box_lo + (f if side > 0 else 0), z1 - side * 0.5), (gap - f, box_lo + (f if side > 0 else 0), z1 - side * 0.5), (gap - f, box_hi - f, z1 - side * 0.5), (-gap + f, box_hi - f, z1 - side * 0.5))
        for u0, u1, h0, h1 in ((-gap, -gap + f, box_lo, box_hi), (gap - f, gap, box_lo, box_hi), (-gap, gap, box_hi - f, box_hi), *([(-gap, gap, box_lo, box_lo + f)] if side > 0 else [])):
            m.quad("Panel_Black", (u0, h0, z1), (u1, h0, z1), (u1, h1, z1), (u0, h1, z1), shade=1.1)
        # The black storey, with long windows in it.
        u0, u1, z2 = x0 + 0.8, (x1 - 0.8 if side > 0 else 62.8), side * 104.0
        m.quad("Panel_Black", (u0, top - 0.3, z2), (u1, top - 0.3, z2), (u1, 21.9, z2), (u0, 21.9, z2))
        for w0, w1 in ((-67.0, -55.0), (-29.5, 30.3), (56.0, 79.0)) if side > 0 else ((-29.8, 29.8),):
            m.quad("Glass_Gallery", (w0, top + 0.1, z2 + side * 0.06), (w1, top + 0.1, z2 + side * 0.06), (w1, 21.6, z2 + side * 0.06), (w0, 21.6, z2 + side * 0.06))
        for u in (u0, u1):
            m.quad("Panel_Black", (u, top - 0.3, z2), (u, top - 0.3, side * 88.5), (u, 21.9, side * 88.5), (u, 21.9, z2), shade=0.95)
        m.quad("Flat_Grey", (u0, 21.9, z2), (u1, 21.9, z2), (u1, 21.9, side * 88.5), (u0, 21.9, side * 88.5))
        m.quad("Flat_Grey", (x0, top - 0.3, side * zz), (x1, top - 0.3, side * zz), (x1, top - 0.3, side * 88.5), (x0, top - 0.3, side * 88.5), shade=0.95)
    # Machines on the open roof in the south-east.
    for k in range(6):
        m.box("Concrete_Light", (65.5 + k * 3.5, top - 0.3, -101.0), (67.7 + k * 3.5, top + 1.1, -84.0), skip="y", shade=0.9)
    # North: the base, and a second storey of brick that stands on columns over the service road.
    for s in (1, -1):
        piers(m, (x0, s * 92.0), (x0, s * zz), FOOT, top, low, 51 + s)
        piers(m, (-97.8, s * 92.0), (x0, s * 92.0), 9.7, top, low, 61 + s, out=0.3)
    m.quad("Brick_Pier", (x0, FOOT, -92.0), (x0, FOOT, 92.0), (x0, 9.7, 92.0), (x0, 9.7, -92.0), shade=0.75)
    piers(m, (-97.8, -92.0), (-97.8, 92.0), 9.7, top, low, 71)
    m.quad("Back_Dark", (-97.8, 9.7, -92.0), (-97.8, 9.7, 92.0), (x0, 9.7, 92.0), (x0, 9.7, -92.0), shade=0.8)
    m.quad("Flat_Grey", (-97.8, top - 0.3, -92.0), (-97.8, top - 0.3, 92.0), (-94.0, top - 0.3, 92.0), (-94.0, top - 0.3, -92.0))
    m.quad("Panel_Black", (-94.0, top - 0.3, -78.0), (-94.0, top - 0.3, 78.0), (-94.0, 22.9, 78.0), (-94.0, 22.9, -78.0))
    m.quad("Back_Dark", (-96.8, 23.4, -79.0), (-96.8, 23.4, 79.0), (-94.0, 22.9, 78.0), (-94.0, 22.9, -78.0), shade=0.8)
    # South: brick at both corners, and between them the dark underside of the great bank.
    for s in (1, -1):
        piers(m, (x1, s * 70.0), (x1, s * zz), FOOT, top, low, 81 + s)
        m.quad("Panel_Black", (x1 - 0.8, top - 0.3, s * 74.0), (x1 - 0.8, top - 0.3, s * (104.0 if s > 0 else 72.0)), (x1 - 0.8, 21.9, s * (104.0 if s > 0 else 72.0)), (x1 - 0.8, 21.9, s * 74.0))
    piers(m, (x1, -70.0), (x1, 70.0), FOOT, 10.4, low, 91)
    # East of the black storey the roof lies open up to the back of the bowl.
    m.quad("Back_Dark", (62.0, top - 0.3, -88.4), (x1, top - 0.3, -84.0), (x1, 24.0, -84.0), (62.0, 24.0, -88.4), shade=0.9)
    m.quad("Back_Dark", (x1, top - 0.3, -84.0), (x1, top - 0.3, -72.0), (x1, 24.0, -72.0), (x1, 24.0, -84.0), shade=0.85)


def prow(m: Mesh, low: bool):
    """The south end: a glass gallery under the great bank, on raking white columns along the dock."""
    m.at("Bowl_Structure")
    zz = 70.7
    under = lambda x: float(np.interp(x, [80.0, 105.6], [10.4, 27.8]))
    cuts = [84.0, 95.0, 105.6]
    m.grid("Steel_Deep", [[(x, under(x), z) for z in np.linspace(-74, 74, 5)] for x in cuts], shade=0.9)
    for z in np.arange(-69.6, 70, 9.28):
        m.beam("Steel_Truss", (86.0, under(86.0) - 0.4, z), (105.4, under(105.4) - 0.4, z), 0.3, 4, round_=False)
    for s in (1, -1):
        # The sides under the shell: dark, and set back.
        m.polygon("Panel_Black", [(84.0, 13.0, s * 73.5), (106.0, 27.6, s * 73.5), (106.4, 31.0, s * 73.5), (84.0, 31.0, s * 73.5)], shade=0.8)
        m.quad("Back_Dark", (105.6, 27.8, 0), (105.6, 27.8, s * 74.0), (106.6, 24.0, s * 73.5), (106.6, 24.0, 0), shade=0.8)
    m.quad("Concrete_Light", (105.0, 27.9, -73.0), (105.0, 27.9, 73.0), (107.8, 27.9, 73.0), (107.8, 27.9, -73.0), shade=0.8)
    # The gallery.
    roof = [(87.0, 16.6), (107.0, 15.0)]
    q = lambda name, a, b, z0=-zz, z1=zz, shade=1.0: m.quad(name, (a[0], a[1], z0), (a[0], a[1], z1), (b[0], b[1], z1), (b[0], b[1], z0), shade=shade)
    q("Flat_Grey", roof[0], roof[1])
    q("Skin_Edge", (105.5, 10.4), (105.7, 11.0))
    q("Glass_Gallery", (105.7, 11.0), (106.9, 14.5))
    q("Skin_Edge", (106.9, 14.5), (107.0, 15.0))
    q("Back_Dark", (87.8, 10.4), (105.5, 10.4), shade=1.1)
    for s in (1, -1):
        # Pale metal wraps both of its ends and rises towards the brick.
        a = [(105.5, 10.4, s * zz), (106.9, 15.0, s * zz)]
        b = [(97.0, 12.6, s * 78.5), (98.0, 16.4, s * 79.5)]
        c = [(88.3, 14.6, s * 80.5), (88.3, 17.6, s * 80.5)]
        for u, v in ((a, b), (b, c)):
            m.quad("Mesh_Pale", u[0], v[0], v[1], u[1])
        m.polygon("Mesh_Pale", [(105.5, 10.4, s * zz), (97.0, 12.6, s * 78.5), (88.3, 14.6, s * 80.5), (87.8, 10.4, s * zz)], shade=0.7)
        m.polygon("Flat_Grey", [(107.0, 15.0, s * zz), (98.0, 16.4, s * 79.5), (88.3, 17.6, s * 80.5), (87.0, 16.6, s * zz)])
    # Columns: thick at the foot, slim at the top.
    m.at(bundle.OUTWORKS)
    for z in (4.8, 14.4, 24.0, 33.7, 43.3, 52.9, 62.6):
        for s in (1, -1):
            foot, head = np.array([98.0, FOOT, s * z]), np.array([106.9, 29.0, s * z])
            m.beam("Column_White", foot, head, 0.42, 6 if low else 10, r1=0.24)


def north_columns(m: Mesh, low: bool):
    m.at(bundle.OUTWORKS)
    for z in np.linspace(-88, 88, 9 if low else 20):
        m.beam("Steel_Grey", (-97.0, FOOT, z), (-97.0, 9.8, z), 0.35, 6 if low else 8)
    for z in np.linspace(-69.6, 69.6, 8 if low else 16):
        m.beam("Column_White", (-90.2, 17.4, z), (-96.9, 23.6, z), 0.3, 4 if low else 6)


def terrace(m: Mesh, low: bool):
    """Broad steps on the river side, for sitting on, up to a deck in front of the windows."""
    m.at(bundle.OUTWORKS)
    count = 6
    for i in range(count):
        y0, y1 = i * 0.98 + LEVEL, (i + 1) * 0.98 + LEVEL
        front, half = 129.0 - 2.2 * i, 86.5 - 6.3 * i
        plan = [(-half, 105.3), (half, 105.3), (half - 1.5, front), (-half + 1.5, front)]
        m.block("Steps", plan, y0 if i else FOOT, y1, 0.97, drop="y")
    for x in (-34.0, 0.0, 34.0) if not low else ():
        for i in range(count * 2):
            f = 129.0 + 1.1 - 1.1 * i
            m.box("Concrete_Light", (x - 2.4, i * 0.49 + LEVEL - 0.3, f - 1.1), (x + 2.4, (i + 0.5) * 0.49 + LEVEL + 0.1, f), skip="y")
    top = count * 0.98 + LEVEL
    for a, b in (((-53.5, 105.5), (-53.5, 117.6)), ((53.5, 105.5), (53.5, 117.6))):
        m.beam("Rail", (a[0], top + 1.0, a[1]), (b[0], top + 1.0, b[1]), 0.05, 3)


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    """The dock: paving on all sides, the river in the west, a dock basin in the south, the old wall and its tower in the east."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1878)
    y, sea = LEVEL, -3.2
    at = lambda name, plan, h: m.slab(name, plan, h)
    at("Water", [(-760, 60), (760, 60), (760, 760), (-760, 760)], sea)
    at("Water", [(100, -182), (420, -182), (420, 80), (100, 80)], sea + 0.01)
    edge = [(-104, 141), (-96, 145), (96, 145), (108, 138), (115.5, 126)]
    at("Plaza", [(-104, -188), (115.5, -188), (115.5, 126), (108, 138), (96, 145), (-96, 145), (-104, 141)], y)
    m.wall("Dock_Stone", [(-104, 141), *edge[1:], (115.5, -188)], sea - 1, y + 0.02)
    at("Concrete_Light", [(113.9, -188), (115.5, -188), (115.5, 126), (113.9, 126)], y + 0.03)
    # Land to the north, with the water works, and to the east behind the road.
    at("Yard", [(-760, -760), (-104, -760), (-104, 141), (-470, 141), (-760, 120)], y - 0.02)
    m.wall("Dock_Stone", [(-760, 120), (-470, 141), (-104, 141)], sea - 1, y)
    at("Yard", [(-104, -760), (760, -760), (760, -182), (-104, -182)], y - 0.03)
    at("Yard", [(420, -184), (760, -184), (760, 60), (420, 60)], y - 0.03)
    at("Yard", [(190, 20), (420, 20), (420, 96), (190, 96)], y - 0.02)
    m.wall("Dock_Stone", [(190, 96), (190, 20), (420, 20)], sea - 1, y)
    m.wall("Dock_Stone", [(420, 96), (190, 96)], sea - 1, y)
    m.wall("Dock_Stone", [(115.5, -182), (420, -182), (420, 20)], sea - 1, y)
    # Lines of stone in the paving, and rails along the water.
    for k in range(10 if low else 22):
        x = -95 + k * (19 if low else 9.2)
        at("Concrete_Light", [(x, -186), (x + 0.5, -186), (x + 0.5, -113), (x, -113)], y + 0.015)
    if not low:
        for a, b in (((114.6, -180), (114.6, 124)), ((95, 143.6), (-95, 143.6))):
            m.beam("Lamp_Case", (a[0], y + 1.1, a[1]), (b[0], y + 1.1, b[1]), 0.05, 3)
            for f in np.linspace(0, 1, 50):
                x, z = np.add(a, np.subtract(b, a) * f)
                m.beam("Lamp_Case", (x, y, z), (x, y + 1.1, z), 0.05, 3)
    # Tall slim lamp posts.
    for x in np.linspace(-80, 84, 4 if low else 7):
        for z in (-134.0, -166.0):
            m.beam("Lamp_Case", (x, y, z), (x, y + 13, z), 0.14, 4)
            if not low:
                m.beam("Lamp_Case", (x - 1.2, y + 12.2, z), (x + 1.2, y + 12.2, z), 0.16, 4)
                m.beam("Lamp_Case", (x - 0.9, y + 10.8, z), (x + 0.9, y + 10.8, z), 0.16, 4)
    for x in np.linspace(-70, 70, 5 if low else 9):
        m.beam("Lamp_Case", (x, y, 136.0), (x, y + 9, 136.0), 0.12, 4)
    # Young trees along the dock and on the square.
    for z in np.linspace(-96, 110, 9 if low else 18):
        m.tree(110.6, z, y, rng.uniform(4.0, 5.6), rng)
    for x, z in ((40, -150), (52, -146), (64, -152), (76, -147), (88, -152), (96, -140), (30, -176), (46, -177), (62, -176), (80, -177), (-20, -178), (-44, -178)):
        m.tree(x, z, y, rng.uniform(4.5, 6.5), rng)
        if not low:
            m.box("Steps", (x - 2.4, y, z + 2.0), (x + 2.4, y + 0.5, z + 3.0), skip="y")
    # The dock wall of old stone, with its round gate towers, and the road outside it.
    for x0, x1 in ((-104, -14), (2, 70), (84, 250)):
        m.box("Dock_Stone", (x0, y - 0.3, -190.5), (x1, y + 4.6, -189.0), skip="y")
    for x in (-14, 2, 70, 84):
        m.cone("Dock_Stone", (x, -189.7), 2.2, 2.0, y, y + 6.4, 7 if low else 12)
        m.cone("Dock_Stone", (x, -189.7), 2.3, 0.1, y + 6.4, y + 8.0, 7 if low else 12)
    at("Street", [(-760, -208), (760, -208), (760, -193), (-760, -193)], y + 0.02)
    for x in np.arange(-380, 380, 24 if low else 12):
        at("Road_Line", [(x, -200.6), (x + 3.5, -200.6), (x + 3.5, -200.4), (x, -200.4)], y + 0.04)
    # The hydraulic tower and its engine house.
    m.box("Brick_Old", (-94, y - 0.3, -160), (-74, y + 7.0, -148), skip="yY")
    for z0, z1, h in ((-160, -154, 1.0), (-148, -154, 0.9)):
        m.quad("House_Slate", (-94.3, y + 7.0, z0), (-73.7, y + 7.0, z0), (-73.7, y + 10.2, z1), (-94.3, y + 10.2, z1), shade=h)
    for x in (-94, -74):
        m.polygon("Brick_Old", [(x, y + 7.0, -160), (x, y + 7.0, -148), (x, y + 10.2, -154)], shade=0.9)
    m.box("Brick_Old", (-101, y - 0.3, -158), (-94.2, y + 21.0, -151), skip="y")
    m.box("Brick_Old", (-101.5, y + 19.4, -158.5), (-93.7, y + 21.4, -150.5), skip="y", shade=1.1)
    # The water works: rows of long barrel roofs.
    arch = np.radians(np.linspace(0, 180, 5 if low else 9))
    for i in range(3):
        for j in range(4):
            x0, z0 = -150 - i * 46, -60 - j * 44 + 84
            m.box("Concrete_Light", (x0 - 38, y - 0.3, z0 - 17), (x0, y + 7.0, z0 + 17), skip="y", shade=0.85)
            ring = lambda x: [(x, y + 7.0 + math.sin(t) * 4.6, z0 + math.cos(t) * 16.5) for t in arch]
            m.grid("Shed_Roof", [ring(x0), ring(x0 - 38)], smooth=True)
            for x in (x0, x0 - 38):
                m.polygon("Concrete_Light", ring(x), shade=0.8)
    m.wall("Concrete_Light", [(-105, 140), (-105, -186)], y, y + 3.2, 0.85)
    for x, z, r, h in ((-330, 40, 13, 15), (-362, 52, 13, 15), (-394, 44, 13, 15), (-340, -20, 10, 20), (-318, 96, 9, 11), (-292, 108, 9, 11)):
        m.cone("Tank", (x, z), r, r, y, y + h, 10 if low else 18)
        m.disc("Tank", (x, z), r, y + h, 10 if low else 18, 0.9)
    # White wind turbines on the quays to the north.
    for x, z, a in ((-300, 168, 0.3), (-430, 190, 1.0), (-560, 205, 1.7)):
        m.beam("Column_White", (x, sea, z), (x, 74, z), 2.0, 6 if low else 10, r1=1.2)
        at("Dock_Stone", [(x - 30, z - 34), (x + 30, z - 34), (x + 30, z + 8), (x - 30, z + 8)], y - 0.4)
        m.box("Column_White", (x - 1.6, 73, z - 3.5), (x + 1.6, 76.4, z + 4.5))
        for k in range(3):
            t = a + k * 2 * math.pi / 3
            tip = (x + math.cos(t) * 40, 74.6 + math.sin(t) * 40, z - 4)
            m.beam("Column_White", (x, 74.6, z - 4), tip, 0.9, 4, r1=0.2)

    def shed(x0, z0, x1, z1, eaves, name="Warehouse", roof="Shed_Roof", ridge=None):
        m.box(name, (x0, y - 0.4, z0), (x1, y + eaves, z1), skip="yY")
        h0, h1, c = y + eaves, y + (ridge or eaves + 2.5), (z0 + z1) / 2
        m.quad(roof, (x0, h0, z0), (x1, h0, z0), (x1, h1, c), (x0, h1, c), shade=0.92)
        m.quad(roof, (x0, h0, z1), (x1, h0, z1), (x1, h1, c), (x0, h1, c))
        for x in (x0, x1):
            m.polygon(name, [(x, h0, z0), (x, h0, z1), (x, h1, c)], shade=0.85)

    # Warehouses along the road, and docks with sheds to the south.
    for k in range(9 if low else 13):
        x = -330 + k * 54
        shed(x, -256, x + 46, -214, float(rng.choice([8, 11, 14, 9])), roof="House_Slate" if k % 3 else "Shed_Roof")
    for k in range(6 if low else 10):
        x = -380 + k * 78
        shed(x, -340, x + 62, -290, float(rng.choice([7, 9, 12])), "Brick_Old" if k % 2 else "Warehouse")
    shed(210, 34, 400, 84, 9, "Warehouse")
    shed(440, -120, 600, -60, 9)
    shed(440, -30, 560, 30, 11)
    for _ in range(14 if low else 40):
        x, z = rng.uniform(-420, 420), rng.uniform(-470, -350)
        m.tree(x, z, y, rng.uniform(7, 12), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-50.0, -38.6), (50.0, -38.6)])
    pitch_boards(m, "Right", [(56.9, -32.0), (56.9, 32.0)])
    pitch_boards(m, "Left", [(-58.4, 32.0), (-58.4, -32.0)])
    pitch_boards(m, "Near", [(50.0, 39.3), (17.5, 39.3)])
    pitch_boards(m, "Near_Left", [(-17.5, 39.3), (-50.0, 39.3)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    shell(m, low)
    side_trusses(m, low)
    end_trusses(m, low)
    glass_ends(m, low)
    screens(m)
    base(m, low)
    prow(m, low)
    north_columns(m, low)
    terrace(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "Hill Dickinson Stadium",
    "aliases": ["Bramley-Moore Dock Stadium", "Bramley-Moore Dock"],
    "clearance": {"clearance_x": 20.0, "clearance_z": 13.0},
    "capacity": 52769,
    "nameless": True,
    "cameras": {
        "stadium_pan": {"orbit_radius": 38.0, "height_y": 16.0, "target_y": 18.0, "start_angle_deg": 140.0, "sweep_deg": 30.0},
        "crowd_home": {"pos": [52.0, 4.0, 4.0], "aim": [84.0, 11.0, 0.0]},
        "crowd_away": {"pos": [-44.0, 7.0, -28.0], "aim": [-66.0, 6.0, -44.0]},
    },
    "under_roof": {"Left": ["Hook_Scoreboard_NW"], "Right": ["Hook_Scoreboard_SE"]},
    "led_boards": [
        {"node": "Hook_LED_Far", "repeat_x": 3.0},
        {"node": "Hook_LED_Right", "repeat_x": 2.0},
        {"node": "Hook_LED_Left", "repeat_x": 2.0},
        {"node": "Hook_LED_Near", "repeat_x": 1.0},
        {"node": "Hook_LED_Near_Left", "repeat_x": 1.0},
    ],
    "emissive_night": [
        {"material": "LED_Perimeter", "day": 0.75, "night": 1.0},
        {"material": "Scoreboard_Screen", "day": 0.85, "night": 1.0},
        {"material": "Floodlight_Emissive", "day": 0.15, "night": 1.35},
        {"material": "Ribbon", "day": 0.3, "night": 1.0},
        {"material": "Screen_Side", "day": 0.2, "night": 0.3},
        {"material": "Glass_Gallery", "day": 0.0, "night": 0.75},
        {"material": "Skin", "day": 0.0, "night": 0.07},
        {"material": "Edge_Lamp", "day": 0.0, "night": 1.2},
        {"material": "Foot_Light", "day": 0.0, "night": 0.9},
        {"material": "Glass_Dark", "day": 0.08, "night": 0.95},
        {"material": "Glass_Blue", "day": 0.0, "night": 0.6},
        # The day comes through the scales of the shell. At night they only catch the lamps' light.
        {"material": "Skin_In", "day": 0.5, "night": 0.06},
    ],
    "no_shadow_cast": ["Skin", "Skin_In", "Roof_Clear", "Glass_North", "Glass_South", "Floodlight_Emissive", "Lamp_Case", "Rail", "Glass_Dark", "Glass_Blue", bundle.SITE],
    "estate": {"well": [79.0, 62.0], "hide": [bundle.SITE]},
    "floodlights": [[-40.0, 39.0, -54.0], [40.0, 39.0, -54.0], [-40.0, 39.0, 54.0], [40.0, 39.0, 54.0]],
}


def scales() -> Image.Image:
    """Diamonds of pierced metal, each a little lighter or darker than the next."""
    rng = np.random.default_rng(15)
    size = 256
    v = np.zeros((size, size))
    y, x = np.mgrid[0:size, 0:size]
    a, b = (x / 64 + y / 64), (x / 64 - y / 64)
    tone = rng.uniform(0.84, 0.99, (8, 8))
    v[:] = tone[np.floor(a).astype(int) % 4, np.floor(b).astype(int) % 4]
    edge = np.minimum(np.abs(a - np.round(a)), np.abs(b - np.round(b)))
    v[edge < 0.03] *= 0.78
    dots = ((x % 8 - 3.5) ** 2 + (y % 8 - 3.5) ** 2) < 5
    v[dots] *= 0.93
    return textures.grey(v)


def slats() -> Image.Image:
    """Pierced sheets seen from inside against the sky, behind thin rails."""
    v = np.full((128, 128), 0.92) * (0.94 + textures.noise((128, 128), 3, 8) * 0.1)
    for y in range(0, 128, 16):
        v[y : y + 3] = 0.5
    v[:, :3] = 0.35
    v[:, 63:65] *= 0.6
    return textures.grey(v)


def seams() -> Image.Image:
    """Long roof sheets with upright seams, and a joint across now and then."""
    v = np.full((128, 128), 0.95) * (0.95 + textures.noise((128, 128), 3, 12) * 0.08)
    v[:, ::32] *= 0.93
    v[:2] *= 0.9
    return textures.grey(v)


def mullions() -> Image.Image:
    """Clear glass between slim bars: two panes wide and two high."""
    im = Image.new("RGB", (128, 256), (200, 216, 218))
    d = ImageDraw.Draw(im)
    for k in range(3):
        d.line((k * 64, 0, k * 64, 256), fill=(96, 102, 106), width=4)
        d.line((0, k * 128, 128, k * 128), fill=(84, 90, 94), width=7)
    return im


def slat_glass() -> Image.Image:
    """Clear sheets under many thin level bars."""
    im = Image.new("RGB", (128, 128), (222, 230, 234))
    d = ImageDraw.Draw(im)
    for k in range(8):
        d.line((0, k * 16 + 2, 128, k * 16 + 2), fill=(96, 102, 108), width=5)
    d.line((0, 0, 0, 128), fill=(90, 96, 102), width=4)
    return im


def black_panels() -> Image.Image:
    """Flat dark panels with thin joints."""
    v = np.full((128, 192), 0.95) * (0.96 + textures.noise((128, 192), 3, 15) * 0.06)
    v[::64] *= 0.6
    v[:, ::32] *= 0.7
    return textures.grey(v)


def box_windows(lit=False) -> Image.Image:
    """A long strip of dark glass with slim pale posts."""
    im = Image.new("RGB", (256, 48), (0, 0, 0) if lit else (150, 154, 158))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(6)
    for c in range(8):
        k = rng.uniform(0.2, 0.95)
        pane = tuple(int(v * k) for v in (240, 216, 168)) if lit else (36 + c % 3 * 7, 42 + c % 2 * 6, 50)
        d.rectangle((c * 32 + 2, 2, c * 32 + 30, 46), fill=pane)
    return im


def blocks() -> Image.Image:
    """Big rough stones, each of its own size."""
    rng = np.random.default_rng(1848)
    v = np.zeros((256, 256))
    y = 0
    while y < 256:
        high = int(rng.choice([20, 28, 36]))
        x = 0
        while x < 256:
            wide = int(rng.integers(24, 64))
            v[y : y + high, x : x + wide] = rng.uniform(0.66, 0.96)
            v[y : y + high, x : x + 2] = 0.5
            x += wide
        v[y : y + 2] = 0.5
        y += high
    return textures.grey(v * (0.9 + textures.noise((256, 256), 12, 5) * 0.16))


def ripples() -> Image.Image:
    v = 0.84 + (textures.noise((256, 256), 20, 3) - 0.5) * 0.22 + (textures.noise((256, 256), 5, 4) - 0.5) * 0.14
    return textures.grey(v)


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "scales": scales(),
        "slats": slats(),
        "seams": seams(),
        "mullions": mullions(),
        "slat_glass": slat_glass(),
        "black_panels": black_panels(),
        "box_windows": box_windows(),
        "box_windows_lit": box_windows(True),
        "blocks": blocks(),
        "ripples": ripples(),
        "warehouse": textures.windows(5, 3, wall=(142, 84, 66), pane=(56, 62, 70), frame=(120, 72, 58)),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="hill-dickinson-stadium", half=(52.5, 34.0), meta=META, played=[(108.0, 68.0), (105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
