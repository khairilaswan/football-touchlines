#!/usr/bin/env python3
"""Builds the Elland Road bundle: `python3 tools/stadiums/elland-road/build.py`.

The Leeds ground with its four stands as they stand today: the huge East Stand under one pale roof and a white
truss, and three low old ones round the other sides. Its lines were measured in photos from the air, from the
stands and from the streets, which were only looked at. The cameras sit in the west, so the far side of the TV
picture is the East Stand, the left end is north and the right end, by the street, is south.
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
from groundkit.stands import WAY_OUT, Block, Crowd, Ring, Straight, Way, back, band, flank, pitch_boards, players_way_out, rake, screen, tier, underlay, way_in, way_out  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Blue": {**SEATED, "colour": "#3467b4"},
    "Seats_Sky": {**SEATED, "colour": "#3d86bd"},
    "Seats_Faded": {**SEATED, "map": "seats_faded", "seats": 32, "colour": "#5f8fd0"},
    "Seats_Navy": {**SEATED, "colour": "#233c9a"},
    "Seats_Yellow": {**SEATED, "colour": "#e6c51e"},
    "Aisle_Yellow": {"map": "aisle_plain", "rough": 0.85, "colour": "#e8bd25", "tile": 1.0},
    "Deck_Blue": {"rough": 0.8, "colour": "#2266ab"},
    "Wall_Black": {"rough": 0.7, "colour": "#1d1f22"},
    "Wall_Blue": {"rough": 0.6, "colour": "#1f5fa6"},
    "Parapet": {"map": "concrete", "rough": 0.8, "colour": "#cdd3cf", "tile": 6.0},
    "Band_White": {"rough": 0.5, "colour": "#e9ebec"},
    "Rail": {"rough": 0.45, "metal": 0.2, "colour": "#2f78bd"},
    "Fascia_White": {"rough": 0.5, "colour": "#e6e8e8"},
    "Fascia_Blue": {"rough": 0.5, "colour": "#22389f"},
    "Fascia_Teal": {"rough": 0.45, "colour": "#157f8c"},
    "Gable_Teal": {"rough": 0.35, "metal": 0.1, "colour": "#12454f"},
    "Roof_Old": {"map": "ribbed", "rough": 0.9, "colour": "#66615c", "tile": 3.0},
    "Roof_New": {"map": "ribbed", "rough": 0.55, "colour": "#dfe2e2", "tile": 4.0},
    "Roof_Cream": {"map": "stained", "rough": 0.7, "colour": "#dcd7c6", "tile": 14.0},
    "Roof_Clear": {"map": "ribbed", "rough": 0.3, "colour": "#a7aca6", "tile": 3.0},
    "Roof_Dark": {"map": "ribbed", "rough": 0.85, "colour": "#4a4d50", "tile": 4.0},
    "Roof_Under": {"map": "ribbed", "rough": 0.8, "colour": "#8a9092", "tile": 5.0},
    "Cladding_Dark": {"map": "ribbed", "rough": 0.7, "colour": "#5c666e", "tile": 4.0},
    "Cladding_Grey": {"map": "ribbed", "rough": 0.55, "metal": 0.1, "colour": "#9aa3a8", "tile": 4.0},
    "Cladding_White": {"map": "ribbed", "rough": 0.5, "colour": "#e3e5e4", "tile": 4.0},
    "Cladding_Beige": {"map": "panels", "rough": 0.6, "colour": "#cfc6b0", "tile": (12.0, 6.0)},
    "Panel_White": {"map": "panels", "rough": 0.5, "colour": "#e6e6e1", "tile": (12.0, 6.0)},
    "Tube_White": {"rough": 0.4, "metal": 0.15, "colour": "#e6e9ea"},
    "Truss_Dark": {"rough": 0.6, "metal": 0.3, "colour": "#55534f"},
    "Lamp_Case": {"rough": 0.6, "metal": 0.3, "colour": "#3b3f44"},
    "Mast_Grey": {"rough": 0.45, "metal": 0.35, "colour": "#b9c0c5"},
    "Glass_Dark": {"map": "box_windows", "rough": 0.15, "metal": 0.15, "glow": "#ffffff", "glow_map": "box_windows_lit", "tile": (9.0, 1.8)},
    "Glass_Pale": {"map": "pale_panes", "rough": 0.2, "metal": 0.1, "colour": "#a9bcc6", "glow": "#ffffff", "glow_map": "pale_panes_lit", "tile": (6.0, 6.0)},
    "Windows_High": {"map": "pale_panes", "rough": 0.2, "colour": "#e8dfcc", "glow": "#fff4de", "tile": (3.0, 1.5)},
    "Strip_Windows": {"map": "strip_windows", "rough": 0.3, "metal": 0.1, "glow": "#ffffff", "glow_map": "strip_windows_lit", "tile": (4.6, 2.2)},
    "Street_Front": {"map": "street_front", "rough": 0.4, "glow": "#ffffff", "glow_map": "street_front_lit", "tile": (16.0, 3.4)},
    "Brick_Orange": {"map": "bricks", "rough": 0.92, "colour": "#c9814a", "tile": 2.7},
    "Brick_Red": {"map": "bricks", "rough": 0.92, "colour": "#a8604a", "tile": 2.7},
    "Column_Pale": {"map": "concrete", "rough": 0.85, "colour": "#c9c0ab", "tile": 5.0},
    "Column_Grey": {"map": "concrete", "rough": 0.9, "colour": "#85888a", "tile": 5.0},
    "Roof_Slate": {"map": "ribbed", "rough": 0.7, "colour": "#7f8a88", "tile": 3.0},
    "Street": {"map": "tarmac", "rough": 0.95, "colour": "#5d5f63", "tile": 14.0},
    "Yard": {"map": "tarmac", "rough": 0.95, "colour": "#75777a", "tile": 18.0},
    "Yard_Dark": {"map": "tarmac", "rough": 0.95, "colour": "#54565a", "tile": 18.0},
    "Park_Red": {"map": "paving", "rough": 0.9, "colour": "#b98470", "tile": 9.0},
    "Pavement": {"map": "paving", "rough": 0.9, "colour": "#9a958d", "tile": 7.0},
    "Road_Line": {"rough": 0.9, "colour": "#dddcd6"},
    "Road_Yellow": {"rough": 0.9, "colour": "#cfae4c"},
    "Flat_Roof": {"map": "stained", "rough": 0.85, "colour": "#cbc8bd", "tile": 16.0},
    "Shed_Front": {"map": "shed_front", "rough": 0.7, "tile": (18.0, 7.0)},
    "House_Brick": {"map": "brick_front", "rough": 0.9, "tile": (11.0, 9.0)},
    "House_Slate": {"map": "slates", "rough": 0.85, "colour": "#77747a", "tile": 5.0},
}

STREET = -1.3  # the yards and the streets lie a little lower than the pitch
FOOT = -1.9

# --------------------------------------------------------------------------
# The front of the rows runs round all four sides, with a tight bend in each corner.
NEAR, FAR, NORTH, SOUTH, BEND = 40.2, -40.6, -60.5, 58.0, 6.0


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
# Seams between stands run straight back, though they start on a bend: how far along the front that is, by depth.
east_seam = lambda x: lambda d: SE0 + BEND * math.asin((x - (SOUTH - BEND)) / (BEND + d))
north_seam = lambda z: lambda d: NE0 + BEND * math.asin((FAR + BEND - z) / (BEND + d))
# The top rows of the main stand run on past the bend, over the corner.
WEST = Straight((0, NEAR), (-1, 0), (0, 1))

# --------------------------------------------------------------------------
# Rows, from the front wall back. The West Stand, the North, the East and the South each have two banks.
W1 = rake(12, 0.76, 0.6, 0.23, 0.28, d0=0.8)
W2 = rake(13, 0.76, 4.7, 0.42, 0.46, d0=11.4)
N1 = rake(13, 0.7, 0.35, 0.16, 0.2, d0=2.4)
N2 = rake(22, 0.7, 4.2, 0.3, 0.35, d0=12.6)
E1 = rake(21, 0.69, 0.6, 0.15, 0.18, d0=1.6)
E2 = rake(22, 0.7, 4.5, 0.33, 0.37, d0=16.8)
E3 = rake(25, 0.76, 19.0, 0.41, 0.46, d0=30.6)
NE1_ROWS = E1[:17]
NE2_ROWS = rake(26, 0.7, 4.9, 0.3, 0.33, d0=14.5)
SE1_ROWS = E1[:15]
SE2_ROWS = rake(11, 0.7, 4.6, 0.32, 0.35, d0=13.0)
S1 = rake(12, 0.76, 0.6, 0.2, 0.25, d0=1.0)
S2 = rake(7, 0.76, 4.9, 0.34, 0.38, d0=10.9)

HALF = 0.55  # half an aisle
STAIR = 0.95  # the steps on both sides of a way in

EAST_X = [-34.8, -20.8, -7.0, 6.9, 20.8, 34.6, 48.4]
EAST_END0 = -43.6  # where the East Stand's rows meet those of the north-east corner
NORTH_Z = [21.6, 6.8, -8.3, -23.3, -37.0]
WEST_X = [49.0, 38.7, 24.0, 11.5, -14.5, -30.6, -44.5]
WEST_TOP_X = [56.5, 46.5, 36.5, 26.3, 13.6, 4.5, -6.0, -15.7, -30.4, -44.0]
WEST_TOP_END = 71.0
SOUTH_Z = [-24.5, -12.0, 0.5, 13.0]
SOUTH_END = 28.2  # the top rows of the south stop short of the open corner
GATE0, GATE1 = near(-54.2), turn_at(NW0, NW1, 26)  # the way for vehicles in the north-west
NORTH_SEAM, EAST_SEAM = north_seam(-36.6), east_seam(54.6)
SHOULDER = turn_at(NW0, NW1, 65)  # a raking wall parts the main stand's top rows from the north's


def p3(front, s, d, y):
    x, z = front.at(s(d) if callable(s) else s, d)
    return (float(x), float(y), float(z))


def bays(front, edges, sections, away=lambda x, z: 0, d=8):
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


def fronted(m: Mesh, front, a, b, d, y0, y1, ways, material="Parapet", cap="Parapet"):
    """The low wall in front of a bank of rows, open where a way in comes out, with a cap."""
    s = a
    for w in [*sorted(ways, key=lambda w: w.s), None]:
        w0, w1 = w.sides(front, d) if w else (b, b)
        if w0 - s > 0.2:
            band(m, front, s, w0, d, y0, d, y1, material, shade=0.95)
            band(m, front, s, w0, d, y1, d + 0.22, y1, cap)
        s = w1


def mouth(m: Mesh, front, rows, s, first, last, half, low, frame="Parapet", high=2.1, parapet=0.5, shade=1.0, stairs=True):
    """A way in with yellow steps up both sides of it, as in the big stands here. Gives the gap to cut from the rows."""
    w = Way(s, half, first, last)
    way_in(m, front, rows, w, frame=frame, high=high, parapet=parapet, shade=shade)
    if not stairs:
        return w
    for r in rows[first : last + 1][:: 2 if low else 1]:
        k = 2 if low else 1
        for side in (-1, 1):
            q = [(w.sides(front, d)[(side + 1) // 2] + side * v / front.stretch(s, d), d, y) for d, y in ((r.d, r.y), (r.d + k * r.go, r.y + k * r.rise)) for v in (0.12, STAIR)]
            m.quads("Aisle_Yellow", [[p3(front, *q[0]), p3(front, *q[1]), p3(front, *q[3]), p3(front, *q[2])]], [[(0, 1), (1, 1), (1, 0), (0, 0)]], 0.95 * shade)
    return Way(s, half + STAIR, first, last)


def stairs(m: Mesh, front, rows, a, b, low):
    """Half an aisle where two stands meet, each with rows of its own."""
    for r in rows[:: 2 if low else 1]:
        k = 2 if low and r is not rows[-1] else 1
        q = (r.d, r.y), (r.d + k * r.go, r.y + k * r.rise)
        m.quads("Aisle_Yellow", [[p3(front, a, *q[0]), p3(front, b, *q[0]), p3(front, b, *q[1]), p3(front, a, *q[1])]], [[(0, 1), (0.5, 1), (0.5, 0), (0, 0)]], 0.9)


# --------------------------------------------------------------------------
def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    number = Numbers()
    apron(m, "Verge", [[FRONT.at(s, -3.4) for s in K], [FRONT.at(s, 0.1) for s in K]], -0.06)
    west(m, crowd, low, number)
    north_side(m, crowd, low, number)
    east(m, crowd, low, number)
    east_corners(m, crowd, low, number)
    south_side(m, crowd, low, number)
    vehicle_way(m, low)


def front_wall(m: Mesh, a, b, d1, y1, material="Wall_Black", top=0.85):
    band(m, FRONT, a, b, 0, -0.1, 0, top, material)
    band(m, FRONT, a, b, 0, top, 0.16, top, material, shade=1.3)
    band(m, FRONT, a, b, 0.16, top, 0.16, 0.2, material, shade=0.8)
    band(m, FRONT, a, b, 0.16, 0.2, d1, y1, "Deck_Blue", shade=0.95)


def visitors(x, _z):
    """Visiting fans sit in both banks of the West Stand, at the end by the South Stand, and further along it when they get more tickets."""
    if x > 24:
        return 0x10
    return 0x20 if x > -6 else 0


def west(m: Mesh, crowd: Crowd, low: bool, number):
    """The main stand: two banks of blue rows, with the players' way out through the first one."""
    a, b = near(57.3), GATE0
    out = way_out(FRONT, W1)
    edges = [a, *(near(x) for x in WEST_X), b - 0.3]
    tier(m, FRONT, W1, bays(FRONT, edges, number.take(len(edges) - 1), visitors), crowd, seat="Seats_Blue", aisle="Aisle_Yellow", ways=out, ao=lambda k: 0.97 - 0.1 * k, low=low, pitch=0.47)
    for u, v in ((a, -WAY_OUT), (WAY_OUT, b)):
        front_wall(m, u, v, W1[0].d, W1[0].y)
        if low:
            underlay(m, FRONT, u, v, W1[: out[0].last + 1])
    if low:
        underlay(m, FRONT, a, b, W1[out[0].last + 1 :])
    players_way_out(m, FRONT, W1, 8.5, "Parapet", low=low)
    # The white band between the banks, and the rows above it, which run on over the corner and round the north-west.
    d, y = back(W1)
    band(m, WEST, -WEST_TOP_END, 54.5, d, y, 11.3, y, "Concrete_Light", shade=0.6)
    pieces = [(WEST, [-WEST_TOP_END + 0.4, *(-x for x in WEST_TOP_X), 54.5], [-51.5, -31.4, -9.0, 10.8, 37.2], -WEST_TOP_END, 54.5)]
    pieces.append((FRONT, [NW0 + HALF, turn_at(NW0, NW1, 32), lambda d: SHOULDER - 0.12 / FRONT.stretch(SHOULDER, d)], [turn_at(NW0, NW1, 14)], NW0, SHOULDER))
    for front, edges, mouths, u, v in pieces:
        ways = [mouth(m, front, W2, s, 0, 4, 1.15, low, shade=0.9, stairs=False) for s in mouths]
        fronted(m, front, u, v, 11.3, 3.75, 4.95, [], "Band_White", "Band_White")
        band(m, front, u, v, 11.3, 3.75, 10.0, 3.9, "Concrete_Dark", shade=0.5)
        tier(m, front, W2, bays(front, edges, number.take(len(edges) - 1), visitors), crowd, seat="Seats_Blue", aisle="Aisle_Yellow", ways=ways, ao=lambda k: 0.85 - 0.3 * k, low=low, pitch=0.47, row0=12)
        if low:
            underlay(m, front, u, v, W2)
        d, y = back(W2)
        band(m, front, u, v, d, y, d, y + 1.1, "Parapet", shade=0.5)
        band(m, front, u, v, d + 0.2, y, d + 0.2, 15.6, "Concrete_Dark", shade=0.42)
    stairs(m, FRONT, W2, NW0, NW0 + HALF, low)
    # Steel posts hold the front of the roof, and go when it is cut away.
    m.at("Cutaway_Near_Roof")
    for x in np.arange(-47.0, 60, 14.8):
        m.beam("Steel_Dark", (x, 3.9, 52.0), (x, 13.4, 52.0), 0.2, 6)
    m.at("Bowl_Structure")
    # The raking wall at the south end.
    for e in (0.0, 0.35):
        flank(m, WEST, W2, -WEST_TOP_END - e, "Parapet", y0=3.2, parapet=0.9, every=3, shade=0.85)
    ends = [p3(WEST, -WEST_TOP_END - 0.17, r.d + v * r.go, r.y + 0.95 + v * r.rise) for r, v in ((W2[0], 0), (W2[-1], 1))]
    m.beam("Parapet", *ends, 0.2, 4)


