#!/usr/bin/env python3
"""Builds the St James' Park bundle: `python3 tools/stadiums/st-james-park/build.py`.

The Newcastle ground as it stands today: two tall stands under one L-shaped roof of white trusses, and two
low ones that keep the terrace next door in the light. Its lines were measured in photos from the air, from
the stands and from the streets, which were only looked at. The cameras sit in the west, so the far side of
the TV picture is the east, the left end is north and the right end is south.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from groundkit import bundle, textures  # noqa: E402
from groundkit.materials import COMMON, SEATED  # noqa: E402
from groundkit.mesh import Mesh  # noqa: E402
from groundkit.oval import apron, flats  # noqa: E402
from groundkit.stands import WAY_OUT, Block, Crowd, Ring, Straight, Way, back, band, flank, lattice, pitch_boards, players_way_out, rake, screen, tier, underlay, way_in, way_out  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Grey": {**SEATED, "colour": "#8f949b"},
    "Seats_Black": {**SEATED, "colour": "#24272c"},
    "Seats_White": {**SEATED, "colour": "#d9dcdf"},
    "Aisle_Ochre": {"map": "aisle_plain", "rough": 0.85, "colour": "#c4ae84", "tile": 1.0},
    "Parapet": {"map": "concrete", "rough": 0.8, "colour": "#c2bdb1", "tile": 6.0},
    "Rail": {"rough": 0.4, "metal": 0.15, "colour": "#eceeef"},
    "Desk": {"rough": 0.6, "colour": "#e6e8ea"},
    "Band_White": {"rough": 0.5, "colour": "#e9ebec"},
    "Fascia_White": {"map": "ribbed", "rough": 0.5, "colour": "#e8e9e8", "tile": 6.0},
    "Back_Dark": {"rough": 0.8, "colour": "#34373b"},
    "Beam_Dark": {"rough": 0.6, "metal": 0.2, "colour": "#3b3f43"},
    "Roof_Beige": {"map": "ribbed", "rough": 0.65, "colour": "#d8d4c8", "tile": 9.0},
    "Roof_Under": {"map": "slats", "rough": 0.7, "colour": "#a4a8aa", "glow": "#ffffff", "glow_map": "slats", "tile": (4.5, 6.0)},
    "Roof_Clear": {"map": "mullions", "rough": 0.12, "metal": 0.1, "colour": "#cfd9db", "alpha": 0.34, "tile": (4.5, 5.0)},
    "Roof_White": {"map": "ribbed", "rough": 0.55, "colour": "#eff0ee", "tile": 12.0},
    "Roof_Strips": {"map": "strips", "rough": 0.6, "colour": "#c9c4b6", "tile": (6.0, 8.0)},
    "Roof_Dark": {"map": "ribbed", "rough": 0.85, "colour": "#4b4f52", "tile": 4.0},
    "Tube_White": {"rough": 0.4, "metal": 0.15, "colour": "#e4e7e8"},
    "Tube_Grey": {"rough": 0.45, "metal": 0.3, "colour": "#a3abb1"},
    "Tube_Fine": {"rough": 0.45, "metal": 0.2, "colour": "#d5d9db"},
    "Lamp_Case": {"rough": 0.6, "metal": 0.3, "colour": "#53585d"},
    "Gable_Glass": {"map": "mullions", "rough": 0.1, "metal": 0.15, "colour": "#b4cdcd", "alpha": 0.42, "tile": (5.4, 6.0)},
    "Cladding_Grey": {"map": "ribbed", "rough": 0.55, "metal": 0.15, "colour": "#949b9f", "tile": 4.0},
    "End_Panels": {"map": "patchwork", "rough": 0.5, "metal": 0.15, "colour": "#cdd1d2", "tile": (24.0, 18.0)},
    "Cladding_Cream": {"map": "ribbed", "rough": 0.55, "colour": "#d4d5bd", "tile": 7.0},
    "Cladding_Silver": {"map": "ribbed", "rough": 0.4, "metal": 0.45, "colour": "#a9b2b8", "tile": 3.0},
    "Ring_Windows": {"map": "ring_windows", "rough": 0.35, "metal": 0.1, "glow": "#ffffff", "glow_map": "ring_windows_lit", "tile": (9.0, 4.9)},
    "Strip_Windows": {"map": "strip_windows", "rough": 0.3, "metal": 0.1, "glow": "#ffffff", "glow_map": "strip_windows_lit", "tile": (9.0, 2.0)},
    "Glass_Blue": {"map": "curtain_wall", "rough": 0.15, "metal": 0.25, "colour": "#5a6a8c", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (8.6, 7.0)},
    "Shop_Front": {"map": "shops", "rough": 0.3, "glow": "#ffffff", "glow_map": "shops_lit", "tile": (17.2, 7.0)},
    "Wall_Black": {"rough": 0.55, "colour": "#1b1d20"},
    "Brick_Pink": {"map": "bricks", "rough": 0.92, "colour": "#d8b6a0", "tile": 2.7},
    "Brick_Paving": {"map": "paving", "rough": 0.9, "colour": "#a97a68", "tile": 6.0},
    "Deck_Dark": {"map": "paving", "rough": 0.9, "colour": "#76706b", "tile": 6.0},
    "Tread_Yellow": {"rough": 0.8, "colour": "#cfc27e"},
    "Street": {"map": "tarmac", "rough": 0.95, "colour": "#5d5f63", "tile": 14.0},
    "Pavement": {"map": "paving", "rough": 0.9, "colour": "#98938b", "tile": 7.0},
    "Road_Line": {"rough": 0.9, "colour": "#dddcd6"},
    "Lawn": {"map": "grass", "rough": 0.95, "colour": "#5c7d40", "tile": 14.0},
    "Water": {"rough": 0.12, "metal": 0.2, "colour": "#5a6257"},
    "Terrace_Stone": {"map": "terrace_front", "rough": 0.9, "tile": (13.0, 12.5)},
    "House_Brick": {"map": "brick_front", "rough": 0.9, "tile": (11.0, 9.0)},
    "House_Cream": {"map": "pale_front", "rough": 0.9, "tile": (11.0, 9.0)},
    "House_Slate": {"map": "slates", "rough": 0.85, "colour": "#77747a", "tile": 5.0},
    "Flats_Grey": {"map": "flat_front", "rough": 0.6, "colour": "#b9bcbd", "tile": (12.0, 12.0)},
    "Flats_Orange": {"map": "flat_front", "rough": 0.6, "colour": "#d3713a", "tile": (12.0, 12.0)},
    "Tower_Dark": {"map": "tower_front", "rough": 0.3, "metal": 0.2, "colour": "#4f5b63", "tile": (14.0, 14.0)},
    "Tower_Blue": {"map": "tower_front", "rough": 0.3, "metal": 0.2, "colour": "#3f76a8", "tile": (14.0, 14.0)},
    "Flat_Roof": {"map": "tarmac", "rough": 0.9, "colour": "#c3c4c3", "tile": 12.0},
}

FOOT = -9.2  # where the outer walls end, below the lowest street
STREET = -8.6  # the lowest street, in the south


def ground(x):
    """The hill that the city stands on: the streets fall towards the south."""
    return float(np.interp(x, [-140, -60, 60, 112, 130], [-1.5, -2.0, -6.5, -8.5, -8.8]))


# --------------------------------------------------------------------------
# The front of the lower rows runs round all four sides, with the same bend in each corner.
NEAR, FAR, NORTH, SOUTH, BEND = 41.0, -39.9, -60.5, 60.5, 8.5


def front_line():
    p, n = [(0.0, NEAR)], [(0.0, 1.0)]
    q = math.pi / 2
    for k, (sx, sz) in enumerate(((NORTH + BEND, NEAR - BEND), (NORTH + BEND, FAR + BEND), (SOUTH - BEND, FAR + BEND), (SOUTH - BEND, NEAR - BEND))):
        for t in np.linspace(k * q, (k + 1) * q, 10):
            p.append((sx - math.sin(t) * BEND, sz + math.cos(t) * BEND))
            n.append((-math.sin(t), math.cos(t)))
    p.append((0.0, NEAR))
    n.append((0.0, 1.0))
    return Ring(p, n)


FRONT = front_line()
L = FRONT.length
K = FRONT.k
NW0, NW1, NE0, NE1, SE0, SE1, SW0, SW1 = (float(K[i]) for i in (1, 10, 11, 20, 21, 30, 31, 40))
near = lambda x: -x
far = lambda x: NE1 + (x - (NORTH + BEND))
north = lambda z: NW1 + (NEAR - BEND - z)
south = lambda z: SE1 + (z - (FAR + BEND))
turn_at = lambda s0, s1, degrees: s0 + (s1 - s0) * degrees / 90
# The two tall stands run on past the bends, up to their glass ends.
WEST = Straight((0, NEAR), (-1, 0), (0, 1))
LEAZES = Straight((NORTH, 0), (0, -1), (-1, 0))
WEST_END, NORTH_END = 58.6, -38.8


def p3(front, s, d, y):
    x, z = front.at(s, d)
    return (float(x), float(y), float(z))


# The upper tier, the boxes and everything above them follow a second line with a much wider bend.
HUB = np.array([-58.0, 38.0])
REACH_X, REACH_Z = 48.0, 38.0  # from the hub to the line, north and west


def upper_line():
    p, n = [(62.0, HUB[1] + REACH_Z)], [(0.0, 1.0)]
    for t in np.linspace(0, math.pi / 2, 19):
        p.append((HUB[0] - math.sin(t) * REACH_X, HUB[1] + math.cos(t) * REACH_Z))
        w = np.array([-math.sin(t) / REACH_X, math.cos(t) / REACH_Z])
        n.append(tuple(w / np.linalg.norm(w)))
    p.append((HUB[0] - REACH_X, -42.0))
    n.append((-1.0, 0.0))
    return Ring(p, n)


UP = upper_line()
UP0, UP1 = float(UP.k[1]), float(UP.k[19])  # where its bend starts and ends
up_near = lambda x: 62.0 - x
up_north = lambda z: UP1 + (HUB[1] - z)
UA, UB = up_near(WEST_END), up_north(NORTH_END)
up_turn = lambda degrees: float(np.interp(degrees / 90, np.linspace(0, 1, 19), UP.k[1:20]))

# What ends the top rows of the low stands and of the corners.
arc = lambda cx, cz, r, a0, a1, n=13: [(cx + math.cos(math.radians(a)) * r, cz + math.sin(math.radians(a)) * r) for a in np.linspace(a0, a1, n)]
NE_AT, SE_AT, SW_AT = (-60.0, -39.0, 25.0), (60.5, -39.0, 26.5), (59.2, 39.4, 38.0)
WALL = np.array(
    [(59.0, 140.0), (-160.0, 140.0), (-160.0, -39.0), *arc(*NE_AT[:2], 24.2, 180, 270), *arc(*SE_AT[:2], 25.4, 270, 360), (98.6, -39.0), (98.6, 39.5)]
    + [*arc(*SW_AT[:2], 36.6, 0, 90), (59.0, 140.0)]
)


def hit(origin, along, line):
    """How far from `origin` a ray first meets a closed line."""
    a, b = line[:-1] - origin, line[1:] - origin
    sa, sb = a[:, 0] * along[1] - a[:, 1] * along[0], b[:, 0] * along[1] - b[:, 1] * along[0]
    lengths = []
    for i in np.nonzero((sa * sb <= 0) & (abs(sa - sb) > 1e-9))[0]:
        f = sa[i] / (sa[i] - sb[i])
        t = float((a[i] + (b[i] - a[i]) * f) @ along)
        if t > 0:
            lengths.append(t)
    return min(lengths)


def room(s):
    p, q = FRONT.at(s, 0), FRONT.at(s, 1)
    return hit(p, (q - p) / np.linalg.norm(q - p), WALL)


# --------------------------------------------------------------------------
# Rows. Three sides start with six grey rows, a walk and eight more. The east has one bank of thirteen.
A1 = rake(6, 0.8, 0.75, 0.18, 0.2, d0=0.5)
A2 = rake(8, 0.8, 2.75, 0.22, 0.27, d0=6.9)
FIRST = [*A1, *A2]
WALK1, WALK2 = 1.75, 4.6  # the height of both walks
E1 = rake(13, 0.75, 1.15, 0.26, 0.34, d0=0.6)
E2 = rake(16, 0.75, 5.3, 0.46, 0.56, d0=10.9)
BLACK = 14.8  # where the black rows start, on the other three sides
S2 = rake(27, 0.8, 5.5, 0.4, 0.5, d0=BLACK)


def tall(t):
    """The black and the grey rows of the tall stands, from the main stand (0) round the corner to the north (1)."""
    black = rake(round(12 + 6 * t), 0.8, 5.6 - 0.5 * t, 0.5 - 0.14 * t, 0.6 - 0.12 * t, d0=BLACK)
    grey = rake(round(11 + 8 * t), 0.8, 13.4 + 0.3 * t, 0.5 - 0.14 * t, 0.58 - 0.14 * t, d0=25.9 + 5.6 * t)
    return black, grey


U1 = rake(3, 0.8, 24.3, 0.3, 0.3, d0=0.3)
U2 = rake(24, 0.8, 25.9, 0.42, 0.5, d0=3.9)

HALF = 0.55  # half an aisle


def bays(front, edges, sections, away=lambda x, z: 0, d=10):
    """Seats between aisles. The outer two edges are walls, and may move with depth."""
    out = []
    for i, (a, b) in enumerate(zip(edges[:-1], edges[1:])):
        lo = a if i == 0 else (lambda v, a=a: a + HALF / front.stretch(a + 1e-3, v))
        hi = b if i == len(edges) - 2 else (lambda v, b=b: b - HALF / front.stretch(b - 1e-3, v))
        mid = ((a(d) if callable(a) else a) + (b(d) if callable(b) else b)) / 2
        out.append(Block(lo, hi, sections[i], away(*front.at(mid, d))))
    return out


def clipped(blocks):
    """In the corners the rows stop at the round wall behind them."""
    sides = []
    for b in blocks:
        places = np.linspace(b.side("a", 25), b.side("b", 25), 13)
        depth = np.array([room(s) for s in places])

        def side(which, d, b=b, places=places, depth=depth):
            ok = places[depth >= d + 0.8]
            lo, hi = b.side("a", d), b.side("b", d)
            if len(ok) == 0:
                return (lo + hi) / 2
            if len(ok) == len(places):
                return lo if which == "a" else hi
            return max(lo, ok[0]) if which == "a" else min(hi, ok[-1])

        sides.append(side)
    whole = lambda i, which, d: i < len(blocks) and abs(sides[i](which, d) - blocks[i].side(which, d)) < 0.1 and sides[i]("b", d) - sides[i]("a", d) > 0.2
    climbs = lambda i: lambda d: whole(i, "b", d) or whole(i + 1, "a", d)
    return [Block(lambda d, f=f: f("a", d), lambda d, f=f: f("b", d), b.section, b.away, steps=climbs(i)) for i, (b, f) in enumerate(zip(blocks, sides))]


class Numbers:
    """Hands out section numbers in order."""

    def __init__(self):
        self.next = 0

    def take(self, n):
        self.next += n
        return range(self.next - n, self.next)


def rails(m: Mesh, front, a, b, d, y, low, high=1.0, post=3.0):
    """A white rail with posts."""
    if low:
        return
    s = np.array(front.cuts(a, b))
    for u, v in zip(s[:-1], s[1:]):
        for h in (high, high * 0.55):
            m.beam("Rail", p3(front, u, d, y + h), p3(front, v, d, y + h), 0.045, 3)
    for v in np.linspace(a, b, max(2, int((b - a) / post))):
        m.beam("Rail", p3(front, v, d, y), p3(front, v, d, y + high), 0.05, 3)


def fronted(m: Mesh, front, a, b, d, y0, y1, ways, low, rail=True, material="Parapet"):
    """The low wall in front of a bank of rows, open where a way in comes out, with a cap and a rail."""
    s = a
    for w in [*sorted(ways, key=lambda w: w.s), None]:
        w0, w1 = w.sides(front, d) if w else (b, b)
        if w0 - s > 0.2:
            band(m, front, s, w0, d, y0, d, y1, material, shade=0.92)
            band(m, front, s, w0, d, y1, d + 0.22, y1, material)
            if rail:
                rails(m, front, s, w0, d + 0.1, y1, low, 0.75)
        s = w1


# --------------------------------------------------------------------------
SOUTH_Z = [-30, -15, 0, 15, 30]
NORTH_Z = [30, 15, 0, -15, -30]
WEST_X = [45.6, 30.4, 15.2, -15.2, -30.4, -45.6]
EAST_X = [-37.5, -22.5, -7.5, 7.5, 22.5, 37.5]
EAST_SEAM = 50.0  # raking walls part the east from its corners
R0, R1 = far(EAST_SEAM) - L, far(-EAST_SEAM)  # all the way round but for the east
GAP = [(R0, -WAY_OUT), (WAY_OUT, R1)]


def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    number = Numbers()
    apron(m, "Verge", [[FRONT.at(s, -3.4) for s in K], [FRONT.at(s, 0.1) for s in K]], -0.06)
    first_rows(m, crowd, low, number)
    east(m, crowd, low, number)
    south_side(m, crowd, low, number)
    tall_lower(m, crowd, low, number)
    boxes(m, crowd, low, number)
    upper(m, crowd, low, number)


def first_rows(m: Mesh, crowd: Crowd, low: bool, number):
    """The grey rows by the pitch, on three sides and round the corners."""
    aisles = [turn_at(SE0, SE1, 45) - L, *(south(z) - L for z in SOUTH_Z), turn_at(SW0, SW1, 45) - L, *(near(x) for x in WEST_X)]
    aisles += [turn_at(NW0, NW1, 45), *(north(z) for z in NORTH_Z), turn_at(NE0, NE1, 45)]
    edges = [R0, *aisles, R1]
    # Openings through the second bank, between the aisles.
    ways = [Way(south(z) - L, 1.5, 6, 11) for z in (-22.5, 7.5, 22.5)] + [Way(north(z), 1.5, 6, 11) for z in (22.5, 7.5, -7.5, -22.5)]
    ways += [Way(near(x), 1.5, 6, 11) for x in (38.0, -22.8, -38.0)]
    out = way_out(FRONT, FIRST)
    blocks = bays(FRONT, edges, number.take(len(edges) - 1))
    # The press sits at white desks beside the tunnel.
    kept = []
    for b in blocks:
        a0, b0 = b.side("a", 5), b.side("b", 5)
        kept.append(b if not (near(15.2) - 1 < (a0 + b0) / 2 < 0 or near(30.4) < (a0 + b0) / 2 < near(15.2)) else Block(b.a, b.b, b.section, b.away, "Seats_Black"))
    tier(m, FRONT, FIRST, kept, crowd, seat="Seats_Grey", aisle="Aisle_Ochre", ways=[*ways, *out], ao=lambda k: 1.0 - 0.04 * k, low=low, pitch=0.6)
    if low:
        for a, b in GAP:
            underlay(m, FRONT, a, b, FIRST[: out[0].last + 1])
        underlay(m, FRONT, R0, R1, FIRST[out[0].last + 1 :])
    for a, b in GAP:
        band(m, FRONT, a, b, 0, -0.1, 0, 1.05, "Parapet", shade=0.85)
        band(m, FRONT, a, b, 0, 1.05, 0.2, 1.05, "Parapet")
        band(m, FRONT, a, b, 0.2, 1.05, 0.2, A1[0].y, "Parapet", shade=0.7)
        rails(m, FRONT, a, b, 0.1, 1.05, low, 0.5)
        band(m, FRONT, a, b, 5.3, WALK1, 6.7, WALK1, "Concrete_Light", shade=0.85)
        own = [w for w in ways if a < w.s < b]
        fronted(m, FRONT, a, b, 6.7, WALK1, A2[0].y + 0.35, own, low)
    band(m, FRONT, R0, R1, 13.3, WALK2, BLACK - 0.1, WALK2, "Concrete_Light", shade=0.85)
    for w in ways:
        way_in(m, FRONT, FIRST, w, frame="Parapet", high=2.0, parapet=0.5)
    players_way_out(m, FRONT, FIRST, 8.3, "Parapet", low=low)
    # Desks in front of every second row there.
    for a, b in ((near(14.5), near(3.2)), (near(29.7), near(15.9))):
        for r in A2[1::2]:
            band(m, FRONT, a, b, r.d + 0.02, r.y, r.d + 0.02, r.y + 1.0, "Desk", shade=0.8)
            band(m, FRONT, a, b, r.d + 0.02, r.y + 1.0, r.d + 0.5, r.y + 1.0, "Desk")


def east(m: Mesh, crowd: Crowd, low: bool, number):
    """The East Stand: thirteen grey rows, a low wall, and black ones up to the back."""
    a, b = R1, R0 + L
    band(m, FRONT, a, b, 0, -0.1, 0, 1.05, "Parapet", shade=0.85)
    band(m, FRONT, a, b, 0, 1.05, 0.2, 1.05, "Parapet")
    rails(m, FRONT, a, b, 0.1, 1.05, low, 0.5)
    edges = [a + 0.3, *(far(x) for x in EAST_X), b - 0.3]
    ways = [Way(far(x), 0.95, 1, 7) for x in (-44, -30, -15, 0, 15, 30, 44)]
    tier(m, FRONT, E1, bays(FRONT, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Grey", aisle="Aisle_Ochre", ways=ways, ao=lambda k: 1.0 - 0.1 * k, low=low, pitch=0.6)
    for w in ways:
        way_in(m, FRONT, E1, w, frame="Parapet", high=2.2, parapet=0.4)
    d, y = back(E1)
    high = [Way(far(x), 1.4, 0, 3) for x in (-45, -30, -15, 0, 15, 30, 45)]
    band(m, FRONT, a, b, d, y, E2[0].d - 0.1, y, "Concrete_Light", shade=0.8)
    fronted(m, FRONT, a, b, E2[0].d - 0.1, y, E2[0].y + 0.45, high, low, rail=False)
    edges = [a + 0.3, *(far(x) for x in (-30, -15, 0, 15, 30)), b - 0.3]
    tier(m, FRONT, E2, bays(FRONT, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Black", aisle="Aisle_Ochre", ways=high, ao=lambda k: 0.88 - 0.35 * k, low=low, pitch=0.6, row0=13)
    for w in high:
        way_in(m, FRONT, E2, w, frame="Parapet", high=2.1, parapet=0.5, shade=0.9)
    if low:
        underlay(m, FRONT, a, b, E1)
        underlay(m, FRONT, a, b, E2)
    d, y = back(E2)
    band(m, FRONT, a, b, d, y, d, y + 0.9, "Parapet", shade=0.55)
    band(m, FRONT, a, b, d + 0.2, y, d + 0.2, 20.5, "Concrete_Dark", shade=0.5)
    # The raking walls at both ends, with a rail up them.
    for s in (a, b):
        for rows in (E1, E2):
            for e in (-0.18, 0.18):
                flank(m, FRONT, rows, s + e, "Parapet", y0=-0.1, parapet=1.0, every=3)
        p = [p3(FRONT, s, r.d, r.y + 1.0 + h) for r in (E1[0], E1[-1], E2[0], E2[-1]) for h in (0.02,)]
        for u, v in zip(p[:-1], p[1:]):
            m.beam("Parapet", u, v, 0.2, 4)


def corner_side(end, first):
    """Where rows meet the plane of a glass end: how far round the bend that is, by depth."""
    if first:  # the north-east corner, from the north's end on
        return lambda d: NE0 + BEND * math.asin((FAR + BEND - end) / (BEND + d))
    return lambda d: SW1 - BEND * math.asin((end - (SOUTH - BEND)) / (BEND + d))


def south_side(m: Mesh, crowd: Crowd, low: bool, number):
    """The south: black rows from the walk up to the roof, round both corners. The north-east corner is alike."""
    runs = [
        (R0 + L, corner_side(WEST_END + 0.4, False), [turn_at(SE0, SE1, 30), turn_at(SE0, SE1, 62), *(south(z) for z in SOUTH_Z), turn_at(SW0, SW1, 24), turn_at(SW0, SW1, 52)], [south(z) for z in (-22.5, -7.5, 7.5, 22.5)] + [turn_at(SE0, SE1, 45), turn_at(SW0, SW1, 38)]),
        (corner_side(NORTH_END - 0.4, True), R1, [turn_at(NE0, NE1, 62)], [turn_at(NE0, NE1, 76)]),
    ]
    for a, b, aisles, places in runs:
        ways = [Way(s, 1.5, 0, 3) for s in places]
        blocks = clipped(bays(FRONT, [a, *aisles, b], number.take(len(aisles) + 1), d=20))
        tier(m, FRONT, S2, blocks, crowd, seat="Seats_Black", aisle="Aisle_Ochre", ways=ways, ao=lambda k: 0.9 - 0.45 * k, low=low, pitch=0.6, row0=14)
        a0, b0 = (v(BLACK) if callable(v) else v for v in (a, b))
        fronted(m, FRONT, a0, b0, BLACK - 0.1, WALK2, S2[0].y + 0.45, ways, low)
        for w in ways:
            way_in(m, FRONT, S2, w, frame="Parapet", high=2.1, parapet=0.5, shade=0.95)
        if low:
            places_ = np.linspace(a0, b0, 24)
            for u, v in zip(places_[:-1], places_[1:]):
                e = min(room(u), room(v)) - 0.8
                n = max(1, int((e - BLACK) / 0.8))
                r = S2[min(n, len(S2)) - 1]
                band(m, FRONT, u, v, BLACK, S2[0].y - 0.7, r.d + 0.8, r.y - 0.4, "Concrete_Dark", shade=0.6)
    # The wall behind the last rows, up to the roofs.
    for s0, s1 in ((R0 + L, SW1 - 1.5), (NE0 + 2.0, R1)):
        s = np.array([v for v in np.linspace(s0, s1, 40 if low else 90)])
        deep = np.array([room(v) for v in s])
        top = np.array([next((r.y + r.rise for r in reversed(S2) if r.d + r.go <= d + 0.05), S2[0].y) for d in deep])
        row = lambda e, y: [p3(FRONT, v, d + e, h) for v, d, h in zip(s, deep, np.broadcast_to(y, len(s)))]
        m.grid("Parapet", [row(-0.3, top - 1.2), row(-0.3, top + 0.9)], shade=0.55)
        m.grid("Concrete_Dark", [row(0.0, top - 1.2), row(0.0, np.full(len(s), 20.6))], shade=0.5)
    # Hospitality windows at the top of the south.
    band(m, FRONT, south(-30), south(30), 37.5, 17.6, 37.5, 20.6, "Glass_Exec_Box", shade=0.8)


SECTORS = 6  # the north-west corner is built in slices, whose rows change from one stand's to the other's


def tall_lower(m: Mesh, crowd: Crowd, low: bool, number):
    """The lower tier of the main stand and of the north end: black rows, a wall, then grey ones up to the boxes."""
    # Each piece: line, aisles of the black rows, ways into them, ways into the grey rows, aisles of the grey rows, from, to, place.
    pieces = [(WEST, [-45.6, -30.4, -15.2, 0, 15.2, 30.4, 45.6], [-38, -22.8, -7.6, 7.6, 22.8, 38], [-45.6, -30.4, -15.2, 0, 15.2, 30.4, 45.6], [-53, -38, -22.8, -7.6, 7.6, 22.8, 38], -WEST_END, NW0, 0.0)]
    for k in range(SECTORS):
        a, b = turn_at(NW0, NW1, 90 * k / SECTORS), turn_at(NW0, NW1, 90 * (k + 1) / SECTORS)
        pieces.append((FRONT, [], [(a + b) / 2] if k % 2 else [], [(a + b) / 2] if k % 2 == 0 else [], [], a, b, (k + 0.5) / SECTORS))
    pieces.append((LEAZES, [-30, -15, 0, 15, 30], [-22.5, -7.5, 7.5, 22.5], [-30, -15, 0, 15, 30], [-22.5, -7.5, 7.5, 22.5], -(NEAR - BEND), -NORTH_END, 1.0))
    for front, black_aisles, black_ways, grey_ways, grey_aisles, a, b, t in pieces:
        black, grey = tall(t)
        ways, high = [Way(s, 1.5, 0, 3) for s in black_ways], [Way(s, 1.5, 0, 3) for s in grey_ways]
        # A slice of the corner has half an aisle at each side.
        h = HALF if front is FRONT else 0.0
        lo, hi = (lambda d, a=a: a + h / front.stretch(a + 1e-3, d)), (lambda d, b=b: b - h / front.stretch(b - 1e-3, d))
        if front is WEST:
            hi = b - HALF
        if front is LEAZES:
            lo = a + HALF
        for rows, aisles, holes, seat, ao, row0 in ((black, black_aisles, ways, "Seats_Black", (0.93, 0.12), 14), (grey, grey_aisles, high, "Seats_Grey", (0.82, 0.25), 14 + len(black))):
            edges = [lo, *aisles, hi]
            tier(m, front, rows, bays(front, edges, number.take(len(edges) - 1)), crowd, seat=seat, aisle="Aisle_Ochre", ways=holes, ao=lambda k, ao=ao: ao[0] - ao[1] * k, low=low, pitch=0.6, row0=row0)
            for w in holes:
                way_in(m, front, rows, w, frame="Parapet", high=2.1, parapet=0.5, shade=0.95)
            if low:
                underlay(m, front, a, b, rows)
            # The aisle that this piece shares with the next one.
            if front is not LEAZES:
                for r in rows[:: 2 if low else 1]:
                    n = 2 if low and r is not rows[-1] else 1
                    e = lambda s, d, v: p3(front, s, d, v)
                    wide = HALF / front.stretch(b - 1e-3, r.d)
                    c = e(b - wide, r.d, r.y), e(b - wide, r.d + n * r.go, r.y + n * r.rise)
                    if front is WEST or t < 0.99:
                        m.quads("Aisle_Ochre", [[c[0], p3(front, b, r.d, r.y), p3(front, b, r.d + n * r.go, r.y + n * r.rise), c[1]]], [[(0, 1), (0.5, 1), (0.5, 0), (0, 0)]], 0.85)
        fronted(m, front, a, b, BLACK - 0.1, WALK2, black[0].y + 0.45, ways, low)
        d, y = back(black)
        y += black[-1].rise
        band(m, front, a, b, d, y, grey[0].d - 0.1, y, "Concrete_Light", shade=0.8)
        fronted(m, front, a, b, grey[0].d - 0.1, y, grey[0].y + 0.6, high, low, rail=False)
    for front, s, t in ((WEST, -WEST_END, 0.0), (LEAZES, -NORTH_END, 1.0)):
        for rows in tall(t):
            for e in (0.0, 0.4):
                flank(m, front, rows, s + e * math.copysign(1, s), "Parapet", y0=3.0, parapet=1.1, every=4 if low else 2)
            top = [p3(front, s + 0.2 * math.copysign(1, s), r.d + v * r.go, r.y + 1.15 + v * r.rise) for r, v in ((rows[0], 0), (rows[-1], 1))]
            m.beam("Parapet", *top, 0.24, 4)


BOX2, BOX1 = (23.4, 24.9), (19.7, 21.6)  # the two pale bands round the boxes
LOWER_END = 16.0  # the lower band stops this many degrees round the corner


def boxes(m: Mesh, crowd: Crowd, low: bool, number):
    """Glass rooms behind the pale bands: two floors of them in the main stand, one elsewhere."""
    stop = up_turn(LOWER_END)
    band(m, UP, UA, UB, 3.3, 14.0, 3.3, 21.0, "Concrete_Dark", shade=0.5)
    band(m, UP, UA, UB, 3.2, 21.0, 3.2, BOX2[0], "Glass_Exec_Box", shade=0.95)
    band(m, UP, UA, UB, -1.2, 18.9, 3.3, 18.9, "Concrete_Dark", shade=0.5)
    y0, y1 = BOX2
    band(m, UP, UA, UB, 0, y0, 3.3, y0, "Back_Dark", shade=0.8)
    pale = up_turn(38)  # bare concrete in the main stand, white panels from the corner on
    for a, b, name in ((UA, pale, "Parapet"), (pale, UB, "Band_White")):
        band(m, UP, a, b, 0, y0, 0, y1, name)
        band(m, UP, a, b, 0, y1, 0.22, y1, name, shade=1.05)
    band(m, UP, UA, UB, 0.22, y1, 0.22, U1[0].y, "Parapet", shade=0.7)
    y0, y1 = BOX1
    band(m, UP, UA, stop, 0.2, y0, 3.3, y0, "Back_Dark", shade=0.7)
    band(m, UP, UA, stop, 0.2, y0, 0.2, y1, "Parapet", shade=0.95)
    band(m, UP, UA, stop, 0.2, y1, 0.42, y1, "Parapet")
    band(m, UP, UA, stop, 0.42, y1, 0.42, 20.2, "Parapet", shade=0.7)
    m.quad("Parapet", p3(UP, stop, 0.2, y0), p3(UP, stop, 3.2, y0), p3(UP, stop, 3.2, y1), p3(UP, stop, 0.2, y1), shade=0.8)
    # Two rows on the balcony in front of the lower rooms.
    balcony = rake(2, 0.8, 20.2, 0.3, 0.3, d0=0.8)
    edges = [UA + 0.4, *(up_near(x) for x in (38, 15.2, -7.6, -30.4)), stop - 0.4]
    tier(m, UP, balcony, bays(UP, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Grey", aisle="Aisle_Ochre", index=1, ao=lambda k: 0.7, low=low, pitch=0.7)
    # Posts between the rooms.
    if not low:
        for u in np.arange(UA + 2, UB, 5.1):
            m.beam("Parapet", p3(UP, u, 3.0, 21.0), p3(UP, u, 3.0, BOX2[0]), 0.16, 4)


UP_AISLES = [*(up_near(x) for x in (45.6, 30.4, 15.2, 0, -15.2, -30.4, -45.6)), up_turn(10), up_turn(33), up_turn(57), up_turn(80), *(up_north(z) for z in (30, 15, 0, -15, -30))]


def visitors(x, z):
    """Visiting fans sit high in the north, from the end by the East Stand on. For a cup they get more, up to the corner."""
    if x < -100 and z < 22:
        return 0x10
    return 0x20 if x < -70 else 0


def upper(m: Mesh, crowd: Crowd, low: bool, number):
    """The upper tier over the boxes, and the dark wall behind it."""
    numbers = number.take(len(UP_AISLES) + 1)
    blocks = bays(UP, [UA + 0.4, *UP_AISLES, UB - 0.4], numbers, visitors, d=12)
    mids = [(a + b) / 2 for a, b in zip([UA, *UP_AISLES], [*UP_AISLES, UB])]
    ways = [Way(s, 1.5, 0, 3) for s in mids[1:-1]]
    tier(m, UP, U1, blocks, crowd, seat="Seats_Grey", aisle="Aisle_Ochre", index=1, ao=lambda k: 0.9, low=low, pitch=0.6)
    band(m, UP, UA, UB, 2.7, U1[-1].y + 0.3, 3.8, U1[-1].y + 0.3, "Concrete_Light", shade=0.8)
    fronted(m, UP, UA, UB, 3.8, U1[-1].y + 0.3, U2[0].y + 0.4, ways, low, rail=not low)
    tier(m, UP, U2, blocks, crowd, seat="Seats_Grey", aisle="Aisle_Ochre", ways=ways, index=1, ao=lambda k: 0.88 - 0.3 * k, low=low, pitch=0.6, row0=3)
    for w in ways:
        way_in(m, UP, U2, w, frame="Parapet", high=2.1, parapet=0.5, shade=0.9)
    if low:
        underlay(m, UP, UA, UB, U1)
        underlay(m, UP, UA, UB, U2)
    d, y = back(U2)
    band(m, UP, UA, UB, d, y, d, y + 1.0, "Parapet", shade=0.6)
    band(m, UP, UA, UB, d + 0.3, y, d + 0.3, 41.0, "Concrete_Dark", shade=0.55)
    for u in (UA, UB):
        flank(m, UP, [*U1, *U2], u, "Parapet", y0=22.0, parapet=0.9, every=3)


# --------------------------------------------------------------------------
# The big roof: one sheet over the west and the north, hung from white trusses that stand on it.
def roof_y(f):
    """The top of the sheet, from the front edge (0) to the back (1)."""
    return 43.9 - 3.2 * f


WEST_FRONT, NORTH_FRONT = 39.0, -60.0
SPACE_W, SPACE_N, FAN = 13, 9, 11


def lines():
    """Every truss from the south end round to the east end: front, back, roof, and where it and its beam start."""
    out = []
    for x in np.linspace(WEST_END - 0.5, HUB[0], SPACE_W + 1):
        out.append((np.array([x, WEST_FRONT]), np.array([x, 101.0]), "Near", 0.0, 0.015))
    for k in range(1, FAN):
        t = math.pi / 2 * k / FAN
        reach = np.array([-math.sin(t) * 74.5, math.cos(t) * 63.0])
        # Every other truss stops short of the hub, where there is no room for it. So do two in three of the beams.
        out.append((HUB + [-1, 1] * np.array([0.4, 0.4]), HUB + reach, "Near" if k <= FAN // 2 else "Left", 0.13 if k % 2 == 0 else 0.3, 0.05 if k % 3 == 2 else 0.42))
    for z in np.linspace(HUB[1], NORTH_END + 0.5, SPACE_N + 1):
        out.append((np.array([NORTH_FRONT, z]), np.array([HUB[0] - 74.5, z]), "Left", 0.0, 0.015))
    return out


LINES = lines()
CLEAR = 0.42  # the front of the main stand's roof is clear


def at_roof(line, f, lift=0.0, aside=0.0):
    a, b = line[0], line[1]
    t = (b - a) / np.linalg.norm(b - a)
    p = a + (b - a) * f + np.array([-t[1], t[0]]) * aside
    return np.array([p[0], roof_y(f) + lift, p[1]])


def big_roof(m: Mesh, low: bool):
    for i, (one, two) in enumerate(zip(LINES[:-1], LINES[1:])):
        node = "Near" if i < SPACE_W + (FAN + 1) // 2 else "Left"
        m.at(f"Cutaway_{node}_Roof")
        west = i < SPACE_W
        fan = SPACE_W <= i < SPACE_W + FAN
        sheet = lambda f, lift=0.0: [at_roof(one, f, lift), at_roof(two, f, lift)]
        start = CLEAR if west else 0.02
        steps = np.linspace(start, 1, 3 if low else 5)
        # The bays of the corner widen towards the back, so the pattern is measured from the middle of each.
        wide = [np.linalg.norm(np.subtract(*sheet(f))) / 2 for f in steps]
        long = np.linalg.norm(one[1] - one[0])
        cover = lambda tile: [[(side * w / tile[0], -f * long / tile[1]) for side in (-1, 1)] for w, f in zip(wide, steps)]
        m.grid("Roof_Beige", [sheet(f) for f in steps], uv=cover((9.0, 9.0)))
        m.grid("Roof_Under", [sheet(f, -0.35) for f in steps], uv=cover((4.5, 6.0)), shade=np.linspace(1.05, 0.95, len(steps))[:, None].repeat(2, 1))
        m.quad("Tube_Fine", *sheet(1, -0.5), *sheet(1, 0.1)[::-1], shade=0.9)
        if west:
            m.grid("Roof_Clear", [sheet(0.01), sheet(CLEAR)])
            m.quad("Tube_Fine", *sheet(CLEAR, -0.4), *sheet(CLEAR, 0.05)[::-1], shade=0.8)
        # Light bars that part each bay, and the rows of lamps halfway up every other one.
        if not low:
            mid = (np.add(one[0], two[0]) / 2, np.add(one[1], two[1]) / 2)
            m.beam("Beam_Dark", at_roof(mid, 0.12 if fan else 0.02, -0.5), at_roof(mid, 0.99, -0.5), 0.09, 3)
        if i % 2 == 0 and not fan:
            lamps(m, one, two, 0.47, low)
    for i, line in enumerate(LINES):
        m.at(f"Cutaway_{line[2]}_Roof")
        beam(m, line)
        truss(m, line, low)
        if i:
            # Thin crossed ties between the masts.
            a, b = LINES[i - 1], line
            for u, v in ((a, b), (b, a)):
                if not low:
                    m.beam("Tube_Fine", mast_top(u), at_roof(v, 1.0, 0.4), 0.06, 3)
    front_edge(m, low)
    gables(m, low)


def beam(m: Mesh, line):
    """The deep dark beam that shows under the sheets."""
    f0, w, deep = line[4], 0.36, 1.4
    a = [at_roof(line, f, lift, side) for f in (f0, 0.99) for side in (-w, w) for lift in (-0.35, -0.35 - deep)]
    m.quad("Beam_Dark", a[0], a[4], a[5], a[1], shade=0.9)
    m.quad("Beam_Dark", a[2], a[6], a[7], a[3], shade=0.9)
    m.quad("Beam_Dark", a[1], a[5], a[7], a[3], shade=0.7)


def mast_top(line):
    p = at_roof(line, 0.995)
    return np.array([p[0], 53.0, p[2]])


def truss(m: Mesh, line, low: bool):
    """Two chords on the roof and one above them, tied back to a mast behind the stand."""
    f0 = line[3]
    peak = 0.42
    high = lambda f: float(np.interp(f, [0, peak, 1], [2.9, 6.4, 3.4]))
    wide = 1.15
    top = lambda f: at_roof(line, f, high(f))
    for side in (-wide, wide):
        m.beam("Tube_White", at_roof(line, f0, 0.45, side), at_roof(line, 1.0, 0.45, side), 0.15, 3 if low else 4)
    knots = [f0, peak, 1.0]
    for a, b in zip(knots[:-1], knots[1:]):
        m.beam("Tube_White", top(a), top(b), 0.17, 3 if low else 4)
    count = 3 if low else (9 if f0 == 0 else 7)
    f = np.linspace(f0, 1, count + 1)
    for k in range(count):
        mid = (f[k] + f[k + 1]) / 2
        for side in (-wide, wide):
            for g in (f[k], f[k + 1]):
                m.beam("Tube_White", at_roof(line, g, 0.45, side), top(mid), 0.085, 3)
    if f0 == 0:
        for side in (-wide, wide):
            m.beam("Tube_White", at_roof(line, 0, 0.0, side), top(0), 0.12, 3)
    head, (a, b) = mast_top(line), line[:2]
    t = (b - a) / np.linalg.norm(b - a)
    out = lambda e, y: np.array([b[0] + t[0] * e, y, b[1] + t[1] * e])
    m.beam("Tube_White", top(peak), head, 0.15, 4)
    for side in (-1.2, 1.2):
        m.beam("Tube_White", at_roof(line, 0.985, 0.2, side), head, 0.24, 4 if low else 6)
    # The strut that holds it out behind the wall, and the big column in the street.
    tip = out(8.6, 42.0)
    m.at(bundle.OUTWORKS)
    m.beam("Tube_White", head, tip, 0.2, 4)
    m.beam("Tube_White", tip, out(1.6, 28.0), 0.24, 4)
    m.beam("Tube_White", tip, out(0.3, 41.0), 0.16, 4)
    m.beam("Tube_Grey", out(1.6, FOOT), out(1.6, 40.6), 0.62, 5 if low else 9)


def lamps(m: Mesh, one, two, f, low):
    """A row of lamps under the sheets, between two beams."""
    a, b = at_roof(one, f, -1.3), at_roof(two, f, -1.3)
    front = at_roof(one, f - 0.02, -1.3) - a
    front /= np.linalg.norm(front)
    m.beam("Lamp_Case", a, b, 0.09, 3)
    for k in range(3 if low else 9):
        c = a + (b - a) * ((k + 0.5) / (3 if low else 9))
        side = (b - a) / np.linalg.norm(b - a) * (0.32 if not low else 1.0)
        tilt = front * 0.3 - np.array([0, 0.3, 0])
        m.quad("Floodlight_Emissive", c - side - tilt * 0.8, c + side - tilt * 0.8, c + side + tilt * 0.2 - [0, 0.35, 0], c - side + tilt * 0.2 - [0, 0.35, 0])


def front_edge(m: Mesh, low: bool):
    """The walk along the front of the roof: rails, a gutter, and lamps all the way."""
    for node, k0, k1 in (("Near", 0, SPACE_W), ("Left", SPACE_W + FAN, len(LINES) - 1)):
        m.at(f"Cutaway_{node}_Roof")
        a, b = at_roof(LINES[k0], 0), at_roof(LINES[k1], 0)
        out = np.array([0.0, 0.0, -1.0]) if node == "Near" else np.array([1.0, 0.0, 0.0])
        if node == "Near":
            a = a + [0.6, 0, 0]
        for lift, r in ((-0.9, 0.2), (0.2, 0.26), (1.6, 0.09), (2.9, 0.12)):
            m.beam("Tube_White", a + [0, lift, 0] + out * 0.3, b + [0, lift, 0] + out * 0.3, r, 4)
        m.quad("Fascia_White", a + [0, -1.0, 0], b + [0, -1.0, 0], b + [0, 0.25, 0], a + [0, 0.25, 0], shade=0.9)
        n = k1 - k0
        t = (b - a) / np.linalg.norm(b - a)
        for i in range(n):
            for k in range(2 if low else 6):
                c = a + (b - a) * ((i + (k + 1) / (3 if low else 7)) / n) + [0, 0.75, 0] + out * 0.5
                w = t * (0.33 if not low else 1.0)
                up = np.array([0, 0.33, 0]) - out * 0.28
                m.quad("Floodlight_Emissive", c - w - up, c + w - up, c + w + up, c - w + up)
                if not low:
                    m.quad("Lamp_Case", c - w - up - out * 0.12, c + w - up - out * 0.12, c + w + up - out * 0.12, c - w + up - out * 0.12)
    # Where both edges meet, a small platform hides the corner.
    m.at("Cutaway_Near_Roof")
    m.box("Tube_White", (HUB[0] - 2.4, 42.4, HUB[1] - 0.2), (HUB[0] + 0.4, 44.2, HUB[1] + 2.4), shade=0.8)


def gables(m: Mesh, low: bool):
    """The glass walls at the two ends of the big roof, with a white lattice over them."""
    # As places along the depth of the stand: near or left, plane, front of the glass, foot of the wall, direction outwards.
    for node, at, d0, foot, wall_foot, out in (
        ("Near", lambda d, y, e=0.0: (WEST_END + e, y, NEAR + d), -1.4, 25.0, 19.4, 1),
        ("Left", lambda d, y, e=0.0: (NORTH - d, y, NORTH_END - e), 0.4, 23.2, 18.6, 1),
    ):
        west = node == "Near"
        size = 60.0 if west else 73.0  # from the front rows to the back of the roof
        lip = (WEST_FRONT - NEAR) if west else (NORTH - NORTH_FRONT)
        under = lambda d: roof_y(np.clip((d - lip) / (size - lip), 0, 1)) - 0.4
        box = 38.0 if west else 50.6  # where the upper tier starts
        slope = lambda d: 25.6 + (d - box) * 0.66
        end = box + 23.5
        m.at(f"Cutaway_{node}_Roof")
        places = np.linspace(d0, end - 1.5, 5 if low else 9)
        base = lambda d: foot if d <= box else slope(d)
        cuts = sorted({*places, box})
        m.grid("Gable_Glass", [[at(d, base(d)) for d in cuts], [at(d, under(d)) for d in cuts]])
        # The lattice: posts, level bars and crosses.
        posts = np.linspace(d0, end - 3, 5 if low else 10)
        for d in posts:
            m.beam("Tube_White", at(d, base(d), 0.5), at(d, under(d), 0.5), 0.1, 3)
            if not low:
                m.beam("Tube_Fine", at(d, base(d), 1.5), at(d, under(d), 1.5), 0.07, 3)
        for k in range(1, 3 if low else 4):
            h = foot + (under(0) - foot) * k / (3 if low else 4)
            stop = max(d for d in np.linspace(d0, end, 80) if base(d) < h)
            m.beam("Tube_White", at(d0, h, 0.5), at(stop, h, 0.5), 0.08, 3)
        for a, b in zip(posts[:-1], posts[1:]):
            for u, v in ((a, b), (b, a)):
                m.beam("Tube_White", at(u, base(u), 0.5), at(v, under(v), 0.5), 0.06, 3)
        # A tall thin mast of lattice where the glass meets the concrete.
        c = box + 0.6
        for u, v in ((-0.7, 0.6), (0.7, 0.6), (0.7, 2.0), (-0.7, 2.0)):
            m.beam("Tube_White", at(c + u, 1.8, v), at(c + u, 43.4, v), 0.09, 3)
        if not low:
            for k in range(20):
                y = 1.8 + 2.08 * k
                s = 1 if k % 2 else -1
                m.beam("Tube_White", at(c - 0.7 * s, y, 0.6), at(c + 0.7 * s, y + 2.08, 0.6), 0.05, 3)
                m.beam("Tube_White", at(c - 0.7 * s, y, 2.0), at(c + 0.7 * s, y + 2.08, 2.0), 0.05, 3)
        # The grey wall under the glass, down to the roof of the corner.
        m.at("Bowl_Structure")
        m.quad("Cladding_Grey", at(d0, wall_foot), at(box + 0.3, wall_foot), at(box + 0.3, foot), at(d0, foot), shade=0.9)
        m.beam("Tube_White", at(d0, foot, 0.2), at(box, foot, 0.2), 0.16, 4)
        if not west:
            # Past the small round corner the wall goes all the way down.
            m.quad("Cladding_Grey", at(24.0, FOOT), at(box + 0.3, FOOT), at(box + 0.3, wall_foot), at(24.0, wall_foot), shade=0.8)
        # The side of the boxes and of the upper tier: raking concrete, and grey panels below it.
        inner = box - 3.5
        m.polygon("Parapet", [at(inner, 14.0, 0.05), at(box + 0.4, 14.0, 0.05), at(box + 0.4, foot + 0.3, 0.05), at(inner, foot + 0.3, 0.05)], shade=0.8)
        edge = lambda e: [at(box - 2.6, slope(box) - 2.0, e), at(end, slope(end) - 2.6, e), at(end, slope(end) + 0.5, e), at(box - 2.6, slope(box) + 0.3, e)]
        m.polygon("Parapet", edge(0.7))
        p, q = edge(0.7), edge(0.0)
        m.quad("Parapet", p[3], p[2], q[2], q[3])
        m.quad("Parapet", p[0], p[1], q[1], q[0], shade=0.6)
        rear = end + 2.2
        m.polygon("End_Panels", [at(box, 4.6, 0.02), at(rear, 4.6, 0.02), at(rear, 40.0, 0.02), at(end, slope(end), 0.02), at(box, slope(box), 0.02)])
        for y in (5.4, 9.0, 13.4, 18.4, 22.0, 26.3):
            a = max(box + 7.5, box + (y - 23.0) / 0.66 + 1.5) if not low else box + 10
            p = [at(v, y, e) for v, e in ((a, 0), (rear, 0), (rear, 1.0), (a, 1.0))]
            m.quad("Tube_Grey", *p, shade=0.9)
            m.quad("Tube_Grey", p[3], p[2], np.subtract(p[2], [0, 0.35, 0]), np.subtract(p[3], [0, 0.35, 0]), shade=0.7)
            m.quad("Tube_Grey", *(np.subtract(v, [0, 0.35, 0]) for v in p), shade=0.5)
        if not low:
            for k, (d, y) in enumerate(((12, 7), (17, 10.8), (20.5, 15.4), (13.6, 15.4), (18, 19.8), (21, 23.6), (15.5, 23.6))):
                a = box + d
                m.quad("Glass_Blue", at(a, y, 0.08), at(a + 1.5, y, 0.08), at(a + 1.5, y + 1.3, 0.08), at(a, y + 1.3, 0.08))
        # The open ground floor under it.
        m.quad("Brick_Pink", at(box - 2, FOOT, -4.0), at(rear, FOOT, -4.0), at(rear, 4.7, -4.0), at(box - 2, 4.7, -4.0), shade=0.7)
        m.quad("Back_Dark", at(box, 4.6, 0), at(rear, 4.6, 0), at(rear, 4.6, -4.0), at(box, 4.6, -4.0), shade=0.7)
        for d in np.linspace(box + 3, rear - 1, 4):
            m.beam("Tube_Grey", at(d, FOOT, -0.7), at(d, 4.6, -0.7), 0.42, 7)


def backs(m: Mesh, low: bool):
    """The street side of the two tall stands: grey panels over an open ground floor."""
    m.at("Bowl_Structure")
    e = 25.6
    band(m, UP, UA, UB, 19.5, FOOT, 19.5, 4.7, "Brick_Pink", shade=0.75)
    band(m, UP, UA, UB, 19.5, 4.6, e, 4.6, "Back_Dark", shade=0.6)
    levels = [(4.6, 9.0, "End_Panels"), (9.0, 11.0, "Strip_Windows"), (11.0, 15.5, "End_Panels"), (15.5, 17.5, "Strip_Windows"), (17.5, 22.0, "End_Panels"), (22.0, 24.0, "Strip_Windows"), (24.0, 40.6, "End_Panels")]
    for y0, y1, name in levels:
        band(m, UP, UA, UB, e, y0, e, y1, name)
    for y in (9.0, 15.5, 22.0, 30.0):
        band(m, UP, UA, UB, e, y, e + 0.8, y, "Tube_Grey", shade=0.9)
        band(m, UP, UA, UB, e + 0.8, y - 0.3, e + 0.8, y, "Tube_Grey", shade=0.7)
    # Lifts and stairs in ribbed grey boxes.
    for u0, u1, y0, y1 in ((UA + 1, UA + 12, 3.0, 24.0), (up_turn(20), up_turn(30), 3.0, 26.0), (up_turn(62), up_turn(72), 3.0, 26.0), (UB - 13, UB - 2, 3.0, 24.0)):
        band(m, UP, u0, u1, e + 4.6, y0, e + 4.6, y1, "Cladding_Silver", shade=0.95)
        band(m, UP, u0, u1, e, y1, e + 4.6, y1, "Cladding_Silver")
        band(m, UP, u0, u1, e, y0, e + 4.6, y0, "Cladding_Silver", shade=0.5)
        for u in (u0, u1):
            m.quad("Cladding_Silver", p3(UP, u, e, y0), p3(UP, u, e + 4.6, y0), p3(UP, u, e + 4.6, y1), p3(UP, u, e, y1), shade=0.8)


# --------------------------------------------------------------------------
def east_roof(m: Mesh, low: bool):
    """A flat roof of pale strips with light trusses over it, and the raking concrete ribs behind the stand."""
    m.at("Cutaway_Far_Roof")
    a, b, z0, z1 = -60.0, 60.5, -39.5, -64.0
    m.quad("Fascia_White", (a, 19.1, z0), (b, 19.1, z0), (b, 22.1, z0), (a, 22.1, z0))
    m.quad("Fascia_White", (a, 22.1, z0), (b, 22.1, z0), (b, 22.1, z0 - 0.5), (a, 22.1, z0 - 0.5))
    m.quad("Fascia_White", (a, 19.1, z0), (b, 19.1, z0), (b, 19.3, z0 - 0.9), (a, 19.3, z0 - 0.9), shade=0.7)
    m.quad("Roof_Strips", (a, 21.6, z0 - 0.5), (b, 21.6, z0 - 0.5), (b, 20.6, z1), (a, 20.6, z1))
    m.quad("Roof_Dark", (a, 20.2, z0 - 0.9), (b, 20.2, z0 - 0.9), (b, 19.9, z1), (a, 19.9, z1), shade=0.6)
    m.quad("Fascia_White", (NORTH - 0.4, 19.0, NORTH_END), (a, 19.1, z0), (a, 22.1, z0), (NORTH - 0.4, 22.1, NORTH_END))
    m.quad("Fascia_White", (a, 19.6, z1), (b, 19.6, z1), (b, 20.7, z1), (a, 20.7, z1), shade=0.8)
    count = 11 if low else 21
    for x in np.linspace(a + 2.5, b - 2.5, count):
        if low:
            m.beam("Tube_Grey", (x, 23.8, z0 - 1), (x, 23.0, z1 + 1), 0.12, 3)
        else:
            lattice(m, "Tube_Grey", (x, 21.9, z0 - 1.2), (x, 21.0, z1 + 0.8), 1.9, bays=5, r=0.1, web=0.06, sides=3)
        m.beam("Beam_Dark", (x, 19.9, z0 - 1), (x, 19.6, z1), 0.2, 4, round_=False)
    for z in (z0 - 8.5, z0 - 16.5):
        m.beam("Tube_Grey", (a + 2.5, 23.5, z), (b - 2.5, 23.5, z), 0.14, 3)
        m.beam("Tube_Grey", (a + 2.5, 21.7, z), (b - 2.5, 21.7, z), 0.12, 3)
    for x in np.linspace(a + 2.5, b - 2.5, 12 if low else 36):
        m.quad("Floodlight_Emissive", (x - 0.35, 22.3, z0 - 0.1), (x + 0.35, 22.3, z0 - 0.1), (x + 0.35, 22.85, z0 - 0.3), (x - 0.35, 22.85, z0 - 0.3))
        m.beam("Lamp_Case", (x, 22.1, z0 - 0.35), (x, 22.7, z0 - 0.35), 0.07, 3)
    # Behind: brick, a row of windows, then the sloping underside of the rows between concrete ribs.
    m.at("Bowl_Structure")
    m.quad("Brick_Pink", (a, FOOT, -65), (b, FOOT, -65), (b, 1.4, -65), (a, 1.4, -65), shade=0.85)
    m.quad("Strip_Windows", (a, 1.4, -65), (b, 1.4, -65), (b, 3.4, -65), (a, 3.4, -65))
    m.quad("Parapet", (a, 3.4, -65), (b, 3.4, -65), (b, 5.4, -65.2), (a, 5.4, -65.2), shade=0.8)
    m.quad("Concrete_Dark", (a, 5.4, -65.2), (b, 5.4, -65.2), (b, 18.6, -68.2), (a, 18.6, -68.2), shade=1.1)
    m.quad("Parapet", (a, 18.6, -68.2), (b, 18.6, -68.2), (b, 20.4, -68.2), (a, 20.4, -68.2), shade=0.9)
    m.quad("Parapet", (a, 20.4, -68.2), (b, 20.4, -68.2), (b, 20.4, z1), (a, 20.4, z1))
    for x in np.linspace(a + 1.5, b - 1.5, 9 if low else 19):
        side = [(-65.0, 4.2), (-66.4, 4.2), (-70.4, 19.4), (-68.9, 21.0), (-66.4, 9.0), (-65.0, 8.0)]
        for e in (-0.3, 0.3):
            m.polygon("Parapet", [(x + e, y, z) for z, y in side], shade=0.95)
        for (za, ya), (zb, yb) in zip(side[1:4], side[2:5]):
            m.quad("Parapet", (x - 0.3, ya, za), (x + 0.3, ya, za), (x + 0.3, yb, zb), (x - 0.3, yb, zb), shade=0.8)
        m.beam("Parapet", (x, FOOT, -67.6), (x, 9.0, -67.2), 0.42, 4, round_=False, shade=0.85)


def south_roof(m: Mesh, low: bool):
    """The white roof of the south stand, hung from a row of masts over the street, and the street front below."""
    m.at("Cutaway_Right_Roof")
    a, b = -39.0, 39.0
    lip, ridge, eave = (60.5, 23.1), (87.6, 27.6), (102.5, 23.4)
    q = lambda name, p0, p1, shade=1.0: m.quad(name, (p0[0], p0[1], a), (p0[0], p0[1], b), (p1[0], p1[1], b), (p1[0], p1[1], a), shade=shade)
    q("Fascia_White", (60.5, 20.0), lip)
    q("Fascia_White", (60.5, 20.0), (61.6, 20.2), 0.7)
    q("Roof_White", lip, ridge)
    q("Roof_White", ridge, eave)
    q("Fascia_White", eave, (102.5, 21.2), 0.85)
    q("Roof_Dark", (61.6, 20.5), (87.6, 22.6), 0.55)
    q("Roof_Dark", (87.6, 22.6), (102.4, 21.2), 0.5)
    for z in np.linspace(a + 1, b - 1, 6 if low else 10):
        m.beam("Beam_Dark", (61.5, 20.3, z), (98, 21.8, z), 0.22, 4, round_=False)
    for z, x in ((a, 85.0), (b, 95.6)):
        # Dark sheets close the seams to the roofs of the corners, and the ends of the back wall.
        e = z - math.copysign(0.05, z)
        m.polygon("Roof_Dark", [(61.6, 19.9, e), (88.0, 18.4, e), (102.4, 18.4, e), (102.4, 21.2, e), (87.6, 22.6, e), (61.6, 20.6, e)], shade=0.5)
        m.quad("Concrete_Dark", (x, 6.0, e), (99.0, 6.0, e), (99.0, 21.0, e), (x, 21.0, e), shade=0.5)
    # Short pieces of the white edge join it to the stands beside it.
    m.quad("Fascia_White", (60.5, 19.6, b), (WEST_END, 19.6, b + 0.7), (WEST_END, 23.1, b + 0.7), (60.5, 23.1, b))
    m.quad("Fascia_White", (60.5, 19.6, a), (59.9, 19.6, a - 0.5), (59.9, 22.6, a - 0.5), (60.5, 23.1, a))
    # Two frames of lamps on the front edge.
    for z in (-24.0, 24.0):
        for k in range(3 if low else 9):
            for h in range(1 if low else 2):
                c = z + (k - (1 if low else 4)) * (3.0 if low else 0.95)
                w = 1.2 if low else 0.36
                y = 23.7 + h * 0.8
                m.quad("Floodlight_Emissive", (60.9, y, c - w), (60.9, y, c + w), (61.1, y + 0.55, c + w), (61.1, y + 0.55, c - w))
        for y in (23.5, 24.4, 25.2):
            m.beam("Tube_White", (61.2, y, z - 4.6), (61.2, y, z + 4.6), 0.06, 3)
        for c in (-4.6, 0, 4.6):
            m.beam("Tube_White", (61.2, 23.0, z + c), (61.2, 25.2, z + c), 0.07, 3)
    # Pale green sheets close both ends.
    for z, x in ((a, 87.0), (b, 97.2)):
        m.polygon("Cladding_Cream", [(60.5, 21.3, z), (102.5, 21.3, z), (102.5, 23.4, z), (87.6, 27.6, z), (60.5, 23.1, z)])
        # Beside the round corners they reach further down, over the brick.
        foot, e = 14.0 + (x - 87.0) * 0.44, z + math.copysign(0.3, z)
        m.polygon("Cladding_Cream", [(x + 0.8, foot, e), (102.5, 21.3, e), (x + 0.8, 21.3, e)])
    frames = np.linspace(a + 0.6, b - 0.6, 10)
    for z in frames:
        head = (102.0, 33.0, z)
        m.at("Cutaway_Right_Roof")
        m.beam("Tube_White", head, (87.6, 28.0, z), 0.2, 4 if low else 6)
        m.beam("Tube_White", (87.6, 28.0, z), (66.0, 24.2, z), 0.12, 3)
        m.at(bundle.OUTWORKS)
        m.beam("Tube_Grey", (102.3, 21.2, z), head, 0.3, 5 if low else 8)
        m.beam("Tube_White", head, (110.0, 22.0, z), 0.2, 4 if low else 6)
        m.beam("Tube_White", (110.0, 22.0, z), (102.4, 22.6, z), 0.16, 4)
        m.beam("Tube_White", (110.0, 22.0, z), (107.8, 11.0, z), 0.24, 4 if low else 6)
        m.beam("Tube_White", (102.4, 22.0, z), (107.8, 11.0, z), 0.24, 4 if low else 6)
        m.beam("Tube_Grey", (107.8, FOOT, z), (107.8, 11.2, z), 0.7, 6 if low else 10)
    for z0, z1 in zip(frames[:-1], frames[1:]):
        m.beam("Tube_Fine", (102.0, 33.0, z0), (102.4, 23.0, z1), 0.06, 3)
        m.beam("Tube_Fine", (102.0, 33.0, z1), (102.4, 23.0, z0), 0.06, 3)
    m.beam("Tube_White", (102.0, 33.0, a + 0.6), (102.0, 33.0, b - 0.6), 0.1, 3)
    m.beam("Tube_White", (110.0, 22.0, a + 0.6), (110.0, 22.0, b - 0.6), 0.1, 3)

    # The street side: blue glass under the roof, a deck over the shops, and brick at both ends.
    m.at("Bowl_Structure")
    q("Glass_Blue", (100.2, 6.0), (100.2, 13.0))
    q("Parapet", (100.2, 13.0), (100.2, 14.2), 0.95)
    q("Glass_Blue", (100.2, 14.2), (100.2, 21.2))
    for y in (6.0, 13.6):
        q("Tube_Grey", (100.2, y), (102.4, y), 0.9)
        q("Tube_Grey", (102.4, y - 0.5), (102.4, y), 0.85)
        q("Tube_Grey", (100.2, y - 0.5), (102.4, y - 0.5), 0.55)
    q("Concrete_Dark", (100.2, 5.4), (94.0, 4.0), 0.7)
    q("Wall_Black", (94.0, -1.5), (94.0, 4.0))
    q("Glass_Blue", (94.05, -1.2), (94.05, 2.2), 0.8)
    q("Deck_Dark", (94.0, -1.5), (106.9, -1.5), 0.9)
    q("Shop_Front", (106.9, FOOT + 0.6), (106.9, -2.2))
    q("Wall_Black", (106.9, -2.2), (106.9, -1.2))
    if not low:
        for y in (-0.8, -0.3):
            m.beam("Rail", (106.8, y, a), (106.8, y, b), 0.05, 3)
        for z in np.linspace(a, b, 40):
            m.beam("Rail", (106.8, -1.5, z), (106.8, -0.3, z), 0.05, 3)
    for z, x in ((a - 0.02, 86.0), (b + 0.02, 96.0)):
        m.polygon("Brick_Pink", [(x, FOOT, z), (100.2, FOOT, z), (100.2, 20.0, z), (x, 13.7 + (x - 86) * 0.44, z)])
        if z < 0:
            m.quad("Glass_Blue", (92.5, 6.0, z - 0.06), (100.0, 6.0, z - 0.06), (100.0, 17.5, z - 0.06), (92.5, 14.5, z - 0.06))
        m.quad("Wall_Black", (94.0, FOOT, z), (106.9, FOOT, z), (106.9, -1.4, z), (94.0, -1.4, z))


# --------------------------------------------------------------------------
def drum(m: Mesh, node, at, a0, a1, apex, eaves, walls, low, posts=0, masts=0.0):
    """A quarter of a round building in a corner: walls in bands, a low cone of a roof, and masts round it."""
    cx, cz, r = at
    turn = np.radians(np.linspace(a0, a1, 7 if low else 15))
    ring = lambda e, y: [(cx + math.cos(t) * e, y, cz + math.sin(t) * e) for t in turn]
    m.at("Bowl_Structure")
    for y0, y1, name, e in walls:
        m.grid(name, [ring(r + e, y0), ring(r + e, y1)])
    m.at(node)
    inner = 1.0
    slope = lambda e: apex + (eaves - apex) * (e / r) ** 1.3
    m.grid("Roof_White", [ring(e, slope(e)) for e in np.linspace(inner, r + 1.0, 3 if low else 5)])
    m.grid("Fascia_White", [ring(r + 1.0, eaves - 1.0), ring(r + 1.0, eaves - 0.1)], shade=0.95)
    m.grid("Fascia_White", [ring(r + 1.0, eaves - 1.0), ring(r - 0.2, eaves - 1.0)], shade=0.6)
    m.grid("Roof_Dark", [ring(inner, apex - 2.0), ring(r, eaves - 1.0)], shade=0.5)
    for k in (0, -1):
        # The open ends of the wedge, seen from under the roofs beside it.
        edge = np.linspace(inner, r + 1.0, 4)
        m.grid("Roof_Dark", [[ring(e, apex - 2.0 + (eaves - apex + 1.0) * e / r)[k] for e in edge], [ring(e, slope(e))[k] for e in edge]], shade=0.5)
    if not posts:
        return
    tips = []
    for a in np.radians(np.linspace(a0 + (a1 - a0) * 0.04, a1 - (a1 - a0) * 0.04, posts)):
        out = np.array([math.cos(a), 0, math.sin(a)])
        side = np.array([-out[2], 0, out[0]])
        c = np.array([cx, 0, cz])
        p = lambda e, y, w=0.0: c + out * e + side * w + [0, y, 0]
        m.at("Bowl_Structure")
        m.beam("Tube_Grey", p(r + 0.9, FOOT), p(r + 0.9, eaves - 0.6), 0.36, 5 if low else 8)
        m.at(node)
        tip = p(r - 0.6, masts)
        tips.append(tip)
        m.beam("Tube_Grey", p(r + 0.9, eaves - 0.6), tip, 0.2, 4 if low else 6)
        for w in (-2.2, 2.2):
            m.beam("Tube_Grey", tip, p(r * 0.68, slope(r * 0.68) + 0.1, w), 0.12, 3)
        m.beam("Tube_Grey", tip, p(r + 4.4, eaves - 0.4), 0.12, 3)
        m.beam("Tube_Grey", p(r + 4.4, eaves - 0.4), p(r + 0.9, eaves - 5.5), 0.14, 3)
    for u, v in zip(tips[:-1], tips[1:]):
        m.beam("Tube_Grey", u, v, 0.1, 3)


def corners(m: Mesh, low: bool):
    windows = [(FOOT, -0.4, "Brick_Pink", 0.6), (-0.4, 19.2, "Ring_Windows", 0.0)]
    drum(m, "Cutaway_Right_Roof", SW_AT, 0, 90, 23.0, 20.0, windows, low, posts=7, masts=26.6)
    windows = [(FOOT, 1.6, "Brick_Pink", 0.4), (1.6, 19.2, "Ring_Windows", 0.0)]
    drum(m, "Cutaway_Right_Roof", SE_AT, 270, 360, 23.0, 20.0, windows, low, posts=6, masts=26.0)
    windows = [(FOOT, 4.0, "Brick_Pink", 0.3), (4.0, 19.0, "Cladding_Grey", 0.0)]
    drum(m, "Cutaway_Left_Roof", NE_AT, 180, 270, 22.6, 20.0, windows, low)
    # A bent truss carries the small roof in the north-east from outside.
    m.at("Cutaway_Left_Roof")
    cx, cz, r = NE_AT
    turn = np.radians(np.linspace(184, 266, 6 if low else 11))
    bow = lambda e, y: [np.array([cx + math.cos(t) * e, y, cz + math.sin(t) * e]) for t in turn]
    lo, hi, out = bow(r + 1.6, 20.2), bow(r + 1.6, 23.8), bow(r + 4.4, 21.8)
    for k in range(len(turn) - 1):
        for row in (lo, hi, out):
            m.beam("Tube_White", row[k], row[k + 1], 0.14, 4)
        for u, v in ((lo, hi), (hi, out), (out, lo)):
            m.beam("Tube_White", u[k], v[k], 0.08, 3)
            m.beam("Tube_White", u[k], v[k + 1], 0.07, 3)
    # Two bent white frames stand outside the glass of the north's end.
    for e in (0.4, 2.4):
        bent = [(NORTH + 0.6 - e * 0.3, y, NORTH_END - out) for y, out in ((21.5, 0.6), (27, 3.2), (33, 4.2), (39, 3.6), (44.5, 0.8))]
        m.tube("Tube_White", bent, 0.13, 3 if low else 5)
    # The silver lift tower beside the main stand.
    m.at("Bowl_Structure")
    c, r = (76.0, 77.0), 3.1
    sides = 10 if low else 18
    m.cone("Cladding_Silver", c, r, r, FOOT, 19.4, sides)
    for r0, r1, y0, y1 in ((r, r * 0.86, 19.4, 20.8), (r * 0.86, r * 0.5, 20.8, 21.8), (r * 0.5, 0.05, 21.8, 22.2)):
        m.cone("Cladding_Silver", c, r0, r1, y0, y1, sides)
    m.box("Wall_Black", (c[0] + 1.6, -3.0, c[1] + 1.2), (c[0] + 3.0, 18.6, c[1] + 2.7), skip="y")


def screens(m: Mesh):
    """The big screen hangs inside the glass of the north's east end. A second one hangs across from it."""
    m.at("Cutaway_Left_Roof")
    y0, y1 = 32.8, 40.8
    m.box("Lamp_Case", (-90.4, y0 - 0.5, NORTH_END + 0.2), (-73.6, y1 + 0.5, NORTH_END + 0.75))
    z = NORTH_END + 0.8
    screen(m, "NW", (-90.0, y0, z), (-74.0, y0, z), (-74.0, y1, z), (-90.0, y1, z))
    m.at("Cutaway_Near_Roof")
    m.box("Lamp_Case", (WEST_END - 0.75, y0 - 0.5, 51.6), (WEST_END - 0.2, y1 + 0.5, 68.4))
    x = WEST_END - 0.8
    screen(m, "SE", (x, y0, 52.0), (x, y0, 68.0), (x, y1, 68.0), (x, y1, 52.0))


