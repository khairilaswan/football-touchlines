#!/usr/bin/env python3
"""Builds the Tottenham Hotspur Stadium bundle: `python3 tools/stadiums/tottenham-hotspur-stadium/build.py`.

The north London ground that opened in 2019: three and four tiers round three sides, one steep bank
of 17,500 seats behind the south goal, an oval roof hung from 54 spokes, and a skin of grey panels that
swoops up over a tall glass front. The outlines come from the architects' published plans, sections and
elevations. Depths and heights of the stands were measured in photos, which were only looked at. The
cameras sit in the west, so the far side of the TV picture is the east, the left end is north and the
right end is the south stand.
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
from groundkit.oval import apron, flats, shell  # noqa: E402
from groundkit.stands import WAY_OUT, Block, Crowd, Ring, Way, back, band, flank, pitch_boards, players_way_out, rake, screen, tier, underlay, way_in, way_out  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Navy": {**SEATED, "colour": "#1b2139"},
    "Aisle_Pale": {"map": "aisle_plain", "rough": 0.85, "colour": "#b9b5a8", "tile": 1.0},
    "Parapet": {"map": "concrete", "rough": 0.8, "colour": "#c9c6bd", "tile": 6.0},
    "Panel_Navy": {"rough": 0.55, "colour": "#1c2a52"},
    "Lounge_Glass": {"map": "lounge", "rough": 0.15, "metal": 0.1, "glow": "#ffffff", "glow_map": "lounge_lit", "tile": (12.0, 2.4)},
    "Back_Wall": {"map": "concrete", "rough": 0.75, "colour": "#9d9fa3", "tile": 9.0},
    "Back_Dark": {"rough": 0.8, "colour": "#34383f"},
    "Soffit": {"map": "cassettes", "rough": 0.7, "metal": 0.1, "colour": "#6f747e", "glow": "#dfe8f6", "glow_map": "cassettes_lit", "tile": (12.0, 9.0)},
    "Roof_Sheet": {"map": "ribbed", "rough": 0.7, "metal": 0.15, "colour": "#86878b", "tile": 13.0},
    "Roof_Seam": {"rough": 0.7, "colour": "#4c4e53"},
    "Roof_Glass": {"map": "framed_panels", "rough": 0.12, "metal": 0.2, "colour": "#8fb0b2", "alpha": 0.42, "tile": 6.0},
    "Tube_Pale": {"rough": 0.4, "metal": 0.25, "colour": "#c6cace"},
    "Cable": {"rough": 0.5, "metal": 0.5, "colour": "#8a9096"},
    "Lamp_Case": {"rough": 0.6, "metal": 0.3, "colour": "#3b3f45"},
    "Rail": {"rough": 0.4, "metal": 0.25, "colour": "#c6cace"},
    "Horn": {"rough": 0.6, "colour": "#d7d9da"},
    "Skyline_Blue": {"map": "checks_blue", "rough": 0.6, "colour": "#2b4c96", "tile": (16.0, 8.0)},
    "Skyline_Glass": {"map": "checks_teal", "rough": 0.15, "metal": 0.1, "colour": "#a9d3cd", "glow": "#7fc8bd", "glow_map": "checks_teal", "tile": (18.0, 3.0)},
    "Skin_Panels": {"map": "mosaic", "rough": 0.5, "metal": 0.3, "colour": "#d4d6d8", "tile": (30.0, 22.0)},
    "Skin_Edge": {"map": "mosaic", "rough": 0.45, "metal": 0.25, "colour": "#f3f4f4", "tile": (30.0, 40.0)},
    "Skin_Eaves": {"map": "seams", "rough": 0.32, "metal": 0.55, "colour": "#d3d7da", "tile": (8.0, 40.0)},
    "Skin_Glass": {"map": "curtain_wall", "rough": 0.12, "metal": 0.25, "colour": "#7fa9a6", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (9.6, 11.0)},
    "Skin_Clear": {"map": "mullions", "rough": 0.1, "metal": 0.2, "colour": "#8cbcb8", "alpha": 0.5, "tile": (9.6, 11.0)},
    "Skin_Base": {"map": "concrete", "rough": 0.7, "colour": "#e4e4e0", "tile": 8.0},
    "Skin_Navy": {"rough": 0.5, "colour": "#1b2a55"},
    "Skin_Dark": {"rough": 0.45, "colour": "#24272d"},
    "Atrium": {"map": "floors", "rough": 0.8, "colour": "#aab4b6", "glow": "#4a4438", "tile": (26.0, 34.0)},
    "Plaza": {"map": "paving", "rough": 0.9, "colour": "#989896", "tile": 10.0},
    "Street": {"map": "tarmac", "rough": 0.95, "colour": "#606164", "tile": 14.0},
    "Pavement": {"map": "paving", "rough": 0.9, "colour": "#94918a", "tile": 7.0},
    "Road_Line": {"rough": 0.9, "colour": "#dddcd6"},
    "Lantern": {"map": "ribbed", "rough": 0.6, "colour": "#c9ccd0", "tile": 5.0},
    "Turf_Cage": {"map": "grass", "rough": 0.95, "colour": "#3d8a3a", "tile": 8.0},
    "Wall_Navy": {"rough": 0.7, "colour": "#1e2b55"},
    "House_Brick": {"map": "brick_front", "rough": 0.9, "tile": (11.0, 9.0)},
    "House_Pale": {"map": "pale_front", "rough": 0.9, "tile": (11.0, 9.0)},
    "House_Roof": {"map": "slates", "rough": 0.85, "colour": "#7a6a62", "tile": 5.0},
    "Tower_Teal": {"map": "tower_front", "rough": 0.5, "metal": 0.1, "colour": "#a9bdc2", "tile": (14.0, 14.0)},
    "Tower_Brick": {"map": "brick_front", "rough": 0.9, "colour": "#e3d2c0", "tile": (13.0, 12.0)},
    "Flat_Roof": {"map": "tarmac", "rough": 0.9, "colour": "#a7a8a8", "tile": 12.0},
    "Shed_Roof": {"map": "ribbed", "rough": 0.7, "colour": "#9fb0a6", "tile": 14.0},
}

STREET = -0.4  # above the pitch
PODIUM = 6.0  # the raised square round the south end

# --------------------------------------------------------------------------
# The front of the stands: straight sides, wide bends in the north, tight ones where the south stand begins.
NEAR, FAR, NORTH, SOUTH = 41.8, -41.7, -60.3, 57.9
BEND_N, BEND_S = 13.0, 5.6


def front_line():
    p, n = [], []

    def bend(cx, cz, r, t0, t1, count):
        for t in np.linspace(t0, t1, count + 1):
            p.append((cx - math.sin(t) * r, cz + math.cos(t) * r))
            n.append((-math.sin(t), math.cos(t)))

    q = math.pi / 2
    p.append((0.0, NEAR))
    n.append((0.0, 1.0))
    bend(NORTH + BEND_N, NEAR - BEND_N, BEND_N, 0, q, 9)
    bend(NORTH + BEND_N, FAR + BEND_N, BEND_N, q, 2 * q, 9)
    bend(SOUTH - BEND_S, FAR + BEND_S, BEND_S, 2 * q, 3 * q, 9)
    bend(SOUTH - BEND_S, NEAR - BEND_S, BEND_S, 3 * q, 4 * q, 9)
    p.append((0.0, NEAR))
    n.append((0.0, 1.0))
    return Ring(p, n)


FRONT = front_line()
L = FRONT.length
K = FRONT.k
NW0, NW1, NE0, NE1, SE0, SE1, SW0, SW1 = (float(K[i]) for i in (1, 10, 11, 20, 21, 30, 31, 40))
# Three sides share their tiers, from the end of the near side round the north to the end of the far side.
U0, U1 = SW1 - L, SE0
near = lambda x: -x
far = lambda x: NE1 + (x - (NORTH + BEND_N))
north = lambda z: NW1 + (NEAR - BEND_N - z)
south = lambda z: SE1 + (z - (FAR + BEND_S))


def p3(s, d, y):
    x, z = FRONT.at(s, d)
    return (float(x), float(y), float(z))


# --------------------------------------------------------------------------
# The outline of the skin on the ninth floor, every ten degrees from the middle of the south end.
SKIN_AT = [127.7, 127.1, 127.3, 123.6, 118.1, 112.9, 107.1, 105.8, 103.8, 103.2, 104.3, 107.1, 109.1, 113.6, 116.2, 117.9, 116.3, 115.4, 115.5]


def smooth_turn(values):
    """A smooth value for every angle, from readings every ten degrees of one half."""
    v = np.array([*values, *values[-2:0:-1]], float)
    f = np.fft.rfft(v)
    f[13:] = 0
    return lambda t: float((f[0].real + 2 * sum((f[k] * np.exp(1j * k * t)).real for k in range(1, 13))) / len(v))


skin_radius = smooth_turn(SKIN_AT)


def skin(turn, y):
    """A point on the skin. `turn` runs from the main stand leftwards. The south front leans out over the square."""
    x, z = -math.sin(turn), math.cos(turn)
    r = skin_radius(math.atan2(z, x))
    w = np.clip((x - 0.45) / 0.4, 0, 1)
    w = w * w * (3 - 2 * w)
    r += w * float(np.interp(y, [6, 14, 30, 41, 46], [-6.5, -6, 0, 3, 3.4]))
    return np.array([x * r, y, z * r])


def wall_line():
    """What ends the top rows: the wall behind the long sides, the skin elsewhere, and two slanted walls in the south corners."""
    out = []
    for t in np.linspace(0, 2 * math.pi, 361):
        x, z = -math.sin(t), math.cos(t)
        r = skin_radius(math.atan2(z, x))
        r -= 6.6 if x > 0.45 else 5.4
        r = min(r, 91.2 / max(abs(z), 1e-6))
        out.append((x * r, z * r))
    out = np.array(out)
    # The slanted walls run from the ends of the long sides to the curve behind the south stand.
    line = np.array([(x, z) for x, z in out if x <= 52.9 or abs(z) <= 65.5 + (x - 52.9) * 0.3])
    done = []
    for a, b in zip(line[:-1], line[1:]):
        done.append(a)
        if np.linalg.norm(b - a) > 8:
            s = math.copysign(1, a[1])
            pair = [(52.9, s * z) for z in (88.4, 82.0, 76.0, 70.5, 65.5)] + [(62.3, s * 68.3), (71.8, s * 71.2), (81.2, s * 74.0)]
            done += pair if a[0] < b[0] else pair[::-1]
    done.append(line[-1])
    return np.array(done)


WALL = wall_line()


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
# Rows. The three-sided bowl first, then the south stand.
LOWER = rake(23, 0.8, 0.95, 0.2, 0.33, d0=0.5)
MID_SIDE = rake(6, 0.8, 9.85, 0.38, 0.44, d0=19.8)
THIRD = rake(3, 0.8, 14.75, 0.4, 0.42, d0=22.7)
MID_NORTH = rake(10, 0.8, 9.95, 0.55, 0.62, d0=19.8)
UPPER = rake(31, 0.8, 18.8, 0.44, 0.576, d0=24.2)
S_LOWER = rake(24, 0.8, 1.0, 0.26, 0.37, d0=0.5)
S_UPPER = rake(51, 0.8, 9.6, 0.46, 0.555, d0=22.7)
RIM = 23.6  # the front of the upper tier, all the way round the three sides

HALF = 0.55  # half an aisle
S_END = 51.3  # the long sides stop here


def bays(edges, sections, first=None, last=None, away=lambda x, z: 0):
    """Seats between aisles. The outer two edges are walls."""
    out = []
    for i, (a, b) in enumerate(zip(edges[:-1], edges[1:])):
        lo = (lambda d, a=a: a) if i == 0 else (lambda d, a=a: a + HALF / FRONT.stretch(a + 1e-3, d))
        hi = (lambda d, b=b: b) if i == len(edges) - 2 else (lambda d, b=b: b - HALF / FRONT.stretch(b - 1e-3, d))
        x, z = FRONT.at((a + b) / 2, 10)
        out.append(Block(lo, hi, sections[i % len(sections)], away(x, z)))
    return out


def clipped(blocks):
    """The rows at the top stop at the wall behind them, which comes closest in the corners."""
    sides = []
    for b in blocks:
        places = np.linspace(b.side("a", 30), b.side("b", 30), 13)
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
    # An aisle climbs as far as the rows on either side of it.
    whole = lambda i, which, d: i < len(blocks) and abs(sides[i](which, d) - blocks[i].side(which, d)) < 0.1 and sides[i]("b", d) - sides[i]("a", d) > 0.2
    climbs = lambda i: lambda d: whole(i, "b", d) or whole(i + 1, "a", d)
    return [Block(lambda d, f=f: f("a", d), lambda d, f=f: f("b", d), b.section, b.away, steps=climbs(i)) for i, (b, f) in enumerate(zip(blocks, sides))]


bend_at = lambda s0, s1, degrees: s0 + (s1 - s0) * degrees / 90
SIDE_X = [-38.0, -22.8, -7.6, 7.6, 22.8, 38.0]
NORTH_Z = [21.9, 7.3, -7.3, -21.9]
LOW_AISLES = [*(near(x) for x in SIDE_X[::-1]), bend_at(NW0, NW1, 12), bend_at(NW0, NW1, 42), bend_at(NW0, NW1, 74), *(north(z) for z in NORTH_Z)]
LOW_AISLES += [bend_at(NE0, NE1, 16), bend_at(NE0, NE1, 48), bend_at(NE0, NE1, 78), *(far(x) for x in SIDE_X)]
S_AISLES = [bend_at(SE0, SE1, 20), bend_at(SE0, SE1, 42), bend_at(SE0, SE1, 66), *(south(z) for z in (-30.6, -15.3, 0, 15.3, 30.6))]
S_AISLES += [bend_at(SW0, SW1, 24), bend_at(SW0, SW1, 48), bend_at(SW0, SW1, 70)]
SECTIONS = 20


def visitors(x, z):
    """Visiting fans have the lower tier in the north-east corner, and more of it round both bends for a cup."""
    if x < -44 and z < -8:
        return 0x10
    return 0x20 if (x < -50 and z < 22) or (x < -14 and z < -40) else 0


GAP = [(U0, -WAY_OUT), (WAY_OUT, U1)]


def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    apron(m, "Verge", [[FRONT.at(s, -3.4) for s in K], [FRONT.at(s, 0.1) for s in K]], -0.06)
    lower_tier(m, crowd, low)
    south_stand(m, crowd, low)
    middle(m, crowd, low)
    upper_tier(m, crowd, low)
    ends(m, low)
    backs(m, low)


def lower_tier(m: Mesh, crowd: Crowd, low: bool):
    for a, b in GAP:
        band(m, FRONT, a, b, 0, -0.1, 0, 1.15, "Parapet", shade=0.9)
        band(m, FRONT, a, b, 0, 1.15, 0.2, 1.15, "Parapet")
        band(m, FRONT, a, b, 0.2, 1.15, 0.2, 0.9, "Parapet", shade=0.7)
        band(m, FRONT, a, b, 0.2, LOWER[0].y, LOWER[0].d, LOWER[0].y, "Concrete_Step", shade=0.8)
    out = way_out(FRONT, LOWER)
    ways = [Way(s, 1.75, 15, 19) for s in LOW_AISLES]
    edges = [U0, *LOW_AISLES, U1]
    blocks = bays(edges, range(SECTIONS), away=visitors)
    ao = lambda k: 1.0 - 0.3 * max(0.0, k - 0.6) / 0.4
    tier(m, FRONT, LOWER, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Pale", ways=[*ways, *out], ao=ao, low=low, pitch=0.58)
    if low:
        for a, b in GAP:
            underlay(m, FRONT, a, b, LOWER[: out[0].last + 1])
        underlay(m, FRONT, U0, U1, LOWER[out[0].last + 1 :])
    players_way_out(m, FRONT, LOWER, 8.3, "Parapet", low=low)
    for w in ways:
        way_in(m, FRONT, LOWER, w, frame="Parapet", high=2.1, parapet=0.55)
    # The walk behind the last row, with lit bars under the next tier.
    d, y = back(LOWER)
    band(m, FRONT, U0, U1, d, y, d, y + 0.85, "Parapet", shade=0.95)
    band(m, FRONT, U0, U1, d, y + 0.85, d + 0.2, y + 0.85, "Parapet")
    band(m, FRONT, U0, U1, d + 0.2, y + 0.3, 22.4, y + 0.3, "Concrete_Dark", shade=0.6)
    band(m, FRONT, U0, U1, 22.4, y + 0.3, 22.4, 9.0, "Lounge_Glass", shade=0.9)


def ledge(m: Mesh, a, b, d, y, deep, low, node="Hook_LED_Ribbon", repeat=1.0):
    """The front of a tier: a ribbon of lights over a dark underside, and a clear rail."""
    m.at("Bowl_Structure")
    band(m, FRONT, a, b, d, y, deep, y, "Back_Dark", shade=0.7)
    band(m, FRONT, a, b, d, y + 0.95, d + 0.3, y + 0.95, "Parapet", shade=0.9)
    band(m, FRONT, a, b, d, y, d, y + 0.95, "Back_Dark")
    m.at(node)
    band(m, FRONT, a, b, d - 0.05, y + 0.06, d - 0.05, y + 0.89, "LED_Perimeter", uv=repeat)
    m.at("Bowl_Structure")
    if low:
        return
    s = np.array(FRONT.cuts(a, b))
    for u, v in zip(s[:-1], s[1:]):
        m.beam("Tube_Pale", p3(u, d + 0.1, y + 1.35), p3(v, d + 0.1, y + 1.35), 0.03, 3)


CORNER = (45.5, 49.4)  # the pale block between the four decks of a side and the three of the north end


def middle(m: Mesh, crowd: Crowd, low: bool):
    """The tiers between the lounges: two short ones along the sides, a deeper one behind the north goal."""
    first, second = 9.0, 13.85
    ledge(m, U0, U1, 19.3, first, 22.6, low, repeat=30.0)
    c0, c1 = CORNER
    n0, n1 = c1, NE1 - (c1 - NW0)
    for a, b, aisles in ((U0, c0, [near(x) for x in SIDE_X[::-1]]), (NE1 - (c0 - NW0), U1, [far(x) for x in SIDE_X])):
        blocks = bays([a, *aisles, b], range(4, 11) if a < 0 else range(14, 21))
        blocks = [Block(k.a, k.b, k.section % SECTIONS, 0) for k in blocks]
        tier(m, FRONT, MID_SIDE, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Pale", index=1, ao=lambda k: 0.85 - 0.35 * k, low=low, pitch=0.58)
        d, y = back(MID_SIDE)
        band(m, FRONT, a, b, d, y, d, y + 0.5, "Parapet", shade=0.6)
        band(m, FRONT, a, b, d, y + 0.4, 27.0, y + 0.4, "Concrete_Dark", shade=0.5)
        band(m, FRONT, a, b, 27.0, y + 0.4, 27.0, second, "Lounge_Glass", shade=0.9)
        ledge(m, a, b, 22.2, second, 27.2, low, "Hook_LED_Ribbon_2", 10.0)
        tier(m, FRONT, THIRD, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Pale", index=1, ao=lambda k: 0.75 - 0.25 * k, low=low, pitch=0.58, row0=6)
        d, y = back(THIRD)
        band(m, FRONT, a, b, d, y, d, y + 0.5, "Parapet", shade=0.55)
        band(m, FRONT, a, b, d, y + 0.4, 28.4, y + 0.4, "Concrete_Dark", shade=0.5)
        band(m, FRONT, a, b, 28.4, y + 0.4, 28.4, 17.6, "Lounge_Glass", shade=0.9)
        if low:
            underlay(m, FRONT, a, b, MID_SIDE)
            underlay(m, FRONT, a, b, THIRD)
    aisles = [s for s in LOW_AISLES if n0 + 2 < s < n1 - 2]
    blocks = bays([n0, *aisles, n1], range(9, 18))
    tier(m, FRONT, MID_NORTH, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Pale", index=1, ao=lambda k: 0.88 - 0.4 * k, low=low, pitch=0.58)
    if low:
        underlay(m, FRONT, n0, n1, MID_NORTH)
    d, y = back(MID_NORTH)
    band(m, FRONT, n0, n1, d, y, d, y + 0.35, "Parapet", shade=0.5)
    band(m, FRONT, n0, n1, d, y + 0.3, 30.5, y + 0.3, "Concrete_Dark", shade=0.45)
    band(m, FRONT, n0, n1, 30.5, y + 0.3, 30.5, 17.6, "Lounge_Glass", shade=0.9)
    # The pale blocks in the corners, with a glass room on top and a raking wall down to the seats.
    for a, b in ((c0, c1), (n1, NE1 - (c0 - NW0))):
        inner = b if a == c0 else a
        for s in (a, b):
            m.quad("Parapet", p3(s, 19.4, 9.3), p3(s, 30.4, 9.3), p3(s, 30.4, 17.6), p3(s, 19.4, 13.9 if s != inner else 11.2), shade=0.85)
        band(m, FRONT, a, b, 19.4, 9.95, 24.4, 12.7, "Seats_Navy" if low else "Concrete_Step", shade=0.6)
        band(m, FRONT, a, b, 23.4, 12.0, 23.4, 14.6, "Parapet", shade=0.9)
        band(m, FRONT, a, b, 23.4, 14.6, 23.4, 17.6, "Lounge_Glass", shade=0.85)


GANTRY = Way(near(-17.5), 11.5, 0, 3)
PLATFORMS = [bend_at(NW0, NW1, 28), bend_at(NW0, NW1, 60), bend_at(NE0, NE1, 30), bend_at(NE0, NE1, 62)]


def upper_tier(m: Mesh, crowd: Crowd, low: bool):
    y = 17.6
    ledge(m, U0, U1, RIM, y, 30.6, low, "Hook_LED_Ribbon_3", 30.0)
    band(m, FRONT, U0, U1, RIM + 0.3, y + 0.95, UPPER[0].d, UPPER[0].y, "Concrete_Step", shade=0.8)
    decks = [Way(s, 3.1, 0, 4) for s in PLATFORMS]
    ways = [Way(s, 1.7, 9, 13) for s in LOW_AISLES]
    blocks = clipped(bays([U0, *LOW_AISLES, U1], range(SECTIONS)))
    tier(m, FRONT, UPPER, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Pale", ways=[*ways, *decks, GANTRY], index=1, ao=lambda k: 0.95 - 0.35 * k, low=low, pitch=0.58, row0=10)
    if low:
        band(m, FRONT, U0, U1, UPPER[0].d, UPPER[0].y - 0.7, 41.0, UPPER[21].y - 0.6, "Concrete_Dark", shade=0.6)
    for w in ways:
        way_in(m, FRONT, UPPER, w, frame="Parapet", shade=0.9, high=2.2, parapet=0.4)
    gantry(m, low)
    for w in decks:
        d0, d1 = UPPER[0].d, UPPER[4].d + 0.8
        a, b = w.sides(FRONT, d0)
        band(m, FRONT, a, b, d0, UPPER[0].y, d1, UPPER[0].y, "Parapet", shade=0.75)
        band(m, FRONT, a, b, d1, UPPER[0].y, d1, UPPER[4].y + 0.75, "Panel_Navy")
        for s in (a, b):
            m.quad("Parapet", p3(s, d0, UPPER[0].y), p3(s, d1, UPPER[0].y), p3(s, d1, UPPER[4].y + 0.75), p3(s, d0, UPPER[0].y + 0.9), shade=0.8)


def gantry(m: Mesh, low: bool):
    """The platform for the television cameras, at the front of the upper tier in the main stand."""
    d0, d1, y = UPPER[0].d - 0.25, UPPER[3].d + 0.8, UPPER[0].y
    a, b = GANTRY.sides(FRONT, d0)
    band(m, FRONT, a, b, d0, y, d1, y, "Back_Dark", shade=0.9)
    band(m, FRONT, a, b, d1, y, d1, UPPER[3].y + 1.2, "Back_Dark")
    band(m, FRONT, a, b, d1, UPPER[3].y + 1.2, d1 + 0.2, UPPER[3].y + 1.2, "Parapet")
    for s in (a, b):
        m.quad("Parapet", p3(s, d0, y), p3(s, d1, y), p3(s, d1, UPPER[3].y + 1.2), p3(s, d0, y + 1.0), shade=0.9)
    for f in np.linspace(0.08, 0.92, 4 if low else 8):
        x, _, z = p3(a + (b - a) * f, d0 + 0.8, y)
        m.box("Lamp_Case", (x - 0.22, y + 1.1, z - 0.45), (x + 0.22, y + 1.55, z + 0.4))
        m.beam("Lamp_Case", (x, y, z), (x, y + 1.1, z), 0.09, 4)


def south_stand(m: Mesh, crowd: Crowd, low: bool):
    """One bank of seats from the pitch to the roof, with a walk across it."""
    a, b = U1, U0 + L
    band(m, FRONT, a, b, 0, -0.1, 0, 1.15, "Parapet", shade=0.9)
    band(m, FRONT, a, b, 0, 1.15, 0.2, 1.15, "Parapet")
    band(m, FRONT, a, b, 0.2, 1.15, 0.2, 0.9, "Parapet", shade=0.7)
    band(m, FRONT, a, b, 0.2, S_LOWER[0].y, S_LOWER[0].d, S_LOWER[0].y, "Concrete_Step", shade=0.8)
    edges = [a + 0.25, *S_AISLES, b - 0.25]
    sections = range(SECTIONS, SECTIONS + len(edges) - 1)
    tier(m, FRONT, S_LOWER, bays(edges, sections), crowd, seat="Seats_Navy", aisle="Aisle_Pale", ao=lambda k: 1.0 - 0.06 * k, low=low, pitch=0.58)
    d, y = back(S_LOWER)
    band(m, FRONT, a, b, d, y, S_UPPER[0].d - 0.2, y, "Concrete_Light", shade=0.8)
    f = S_UPPER[0].d - 0.2
    ways = [Way(s, 1.9, 0, 3) for s in S_AISLES]
    s = a
    for w in sorted(ways, key=lambda w: w.s):
        w0, w1 = w.sides(FRONT, f)
        band(m, FRONT, s, w0, f, y, f, S_UPPER[0].y + 0.45, "Parapet")
        band(m, FRONT, s, w0, f, S_UPPER[0].y + 0.45, f + 0.2, S_UPPER[0].y + 0.45, "Parapet", shade=1.05)
        band(m, FRONT, w0, w1, f, y, S_UPPER[0].d, S_UPPER[0].y - 0.05, "Aisle_Pale", shade=0.8)
        s = w1
    band(m, FRONT, s, b, f, y, f, S_UPPER[0].y + 0.45, "Parapet")
    band(m, FRONT, s, b, f, S_UPPER[0].y + 0.45, f + 0.2, S_UPPER[0].y + 0.45, "Parapet", shade=1.05)
    high = [Way(s, 1.6, 21, 24) for s in S_AISLES[3:8]] + [Way(s, 1.6, 15, 18) for s in (*S_AISLES[1:3], *S_AISLES[8:10])]
    blocks = clipped(bays(edges, sections))
    tier(m, FRONT, S_UPPER, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Pale", ways=[*ways, *high], ao=lambda k: 0.97 - 0.3 * k * k, low=low, pitch=0.58, row0=len(S_LOWER))
    if low:
        underlay(m, FRONT, a, b, S_LOWER)
        band(m, FRONT, a, b, S_UPPER[0].d, S_UPPER[0].y - 0.7, S_UPPER[24].d, S_UPPER[24].y - 0.7, "Concrete_Dark", shade=0.6)
        band(m, FRONT, SE1, SW0, S_UPPER[24].d, S_UPPER[24].y - 0.7, S_UPPER[48].d, S_UPPER[48].y - 0.7, "Concrete_Dark", shade=0.6)
    for w in [*ways, *high]:
        way_in(m, FRONT, S_UPPER, w, frame="Parapet", high=2.1, parapet=0.55)
    if not low:
        # Rails along the walk, and up the lower rows for the fans who stand.
        for d0, y0 in ((d + 0.1, y + 1.05), (f, S_UPPER[0].y + 1.0)):
            q = [p3(v, d0, y0) for v in np.linspace(a + 0.3, b - 0.3, 60)]
            for u, v in zip(q[:-1], q[1:]):
                m.beam("Tube_Pale", u, v, 0.03, 3)


def ends(m: Mesh, low: bool):
    """Where the long sides stop beside the south stand: raking walls, the floors of the lounges, and the fin at the top."""
    for s, z in ((U0, 1), (U1, -1)):
        x = SOUTH - BEND_S
        q = lambda points, name, shade=1.0, at=x: m.polygon(name, [(at, y, zz * z) for zz, y in points], shade=shade)
        # The broad raking wall between the lower rows, with a flat top.
        foot, top = (41.9, 1.6), (61.0, 9.4)
        for side in (-0.3, 0.3):
            q([(foot[0], -0.1), (61.0, -0.1), top, foot], "Parapet", 0.85, x + side)
        m.quad("Parapet", (x - 0.3, foot[1], foot[0] * z), (x + 0.3, foot[1], foot[0] * z), (x + 0.3, top[1], top[0] * z), (x - 0.3, top[1], top[0] * z))
        # The ends of the floors.
        q([(61.0, -0.1), (65.6, -0.1), (65.6, 17.5), (61.0, 9.4)], "Parapet", 0.8)
        q([(63.8, 9.0), (69.4, 9.0), (69.4, 14.0), (63.8, 14.0)], "Lounge_Glass", 0.9, x + 0.02)
        flank(m, FRONT, UPPER, s, "Parapet", y0=17.4, parapet=0.9, every=3)
        q([(65.4, -0.4), (91.2, -0.4), (91.2, 17.5), (65.4, 17.5)], "Back_Wall", 0.6)
        # The fin that rises over the front of the upper tier.
        for side in (-0.35, 0.35):
            q([(65.0, 17.4), (66.6, 17.4), (76.0, 25.4), (65.6, 25.4)], "Parapet", 1.0, x + side)
        m.quad("Parapet", (x - 0.35, 25.4, 65.6 * z), (x + 0.35, 25.4, 65.6 * z), (x + 0.35, 25.4, 76.0 * z), (x - 0.35, 25.4, 76.0 * z))
        m.quad("Parapet", (x - 0.35, 17.4, 65.0 * z), (x + 0.35, 17.4, 65.0 * z), (x + 0.35, 25.4, 65.6 * z), (x - 0.35, 25.4, 65.6 * z), shade=0.9)


def soffit_y(r):
    """The underside of the solid roof, by how far out it is between its inner edge (0) and the wall (1)."""
    return 44.0 - 4.4 * r


SPREAD = np.linspace(0, L, 1600, endpoint=False)
FRONTS = np.array([FRONT.at(v, 0) for v in SPREAD])
WAYS = np.array([FRONT.at(v, 1) for v in SPREAD]) - FRONTS


def behind(x, z):
    """How far behind the front line a place is."""
    q = np.array([x, z]) - FRONTS
    d = (q * WAYS).sum(1) / (WAYS**2).sum(1)
    off = np.where(d > 0, np.linalg.norm(q - WAYS * d[:, None], axis=1), 1e9)
    return float(d[int(np.argmin(off))])


def last_row(rows, d):
    """The height at the back of the last row that fits in `d` metres."""
    return next((r.y + r.rise for r in reversed(rows) if r.d + r.go <= d + 0.05), rows[0].y)


def backs(m: Mesh, low: bool):
    """The walls behind the last rows, up to the roof."""
    step = 2 if low else 1
    corner = lambda p: 52.5 < p[0] < 81.3 and abs(p[1]) > 65
    line = [WALL[0]]
    for p in WALL[1:]:
        if np.linalg.norm(p - line[-1]) > (5.0 if low else 2.4) or corner(p):
            line.append(p)
    line = np.array([*[p for p in line if p is line[0] or np.linalg.norm(p - WALL[0]) > 1.5], WALL[0]])
    out = line / np.linalg.norm(line, axis=1)[:, None]
    foot = np.array([last_row(UPPER if x < 52.8 else S_UPPER, behind(x, z)) if abs(x - 52.9) > 0.1 or abs(z) < 66 else 17.0 for x, z in line])
    at = lambda e, y: np.stack([line[:, 0] + out[:, 0] * e, np.broadcast_to(y, len(line)), line[:, 1] + out[:, 1] * e], 1)
    ours = line[:, 0] < 53
    end = np.nonzero(~ours | (abs(line[:, 0] - 52.9) < 0.1) & (abs(line[:, 1]) < 66))[0]
    runs = [np.arange(0, end[0] + 1), end, np.arange(end[-1], len(line))]
    # From the main stand round to the south stand on one side, and back on the other.
    for k in runs:
        pick = lambda e, y: at(e, y)[k]
        if k is end:
            arch = np.maximum(foot + 0.6, np.interp(abs(line[:, 1]), [0, 20, 40, 52, 66, 80], [38.4, 37.6, 34.6, 31.0, 23.5, 21.0]))
            m.grid("Parapet", [pick(0, foot - 3.4), pick(0, foot + 0.7)], shade=0.7)
            m.grid("Back_Dark", [pick(0.3, foot + 0.7), pick(0.3, arch)], shade=0.8)
            m.grid("Back_Wall", [pick(-0.4, arch), pick(-0.4, 42.4)], shade=np.array([[1.05], [1.2]]).repeat(len(k), 1))
            m.grid("Back_Wall", [pick(-0.4, arch), pick(0.4, arch)], shade=0.6)
        else:
            m.grid("Parapet", [pick(0, foot - 3.4), pick(0, foot + 0.9)], shade=0.75)
            m.grid("Back_Wall", [pick(0.2, foot + 0.9), pick(0.2, 41.6)], shade=np.array([[0.75], [0.95]]).repeat(len(k), 1))
    # The press and the control rooms look out under the roof on both long sides.
    for a, b in ((near(43), near(-36)), (far(-12), far(26))):
        v = np.linspace(a, b, 9 if low else 18)
        e = np.array([room(k) for k in v])
        row = lambda out, y: [p3(k, w - out, y) for k, w in zip(v, e)]
        m.grid("Lounge_Glass", [row(0.35, 34.9), row(0.35, 37.4)], shade=0.95)
        for y0, y1 in ((34.2, 34.9), (37.4, 37.9)):
            m.grid("Parapet", [row(0.75, y0), row(0.75, y1)])
            m.grid("Parapet", [row(0.75, y1 if y0 < 35 else y0), row(0.0, y1 if y0 < 35 else y0)], shade=0.8)
            m.grid("Parapet", [row(0.75, y0 if y0 < 35 else y1), row(0.0, y0 if y0 < 35 else y1)], shade=0.7)
    # Windows high in the north corners.
    for a, b in ((bend_at(NW0, NW1, 50), bend_at(NW0, NW1, 66)), (bend_at(NE0, NE1, 24), bend_at(NE0, NE1, 40))):
        e = min(room(a), room(b)) - 0.15
        band(m, FRONT, a, b, e, 34.2, e, 38.6, "Skin_Glass", shade=1.2)
    # Columns in the dark gap behind the south stand.
    for v in np.linspace(south(-44 + BEND_S), south(44 - BEND_S), 12)[::step]:
        e = room(v) - 0.6
        m.beam("Tube_Pale", p3(v, e, last_row(S_UPPER, e + 0.4)), p3(v, e, 40.5), 0.22, 6)
    # The floor between the walls and the skin, seen only from high above.
    turn = np.radians(np.linspace(330, 570, 49))
    inner = [np.array([-math.sin(t), math.cos(t)]) * (hit(np.zeros(2), np.array([-math.sin(t), math.cos(t)]), WALL) - 0.1) for t in turn]
    outer = [skin(t, 30)[[0, 2]] * 0.995 for t in turn]
    apron(m, "Concrete_Dark", [inner, outer], 33.5, shade=0.7)


# --------------------------------------------------------------------------
# The roof. 54 spokes: these are the ones of the far side, from the middle of the north end to the middle of the
# south end, where they start at the opening and where they reach the ring of the roof.
OPEN_AT = [(-58.6, -4.8), (-58.6, -14.3), (-57.7, -21.7), (-56.4, -27.1), (-55, -31.8), (-52.8, -35.6), (-49.2, -38.2), (-45.4, -39.9)]
OPEN_AT += [(-42, -40.5), (-33.6, -40.5), (-24.7, -40.5), (-15.9, -40.5), (-7.4, -40.5), (1.5, -40.5), (10.3, -40.5), (19.3, -40.5), (28.1, -40.5), (37.3, -40.4)]
OPEN_AT += [(45, -39.3), (50.3, -36.8), (54.2, -31.7), (56.4, -26.3), (57.2, -20.2), (57.5, -15.2), (57.6, -10.9), (57.7, -7.0), (57.7, -2.4)]
RING_AT = [(-108.9, -7.4), (-107.9, -21), (-105.8, -34.4), (-101.8, -46.7), (-95.6, -56.7), (-88.3, -65.7), (-79.6, -74.5), (-69.8, -82.6)]
RING_AT += [(-59.8, -87.3), (-48.7, -91.4), (-36.7, -94.7), (-23.6, -96.8), (-10.2, -98), (3.1, -98), (16.5, -96.5), (30.4, -94.7), (42.7, -91.4), (55, -87)]
RING_AT += [(66.6, -81.4), (77.4, -74.9), (87.4, -67.2), (95.9, -58.7), (104.4, -49.2), (111.3, -40.2), (117.2, -29.4), (120.6, -17.9), (122.1, -6.3)]
# How wide the ring of glass is on each spoke.
GLASS_AT = [11.1, 11.2, 11.4, 11.6, 11.9, 12.2, 12.6, 13.2, 14.0, 15.4, 16.6, 17.3, 17.4, 17.4, 17.0, 16.2, 15.2, 14.0, 13.0, 12.6, 13.4, 15.6, 18.2, 20.4, 22.2, 23.6, 24.4]
COUNT = 54


def spokes(values):
    """One value for each spoke of the far half, spread over all of them from the middle of the north end round the near side."""
    v = np.array(values, float)
    if v.ndim == 1:
        return np.concatenate([v, v[::-1]])
    # Round the near side first, so that the order runs with the front line reversed: north, near, south, far.
    return np.concatenate([v * [1, -1], v[::-1]])


OPEN, RING = spokes(OPEN_AT), spokes(RING_AT)
GLASS = spokes(GLASS_AT)
REACH = np.linalg.norm(RING - OPEN, axis=1)
OUT = (RING - OPEN) / REACH[:, None]
BACK_AT = np.array([hit(p, u, WALL) for p, u in zip(OPEN, OUT)])


def spoke(i, r, y):
    """A point `r` metres behind the opening along a spoke. Halves lie between two spokes."""
    j = math.floor(i)
    f = i - j
    a, b = (OPEN[k % COUNT] + OUT[k % COUNT] * r for k in (j, j + 1))
    p = a * (1 - f) + b * f
    return np.array([p[0], y, p[1]])


def lamp_place(i):
    """Where the ring of lamps hangs on a spoke, and how high."""
    x, z = OPEN[i % COUNT]
    deep = np.interp(x, [-58, -45, 0, 40, 57], [13.0, 12.0, 11.0, 13.0, 24.5])
    return deep, float(np.interp(x, [-58, -48, -30, 30, 48, 57], [32.5, 31.0, 28.6, 28.6, 31.0, 34.0]))


def side_of(i):
    """Which roof the bay between spokes `i` and `i + 1` belongs to."""
    x, z = (OUT[i % COUNT] + OUT[(i + 1) % COUNT]) / 2
    p = (RING[i % COUNT] + RING[(i + 1) % COUNT]) / 2
    if p[0] > 70:
        return "Right"
    if p[0] < -72:
        return "Left"
    return "Near" if p[1] > 0 else "Far"


# The edge of the opening, the outer edge of the glass, the inner edge of the sheets, and the ring.
TOP_OPEN, TOP_GLASS, TOP_SHEET, TOP_RING = 47.4, 45.2, 47.0, 45.3


def roof(m: Mesh, low: bool):
    for i in range(COUNT):
        j = (i + 1) % COUNT
        m.at(f"Cutaway_{side_of(i)}_Roof")
        g = lambda f: [spoke(k, GLASS[k] * f, TOP_OPEN + (TOP_GLASS - TOP_OPEN) * f) for k in (i, j)]
        o = lambda f: [spoke(k, GLASS[k] + (REACH[k] - GLASS[k]) * f, TOP_SHEET + (TOP_RING - TOP_SHEET) * f**1.5) for k in (i, j)]
        u = lambda f: [spoke(k, GLASS[k] + (BACK_AT[k] + 0.6 - GLASS[k]) * f, soffit_y(f)) for k in (i, j)]
        m.grid("Roof_Glass", [g(0), g(1)], shade=1.0)
        # The solid part: five sheets to a bay, dark seams on the spokes, and pale cassettes underneath.
        m.grid("Roof_Sheet", [o(f) for f in ((0, 0.5, 1) if low else (0, 0.25, 0.5, 0.75, 1))])
        wide = 0.35
        for f0, f1 in ((0, 0.5), (0.5, 1)):
            a, b = o(f0)[0], o(f1)[0]
            t = np.array([-OUT[i][1], 0, OUT[i][0]]) * wide
            m.quad("Roof_Seam", a - t + [0, 0.12, 0], a + t + [0, 0.12, 0], b + t + [0, 0.12, 0], b - t + [0, 0.12, 0])
        m.grid("Soffit", [u(f) for f in ((0, 1) if low else (0, 0.33, 0.66, 1))], shade=np.array([[1.1]] + [[1.0]] * (1 if low else 3)).repeat(2, 1))
        r, q = u(0), o(0)
        m.quad("Tube_Pale", r[0], r[1], q[1], q[0], shade=0.75)
        # The edge of the opening and the purlins of the glass.
        for f, w in ((0.0, 0.3), (0.5, 0.12)) if low else ((0.0, 0.3), (0.25, 0.1), (0.5, 0.12), (0.75, 0.1)):
            a, b = g(f)
            m.beam("Tube_Pale", a - [0, 0.3, 0], b - [0, 0.3, 0], w, 5 if f == 0 else 4)
        a, b = g(0)[0], g(1)[0]
        m.beam("Tube_Pale", a - [0, 0.25, 0], b - [0, 0.25, 0], 0.16, 4)
        lamps(m, i, low)
    skyline(m, low)
    skywalk(m, low)


def lamps(m: Mesh, i: int, low: bool):
    """A slim tube down from the glass, six lamps at its foot, and the cables that hold them out."""
    d, y = lamp_place(i)
    foot = spoke(i, d, y)
    head = spoke(i, GLASS[i] * 0.45, TOP_OPEN - 0.2)
    m.beam("Tube_Pale", foot, head, 0.17, 5)
    d1, y1 = lamp_place(i + 1)
    foot1 = spoke(i + 1, d1, y1)
    for lift in (0.0, 0.55):
        m.beam("Cable", foot + [0, lift, 0], foot1 + [0, lift, 0], 0.07, 4)
    m.beam("Cable", foot, spoke(i, BACK_AT[i] - 0.5, 39.6), 0.06, 3)
    if not low:
        m.beam("Tube_Pale", foot, spoke(i, GLASS[i], 44.0), 0.09, 4)
        m.beam("Cable", foot, spoke(i + 1, GLASS[(i + 1) % COUNT], 44.0), 0.045, 3)
        m.beam("Cable", foot1, spoke(i, GLASS[i], 44.0), 0.045, 3)
    # The lamps look down at the pitch.
    t = np.array([-OUT[i][1], 0, OUT[i][0]])
    n = np.array([OUT[i][0], 0, OUT[i][1]])
    for side in (-1, 1):
        for k in range(1 if low else 3):
            c = foot + t * side * 0.55 + [0, 0.9 + k * 0.85, 0] - n * 0.15
            w, h = (0.36, 0.33) if not low else (0.36, 1.2)
            if low:
                c = c + [0, 0.8, 0]
            up = np.array([0, h, 0]) + n * h * -0.45
            m.quad("Floodlight_Emissive", c - t * w - up, c + t * w - up, c + t * w + up, c - t * w + up)
            if not low:
                e = n * 0.5 + np.array([0, 0.12, 0])
                m.quad("Lamp_Case", c - t * w + up, c + t * w + up, c + t * w * 0.6 + e, c - t * w * 0.6 + e)
                m.quad("Lamp_Case", c - t * w - up, c - t * w + up, c - t * w * 0.6 + e, c - t * w * 0.6 + e - up * 0.4)
                m.quad("Lamp_Case", c + t * w - up, c + t * w + up, c + t * w * 0.6 + e, c + t * w * 0.6 + e - up * 0.4)
    if i % 3 == 1:
        # Round white loudspeakers under every third tube.
        c = foot - [0, 1.1, 0]
        a = c + n * 0.55
        m.beam("Horn", a, c - n * 0.5 - [0, 0.2, 0], 0.5, 6 if low else 10, r1=1.0)
        m.beam("Horn", c - n * 0.5 - [0, 0.2, 0], c - n * 0.45 - [0, 0.2, 0], 0.99, 6 if low else 10, r1=0.1, shade=0.55)


def skyline(m: Mesh, low: bool):
    """The lounge that hangs under the roof at the north end, all glass and blue panels, with bridges to the outer wall."""
    m.at("Cutaway_Left_Roof")
    z = np.linspace(-54, 54, 13 if low else 25)
    x = -71.0 + 26.0 * (abs(z) / 54) ** 2.2
    n = np.stack([np.gradient(z), -np.gradient(x)], 1)
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    line = lambda e, y: [(a - u * e, y, b - v * e) for a, b, (u, v) in zip(x, z, n)]
    m.grid("Skyline_Blue", [line(0, 35.4), line(0, 36.7)], shade=0.8)
    m.grid("Skyline_Glass", [line(0.25, 36.7), line(0.25, 39.9)])
    m.grid("Skyline_Blue", [line(0, 39.9), line(0.5, 45.2)], shade=1.1)
    for y in (36.7, 39.9):
        m.grid("Skyline_Blue", [line(0, y), line(0.3, y)], shade=0.8)
    m.grid("Back_Dark", [line(0, 35.4), line(11.0, 35.4)], shade=0.8)
    m.grid("Back_Wall", [line(11.0, 35.4), line(11.0, 43.2)], shade=0.7)
    for k in (0, -1):
        a, b = line(0, 35.4)[k], line(11.0, 35.4)[k]
        m.quad("Skyline_Blue", a, b, (b[0], 44, b[2]), (a[0], 44, a[2]), shade=0.7)
    for side in (-1, 1):
        a, b = np.array([-50.5, 57.0 * side]), np.array([-66.6, 86.7 * side])
        t = (b - a) / np.linalg.norm(b - a)
        w = np.array([-t[1], t[0]]) * 1.6
        plan = [a - w, a + w, b + w, b - w]
        m.block("Tube_Pale", plan, 35.6, 38.8, shade=0.9)


def skywalk(m: Mesh, low: bool):
    """Two railed paths over the south roof, down to a deck on the edge. Nothing stands on it here."""
    m.at("Cutaway_Right_Roof")
    top = lambda x: float(np.interp(x, [81, 122, 131], [48.6, 45.7, 45.4]))
    for side in (-1, 1):
        a, b = np.array([81.5, 8.9 * side]), np.array([119.0, 17.6 * side])
        t = (b - a) / np.linalg.norm(b - a)
        w = np.array([-t[1], t[0]]) * 0.7
        p = lambda v, y: (v[0], y, v[1])
        m.quad("Tube_Pale", p(a - w, top(a[0]) + 0.35), p(a + w, top(a[0]) + 0.35), p(b + w, top(b[0]) + 0.35), p(b - w, top(b[0]) + 0.35), shade=0.8)
        for s in (-w, w):
            m.beam("Tube_Pale", p(a + s, top(a[0]) + 1.5), p(b + s, top(b[0]) + 1.5), 0.05, 3)
            for f in np.linspace(0, 1, 6 if low else 14):
                q = a + (b - a) * f + s
                m.beam("Tube_Pale", p(q, top(q[0]) + 0.3), p(q, top(q[0]) + 1.5), 0.04, 3)
    m.box("Tube_Pale", (119.5, 45.2, -19), (122.0, 46.5, 19), skip="y", shade=0.8)
    m.box("Tube_Pale", (122.0, 45.2, -7.6), (130.5, 45.9, 7.6), skip="y", shade=0.95)


# --------------------------------------------------------------------------
# The skin. Its edges are read from the west and east elevations, by x along the pitch.
EAVES_X, EAVES_Y = [-130, 47, 71, 102, 131], [38.5, 38.6, 41.0, 43.0, 43.6]
WINDOW = {1: ([-38, 3.3, 8.8, 47], [38.5, 25.8, 25.8, 38.6]), -1: ([-38, -31, -24, 12, 29, 42, 74], [38.5, 35.6, 31.4, 31.4, 32.4, 34.0, 41.2])}
OPENING = ([-130, -103, -100, -58, -47, -37, -35.5, -34, -24, -15, -12, -8, 4.4, 16, 27, 38, 39, 40, 42, 50, 60, 74, 91, 110, 119, 128, 135], [16.2, 16.2, 20, 20, 13.4, 5.2, 0.4, 0.4, 11.2, 19.3, 20.6, 20.0, 16.6, 12.2, 7.9, 1.2, 1.0, 2.6, 10, 17.2, 24.3, 29.6, 34, 36.4, 38.0, 40.8, 40.8])
STEPS = 216


def facade(m: Mesh, low: bool):
    """Glass below, grey panels above, and a pale edge that swoops between them."""
    m.at("Bowl_Structure")
    count = STEPS // 2 if low else STEPS
    turn = np.linspace(0, 2 * math.pi, count + 1)
    at = [skin(t, 30) for t in turn]
    run = np.concatenate([[0], np.cumsum([np.linalg.norm(b - a) for a, b in zip(at[:-1], at[1:])])])
    eaves = lambda x: float(np.interp(x, EAVES_X, EAVES_Y))
    opening = lambda x: float(np.interp(x, *OPENING))

    def window(x, z):
        e = eaves(x)
        return min(e, float(np.interp(x, *WINDOW[1 if z > 0 else -1], left=99, right=99)))

    def sheet(name, k, low0, low1, high0, high1, push=0.0, shade=1.0):
        """One bay of a layer between two heights at each side."""
        if max(high0 - low0, high1 - low1) < 0.06:
            return
        pieces = max(1, math.ceil(max(high0 - low0, high1 - low1) / 9)) if at[k][0] > 40 else 1
        tu, tv = m.tile(name)
        for n in range(pieces):
            f0, f1 = n / pieces, (n + 1) / pieces
            y = [low0 + (high0 - low0) * f0, low1 + (high1 - low1) * f0, low1 + (high1 - low1) * f1, low0 + (high0 - low0) * f1]
            t = [turn[k], turn[k + 1], turn[k + 1], turn[k]]
            u = [run[k], run[k + 1], run[k + 1], run[k]]
            p = [skin(a, h) for a, h in zip(t, y)]
            if push:
                p = [q + np.array([q[0], 0, q[2]]) / math.hypot(q[0], q[2]) * push for q in p]
            m.quads(name, [p], [[(a / tu, -h / tv) for a, h in zip(u, y)]], shade)

    for k in range(count):
        (x0, _, z0), (x1, _, z1) = at[k], at[k + 1]
        mid = (x0 + x1) / 2
        o0, o1, e0, e1 = opening(x0), opening(x1), eaves(x0), eaves(x1)
        w0, w1 = window(x0, z0), window(x1, z1)
        end = mid < -99
        # Glass, or the white foot of the building where nobody looks in.
        floor = PODIUM - 0.4 if math.radians(226) < (turn[k] + turn[k + 1]) / 2 < math.radians(314) else STREET - 0.6
        base = 5.7 if mid < -36 else floor
        if base > floor:
            sheet("Skin_Base", k, floor, floor, min(base, o0), min(base, o1))
        if end:
            sheet("Skin_Glass", k, base, base, 13.0, 13.0)
            sheet("Skin_Navy" if abs(z0 + z1) / 2 > 26 else "Skin_Glass", k, 13.0, 13.0, o0, o1)
        else:
            sheet("Skin_Clear" if math.radians(230.5) < (turn[k] + turn[k + 1]) / 2 < math.radians(309.5) and not low else "Skin_Glass", k, min(base, o0), min(base, o1), o0, o1)
        sheet("Skin_Panels", k, o0, o1, w0, w1)
        sheet("Skin_Glass", k, w0, w1, e0, e1)
        if end and abs(z0 + z1) / 2 < 82:
            sheet("Skin_Dark", k, e0 - 2.0, e1 - 2.0, e0, e1, 0.06)
        # The pale edge, and the dark slot that opens above it towards the south.
        if mid > -37:
            t0, t1 = (2.4 if x < 95 else max(0.5, 2.4 - (x - 95) * 0.06) for x in (x0, x1))
            sheet("Skin_Edge", k, o0, o1, min(o0 + t0, e0), min(o1 + t1, e1), 0.28)
            g0, g1 = (float(np.interp(x, [55, 68, 88, 112, 126], [0, 1.7, 2.3, 1.4, 0])) for x in (x0, x1))
            if g0 + g1 > 0:
                sheet("Skin_Dark", k, o0 + t0, o1 + t1, min(o0 + t0 + g0, e0), min(o1 + t1 + g1, e1), 0.1)
    # A dark screen on both long sides, just above the swoop.
    for side in (1, -1):
        corners = [(33.5, 16.0), (45.5, 16.4), (60.0, 25.4), (33.5, 25.4)]
        p = []
        for x, y in corners:
            t = min(np.linspace(0, 2 * math.pi, 1441), key=lambda t: (skin(t, y)[0] - x) ** 2 + (0 if skin(t, y)[2] * side > 0 else 1e6))
            q = skin(t, y)
            p.append(q + np.array([q[0], 0, q[2]]) / math.hypot(q[0], q[2]) * 0.75)
        m.polygon("Skin_Dark", p, shade=0.6)
    # The silver eaves roll over into the roof.
    rings = []
    for e, up in ((-4.6, 1.0), (-2.4, 0.86), (-0.2, 0.6), (0.9, 0.3), (0.8, 0.08), (0.0, 0.0)):
        ring = []
        for t in turn:
            q = skin(t, 40.0)
            y0 = eaves(q[0])
            q = q + np.array([q[0], 0, q[2]]) / math.hypot(q[0], q[2]) * e
            ring.append((q[0], y0 + (TOP_RING + 0.15 - y0) * up, q[2]))
        rings.append(ring)
    shell(m, "Skin_Eaves", rings)
    # The gutter between the eaves and the roof sheets.
    outer = np.array(rings[0])
    inner = np.array([np.array([-math.sin(t), math.cos(t)]) * (hit(np.zeros(2), np.array([-math.sin(t), math.cos(t)]), np.vstack([RING, RING[:1]])) - 0.4) for t in turn])
    apron(m, "Roof_Seam", [inner, outer[:, [0, 2]]], TOP_RING + 0.1, shade=0.9)


def atrium(m: Mesh, low: bool):
    """What shows through the south front: floors behind, and two steel trees that carry the back of the stand."""
    m.at("Bowl_Structure")
    turn = np.linspace(math.radians(230), math.radians(310), 17 if low else 41)
    ways = [np.array([-math.sin(t), math.cos(t)]) for t in turn]
    row = lambda e, y: [skin(t, 30) * [1, 0, 1] - np.array([w[0], 0, w[1]]) * q + [0, h, 0] for t, w, q, h in zip(turn, ways, *(np.broadcast_to(v, len(turn)) for v in (e, y)))]
    # The back of the stand: under the rows, then straight up behind the last one.
    s = np.linspace(U1 + 0.05, U0 + L - 0.05, 160)
    d = np.array([room(v) for v in s])
    angle = np.array([math.atan2(-q[0], q[1]) % (2 * math.pi) for q in (FRONT.at(v, e) for v, e in zip(s, d))])
    top = np.array([[r.y + r.rise for r in S_UPPER if r.d + r.go <= e + 0.05][-1] for e in d])
    order = np.argsort(angle)
    top = np.interp(turn, angle[order], top[order]) - 1.0
    deep = np.array([np.linalg.norm(skin(t, 30)[[0, 2]]) - hit(np.zeros(2), w, WALL) for t, w in zip(turn, ways)])
    wall = [row(deep + 12.5, PODIUM - 0.5), row(deep + 12.5, top - 10.5), row(deep - 0.35, top), row(deep - 0.35, 41.5)]
    m.grid("Atrium", wall, shade=np.array([[0.75], [0.8], [0.6], [0.55]]).repeat(len(turn), 1))
    m.grid("Plaza", [row(deep + 12.7, PODIUM + 0.02), row(4, PODIUM + 0.02)], shade=0.9)
    for k in (0, -1):
        # Walls that close the hall at both ends.
        m.quad("Parapet", row(deep + 12.5, STREET - 1)[k], row(deep - 0.35, STREET - 1)[k], row(deep - 0.35, top)[k], row(deep + 12.5, top - 10.5)[k], shade=0.7)
        m.quad("Parapet", row(deep - 0.35, STREET - 1)[k], row(1.0, STREET - 1)[k], row(1.0, 41)[k], row(deep - 0.35, 41)[k], shade=0.7)
    if low:
        return
    for y, edge in ((14.0, 9.0), (20.5, 7.6)):
        inner = np.maximum(edge + 0.5, deep - 0.35 + np.clip((top - y) * 1.22, 0, 12.8))
        m.grid("Concrete_Light", [row(inner, y), row(edge, y)], shade=0.8)
        m.grid("Parapet", [row(edge, y - 0.5), row(edge, y + 1.0)], shade=0.9)
    for side in (-1, 1):
        t0 = math.radians(270 + side * 17)
        way = np.array([-math.sin(t0), 0, math.cos(t0)])
        sideways = np.array([way[2], 0, -way[0]])
        root = way * 118.0 + [0, PODIUM, 0]
        fork = root + [0, 6.5, 0] + way * 0.6
        m.beam("Tube_Pale", root, fork, 1.15, 10, r1=1.0)
        for a in (-19.0, -7.0, 7.0, 19.0):
            tip = way * 60 + sideways * a
            t1 = math.atan2(-tip[0], tip[2]) % (2 * math.pi)
            w = np.array([-math.sin(t0 + (t1 - t0) * 0.55), 0, math.cos(t0 + (t1 - t0) * 0.55)])
            m.beam("Tube_Pale", fork, skin(t0 + (t1 - t0) * 0.55, 30) * [1, 0, 1] - w * 3.6 + [0, 37.5, 0], 0.72, 8, r1=0.5)


def screens(m: Mesh, low: bool):
    """Four big screens in the corners. Those in the south stand on the slanted walls."""
    south_pair = [((70.8, 68.4), (79.6, 46.2), 24.6, 35.8)]
    north_pair = [((-92.0, 52.6), (-76.4, 68.4), 28.6, 37.2)]
    for x_far, name in ((1, "SE"), (-1, "NW")):
        for side in (1, -1):
            (a, b, y0, y1), = south_pair if x_far > 0 else north_pair
            a, b = np.array([a[0], a[1] * side]), np.array([b[0], b[1] * side])
            n = np.array([b[1] - a[1], a[0] - b[0]])
            n = n / np.linalg.norm(n)
            if n @ ((a + b) / 2) > 0:
                n = -n
            # Seen from the pitch, the picture runs from left to right.
            left, right = (a, b) if np.cross([*(b - a), 0], [*-n, 0])[2] > 0 else (b, a)
            if (right - left) @ np.array([-n[1], n[0]]) > 0:
                left, right = right, left
            p = lambda v, y, e=0.0: (v[0] - n[0] * e, y, v[1] - n[1] * e)
            m.at("Bowl_Structure")
            t = (right - left) / np.linalg.norm(right - left) * 0.4
            l, r = left - t, right + t
            lo, hi = y0 - 0.4, y1 + 0.4
            m.quad("Back_Dark", p(l, lo, 0.06), p(r, lo, 0.06), p(r, hi, 0.06), p(l, hi, 0.06), shade=0.6)
            m.quad("Back_Dark", p(l, lo, 1.4), p(r, lo, 1.4), p(r, hi, 1.4), p(l, hi, 1.4), shade=0.6)
            for v in (l, r):
                m.quad("Back_Dark", p(v, lo, 0.06), p(v, lo, 1.4), p(v, hi, 1.4), p(v, hi, 0.06), shade=0.6)
            for y in (lo, hi):
                m.quad("Back_Dark", p(l, y, 0.06), p(r, y, 0.06), p(r, y, 1.4), p(l, y, 1.4), shade=0.6)
            screen(m, name, p(left, y0), p(right, y0), p(right, y1), p(left, y1))
            for f in (0.15, 0.5, 0.85):
                v = left + (right - left) * f
                m.beam("Tube_Pale", p(v, hi, 0.8), p(v, 43.5, 1.2), 0.18, 4)


# --------------------------------------------------------------------------
def strip(m: Mesh, name, a, b, wide, y, shade=1.0, y1=None):
    a, b = np.array(a, float), np.array(b, float)
    n = np.array([a[1] - b[1], b[0] - a[0]]) / np.linalg.norm(b - a) * wide / 2
    long = np.linalg.norm(b - a)
    tu, tv = m.tile(name)
    p = lambda v, h: (v[0], h, v[1])
    y1 = y if y1 is None else y1
    m.quad(name, p(a - n, y), p(b - n, y1), p(b + n, y1), p(a + n, y), uv=(0, 0, long / tu, wide / tv), shade=shade)


def square(m: Mesh, low: bool):
    """The raised square in the south: steps down to both streets, four big lanterns and a small pitch."""
    m.at(bundle.OUTWORKS)
    foot = [skin(t, 6)[[0, 2]] * 0.99 for t in np.linspace(math.radians(226), math.radians(314), 33)]
    # The edge of the square, from the east round the south to the west.
    edge = np.array([(98, -90), (103, -87), (119, -84), (133, -62), (138, -48), (152, -44), (152, 61), (126, 74), (104, 86), (88, 92)], float)
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(edge, axis=0), axis=1))])
    line = np.stack([np.interp(np.linspace(0, s[-1], 33), s, edge[:, k]) for k in (0, 1)], 1)
    apron(m, "Plaza", [foot, line], PODIUM)
    for part, high in ((edge[:6], 1.1), (edge[5:7], 0.0), (edge[6:], 1.1)):
        m.wall("Skin_Base", part, STREET - 0.6, PODIUM + high, shade=0.9)
    m.wall("Skin_Base", [(98, -90), tuple(foot[0])], STREET - 0.6, PODIUM)
    m.wall("Skin_Base", [(88, 92), tuple(foot[-1])], STREET - 0.6, PODIUM)
    # Flights of steps to the High Road and to Worcester Avenue.
    steps = [((83, -88), (101, -88), (0, -1), 9.0), ((95, 90), (108, 84), (0.42, 0.9), 11.0), ((198, 8), (198, 26), (1, 0), 12.0)]
    for a, b, out, deep in steps:
        m.at(bundle.SITE if a[0] > 152 else bundle.OUTWORKS)
        a, b, out = np.array(a, float), np.array(b, float), np.array(out, float)
        n = 6 if low else 15
        for k in range(n):
            f0, f1 = k / n, (k + 1) / n
            y0, y1 = PODIUM + (STREET - PODIUM) * f0, PODIUM + (STREET - PODIUM) * f1
            p = lambda v, f, y: (v[0] + out[0] * deep * f, y, v[1] + out[1] * deep * f)
            m.quad("Parapet", p(a, f0, y0), p(b, f0, y0), p(b, f1, y0), p(a, f1, y0), shade=0.95)
            m.quad("Parapet", p(a, f1, y1), p(b, f1, y1), p(b, f1, y0), p(a, f1, y0), shade=0.7)
    # What lies further out stays behind when the ground moves to the Club Estate.
    m.at(bundle.SITE)
    beyond = np.array([(152, -44), (176, -40), (196, -34), (198, 0), (196, 36), (180, 52), (152, 61)], float)
    m.slab("Plaza", beyond, PODIUM)
    m.wall("Skin_Base", beyond, STREET - 0.6, PODIUM + 1.1, shade=0.9)
    for x, z in ((143.7, -35.9), (157.3, -15.6), (148.0, 15.3), (139.2, 31.9)):
        m.at(bundle.SITE if x > 152 else bundle.OUTWORKS)
        foot4 = [(x + a * 2.7, z + b * 2.7) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        top4 = [(x + a * 1.5, z + b * 1.5) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        for k in range(4):
            j = (k + 1) % 4
            m.quad("Lantern", (foot4[k][0], PODIUM, foot4[k][1]), (foot4[j][0], PODIUM, foot4[j][1]), (top4[j][0], PODIUM + 6.5, top4[j][1]), (top4[k][0], PODIUM + 6.5, top4[k][1]))
        m.slab("Skin_Dark", top4, PODIUM + 6.5)
        m.slab("Turf_Cage", [(x + a * 6.5, z + b * 4.5) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], PODIUM + 0.04)
    m.at(bundle.SITE)
    m.slab("Turf_Cage", [(168, -8.2), (193, -8.2), (193, 8.2), (168, 8.2)], PODIUM + 0.05)
    # Slim masts along the walk to the south stand.
    for x, z in ((136, -52), (134, -24), (133, 4), (133, 30), (124, 56), (160, 30), (168, -28)):
        m.at(bundle.SITE if x > 152 else bundle.OUTWORKS)
        m.beam("Tube_Pale", (x, PODIUM, z), (x, PODIUM + 17, z), 0.16, 5, r1=0.09)
        m.beam("Floodlight_Emissive", (x, PODIUM + 16.4, z), (x, PODIUM + 17.2, z), 0.24, 5)
    m.at(bundle.OUTWORKS)
    # Steps up to the doors at the north corners.
    for sx, sz in ((-82, 103), (-59, 104), (-84, -102)):
        for k in range(4 if low else 10):
            h = PODIUM * (k + 1) / (4 if low else 10)
            w = 11 * (1 - k / (4 if low else 10))
            m.box("Parapet", (sx - 5, STREET - 0.4, sz - 5.5 if sz > 0 else sz + 5.5 - w), (sx + 5, h, sz - 5.5 + w if sz > 0 else sz + 5.5), skip="y", shade=0.9)


def site(m: Mesh, low: bool):
    """The High Road in the west, Worcester Avenue in the east, shops, terraces, a school, flats and two towers."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1882)
    turn = np.linspace(0, 2 * math.pi, 65)
    ring = lambda rx, rz: np.stack([-np.sin(turn) * rx, np.cos(turn) * rz], 1)
    foot = np.array([skin(t, 0)[[0, 2]] for t in turn]) * 0.985
    apron(m, "Pavement", [foot, ring(150, 126)], STREET)
    apron(m, "Pavement", [ring(150, 126), ring(300, 270)], STREET - 0.02, shade=0.95)
    apron(m, "Grass_Park", [ring(300, 270), ring(760, 720)], STREET - 0.04, shade=0.95)
    roads = [((-620, 146), (-60, 122), 15), ((-60, 122), (210, 118), 15), ((210, 118), (640, 104), 15), ((-300, -98), (-60, -109), 8), ((-60, -109), (300, -108), 8)]
    roads += [((-134, -108), (-150, 126), 9), ((236, -108), (232, 116), 9), ((-120, 126), (-190, 420), 9), ((40, 126), (70, 430), 9), ((180, 126), (240, 420), 9), ((-40, -112), (-60, -420), 8), ((110, -112), (130, -420), 8)]
    for a, b, w in roads:
        strip(m, "Street", a, b, w, STREET + 0.03)
    for a, b, w in roads[:5] if low else roads:
        a, b = np.array(a, float), np.array(b, float)
        n = int(np.linalg.norm(b - a) / 9)
        for k in range(n):
            if k % 2 == 0 and w > 8.5:
                strip(m, "Road_Line", a + (b - a) * k / n, a + (b - a) * (k + 0.5) / n, 0.18, STREET + 0.05)

    def terrace(a, b, deep, high, name, pitched=True):
        """A row of houses or shops between two points, with a ridge along it."""
        a, b = np.array(a, float), np.array(b, float)
        t = (b - a) / np.linalg.norm(b - a)
        n = np.array([-t[1], t[0]]) * deep / 2
        plan = [a - n, b - n, b + n, a + n]
        m.block(name, plan, STREET, STREET + high, 0.95, drop="yY", skip={})
        if not pitched:
            m.slab("Flat_Roof", plan, STREET + high - 0.3)
            return
        r = STREET + high + deep * 0.32
        p = lambda v, y: (v[0], y, v[1])
        m.quad("House_Roof", p(a - n, STREET + high), p(b - n, STREET + high), p(b, r), p(a, r), shade=0.9)
        m.quad("House_Roof", p(a + n, STREET + high), p(b + n, STREET + high), p(b, r), p(a, r))
        for v in (a, b):
            m.polygon("House_Brick", [p(v - n, STREET + high), p(v + n, STREET + high), p(v, r)], shade=0.8)

    # Shops on the far kerb of the High Road, and older ones beside the ground.
    for x0, x1, high, name, pitched in ((-300, -215, 9, "House_Brick", True), (-208, -160, 10, "House_Pale", True), (-150, -128, 12, "House_Brick", False), (-108, -70, 9, "House_Brick", True), (-66, -20, 10, "House_Pale", True), (-14, 30, 9.5, "House_Brick", True), (50, 96, 9, "House_Brick", True), (100, 170, 10, "House_Pale", True), (196, 262, 12, "House_Brick", False), (270, 380, 9, "House_Brick", True)):
        z = float(np.interp((x0 + x1) / 2, [-620, -60, 210, 640], [146, 122, 118, 104])) + 15.5
        terrace((x0, z), (x1, z), 11, high, name, pitched)
    for x0, x1 in ((-290, -240), (-232, -176), (212, 226)):
        terrace((x0, 105 if x0 > 0 else 118), (x1, 105 if x0 > 0 else 117), 10, 9, "House_Brick")
    # The club's shop and offices beside the square, with old brick fronts on the High Road.
    m.block("Skin_Dark", [(122, 78), (178, 66), (186, 92), (122, 98)], STREET, 9.5, drop="y", top="Flat_Roof")
    m.block("Skin_Glass", [(190, 62), (214, 60), (214, 98), (190, 96)], STREET, 10.5, drop="y", top="Flat_Roof")
    m.block("House_Brick", [(126, 98), (176, 94), (177, 106), (127, 108)], STREET, 10, drop="y", top="Flat_Roof")
    # Terraces and the school in the east.
    for k, z in enumerate((-124, -150, -176, -202, -228)):
        for x0, x1 in ((-200, -52), (-28, 100), (120, 230)):
            if low and k % 2:
                continue
            if x0 == -28 and k < 2:
                continue
            terrace((x0, z), (x1, z - 3), 9, 6.2, "House_Brick" if (k + x0) % 3 else "House_Pale")
    for k, z in enumerate((168, 194, 262, 288, 314)):
        for x0, x1 in ((-320, -200), (-30, 34), (196, 300)) if k < 2 else ((-300, -196), (-20, 60), (92, 200)):
            if not (low and k % 2):
                terrace((x0, z + 4), (x1, z), 9, 6.2, "House_Pale" if (k + x0) % 3 else "House_Brick")
    flats(m, "House_Pale", "Shed_Roof", 34, -138, 96, 30, STREET, 9, 0.02)
    flats(m, "Skin_Base", "Shed_Roof", 178, -78, 60, 34, STREET, 8, 0.0)
    m.slab("Turf_Cage", [(150, -128), (212, -128), (212, -190), (150, -190)], STREET + 0.06)
    # Behind the north end: yards, sheds and a college.
    flats(m, "House_Pale", "Flat_Roof", -176, 28, 44, 62, STREET, 15, 0.06)
    flats(m, "House_Brick", "Flat_Roof", -178, -46, 40, 54, STREET, 11, 0.06)
    flats(m, "Skin_Base", "Shed_Roof", -236, 24, 54, 86, STREET, 9, 0.05)
    flats(m, "House_Brick", "Flat_Roof", -262, -58, 60, 28, STREET, 13, -0.1)
    # Blocks of flats behind the High Road, and the two towers that show over the roof.
    for x, z, w, d, high, a, name in ((-96, 196, 16, 44, 33, 0.1, "Tower_Brick"), (-52, 214, 16, 44, 33, 0.1, "Tower_Brick"), (-8, 232, 16, 44, 33, 0.1, "Tower_Brick"), (-170, 230, 60, 14, 17, 0.2, "Tower_Brick"), (90, 190, 70, 14, 15, -0.2, "House_Brick"), (150, 236, 64, 14, 15, 0.1, "House_Brick"), (300, 60, 26, 26, 74, 0.2, "Tower_Teal"), (330, 176, 70, 18, 26, 0.0, "Tower_Brick"), (-330, 210, 22, 22, 64, 0.3, "Tower_Teal"), (280, -30, 60, 40, 12, 0.0, "House_Brick"), (270, 20, 40, 30, 14, 0.0, "House_Pale")):
        flats(m, name, "Flat_Roof", x, z, w, d, STREET, high, a)
    for a, b, count in (((-120, 113), (60, 111), 14), ((-110, -103), (90, -102), 12), ((-140, -70), (-146, 90), 9), ((236, -90), (236, 90), 9), ((-60, 176), (110, 172), 12), ((140, -100), (226, -100), 7)):
        for f in np.linspace(0, 1, count // 2 if low else count):
            x, z = np.add(a, np.subtract(b, a) * f) + rng.uniform(-1.5, 1.5, 2)
            m.tree(x, z, STREET, rng.uniform(6, 11), rng)
    for _ in range(24 if low else 90):
        t, r = rng.uniform(0, 2 * math.pi), rng.uniform(250, 420)
        m.tree(math.cos(t) * r, math.sin(t) * r, STREET, rng.uniform(8, 14), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-51.0, -39.6), (51.0, -39.6)])
    pitch_boards(m, "Right", [(56.4, -36.0), (56.4, 36.0)])
    pitch_boards(m, "Left", [(-58.6, 32.0), (-58.6, -32.0)])
    pitch_boards(m, "Near", [(50.0, 40.4), (17.5, 40.4)])
    pitch_boards(m, "Near_Left", [(-17.5, 40.4), (-46.0, 40.4)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    atrium(m, low)
    screens(m, low)
    facade(m, low)
    roof(m, low)
    square(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "Tottenham Hotspur Stadium",
    "aliases": ["The Tottenham Hotspur Stadium", "New White Hart Lane", "Tottenham Stadium"],
    "clearance": {"clearance_x": 21.0, "clearance_z": 13.5},
    "capacity": 62850,
    "nameless": True,
    "cameras": {
        "stadium_pan": {"orbit_radius": 46.0, "height_y": 21.0, "target_y": 16.0, "start_angle_deg": 58.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [54.0, 4.0, 6.0], "aim": [92.0, 14.0, 0.0]},
        "crowd_away": {"pos": [-50.0, 4.0, -26.0], "aim": [-70.0, 5.0, -44.0]},
    },
    "led_boards": [
        {"node": "Hook_LED_Far", "repeat_x": 3.0},
        {"node": "Hook_LED_Right", "repeat_x": 2.0},
        {"node": "Hook_LED_Left", "repeat_x": 2.0},
        {"node": "Hook_LED_Near", "repeat_x": 1.0},
        {"node": "Hook_LED_Near_Left", "repeat_x": 1.0},
        {"node": "Hook_LED_Ribbon", "repeat_x": 1.0},
        {"node": "Hook_LED_Ribbon_2", "repeat_x": 1.0},
        {"node": "Hook_LED_Ribbon_3", "repeat_x": 1.0},
    ],
    "emissive_night": [
        {"material": "LED_Perimeter", "day": 0.75, "night": 1.0},
        {"material": "Scoreboard_Screen", "day": 0.85, "night": 1.0},
        {"material": "Floodlight_Emissive", "day": 0.12, "night": 1.35},
        {"material": "Lounge_Glass", "day": 0.25, "night": 1.0},
        {"material": "Skyline_Glass", "day": 0.1, "night": 0.4},
        {"material": "Skin_Glass", "day": 0.0, "night": 0.55},
        {"material": "Atrium", "day": 0.0, "night": 0.9},
        # Grass colours the light from below, so the pale underside gets some grey of its own.
        {"material": "Soffit", "day": 0.6, "night": 0.55},
    ],
    "no_shadow_cast": ["Skin_Panels", "Skin_Edge", "Skin_Eaves", "Skin_Glass", "Skin_Clear", "Skin_Dark", "Skin_Navy", "Lounge_Glass", "Roof_Glass", "Roof_Seam", "Floodlight_Emissive", "Lamp_Case", "Cable", "Horn", bundle.SITE],
    # The street, and half the size of the opening in it that the stands cover, for the Club Estate.
    "estate": {"street": STREET, "well": [96.0, 78.0], "hide": [bundle.SITE]},
    "floodlights": [[-44.0, 30.0, -52.0], [44.0, 30.0, -52.0], [-44.0, 30.0, 52.0], [44.0, 30.0, 52.0]],
}


def mosaic() -> Image.Image:
    """Upright panels in many greys, in rows of uneven widths. A few of them are nearly black."""
    w, h = 512, 256
    rng = np.random.default_rng(4801)
    v = np.zeros((h, w))
    for r in range(4):
        x = 0
        while x < w:
            wide = int(rng.choice([7, 10, 14, 20, 27]))
            tone = rng.choice([0.98, 0.9, 0.8, 0.7, 0.58, 0.46, 0.3], p=[0.27, 0.24, 0.19, 0.14, 0.09, 0.05, 0.02])
            y0 = r * 64 + int(rng.choice([0, 0, 0, 24])) * (rng.random() < 0.4)
            v[r * 64 : r * 64 + 64, x : x + wide] = tone
            if y0 > r * 64:
                v[y0 : r * 64 + 64, x : x + wide] = tone * rng.uniform(0.75, 1.0)
            v[r * 64 : r * 64 + 64, x] *= 0.72
            x += wide
        v[r * 64 : r * 64 + 2] *= 0.72
    return textures.grey(v)


def seams() -> Image.Image:
    """Standing seams, close together, running over the eaves."""
    v = np.full((64, 256), 0.94)
    for x in range(0, 256, 16):
        v[:, x : x + 2] = 0.72
        v[:, x + 2 : x + 4] = 1.0
    return textures.grey(v)


def cassettes() -> Image.Image:
    """Flat ceiling panels with thin joints and small lamps."""
    v = np.full((192, 256), 0.9) * (0.95 + textures.noise((192, 256), 3, 54) * 0.08)
    v[::64] *= 0.62
    v[1::64] *= 0.8
    v[:, ::128] *= 0.6
    v[:, 1::128] *= 0.8
    return textures.grey(v)


def cassettes_lit() -> Image.Image:
    """The same ceiling at night: a soft wash of light, and a small lamp in each panel."""
    v = np.full((192, 256), 0.3) + textures.noise((192, 256), 3, 54) * 0.08
    for x in (64, 192):
        for y in (32, 96, 160):
            v[y - 3 : y + 3, x - 4 : x + 4] = 1.0
    return textures.grey(v)


def mullions() -> Image.Image:
    """Clear glass between slim bars."""
    im = Image.new("RGB", (256, 256), (150, 190, 188))
    d = ImageDraw.Draw(im)
    for k in range(4):
        d.line((k * 64, 0, k * 64, 256), fill=(226, 234, 234), width=4)
    for k in range(5):
        d.line((0, k * 51, 256, k * 51), fill=(210, 222, 222), width=3)
    return im


def checks(tones, seed) -> Image.Image:
    """Tall narrow panes in a few shades."""
    rng = np.random.default_rng(seed)
    im = Image.new("RGB", (256, 64))
    d = ImageDraw.Draw(im)
    for c in range(16):
        for r in range(2):
            d.rectangle((c * 16, r * 32, c * 16 + 15, r * 32 + 31), fill=tones[rng.integers(len(tones))])
        d.line((c * 16, 0, c * 16, 64), fill=tones[0], width=1)
    return im


def lounge(lit=False) -> Image.Image:
    """Bars behind glass: a dim ceiling, warm lamps, dark legs of tables."""
    im = Image.new("RGB", (512, 96), (0, 0, 0) if lit else (40, 40, 42))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(66)
    for c in range(8):
        x, t = c * 64, rng.uniform(0.65, 1.05)
        for y in range(6, 92):
            k = 1 - abs(y - 26) / 105
            warm = (236, 176, 92) if lit else (118, 104, 82)
            d.line((x + 2, y, x + 61, y), fill=tuple(int(v * t * k) for v in warm))
        for _ in range(3):
            q = x + rng.integers(6, 58)
            d.rectangle((q, 58, q + rng.integers(3, 9), 92), fill=(30, 22, 14) if lit else (38, 36, 36))
        d.rectangle((x, 0, x + 2, 96), fill=(12, 12, 14) if lit else (62, 64, 68))
    d.rectangle((0, 0, 512, 5), fill=(20, 18, 16) if lit else (54, 56, 60))
    return im


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "mosaic": mosaic(),
        "seams": seams(),
        "cassettes": cassettes(),
        "cassettes_lit": cassettes_lit(),
        "mullions": mullions(),
        "checks_blue": checks([(214, 222, 236), (188, 200, 222), (240, 244, 250), (160, 176, 206)], 7),
        "checks_teal": checks([(214, 232, 228), (170, 206, 200), (240, 250, 248), (140, 184, 178)], 8),
        "lounge": lounge(),
        "lounge_lit": lounge(True),
        "floors": textures.floors(rows=5, cols=14, stone=(196, 200, 200), glass=(96, 110, 112)),
        "brick_front": textures.windows(5, 3, wall=(152, 98, 76), pane=(58, 64, 72), frame=(232, 226, 214)),
        "pale_front": textures.windows(5, 3, wall=(206, 196, 178), pane=(62, 68, 76), frame=(240, 238, 232)),
        "tower_front": textures.windows(6, 6, wall=(196, 208, 212), pane=(70, 92, 104), frame=(226, 232, 234)),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="tottenham-hotspur-stadium", half=(52.5, 34.0), meta=META, played=[(105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
