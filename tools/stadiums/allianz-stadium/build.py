#!/usr/bin/env python3
"""Builds the Allianz Stadium bundle: `python3 tools/stadiums/allianz-stadium/build.py`.

The ground in Turin: a sunken bowl in two tiers, a white roof that hangs from two
leaning masts, bellied trusses round a square-cornered opening, and a skin of grey
and white panels that swells under the eaves. Heights and depths follow the section
and the drawings that the roof's engineers published. Photos were only looked at.
The cameras sit in the west, so the far side of the TV picture is the east, the left
end is north and the right end is south.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from groundkit import bundle, textures  # noqa: E402
from groundkit.materials import COMMON, SEATED  # noqa: E402
from groundkit.mesh import Mesh  # noqa: E402
from groundkit.oval import Oval, apron, flats, outline, ringed, shell, verge  # noqa: E402
from groundkit.stands import Crowd, Way, back, band, pitch_boards, rake, screen, tier, underlay, way_in  # noqa: E402

# White seats turn black by steps towards the corners and the back, a few more in every block.
SHARES = (0.0, 0.16, 0.42, 0.7, 0.9)
MIXED = {**SEATED, "colour": "#e9eaec", "seats": 32}

MATERIALS = {
    **COMMON,
    "Seats_White": {**SEATED, "colour": "#e9eaec"},
    **{f"Seats_Mixed_{k}": {**MIXED, "map": f"seat_mix_{k}"} for k in range(1, len(SHARES))},
    "Aisle_Grey": {"map": "aisle_plain", "rough": 0.85, "colour": "#a6a8ac", "tile": 1.0},
    "Fascia_Black": {"rough": 0.5, "metal": 0.1, "colour": "#1d1f23"},
    "Back_Dark": {"map": "ribbed", "rough": 0.8, "metal": 0.1, "colour": "#4a4d53", "tile": 5.0},
    "Glass_Rail": {"rough": 0.1, "metal": 0.1, "colour": "#9fb4b8", "alpha": 0.32},
    "Glass_Street": {"map": "curtain_wall", "rough": 0.14, "metal": 0.2, "colour": "#59626a", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (12.0, 5.0)},
    "Skin_Panels": {"map": "panels", "rough": 0.42, "metal": 0.2, "colour": "#d8cfdf", "glow": "#ffffff", "glow_map": "panels", "tile": (44.0, 15.4)},
    "Skin_Lip": {"rough": 0.4, "metal": 0.3, "colour": "#c9cdd0"},
    "Band_Green": {"rough": 0.45, "metal": 0.1, "colour": "#1f8a55"},
    "Band_White": {"rough": 0.45, "metal": 0.1, "colour": "#e9ecee"},
    "Band_Red": {"rough": 0.45, "metal": 0.1, "colour": "#c0303a"},
    "Roof_White": {"map": "membrane", "rough": 0.5, "metal": 0.05, "colour": "#e6e7e8", "tile": (10.2, 9.0)},
    "Roof_Rib": {"rough": 0.55, "metal": 0.2, "colour": "#83878c"},
    "Roof_Under": {"map": "membrane_under", "rough": 0.85, "colour": "#aaa2b8", "glow": "#9a9ca2", "tile": (10.2, 5.0)},
    "Roof_Edge": {"rough": 0.4, "metal": 0.1, "colour": "#eceef0"},
    "Truss": {"rough": 0.45, "metal": 0.15, "colour": "#d8dadc"},
    "Cable": {"rough": 0.4, "metal": 0.5, "colour": "#a9adb2"},
    "Stay_Cable": {"rough": 0.4, "metal": 0.5, "colour": "#a9adb2"},
    "Mast_White": {"rough": 0.45, "metal": 0.1, "colour": "#eceeee"},
    "Mast_Red": {"map": "dashes_red", "rough": 0.45, "metal": 0.1, "tile": (1.0, 11.0)},
    "Mast_Green": {"map": "dashes_green", "rough": 0.45, "metal": 0.1, "tile": (1.0, 11.0)},
    "Podium": {"map": "podium", "rough": 0.9, "colour": "#cfd1d2", "tile": 38.0},
    "Flats_Brick": {"map": "flats_front", "rough": 0.9, "colour": "#c07a5e", "tile": (12.0, 12.0)},
    "Flats_Pale": {"map": "flats_front", "rough": 0.9, "colour": "#d9d2c4", "tile": (12.0, 12.0)},
    "Roof_Tiles": {"rough": 0.95, "colour": "#a9573f"},
    "Roof_Planted": {"map": "grass", "rough": 0.95, "colour": "#7d6a4a", "tile": 22.0},
    "Car_Park": {"map": "bays", "rough": 0.95, "colour": "#5d5f63", "tile": (20.0, 34.0)},
}

STREET = 7.9  # the pitch lies this far below the ground outside
PODIUM = 13.6
FRONT = Oval(62.4, 43.2, 12.0, 0.7, 0.5, (8, 6, 6))
# The roof and the skin follow the same line with more places on it.
EDGE = Oval(62.4, 43.2, 12.0, 0.7, 0.5, (12, 8, 12))
L = FRONT.length
WHOLE = (0.0, L)

FIRST = rake(15, 0.8, 1.6, 0.4, 0.46, d0=1.6)
SECOND = rake(13, 0.8, 9.05, 0.48, 0.55, d0=back(FIRST)[0] + 1.8)
THIRD = rake(16, 0.8, 18.4, 0.58, 0.67, d0=26.7)

LOW_AISLES = FRONT.even(36)
HIGH_AISLES = FRONT.even(40)
SECTIONS = 36


def halves(edges):
    """The places of the aisles, and a hidden seam in the middle of each block, where the seats may change."""
    return [(a, b) for a, b in zip(edges, [*edges[1:], edges[0] + L])]


def split(blocks):
    """Each block as two that touch, so the colours can change twice as often."""
    out = []
    for b in blocks[:-1]:
        mid = lambda d, b=b: (b.side("a", d) + b.side("b", d)) / 2
        out += [type(b)(b.a, mid, b.section, b.away), type(b)(mid, b.b, b.section, b.away)]
    return [*out, blocks[-1]]


def visitors(s):
    """Visiting fans: the corner between the left end and the far side."""
    a, b = FRONT.parts["corner_fl"]
    s %= L
    if a - 9 < s < b + 5:
        return 0x10
    return 0x20 if a - 22 < s < b + 16 else 0


def dark(s, level, k):
    """The share of black seats: `level` 0 to 2 from the bottom tier up, `k` 0 to 1 from its first row to its last."""
    x, z = FRONT.at(s % L, 0)
    end = min(1.0, max(0.0, (abs(x) - 24) / 34))  # 0 in the middle of a side, 1 at the ends
    if level < 2:
        if z > 0 and level == 1 and abs(x) < 34 and k > 0.45:
            return 0.95  # the padded seats in front of the boxes
        corner = min(1.0, max(0.0, (abs(x) - 30) / 26)) * min(1.0, max(0.0, (abs(z) - 8) / 22))
        return corner * (0.42 * k + 0.22 * level)
    if abs(x) < 24:
        return 0.0
    return min(0.95, end**1.2 * (0.62 + 0.36 * k))


def seats(blocks, level, rows):
    middle = [(b.side("a", 20) + b.side("b", 20)) / 2 for b in blocks]

    def pick(j, i):
        share = dark(middle[j], level, i / (rows - 1))
        k = int(np.argmin([abs(share - v) for v in SHARES]))
        return f"Seats_Mixed_{k}" if k else "Seats_White"

    return pick


def slide(j, i):
    """A place in the picture for every row, so no two rows in sight have the same seats."""
    return (j * 11 + i * 13 + (i * i) % 7 * 3) % 32


def deep(front, under):
    return lambda k: front + (under - front) * k**1.2


# --------------------------------------------------------------------------
def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    blocks = split(ringed(FRONT, LOW_AISLES, 0.62, SECTIONS, visitors))
    verge(m, FRONT)
    band(m, FRONT, *WHOLE, 0, -0.1, 0, 1.62, "Fascia_Black", shade=0.95)
    band(m, FRONT, *WHOLE, 0, 1.6, FIRST[0].d, 1.6, "Concrete_Light", shade=0.72)
    band(m, FRONT, *WHOLE, 0.06, 1.62, 0.06, 2.5, "Glass_Rail")
    tier(m, FRONT, FIRST, blocks, crowd, seat=seats(blocks, 0, len(FIRST)), aisle="Aisle_Grey", low=low, pitch=0.62, slide=slide)
    if low:
        underlay(m, FRONT, *WHOLE, FIRST)
    d, y = back(FIRST)
    top = y + FIRST[-1].rise
    band(m, FRONT, *WHOLE, d, y, d, top, "Concrete_Light", shade=0.7)
    band(m, FRONT, *WHOLE, d, top, SECOND[0].d, top, "Concrete_Light", shade=0.66)
    band(m, FRONT, *WHOLE, SECOND[0].d, top, SECOND[0].d, SECOND[0].y, "Concrete_Light", shade=0.75)
    ways = [Way(s, 1.25, 0, 3) for s in LOW_AISLES[::2]]
    tier(m, FRONT, SECOND, blocks, crowd, seat=seats(blocks, 1, len(SECOND)), aisle="Aisle_Grey", ways=ways, ao=deep(0.98, 0.7), low=low, pitch=0.62, row0=len(FIRST), slide=slide)
    if low:
        underlay(m, FRONT, *WHOLE, SECOND)
    for w in ways:
        way_in(m, FRONT, SECOND, w, frame="Concrete_Light", shade=0.72)
    d, y = back(SECOND)
    band(m, FRONT, *WHOLE, d, y, d, y + 1.0, "Concrete_Light", shade=0.62)
    band(m, FRONT, *WHOLE, d, y + 1.0, d + 0.3, y + 1.0, "Concrete_Light", shade=0.7)
    band(m, FRONT, *WHOLE, d + 3.6, y, d + 3.6, 18.2, "Void")
    band(m, FRONT, *WHOLE, d + 0.3, y, d + 3.6, y, "Concrete_Dark", shade=0.35)
    # The boxes on the camera side, under the upper tier.
    band(m, FRONT, -38.0, 38.0, d + 0.5, y + 0.1, d + 0.5, 17.3, "Glass_Exec_Box")

    # The upper tier: a black front with a thin ring of screens on it, and a walkway behind that.
    f, y = THIRD[0].d - 2.2, THIRD[0].y - 0.35
    band(m, FRONT, *WHOLE, f + 0.1, y - 0.6, d + 3.6, y - 1.5, "Concrete_Dark", shade=0.34)
    band(m, FRONT, *WHOLE, f, y - 0.6, f, y + 0.1, "Fascia_Black")
    m.at("Hook_LED_Ribbon")
    band(m, FRONT, *WHOLE, f - 0.04, y + 0.1, f - 0.04, y + 0.85, "LED_Perimeter", uv=1.0)
    m.at("Bowl_Structure")
    band(m, FRONT, *WHOLE, f, y + 0.85, f + 0.25, y + 0.85, "Steel_Grey")
    band(m, FRONT, *WHOLE, f + 0.25, y + 0.85, f + 0.25, y, "Fascia_Black", shade=0.8)
    band(m, FRONT, *WHOLE, f + 0.25, y, THIRD[0].d, y, "Concrete_Light", shade=0.6)
    band(m, FRONT, *WHOLE, THIRD[0].d, y, THIRD[0].d, THIRD[0].y, "Concrete_Light", shade=0.7)
    blocks = split(ringed(FRONT, HIGH_AISLES, 0.55, SECTIONS, lambda s: 0x20 if visitors(s) == 0x10 else 0))
    ways = [Way(s, 0.95, 0, 2) for s in HIGH_AISLES[1::2]]
    tier(m, FRONT, THIRD, blocks, crowd, seat=seats(blocks, 2, len(THIRD)), aisle="Aisle_Grey", ways=ways, index=1, ao=deep(0.95, 0.62), low=low, pitch=0.68, slide=slide)
    if low:
        underlay(m, FRONT, *WHOLE, THIRD)
    for w in ways:
        way_in(m, FRONT, THIRD, w, frame="Concrete_Light", shade=0.72)
    d, y = back(THIRD)
    band(m, FRONT, *WHOLE, d, y, d, y + 0.9, "Concrete_Light", shade=0.55)
    band(m, FRONT, *WHOLE, d, y + 0.9, d + 0.5, y + 0.9, "Concrete_Light", shade=0.5)
    band(m, FRONT, *WHOLE, d + 0.5, y + 0.9, d + 0.9, 31.9, "Back_Dark", shade=0.62)


# --------------------------------------------------------------------------
# Rings of places that the roof and the skin share.
def ring(d, y):
    p = outline(EDGE, d)
    return np.stack([p[:, 0], np.broadcast_to(y, len(p)), p[:, 1]], 1)


def knots(name):
    a, b = EDGE.parts[name]
    return int(np.argmin(abs(EDGE.k - a))), int(np.argmin(abs(EDGE.k - b)))


OPEN_X, OPEN_Z = 62.65, 44.15  # the middle of the main trusses


def mouth(grow=0.0, r=2.6):
    """The line round the opening: straight sides between tight corners, with a place for every place of EDGE."""
    hx, hz = OPEN_X + grow, OPEN_Z + grow
    p = np.zeros_like(EDGE.p)
    corners = {"corner_nl": (-1, 1), "corner_fl": (-1, -1), "corner_fr": (1, -1), "corner_nr": (1, 1)}
    for name, (sx, sz) in corners.items():
        i, j = knots(name)
        p[i : j + 1] = np.array([sx * (hx - r), sz * (hz - r)]) + EDGE.n[i : j + 1] * r
    last = len(p) - 1
    middle = np.array([0.0, p[knots("corner_nl")[0]][1]])
    ends = {"near_left": (middle, None), "left": (None, None), "far": (None, None), "right": (None, None), "near_right": (None, middle)}
    for name, (a, b) in ends.items():
        i, j = knots(name)
        j = last if name == "near_right" else j
        a = p[i].copy() if a is None else a
        b = p[j].copy() if b is None else b
        t = ((EDGE.k[i : j + 1] - EDGE.k[i]) / (EDGE.k[j] - EDGE.k[i]))[:, None]
        p[i : j + 1] = a + (b - a) * t
    return p


EAVE_D, EAVE_Y = 41.4, 32.4
LIP_Y = 36.9
BOW = 3.4


def roof_ring(f, drop=0.0, bow=BOW, grow=0.6):
    """A ring on the roof: f 0 at the opening, 1 at the eaves. The section is a shallow arch."""
    a, b = mouth(grow), outline(EDGE, EAVE_D)
    p = a + (b - a) * f
    y = LIP_Y + (EAVE_Y - LIP_Y) * f + bow * 4 * f * (1 - f) - drop
    return np.stack([p[:, 0], np.full(len(p), y), p[:, 1]], 1)


def spans():
    """Which places belong to the roof over each side. The corners are shared out down the middle."""
    n = len(EDGE.p) - 1
    mid = {k: sum(knots(f"corner_{k}")) // 2 for k in ("nl", "fl", "fr", "nr")}
    return {"Near": (mid["nr"] - n, mid["nl"]), "Left": (mid["nl"], mid["fl"]), "Far": (mid["fl"], mid["fr"]), "Right": (mid["fr"], mid["nr"])}


SIDES = {"Near": (1, 0), "Far": (-1, 0), "Left": (0, -1), "Right": (0, 1)}


def roof(m: Mesh, low: bool):
    """White sheets between dark ribs, arched trusses under them, and the big trusses round the opening."""
    steps = (0, 0.34, 1) if low else (0, 0.12, 0.28, 0.46, 0.66, 0.84, 1)
    top = [roof_ring(f) for f in steps]
    under = [roof_ring(f, 0.35, BOW) for f in ((0, 0.5, 1) if low else (0, 0.2, 0.46, 0.74, 1))]
    n = len(EDGE.p) - 1
    ribs = {i for name in ("near_left", "left", "far", "right", "near_right") for i in range(knots(name)[0], (n if name == "near_right" else knots(name)[1]) + 1)}
    ribs |= {i for name in ("corner_nl", "corner_fl", "corner_fr", "corner_nr") for i in range(knots(name)[0], knots(name)[1] + 1, 2)}
    ribs = {i % n for i in ribs}
    # The picture of the sheets starts again at every rib.
    fan = np.array([any(knots(k)[0] <= i < knots(k)[1] for k in EDGE.parts if k.startswith("corner")) for i in range(n)])
    bay = np.concatenate([[0], np.cumsum(np.where(fan, 0.5, 1.0))])
    for name, (i0, i1) in spans().items():
        m.at(f"Cutaway_{name}_Roof")
        shell(m, "Roof_White", top, i0, i1, along=bay)
        shell(m, "Roof_Under", under, i0, i1, shade=[0.95, *[0.82] * (len(under) - 2), 0.6], along=bay)
        take = lambda r: np.array([r[i % n] for i in range(i0, i1 + 1)])
        lip, rim = take(roof_ring(0)), take(roof_ring(0, 0, 0, 0.1))
        m.grid("Roof_Edge", [rim - [0, 1.35, 0], rim - [0, 0.1, 0], rim + [0, 0.35, 0], lip + [0, 0.3, 0], lip])
        m.grid("Roof_Edge", [take(roof_ring(1, 0.35)), take(roof_ring(1)) + [0, 0.12, 0]], shade=0.8)
        for i in range(i0, i1):
            if i % n not in ribs or (low and i % 2):
                continue
            path = np.array([r[i % n] for r in top]) + [0, 0.12, 0]
            for a, b in zip(path[:-1], path[1:]):
                m.beam("Roof_Rib", a, b, 0.24, 3)
            truss(m, i % n, low)
        big_truss(m, SIDES[name], low)
        lamps(m, SIDES[name], low)


def truss(m: Mesh, i, low):
    """One of the arched trusses that carry the sheets: a straight lower bar and a zigzag."""
    foot, head = roof_ring(1, 0.75)[i], roof_ring(0, 1.7)[i]
    m.beam("Truss", foot, head, 0.15, 3)
    if low:
        return
    n = 10
    over = lambda f: np.array([*np.interp(f, [0, 1], [head[0], foot[0]])[None], LIP_Y + (EAVE_Y - LIP_Y) * f + BOW * 4 * f * (1 - f) - 0.4, *np.interp(f, [0, 1], [head[2], foot[2]])[None]])
    for k in range(n):
        f0, f1 = 0.05 + 0.9 * k / n, 0.05 + 0.9 * (k + 1) / n
        a, b = head + (foot - head) * f0, head + (foot - head) * f1
        m.beam("Truss", over(f0) if k % 2 else a, b if k % 2 else over(f1), 0.08, 3)


def big_truss(m: Mesh, side, low):
    """A main truss: one flat bar on top and two below that hang down in the middle, all white."""
    sz, sx = side
    half = OPEN_X if sz else OPEN_Z
    bays = (8 if low else 14) if sz else (6 if low else 10)
    along, out = (np.array([1.0, 0, 0]), np.array([0, 0, float(sz)])) if sz else (np.array([0, 0, 1.0]), np.array([float(sx), 0, 0]))
    base = out * (OPEN_Z if sz else OPEN_X)
    belly = lambda t: 1 - (2 * t - 1) ** 2
    upper = lambda t: base + along * (2 * t - 1) * half + np.array([0, 36.55, 0])
    lower = lambda t, e: base + along * (2 * t - 1) * half + out * e * (0.35 + 2.3 * belly(t)) + np.array([0, 35.4 - 6.5 * belly(t), 0])
    m.beam("Truss", upper(0), upper(1), 0.34, 6)
    rail = [0.0, *[(k + 0.5) / bays for k in range(bays)], 1.0]
    for e in (-1, 1):
        for a, b in zip(rail[:-1], rail[1:]):
            m.beam("Truss", lower(a, e), lower(b, e), 0.26, 4 if low else 5)
    for k in range(bays):
        mid = (k + 0.5) / bays
        for e in (-1, 1):
            m.beam("Truss", upper(k / bays), lower(mid, e), 0.12, 3)
            m.beam("Truss", upper((k + 1) / bays), lower(mid, e), 0.12, 3)
        if not low:
            m.beam("Truss", lower(mid, -1), lower(mid, 1), 0.1, 3)
    # Two thin bars come down in every corner. Each of these four trusses brings one pair.
    end = upper(0 if sz > 0 or sx < 0 else 1)
    for e in (-0.35, 0.35):
        m.beam("Cable", end + along * e, end + along * e - np.array([0, 33.0, 0]), 0.07, 4)
    if sx:
        # A big screen hangs in the middle of each end.
        x, y0, y1, w = sx * (OPEN_X - 3.0), 26.4, 32.0, 5.6
        back_ = x + 0.7 * sx
        m.box("Fascia_Black", (min(x + 0.05 * sx, back_), y0 - 0.25, -w - 0.25), (max(x + 0.05 * sx, back_), y1 + 0.25, w + 0.25), shade=0.8)
        screen(m, "SE" if sx > 0 else "NW", (x, y0, -w * sx), (x, y0, w * sx), (x, y1, w * sx), (x, y1, -w * sx))
    # Loudspeakers in curved rows under the long trusses.
    if not low:
        for t in (0.3, 0.7):
            top_ = upper(t) - np.array([0, 1.0, 0]) + out * 0.8
            for k in range(3):
                c = top_ + np.array([0, -1.1 * k, 0]) + out * 0.18 * k * k
                m.box("Fascia_Black", c - [0.55, 1.05, 0.55], c + [0.55, 0, 0.55], shade=0.7)


def lamps(m: Mesh, side, low):
    """Floodlights in two lines: along the big truss, and under the sheets behind it."""
    sz, sx = side
    count, half = (16 if low else 40, 52.0) if sz else (10 if low else 26, 33.0)
    for y, off in ((34.5, -0.9), (35.1, 8.5)):
        for k in range(count):
            u = -half + (k + 0.5) * 2 * half / count
            if abs(u) < 7 and sx and off < 0:
                continue  # behind the big screen
            w = half / count * (0.8 if low else 0.5)
            if sz:
                p = lambda e, h, o: (u + e * w, y + h, sz * (OPEN_Z + off + o))
            else:
                p = lambda e, h, o: (sx * (OPEN_X + off + o), y + h, u + e * w)
            m.quad("Floodlight_Emissive", p(-1, 0, 0), p(1, 0, 0), p(1, 0.6, -0.4), p(-1, 0.6, -0.4))


# --------------------------------------------------------------------------
def skin(m: Mesh, low: bool):
    """Panels that lean out to a bulge and curl back in under the eaves, with a band in three colours."""
    m.at("Bowl_Structure")
    lean = [(39.1, 17.6), (40.6, 20.7), (42.5, 24.4), (44.1, 27.4), (44.95, 29.7)]
    shell(m, "Skin_Panels", [ring(d, y) for d, y in (lean[::2] if low else lean)], shade=[0.86, 0.95, 1.0] if low else [0.82, 0.9, 0.96, 1.0, 1.0])
    stripes = (("Band_Red", 44.95, 29.7, 45.0, 30.15), ("Band_White", 45.0, 30.15, 44.95, 30.65), ("Band_Green", 44.95, 30.65, 44.8, 31.15))
    for name, d0, y0, d1, y1 in stripes:
        shell(m, name, [ring(d0, y0), ring(d1, y1)])
    shell(m, "Skin_Lip", [ring(44.8, 31.15), ring(44.1, 32.0), ring(42.9, 32.6), ring(41.2, 32.5)], shade=[1.0, 0.98, 0.95, 0.7])
    # A dark lining throws the shadows, so the panels never shade themselves.
    shell(m, "Back_Dark", [ring(37.9, 17.7), ring(41.2, 24.4), ring(43.6, 29.9), ring(41.0, 32.0)], shade=0.7)
    shell(m, "Skin_Lip", [ring(39.1, 17.6), ring(36.6, 17.6)], shade=0.42)
    shell(m, "Glass_Street", [ring(36.6, STREET - 0.3), ring(36.6, 17.6)], shade=0.9)
    if not low:
        for i in range(0, len(EDGE.p) - 1, 2):
            foot, head = ring(38.3, STREET - 0.2)[i], ring(38.3, 17.6)[i]
            m.beam("Concrete_Light", foot, head, 0.45, 4, shade=0.8)


FOOT_X, FOOT_Z = 107.4, 21.17
TOP = (121.3, 86.9)


def masts(m: Mesh, low: bool):
    """Two leaning masts with two legs each, white with red marks above and green ones below."""
    m.at(bundle.OUTWORKS)
    for sx in (-1, 1):
        apex = np.array([sx * TOP[0], TOP[1], 0.0])
        for sz in (-1, 1):
            foot = np.array([sx * FOOT_X, STREET + 0.75, sz * FOOT_Z])
            tip = apex + [0, -1.6, sz * 0.9]
            fat = lambda t: 0.55 + 1.95 * math.sin(math.pi * min(1.0, t**0.86)) ** 0.8
            for name, t0, t1 in (("Mast_White", 0, 0.08), ("Mast_Green", 0.08, 0.4), ("Mast_White", 0.4, 0.52), ("Mast_Red", 0.52, 0.94), ("Mast_White", 0.94, 1)):
                t = np.linspace(t0, t1, 3 if t1 - t0 < 0.2 else (4 if low else 7))
                m.tube(name, [foot + (tip - foot) * v for v in t], 1, 7 if low else 10, radii=[fat(v) for v in t])
            m.cone("Concrete_Light", (foot[0], foot[2]), 1.9, 1.3, STREET - 0.2, STREET + 1.3, 12)
        # The dark saddle on top, where all the ropes meet.
        m.cone("Steel_Dark", (apex[0], 0), 2.6, 1.7, TOP[1] - 1.9, TOP[1] - 0.6, 12)
        m.cone("Steel_Dark", (apex[0], 0), 1.7, 0.4, TOP[1] - 0.6, TOP[1] + 0.7, 12)
        for sz in (-1, 1):
            for e in range(1 if low else 4):
                o = np.array([0, 0.16 * (e % 2), 0.3 * (e // 2)]) if not low else np.zeros(3)
                m.beam("Cable", apex + o, np.array([sx * OPEN_X, 36.8, sz * OPEN_Z]) + o, 0.08 if not low else 0.16, 3)
        # The ropes at the back run far out over the car parks. The Club Estate leaves those out.
        for k in range(6):
            z = (k - 2.5) * 11.0
            m.beam("Stay_Cable", apex, (sx * (184 - abs(k - 2.5) * 3), STREET + 0.6, z), 0.11, 3)


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    """The raised paving round the ground, lawns that slope down from it, car parks, a shopping street and houses."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(2011)
    y = STREET - 0.1
    count = 72
    turn = np.linspace(0, 2 * math.pi, count + 1)
    egg = lambda a, b: np.stack([np.cos(turn) * a, np.sin(turn) * b], 1)

    def near_wall(d):
        """The line `d` metres behind the front, at the same places as the outer rings."""
        p = outline(EDGE, d)[:-1]
        a = np.arctan2(p[:, 1] / 100, p[:, 0] / 122) % (2 * math.pi)
        o = np.argsort(a)
        return np.stack([np.interp(turn, a[o], p[o, k], period=2 * math.pi) for k in (0, 1)], 1)

    apron(m, "Asphalt", [near_wall(36.0), near_wall(60.0)], y, shade=0.75)
    # The inner edge steps back round the feet of the masts.
    close, wide = near_wall(49.0), near_wall(57.0)
    rim = np.where(((abs(close[:, 0]) > 60) & (abs(close[:, 1]) < 40))[:, None], wide, close)
    brow, foot, far_ = egg(152, 127), egg(176, 151), egg(330, 300)
    apron(m, "Podium", [rim, rim * 0.5 + brow * 0.5, brow], PODIUM)
    m.wall("Concrete_Light", rim, y, PODIUM, shade=0.55)
    m.wall("Concrete_Light", brow, PODIUM, PODIUM + 1.0, shade=0.9)
    for i in range(count):
        # Lawns between broad stairs, all round but for the street of shops on the far side.
        stairs = i % 6 == 3
        shops = brow[i][1] < -70
        a, b, c, d = (np.array([p[0], h, p[1]]) for p, h in ((brow[i], PODIUM), (brow[i + 1], PODIUM), (foot[i + 1], y), (foot[i], y)))
        m.quad("Paving" if stairs else "Concrete_Light" if shops else "Grass_Park", a, b, c, d, shade=0.95)
        if stairs and not low:
            # A pair of concrete gateposts at the top of each stair.
            for q in (brow[i], brow[i + 1]):
                r = q * 0.985
                m.box("Concrete_Light", (r[0] - 0.9, PODIUM, r[1] - 0.9), (r[0] + 0.9, PODIUM + 4.4, r[1] + 0.9), skip="y", shade=0.95)
    apron(m, "Asphalt", [foot, egg(190, 165)], y)
    apron(m, "Car_Park", [egg(190, 165), egg(262, 236)], y - 0.02)
    apron(m, "Grass_Park", [egg(262, 236), far_], y - 0.05, shade=0.85)
    # The shops: a long low building with a planted roof and rows of skylights.
    m.block("Flats_Pale", [(-150, -236), (120, -236), (120, -186), (-150, -186)], y, y + 9, drop="y", top="Roof_Planted")
    for x in np.arange(-135, 110, 27):
        m.block("Roof_Edge", [(x, -222), (x + 15, -222), (x + 15, -216), (x, -216)], y + 9, y + 10.4, drop="y")
    # Red-roofed houses past the car parks, and taller flats behind them.
    for k in range(14 if low else 34):
        t = rng.uniform(0.15, 2.9) if k % 2 else rng.uniform(3.6, 5.9)
        r = rng.uniform(268, 318)
        x, z = math.cos(t) * r * 1.02, math.sin(t) * r * 0.94
        if abs(z + 211) < 48 and -175 < x < 145:
            continue
        tall = rng.random() < 0.4
        flats(m, "Flats_Pale" if tall else "Flats_Brick", "Roof_Tiles", x, z, 30, 13, y, rng.uniform(20, 32) if tall else rng.uniform(8, 13), t + math.pi / 2, rng.uniform(0.85, 1))
    # Tall lamps with a ring of lights, and trees between the parking bays.
    for k in range(10 if low else 18):
        t = (k + 0.5) / (10 if low else 18) * 2 * math.pi
        x, z = math.cos(t) * 206, math.sin(t) * 181
        m.beam("Steel_Grey", (x, y, z), (x, y + 27, z), 0.3, 5, r1=0.18)
        m.cone("Steel_Dark", (x, z), 2.1, 1.5, y + 26.4, y + 27.4, 10)
    for k in range(24 if low else 70):
        t, r = rng.uniform(0, 2 * math.pi), rng.uniform(196, 254)
        m.tree(math.cos(t) * r, math.sin(t) * r * 0.9, y, rng.uniform(4, 8), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-53.0, -40.6), (53.0, -40.6)])
    pitch_boards(m, "Right", [(59.4, -34.5), (59.4, 34.5)])
    pitch_boards(m, "Left", [(-59.4, 34.5), (-59.4, -34.5)])
    pitch_boards(m, "Near", [(49.0, 41.0), (17.5, 41.0)])
    pitch_boards(m, "Near_Left", [(-17.5, 41.0), (-49.0, 41.0)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    skin(m, low)
    roof(m, low)
    masts(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "Allianz Stadium",
    "aliases": ["Allianz Stadium Torino", "Allianz Stadium (Turin)"],
    # Another ground in the game's database has the same name, in Sydney.
    "towns": ["Turin", "Torino"],
    "clearance": {"clearance_x": 6.9, "clearance_z": 6.6},
    "capacity": 41689,
    "nameless": True,
    "under_roof": {"Left": ["Hook_Scoreboard_NW"], "Right": ["Hook_Scoreboard_SE"]},
    "cameras": {
        "stadium_pan": {"orbit_radius": 46.0, "height_y": 21.0, "target_y": 17.0, "start_angle_deg": 58.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [44.0, 2.8, -2.0], "aim": [72.0, 6.2, -4.0]},
        "crowd_away": {"pos": [-38.0, 3.2, -18.0], "aim": [-66.0, 7.6, -42.0]},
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
        {"material": "Glass_Street", "day": 0.0, "night": 0.9},
        # The panels lean out over the lawns. Without some light of their own they would look as green.
        {"material": "Skin_Panels", "day": 0.24, "night": 0.03},
        # The membrane lets some daylight through.
        {"material": "Roof_Under", "day": 0.3, "night": 0.02},
    ],
    "no_shadow_cast": ["Skin_Panels", "Skin_Lip", "Band_Red", "Band_White", "Band_Green", "Roof_White", "Glass_Exec_Box", "Glass_Rail", "Floodlight_Emissive", "Cable", "Stay_Cable", bundle.SITE],
    # The street, and half the size of the opening in it that the stands cover, for the Club Estate.
    "estate": {"street": STREET, "well": [84.0, 65.0], "hide": [bundle.SITE, "Stay_Cable"]},
    "floodlights": [[-40.0, 35.0, -46.0], [40.0, 35.0, -46.0], [-40.0, 35.0, 46.0], [40.0, 35.0, 46.0]],
}


def panels(seed=7) -> Image.Image:
    """Long level panels in greys and white, like pixels that have run sideways."""
    rng = np.random.default_rng(seed)
    w, h, rows = 512, 256, 32
    v = np.zeros((h, w))
    deep_ = h // rows
    for r in range(rows):
        x = -int(rng.integers(0, 24))
        while x < w:
            run = int(rng.integers(10, 44))
            tone = rng.choice([0.98, 0.9, 0.8, 0.66, 0.5], p=[0.36, 0.28, 0.2, 0.1, 0.06])
            v[r * deep_ : (r + 1) * deep_, max(0, x) : x + run] = tone * rng.uniform(0.96, 1.03)
            x += run
        v[r * deep_] *= 0.62
    v[:, ::64] *= 0.86
    return textures.grey(v)


def membrane(seed=8, under=False) -> Image.Image:
    """Roof sheets: a wide pale strip and a narrow see-through one beside every rib."""
    size = 128
    x = np.arange(size) / size
    clear = (abs(x - 0.5) > 0.4).astype(float)
    v = np.where(clear > 0, 1.0 if under else 0.8, 0.74 if under else 0.97)
    v = np.repeat(v[None], size, 0) * (0.95 + textures.noise((size, size), 3, seed) * 0.1)
    v[:: size // 4] *= 0.9 if under else 0.97
    return textures.grey(v)


def dashes(colour, seed) -> Image.Image:
    """Upright marks on white, no two side by side at the same height. The picture goes round a leg twice."""
    rng = np.random.default_rng(seed)
    im = np.ones((256, 128, 3)) * 0.93
    for c in range(4):
        for k in range(3):
            y0 = c * 43 + k * 85 + int(rng.integers(-8, 9))
            for y in range(y0, y0 + 46):
                im[y % 256, c * 32 + 10 : c * 32 + 22] = colour
    return Image.fromarray((im * 255).astype("u1"))


def podium(seed=9) -> Image.Image:
    """Oblong slabs in white and greys, laid in rows."""
    rng = np.random.default_rng(seed)
    v = np.zeros((256, 256))
    for r in range(16):
        x = int(rng.integers(-20, 0))
        while x < 256:
            run = int(rng.integers(12, 34))
            v[r * 16 : r * 16 + 16, max(0, x) : x + run] = rng.choice([0.99, 0.9, 0.81, 0.73], p=[0.3, 0.34, 0.24, 0.12])
            x += run
    return textures.grey(v)


def bays() -> Image.Image:
    """Two rows of parking bays and the lane between them, with some cars."""
    rng = np.random.default_rng(10)
    im = np.repeat((0.8 + textures.noise((256, 256), 6, 10) * 0.2)[..., None], 3, 2)
    for y0 in (20, 180):
        for x in range(0, 256, 32):
            im[y0 : y0 + 56, x : x + 2] = 1.6
            if rng.random() < 0.55:
                im[y0 + 6 : y0 + 50, x + 7 : x + 27] = rng.choice([[1.7, 1.7, 1.7], [0.5, 0.5, 0.55], [1.2, 1.25, 1.3], [1.4, 0.4, 0.4], [0.4, 0.6, 1.2]])
                im[y0 + 16 : y0 + 24, x + 9 : x + 25] = 0.35
    return Image.fromarray(np.clip(im * 150, 0, 255).astype("u1"))


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        **{f"seat_mix_{k}": textures.seat_mix(v, 40 + k) for k, v in enumerate(SHARES) if v},
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "panels": panels(),
        "membrane": membrane(),
        "membrane_under": membrane(18, True),
        "dashes_red": dashes((0.74, 0.16, 0.2), 3),
        "dashes_green": dashes((0.1, 0.5, 0.31), 4),
        "podium": podium(),
        "bays": bays(),
        "flats_front": textures.windows(4, 4, wall=(236, 236, 236), pane=(72, 80, 88), frame=(206, 206, 206)),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="allianz-stadium", half=(52.5, 34.0), meta=META, played=[(105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