# --------------------------------------------------------------------------
def flight(m: Mesh, a, b, out, y0, y1, low, tread="Tread_Yellow"):
    """Steps between two points at the top, going down in direction `out` over their own depth."""
    a, b, out = (np.asarray(v, float) for v in (a, b, out))
    n = 5 if low else 14
    for k in range(n):
        f0, f1 = k / n, (k + 1) / n
        h0, h1 = y0 + (y1 - y0) * f0, y0 + (y1 - y0) * f1
        p = lambda v, f, y: (v[0] + out[0] * f, y, v[1] + out[1] * f)
        g = f0 + (f1 - f0) * 0.62
        m.quad("Brick_Paving", p(a, f0, h0), p(b, f0, h0), p(b, g, h0), p(a, g, h0))
        m.quad(tread if k % 2 else "Brick_Paving", p(a, g, h0), p(b, g, h0), p(b, f1, h0), p(a, f1, h0))
        m.quad("Parapet", p(a, f1, h1), p(b, f1, h1), p(b, f1, h0), p(a, f1, h0), shade=0.8)
    for v in (a, b):
        m.quad("Wall_Black", (v[0], FOOT, v[1]), (v[0] + out[0], FOOT, v[1] + out[1]), (v[0] + out[0], y1 + 0.8, v[1] + out[1]), (v[0], y0 + 1.0, v[1]))


