#!/usr/bin/env python3
"""Builds the Parc des Princes bundle: `python3 tools/stadiums/parc-des-princes/build.py`.

The ground in Paris: an oval of fifty concrete blades that lean out over the street, carry the
roof and leave no pillar inside. Every blade stands where the national survey's air photo shows
it, and the heights of the blades, the roof and the shells between them are the survey's laser
heights. The stands were measured in photos, which were only looked at. The cameras sit in the
west, so the far side of the TV picture is the east, the left end is north and the right is south.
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
from groundkit.oval import apron, flats  # noqa: E402
from groundkit.stands import WAY_OUT, Block, Crowd, Ring, Way, back, band, pitch_boards, players_way_out, rake, screen, tier, underlay, way_in, way_out  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Red": {**SEATED, "colour": "#c8202f"},
    "Seats_White": {**SEATED, "colour": "#e4e5e7"},
    "Seats_Blue": {**SEATED, "colour": "#27418f"},
    "Seats_Navy": {**SEATED, "colour": "#1d2845"},
    "Aisle_Grey": {"map": "aisle_plain", "rough": 0.85, "colour": "#a5a39c", "tile": 1.0},
    "Blade": {"map": "boarded", "rough": 0.9, "colour": "#dccdb2", "tile": (9.0, 10.4)},
    "Blade_Smooth": {"map": "concrete", "rough": 0.8, "colour": "#e6e2d8", "tile": 6.0},
    "Shell": {"map": "concrete", "rough": 0.75, "colour": "#e9dfca", "tile": 9.0},
    "Shell_Blue": {"rough": 0.55, "colour": "#1b4a94"},
    "Roof_Sheet": {"map": "ribbed", "rough": 0.7, "metal": 0.2, "colour": "#777b81", "tile": 12.0},
    "Roof_Strip": {"rough": 0.6, "colour": "#6f6256"},
    "Roof_Line": {"rough": 0.6, "colour": "#e9e9e6"},
    "Ceiling": {"map": "ribbed", "rough": 0.85, "metal": 0.1, "colour": "#5d5b58", "tile": 6.0},
    "Ceiling_Front": {"map": "concrete", "rough": 0.8, "colour": "#b9b1a4", "glow": "#8f877b", "tile": 8.0},
    "Fascia_Blue": {"rough": 0.5, "colour": "#1a3f86", "glow": "#1a3f86"},
    "Fascia_Stripe": {"map": "stripes", "rough": 0.5, "glow": "#ffffff", "glow_map": "stripes"},
    "Wall_Blue": {"rough": 0.6, "colour": "#1f3a80"},
    "Plate_Blue": {"rough": 0.5, "colour": "#2a56a8"},
    "Floor_Blue": {"map": "grass", "rough": 0.95, "colour": "#2a4480", "tile": 7.0},
    "Desk": {"rough": 0.6, "colour": "#44638f"},
    "Rail": {"rough": 0.5, "metal": 0.3, "colour": "#2e333b"},
    "Lamp_Bar": {"rough": 0.6, "metal": 0.3, "colour": "#55595f"},
    "Under_Steps": {"map": "louvres", "rough": 0.95, "colour": "#77746d", "tile": 6.4},
    "Panel": {"map": "concrete", "rough": 0.85, "colour": "#dcd3c2", "tile": 7.0},
    "Window_Strip": {"map": "curtain_wall", "rough": 0.2, "metal": 0.2, "colour": "#7e8a90", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (12.0, 4.0)},
    "Pennant_Red": {"rough": 0.9, "colour": "#c5202e"},
    "Pennant_Blue": {"rough": 0.9, "colour": "#2b59b5"},
    "Pavilion": {"rough": 0.5, "colour": "#eceae4"},
    "Tube": {"rough": 0.5, "metal": 0.4, "colour": "#9ba3aa"},
    "Street": {"map": "tarmac", "rough": 0.95, "colour": "#66676a", "tile": 14.0},
    "Square": {"map": "paving", "rough": 0.9, "colour": "#b3aea5", "tile": 10.0},
    "Sand": {"map": "tarmac", "rough": 0.95, "colour": "#c9bda5", "tile": 18.0},
    "Motorway": {"map": "lanes", "rough": 0.95, "colour": "#5c5d61", "tile": (30.0, 24.0)},
    "Flats_Stone": {"map": "stone_front", "rough": 0.9, "tile": (13.0, 13.0)},
    "Flats_Brick": {"map": "brick_front", "rough": 0.9, "tile": (13.0, 13.0)},
    "Flats_Roof": {"map": "slates", "rough": 0.8, "colour": "#8e959d", "tile": 8.0},
    "Shed_Roof": {"rough": 0.7, "colour": "#dcdcd6"},
    "Shed_Wall": {"map": "ribbed", "rough": 0.7, "colour": "#cfd0cc", "tile": 9.0},
    "Neighbour_Skin": {"map": "lattice", "rough": 0.5, "metal": 0.2, "colour": "#c9cdce", "tile": (18.0, 12.0)},
    "Neighbour_Stand": {"map": "louvres", "rough": 0.9, "colour": "#3c4a5a", "tile": 5.0},
    "Neighbour_Pitch": {"map": "grass", "rough": 0.95, "colour": "#3f7a3a", "tile": 20.0},
}

STREET = 3.4  # above the pitch

# --------------------------------------------------------------------------
# A quarter of the oval, blade by blade, from the middle of a long side to the middle of an end.
# Where each blade starts at the edge of the roof, and where it reaches out furthest.
INNER = [(6.15, 50.0), (18.15, 50.0), (30.15, 49.2), (42.15, 47.5), (54.2, 45.5), (66, 42.9), (71, 40.6), (75.4, 38.1), (79.2, 33.9), (81.2, 28.9), (82.2, 23.7), (82.9, 11.8), (83.1, 0)]
FURTHEST = [(6.9, 95.8), (20.7, 94.9), (34.6, 92.2), (48.3, 88.7), (61.3, 83.8), (73.9, 77.7), (85.8, 70.4), (96.4, 61.9), (105.8, 52.4), (114, 41), (121.2, 27), (125.2, 13.5), (127, 0)]
TIP = [35.8, 35.4, 34.5, 33.3, 32.1, 30.2, 28.6, 27.6, 28.5, 29.9, 32.6, 34.6, 35.7]
EAVES = [26.7, 26.7, 26.7, 26.7, 26.6, 26.4, 26.2, 26.0, 26.0, 26.0, 25.9, 25.9, 25.9]
# How far behind the edge of the roof the wall stands that ends the upper tier.
DEEP = [36.8, 36.0, 34.8, 33.6, 32.0, 29.8, 28.4, 27.2, 27.4, 28.8, 31.0, 33.0, 34.0]
# Between the blades, the edge of the pale shells and their tops. The first one is the middle of a long side.
SHELL_EDGE = [(0, 90.4), (14, 89.7), (27, 88.1), (41, 85.2), (54, 81.3), (66.5, 76.7), (78, 70.8), (89, 64), (99, 55), (107.5, 45), (114.5, 33.5), (119, 20), (120.7, 5.9), (121, 0)]
SHELL_TOP = [32.5, 32.2, 32.0, 31.1, 30.0, 28.1, 26.5, 26.3, 26.0, 26.5, 27.5, 29.9, 31.8]
SHELL_FOOT = 19.0

COUNT = 50


def blades(values):
    """One value for each blade of a quarter, spread over all fifty, from the tunnel leftwards."""
    v = np.array(values, float)
    if v.ndim == 1:
        return np.concatenate([v, v[-2::-1], v, v[-2::-1]])
    flip = lambda x, z: v * [x, z]
    return np.concatenate([flip(-1, 1), flip(-1, -1)[-2::-1], flip(1, -1), flip(1, 1)[-2::-1]])


def bays(values):
    """The same for the places between them. Bay `j` lies just before blade `j`, so the first is over the tunnel."""
    v = list(values)
    return np.array([*v, *v[:0:-1], *v, *v[:0:-1]])


INNER_, FURTHEST_ = blades(INNER), blades(FURTHEST)
TIP_, EAVES_, DEEP_ = blades(TIP), blades(EAVES), blades(DEEP)
TOP_ = bays(SHELL_TOP)
REACH = np.linalg.norm(FURTHEST_ - INNER_, axis=1)
OUT = (FURTHEST_ - INNER_) / REACH[:, None]
SIDEWAYS = np.stack([OUT[:, 1], -OUT[:, 0]], 1)


def curve(points, steps=60):
    """A smooth quarter of a closed line, from the middle of a long side to the middle of an end."""
    p = np.array(points, float)
    q = np.concatenate([p[1:4][::-1] * [-1, 1], p, p[-4:-1][::-1] * [1, -1]])
    t = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1) ** 0.5)])
    out = []
    for i in range(3, len(q) - 4):
        for u in np.linspace(t[i], t[i + 1], steps, endpoint=False):
            a1, a2, a3 = (((t[i + k] - u) * q[i + k - 1] + (u - t[i + k - 1]) * q[i + k]) / (t[i + k] - t[i + k - 1]) for k in (0, 1, 2))
            b1, b2 = (((t[i + k + 1] - u) * a + (u - t[i + k - 1]) * b) / (t[i + k + 1] - t[i + k - 1]) for k, a, b in ((0, a1, a2), (1, a2, a3)))
            out.append(((t[i + 1] - u) * b1 + (u - t[i]) * b2) / (t[i + 1] - t[i]))
    return np.array([*out, p[-1]])


def whole(q):
    """All four quarters of a line, from the tunnel leftwards and back to it."""
    left, right = q * [-1, 1], q
    return np.concatenate([left[:-1], (q * [-1, -1])[::-1][:-1], (q * [1, -1])[:-1], right[::-1]])


def hit(origin, along, line):
    """How far from `origin` a ray first meets a closed line."""
    a, b = line[:-1] - origin, line[1:] - origin
    sa, sb = a[:, 0] * along[1] - a[:, 1] * along[0], b[:, 0] * along[1] - b[:, 1] * along[0]
    far = []
    for i in np.nonzero((sa * sb <= 0) & (abs(sa - sb) > 1e-9))[0]:
        f = sa[i] / (sa[i] - sb[i])
        t = float((a[i] + (b[i] - a[i]) * f) @ along)
        if t > 0:
            far.append(t)
    return min(far)


SHELL_LINE = whole(curve(SHELL_EDGE, 12))
SHELL_AT = np.array([hit(p, u, SHELL_LINE) for p, u in zip(INNER_, OUT)])


def front_line(inset, turn=9.0, longest=12.0):
    """The front of the stands: the edge of the roof moved in, with knots close together where it bends."""
    q = curve([(0, 50.1), *INNER])
    t = np.gradient(q, axis=0)
    t /= np.linalg.norm(t, axis=1, keepdims=True)
    n = np.stack([-t[:, 1], t[:, 0]], 1)
    n *= np.sign((n * q).sum(1))[:, None]
    n[0], n[-1] = (0, 1), (1, 0)
    angle = np.unwrap(np.arctan2(n[:, 1], n[:, 0]))
    cost = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1) / longest + abs(np.degrees(np.diff(angle))) / turn)])
    k = np.searchsorted(cost, np.linspace(0, cost[-1], round(cost[-1]) + 1))
    k[-1] = len(q) - 1
    p, n = q[k] - n[k] * inset, n[k]
    return Ring(whole(p), whole(n))


INSET = 2.5  # the first row lies this far inside the edge of the roof
FRONT = front_line(INSET)
L = FRONT.length
WHOLE = (0.0, L)
WALL = np.concatenate([INNER_ + OUT * DEEP_[:, None]] * 2)[: COUNT + 1]

LOWER = rake(15, 0.72, 0.65, 0.17, 0.4, d0=0.7)
SHADE = rake(8, 0.72, 5.5, 0.42, 0.45, d0=12.9)
UPPER = rake(12, 0.78, 10.75, 0.44, 0.48, d0=14.0)
BACK = rake(20, 0.71, 16.75, 0.45, 0.49, d0=24.9)
EDGE = UPPER[0].d - 0.4  # the front of the upper tier

# Aisles and ways in keep to the spokes of the blades. A spoke has the number of its blade, or lies between two.
# These are for a quarter: blade 1 stands next to the middle of a long side, blade 13 in the middle of an end.
NEAR_WAYS = [2.5, 4.5, 6.5, 8.5, 10.5, 12.5]
FAR_WAYS = [1.5, 3.5, 5.5, 7.5, 9.5, 11.5]
RAILS = [3, 6, 10]
GATE = 8.5


def spokes(near, far):
    """Numbers round the whole ground, from the tunnel leftwards, for places in the near and in the far quarters."""
    out = [q - 1 for q in near] + [50 - q for q in near] + [25 - q for q in far] + [24 + q for q in far]
    return sorted({round(v % COUNT, 3) for v in out})


@lru_cache(maxsize=None)
def spoke(g, d):
    """Where spoke `g` crosses the line `d` metres behind the front, as metres along the front."""
    turns, g = divmod(g + 0.5, COUNT)
    g -= 0.5
    i = math.floor(g)
    f = g - i
    r = d - INSET
    p = (INNER_[i] + OUT[i] * r) * (1 - f) + (INNER_[(i + 1) % COUNT] + OUT[(i + 1) % COUNT] * r) * f
    a = FRONT.p[:-1] + FRONT.n[:-1] * d
    b = FRONT.p[1:] + FRONT.n[1:] * d
    along = b - a
    t = np.clip(((p - a) * along).sum(1) / (along**2).sum(1), 0, 1)
    k = int(np.argmin(((a + along * t[:, None] - p) ** 2).sum(1)))
    s = float(FRONT.k[k] + t[k] * (FRONT.k[k + 1] - FRONT.k[k]))
    if g < 0 and s > L / 2:
        s -= L
    if g > COUNT - 5 and s < L / 2:
        s += L
    return s + turns * L


def spoked(edges, half, sections, away=lambda x, z: 0):
    """Seats between aisles that follow the spokes. An edge is a spoke, or a spoke and some metres to one side of it."""
    split = lambda e: e if isinstance(e, tuple) else (e, 0.0)
    out, count = [], len(edges)

    def line(e, d, more):
        g, aside = split(e)
        s = spoke(g, round(d, 3))
        return s + (aside + more) / FRONT.stretch(s, d)

    for i, e in enumerate(edges):
        n = edges[i + 1] if i + 1 < count else (split(edges[0])[0] + COUNT, split(edges[0])[1])
        lo = lambda d, e=e: line(e, d, half)
        hi = lambda d, n=n: line(n, d, -half)
        x, z = FRONT.at((lo(20) + hi(20)) / 2, INSET)
        out.append(Block(lo, hi, int(i * sections / count), away(x, z)))
    first = (split(edges[0])[0] + COUNT, split(edges[0])[1])
    end = lambda d: line(first, d, half)
    return [*out, Block(end, end, 0)]


def flanked(ways, others, half):
    """Aisles on both sides of every way in, and the ones between them, in order round the ground."""
    out = [(g, 0.0) for g in others] + [(g, side * half) for g in ways for side in (-1, 1)]
    return sorted(out, key=lambda e: spoke(e[0], 20.0) + e[1])


def ways_at(places, rows, half, first, last):
    """Ways in on these spokes."""
    d = (rows[first].d + rows[last].d + rows[last].go) / 2
    return [Way(spoke(g, d), half, first, last) for g in places]


SECTIONS = 40


def side_of(k):
    """Which roof a bay belongs to. The corners are shared out at the eighth blade."""
    q = k % 25
    q = min(q, 25 - q)
    x, z = (INNER_[(k - 1) % COUNT] + INNER_[k % COUNT]) / 2
    return ("Near" if z > 0 else "Far") if q <= 7 else ("Right" if x > 0 else "Left")


SIDE = [side_of(k) for k in range(COUNT)]


def room(s):
    p, q = FRONT.at(s, 0), FRONT.at(s, 1)
    return hit(p, (q - p) / np.linalg.norm(q - p), WALL)


def visitors(x, z):
    """Visiting fans sit upstairs in the corner between the far side and the right end."""
    if x < 0 or z > 6:
        return 0
    return 0x10 if x > 58 and z < -26 else 0x20 if x > 34 and z < 0 else 0


def clipped(blocks):
    """The rows at the top stop at the wall behind them, which comes closest in the corners."""
    out = []
    for b in blocks[:-1]:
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

        end = room(b.side("b", 30))
        out.append(Block(lambda d, f=side: f("a", d), lambda d, f=side: f("b", d), b.section, b.away, steps=lambda d, end=end: d + 0.4 < end))
    return [*out, blocks[-1]]


# --------------------------------------------------------------------------
def middles(blocks):
    return [FRONT.at((b.side("a", 20) + b.side("b", 20)) / 2, INSET) for b in blocks]


def lower_seats(blocks):
    at = middles(blocks)

    def pick(j, i):
        x, z = at[j]
        if abs(x) > 80.5:
            # Behind the goals a plain band stands where the real seats spell words.
            return "Seats_White" if i in (4, 10) else "Seats_Red" if 4 < i < 10 else "Seats_Navy"
        if i < 6:
            return "Seats_Red"
        return "Seats_White" if i < 9 else "Seats_Navy" if z > 0 and abs(x) < 34 else "Seats_Blue"

    return pick


def upper_seats(blocks):
    at = middles(blocks)

    def pick(j, i):
        x, z = at[j]
        if z > 0 and abs(x) < 38:
            return "Seats_Navy"
        return "Seats_Red" if i < 7 else "Seats_White"

    return pick


def back_seats(blocks):
    at = middles(blocks)
    return lambda j, i: "Seats_White" if i == 0 and not (at[j][1] > 0 and abs(at[j][0]) < 38) else "Seats_Navy"


VIP = 9.0  # half the width of the glass front over the tunnel


def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    floor(m)
    # The front wall leaves a gap for the players' way out.
    gap = (WAY_OUT, L - WAY_OUT)
    band(m, FRONT, *gap, 0, -0.1, 0, 1.15, "Wall_Blue")
    band(m, FRONT, *gap, 0, 1.15, 0.2, 1.15, "Concrete_Light")
    band(m, FRONT, *gap, 0.2, 1.15, 0.2, 0.6, "Concrete_Light", shade=0.7)
    band(m, FRONT, *gap, 0.2, LOWER[0].y, LOWER[0].d, LOWER[0].y, "Concrete_Light", shade=0.8)
    out = way_out(FRONT, LOWER)
    gates = ways_at(spokes([GATE], [GATE]), LOWER, 3.0, 0, 9)
    half = [q for q in np.arange(1.5, 13) if q != GATE]
    blocks = spoked(spokes([0.5, *half], [0.5, *half]), 0.55, SECTIONS)
    tier(m, FRONT, LOWER, blocks, crowd, seat=lower_seats(blocks), aisle="Aisle_Grey", ways=gates + out, ao=lambda k: 1.0 - 0.1 * k, low=low, pitch=0.7)
    if low:
        underlay(m, FRONT, *gap, LOWER[: out[0].last + 1])
        underlay(m, FRONT, *WHOLE, LOWER[out[0].last + 1 :])
    players_way_out(m, FRONT, LOWER, 2.6, "Concrete_Light", low=low)
    for w in gates:
        gate(m, w)
    # The walk across the lower tier, and eight more rows that end in the shade of the upper one.
    d, y = back(LOWER)
    f = SHADE[0].d - 0.1
    y0 = y + LOWER[-1].rise
    band(m, FRONT, *WHOLE, d, y, d, y0, "Concrete_Light", shade=0.8)
    band(m, FRONT, *WHOLE, d, y0, f, y0, "Concrete_Light", shade=0.82)
    band(m, FRONT, *WHOLE, f, y0, f, SHADE[0].y, "Concrete_Light", shade=0.7)
    where = spokes(NEAR_WAYS, FAR_WAYS)
    lounge = ways_at(spokes([8.0], []), SHADE, 5.6, 0, 7)
    ways = [w for w in ways_at(where, SHADE, 1.7, 0, 4) if all(abs(w.s - g.s) > 9 for g in lounge)]
    blocks = spoked(flanked(where, spokes([1, 2, 3.6, 5.5], [0.5, 2.5, 4.6]), 2.2), 0.5, SECTIONS)
    tier(m, FRONT, SHADE, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Grey", ways=ways + lounge, ao=lambda k: 0.88 - 0.42 * k, low=low, pitch=0.72, row0=len(LOWER))
    if low:
        underlay(m, FRONT, *WHOLE, SHADE)
    for w in ways:
        way_in(m, FRONT, SHADE, w, frame="Concrete_Light", shade=0.7, high=1.6, parapet=0.3)
        plate(m, SHADE, w, 0.95)
    for w in lounge:
        corner_lounge(m, w)
    d, y = back(SHADE)
    band(m, FRONT, *WHOLE, d, y, d, 12.6, "Concrete_Dark", shade=0.4)

    # The upper tier hangs over the last of those rows.
    f = EDGE
    band(m, FRONT, *WHOLE, f, 9.35, back(SHADE)[0], 11.6, "Concrete_Dark", shade=0.4)
    a, b = VIP, L - VIP
    band(m, FRONT, a, b, f, 9.35, f, 11.25, "Concrete_Dark")
    band(m, FRONT, a, b, f, 11.25, f + 0.2, 11.25, "Concrete_Light", shade=0.9)
    band(m, FRONT, a, b, f + 0.2, 11.25, f + 0.2, UPPER[0].y, "Concrete_Light", shade=0.7)
    band(m, FRONT, a, b, f + 0.2, UPPER[0].y, UPPER[0].d, UPPER[0].y, "Concrete_Dark")
    m.at("Hook_LED_Ribbon")
    band(m, FRONT, a, b, f - 0.05, 9.6, f - 0.05, 10.7, "LED_Perimeter", uv=1.0)
    m.at("Bowl_Structure")
    ways = ways_at(where, UPPER, 1.8, 2, 7)
    box, box_too = Way(0, VIP, 0, 5), Way(L, VIP, 0, 5)
    blocks = spoked(flanked(where, spokes(RAILS, RAILS), 2.35), 0.55, SECTIONS, visitors)
    tier(m, FRONT, UPPER, blocks, crowd, seat=upper_seats(blocks), aisle="Aisle_Grey", ways=[*ways, box, box_too], index=1, ao=lambda k: 0.98 - 0.1 * k, low=low, pitch=0.7)
    if low:
        band(m, FRONT, *WHOLE, UPPER[0].d, UPPER[0].y - 0.7, back(UPPER)[0], back(UPPER)[1] - 0.4, "Concrete_Dark", shade=0.6)
    for w in ways:
        way_in(m, FRONT, UPPER, w, frame="Concrete_Light", shade=0.85, high=2.1, parapet=0.45)
        plate(m, UPPER, w, 1.0)
    # Glass over the tunnel, set back under a slim blue canopy.
    g = UPPER[6].d - 0.05
    top = UPPER[6].y + 0.35
    band(m, FRONT, -VIP, VIP, g, 8.4, g, top, "Glass_Exec_Box")
    band(m, FRONT, -VIP, VIP, g - 1.3, top, g + 0.4, top, "Concrete_Dark", shade=0.6)
    band(m, FRONT, -VIP, VIP, g - 1.3, top, g - 1.3, top + 0.4, "Plate_Blue")
    band(m, FRONT, -VIP, VIP, g - 1.3, top + 0.4, g + 0.4, top + 0.4, "Concrete_Light", shade=0.85)
    for s in (-VIP, VIP):
        p, q = FRONT.at(s, f), FRONT.at(s, g)
        m.quad("Concrete_Light", (p[0], 9.35, p[1]), (q[0], 9.35, q[1]), (q[0], top, q[1]), (p[0], 11.25, p[1]), shade=0.8)
    # The walk across the upper tier with its low wall.
    d, y = back(UPPER)
    f = BACK[0].d - 0.1
    y0 = y + UPPER[-1].rise
    band(m, FRONT, *WHOLE, d, y, d, y0, "Concrete_Light", shade=0.7)
    band(m, FRONT, *WHOLE, d, y0, f, y0, "Concrete_Light", shade=0.75)
    band(m, FRONT, *WHOLE, f, y0, f, BACK[0].y + 0.2, "Concrete_Light", shade=0.85)
    band(m, FRONT, *WHOLE, f, BACK[0].y + 0.2, f + 0.15, BACK[0].y + 0.2, "Concrete_Light", shade=0.95)
    blocks = clipped(spoked(spokes(range(1, 14), range(1, 14)), 0.55, SECTIONS, visitors))
    ways = ways_at(spokes([0.5, 1.5, 2.5, 3.5], [0.5, 2.5, 4.5]), BACK, 1.6, 0, 4)
    tier(m, FRONT, BACK, blocks, crowd, seat=back_seats(blocks), aisle="Aisle_Grey", ways=ways, index=1, ao=lambda k: 0.86 - 0.24 * k, low=low, pitch=0.72, row0=len(UPPER))
    if low:
        band(m, FRONT, *WHOLE, BACK[0].d, BACK[0].y - 0.7, BACK[5].d, BACK[5].y - 0.7, "Concrete_Dark", shade=0.55)
    for w in ways:
        way_in(m, FRONT, BACK, w, frame="Concrete_Light", shade=0.8, high=2.1, parapet=0.5)
    desks(m, blocks)
    rails(m, low)
    behind(m)


def floor(m: Mesh):
    """The blue floor between the turf and the stands, wide behind the goals, and grass where the dugouts are."""
    outer = np.array([FRONT.at(s, 0.1) for s in FRONT.k[:-1]])
    outer = np.concatenate([outer, outer[:1]])
    inner = np.clip(outer, [-59.6, -41.2], [59.6, 41.2])
    apron(m, "Floor_Blue", [inner, outer], -0.05)
    m.quad("Verge", (-14, -0.03, 47.4), (14, -0.03, 47.4), (14, -0.03, 41), (-14, -0.03, 41))


def plate(m: Mesh, rows, w: Way, high):
    """A plain blue sign over a way in."""
    r = rows[w.last]
    d = r.d + r.go - 0.1
    a, b = w.sides(FRONT, d)
    top = r.y + r.rise + 0.3
    p = lambda s, y: (*FRONT.at(s, d)[:1], y, *FRONT.at(s, d)[1:])
    m.quad("Plate_Blue", p(a, top - high), p(b, top - high), p(b, top), p(a, top), shade=0.9)


def gate(m: Mesh, w: Way):
    """The way for ambulances and trucks in a corner, under a plain blue board."""
    a, b = w.sides(FRONT, 0)
    d1 = LOWER[w.last].d + LOWER[w.last].go
    top = LOWER[w.last].y + 0.75
    p = lambda s, d, y: (FRONT.at(s, d)[0], y, FRONT.at(s, d)[1])
    m.quad("Asphalt", p(a, -0.1, 0.02), p(b, -0.1, 0.02), p(b, 2.0, 0.02), p(a, 2.0, 0.02), shade=0.8)
    m.quad("Void", p(a, -0.03, 0), p(b, -0.03, 0), p(b, -0.03, 2.9), p(a, -0.03, 2.9))
    m.quad("Plate_Blue", p(a - 0.4, -0.06, 2.9), p(b + 0.4, -0.06, 2.9), p(b + 0.4, -0.06, top), p(a - 0.4, -0.06, top))
    for s in (a - 0.4, b):
        m.quad("Wall_Blue", p(s, -0.06, 0), p(s + 0.4, -0.06, 0), p(s + 0.4, -0.06, 2.9), p(s, -0.06, 2.9), shade=0.9)
    m.quad("Concrete_Light", p(a - 0.4, -0.06, top), p(b + 0.4, -0.06, top), p(b, d1, top), p(a, d1, top), shade=0.8)
    for s in (a - 0.2, b + 0.2):
        m.quad("Concrete_Light", p(s, -0.06, 0), p(s, d1, 0), p(s, d1, top), p(s, -0.06, top), shade=0.75)


def corner_lounge(m: Mesh, w: Way):
    """White rooms with a balcony at the back of the lower tier, in the two corners of the main stand."""
    d0, d1 = SHADE[0].d - 0.1, back(SHADE)[0] - 0.4
    a, b = w.sides(FRONT, d0)
    y = 7.0
    band(m, FRONT, a, b, d0, 5.0, d0, y, "Plate_Blue", shade=0.8)
    band(m, FRONT, a, b, d0, y, d0, y + 0.95, "Window_Strip", shade=0.9)
    band(m, FRONT, a, b, d0, y, d1 - 2, y, "Concrete_Light", shade=0.6)
    band(m, FRONT, a, b, d1 - 2, y, d1 - 2, y + 2.6, "Pavilion", shade=0.6)
    for f in (0.15, 0.45, 0.75):
        s = a + (b - a) * f
        band(m, FRONT, s, s + 1.3, d1 - 2.03, y, d1 - 2.03, y + 2.0, "Void")
    band(m, FRONT, a, b, d1 - 2, y + 2.6, d1 + 0.4, y + 2.7, "Concrete_Dark", shade=0.5)


def desks(m: Mesh, blocks):
    """Rows of desks for the press, high in the middle of the main stand."""
    for b, (x, z) in zip(blocks[:-1], middles(blocks[:-1])):
        if z < 0 or abs(x) > 34:
            continue
        for i in (8, 11, 14, 17):
            r = BACK[i]
            band(m, FRONT, b.side("a", r.d), b.side("b", r.d), r.d + 0.02, r.y, r.d + 0.02, r.y + 1.0, "Desk", shade=0.8)
            band(m, FRONT, b.side("a", r.d), b.side("b", r.d), r.d + 0.02, r.y + 1.0, r.d + 0.42, r.y + 1.0, "Desk", shade=0.95)


def rails(m: Mesh, low):
    """Railings along both walks and the front of the upper tier, and up the aisles that split the ground into parts."""
    count = 60 if low else 120

    def along(d, y, posts=True):
        s = np.linspace(0, L, count + 1)
        p = np.array([[FRONT.at(v, d)[0], y, FRONT.at(v, d)[1]] for v in s])
        for a, b in zip(p[:-1], p[1:]):
            m.beam("Rail", a + [0, 0.95, 0], b + [0, 0.95, 0], 0.035, 3)
        for a in p[:-1] if posts and not low else ():
            m.beam("Rail", a, a + [0, 0.95, 0], 0.03, 3)

    along(back(LOWER)[0] + 0.1, back(LOWER)[1] + 0.4)
    along(back(UPPER)[0] + 0.1, back(UPPER)[1] + 0.48)
    for g in spokes(RAILS, RAILS):
        foot = lambda r: np.array([FRONT.at(spoke(g, r.d), r.d)[0], r.y, FRONT.at(spoke(g, r.d), r.d)[1]])
        for rows, top in ((UPPER, None), (BACK, room(spoke(g, 30.0)) - 1)):
            q = [r for r in rows if top is None or r.d < top]
            for h in (1.0, 1.9):
                m.beam("Rail", foot(q[0]) + [0, h, 0], foot(q[-1]) + [0, h, 0], 0.04, 3)
            for r in q[:: 6 if low else 2]:
                m.beam("Rail", foot(r), foot(r) + [0, 1.9, 0], 0.035, 3)


# --------------------------------------------------------------------------
# The blades, and what hangs between them. `r` is metres behind the edge of the roof along a blade.
def at(i, r, y, aside=0.0):
    p = INNER_[i % COUNT] + OUT[i % COUNT] * r + SIDEWAYS[i % COUNT] * aside
    return np.array([p[0], y, p[1]])


def roof_y(i, bay, r):
    """The top of the roof next to blade `i`, on the side of the given bay."""
    i %= COUNT
    r1 = SHELL_AT[i] - 5.0
    return EAVES_[i] + (TOP_[bay % COUNT] - 0.35 - EAVES_[i]) * min(1.0, max(0.0, r - 0.3) / r1)


def under(i, r):
    """The ceiling: level at the front, then some two metres under the roof."""
    i %= COUNT
    top = min(roof_y(i, i, r), roof_y(i, i + 1, r))
    return max(24.3, top - 2.3) if r > 7 else 24.3 + (max(24.3, min(roof_y(i, i, 7), roof_y(i, i + 1, 7)) - 2.3) - 24.3) * r / 7


# The outer edge of a blade: how far short of its widest place it is, by height.
LEAN = ([3.0, 3.4, 10.0, 17.0, 23.0, 29.0, 35.7], [-4.7, -4.6, -2.5, -0.7, 0.0, -0.2, -1.1])
# How the top of a blade climbs from the edge of the roof to its tip.
CLIMB = ([0, 0.2, 0.4, 0.5, 0.6, 0.75, 0.85, 0.95, 1.0], [0, 0.07, 0.23, 0.35, 0.47, 0.68, 0.82, 0.955, 1.0])
CREST = 27.3


def last_row(i):
    """The height of the highest row in front of blade `i`."""
    s = np.linspace(0, L, 1500, endpoint=False)
    p = np.array([FRONT.at(v, INSET) for v in s])
    v = s[np.argmin(((p - INNER_[i]) ** 2).sum(1))]
    return [r.y + r.rise for r in BACK if r.d + r.go <= room(v)][-1]


LAST = np.array([last_row(i) for i in range(13)])
LAST = np.concatenate([LAST, LAST[-2::-1], LAST, LAST[-2::-1]])


def behind(m: Mesh):
    """The grey wall behind the last row, with a column at every blade."""
    for k in range(COUNT):
        a, b = (k - 1) % COUNT, k
        q = [at(i, DEEP_[i], y) for i, y in ((a, LAST[a] - 1.2), (b, LAST[b] - 1.2))]
        t = [at(i, DEEP_[i], under(i, DEEP_[i]) + 0.3) for i in (a, b)]
        m.quad("Concrete_Light", q[0], q[1], t[1], t[0], shade=0.62)
        lo, hi = at(k, DEEP_[k] - 0.5, LAST[k] - 1), at(k, DEEP_[k] - 0.5, under(k, DEEP_[k]))
        m.beam("Concrete_Light", lo, hi, 0.55, 4, shade=0.7)


def roof(m: Mesh, low: bool):
    for k in range(COUNT):
        a, b = (k - 1) % COUNT, k
        m.at(f"Cutaway_{SIDE[k]}_Roof")
        ra, rb = SHELL_AT[a] - 5.0, SHELL_AT[b] - 5.0
        # Dark sheets, a brown strip and a white line along the edge.
        line = lambda f, lift=0.0: [at(a, 0.3 + (ra - 0.3) * f, roof_y(a, k, 0.3 + (ra - 0.3) * f) + lift), at(b, 0.3 + (rb - 0.3) * f, roof_y(b, k, 0.3 + (rb - 0.3) * f) + lift)]
        m.grid("Roof_Strip", [line(0), line(0.05)])
        m.grid("Roof_Line", [line(0.05), line(0.058)])
        m.grid("Roof_Sheet", [line(f) for f in ((0.058, 1) if low else (0.058, 0.5, 1))])
        # The pale shell rolls over the back of the roof and down to a lip.
        top = TOP_[k]
        tall = top - SHELL_FOOT
        section = [(5.0, 0.35), (3.4, 0.0), (2.0, 0.03), (0.85, 0.125), (0.2, 0.27), (0.0, 0.46), (0.25, 0.74), (0.9, 1.0)]
        section = section[::2] + section[-1:] if low else section
        rows = [[at(a, SHELL_AT[a] - d, top - (h if j == 0 else h * tall)), at(b, SHELL_AT[b] - d, top - (h if j == 0 else h * tall))] for j, (d, h) in enumerate(section)]
        m.grid("Shell", rows, smooth=True)
        lip = [[at(i, SHELL_AT[i] - d, y) for i in (a, b)] for d, y in ((0.9, SHELL_FOOT), (3.4, SHELL_FOOT + 0.3))]
        m.grid("Shell", lip, shade=0.55)
        if banner(k):
            wide = np.linalg.norm(rows[0][0] - rows[0][1])
            e = 1.5 / wide
            mix = lambda r, f: r[0] * (1 - f) + r[1] * f
            n = np.array([OUT[a][0] + OUT[b][0], 0.3, OUT[a][1] + OUT[b][1]])
            n *= 0.14 / np.linalg.norm(n)
            cloth = [[mix(r, e) + n, mix(r, 1 - e) + n] for r in rows[2 if low else 3 :]]
            m.grid("Shell_Blue", cloth, smooth=True)
        ceiling(m, a, b, low)
        fascia(m, a, b, k, low)
    for i in range(COUNT):
        blade(m, i, low)
    screens(m)


def banner(k):
    """Plain blue sheets hang on the shells round the right end, where the real ones carry adverts."""
    x, z = (INNER_[(k - 1) % COUNT] + INNER_[k]) / 2
    return x > 60 and z < 36


def ceiling(m: Mesh, a, b, low):
    steps = lambda i: (0.3, 7.0, DEEP_[i])
    rows = [[at(i, steps(i)[n], under(i, steps(i)[n])) for i in (a, b)] for n in range(3)]
    m.grid("Ceiling_Front", rows[:2], shade=0.95)
    m.grid("Ceiling", rows[1:], shade=np.array([[0.9, 0.9], [0.62, 0.62]]))


def fascia(m: Mesh, a, b, k, low):
    """The blue band round the opening, and the floodlights under it."""
    q = min(k % 25, 25 - k % 25)
    name = "Fascia_Stripe" if q in (2, 5, 9, 11) else "Fascia_Blue"
    lo, hi = [at(i, -0.25, 24.25) for i in (a, b)], [at(i, -0.05, 27.5) for i in (a, b)]
    m.quad(name, lo[0], lo[1], hi[1], hi[0], uv=(0, 0, 1, 1))
    m.quad("Fascia_Blue", hi[0], hi[1], at(b, 0.5, 27.5), at(a, 0.5, 27.5), shade=0.9)
    m.quad("Lamp_Bar", at(a, 0.5, 27.5), at(b, 0.5, 27.5), at(b, 0.5, 26.0), at(a, 0.5, 26.0))
    m.quad("Lamp_Bar", lo[0], lo[1], at(b, 1.2, 24.3), at(a, 1.2, 24.3), shade=0.7)
    p, r = at(a, 1.0, 23.75), at(b, 1.0, 23.75)
    # The free camera starts right behind the middle of the main stand's lamps, so those lie flat under the roof.
    flat = abs(p[0] + r[0]) < 2 and p[2] > 0
    if flat:
        p, r = p + [0, 0.42, 0], r + [0, 0.42, 0]
    m.beam("Lamp_Bar", p, r, 0.09, 3)
    wide = np.linalg.norm(r - p)
    out = np.array([OUT[a][0] + OUT[b][0], 0, OUT[a][1] + OUT[b][1]]) / 2
    along = (r - p) / wide
    count = 2 if low else 5 if wide > 8 else 2
    for g in range(count):
        c = p + along * wide * (0.22 + 0.56 * (g + 0.5) / count if wide > 8 else (g + 0.5) / count)
        w = along * (0.75 if low else 0.45)
        if flat:
            m.quad("Floodlight_Emissive", c - w - out * 0.42, c + w - out * 0.42, c + w + out * 0.2, c - w + out * 0.2)
            continue
        m.quad("Floodlight_Emissive", c - w - out * 0.42 + [0, -0.5, 0], c + w - out * 0.42 + [0, -0.5, 0], c + w - out * 0.12 + [0, 0.12, 0], c - w - out * 0.12 + [0, 0.12, 0])
        if not low:
            m.quad("Lamp_Bar", c - w + out * 0.1 + [0, -0.5, 0], c + w + out * 0.1 + [0, -0.5, 0], c + w + [0, 0.15, 0], c - w + [0, 0.15, 0])
    if low:
        return
    if q % 2:
        # Small pennants hang from the lamps.
        c = (p + r) / 2 + [0, -0.1, 0]
        m.polygon("Pennant_Red" if q % 4 == 1 else "Pennant_Blue", [c - along * 0.8, c + along * 0.8, c + [0, -2.4, 0]])


def blade(m: Mesh, i, low):
    """One of the fifty: a concrete fin that starts at the edge of the roof, climbs over it and comes down to the street."""
    reach, tip = REACH[i], TIP_[i]
    outer = lambda y: reach + float(np.interp(y, *LEAN))
    end = outer(tip)
    crest = lambda r: CREST + (tip - CREST) * float(np.interp((r - 0.2) / (end - 0.2), *CLIMB))
    foot = min(TOP_[i], TOP_[(i + 1) % COUNT]) - 1.2
    inner = lambda y: reach + float(np.interp(y, [3.0, 10.0, 17.0, 23.0, 40.0], [-9.2, -7.8, -6.6, -6.0, -6.0]))
    r_in = inner(foot)
    # The post, from the street to the tip.
    ys = [STREET - 0.4, 10.0, 17.0, 23.0] if low else [STREET - 0.4, 6.6, 10.0, 13.5, 17.0, 20.0, 23.0, 26.0]
    ys = [y for y in ys if y < foot - 0.8] + [foot]
    top_in = crest(r_in)
    ys += [top_in] if tip - top_in > 0.25 else []
    grid = np.linspace(r_in, end, 60)
    heights = np.array([crest(r) for r in grid])
    left = [inner(y) if y <= foot else r_in for y in ys] + [end]
    if len(ys) > 1 and tip - top_in > 1.2:
        y = (top_in + tip) / 2
        ys, left = [*ys, y], [*left[:-1], float(np.interp(y, heights, grid)), end]
    ys = [*ys, tip]
    right = [outer(y) for y in ys]
    # Knife-edged towards the street, 1.8 m thick behind.
    thick = lambda y, r: 0.28 + (0.92 - 0.28) * min(1.0, max(0.0, (outer(min(y, tip)) - r)) / 4.5)
    m.at("Bowl_Structure")
    tu, tv = m.tile("Blade")
    for s in (-1, 1):
        rows = [[at(i, r, y, s * thick(y, r)) for y, r in zip(ys, side)] for side in (left, right)]
        uv = [[(r / tu, -y / tv) for y, r in zip(ys, side)] for side in (left, right)]
        shade = [[0.72 if y < 5 else 0.9 if y < 12 else 1.0 for y in ys]] * 2
        m.grid("Blade", rows, uv=uv, shade=shade)
    for line, shade in ((right, 1.0), (left, 0.6)):
        rows = [[at(i, r, y, s * thick(y, r)) for y, r in zip(ys, line)] for s in (-1, 1)]
        m.grid("Blade", rows, uv=[[(s * 0.05, -y / tv) for y in ys] for s in (0, 1)], shade=shade)
    # The fin over the roof: a smooth pale beam in front, rough concrete behind.
    node = SIDE[i] if SIDE[i] == SIDE[(i + 1) % COUNT] else ("Near" if INNER_[i][1] > 0 else "Far")
    m.at(f"Cutaway_{node}_Roof")
    low_at = lambda r: min(roof_y(i, i, r), roof_y(i, i + 1, r)) - 0.3
    split = r_in * 0.47
    w = 0.85
    for name, stops in (("Blade_Smooth", np.linspace(0.1, split, 2 if low else 4)), ("Blade", np.linspace(split, r_in, 3 if low else 5))):
        lift = 0.0 if name == "Blade_Smooth" else 0.12
        for s in (-w, w):
            m.grid(name, [[at(i, r, low_at(r), s) for r in stops], [at(i, r, crest(r) + lift, s) for r in stops]])
        m.grid(name, [[at(i, r, crest(r) + lift, s) for r in stops] for s in (-w, w)])
    r0 = 0.1
    m.quad("Blade_Smooth", at(i, r0, low_at(r0), -w), at(i, r0, low_at(r0), w), at(i, r0, crest(r0), w), at(i, r0, crest(r0), -w))
    # Under the ceiling it shows as a deep beam.
    r1, r2 = 6.0, DEEP_[i]
    deep = lambda r: under(i, r) - (0.15 if r < 7 else 1.25)
    for s in (-0.7, 0.7):
        m.quad("Concrete_Light", at(i, r1, deep(r1), s), at(i, r2, deep(r2), s), at(i, r2, under(i, r2) + 0.2, s), at(i, r1, under(i, r1) + 0.2, s), shade=0.55)
    m.quad("Concrete_Light", at(i, r1, deep(r1), -0.7), at(i, r1, deep(r1), 0.7), at(i, r2, deep(r2), 0.7), at(i, r2, deep(r2), -0.7), shade=0.62)
    if not low:
        # A thin ring ties the blades together, and white steps lead down to the lamps.
        r = 11.3
        j = (i + 1) % COUNT
        m.beam("Rail", at(i, r, roof_y(i, i + 1, r) + 0.6), at(j, r, roof_y(j, i + 1, r) + 0.6), 0.09, 4)
        for s in (-1.7, 1.7):
            m.beam("Steel_White", at(i, 0.5, 27.4, s), at(i, 3.6, 28.1, s), 0.05, 3)
            m.beam("Steel_White", at(i, 0.5, 28.4, s), at(i, 3.6, 28.1, s), 0.05, 3)
            m.beam("Steel_White", at(i, 0.5, 27.4, s), at(i, 0.5, 28.4, s), 0.05, 3)
        m.beam("Steel_White", at(i, 0.5, 28.4, -1.7), at(i, 0.5, 28.4, 1.7), 0.05, 3)


def screens(m: Mesh):
    """Two screens in opposite corners, level with the ribbon."""
    for sx, sz, name in ((-1, -1, "NW"), (1, 1, "SE")):
        s = next(v for v in (spoke(g, EDGE) for g in spokes([8.0] * (sz > 0), [8.0] * (sz < 0))) if FRONT.at(v, 0)[0] * sx > 0)
        c, q = FRONT.at(s, EDGE - 0.9), FRONT.at(s, EDGE + 0.1)
        n = q - c
        t = np.array([n[1], -n[0]])
        m.at("Bowl_Structure")
        p = lambda u, y, d=0.0: (c[0] + t[0] * u + n[0] * d, y, c[1] + t[1] * u + n[1] * d)
        w, y0, y1 = 4.6, 8.2, 12.8
        for u in (-w - 0.25, w + 0.25):
            m.quad("Lamp_Bar", p(u, y0 - 0.25, 0.04), p(u, y0 - 0.25, 0.7), p(u, y1 + 0.25, 0.7), p(u, y1 + 0.25, 0.04))
        m.quad("Lamp_Bar", p(-w - 0.25, y0 - 0.25, 0.04), p(w + 0.25, y0 - 0.25, 0.04), p(w + 0.25, y1 + 0.25, 0.04), p(-w - 0.25, y1 + 0.25, 0.04))
        m.quad("Lamp_Bar", p(-w - 0.25, y0 - 0.25, 0.7), p(w + 0.25, y0 - 0.25, 0.7), p(w + 0.25, y1 + 0.25, 0.7), p(-w - 0.25, y1 + 0.25, 0.7))
        for y in (y0 - 0.25, y1 + 0.25):
            m.quad("Lamp_Bar", p(-w - 0.25, y, 0.04), p(w + 0.25, y, 0.04), p(w + 0.25, y, 0.7), p(-w - 0.25, y, 0.7))
        a, b = (-w, w) if np.cross((*t, 0), (*n, 0))[2] < 0 else (w, -w)
        screen(m, name, p(a, y0), p(b, y0), p(b, y1), p(a, y1))


# --------------------------------------------------------------------------
def undercroft(m: Mesh, low: bool):
    """What shows between the blades under the shells: a shaded gallery over pale parapets, windows and doors."""
    m.at("Bowl_Structure")
    for k in range(COUNT):
        a, b = (k - 1) % COUNT, k
        row = lambda f, y: [at(i, f(i), y if np.isscalar(y) else y(i)) for i in (a, b)]
        edge = lambda d: lambda i: REACH[i] - d
        q = min(k % 25, 25 - k % 25)
        hidden = q <= 3 and INNER_[b][1] > 0
        m.grid("Under_Steps", [row(lambda i: 20.0, 12.9), row(lambda i: SHELL_AT[i] - 3.4, SHELL_FOOT + 0.35)], shade=np.array([[0.45, 0.45], [0.85, 0.85]]))
        deep = lambda i: min(24.0, REACH[i] - 10.5)
        m.grid("Concrete_Dark", [row(deep, 10.0), row(deep, 15.2)], shade=0.4)
        m.grid("Concrete_Dark", [row(deep, 10.0), row(edge(8.4), 10.0)], shade=0.6)
        m.grid("Panel", [row(edge(8.6), 8.9), row(edge(8.3), 11.0)])
        m.grid("Panel", [row(edge(8.3), 11.0), row(edge(8.6), 11.0)])
        m.grid("Window_Strip", [row(edge(9.0), 7.5), row(edge(9.0), 8.9)], shade=0.9)
        m.grid("Panel", [row(edge(9.3), 5.6), row(edge(8.7), 7.5)], shade=0.95)
        m.grid("Panel", [row(edge(8.7), 7.5), row(edge(9.0), 7.5)], shade=0.9)
        m.grid("Panel", [row(edge(8.6), 8.9), row(edge(9.0), 8.9)], shade=0.6)
        m.grid("Panel", [row(edge(9.3), 5.6), row(edge(12.2), 5.6)], shade=0.45)
        m.grid("Wall_Blue" if q % 3 == 1 else "Panel", [row(edge(12.0), STREET - 0.4), row(edge(12.0), 5.6)], shade=0.55)
        if not low and not hidden:
            p, r = at(a, REACH[a] - 11.95, STREET), at(b, REACH[b] - 11.95, STREET)
            for f in (0.25, 0.5, 0.75):
                c, w = p + (r - p) * f, (r - p) / np.linalg.norm(r - p) * 0.95
                m.quad("Void", c - w, c + w, c + w + [0, 2.1, 0], c - w + [0, 2.1, 0])
    # Raking beams carry the upper tier out to the blades.
    for i in range(COUNT):
        s = 0.55
        lo, hi = (min(21.0, REACH[i] - 11), 10.0), (SHELL_AT[i] - 2.0, SHELL_FOOT + 0.2)
        for t in (-s, s):
            m.quad("Concrete_Light", at(i, lo[0], lo[1], t), at(i, hi[0], hi[1] - 1.7, t), at(i, hi[0], hi[1], t), at(i, lo[0], lo[1] + 1.8, t), shade=0.6)
        m.quad("Concrete_Light", at(i, lo[0], lo[1], -s), at(i, lo[0], lo[1], s), at(i, hi[0], hi[1] - 1.7, s), at(i, hi[0], hi[1] - 1.7, -s), shade=0.5)


def pavilion(m: Mesh, low: bool):
    """The white building that bulges out behind the main stand, with offices and the guests' entrance."""
    m.at(bundle.OUTWORKS)
    q = curve([(0, 126.2), (14, 125.0), (27, 118.6), (36, 109.0), (42.4, 97.0)], 3 if low else 6)
    q = q[q[:, 1] > 96.9]
    line = np.concatenate([(q * [-1, 1])[::-1][:-1], q])
    grow = lambda e: line * [1 + e / 42, 1] + np.stack([np.zeros(len(line)), (line[:, 1] - 97) / 29 * e], 1)
    levels = [(STREET - 0.2, 7.2, "Window_Strip", 0.0), (7.2, 9.0, "Pavilion", 0.9), (9.0, 11.6, "Window_Strip", 0.3), (11.6, 13.4, "Pavilion", 1.3), (13.4, 16.0, "Window_Strip", 0.6), (16.0, 20.0, "Pavilion", 1.7)]
    for j, (y0, y1, name, e) in enumerate(levels):
        m.wall(name, grow(e), y0, y1)
        if j:
            for y, up in ((y0, 0.6), (y1, 0.95)):
                if name == "Pavilion":
                    p, r = grow(e), grow(e - 1.2)
                    m.grid("Pavilion", [[(x, y, z) for x, z in p], [(x, y, z) for x, z in r]], shade=up)
    top = grow(1.7)
    m.wall("Pavilion", [(-44.1, 97.0), (44.1, 97.0)], STREET, 20.0, shade=0.8)
    # The roof, with the well for the machines in its middle.
    c = np.array([0, 97.0])
    for (x0, z0), (x1, z1) in zip(top[:-1], top[1:]):
        m.slab("Pavilion", [(x0, z0), (x1, z1), (x1 * 0.24, 116.0 if abs(x1) < 40 else 97), (x0 * 0.24, 116.0 if abs(x0) < 40 else 97)], 19.9)
    for sx in (-1, 1):
        m.slab("Pavilion", [(sx * 10.6, 97.0), (sx * 10.6, 116.0), (sx * 43.9, 97.0)], 19.92)
        m.slab("Glass_Exec_Box", [(sx * 28.5, 104), (sx * 33.0, 104), (sx * 31.0, 112), (sx * 28.5, 114)], 20.0, shade=0.6)
    m.box("Rail", (-10.6, 18.6, 97.2), (10.6, 18.9, 116), skip="y", shade=0.8)
    m.box("Steel_Grey", (-4.5, 18.9, 100), (4.0, 20.6, 111), skip="y", shade=0.9)