def north_side(m: Mesh, crowd: Crowd, low: bool, number):
    """The north end: a shallow bank behind a blue walkway, a cross gangway, and a deep one up to the back wall."""
    a, b = GATE1, NORTH_SEAM(0)
    front_wall(m, a, b, N1[0].d, N1[0].y)
    edges = [a + 0.3, *(north(z) for z in NORTH_Z[:-1]), north_seam(-36.1)]
    tier(m, FRONT, N1, bays(FRONT, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Faded", aisle="Aisle_Yellow", ao=lambda k: 1.0 - 0.08 * k, low=low, pitch=0.47, slide=lambda j, i: (j * 13 + i * 11) % 32)
    d, y = back(N1)
    b = NORTH_SEAM(N2[0].d)
    band(m, FRONT, a, b, d, y, N2[0].d - 0.1, y, "Deck_Blue", shade=0.75)
    a = SHOULDER
    ways = [mouth(m, FRONT, N2, north(z), 0, 4, 1.25, low, high=2.3, shade=0.9, stairs=False) for z in NORTH_Z]
    fronted(m, FRONT, a, b, N2[0].d - 0.1, y, N2[0].y + 0.5, ways, "Fascia_Blue", "Rail")
    for w in ways:
        band(m, FRONT, *w.sides(FRONT, N2[0].d), N2[0].d - 0.05, y, N2[0].d - 0.05, N2[0].y, "Void")
    edges = [lambda d: a + 0.2 / FRONT.stretch(a, d), *(north(z) for z in (36.5, 29.0, 14.2, -0.8, -15.8, -30.2)), north_seam(-36.6)]
    tier(m, FRONT, N2, bays(FRONT, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Blue", aisle="Aisle_Yellow", ways=ways, ao=lambda k: 0.9 - 0.35 * k, low=low, pitch=0.47, row0=13)
    if low:
        underlay(m, FRONT, GATE1, b, N1)
        underlay(m, FRONT, a, b, N2)
    d, y = back(N2)
    band(m, FRONT, a, b, d + 0.1, y, d + 0.1, 14.0, "Cladding_Dark", shade=0.7)
    stairs(m, FRONT, N1, north_seam(-36.1), NORTH_SEAM, low)
    stairs(m, FRONT, N2, north_seam(-36.6), north_seam(-37.05), low)
    m.at("Cutaway_Left_Roof")
    for z in TRUSS_Z[1:-1]:
        m.beam("Steel_Grey", (-75.2, 4.6, z), (-75.2, 14.0, z), 0.19, 6)
    m.at("Bowl_Structure")
    # The raking wall at the west end of the top rows, and a dark one behind it where they reach back further than the main stand's.
    e = back(W2)[0]
    m.quad("Concrete_Dark", p3(FRONT, a, e, y - 6), p3(FRONT, a, d + 0.1, y - 6), p3(FRONT, a, d + 0.1, 14.6), p3(FRONT, a, e, 14.6), shade=0.45)
    for e in (-0.2, 0.2):
        flank(m, FRONT, N2, SHOULDER + e / 3, "Concrete_Light", y0=3.0, parapet=1.2, every=3, shade=0.8)
    ends = [p3(FRONT, SHOULDER, r.d + v * r.go, r.y + 1.22 + v * r.rise) for r, v in ((N2[0], 0), (N2[-1], 1))]
    m.beam("Concrete_Light", *ends, 0.24, 4)


def east(m: Mesh, crowd: Crowd, low: bool, number):
    """The East Stand: a deep first tier of two banks, glass rooms on a balcony, and a steep tier above them."""
    a, b = far(EAST_END0), EAST_SEAM(0)
    front_wall(m, a, b, E1[0].d, E1[0].y)
    edges = [a + HALF, *(far(x) for x in EAST_X), east_seam(54.1)]
    tier(m, FRONT, E1, bays(FRONT, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Sky", aisle="Aisle_Yellow", ao=lambda k: 1.0 - 0.04 * k, low=low, pitch=0.47)
    # Each aisle climbs to a way in, and goes on from its roof.
    ways = [mouth(m, FRONT, E2, far(x), 0, 6, 1.35, low, high=2.4) for x in EAST_X]
    d, y = back(E1)
    b = EAST_SEAM(d)
    band(m, FRONT, a, b, d, y, E2[0].d, y, "Concrete_Light", shade=0.7)
    fronted(m, FRONT, a, b, E2[0].d - 0.05, y, E2[0].y + 0.25, ways, "Wall_Blue", "Wall_Blue")
    for w in ways:
        band(m, FRONT, *w.sides(FRONT, E2[0].d), E2[0].d - 0.03, y, E2[0].d - 0.03, E2[0].y, "Concrete_Light", shade=0.6)
    # Behind the yellow corner the rows run a little further.
    edges = [*edges[:-1], lambda d: east_seam(54.4 if d < back(SE2_ROWS)[0] else 56.3)(d)]
    tier(m, FRONT, E2, bays(FRONT, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Sky", aisle="Aisle_Yellow", ways=ways, ao=lambda k: 0.95 - 0.16 * k, low=low, pitch=0.47, row0=21)
    if low:
        underlay(m, FRONT, a, b, E1)
        underlay(m, FRONT, a, b, E2)
    for rows in (E1, E2):
        stairs(m, FRONT, rows, a - (0.2 if rows is E2 else 0), a + HALF, low)
    stairs(m, FRONT, E1, east_seam(54.1), EAST_SEAM, low)
    stairs(m, FRONT, [r for r in E2 if r.d < back(SE2_ROWS)[0]], east_seam(54.4), east_seam(55.1), low)
    # Everything above runs straight from end to end.
    c, e = -EAST_HALF, EAST_HALF
    z = lambda d: FAR - d
    q = lambda name, d0, y0, d1, y1, shade=1.0: m.quad(name, (c, y0, z(d0)), (e, y0, z(d0)), (e, y1, z(d1)), (c, y1, z(d1)), shade=shade)
    d, y = back(E2)
    q("Concrete_Dark", d, y, d, 13.0, 0.5)
    q("Glass_Dark", d + 0.3, 13.0, d + 0.3, 14.8)
    q("Concrete_Light", d, 13.0, d + 0.4, 13.0, 0.7)
    for x in np.arange(-52, 53, 7.0):
        m.box("Parapet", (x - 0.25, 12.3, z(d + 0.2)), (x + 0.25, 14.8, z(d - 0.35)), shade=0.7, skip="y")
    front = d - 4.6
    q("Wall_Black", front, 14.6, d + 0.4, 14.9, 0.9)  # the underside of the balcony
    q("Cladding_Dark", front, 14.6, front, 15.5)
    q("Band_White", front, 15.5, front + 0.15, 15.5)
    q("Concrete_Dark", front + 0.15, 15.3, front + 3.9, 15.9, 0.7)
    balcony = rake(2, 0.8, 15.4, 0.35, 0.35, d0=front + 0.3)
    line = Straight((0, FAR), (1, 0), (0, -1))
    edges = [c + 0.6, *np.arange(-45.5, 46, 13.0), e - 0.6]
    tier(m, line, balcony, bays(line, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Navy", aisle="Aisle_Yellow", index=1, ao=lambda k: 0.6, low=low, pitch=0.62)
    if not low:
        for h in (16.0, 16.4):
            m.beam("Tube_White", (c, h, z(front + 0.1)), (e, h, z(front + 0.1)), 0.04, 3)
        for x in np.arange(c + 3.5, e, 7.0):
            m.box("Band_White", (x - 0.9, 15.5, z(front + 0.5)), (x + 0.9, 16.3, z(front)), shade=0.9, skip="y")
    q("Glass_Exec_Box", front + 3.9, 15.9, front + 3.9, 18.1)
    q("Band_White", front + 3.3, 18.1, front + 3.3, 18.9)
    q("Band_White", front + 3.3, 18.1, front + 3.9, 18.1, 0.6)
    q("Band_White", front + 3.3, 18.9, E3[0].d, 18.9, 0.9)
    # The top tier, in the shade of the roof, with a row of windows at the back.
    mids = [-41.5, -27.7, -13.9, 0.0, 13.9, 27.7, 41.5]
    ways = [mouth(m, line, E3, x, 3, 8, 1.3, low, frame="Cladding_Dark", shade=0.7) for x in mids]
    edges = [c + 0.4, *mids, e - 0.4]
    tier(m, line, E3, bays(line, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Blue", aisle="Aisle_Yellow", ways=ways, index=1, ao=lambda k: 0.62 - 0.22 * k, low=low, pitch=0.47)
    if low:
        underlay(m, line, c, e, E3)
    d, y = back(E3)
    q("Concrete_Dark", d, y, d, 31.0, 0.35)
    q("Concrete_Dark", d, 32.4, d, 32.8, 0.35)
    for k in range(14):
        x = c + 4 + k * 8.0
        m.quad("Windows_High", (x - 3.0, 31.0, z(d)), (x + 3.0, 31.0, z(d)), (x + 3.0, 32.4, z(d)), (x - 3.0, 32.4, z(d)))
        m.quad("Concrete_Dark", (x + 3.0, 31.0, z(d)), (x + 5.0, 31.0, z(d)), (x + 5.0, 32.4, z(d)), (x + 3.0, 32.4, z(d)), shade=0.35)
    # Its two ends: pale walls up to the balcony, then dark sheets that hang from the roof.
    for s in (-1, 1):
        x = s * EAST_HALF
        side = lambda e, pts: [(x + s * e, y, z_) for z_, y in pts]
        m.polygon("Panel_White", side(0.1, [(-66.0, -1.9), (-94.0, -1.9), (-94.0, 15.0), (-66.0, 15.0)]), shade=0.8)
        m.polygon("Parapet", side(-0.1, [(-60.0, 5.5), (-74.0, 5.5), (-74.0, 18.9), (-70.0, 18.9)]), shade=0.75)
        m.polygon("Parapet", side(-0.1, [(-70.0, 14.6), (-92.0, 14.6), (-92.0, 31.5), (-70.9, 20.1)]), shade=0.6)


def led(m: Mesh, a, b, d, y0, y1):
    """A dark strip along the front of the corner's top rows. The real one carries moving adverts."""
    band(m, FRONT, a, b, d, y0, d, y1, "Wall_Black", shade=0.9)
    band(m, FRONT, a, b, d, y1, d + 0.3, y1, "Wall_Black", shade=1.4)
    band(m, FRONT, a, b, d, y0, d + 0.5, y0, "Wall_Black", shade=0.6)


def east_corners(m: Mesh, crowd: Crowd, low: bool, number):
    """Both corners beside the East Stand: rows that fan round, a strip of boards, and more rows under a low roof."""
    # North-east.
    a, b = NORTH_SEAM(0), far(EAST_END0)
    front_wall(m, a, b, E1[0].d, E1[0].y)
    edges = [north_seam(-37.1), turn_at(NE0, NE1, 30), turn_at(NE0, NE1, 72), b - HALF]
    tier(m, FRONT, NE1_ROWS, bays(FRONT, edges, number.take(3)), crowd, seat="Seats_Sky", aisle="Aisle_Yellow", ao=lambda k: 1.0 - 0.1 * k, low=low, pitch=0.47)
    low_way = mouth(m, FRONT, NE1_ROWS, far(-45.6), 13, 16, 1.5, low, stairs=False, high=1.6, parapet=0.3) if not low else None  # noqa: F841
    led(m, NORTH_SEAM(14.2), b, 14.2, 3.9, 5.0)
    ways = [mouth(m, FRONT, NE2_ROWS, s, 3, 7, 1.2, low, shade=0.9, stairs=False) for s in (turn_at(NE0, NE1, 62), far(-48.6))]
    edges = [north_seam(-37.5), turn_at(NE0, NE1, 24), turn_at(NE0, NE1, 62), far(-53.6), b + 0.2]
    blocks = bays(FRONT, edges, number.take(4))
    blocks[-1].seat = "Seats_Sky"
    # The stand gets deeper on its way round, so the first blocks have fewer rows.
    aisles = [turn_at(NE0, NE1, 24), turn_at(NE0, NE1, 62)]
    spans = ((blocks[:1], 20, north_seam(-37.3), aisles[0]), (blocks[1:2], 23, *aisles), (blocks[2:], 26, aisles[1], far(-54.2)))
    wall = None
    for k, (some, n, u, v) in enumerate(spans):
        rows = NE2_ROWS[:n]
        tier(m, FRONT, rows, some, crowd, seat="Seats_Navy", aisle="Aisle_Yellow", ways=ways, ao=lambda q, n=n: 0.85 - 0.3 * q * n / 26, low=low, pitch=0.47, row0=17)
        if k < 2:
            stairs(m, FRONT, rows, lambda d, v=v: v - HALF / FRONT.stretch(v - 1e-3, d), lambda d, v=v: v + HALF / FRONT.stretch(v, d), low)
        d, y = back(rows)
        u = u(d) if callable(u) else u
        band(m, FRONT, u, v, d + 0.1, y, d + 0.1, 14.5, "Concrete_Dark", shade=0.5)
        if wall:
            m.quad("Concrete_Dark", p3(FRONT, u, wall, y - 2.5), p3(FRONT, u, d + 0.1, y - 2.5), p3(FRONT, u, d + 0.1, 14.5), p3(FRONT, u, wall, 14.5), shade=0.5)
        wall = d + 0.1
    stairs(m, FRONT, NE1_ROWS, NORTH_SEAM, north_seam(-37.1), low)
    stairs(m, FRONT, NE1_ROWS, b - HALF, b, low)
    # South-east, with its yellow seats.
    c, e = EAST_SEAM(0), south(-33.8)
    front_wall(m, c, e, E1[0].d, E1[0].y)
    edges = [east_seam(55.1), turn_at(SE0, SE1, 52), e - 0.3]
    tier(m, FRONT, SE1_ROWS, bays(FRONT, edges, number.take(2)), crowd, seat="Seats_Yellow", aisle="Aisle_Yellow", ao=lambda k: 1.0 - 0.1 * k, low=low, pitch=0.47)
    led(m, EAST_SEAM(12.4), e, 12.4, 3.5, 4.9)
    ways = [mouth(m, FRONT, SE2_ROWS, turn_at(SE0, SE1, 30), 3, 7, 1.2, low, shade=0.9, stairs=False)]
    edges = [east_seam(55.5), turn_at(SE0, SE1, 30), turn_at(SE0, SE1, 66), e - 0.3]
    tier(m, FRONT, SE2_ROWS, bays(FRONT, edges, number.take(3)), crowd, seat="Seats_Yellow", aisle="Aisle_Yellow", ways=ways, ao=lambda k: 0.85 - 0.3 * k, low=low, pitch=0.47, row0=15)
    stairs(m, FRONT, SE1_ROWS, EAST_SEAM, east_seam(55.1), low)
    d, y = back(SE2_ROWS)
    band(m, FRONT, east_seam(55.0)(d), e - 0.3, d + 0.1, y, d + 0.1, 13.4, "Concrete_Dark", shade=0.5)
    if low:
        for u, v, rows in ((NORTH_SEAM(8), b, NE1_ROWS), (north_seam(-37.3)(24), aisles[1], NE2_ROWS[:20]), (aisles[1], b, NE2_ROWS), (EAST_SEAM(8), e, SE1_ROWS), (east_seam(55.0)(17), e, SE2_ROWS)):
            underlay(m, FRONT, u, v, rows)
    # Raking white walls: between the yellow corner and both stands beside it, and at the north's end.
    for v, rows, y0 in ((lambda k: east_seam(55.25 + k), SE2_ROWS, 2.5), (lambda k: (lambda d: e + k), SE2_ROWS, 2.0), (lambda k: north_seam(-37.25 + k), NE2_ROWS[:20], 2.5)):
        s = v(0.0)
        for k in (-0.16, 0.16):
            flank(m, FRONT, rows, v(k), "Parapet", y0=y0, parapet=1.0, every=3, shade=0.9)
        ends = [p3(FRONT, s, r.d + v * r.go, r.y + 1.02 + v * r.rise) for r, v in ((rows[0], 0), (rows[-1], 1))]
        m.beam("Parapet", *ends, 0.2, 4)


def south_side(m: Mesh, crowd: Crowd, low: bool, number):
    """The South Stand: twelve rows, a white band, seven more, and glass rooms under the roof. The open corner beside it."""
    a, b = south(-33.8), near(57.3) + L
    front_wall(m, a, b, S1[0].d, S1[0].y)
    edges = [a + 0.3, *(south(z) for z in SOUTH_Z), south(26.0), turn_at(SW0, SW1, 45), b - HALF]
    tier(m, FRONT, S1, bays(FRONT, edges, number.take(len(edges) - 1), lambda x, z: 0), crowd, seat="Seats_Blue", aisle="Aisle_Yellow", ao=lambda k: 0.98 - 0.1 * k, low=low, pitch=0.47)
    d, y = back(S1)
    end = south(SOUTH_END)
    fronted(m, FRONT, a, end, S2[0].d - 0.3, y - 0.2, S2[0].y + 0.3, [], "Band_White", "Band_White")
    band(m, FRONT, a, end, d, y, S2[0].d - 0.2, y, "Concrete_Light", shade=0.7)
    edges = [a + 0.3, *(south(z) for z in (-18.0, -5.5, 7.0, 19.5)), end - 0.3]
    tier(m, FRONT, S2, bays(FRONT, edges, number.take(len(edges) - 1)), crowd, seat="Seats_Blue", aisle="Aisle_Yellow", ao=lambda k: 0.8 - 0.15 * k, low=low, pitch=0.47, row0=12)
    if low:
        underlay(m, FRONT, a, b, S1)
        underlay(m, FRONT, a, end, S2)
    stairs(m, FRONT, S1, b - HALF, b, low)
    d, y = back(S2)
    x = SOUTH + d
    z0, z1 = -33.8, SOUTH_END
    q = lambda name, x0, y0, x1, y1, shade=1.0: m.quad(name, (x0, y0, z0), (x0, y0, z1), (x1, y1, z1), (x1, y1, z0), shade=shade)
    q("Wall_Blue", x, y, x, 8.3, 0.6)
    q("Concrete_Dark", x, 8.3, x + 1.6, 8.3, 0.7)
    q("Concrete_Dark", x + 1.6, 8.3, x + 1.6, 9.9, 0.4)
    q("Concrete_Dark", x - 1.4, 9.7, x + 1.6, 9.9, 0.5)
    q("Parapet", x - 1.4, 9.7, x - 1.4, 10.1, 0.7)
    q("Glass_Dark", x - 1.4, 10.1, x - 1.4, 11.5)
    q("Parapet", x - 1.4, 11.5, x - 1.4, 12.6, 0.6)
    m.at("Cutaway_Right_Roof")
    for z in (-26.0, -11.5, 3.0, 17.5):
        m.beam("Steel_Grey", (66.2, 3.2, z), (66.2, 12.9, z), 0.18, 6)
    m.at("Bowl_Structure")
    for e in (-0.15, 0.15):
        flank(m, FRONT, S2, end + e, "Parapet", y0=2.0, parapet=0.95, every=2, shade=0.9)
    # The open corner: a parapet behind the rows, a floor, and glass and dark sheets round it.
    d, y = back(S1)
    band(m, FRONT, end, b, d, y - 0.4, d, y + 1.05, "Parapet")
    band(m, FRONT, end, b, d, y + 1.05, d + 0.25, y + 1.05, "Parapet")
    m.slab("Concrete_Dark", [(67.8, SOUTH_END), (75.4, SOUTH_END), (75.4, 52.0), (57.0, 52.0), (57.0, 50.1), (62.4, 48.5), (66.5, 44.0), (67.8, 38.0)], y - 0.1, 0.8)
    m.quad("Glass_Pale", (75.4, y - 0.1, SOUTH_END), (75.4, y - 0.1, 52.0), (75.4, 12.6, 52.0), (75.4, 12.6, SOUTH_END))
    m.quad("Brick_Red", (68.9, y - 0.1, SOUTH_END + 0.2), (75.4, y - 0.1, SOUTH_END + 0.2), (75.4, 12.9, SOUTH_END + 0.2), (68.9, 12.9, SOUTH_END + 0.2), shade=0.55)
    m.quad("Concrete_Dark", (57.0, y - 0.3, 51.55), (75.4, y - 0.3, 51.55), (75.4, 3.9, 51.55), (57.0, 3.9, 51.55), shade=0.5)


def vehicle_way(m: Mesh, low: bool):
    """The gap in the north-west corner where vehicles drive in, under a white slab with a small screen on it."""
    at = lambda s, d, y: p3(FRONT, s, d, y)
    a, b, end = GATE0, GATE1, 11.2
    m.quad("Concrete_Dark", at(a, -0.3, -0.05), at(b, -0.3, -0.05), at(b, end + 2.5, -0.05), at(a, end + 2.5, -0.05), shade=0.8)
    for s, rows, t in ((a, W1, -1), (b, N1, 1)):
        high = lambda d: float(np.interp(d, [r.d for r in rows], [r.y for r in rows])) + 0.95
        line = [0.0, *(r.d for r in rows[1::3]), end]
        m.grid("Parapet", [[at(s, d, -0.1) for d in line], [at(s, d, high(d)) for d in line]], shade=0.85)
        m.grid("Parapet", [[at(s, d, high(d)) for d in line], [at(s + t * 0.3, d, high(d)) for d in line]])
        m.grid("Parapet", [[at(s + t * 0.3, d, 0.3) for d in line], [at(s + t * 0.3, d, high(d)) for d in line]], shade=0.9)
        m.quad("Concrete_Dark", at(s, 5.6, -0.1), at(s, end + 2.5, -0.1), at(s, end + 2.5, 3.0), at(s, 5.6, 3.0), shade=0.55)
    m.quad("Void", at(a, end + 2.5, -0.1), at(b, end + 2.5, -0.1), at(b, end + 2.5, 3.0), at(a, end + 2.5, 3.0))
    m.quad("Parapet", at(a, 5.6, 2.55), at(b, 5.6, 2.55), at(b, 5.6, 3.1), at(a, 5.6, 3.1))
    m.quad("Parapet", at(a, 5.6, 3.1), at(b, 5.6, 3.1), at(b, 11.3, 3.1), at(a, 11.3, 3.1))
    m.quad("Concrete_Dark", at(a, 5.6, 2.55), at(b, 5.6, 2.55), at(b, end + 2.5, 2.55), at(a, end + 2.5, 2.55), shade=0.4)
    band(m, FRONT, NW0 - 0.2, SHOULDER, 11.28, 3.0, 11.28, 3.8, "Concrete_Dark", shade=0.6)


# --------------------------------------------------------------------------
# The roofs of the three old stands.
HUB_NW, HUB_NE, HUB_SE = (-59.5, 40.6), (-59.5, -39.0), (59.2, -38.4)
TRUSS_Z = [37.2, 25.0, 13.0, 1.0, -10.5, -22.0, -33.3]
EAST_HALF = 56.5


def strip(m: Mesh, name, x0, x1, pts, shade=1.0):
    """Roof sheets that run along X, through (z, y) lines."""
    for (z0, y0), (z1, y1) in zip(pts[:-1], pts[1:]):
        m.quad(name, (x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1), shade=shade)


def fan(m: Mesh, name, hub, a0, a1, pts, low, shade=1.0, steps=None):
    """Roof sheets that turn about a corner, through lines of first radius, last radius and height. Angles go from +x towards +z."""
    f = np.linspace(0, 1, steps or (5 if low else 11))
    turn = np.radians(a0 + (a1 - a0) * f)
    m.grid(name, [[(hub[0] + math.cos(t) * (r0 + (r1 - r0) * g), y, hub[1] + math.sin(t) * (r0 + (r1 - r0) * g)) for t, g in zip(turn, f)] for r0, r1, y in pts], shade=shade)


def west_roof(m: Mesh, low: bool):
    """Three ages of sheets along one ridge, a deep front edge with lamps, and the bend round to the north."""
    m.at("Cutaway_Near_Roof")
    lip, ridge, eave = (40.9, 12.9), (58.0, 16.8), (68.4, 12.1)
    x0, x1, x2, x3 = HUB_NW[0], -1.0, 59.0, 75.7
    strip(m, "Roof_Old", x0, x1, [lip, ridge, eave])
    strip(m, "Roof_New", x1, x2, [lip, ridge, eave])
    strip(m, "Roof_Cream", x2, x3, [lip, ridge])
    strip(m, "Roof_New", x2, x3, [ridge, (68.4, 11.2)])
    for x in (x1, 49.2, x2):
        m.beam("Lamp_Case", (x, lip[1] + 0.05, lip[0]), (x, ridge[1] + 0.05, ridge[0]), 0.09, 3)
        m.beam("Lamp_Case", (x, ridge[1] + 0.05, ridge[0]), (x, eave[1] + 0.05, eave[0]), 0.09, 3)
    m.beam("Fascia_White", (x1, 16.85, ridge[0]), (x3, 16.85, ridge[0]), 0.16, 4)
    # Underneath: sheets between the steel, and the beams.
    strip(m, "Roof_Under", x0, x3, [(40.4, 12.4), (58.0, 15.9), (62.2, 14.4)], 0.5)
    for x in np.arange(-54.4, 75, 7.4 if not low else 14.8):
        m.beam("Steel_Dark", (x, 12.2, 40.6), (x, 15.3, 58.0), 0.16, 4)
        if not low:
            m.beam("Steel_Dark", (x, 11.9, 41.0), (x, 11.9, 52.0), 0.1, 3)
    for z, y in ((46.0, 13.1), (52.0, 14.2)):
        m.beam("Steel_Dark", (x0, y, z), (x3, y, z), 0.13, 4)
    # The front: a tall board, a gutter with a walkway behind it, and lamps along the top.
    f0, f1 = x0 - 0.1, 59.4
    m.quad("Fascia_Teal", (f0, 11.6, 39.4), (f1, 11.6, 39.4), (f1, 14.3, 39.4), (f0, 14.3, 39.4))
    for y in (11.5, 14.4):
        m.quad("Fascia_White", (f0, y - 0.1, 39.38), (f1, y - 0.1, 39.38), (f1, y + 0.1, 39.38), (f0, y + 0.1, 39.38))
    m.quad("Cladding_Grey", (f0, 11.4, 39.6), (f1, 11.4, 39.6), (f1, 14.5, 39.6), (f0, 14.5, 39.6), shade=0.95)
    m.quad("Fascia_White", (f0, 14.5, 39.4), (f1, 14.5, 39.4), (f1, 14.5, 39.6), (f0, 14.5, 39.6))
    m.quad("Fascia_White", (f0, 11.4, 39.4), (f1, 11.4, 39.4), (f1, 11.4, 40.9), (f0, 11.4, 40.9), shade=0.6)
    m.quad("Steel_Dark", (f0, 12.6, 39.6), (f1, 12.6, 39.6), (f1, 12.6, 41.0), (f0, 12.6, 41.0), shade=1.4)
    for k in range(13):
        x = -53.0 + k * 8.9
        for e in ((-0.9, 0.0, 0.9) if not low else (0.0,)):
            lamp(m, (x + e, 15.3, 39.7), (0, -0.5, -1), 0.36 if not low else 1.1)
        if not low:
            m.beam("Lamp_Case", (x - 1.3, 14.9, 39.85), (x + 1.3, 14.9, 39.85), 0.06, 3)
    # Round the corner, in old sheets with small vents.
    lines = [(1.2, 1.2, 13.1), (17.4, 19.0, 16.8), (28.0, 30.4, 12.4)]
    fan(m, "Roof_Old", HUB_NW, 90, 184, lines, low)
    fan(m, "Roof_Under", HUB_NW, 90, 180, [(0.8, 0.8, 12.5), (17.4, 19.0, 15.9), (27.0, 29.2, 13.0)], low, 0.45)
    if not low:
        for t in np.radians(np.linspace(97, 176, 9)):
            c = np.array([HUB_NW[0] + math.cos(t) * 23.4, 14.6, HUB_NW[1] + math.sin(t) * 23.4])
            m.box("Cladding_Grey", c - [0.45, 0.4, 0.45], c + [0.45, 0.75, 0.45], skip="y", shade=0.9)
        for x in np.arange(-52, -2, 7.2):
            m.box("Cladding_Grey", (x - 0.45, 13.9, 62.6), (x + 0.45, 15.3, 63.5), skip="y", shade=0.9)
    # The grey gable over the street, on brick.
    at = lambda z, y, e=0.0: (x3 + e, y, z)
    m.polygon("Cladding_Grey", [at(40.9, 9.3), at(50.5, 9.3), at(58.0, 7.0), at(68.4, 7.0), at(68.4, 11.2), at(58.0, 16.8), at(40.9, 12.9)])
    m.beam("Fascia_White", at(40.9, 12.95, 0.05), at(58.0, 16.9, 0.05), 0.12, 4)
    m.beam("Fascia_White", at(58.0, 16.9, 0.05), at(68.4, 11.3, 0.05), 0.12, 4)


def lamp(m: Mesh, c, aim, half):
    """One lamp: a bright face turned to the pitch, with its case behind."""
    c, aim = np.asarray(c, float), np.asarray(aim, float)
    aim = aim / np.linalg.norm(aim)
    side = np.cross(aim, (0, 1, 0))
    side /= np.linalg.norm(side)
    up = np.cross(side, aim)
    q = [c - side * half - up * half, c + side * half - up * half, c + side * half + up * half, c - side * half + up * half]
    m.quad("Floodlight_Emissive", *q)
    m.quad("Lamp_Case", *(v - aim * 0.1 for v in q))


def north_roof(m: Mesh, low: bool):
    """Pale sheets hung under eight dark trusses, with a blue front edge. The last truss stands aslant."""
    m.at("Cutaway_Left_Roof")
    z0, z1 = 38.0, -39.0
    q = lambda name, p0, p1, shade=1.0, a=z0, b=z1: m.quad(name, (p0[0], p0[1], a), (p0[0], p0[1], b), (p1[0], p1[1], b), (p1[0], p1[1], a), shade=shade)
    q("Fascia_Blue", (-59.5, 14.4), (-59.5, 16.2))
    q("Band_White", (-59.5, 16.2), (-59.8, 16.2))
    q("Band_White", (-59.5, 14.25), (-59.5, 14.4), 0.9)
    q("Fascia_Blue", (-59.8, 14.3), (-59.8, 16.2), 0.7)
    q("Band_White", (-59.5, 14.3), (-60.6, 14.3), 0.6)
    q("Roof_Cream", (-59.8, 14.55), (-89.0, 14.3))
    q("Roof_Under", (-60.0, 14.25), (-88.8, 14.0), 0.5)
    trusses = [((-59.8, z), (-89.2, z)) for z in TRUSS_Z] + [((-59.8, -38.8), (-88.0, -47.5))]
    for a, b in trusses:
        truss(m, np.array(a), np.array(b), low)
    # Three long ones cross them.
    for x, y in ((-67.5, 16.9), (-75.0, 18.0), (-82.5, 19.0)):
        m.beam("Truss_Dark", (x, y, TRUSS_Z[0]), (x, y, -40.0), 0.11, 4)
        if low:
            continue
        cuts = [*TRUSS_Z, -41.0]
        for u, v in zip(cuts[:-1], cuts[1:]):
            n = 3
            for k in range(n):
                f, g, h = (u + (v - u) * t / n for t in (k, k + 0.5, k + 1))
                m.beam("Truss_Dark", (x, y, f), (x, 14.6, g), 0.06, 3)
                m.beam("Truss_Dark", (x, 14.6, g), (x, y, h), 0.06, 3)
    for z in np.linspace(z0 - 3, z1 + 3, 5 if low else 11):
        m.beam("Steel_Dark", (-60.2, 14.0, z), (-88.5, 13.8, z), 0.12, 4)
    # The white back wall stands higher than the sheets.
    m.quad("Cladding_White", (-89.4, 14.0, z0 + 4), (-89.4, 14.0, -47.5), (-89.4, 16.0, -47.5), (-89.4, 16.0, z0 + 4))
    m.quad("Band_White", (-89.4, 16.0, z0 + 4), (-89.4, 16.0, -47.5), (-90.0, 16.0, -47.5), (-90.0, 16.0, z0 + 4))


def truss(m: Mesh, a, b, low):
    """One truss of the north roof: highest near the back, with a flat lower line."""
    at = lambda f, y: (a[0] + (b[0] - a[0]) * f, y, a[1] + (b[1] - a[1]) * f)
    top = lambda f: float(np.interp(f, [0, 0.775, 1.0], [15.9, 19.0, 15.8]))
    m.beam("Truss_Dark", at(0, 14.6), at(1, 14.4), 0.16, 4)
    for f, g in ((0, 0.775), (0.775, 1.0)):
        m.beam("Truss_Dark", at(f, top(f)), at(g, top(g)), 0.17, 4)
    n = 6 if low else 12
    for k in range(n):
        f, g, h = k / n, (k + 0.5) / n, (k + 1) / n
        m.beam("Truss_Dark", at(f, top(f)), at(g, 14.6), 0.075, 3)
        m.beam("Truss_Dark", at(g, 14.6), at(h, top(h)), 0.075, 3)


def south_roof(m: Mesh, low: bool):
    """Dark sheets over the South Stand, with clear ones at the front and white boxes along the street side."""
    m.at("Cutaway_Right_Roof")
    a, b = HUB_SE[1], 37.0
    lip, ridge, eave = (59.3, 13.3), (76.4, 16.6), (87.3, 13.4)
    q = lambda name, p0, p1, shade=1.0, a=a, b=b: m.quad(name, (p0[0], p0[1], a), (p0[0], p0[1], b), (p1[0], p1[1], b), (p1[0], p1[1], a), shade=shade)
    q("Roof_Old", lip, ridge, 0.92)
    q("Roof_Old", ridge, eave, 0.92)
    for z in np.arange(a + 6, b - 6, 9.5):
        m.quad("Roof_Clear", (60.4, 13.56, z), (60.4, 13.56, z + 4.5), (65.6, 14.57, z + 4.5), (65.6, 14.57, z))
    q("Roof_Under", (59.6, 12.6), (76.4, 15.8), 0.5)
    q("Roof_Under", (76.4, 15.8), (87.0, 12.9), 0.45)
    for z in np.arange(a + 2, b, 7.25 if not low else 14.5):
        m.beam("Steel_Dark", (59.9, 12.4, z), (76.4, 15.2, z), 0.15, 4)
    q("Fascia_White", (58.9, 11.9), (58.9, 13.7), a=-37.0, b=39.4)
    q("Fascia_Teal", (58.87, 12.1), (58.87, 13.5), a=-37.0, b=39.4)
    q("Fascia_White", (58.9, 13.7), (59.3, 13.7), a=-37.0, b=39.4)
    q("Cladding_Grey", (59.3, 11.9), (59.3, 13.7), a=-37.0, b=39.4, shade=0.9)
    q("Fascia_White", (58.9, 11.9), (59.8, 11.9), 0.6, a=-37.0, b=39.4)
    # The white edge over the street, with a row of square boxes.
    q("Fascia_White", (87.3, 13.45), (88.3, 13.2))
    q("Cladding_White", (88.3, 10.2), (88.3, 13.2))
    for z in np.linspace(a + 2, b - 2, 9 if low else 18):
        m.box("Fascia_White", (86.6, 13.0, z - 0.75), (88.4, 14.4, z + 0.75), skip="y")
    # The gable over the open corner: old sheets, glass below them, and a raking wall of brick.
    at = lambda x, y, e=0.0: (x, y, b + e)
    m.polygon("Cladding_Beige", [at(59.3, 12.0), at(70.0, 13.2), at(87.3, 9.4), at(87.3, 13.4), at(76.4, 16.6), at(59.3, 13.3)], shade=0.85)
    m.beam("Fascia_White", at(59.3, 13.35, 0.05), at(76.4, 16.7, 0.05), 0.1, 4)
    m.beam("Fascia_White", at(76.4, 16.7, 0.05), at(87.3, 13.5, 0.05), 0.1, 4)
    m.at("Bowl_Structure")
    m.polygon("Glass_Pale", [at(75.5, 3.5, -0.1), at(87.3, 3.5, -0.1), at(87.3, 9.4, -0.1), at(75.5, 12.0, -0.1)], shade=0.8)
    m.polygon("Brick_Red", [at(75.5, FOOT), at(87.8, FOOT), at(87.8, 9.0), at(84.5, 9.0), at(75.5, 4.0)])
    m.polygon("Cladding_Beige", [at(82.5, FOOT, 0.05), at(87.8, FOOT, 0.05), at(87.8, 7.4, 0.05), at(82.5, 4.6, 0.05)], shade=1.1)
    for x in (85.6, 86.9):
        m.beam("Mast_Grey", (x, 8.0, b + 0.7), (x, 17.4, b + 0.7), 0.34, 8 if not low else 5)


def corner_roofs(m: Mesh, low: bool):
    """The two cream fans beside the East Stand, with a dark blue gable where each of them meets it."""
    # Each line across the sheets: its distance from the hub at the low stand, at the East Stand, and its height at both.
    for node, hub, a0, a1, lines, x, s in (
        ("Cutaway_Right_Roof", HUB_SE, 0, -96, [(1.4, 1.4, 13.6, 13.6), (17.2, 11.9, 16.6, 17.0), (28.4, 23.4, 13.4, 12.9)], 56.9, 1),
        ("Cutaway_Left_Roof", HUB_NE, 180, 276, [(1.4, 1.4, 14.9, 15.0), (20.0, 19.4, 17.4, 17.7), (29.9, 34.6, 14.4, 13.9)], -56.9, -1),
    ):
        m.at(node)
        # The sheets stop at the plane of the East Stand's end.
        count = 6 if low else 12

        def ring(line, e=0.0, f1=1.0, y=None, count=count):
            row = []
            for f in np.linspace(0, f1, count):
                t, g = math.radians(a0 + (a1 - a0) * f), min(1.0, f * 96 / 90)
                r = line[0] + (line[1] - line[0]) * g + e
                px = hub[0] + math.cos(t) * r
                row.append((x if (px - x) * s < 0 else px, line[2] + (line[3] - line[2]) * g if y is None else y, hub[1] + math.sin(t) * r))
            return row

        rows = [ring(line) for line in lines]
        m.grid("Roof_Cream", rows)
        m.grid("Roof_Under", [[(px, py - 0.7, pz) for px, py, pz in row] for row in rows], shade=0.5)
        # A short curved board joins the front edges of both roofs.
        edge = ring(lines[0], -0.1, 0.9, count=6)
        m.wall("Wall_Black", [(p[0], p[2]) for p in edge], lines[0][2] - 2.0, lines[0][2] + 0.1)
        # The gable towards the East Stand.
        z = lambda i: hub[1] - lines[i][1]
        y0, y1, y2 = (v[3] for v in lines)
        m.polygon("Fascia_Teal", [(x - s * 0.1, y0 - 1.3, z(0)), (x - s * 0.1, y2 - 1.0, z(2)), (x - s * 0.1, y2, z(2)), (x - s * 0.1, y1, z(1)), (x - s * 0.1, y0, z(0))], shade=0.9)
        m.beam("Tube_White", (x, y0 + 0.05, z(0)), (x, y1 + 0.1, z(1)), 0.12, 4)
        m.beam("Tube_White", (x, y1 + 0.1, z(1)), (x, y2 + 0.1, z(2)), 0.12, 4)
        m.beam("Tube_White", (x - s * 0.2, 5.5, z(1)), (x - s * 0.2, y1 - 2.6, z(1)), 0.11, 5)
        # Outside: concrete posts that stand proud of a pale gutter, over a dark raking underside.
        m.at("Bowl_Structure")
        f1, out = 0.93, lines[2]
        m.grid("Column_Grey", [ring(out, 0.1, f1, 9.2), ring(out, 0.1, f1, 12.6)], shade=1.15)
        m.grid("Concrete_Dark", [ring(out, -3.0, f1, 3.0), ring(out, 0.1, f1, 9.2)], shade=0.7)
        m.grid("Brick_Red", [ring(out, -3.0, f1, FOOT), ring(out, -3.0, f1, 3.0)], shade=0.6)
        top = ring(out, 0.15, f1)
        m.grid("Fascia_White", [[(px, 12.5, pz) for px, _, pz in top], top], shade=0.95)
        for c in ring(out, 0.5, f1, 0.0, 5 if low else 9)[0 if s > 0 else 1 :]:
            m.beam("Column_Grey", (c[0], FOOT, c[2]), (c[0], 14.6, c[2]), 0.5, 4, round_=False)


# --------------------------------------------------------------------------
def east_roof(m: Mesh, low: bool):
    """The big roof of the East Stand, hung from a white truss at the back, with dark sheets down both ends."""
    m.at("Cutaway_Far_Roof")
    lip, ridge, rear = (-42.5, 27.0), (-77.0, 35.5), (-94.2, 32.0)
    a, b = -EAST_HALF - 0.5, EAST_HALF + 0.5
    strip(m, "Roof_Cream", a, b, [lip, (-60.0, 31.35), ridge, rear])
    strip(m, "Roof_Under", a, b, [(-42.9, 24.0), (-76.0, 32.6), (-92.5, 32.3)], 0.42)
    m.quad("Fascia_Teal", (a, 23.7, -42.5), (b, 23.7, -42.5), (b, 27.0, -42.5), (a, 27.0, -42.5))
    for y in (23.7, 27.0):
        m.beam("Tube_White", (a, y, -42.45), (b, y, -42.45), 0.13, 4)
    m.quad("Tube_White", (a, 23.6, -42.5), (b, 23.6, -42.5), (b, 23.8, -43.6), (a, 23.8, -43.6), shade=0.7)
    m.quad("Fascia_White", (a, 32.0, -94.2), (b, 32.0, -94.2), (b, 29.8, -94.2), (a, 29.8, -94.2), shade=0.9)
    # Steel under the sheets.
    for x in np.arange(-52.5, 53, 7.5 if not low else 15.0):
        m.beam("Steel_Dark", (x, 24.4, -43.4), (x, 32.2, -76.0), 0.2, 4)
        if not low:
            m.beam("Steel_Dark", (x, 23.9, -44.0), (x, 28.0, -72.0), 0.12, 3)
            for k in range(5):
                u, v, w = (-45 - 27 * (k + f) / 5 for f in (0, 0.5, 1))
                up = lambda z_: float(np.interp(-z_, [43.4, 76.0], [24.4, 32.2]))
                dn = lambda z_: float(np.interp(-z_, [44.0, 72.0], [23.9, 28.0]))
                m.beam("Steel_Dark", (x, up(u), u), (x, dn(v), v), 0.06, 3)
                m.beam("Steel_Dark", (x, dn(v), v), (x, up(w), w), 0.06, 3)
    # Pairs of lamps on a walkway along the front edge.
    for k in range(17):
        x = -52.8 + k * 6.6
        for e in (-0.55, 0.55) if not low else (0.0,):
            lamp(m, (x + e, 28.3, -42.9), (0, -0.55, 1), 0.42 if not low else 0.8)
        if not low:
            m.beam("Lamp_Case", (x, 27.1, -43.2), (x, 28.2, -43.1), 0.07, 3)
    if not low:
        m.beam("Steel_Grey", (a + 1, 28.1, -43.4), (b - 1, 28.1, -43.4), 0.05, 3)
        for x in np.arange(a + 1, b, 3.0):
            m.beam("Steel_Grey", (x, 27.1, -43.4), (x, 28.1, -43.4), 0.04, 3)
        m.box("Roof_Dark", (-3.6, 28.2, -46.6), (7.0, 29.0, -44.6), skip="y", shade=1.3)
    # The truss: one pipe high over the back edge and one further out and lower, tied to the ridge and to the wall.
    top, out = (-95.0, 40.5), (-102.5, 30.0)
    m.beam("Tube_White", (a + 1, top[1], top[0]), (b - 1, top[1], top[0]), 0.3, 5 if low else 8)
    m.beam("Tube_White", (a + 1, out[1], out[0]), (b - 1, out[1], out[0]), 0.3, 5 if low else 8)
    frames = np.linspace(a + 1, b - 1, 9 if low else 16)
    for i, x in enumerate(frames):
        m.beam("Tube_White", (x, top[1], top[0]), (x, ridge[1] + 0.2, ridge[0]), 0.2, 4 if low else 6)
        m.beam("Tube_White", (x, top[1], top[0]), (x, 32.0, -94.4), 0.16, 4)
        m.beam("Tube_White", (x, 31.2, -94.3), (x, out[1], out[0]), 0.16, 4)
        m.at(bundle.OUTWORKS)
        m.beam("Tube_White", (x, out[1], out[0]), (x, 17.5, -94.6), 0.24, 4 if low else 6)
        m.at("Cutaway_Far_Roof")
        if i:
            w = frames[i - 1]
            mid = (x + w) / 2
            m.beam("Tube_White", (w, top[1], top[0]), (mid, out[1], out[0]), 0.13, 3)
            m.beam("Tube_White", (x, top[1], top[0]), (mid, out[1], out[0]), 0.13, 3)
            m.beam("Tube_White", (w, top[1], top[0]), (x, 32.0, -94.4), 0.1, 3)
    # Both ends: a kite of dark sheets hangs from the roof, and comes to a point low down.
    for s in (-1, 1):
        x = s * (EAST_HALF + 0.5)
        kite = [(-42.5, 23.7), (-72.0, 13.2), (-94.2, 28.6), (-94.2, 32.0), (-77.0, 35.5), (-42.5, 27.0)]
        m.polygon("Gable_Teal", [(x + s * 0.06, y, z) for z, y in kite])
        m.polygon("Cladding_Dark", [(x - s * 0.25, y, z) for z, y in kite], shade=0.55)
        for (z0, y0), (z1, y1) in zip(kite, kite[1:] + kite[:1]):
            m.beam("Tube_White", (x, y0, z0), (x, y1, z1), 0.2, 4)


def east_back(m: Mesh, low: bool):
    """The street side of the East Stand: white panels, rooms that stand out from them, and an open ground floor."""
    m.at("Bowl_Structure")
    a, b, z = -EAST_HALF - 0.4, EAST_HALF + 0.4, -94.4
    q = lambda name, x0, x1, y0, y1, z0=z, shade=1.0: m.quad(name, (x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0), shade=shade)
    q("Cladding_Beige", a, b, 24.0, 30.0)
    q("Panel_White", a, b, 3.4, 24.0)
    q("Wall_Black", a, b, FOOT, 3.4, z + 3.5, 1.2)
    m.quad("Concrete_Dark", (a, 3.4, z), (b, 3.4, z), (b, 3.4, z + 3.5), (a, 3.4, z + 3.5), shade=0.6)
    for y in (6.0, 10.5):
        for x0, x1 in ((20.0, 44.0), (-40.0, -18.0)):
            q("Strip_Windows", x0, x1, y, y + 2.6, z - 0.05)
    for x in np.arange(a + 2, b, 6.9):
        m.beam("Column_Grey", (x, FOOT, z + 0.5), (x, 3.4, z + 0.5), 0.45, 5 if low else 8)
    # Two boxes of rooms, and tall plain banners in blue.
    for x0, x1, top, name in ((-6.0, 16.0, 16.5, "Panel_White"), (-16.0, -7.0, 21.5, "Wall_Blue")):
        m.box(name, (x0, 3.2, z - 7.0), (x1, top, z), skip="Zy", shade=0.97)
        for x in (x0 + 0.8, x1 - 0.8):
            m.beam("Column_Grey", (x, FOOT, z - 6.0), (x, 3.2, z - 6.0), 0.4, 5)
    for x0 in (49.5, -54.5):
        q("Fascia_Blue", x0, x0 + 5.0, 2.0, 27.0, z - 0.1)
    # Under the kites: ribbed white walls with round windows, a strip of glass and raking edges.
    for s in (-1, 1):
        x = s * (EAST_HALF + 0.45)
        p = lambda z_, y, e=0.0: (x + s * e, y, z_)
        front = -61.4 if s > 0 else -72.0  # where the roof of the corner ends
        m.polygon("Cladding_White", [p(-72.4, FOOT), p(-94.4, FOOT), p(-94.4, 28.4), p(-72.4, 13.2)])
        m.polygon("Cladding_Grey", [p(front, FOOT, -0.2), p(-72.4, FOOT, -0.2), p(-72.4, 13.0, -0.2), p(front, 13.4, -0.2)], shade=0.95)
        m.quad("Glass_Pale", p(-76.2, FOOT + 0.2, 0.06), p(-79.6, FOOT + 0.2, 0.06), p(-79.6, 17.0, 0.06), p(-76.2, 14.8, 0.06), shade=0.8)
        for z_ in (-76.0, -79.8, -84.4, -94.2):
            m.beam("Tube_White", p(z_, FOOT, 0.15), p(z_, float(np.interp(-z_, [72.4, 94.4], [13.0, 28.2])), 0.15), 0.17, 4)
        if not low:
            for y in (3.6, 8.4, 13.2):
                turn = np.arange(12) * math.pi / 6
                m.polygon("Glass_Pale", [p(-88.6 + math.cos(t) * 1.05, y + 5.0 + math.sin(t) * 1.05, 0.08) for t in turn], shade=0.8)
            for k in range(4):
                u, v = (-84.4, -94.2) if k % 2 == 0 else (-94.2, -84.4)
                m.beam("Tube_White", p(u, 1.0 + k * 5.0, 0.15), p(v, 6.0 + k * 5.0, 0.15), 0.1, 3)


def north_back(m: Mesh, low: bool):
    """The plain back of the north end, in white sheets over brick."""
    m.at("Bowl_Structure")
    a, b = 41.0, -44.0
    q = lambda name, x0, y0, x1, y1, shade=1.0: m.quad(name, (x0, y0, b), (x0, y0, a), (x1, y1, a), (x1, y1, b), shade=shade)
    q("Cladding_White", -90.0, 6.0, -90.0, 16.0, 0.97)
    q("Wall_Blue", -90.0, 5.4, -90.0, 6.0)
    q("Brick_Red", -89.9, FOOT, -89.9, 5.4, 0.9)
    for z in np.linspace(a - 3, b + 3, 6 if low else 11):
        m.box("Column_Grey", (-90.5, FOOT, z - 0.3), (-89.8, 6.0, z + 0.3), skip="Xy")
    if not low:
        for z in np.linspace(a - 10, b + 10, 5):
            m.quad("Wall_Blue", (-90.0, STREET, z - 1.6), (-90.0, STREET, z + 1.6), (-90.0, 1.6, z + 1.6), (-90.0, 1.6, z - 1.6), shade=0.8)


def west_back(m: Mesh, low: bool):
    """The brick front of the main stand, from 1974: bays between pale posts, and a strip of white windows."""
    m.at("Bowl_Structure")
    hub = HUB_NW
    bend = [(math.radians(90 + 87 * f), 27.0 + 2.7 * f) for f in np.linspace(0, 1, 7 if low else 13)]
    path = [(75.6, 67.6), (40.0, 67.6), (8.0, 67.6), (-24.0, 67.6)] + [(hub[0] + math.cos(t) * r, hub[1] + math.sin(t) * r) for t, r in bend]
    m.wall("Brick_Orange", path, FOOT, 3.6, 0.9)
    m.wall("Strip_Windows", path, 3.6, 5.8)
    m.wall("Brick_Orange", path, 5.8, 12.2)
    m.wall("Steel_Dark", [(x, z + 0.35) for x, z in path[:4]], 11.5, 12.3, 1.2)
    at = np.array(path)
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
    for s in np.arange(1.0, run[-1], 9.3 if low else 4.65):
        i = min(int(np.searchsorted(run, s, "right")) - 1, len(at) - 2)
        t = (at[i + 1] - at[i]) / (run[i + 1] - run[i])
        c = at[i] + t * (s - run[i])
        out = np.array([t[1], -t[0]])
        out = out if out @ (c - np.array([0.0, 0.0])) > 0 else -out
        plan = [c - t * 0.24, c + t * 0.24, c + t * 0.24 + out * 0.5, c - t * 0.24 + out * 0.5]
        m.block("Column_Pale", plan, FOOT, 12.3, 1.0, drop="yY")
    # The wall under the gable by the street, with the gate house beside it.
    x = 75.6
    m.polygon("Brick_Red", [(x, FOOT, 50.0), (x, FOOT, 67.6), (x, 7.2, 67.6), (x, 7.2, 58.0), (x, 9.4, 50.0)], shade=1.0)
    m.quad("Concrete_Dark", (x - 0.1, FOOT, 37.2), (x - 0.1, FOOT, 50.0), (x - 0.1, 3.2, 50.0), (x - 0.1, 3.2, 37.2), shade=0.7)
    m.quad("Strip_Windows", (x + 0.02, 3.4, 40.9), (x + 0.02, 3.4, 50.0), (x + 0.02, 5.6, 50.0), (x + 0.02, 5.6, 40.9), shade=0.9)
    m.quad("Cladding_Dark", (x + 0.02, 5.6, 37.2), (x + 0.02, 5.6, 50.0), (x + 0.02, 9.4, 50.0), (x + 0.02, 9.4, 37.2), shade=0.8)


def south_back(m: Mesh, low: bool):
    """The street side of the South Stand: navy shop fronts, two strips of windows and white sheets."""
    m.at("Bowl_Structure")
    a, b, x = HUB_SE[1], 37.0, 88.2
    q = lambda name, y0, y1, x0=x, shade=1.0: m.quad(name, (x0, y0, b), (x0, y0, a), (x0, y1, a), (x0, y1, b), shade=shade)
    q("Street_Front", FOOT + 0.5, 2.0)
    q("Fascia_Blue", 2.0, 3.0)
    q("Strip_Windows", 3.0, 5.2)
    q("Cladding_White", 5.2, 7.0)
    q("Strip_Windows", 7.0, 9.2)
    q("Cladding_White", 9.2, 10.3)
    m.quad("Fascia_Blue", (x, 2.9, b - 8), (x, 2.9, a + 6), (x + 1.3, 2.6, a + 6), (x + 1.3, 2.6, b - 8))


def screens(m: Mesh):
    """The big screen in the open south-west corner, and the small one over the vehicles' way in the north-west."""
    m.at("Bowl_Structure")
    a, b = np.array([65.4, 28.9]), np.array([64.6, 38.7])
    y0, y1 = 5.9, 10.9
    out = np.array([-(b - a)[1], (b - a)[0]]) / np.linalg.norm(b - a)  # towards the pitch
    u = (b - a) / np.linalg.norm(b - a)
    deep = [a - u * 0.35 - out * 0.9, b + u * 0.35 - out * 0.9, b + u * 0.35, a - u * 0.35]
    m.block("Lamp_Case", deep, y0 - 0.35, y1 + 0.35, 0.8)
    for p in (a + u * 1.5, b - u * 1.5):
        m.beam("Steel_Dark", (p[0] - out[0] * 0.5, 2.8, p[1] - out[1] * 0.5), (p[0] - out[0] * 0.5, y0, p[1] - out[1] * 0.5), 0.22, 6)
    f = out * 0.05
    screen(m, "SE", (a[0] + f[0], y0, a[1] + f[1]), (b[0] + f[0], y0, b[1] + f[1]), (b[0] + f[0], y1, b[1] + f[1]), (a[0] + f[0], y1, a[1] + f[1]))
    # Seen from the pitch its left end is the one by the main stand.
    m.at("Bowl_Structure")
    c0, c1 = np.array(FRONT.at(GATE0 + 1.2, 6.0)), np.array(FRONT.at(GATE1 - 1.0, 6.0))
    u = (c1 - c0) / np.linalg.norm(c1 - c0)
    mid = (c0 + c1) / 2
    a, b = mid - u * 1.5, mid + u * 1.5
    out = np.array([u[1], -u[0]])
    out = out if out @ (np.zeros(2) - mid) > 0 else -out
    y0, y1 = 3.35, 4.85
    m.block("Lamp_Case", [a - u * 0.15 - out * 0.4, b + u * 0.15 - out * 0.4, b + u * 0.15, a - u * 0.15], 3.1, y1 + 0.15, 0.8)
    f = out * 0.04
    screen(m, "NW", *((p[0] + f[0], y, p[1] + f[1]) for p, y in ((a, y0), (b, y0), (b, y1), (a, y1))))


def outworks(m: Mesh, low: bool):
    """What belongs to the ground but stands outside its walls: two leaning masts of lamps, and the brick reception."""
    m.at(bundle.OUTWORKS)
    for x, lean in ((-46.0, -1.5), (52.0, -0.7)):
        foot, head = np.array([x, STREET, 87.0]), np.array([x + lean, 44.0, 73.6])
        at = lambda f: foot + (head - foot) * f
        for f0, f1, r0, r1 in ((0, 0.36, 0.62, 0.55), (0.36, 0.72, 0.42, 0.36), (0.72, 1.0, 0.26, 0.2)):
            m.beam("Mast_Grey", at(f0), at(f1), r0, 6 if low else 10, r1=r1)
        for f in (0.36, 0.72):
            m.beam("Mast_Grey", at(f - 0.006), at(f + 0.008), 0.72 if f < 0.5 else 0.5, 6 if low else 10)
        m.box("Concrete_Light", (x - 1.2, FOOT, 85.8), (x + 1.2, STREET + 0.5, 88.2), skip="y")
        for k, count in enumerate((2, 4, 6, 6, 4, 2)):
            c = at(0.995 - k * 0.032)
            m.beam("Lamp_Case", c - [0.7 * count / 2, 0, 0], c + [0.7 * count / 2, 0, 0], 0.07, 3)
            for i in range(count) if not low else range(0, count, 2):
                e = (i - (count - 1) / 2) * 0.95
                lamp(m, c + [e, 0.05, -0.45], (-x * 0.01, -0.75, -1), 0.36 if not low else 0.6)
    # The reception: brick under a low grey roof, with a cream flat middle and a small gable over the door.
    x0, x1, z0, z1, y0 = -7.0, 45.0, 69.5, 88.6, 4.6
    m.box("Brick_Red", (x0 + 1, FOOT, z0), (x1 - 1, y0, z1 - 1), skip="y", shade=1.05)
    m.quad("Strip_Windows", (x0 + 3, 0.6, z1 - 0.96), (18.0, 0.6, z1 - 0.96), (18.0, 2.9, z1 - 0.96), (x0 + 3, 2.9, z1 - 0.96))
    m.quad("Strip_Windows", (34.0, 0.6, z1 - 0.96), (x1 - 3, 0.6, z1 - 0.96), (x1 - 3, 2.9, z1 - 0.96), (34.0, 2.9, z1 - 0.96))
    top, rim = 7.0, 3.6
    o = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    i = [(x0 + rim, z0), (x1 - rim, z0), (x1 - rim, z1 - rim), (x0 + rim, z1 - rim)]
    for k in (1, 2, 3):
        p, q = k, (k + 1) % 4
        m.quad("Roof_Slate", (o[p][0], y0, o[p][1]), (o[q][0], y0, o[q][1]), (i[q][0], top, i[q][1]), (i[p][0], top, i[p][1]))
    m.slab("Flat_Roof", i, top)
    c = 26.0
    m.polygon("Brick_Red", [(c - 4, 2.6, z1 + 0.3), (c + 4, 2.6, z1 + 0.3), (c + 4, 4.6, z1 + 0.3), (c, 7.2, z1 + 0.3), (c - 4, 4.6, z1 + 0.3)])
    for s in (-1, 1):
        m.quad("Roof_Slate", (c + s * 4.4, 4.5, z1 + 0.8), (c, 7.4, z1 + 0.8), (c, 7.4, z1 - 4.5), (c + s * 4.4, 4.5, z1 - 4.5))
        m.beam("Column_Pale", (c + s * 3.4, FOOT, z1 + 0.2), (c + s * 3.4, 2.8, z1 + 0.2), 0.3, 4, round_=False)
    m.quad("Glass_Pale", (c - 3.2, STREET, z1 - 0.9), (c + 3.2, STREET, z1 - 0.9), (c + 3.2, 2.6, z1 - 0.9), (c - 3.2, 2.6, z1 - 0.9), shade=0.7)
    # Low brick buildings against the main stand, and a dark kiosk in the yard.
    for xa, xb, zb, high in ((-42.0, -34.0, 72.0, 1.9), (-30.0, -12.0, 73.0, 2.6), (48.0, 60.0, 71.5, 2.2), (63.0, 72.0, 72.5, 2.0)):
        m.box("Brick_Orange", (xa, FOOT, 67.6), (xb, high, zb), skip="yz", shade=0.85)
        m.quad("Roof_Dark", (xa - 0.2, high, 67.6), (xb + 0.2, high, 67.6), (xb + 0.2, high - 0.25, zb + 0.3), (xa - 0.2, high - 0.25, zb + 0.3))
    m.box("Wall_Black", (-28.0, FOOT, 79.0), (-14.0, 2.4, 87.0), skip="y", shade=1.2)
    m.slab("Flat_Roof", [(-28.2, 78.8), (-13.8, 78.8), (-13.8, 87.2), (-28.2, 87.2)], 2.45)
    # Turnstiles by the street: a low buff wall with blue doors.
    m.box("Cladding_Beige", (78.5, FOOT, 52.0), (82.0, 2.2, 82.0), skip="y", shade=0.95)
    m.slab("Roof_Dark", [(78.3, 51.8), (82.2, 51.8), (82.2, 82.2), (78.3, 82.2)], 2.25)
    if not low:
        for z in np.arange(54, 81, 3.4):
            m.quad("Wall_Blue", (82.03, STREET, z - 0.6), (82.03, STREET, z + 0.6), (82.03, 0.9, z + 0.6), (82.03, 0.9, z - 0.6), shade=0.7)


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    """The yards, the road that gives the ground its name, the motorway in the north-west, sheds and trees."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1919)
    y = STREET
    at = lambda name, plan, lift: m.slab(name, plan, y + lift)
    at("Grass_Park", [(-760, -760), (760, -760), (760, 760), (-760, 760)], -0.12)
    at("Yard", [(-128, -128), (100, -128), (92, 130), (-128, 130)], -0.04)
    at("Yard_Dark", [(-128, 52), (-92, 52), (-92, 98), (-128, 98)], 0.0)
    at("Yard_Dark", [(-90, 106), (30, 106), (26, 230), (-110, 230)], 0.0)
    at("Concrete_Light", [(-130, -28), (-114, -37), (-113, 2), (-129, 9)], 0.02)
    at("Yard_Dark", [(110, -142), (170, -150), (176, -78), (112, -76)], 0.0)
    at("Yard", [(112, -64), (150, -64), (150, 56), (112, 56)], 0.0)
    at("Yard", [(104, -250), (212, -250), (212, -205), (110, -190)], 0.0)
    at("Yard", [(-30, -260), (60, -260), (78, -165), (-30, -165)], 0.0)
    for k in range(3):
        at("Park_Red", [(-176 + k * 15, -96 + k * 4), (-166 + k * 15, -96 + k * 4), (-128 + k * 9 - 6, 122), (-138 + k * 9 - 8, 122)], 0.02)

    def road(path, wide, name="Street", lift=0.05, lines=True):
        p = np.asarray(path, float)
        t = np.gradient(p, axis=0)
        t /= np.linalg.norm(t, axis=1, keepdims=True)
        n = np.stack([-t[:, 1], t[:, 0]], 1) * wide / 2
        q = np.stack([p - n, p + n])
        m.grid(name, np.stack([q[..., 0], np.full(q.shape[:2], y + lift), q[..., 1]], -1))
        if not lines:
            return
        for a, b in zip(p[:-1], p[1:]):
            count = max(1, int(np.linalg.norm(b - a) / (18 if low else 9)))
            u = (b - a) / np.linalg.norm(b - a)
            for k in range(count):
                c = a + (b - a) * (k + 0.5) / count
                v = np.array([-u[1], u[0]]) * 0.09
                m.slab("Road_Line", [c - u * 1.6 - v, c + u * 1.6 - v, c + u * 1.6 + v, c - u * 1.6 + v], y + lift + 0.02)

    road([(70, 760), (84, 260), (92, 120), (95, 40), (96.5, -20), (103, -80), (109, -130), (104, -230), (82, -370), (70, -760)], 13)
    road([(90.5, 120), (93, 40), (94, -20)], 20, "Pavement", 0.0, False)
    road([(-60, -760), (-98, -370), (-150, -233), (-188, -110), (-212, 20), (-232, 140), (-262, 320), (-330, 760)], 32, lift=0.08)
    road([(109, -130), (40, -128), (-30, -124), (-74, -118), (-118, -124)], 9)
    road([(-131, -134), (-139, -110), (-137, -50), (-134, 20), (-120, 130), (-100, 240)], 9)
    m.disc("Grass_Park", (-131, -138), 11, y + 0.15, 20)
    turn = np.linspace(0, 2 * math.pi, 17)
    road([(-131 + math.cos(t) * 15, -138 + math.sin(t) * 15) for t in turn], 8, lines=False, lift=0.07)
    # Yellow boxes painted on the yard.
    if not low:
        for x0, x1, z0, z1 in ((-58, -36, 76, 84), (52, 74, 74, 84)):
            for k in np.arange(x0, x1, 2.4):
                m.slab("Road_Yellow", [(k, z0), (k + 0.14, z0), (k + 8.14, z1), (k + 8, z1)], y + 0.01)
        for k in range(18):
            m.slab("Road_Line", [(-62 + k * 2.6, 92), (-61.9 + k * 2.6, 92), (-61.9 + k * 2.6, 97), (-62 + k * 2.6, 97)], y + 0.01)

    def shed(x0, z0, x1, z1, eaves, ridge, name="Shed_Front", roof="Flat_Roof", along="x"):
        """A long low building with a shallow pitched roof."""
        m.box(name, (x0, y - 0.4, z0), (x1, y + eaves, z1), skip="yY")
        h0, h1 = y + eaves, y + ridge
        if along == "x":
            c = (z0 + z1) / 2
            m.quad(roof, (x0, h0, z0), (x1, h0, z0), (x1, h1, c), (x0, h1, c), shade=0.92)
            m.quad(roof, (x0, h0, z1), (x1, h0, z1), (x1, h1, c), (x0, h1, c))
            for x in (x0, x1):
                m.polygon(name, [(x, h0, z0), (x, h0, z1), (x, h1, c)], shade=0.85)
        else:
            c = (x0 + x1) / 2
            m.quad(roof, (x0, h0, z0), (x0, h0, z1), (c, h1, z1), (c, h1, z0), shade=0.92)
            m.quad(roof, (x1, h0, z0), (x1, h0, z1), (c, h1, z1), (c, h1, z0))
            for z in (z0, z1):
                m.polygon(name, [(x0, h0, z), (x1, h0, z), (c, h1, z)], shade=0.85)

    # Round the ground: the long shelter by the west yard, a shed by the gate, the low shop, and the halls behind the East Stand.
    shed(-86, 99, 32, 105, 2.8, 4.2, "Cladding_Grey", "Roof_New")
    shed(69.5, 84, 82, 108, 3.4, 5.4, "Cladding_White", "Roof_Slate", "z")
    m.block("Cladding_Beige", [(78, -108), (94, -112), (91, -74), (80, -80)], y - 0.4, y + 3.6, drop="yY")
    m.slab("Flat_Roof", [(77, -109.5), (95, -113.5), (92, -72.5), (79, -79)], [y + 5.2, y + 3.4, y + 4.4, y + 6.2])
    shed(-90, -186, -40, -134, 8.0, 10.5)
    shed(44, -231, 76, -170, 5.0, 6.0, "Brick_Red", "Roof_Dark", "z")
    shed(-44, -128.5, -14, -112, 3.2, 3.6, "Brick_Red", "Roof_Dark")
    shed(116, 8, 130, 30, 3.6, 7.4, "Brick_Red", "House_Slate", "z")
    shed(118, -58, 138, -38, 4.5, 7.5, "House_Brick", "House_Slate")
    shed(126, 62, 176, 92, 5.0, 7.0)
    # Industry and houses further off.
    for x, z, w, d, e, r in ((-300, -180, 90, 50, 8, 11), (-330, -60, 70, 60, 7, 9), (-300, 60, 80, 44, 8, 10), (-360, 170, 90, 60, 9, 12), (-230, -330, 70, 50, 7, 9), (150, -330, 90, 60, 8, 11), (250, -240, 80, 50, 8, 10), (-20, -360, 90, 44, 7, 10), (-180, 300, 60, 40, 7, 9)):
        shed(x - w / 2, z - d / 2, x + w / 2, z + d / 2, e, r, "Shed_Front", "Roof_New" if x % 20 else "Flat_Roof")
    for k in range(5 if low else 9):
        for j in range(3):
            x, z = 196 + j * 34, -150 + k * 34
            shed(x, z, x + 11, z + 26, 5.4, 8.6, "House_Brick", "House_Slate", "z")
    for k in range(4 if low else 8):
        x = 130 + k * 26
        shed(x, 130, x + 22, 141, 5.4, 8.6, "House_Brick", "House_Slate")
        shed(x, 168, x + 22, 179, 5.4, 8.6, "House_Brick", "House_Slate")
    flats(m, "House_Brick", "Flat_Roof", 30, 300, 60, 24, y - 0.4, 9, 0.2)
    # Rows of trees along the motorway and the roads, and a wooded hill in the south.
    for a, b, count in (((-196, -150), (-230, 90), 30), ((-170, -96), (-148, 110), 22), ((-60, -215), (30, -290), 16), ((84, -165), (100, -215), 8), ((-30, -196), (40, -150), 12), ((180, -150), (186, -60), 9), ((-120, 110), (-96, 220), 12), ((-250, 150), (-300, 420), 24)):
        for f in np.linspace(0, 1, max(3, count // 2) if low else count):
            x, z = np.add(a, np.subtract(b, a) * f) + rng.uniform(-4, 4, 2)
            m.tree(x, z, y, rng.uniform(7, 12), rng)
    for _ in range(30 if low else 90):
        t, r = rng.uniform(0, 2 * math.pi), rng.uniform(330, 480)
        m.tree(math.cos(t) * r, math.sin(t) * r, y, rng.uniform(9, 15), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-50.0, -38.9), (50.0, -38.9)])
    pitch_boards(m, "Right", [(56.6, -32.0), (56.6, 32.0)])
    pitch_boards(m, "Left", [(-58.6, 32.0), (-58.6, -32.0)])
    pitch_boards(m, "Near", [(50.0, 39.4), (17.5, 39.4)])
    pitch_boards(m, "Near_Left", [(-17.5, 39.4), (-50.0, 39.4)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    west_roof(m, low)
    north_roof(m, low)
    south_roof(m, low)
    corner_roofs(m, low)
    east_roof(m, low)
    east_back(m, low)
    north_back(m, low)
    west_back(m, low)
    south_back(m, low)
    screens(m)
    outworks(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "Elland Road",
    "aliases": ["Elland Road Stadium"],
    "clearance": {"clearance_x": 20.0, "clearance_z": 13.0},
    "capacity": 37645,
    "nameless": True,
    "cameras": {
        "stadium_pan": {"orbit_radius": 36.0, "height_y": 15.0, "target_y": 12.0, "start_angle_deg": 40.0, "sweep_deg": 30.0},
        "crowd_home": {"pos": [-54.0, 4.0, 4.0], "aim": [-80.0, 7.0, 0.0]},
        "crowd_away": {"pos": [48.0, 9.0, 34.0], "aim": [55.0, 8.0, 58.0]},
    },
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
        {"material": "Glass_Exec_Box", "day": 0.25, "night": 1.0},
        {"material": "Glass_Dark", "day": 0.05, "night": 0.9},
        {"material": "Glass_Pale", "day": 0.0, "night": 0.35},
        {"material": "Windows_High", "day": 0.55, "night": 0.0},
        {"material": "Strip_Windows", "day": 0.0, "night": 0.6},
        {"material": "Street_Front", "day": 0.05, "night": 0.9},
    ],
    "no_shadow_cast": ["Roof_Under", "Roof_Clear", "Floodlight_Emissive", "Lamp_Case", "Rail", "Glass_Exec_Box", "Glass_Dark", "Glass_Pale", "Windows_High", "Strip_Windows", bundle.SITE],
    "estate": {"street": STREET, "well": [74.0, 54.0], "hide": [bundle.SITE]},
    "floodlights": [[-46.0, 42.0, 72.0], [52.0, 42.0, 72.0], [-36.0, 29.0, -43.0], [36.0, 29.0, -43.0]],
}


def stained() -> Image.Image:
    """Old pale roof sheets: fine ribs, seams across them, and streaks that run down."""
    v = np.full((256, 256), 0.93)
    v *= 0.86 + textures.noise((256, 256), 4, 3) * 0.2
    streak = textures.noise((256, 256), 24, 9).mean(0)
    v *= 0.9 + (streak - streak.min()) / max(1e-6, np.ptp(streak)) * 0.12
    v[:, ::8] *= 0.94
    for y in range(0, 256, 64):
        v[y : y + 2] *= 0.8
    return textures.grey(v)


def panels() -> Image.Image:
    """Flat wall panels with thin joints."""
    v = np.full((128, 256), 0.95) * (0.97 + textures.noise((128, 256), 3, 15) * 0.05)
    v[::32] *= 0.86
    v[:, ::64] *= 0.88
    return textures.grey(v)


def box_windows(lit=False) -> Image.Image:
    """A long strip of dark glass with slim posts."""
    im = Image.new("RGB", (256, 48), (0, 0, 0) if lit else (34, 40, 48))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(6)
    for c in range(8):
        k = rng.uniform(0.25, 1.0)
        pane = tuple(int(v * k) for v in (240, 214, 164)) if lit else (48 + c % 3 * 8, 58 + c % 2 * 6, 68)
        d.rectangle((c * 32 + 2, 5, c * 32 + 29, 42), fill=pane)
    return im


def pale_panes(lit=False) -> Image.Image:
    """Cloudy glass in a light grid."""
    im = Image.new("RGB", (128, 128), (0, 0, 0) if lit else (206, 214, 218))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(8)
    for r in range(4):
        for c in range(4):
            k = rng.uniform(0.5, 1.0)
            pane = tuple(int(v * k * 0.6) for v in (236, 220, 180)) if lit else tuple(int(v * (0.85 + k * 0.15)) for v in (152, 172, 184))
            d.rectangle((c * 32 + 2, r * 32 + 2, c * 32 + 29, r * 32 + 29), fill=pane)
    return im


def strip_windows(lit=False) -> Image.Image:
    """White-framed windows, four to a bay."""
    im = Image.new("RGB", (256, 96), (0, 0, 0) if lit else (226, 224, 216))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(31)
    for c in range(4):
        k = rng.uniform(0.1, 0.9)
        pane = tuple(int(v * k) for v in (228, 204, 156)) if lit else (66, 74, 84)
        d.rectangle((c * 64 + 5, 8, c * 64 + 58, 86), fill=pane)
        if not lit:
            d.line((c * 64 + 5, 34, c * 64 + 58, 34), fill=(226, 224, 216), width=4)
    return im


def street_front(lit=False) -> Image.Image:
    """Navy doors and panes along a pavement."""
    im = Image.new("RGB", (512, 112), (0, 0, 0) if lit else (26, 40, 84))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(5)
    for c in range(8):
        x = c * 64
        if c in (2, 5):
            if not lit:
                d.rectangle((x + 8, 14, x + 56, 110), fill=(18, 28, 62))
            continue
        k = rng.uniform(0.35, 1.0)
        for i in range(2):
            pane = tuple(int(v * k) for v in (230, 214, 180)) if lit else (82, 92, 106)
            d.rectangle((x + 6 + i * 28, 22, x + 30 + i * 28, 100), fill=pane)
    return im


def shed_front() -> Image.Image:
    """Ribbed sheets over brick, with a few wide doors."""
    im = Image.new("RGB", (256, 128), (176, 180, 182))
    d = ImageDraw.Draw(im)
    for x in range(0, 256, 8):
        d.line((x, 0, x, 80), fill=(160, 164, 168))
    d.rectangle((0, 80, 256, 128), fill=(146, 98, 78))
    for x, c in ((20, (70, 84, 110)), (150, (96, 100, 104))):
        d.rectangle((x, 62, x + 40, 128), fill=c)
    for x in (80, 104, 208, 230):
        d.rectangle((x, 88, x + 16, 106), fill=(60, 68, 78))
    return im


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "seats_faded": textures.seat_mix(0.3, 7, other=(0.55, 0.6, 0.72)),
        "stained": stained(),
        "panels": panels(),
        "box_windows": box_windows(),
        "box_windows_lit": box_windows(True),
        "pale_panes": pale_panes(),
        "pale_panes_lit": pale_panes(True),
        "strip_windows": strip_windows(),
        "strip_windows_lit": strip_windows(True),
        "street_front": street_front(),
        "street_front_lit": street_front(True),
        "shed_front": shed_front(),
        "brick_front": textures.windows(5, 3, wall=(146, 92, 72), pane=(58, 64, 72), frame=(232, 226, 214)),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="elland-road", half=(52.5, 34.0), meta=META, played=[(104.0, 66.0), (105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