def podium(m: Mesh, low: bool):
    """The brick decks round the two southern corners, with their black walls and steps down to the street."""
    m.at(bundle.OUTWORKS)
    deck = -1.5

    def ring(at, wide, a0, a1):
        cx, cz, r = at
        turn = np.radians(np.linspace(a0, a1, 6 if low else 12))
        row = lambda e, y: [(cx + math.cos(t) * e, y, cz + math.sin(t) * e) for t in turn]
        m.grid("Brick_Paving", [row(r, deck), row(r + wide, deck)])
        m.grid("Wall_Black", [row(r + wide, FOOT), row(r + wide, deck + 1.1)])
        m.grid("Brick_Pink", [row(r + wide, deck + 1.1), row(r + wide - 0.4, deck + 1.1)])
        for k in (0, -1):
            m.quad("Wall_Black", (*row(r, FOOT)[k][:1], FOOT, row(r, FOOT)[k][2]), row(r + wide, FOOT)[k], row(r + wide, deck + 1.1)[k], row(r, deck + 1.1)[k])

    ring(SW_AT, 7.5, 2, 58)
    ring(SE_AT, 9.0, 290, 356)
    # Down to the car park in the south-west, and to the street in the south-east.
    flight(m, (84.6, 77.3), (78.4, 81.2), (7.4, 11.6), deck, ground(90) + 0.1, low)
    flight(m, (95.4, -42.2), (94.2, -49.4), (12.8, -2.0), deck, -8.4, low)
    flight(m, (92.4, -55.2), (86.8, -62.6), (11.6, -8.4), deck, -8.2, low)
    # Trees in front of the shops.
    rng = np.random.default_rng(1892)
    m.at(bundle.SITE)
    for z in np.linspace(-62, 20, 7 if low else 11):
        m.tree(114.6 + rng.uniform(-0.6, 0.6), z, ground(114), rng.uniform(5.5, 7.5), rng)