def tubes(m: Mesh, low: bool):
    """Grey tube roofs over the turnstiles, on the far side and at both ends."""
    m.at(bundle.OUTWORKS)
    for a, b in (((-34, -98), (-5, -98)), ((5, -98.4), (24, -97)), ((37, -96), (50, -94.5)), ((-58, -90.6), (-44, -93.6)), ((-134.5, -19), (-134.5, 14)), ((139, -10), (139, 17))):
        p, q = np.array([a[0], 6.5, a[1]], float), np.array([b[0], 6.5, b[1]], float)
        m.beam("Tube", p, q, 1.05, 6 if low else 10)
        for e in (p, q):
            m.beam("Tube", e, e + (p - q) / np.linalg.norm(p - q) * (0.02 if e is p else -0.02), 1.05, 8)
        for f in np.linspace(0.06, 0.94, 3 if low else 5):
            c = p + (q - p) * f
            m.beam("Steel_Grey", c - [0, 6.5 - STREET, 0], c, 0.16, 4)


def site(m: Mesh, low: bool):
    """The streets round the ground, the motorway that dives under it, blocks of flats and the rugby ground next door."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1972)
    turn = np.linspace(0, 2 * math.pi, 65)
    ring = lambda rx, rz: np.stack([np.cos(turn) * rx, np.sin(turn) * rz], 1)
    foot = np.array([hit(np.zeros(2), np.array([math.cos(t), math.sin(t)]), np.concatenate([INNER_ + OUT * (REACH - 13)[:, None]] * 2)[: COUNT + 1]) for t in turn])
    foot = np.stack([np.cos(turn) * foot, np.sin(turn) * foot], 1)
    apron(m, "Square", [foot, ring(150, 122)], STREET)
    apron(m, "Street", [ring(150, 122), ring(300, 280), ring(760, 720)], STREET - 0.02, shade=0.95)

    def strip(name, a, b, wide, y, shade=1.0):
        a, b = np.array(a, float), np.array(b, float)
        n = np.array([a[1] - b[1], b[0] - a[0]]) / np.linalg.norm(b - a) * wide / 2
        long = np.linalg.norm(b - a)
        tu, tv = m.tile(name)
        p = lambda v: (v[0], y, v[1])
        m.quad(name, p(a - n), p(b - n), p(b + n), p(a + n), uv=(0, 0, long / tu, wide / tv), shade=shade)

    strip("Grass_Park", (62, 134), (215, 8), 26, STREET + 0.02)
    strip("Sand", (34, 158), (124, 84), 20, STREET + 0.05)
    strip("Square", (-265, 40), (-140, 30), 46, STREET + 0.03, 1.1)
    strip("Motorway", (88, -138), (186, -258), 74, STREET + 0.03)
    strip("Street", (186, -258), (420, -545), 74, STREET + 0.03, 0.8)
    for z in (190, 330):
        strip("Grass_Park", (-140, z + 60), (420, z - 40), 60, STREET + 0.01)
    # Flats, long and low, about seven floors each: place, size and angle.
    blocks = [(-132, -86, 78, 14, 20, -0.73, 1), (-183, -80, 46, 14, 20, 1.0, 1), (-160, -124, 96, 14, 20, -0.7, 0), (-75, -168, 58, 44, 24, -0.65, 0), (-22, -226, 92, 24, 24, -0.72, 0), (-232, -66, 72, 50, 23, -0.3, 0), (-345, -62, 130, 16, 23, -0.2, 0), (-335, -22, 90, 30, 21, 0.2, 0), (-305, -130, 170, 20, 24, -0.25, 0), (-110, -290, 130, 22, 24, -0.3, 0), (92, -262, 60, 70, 24, -0.9, 0), (12, -160, 92, 10, 17, -0.72, 2), (30, -215, 44, 26, 17, 0.9, 2), (250, -14, 88, 34, 22, -0.6, 0), (232, 62, 60, 30, 20, 0.2, 0), (128, 145, 72, 14, 18, 0.2, 1), (165, 190, 40, 22, 25, 1.4, 0), (66, 172, 42, 20, 18, -0.5, 0), (20, 245, 34, 24, 27, 1.2, 0), (88, 232, 34, 16, 25, 1.0, 0), (-38, 250, 48, 22, 24, 1.2, 0), (-95, 236, 104, 14, 20, -0.3, 0), (-128, 295, 30, 24, 24, 0.5, 0), (330, 90, 26, 74, 20, -0.3, 0), (300, -40, 24, 90, 21, -0.4, 0), (370, -96, 150, 26, 25, 1.05, 0), (-30, 330, 60, 30, 24, 0.4, 0), (120, 300, 60, 18, 22, -0.3, 0)]
    for x, z, w, d, high, a, kind in blocks[:: 2 if low else 1]:
        flats(m, ("Flats_Stone", "Flats_Brick", "Panel")[kind], "Flats_Roof", x, z, w, d, STREET, high, a, 0.95)
        if kind < 2 and w > 40 and not low:
            flats(m, "Flats_Roof", "Flats_Roof", x, z, w - 3, max(4, d - 4), STREET + high - 0.6, 3.0, a, 0.8)
    flats(m, "Shed_Wall", "Shed_Roof", 190, -114, 118, 24, STREET, 10, -0.72)
    flats(m, "Window_Strip", "Shed_Roof", 176, -160, 104, 15, STREET, 17, -0.72, 0.9)
    neighbour(m, low)
    # Rows of trees along the streets.
    lines = [((58, 122), (205, 2), 13), ((78, 146), (222, 26), 13), ((-196, -14), (-88, -112), 10), ((-186, -2), (-128, -58), 6), ((-58, 122), (-30, 196), 7), ((-74, 204), (-46, 222), 3), ((60, -120), (24, -186), 6), ((110, -232), (176, -330), 8), ((-300, -20), (-196, 6), 7), ((10, 170), (50, 200), 4)]
    for a, b, count in lines:
        for f in np.linspace(0, 1, count // 2 if low else count):
            x, z = np.add(a, np.subtract(b, a) * f) + rng.uniform(-1.5, 1.5, 2)
            m.tree(x, z, STREET, rng.uniform(9, 14), rng)
    for _ in range(14 if low else 46):
        x, z = rng.uniform(-60, 330), rng.uniform(205, 370)
        m.tree(x, z, STREET, rng.uniform(8, 14), rng)


def neighbour(m: Mesh, low):
    """The ground next door in its pale skin that rises and falls."""
    outer = np.array([(-160, 33), (-130, 48), (-100, 90), (-72, 126), (-68, 155), (-88, 190), (-128, 214), (-172, 225), (-208, 212), (-236, 172), (-252, 126), (-255, 88), (-238, 58), (-200, 40)], float)
    c = np.array([-161, 128.0])
    ang = np.arctan2(outer[:, 1] - c[1], outer[:, 0] - c[0])
    order = np.argsort(ang)
    turn = np.linspace(-math.pi, math.pi, 25 if low else 57)
    far = np.interp(turn, ang[order], np.linalg.norm(outer - c, axis=1)[order], period=2 * math.pi)
    way = np.stack([np.cos(turn), np.sin(turn)], 1)
    hole = np.array([hit(np.zeros(2), w, np.array([(8, -80), (65, 42), (-10, 78), (-66, -42), (8, -80)], float)) for w in way])
    wave = 21 + 4.5 * np.cos(turn * 2 + 0.9)
    line = lambda f, y: np.stack([c[0] + way[:, 0] * f, np.broadcast_to(y, len(turn)), c[1] + way[:, 1] * f], 1)
    rows = [line(far - 5, STREET + 2.5), line(far, STREET + 9), line(far - 4, wave - 1.5), line(far - 12, wave), line(hole + (far - hole) * 0.35, wave - 1.0), line(hole, wave - 4)]
    m.grid("Neighbour_Skin", rows, smooth=True)
    m.grid("Neighbour_Stand", [line(hole, wave - 4.4), line(hole * 0.98, 12), line(hole * 0.8, STREET + 0.5)], shade=0.7)
    m.slab("Neighbour_Pitch", [(c[0] + x, c[1] + z) for x, z in ((8, -72), (57, 38), (-10, 70), (-58, -38))], STREET + 0.6)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-54.0, -39.9), (54.0, -39.9)])
    pitch_boards(m, "Right", [(58.6, -35.5), (58.6, 35.5)])
    pitch_boards(m, "Left", [(-58.6, 35.5), (-58.6, -35.5)])
    pitch_boards(m, "Near", [(50.0, 40.6), (17.5, 40.6)])
    pitch_boards(m, "Near_Left", [(-17.5, 40.6), (-50.0, 40.6)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    undercroft(m, low)
    roof(m, low)
    pavilion(m, low)
    tubes(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "Parc des Princes",
    "aliases": ["Le Parc des Princes", "Parc des Princes Stadium", "Stade du Parc des Princes"],
    "clearance": {"clearance_x": 27.0, "clearance_z": 13.5},
    "capacity": 47929,
    "nameless": True,
    "cameras": {
        "stadium_pan": {"orbit_radius": 46.0, "height_y": 21.0, "target_y": 14.0, "start_angle_deg": 58.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [-58.0, 3.0, -2.0], "aim": [-90.0, 6.0, -4.0]},
        "crowd_away": {"pos": [50.0, 9.0, -20.0], "aim": [88.0, 16.0, -50.0]},
    },
    "led_boards": [
        {"node": "Hook_LED_Far", "repeat_x": 3.0},
        {"node": "Hook_LED_Right", "repeat_x": 2.0},
        {"node": "Hook_LED_Left", "repeat_x": 2.0},
        {"node": "Hook_LED_Near", "repeat_x": 1.0},
        {"node": "Hook_LED_Near_Left", "repeat_x": 1.0},
        {"node": "Hook_LED_Ribbon", "repeat_x": 16.0},
    ],
    "emissive_night": [
        {"material": "LED_Perimeter", "day": 0.75, "night": 1.0},
        {"material": "Scoreboard_Screen", "day": 0.85, "night": 1.0},
        {"material": "Floodlight_Emissive", "day": 0.12, "night": 1.35},
        {"material": "Glass_Exec_Box", "day": 0.05, "night": 0.8},
        {"material": "Window_Strip", "day": 0.0, "night": 0.7},
        {"material": "Fascia_Blue", "day": 0.0, "night": 0.35},
        {"material": "Fascia_Stripe", "day": 0.0, "night": 0.35},
        # Grass colours the light from below, so the pale underside gets some grey of its own.
        {"material": "Ceiling_Front", "day": 0.25, "night": 0.05},
    ],
    "no_shadow_cast": ["Glass_Exec_Box", "Floodlight_Emissive", "Rail", "Lamp_Bar", "Steel_White", "Shell_Blue", "Pennant_Red", "Pennant_Blue", bundle.SITE],
    # The street, and half the size of the opening in it that the stands cover, for the Club Estate.
    "estate": {"street": STREET, "well": [90.0, 57.0], "hide": [bundle.SITE]},
    "floodlights": [[-40.0, 26.0, -49.0], [40.0, 26.0, -49.0], [-40.0, 26.0, 49.0], [40.0, 26.0, 49.0]],
}


def boarded() -> Image.Image:
    """Concrete cast against boards: level pours with a joint between them, and streaks of rain."""
    h = w = 512
    v = 0.86 + (textures.noise((h, w), 5, 72) - 0.5) * 0.16
    v += np.repeat((textures.noise((1, w), 60, 73) - 0.5) * 0.1, h, 0)
    for k in range(4):
        y = k * h // 4
        v[y : y + 128] *= 0.95 + 0.07 * ((k * 37) % 10) / 10
        v[y : y + 5] *= 0.72
        v[y + 5 : y + 26] *= np.linspace(0.93, 1, 21)[:, None]
    for x in range(0, w, 16):
        v[:, x] *= 0.95
    rng = np.random.default_rng(50)
    for _ in range(46):
        x, y, n = rng.integers(0, w), rng.integers(0, h - 60), rng.integers(20, 60)
        v[y : y + n, x : x + 2] *= 0.88
    return textures.grey(v)


def stripes() -> Image.Image:
    """Three level stripes on blue."""
    im = Image.new("RGB", (128, 64), (26, 63, 134))
    d = ImageDraw.Draw(im)
    for y, c in ((16, (236, 236, 236)), (27, (200, 32, 47)), (42, (236, 236, 236))):
        d.rectangle((6, y, 121, y + (6 if c[1] > 100 else 10)), fill=c)
    return im


def lanes() -> Image.Image:
    """Six lanes with dashes and some traffic."""
    rng = np.random.default_rng(16)
    im = np.repeat((0.8 + textures.noise((256, 256), 6, 16) * 0.2)[..., None], 3, 2)
    for k in range(6):
        y = k * 256 // 6
        im[y : y + 2, :: 1] *= 1.0
        for x in range(0, 256, 64):
            im[y : y + 3, x : x + 26] = 1.7
        for x in range(8, 256, 64):
            if rng.random() < 0.5:
                im[y + 12 : y + 31, x : x + 34] = rng.choice([[1.7, 1.7, 1.7], [0.5, 0.5, 0.55], [1.2, 1.25, 1.3], [0.4, 0.6, 1.2]])
                im[y + 14 : y + 29, x + 20 : x + 27] = 0.35
    return Image.fromarray(np.clip(im * 150, 0, 255).astype("u1"))


def lattice_skin() -> Image.Image:
    """Thin ribs that cross at a slant over a dark ground."""
    w, h = 256, 192
    u, v = np.meshgrid(np.arange(w) / w, np.arange(h) / h)
    near = np.minimum(abs((u * 5 + v * 2) % 1 - 0.5), abs((u * 5 - v * 2) % 1 - 0.5))
    return textures.grey(np.where(near < 0.17, 0.98, 0.52) * (0.95 + textures.noise((h, w), 4, 8) * 0.08))


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "boarded": boarded(),
        "stripes": stripes(),
        "lanes": lanes(),
        "lattice": lattice_skin(),
        "stone_front": textures.windows(5, 4, wall=(214, 200, 172), pane=(66, 72, 80), frame=(238, 234, 224)),
        "brick_front": textures.windows(5, 4, wall=(166, 92, 66), pane=(58, 64, 72), frame=(226, 218, 200)),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="parc-des-princes", half=(52.5, 34.0), meta=META, played=[(105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