def strip(m: Mesh, name, a, b, wide, lift):
    """A strip of road that follows the hill."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    t = (b - a) / np.linalg.norm(b - a)
    side = np.array([-t[1], t[0]]) * wide / 2
    cuts = [0.0, 1.0]
    for x in (-140, -60, 60, 112, 130):
        if abs(b[0] - a[0]) > 1e-6:
            f = (x - a[0]) / (b[0] - a[0])
            if 0.01 < f < 0.99:
                cuts.append(f)
    row = lambda s: [(p[0], ground(p[0]) + lift, p[1]) for p in (a + (b - a) * f + side * s for f in sorted(cuts))]
    m.grid(name, [row(-1), row(1)])


def site(m: Mesh, low: bool):
    """The streets, the sandstone terrace next door, the park behind the north end, and flats in the west."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1880)
    xs = [-760, -430, -140, -60, 60, 112, 130, 300, 760]
    land = lambda name, x, z0, z1, lift: m.grid(name, [[(v, ground(v) + lift, z) for v in x] for z in (z0, z1)])
    land("Grass_Park", xs, -720, 720, -0.12)
    land("Pavement", [-140, -60, 60, 112, 130, 330], -260, 330, -0.04)
    land("Lawn", [-430, -140], -170, 170, -0.05)
    land("Lawn", [-430, -330, -190], 170, 260, -0.03)
    m.slab("Water", [(-330, -84), (-346, -140), (-390, -170), (-424, -110), (-408, -60), (-360, -56)], ground(-300) + 0.02)
    roads = [((128, 330), (118, 104), 15), ((118, 104), (50, 121), 14), ((50, 121), (-88, 197), 14), ((-88, 197), (-210, 275), 14), ((-210, 275), (-420, 470), 14)]
    roads += [((118, 104), (110, 54), 11), ((110, 54), (120, -2), 11), ((120, -2), (126, -70), 11), ((126, -70), (150, -260), 11), ((118, 104), (300, 130), 13)]
    roads += [((117, -80), (24, -79), 7), ((24, -79), (-150, -71), 7), ((116, -116), (-8, -122), 8), ((-150, -71), (-190, -60), 6), ((-126, -168), (20, -186), 7)]
    for a, b, w in roads:
        strip(m, "Street", a, b, w, 0.02)
    for a, b, w in roads[:10] if low else roads:
        a, b = np.array(a, float), np.array(b, float)
        n = int(np.linalg.norm(b - a) / 9)
        for k in range(0, n, 2):
            if w > 10:
                strip(m, "Road_Line", a + (b - a) * k / n, a + (b - a) * (k + 0.5) / n, 0.18, 0.05)
    # Yellow hatching at the crossing.
    if not low:
        for k in range(-3, 4):
            for s in (-1, 1):
                strip(m, "Tread_Yellow", (118 + k * 2.2 - 6, 104 - 6 * s), (118 + k * 2.2 + 6, 104 + 6 * s), 0.16, 0.055)

    def terrace(a, b, deep, high, name, roof="House_Slate", pitch=0.34):
        """A row of houses between two points, with a ridge along it."""
        a, b = np.array(a, float), np.array(b, float)
        t = (b - a) / np.linalg.norm(b - a)
        n = np.array([-t[1], t[0]]) * deep / 2
        top = ground((a[0] + b[0]) / 2) + high
        plan = [a - n, b - n, b + n, a + n]
        m.block(name, plan, min(ground(a[0]), ground(b[0])) - 0.5, top, 0.97, drop="yY", skip={})
        r = top + deep * pitch
        p = lambda v, y: (v[0], y, v[1])
        m.quad(roof, p(a - n, top), p(b - n, top), p(b, r), p(a, r), shade=0.9)
        m.quad(roof, p(a + n, top), p(b + n, top), p(b, r), p(a, r))
        for v in (a, b):
            m.polygon(name, [p(v - n, top), p(v + n, top), p(v, r)], shade=0.85)
        if not low:
            for f in np.linspace(0.08, 0.92, max(2, int(np.linalg.norm(b - a) / 16))):
                c = a + (b - a) * f
                m.box("House_Brick", (c[0] - 0.7, r - 0.8, c[1] - 1.2), (c[0] + 0.7, r + 1.6, c[1] + 1.2), skip="y")

    # The terrace of 1830 behind the East Stand: four long fronts round a court, on lawns.
    corner, along, across = np.array([-8.0, -92.0]), np.array([-107.0, 12.0]), np.array([-7.5, -60.0])
    unit, down = along / np.linalg.norm(along), across / np.linalg.norm(across)
    p = lambda u, v: corner + unit * u + down * v
    terrace(p(0, 5.5), p(108, 5.5), 11, 12.5, "Terrace_Stone")
    terrace(p(0, 55), p(108, 55), 11, 12.5, "Terrace_Stone")
    terrace(p(5.5, 11), p(5.5, 49.5), 11, 13.0, "Terrace_Stone")
    terrace(p(102.5, 11), p(102.5, 49.5), 11, 13.0, "Terrace_Stone")
    for k in range(7):
        a, b = p(6 + k * 14.6, -1.5), p(17 + k * 14.6, -1.5)
        m.quad("Lawn", *((q[0], ground(q[0]) + 0.04, q[1]) for q in (a, b, b - down * 9, a - down * 9)))
    # Houses in the south-east, and brick blocks behind them.
    terrace((27, -84), (27, -100), 12, 10, "House_Cream")
    for k in range(5):
        terrace((40 + k * 14.5, -94), (54 + k * 14.5, -94), 11, 8.6, "House_Brick" if k > 1 else "House_Cream")
        if not low:
            m.box("House_Cream", (42 + k * 14.5, ground(47 + k * 14.5) - 0.5, -88.5), (48 + k * 14.5, ground(47 + k * 14.5) + 5.4, -84.5), skip="y")
    terrace((6, -139), (70, -139), 16, 12.5, "House_Brick", pitch=0.22)
    terrace((74, -141), (108, -139), 18, 12.0, "House_Brick", pitch=0.2)
    for x, z, w, d, high, a, name in (
        (30, -182, 70, 16, 11, 0.05, "House_Brick"), (-60, -200, 90, 16, 12, 0.06, "House_Brick"), (190, -120, 60, 70, 16, 0.1, "House_Cream"), (196, -30, 70, 60, 14, 0.0, "House_Brick"),
        (240, 40, 60, 40, 22, 0.1, "Tower_Blue"), (44, 149, 26, 34, 24, 0.5, "Flats_Grey"), (4, 176, 24, 50, 21, 0.5, "Flats_Grey"), (-40, 246, 40, 24, 15, 0.5, "House_Brick"),
        (-78, 224, 44, 26, 13, 0.5, "House_Cream"), (104, 148, 34, 40, 47, 0.12, "Tower_Dark"), (142, 150, 28, 34, 36, 0.12, "Tower_Blue"), (66, 214, 60, 30, 26, 0.4, "Tower_Dark"),
        (-150, 306, 70, 14, 9, 0.6, "House_Brick"), (-120, 330, 70, 14, 9, 0.6, "House_Brick"), (-190, 340, 60, 14, 9, 0.6, "House_Brick"), (-300, 420, 90, 16, 13, 0.3, "House_Brick"),
        (180, 230, 70, 50, 20, 0.1, "Flats_Grey"), (-70, -290, 120, 40, 16, 0.1, "House_Brick"), (-210, -330, 110, 50, 20, 0.1, "House_Cream"), (60, -290, 90, 40, 18, 0.1, "House_Brick"),
    ):
        flats(m, name, "Flat_Roof", x, z, w, d, ground(x) - 0.4, high, a)
    # An orange stripe up the end of the nearest flats, and a deck of cars in the north-west.
    flats(m, "Flats_Orange", "Flat_Roof", 53.6, 134.6, 9, 7, ground(54) - 0.4, 24.4, 0.5)
    flats(m, "Concrete_Light", "Flat_Roof", -124, 158, 46, 30, ground(-124) - 0.4, 3.6, 0.3)
    m.slab("Pavement", [(74, 80), (108, 62), (112, 92), (84, 104)], ground(98) + 0.6)
    # Planted banks across the street in the south.
    for x, z, r in ((127, 60, 8), (136, 40, 7), (140, 24, 7), (138, -8, 9), (136, -30, 9)):
        plan = [(x + math.cos(t) * r, z + math.sin(t) * r) for t in np.arange(6) * math.pi / 3]
        m.block("Concrete_Light", plan, ground(x) - 0.4, ground(x) + 1.6, 0.9, drop="y", top="Lawn")
        for _ in range(2 if low else 5):
            m.tree(x + rng.uniform(-0.6, 0.6) * r, z + rng.uniform(-0.6, 0.6) * r, ground(x) + 1.5, rng.uniform(4, 6), rng)
    # The park in the north, thick with trees, and rows of them along the streets.
    for _ in range(50 if low else 150):
        x, z = rng.uniform(-300, -146), rng.uniform(-165, 165)
        if (abs(z - 90) < 30 and x < -190) or (x > -154 and z < -56):
            continue
        m.tree(x, z, ground(x), rng.uniform(11, 18), rng)
    for u, v in ((30, 24), (44, 34), (58, 26), (74, 33), (86, 25)):
        x, z = p(u, v)
        m.tree(x, z, ground(x), rng.uniform(7, 10), rng)
    for a, b, count in (((60, 113), (-84, 188), 14), ((-122, -74), (-146, 60), 14), ((-146, 60), (-120, 120), 8), ((90, 92), (74, 104), 5), ((100, 60), (92, 88), 4), ((-20, -168), (-120, -160), 8)):
        for f in np.linspace(0, 1, max(2, count // 2) if low else count):
            x, z = np.add(a, np.subtract(b, a) * f) + rng.uniform(-2, 2, 2)
            m.tree(x, z, ground(x), rng.uniform(7, 12), rng)
    for _ in range(20 if low else 70):
        t, r = rng.uniform(0, 2 * math.pi), rng.uniform(330, 480)
        x, z = math.cos(t) * r, math.sin(t) * r
        m.tree(x, z, ground(x), rng.uniform(8, 14), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-50.0, -38.4), (50.0, -38.4)])
    pitch_boards(m, "Right", [(59.0, -32.0), (59.0, 32.0)])
    pitch_boards(m, "Left", [(-59.0, 32.0), (-59.0, -32.0)])
    pitch_boards(m, "Near", [(50.0, 39.6), (17.5, 39.6)])
    pitch_boards(m, "Near_Left", [(-17.5, 39.6), (-50.0, 39.6)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    big_roof(m, low)
    backs(m, low)
    east_roof(m, low)
    south_roof(m, low)
    corners(m, low)
    screens(m)
    podium(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "St James' Park",
    "aliases": ["St. James' Park", "St James’ Park", "Saint James' Park"],
    # Exeter and Brackley have a ground of the same name.
    "towns": ["Newcastle upon Tyne", "Newcastle"],
    "clearance": {"clearance_x": 21.0, "clearance_z": 13.5},
    "capacity": 52305,
    "nameless": True,
    "cameras": {
        "stadium_pan": {"orbit_radius": 39.0, "height_y": 16.0, "target_y": 18.0, "start_angle_deg": 312.0, "sweep_deg": 30.0},
        "crowd_home": {"pos": [54.0, 4.0, 6.0], "aim": [84.0, 9.0, 0.0]},
        "crowd_away": {"pos": [-84.0, 24.0, -12.0], "aim": [-118.0, 32.0, -28.0]},
    },
    # The screens hang from the big roof, so they step aside with it.
    "under_roof": {"Near": ["Hook_Scoreboard_SE"], "Left": ["Hook_Scoreboard_NW"]},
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
        {"material": "Floodlight_Emissive", "day": 0.12, "night": 1.35},
        {"material": "Glass_Exec_Box", "day": 0.2, "night": 1.0},
        # The sheets let the sky through by day, and show the lamps' light from below at night.
        {"material": "Roof_Under", "day": 0.75, "night": 0.2},
        {"material": "Ring_Windows", "day": 0.0, "night": 0.7},
        {"material": "Strip_Windows", "day": 0.0, "night": 0.6},
        {"material": "Glass_Blue", "day": 0.0, "night": 0.5},
        {"material": "Shop_Front", "day": 0.05, "night": 0.9},
    ],
    "no_shadow_cast": ["Roof_Under", "Roof_Clear", "Gable_Glass", "Tube_Fine", "Floodlight_Emissive", "Lamp_Case", "Rail", "Glass_Exec_Box", "Ring_Windows", "Strip_Windows", "Glass_Blue", bundle.SITE],
    # The lowest street is 8.6 m below the pitch, so the ground stands on a base in the Club Estate.
    "estate": {"street": STREET, "well": [76.0, 55.0], "hide": [bundle.SITE]},
    "floodlights": [[-44.0, 40.0, 40.0], [44.0, 40.0, 40.0], [-58.0, 40.0, -20.0], [58.0, 25.0, -24.0]],
}


def patchwork() -> Image.Image:
    """Level panels in a few greys, with a thin joint round each."""
    rng = np.random.default_rng(1995)
    v = np.zeros((192, 256))
    for r in range(12):
        x = 0
        while x < 256:
            wide = int(rng.choice([16, 24, 32, 48]))
            v[r * 16 : r * 16 + 16, x : x + wide] = rng.choice([0.86, 0.83, 0.91, 0.78, 0.68], p=[0.4, 0.28, 0.18, 0.11, 0.03])
            v[r * 16 : r * 16 + 16, x] *= 0.88
            x += wide
        v[r * 16] *= 0.84
    return textures.grey(v)


def slats() -> Image.Image:
    """Sheets that let light through, over thin bars set close together."""
    v = np.full((128, 128), 0.9) * (0.94 + textures.noise((128, 128), 3, 8) * 0.1)
    for y in range(0, 128, 11):
        v[y : y + 3] = 0.42
    v[:, :3] = 0.3
    v[:, 62:65] *= 0.62
    return textures.grey(v)


def strips() -> Image.Image:
    """Roof sheets in strips, some of them clear."""
    v = np.full((128, 128), 0.9) * (0.9 + textures.noise((128, 128), 5, 9) * 0.16)
    v[:, 84:118] *= 0.6
    for y in range(0, 128, 16):
        v[y : y + 2] *= 0.7
    v[:, ::32] *= 0.75
    return textures.grey(v)


def mullions() -> Image.Image:
    """Clear glass between slim bars."""
    im = Image.new("RGB", (256, 256), (176, 198, 198))
    d = ImageDraw.Draw(im)
    for k in range(3):
        d.line((k * 85, 0, k * 85, 256), fill=(236, 240, 240), width=5)
    for k in range(6):
        d.line((0, k * 43, 256, k * 43), fill=(150, 160, 162), width=5)
    return im


def ring_windows(lit=False) -> Image.Image:
    """One storey of the round corners: a row of dark windows between two bands of pale panels."""
    im = Image.new("RGB", (256, 128), (0, 0, 0) if lit else (190, 193, 196))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(23)
    if not lit:
        for y in (4, 88, 108):
            d.line((0, y, 256, y), fill=(150, 153, 157), width=2)
        d.rectangle((0, 34, 256, 78), fill=(150, 153, 157))
    for c in range(8):
        x = c * 32
        k = rng.uniform(0.15, 1.0)
        warm = tuple(int(v * k) for v in (236, 206, 150))
        d.rectangle((x + 3, 38, x + 28, 74), fill=warm if lit else (38, 42, 50))
        if not lit:
            d.line((x + 15, 38, x + 15, 74), fill=(110, 114, 120), width=2)
    return im


def strip_windows(lit=False) -> Image.Image:
    im = Image.new("RGB", (256, 48), (0, 0, 0) if lit else (150, 154, 157))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(31)
    for c in range(8):
        k = rng.uniform(0.1, 0.9)
        warm = tuple(int(v * k) for v in (228, 204, 156))
        d.rectangle((c * 32 + 2, 8, c * 32 + 29, 40), fill=warm if lit else (52, 58, 66))
    return im


def shops(lit=False) -> Image.Image:
    """Black shop fronts with tall panes and blank boards over them."""
    im = Image.new("RGB", (512, 192), (0, 0, 0) if lit else (24, 25, 28))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(5)
    for c in range(8):
        x = c * 64
        if c in (3, 6):
            continue
        k = rng.uniform(0.45, 1.0)
        for y in range(70, 180):
            warm = (228, 210, 178) if lit else (92, 90, 86)
            f = k * (1 - 0.45 * (y - 70) / 110)
            d.line((x + 6, y, x + 57, y), fill=tuple(int(v * f) for v in warm))
        for _ in range(3):
            q = x + rng.integers(10, 48)
            d.rectangle((q, 118, q + rng.integers(4, 9), 178), fill=(40, 36, 32) if lit else (44, 44, 46))
        d.line((x + 31, 70, x + 31, 180), fill=(8, 8, 10), width=3)
    return im


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "patchwork": patchwork(),
        "slats": slats(),
        "strips": strips(),
        "mullions": mullions(),
        "ring_windows": ring_windows(),
        "ring_windows_lit": ring_windows(True),
        "strip_windows": strip_windows(),
        "strip_windows_lit": strip_windows(True),
        "shops": shops(),
        "shops_lit": shops(True),
        "terrace_front": textures.windows(5, 4, wall=(198, 182, 148), pane=(66, 70, 74), frame=(236, 230, 214)),
        "brick_front": textures.windows(5, 3, wall=(146, 92, 72), pane=(58, 64, 72), frame=(232, 226, 214)),
        "pale_front": textures.windows(5, 3, wall=(214, 204, 176), pane=(62, 68, 76), frame=(240, 238, 232)),
        "flat_front": textures.windows(6, 5, wall=(206, 208, 208), pane=(58, 64, 72), frame=(190, 194, 196)),
        "tower_front": textures.windows(8, 6, wall=(150, 160, 168), pane=(44, 54, 64), frame=(120, 130, 138)),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="st-james-park", half=(52.5, 34.0), meta=META, played=[(110.0, 67.0), (105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
