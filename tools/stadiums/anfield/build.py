#!/usr/bin/env python3
"""Builds the Anfield bundle: `python3 tools/stadiums/anfield/build.py`.

Four separate stands, each measured from map outlines and from photos used only
to look at. Depths are metres behind each stand's front line. The far side of the
TV picture is the Sir Kenny Dalglish Stand, the right end is the Kop, the left
end is Anfield Road and the cameras sit in the Main Stand.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from groundkit import bundle, textures  # noqa: E402
from groundkit.materials import COMMON, SEATED  # noqa: E402
from groundkit.mesh import Mesh  # noqa: E402
from groundkit.stands import (  # noqa: E402
    Block,
    Crowd,
    Row,
    Straight,
    Way,
    band,
    flank,
    lattice,
    lettering,
    pitch_boards,
    rake,
    screen,
    tier,
    way_in,
)

MATERIALS = {
    **COMMON,
    "Seats_Red": {**SEATED, "colour": "#d3141c"},
    "Seats_Dark_Red": {**SEATED, "colour": "#7d1016"},
    "Seats_Letters": {"rough": 0.5, "colour": "#d3141c", "alpha": 0.0, "uv": True},
    "Aisle_Yellow": {"map": "aisle_steps", "rough": 0.85, "colour": "#ffd873", "tile": 1.0},
    "Paint_Yellow": {"rough": 0.7, "colour": "#eab63a"},
    "Paint_Red": {"rough": 0.5, "colour": "#b5141b"},
    "Fascia_Red": {"rough": 0.42, "colour": "#c4161d", "glow": "#4a0407"},
    "Brick_Red": {"map": "bricks", "rough": 0.92, "colour": "#cf7046", "tile": 2.7},
    "Brick_Dark": {"map": "bricks", "rough": 0.92, "colour": "#a05a44", "tile": 2.7},
    "Cladding_Pale": {"map": "ribbed", "rough": 0.55, "metal": 0.15, "colour": "#d8dbdd", "tile": 3.2},
    "Cladding_Grey": {"map": "concrete", "rough": 0.7, "colour": "#b3b4b5", "tile": 8.0},
    "Roof_Metal": {"map": "ribbed", "rough": 0.5, "metal": 0.2, "colour": "#dfe2e4", "tile": 4.0},
    "Roof_Cream": {"map": "ribbed", "rough": 0.7, "metal": 0.05, "colour": "#ddd6c4", "tile": 4.0},
    "Roof_Under": {"map": "ribbed", "rough": 0.8, "metal": 0.05, "colour": "#8d7468", "tile": 2.4},
    "Roof_Polycarb": {"map": "framed_panels", "rough": 0.35, "colour": "#dde3e6", "alpha": 0.62, "tile": 4.0},
    "Roof_Polycarb_Old": {"map": "framed_panels", "rough": 0.5, "colour": "#ddd6ca", "alpha": 0.66, "tile": 4.0},
    "Roof_Side": {"map": "ribbed", "rough": 0.55, "metal": 0.1, "colour": "#eef0f0", "tile": 3.2},
    "Solar_Panel": {"map": "solar", "rough": 0.25, "metal": 0.2, "tile": 4.0},
    "Glass_Red_Bay": {"map": "curtain_wall", "rough": 0.12, "metal": 0.15, "colour": "#ffffff", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (6.0, 5.0)},
    "House_Brick": {"map": "house_front", "rough": 0.92, "tile": (5.2, 5.6)},
    "House_Slate": {"map": "slates", "rough": 0.85, "colour": "#6f6e74", "tile": 4.0},
    "Sign_Plate": {"rough": 0.5, "colour": "#eceeef", "uv": True},
}

Y0 = 0.95  # first tread

MAIN = Straight((0, 40.5), (-1, 0), (0, 1))  # s runs towards Anfield Road
KOP = Straight((58.6, 0), (0, 1), (1, 0))  # s runs towards the Main Stand
FAR = Straight((0, -38.6), (1, 0), (0, -1))  # s runs towards the Kop
ROAD = Straight((-58.6, 0), (0, -1), (-1, 0))  # s runs towards the far side

HALF_AISLE = 0.7


def split(edges, sections, away=None, half=HALF_AISLE):
    """Blocks between aisles at `edges`. The outer two edges may move with depth."""
    out = []
    for i in range(len(edges) - 1):
        a, b = edges[i], edges[i + 1]
        lo = a if i == 0 else (lambda d, a=a: a + half)
        hi = b if i == len(edges) - 2 else (lambda d, b=b: b - half)
        out.append(Block(lo, hi, sections[i % len(sections)], (away or {}).get(i, 0)))
    return out


def deep(front: float, under: float):
    """Rows further under the roof get less sky."""
    return lambda k: front + (under - front) * k**1.2


def p3(front, s, d, y):
    x, z = front.at(s, d)
    return (float(x), float(y), float(z))


# --------------------------------------------------------------------------
def dalglish(m: Mesh, crowd: Crowd, low: bool):
    """The Sir Kenny Dalglish Stand: two tiers, a thin line of boxes, a truss on the roof's edge."""
    m.at("Bowl_Structure")
    lower = rake(28, 0.76, Y0, 0.2, 0.39)
    d_low, y_low = lower[-1].d + 0.76, lower[-1].y
    left, right = (lambda d: -57.5 - d * 0.12), (lambda d: 51.5)
    edges = [left, -52, -37.4, -22.5, -5.5, 9.5, 24.7, 39.9, right]
    ways = [Way(s, 1.5, 13, 16) for s in edges[1:-1]]
    blocks = split(edges, range(8), {})
    tier(m, FAR, lower, blocks, crowd, seat="Seats_Red", aisle="Aisle_Yellow", ways=ways, ao=deep(1, 0.72), low=low)
    for w in ways:
        way_in(m, FAR, lower, w, frame="Cladding_Grey")
        trim(m, FAR, lower, w)
    band(m, FAR, -57.5, 51.5, 0, -0.1, 0, Y0 + 0.25, "Concrete_Dark", shade=0.6)
    flank(m, FAR, lower, right, "Cladding_Grey", every=4 if low else 2)
    flank(m, FAR, lower, left, "Cladding_Grey", every=4 if low else 2)

    # The walkway behind the lower tier, boxes above it, and red strips over and under them.
    a, b = -60.5, 50.5
    band(m, FAR, a, b, d_low, y_low, d_low + 3.4, y_low, "Concrete_Dark", shade=0.6)
    band(m, FAR, a, b, d_low + 3.4, y_low, d_low + 3.4, 12.6, "Concrete_Dark", shade=0.42)
    band(m, FAR, a, b, d_low - 0.4, y_low + 0.1, d_low - 0.4, y_low + 1.15, "Steel_Dark", shade=0.8)
    front = 17.6
    band(m, FAR, a, b, front + 0.5, 10.1, front + 0.5, 10.95, "Fascia_Red")
    band(m, FAR, a, b, front + 0.5, 10.1, d_low + 3.4, 10.1, "Concrete_Dark", shade=0.4)
    band(m, FAR, a, b, front + 0.7, 10.95, front + 0.7, 12.25, "Glass_Exec_Box")
    band(m, FAR, a, b, front, 12.25, front + 0.7, 12.25, "Concrete_Dark", shade=0.5)
    band(m, FAR, a, b, front, 12.25, front, 13.55, "Fascia_Red")
    band(m, FAR, a, b, front, 13.55, front + 0.5, 13.55, "Steel_Grey")

    upper = rake(16, 0.76, 13.0, 0.4, 0.47, d0=front + 0.5)
    up_edges = [-59.5, -53.7, -39.4, -24.4, -9.8, 5.5, 20.7, 35.6, 49.5]
    up_ways = [Way(s, 1.35, 6, 9) for s in up_edges[1:-1]]
    tier(m, FAR, upper, split(up_edges, range(8)), crowd, seat="Seats_Red", aisle="Aisle_Yellow", ways=up_ways, index=1, ao=deep(0.86, 0.55), low=low)
    for w in up_ways:
        way_in(m, FAR, upper, w, frame="Cladding_Grey", shade=0.9)
        trim(m, FAR, upper, w)
    d_up, y_up = upper[-1].d + 0.76, upper[-1].y
    for s in (-59.5, 49.5):
        flank(m, FAR, upper, s, "Cladding_Grey", y0=12.2, every=4)
    # Rear wall inside, then outside: brick below, pale cladding above.
    band(m, FAR, -61, 50.5, d_up, y_up, d_up, 24.6, "Concrete_Dark", shade=0.45)
    rear = 33.4
    outline = [FAR.at(s, d) for s, d in ((-61, front), (-61, rear), (50.5, rear), (50.5, front))]
    m.wall("Concrete_Dark", outline, 0, 5.0, shade=0.55)
    m.wall("Roof_Side", outline, 5.0, 8.4)
    m.wall("Steel_Dark", outline, 8.4, 10.2, shade=0.8)
    m.wall("Roof_Side", outline, 10.2, 16.6)
    m.wall("Steel_Dark", outline, 16.6, 21.6, shade=0.7)
    m.wall("Roof_Side", outline, 21.6, 25.4)
    # Brick stair towers at the ends and either side of the way in.
    for s0, s1, high, out in ((-62, -53, 18, 5.5), (-19, -11, 20, 7.5), (7, 13, 18, 7.5), (13, 20, 20, 7.5), (44, 52, 18, 5.5)):
        m.block("Brick_Red", [FAR.at(s0, rear - 0.5), FAR.at(s0, rear + out), FAR.at(s1, rear + out), FAR.at(s1, rear - 0.5)], 0, high, drop="y", top="Concrete_Light")
        m.wall("Paint_Red", [FAR.at(s0 + 1, rear + out + 0.08), FAR.at(s1 - 1, rear + out + 0.08)], 0, 3.2)
    m.wall("Paint_Red", [FAR.at(-11, rear + 1.0), FAR.at(7, rear + 1.0)], 0, 16)
    if not low:
        m.wall("Glass_Red_Bay", [FAR.at(-10, rear + 1.1), FAR.at(6, rear + 1.1)], 0.3, 6)
        # The glazed end by the Kop.
        m.wall("Glass_Red_Bay", [FAR.at(50.6, 21), FAR.at(50.6, 31)], 14, 24)

    # Roof
    m.at("Cutaway_Far_Roof")
    a, b, lip = -62.6, 56.4, 3.4
    band(m, FAR, a, b, lip, 24.8, lip, 27.2, "Cladding_Pale")
    band(m, FAR, a, b, lip, 24.8, lip + 1.2, 24.8, "Cladding_Grey", shade=0.7)
    band(m, FAR, a, b, lip, 27.2, lip + 1.4, 27.25, "Steel_Grey")
    band(m, FAR, a, b, lip + 1.4, 27.1, 13.6, 26.9, "Roof_Polycarb_Old")
    band(m, FAR, a, b, 13.6, 26.95, 34.2, 26.0, "Roof_Cream")
    band(m, FAR, a, b, 13.6, 25.4, 34.0, 25.0, "Roof_Under", shade=0.6)
    band(m, FAR, a, b, 13.6, 25.4, 13.6, 26.95, "Steel_Dark")
    band(m, FAR, a, b, 34.2, 24.6, 34.2, 26.0, "Cladding_Pale")
    for s in (a, b):
        q = [p3(FAR, s, lip, 24.8), p3(FAR, s, 34.2, 24.6), p3(FAR, s, 34.2, 26.0), p3(FAR, s, lip, 27.2)]
        m.polygon("Cladding_Pale", q)
    beams = np.linspace(a + 1, b - 1, 11 if low else 19)
    for s in beams:
        m.beam("Steel_Grey", p3(FAR, s, lip + 1, 25.6), p3(FAR, s, 13.6, 25.6), 0.22, 4, round_=False)
        if not low:
            lattice(m, "Steel_Grey", p3(FAR, s, lip + 1.6, 27.4), p3(FAR, s, 32.5, 26.3), 1.9, bays=7, r=0.12, web=0.08, sides=3)
    # A second, lower box truss runs along the middle of the roof.
    for d in (15.0, 18.0):
        lattice(m, "Steel_Grey", p3(FAR, a + 3, d, 27.0), p3(FAR, b - 3, d, 27.0), 3.4, bays=12 if low else 24, r=0.16, web=0.1, sides=3)
    # The truss that carries it all, flat in the middle with long sloping ends.
    top, foot, end = 32.7, 27.5, 51.5
    d = lip + 1.0
    posts = np.linspace(-end + 1, end - 2, 13 if low else 23)
    height = lambda s: foot + (top - foot) * min(1.0, 0.28 + 0.72 * max(0.0, (end - abs(s)) / 16.5))
    chord = [(-end, foot + 1.4), (-end + 16.5, top), (end - 18, top), (end - 1.5, foot + 1.4)]
    for (s0, y0), (s1, y1) in zip(chord[:-1], chord[1:]):
        m.beam("Steel_Grey", p3(FAR, s0, d, y0), p3(FAR, s1, d, y1), 0.3, 4)
    m.beam("Steel_Grey", p3(FAR, -end, d, foot), p3(FAR, end - 1.5, d, foot), 0.3, 4)
    for i, (s0, s1) in enumerate(zip(posts[:-1], posts[1:])):
        mid = (s0 + s1) / 2
        for s in (s0 + 0.35, s1 - 0.35):
            m.beam("Steel_Grey", p3(FAR, s, d, foot), p3(FAR, mid, d, height(mid)), 0.2, 4 if not low else 3)
    lamps(m, FAR, np.linspace(a + 6, b - 6, 9), lip + 0.4, 27.9, low)
    # The name plate in the middle of the front edge.
    sign(m, "Hook_Sign_Far", [p3(FAR, s, lip - 0.06, y) for s, y in ((-7, 25.2), (7, 25.2), (7, 26.9), (-7, 26.9))])


def lamps(m: Mesh, front, places, d, y, low, tilt=0.55):
    """Floodlights in groups of four along a roof edge."""
    for s in places:
        for k in range(1 if low else 4):
            c = s + (k - 1.5) * 0.8 if not low else s
            w = 0.29 if not low else 1.3
            a, b = p3(front, c - w, d, y), p3(front, c + w, d, y)
            up = np.array(p3(front, c, d + tilt * 0.5, y + 0.58)) - np.array(p3(front, c, d, y))
            m.quad("Floodlight_Emissive", a, b, tuple(np.array(b) + up), tuple(np.array(a) + up))
            if not low:
                m.beam("Steel_Dark", p3(front, c, d + 0.25, y - 0.8), p3(front, c, d + 0.3, y + 0.35), 0.06, 3)


def sign(m: Mesh, node: str, corners):
    keep = m.node
    m.at(node)
    m.quads("Sign_Plate", [corners], [[(0, 1), (1, 1), (1, 0), (0, 0)]])
    m.at(keep)


# --------------------------------------------------------------------------
def kop(m: Mesh, crowd: Crowd, low: bool):
    """The Kop: one great bank of seats with two lines of ways in, under a roof hung from tubes."""
    m.at("Bowl_Structure")
    rows = rake(50, 0.8, Y0, 0.27, 0.49)
    lo, hi = (lambda d: -46.6 - min(d, 34) * 0.14), (lambda d: 46.6 + min(d, 34) * 0.16)
    # Aisles every 15 metres. Each letter fills a block of its own, just above the lower ways in.
    aisles = [-45, -30, -15, 0, 15, 30, 45]
    edges = [lo, *aisles, hi]
    ways = [Way(s, 1.6, 9, 12) for s in aisles[1:-1]] + [Way(s, 1.5, 33, 36) for s in aisles]
    tier(m, KOP, rows, split(edges, range(8, 16)), crowd, seat="Seats_Red", aisle="Aisle_Yellow", ways=ways, ao=deep(1, 0.5), low=low)
    for w in ways:
        way_in(m, KOP, rows, w, frame="Cladding_Grey")
        trim(m, KOP, rows, w)
    band(m, KOP, -46.6, 46.6, 0, -0.1, 0, Y0 + 0.25, "Concrete_Dark", shade=0.6)
    lettering(m, KOP, rows, -45, 45, 15, 27, "Hook_Letters_Kop", aisles=aisles, low=low)
    for side in (lo, hi):
        flank(m, KOP, rows, side, "Cladding_Grey", every=6 if low else 2)
    d_top, y_top = rows[-1].d + 0.8, rows[-1].y
    band(m, KOP, lo(d_top), hi(d_top), d_top, y_top, d_top, 25.5, "Concrete_Dark", shade=0.4)
    rear = 43.6
    line = [KOP.at(s, d) for s, d in ((lo(24), 24), (lo(40), rear - 1), (lo(40) + 1.5, rear), (hi(40) - 1.5, rear), (hi(40), rear - 1), (hi(24), 24))]
    m.wall("Brick_Red", line, 0, 7.5, foot=0.7)
    m.wall("Paint_Red", line, 7.5, 14.5)
    m.wall("Cladding_Pale", line, 14.5, 24.6)
    if not low:
        for s in np.linspace(-46, 46, 14):
            m.wall("Cladding_Grey", [KOP.at(s, rear + 0.1), KOP.at(s + 0.7, rear + 0.1)], 0, 16)
        for s in np.linspace(-38, 34, 9):
            m.wall("Glass_Red_Bay", [KOP.at(s, rear + 0.08), KOP.at(s + 4, rear + 0.08)], 0.2, 4.2)

    m.at("Cutaway_Right_Roof")
    a, b, lip = -51.5, 52.5, 3.2
    # White front edge, the red strip under it, then the deck over a shallow ridge.
    band(m, KOP, a, b, lip, 20.0, lip, 22.3, "Cladding_Pale")
    band(m, KOP, a, b, lip + 0.35, 18.9, lip + 0.35, 20.0, "Fascia_Red")
    band(m, KOP, a, b, lip, 20.0, lip + 0.35, 20.0, "Cladding_Grey", shade=0.6)
    band(m, KOP, a, b, lip + 0.35, 18.9, lip + 1.0, 19.3, "Steel_Dark")
    band(m, KOP, a, b, lip, 22.3, lip + 1.4, 22.5, "Steel_Grey")
    band(m, KOP, a, b, lip + 1.4, 22.45, 15.0, 24.4, "Roof_Polycarb_Old")
    band(m, KOP, a, b, 15.0, 24.5, 28.0, 26.3, "Roof_Cream")
    band(m, KOP, a, b, 28.0, 26.3, 44.6, 24.9, "Roof_Cream")
    band(m, KOP, a, b, 15.0, 23.2, 44.4, 24.0, "Roof_Under", shade=0.55)
    band(m, KOP, a, b, 15.0, 23.2, 15.0, 24.5, "Steel_Dark")
    band(m, KOP, a, b, 44.6, 24.0, 44.6, 24.9, "Cladding_Pale")
    for s in (a, b):
        m.polygon("Cladding_Pale", [p3(KOP, s, d, y) for d, y in ((lip, 20.0), (44.6, 23.9), (44.6, 24.9), (28, 26.3), (15, 24.5), (lip, 22.3))])
    lines = np.linspace(a + 1, b - 1, 9 if low else 17)
    for s in lines:
        m.beam("Steel_Grey", p3(KOP, s, lip + 1, 21.0), p3(KOP, s, 15, 23.4), 0.2, 4, round_=False)
        if not low:
            lattice(m, "Steel_Grey", p3(KOP, s, lip + 1.5, 23.0), p3(KOP, s, 17.5, 25.2), 2.2, bays=4, r=0.12, web=0.08, sides=3)
            lattice(m, "Steel_Grey", p3(KOP, s, 17.5, 25.3), p3(KOP, s, 40, 25.6), 1.6, bays=5, r=0.11, web=0.07, sides=3)
    # The long box truss across the front third.
    bays = 12 if low else 18
    arch = lambda k: 3.4 + 4.4 * math.sin(math.pi * k)
    for d in (11.5, 15.5):
        base = 23.9 + (d - 11.5) * 0.15
        top = [p3(KOP, a + 1 + (b - a - 2) * k, d + (0.6 if d < 13 else -0.6), base + arch(k)) for k in np.linspace(0, 1, 9)]
        for q0, q1 in zip(top[:-1], top[1:]):
            m.beam("Steel_Grey", q0, q1, 0.2, 4)
        m.beam("Steel_Grey", p3(KOP, a + 1, d, base), p3(KOP, b - 1, d, base), 0.2, 4)
        for i in range(bays):
            k0, k1 = i / bays, (i + 1) / bays
            km = (k0 + k1) / 2
            at = lambda k: a + 1 + (b - a - 2) * k
            peak = p3(KOP, at(km), d + (0.6 if d < 13 else -0.6), base + arch(km))
            m.beam("Steel_Grey", p3(KOP, at(k0), d, base), peak, 0.17, 4)
            m.beam("Steel_Grey", peak, p3(KOP, at(k1), d, base), 0.17, 4)
    if not low:
        for k in np.linspace(0, 1, 27):
            s = a + 1 + (b - a - 2) * k
            m.beam("Steel_Grey", p3(KOP, s, 12.1, 23.9 + arch(k)), p3(KOP, s, 14.9, 24.5 + arch(k)), 0.09, 3)
    lamps(m, KOP, np.linspace(a + 7, b - 7, 7), lip + 0.4, 23.1, low)


def trim(m: Mesh, front, rows, w: Way):
    """Yellow paint on the aisle round a way in."""
    r0, r1 = rows[w.first], rows[w.last]
    for s, t in ((w.s - w.half - 0.45, 0.45), (w.s + w.half, 0.45)):
        m.quad("Paint_Yellow", p3(front, s, r0.d, r0.y + 0.03), p3(front, s + t, r0.d, r0.y + 0.03), p3(front, s + t, r1.d + r1.go, r1.y + r1.rise + 0.03), p3(front, s, r1.d + r1.go, r1.y + r1.rise + 0.03))


# --------------------------------------------------------------------------
def road(m: Mesh, crowd: Crowd, low: bool):
    """Anfield Road, as rebuilt in 2023: a broad lower tier and a deep upper one behind a red front."""
    m.at("Bowl_Structure")
    lower = rake(24, 0.78, Y0, 0.24, 0.38)
    lo, hi = (lambda d: -39.5 - d * 0.1), (lambda d: 40.0)
    edges = [lo, -29, -14.5, 0, 14.5, 29, hi]
    ways = [Way(s, 1.6, 4, 7) for s in edges[1:-1]]
    # Visiting fans sit on the Main Stand's side of this end. Bigger allocations take more of it.
    away = {0: 0x10, 1: 0x10, 2: 0x10, 3: 0x20, 4: 0x20}
    tier(m, ROAD, lower, split(edges, range(16, 22), away), crowd, seat="Seats_Red", ways=ways, ao=deep(1, 0.7), low=low)
    for w in ways:
        way_in(m, ROAD, lower, w, frame="Cladding_Grey")
    band(m, ROAD, -39.5, 40, 0, -0.1, 0, Y0 + 0.25, "Concrete_Dark", shade=0.6)
    for side in (lo, hi):
        flank(m, ROAD, lower, side, "Cladding_Grey", every=6 if low else 2)
    d_low, y_low = lower[-1].d + 0.78, lower[-1].y
    a, b = -49.0, 47.0
    band(m, ROAD, a, b, d_low, y_low, d_low + 4.5, y_low, "Concrete_Dark", shade=0.5)
    band(m, ROAD, a, b, d_low + 4.5, y_low, d_low + 4.5, 11.0, "Concrete_Dark", shade=0.36)
    band(m, ROAD, a, b, d_low + 0.1, y_low, d_low + 0.1, y_low + 1.1, "Cladding_Grey")
    front = 19.4
    band(m, ROAD, a, b, front + 0.4, 9.7, d_low + 4.5, 9.9, "Concrete_Dark", shade=0.4)
    band(m, ROAD, a, b, front, 9.7, front, 11.6, "Fascia_Red")
    band(m, ROAD, a, b, front, 11.6, front + 0.5, 11.6, "Steel_Grey")
    upper = rake(33, 0.8, 11.1, 0.5, 0.61, d0=front + 0.5)
    ulo, uhi = (lambda d: a), (lambda d: b)
    uedges = [ulo, -36.2, -21.7, -7.2, 7.2, 21.7, 36.2, uhi]
    uways = [Way(s, 1.4, 0, 2) for s in uedges[1:-1]] + [Way(s, 1.4, 11, 14) for s in uedges[1:-1]]
    tier(m, ROAD, upper, split(uedges, range(16, 23)), crowd, seat="Seats_Red", ways=uways, index=1, ao=deep(0.9, 0.42), low=low)
    for w in uways:
        way_in(m, ROAD, upper, w, frame="Cladding_Grey", shade=0.9)
    d_up, y_up = upper[-1].d + 0.8, upper[-1].y
    band(m, ROAD, a, b, d_up, y_up, d_up, 34.0, "Concrete_Dark", shade=0.35)
    for s in (a, b):
        flank(m, ROAD, upper, s, "Cladding_Pale", y0=9.7, every=6 if low else 3, shade=0.9)
        # The tall grey side walls between the seats and the roof.
        q = [p3(ROAD, s, front - 1, 9.7), p3(ROAD, s, 58.4, 9.7), p3(ROAD, s, 58.4, 34), p3(ROAD, s, 14, 33), p3(ROAD, s, 14, 24)]
        m.polygon("Cladding_Pale", q, shade=0.92)

    # Outside: brick with cut corners, tall windows over red doors, then a dark open deck with
    # raking struts, and the pale band of the roof folded over it.
    rear = 58.4
    outline = [ROAD.at(s, d) for s, d in ((-62, 41), (-62, 47), (-51, rear), (51, rear), (62, 47), (62, 41))]
    m.wall("Brick_Red", outline, 0, 16.5, foot=0.75)
    m.slab("Concrete_Light", [ROAD.at(s, d) for s, d in ((-62, 30), (-62, 47), (-51, rear), (51, rear), (62, 47), (62, 30))], 16.5, shade=0.9)
    m.wall("Steel_Dark", [ROAD.at(s, d) for s, d in ((-60, 44), (-50, 52), (50, 52), (60, 44))], 16.5, 31, shade=0.5)
    bays = 14
    for i in range(bays):
        s = -49 + 98 * (i + 0.5) / bays
        if low and i % 2:
            continue
        m.wall("Glass_Red_Bay", [ROAD.at(s - 2.2, rear + 0.1), ROAD.at(s + 2.2, rear + 0.1)], 4.6, 13.6)
        m.wall("Paint_Red", [ROAD.at(s - 2.6, rear + 0.08), ROAD.at(s + 2.6, rear + 0.08)], 0.2, 4.2)
        if not low:
            e = -49 + 98 * i / bays
            m.beam("Steel_Grey", p3(ROAD, e, rear - 5.5, 16.5), p3(ROAD, e + 1.2, rear + 0.6, 29.6), 0.26, 4)
            m.beam("Steel_Grey", p3(ROAD, e + 3, rear - 1.5, 16.5), p3(ROAD, e + 1.6, rear + 0.4, 29.6), 0.16, 4)
    if not low:
        m.wall("Steel_Grey", [ROAD.at(s, d) for s, d in ((-61.6, 41), (-61.6, 46.7), (-50.8, 58), (50.8, 58), (61.6, 46.7), (61.6, 41))], 16.5, 17.7)
        # Windows on the cut corners.
        for sx in (-1, 1):
            q0, q1 = np.array([sx * 51.0, rear]), np.array([sx * 62.0, 47.0])
            t = (q1 - q0) / np.linalg.norm(q1 - q0)
            for k in (0.2, 0.8):
                c = q0 + (q1 - q0) * k + np.array([sx * 0.07, 0.07])
                m.wall("Glass_Red_Bay", [ROAD.at(*(c - t * 1.1)), ROAD.at(*(c + t * 1.1))], 3, 13)
    # The big pale side walls, each with a line of slot windows.
    for sx, s0 in ((-1, -62.4), (1, 58.0)):
        side = [ROAD.at(s0, d) for d in (21, 30, 41, 47)]
        m.wall("Roof_Side", side, [14.5, 11, 9.0, 16.5], [35.0, 35.4, 35.8, 35.9])
        if not low:
            for d in (37.4, 38.9, 40.4, 41.9):
                m.wall("Void", [ROAD.at(s0 + sx * 0.08, d), ROAD.at(s0 + sx * 0.08, d + 0.8)], 21.5, 26.0)

    m.at("Cutaway_Left_Roof")
    # Lip, see-through front slope with raking beams, a white band under its back edge, and the deck.
    lip, back_, ylip, yback = 5.0, 17.0, 29.7, 34.4
    la, lb = -39.0, 38.0
    ea, eb = -63.0, 58.6
    band(m, ROAD, la, lb, lip, ylip, lip, ylip + 0.9, "Cladding_Pale")
    band(m, ROAD, la, lb, lip, ylip, lip + 0.8, ylip, "Cladding_Grey", shade=0.7)
    m.grid("Roof_Polycarb", [[p3(ROAD, s, lip + 0.1, ylip + 0.9) for s in (la, lb)], [p3(ROAD, s, back_, yback + 0.9) for s in (la, lb)]])
    for s in np.linspace(la, lb, 7 if low else 12):
        m.beam("Steel_Grey", p3(ROAD, s, lip + 0.6, ylip + 0.2), p3(ROAD, s, back_ + 0.3, 31.2), 0.3, 4, round_=False)
    band(m, ROAD, ea + 8, eb - 4, back_, 28.4, back_, yback, "Cladding_Pale")
    # Folded ends: a solid facet each side, down to the corner of the lip.
    for s0, s1, skin in ((la, ea, "Roof_Side"), (lb, eb, "Roof_Polycarb")):
        m.polygon(skin, [p3(ROAD, s0, lip, ylip + 0.9), p3(ROAD, s0, back_, yback + 0.9), p3(ROAD, s1, back_ + 4, yback + 1)])
        m.polygon("Cladding_Pale", [p3(ROAD, s0, lip, ylip), p3(ROAD, s0, lip, ylip + 0.9), p3(ROAD, s1, back_ + 4, yback + 1), p3(ROAD, s1, back_ + 4, yback - 2.4)])
        m.polygon("Cladding_Grey", [p3(ROAD, s0, lip, ylip), p3(ROAD, s0, back_, 28.4), p3(ROAD, s1, back_ + 4, yback - 2.4)], shade=0.8)
    deck = [(ea, back_ + 4), (la, back_), (lb, back_), (eb, back_ + 4), (eb + 1, 47), (51, rear + 1.4), (-51, rear + 1.4), (ea, 47)]
    m.slab("Roof_Metal", [ROAD.at(s, d) for s, d in deck], [yback + 1.0] * 4 + [36.2, 35.6, 35.6, 36.2])
    m.slab("Roof_Under", [ROAD.at(s, d) for s, d in deck], [31.8, 28.4, 28.4, 31.8, 33.6, 33.8, 33.8, 33.6], shade=0.55)
    m.wall("Roof_Side", [ROAD.at(s, d) for s, d in ((ea, 47), (-51, rear + 1.4), (51, rear + 1.4), (eb + 1, 47))], [26, 29.4, 29.4, 26], [36.2, 35.6, 35.6, 36.2])
    band(m, ROAD, -36, 33, back_ + 1.2, yback + 1.5, back_ + 4.2, yback + 1.9, "Solar_Panel")
    lamps(m, ROAD, np.linspace(-34, 33, 6), lip + 0.4, ylip - 0.9, low, tilt=0.2)


# --------------------------------------------------------------------------
def main_stand(m: Mesh, crowd: Crowd, low: bool):
    """The Main Stand of 2016: three tiers, and a truss 140 metres long standing on the roof."""
    m.at("Bowl_Structure")
    # The front rows, a walkway, then the rest of the lower tier behind a low wall.
    paddock = rake(13, 0.78, Y0, 0.22, 0.28)
    d0, y0 = paddock[-1].d + 0.78, paddock[-1].y
    lower = rake(22, 0.78, y0 + 0.85, 0.32, 0.42, d0=d0 + 1.6)
    lo, hi = (lambda d: -51.5 - d * 0.16), (lambda d: 51.0 + d * 0.1)
    edges = [lo, -45, -35, -25, -15, -5, 5, 15, 25, 35, 45, hi]
    ways = [Way(s, 1.7, 8, 11) for s in edges[1:-1]]
    tier(m, MAIN, paddock, split(edges, range(23, 34)), crowd, seat="Seats_Red", ao=deep(1, 0.86), low=low)
    tier(m, MAIN, lower, split(edges, range(23, 34)), crowd, seat="Seats_Red", ways=ways, ao=deep(0.86, 0.62), low=low, row0=len(paddock))
    for w in ways:
        way_in(m, MAIN, lower, w, frame="Concrete_Light")
    band(m, MAIN, -53.4, 52.0, d0, y0, d0 + 1.6, y0, "Concrete_Light", shade=0.85)
    band(m, MAIN, -53.4, 52.0, d0 + 1.6, y0, d0 + 1.6, y0 + 0.95, "Cladding_Grey", shade=0.9)
    band(m, MAIN, -51.5, 51, 0, -0.1, 0, Y0 + 0.25, "Concrete_Light", shade=0.8)
    # The pale walkway along the front, on the Kop side of the tunnel.
    band(m, MAIN, -51.5, -19, 0.02, Y0 + 0.26, 0.6, Y0 + 0.26, "Concrete_Light")
    for side in (lo, hi):
        for rows in (paddock, lower):
            flank(m, MAIN, rows, side, "Cladding_Grey", every=6 if low else 3)
    d_low, y_low = lower[-1].d + 0.78, lower[-1].y
    a, b = -58.0, 57.0
    band(m, MAIN, a, b, d_low, y_low, d_low + 3.5, y_low, "Concrete_Dark", shade=0.5)
    band(m, MAIN, a, b, d_low + 3.5, y_low, d_low + 3.5, 15.4, "Concrete_Dark", shade=0.35)
    # Middle tier, narrow and darker, with lounges behind it.
    front = 25.4
    band(m, MAIN, a, b, front + 0.4, 14.0, d_low + 3.5, 14.2, "Concrete_Dark", shade=0.4)
    band(m, MAIN, a, b, front, 14.0, front, 15.7, "Fascia_Red")
    band(m, MAIN, a, b, front, 15.7, front + 0.5, 15.7, "Steel_Grey")
    middle = rake(9, 0.86, 15.2, 0.4, 0.45, d0=front + 0.5)
    medges = [a, -45, -35, -25, -15, -5, 5, 15, 25, 35, 45, b]
    tier(m, MAIN, middle, split(medges, range(23, 34)), crowd, seat="Seats_Dark_Red", index=1, ao=deep(0.75, 0.5), low=low)
    d_mid, y_mid = middle[-1].d + 0.86, middle[-1].y
    band(m, MAIN, a, b, d_mid, y_mid, d_mid + 1.6, y_mid, "Concrete_Dark", shade=0.45)
    band(m, MAIN, a, b, d_mid + 1.6, y_mid, d_mid + 1.6, y_mid + 3.0, "Glass_Exec_Box")
    # Upper tier
    front = 30.4
    band(m, MAIN, a, b, front + 0.4, 21.8, d_mid + 1.6, y_mid + 3.0, "Concrete_Dark", shade=0.4)
    band(m, MAIN, a, b, front, 21.8, front, 23.6, "Fascia_Red")
    band(m, MAIN, a, b, front, 23.6, front + 0.5, 23.6, "Steel_Grey")
    upper = rake(28, 0.8, 23.1, 0.46, 0.55, d0=front + 0.5)
    uedges = [a, -48, -38.5, -29, -19.5, -10, 0, 10, 19.5, 29, 38.5, 48, b]
    uways = [Way(s, 1.4, 6, 9) for s in uedges[1:-1]]
    tier(m, MAIN, upper, split(uedges, range(22, 34)), crowd, seat="Seats_Red", ways=uways, index=2, ao=deep(0.85, 0.4), low=low)
    for w in uways:
        way_in(m, MAIN, upper, w, frame="Cladding_Grey", shade=0.9)
    d_up, y_up = upper[-1].d + 0.8, upper[-1].y
    band(m, MAIN, a, b, d_up, y_up, d_up, 41, "Concrete_Dark", shade=0.35)
    for s in (a, b):
        flank(m, MAIN, upper, s, "Cladding_Pale", y0=14, every=7, shade=0.9)

    # Grey cheek walls at both ends, with their line of square windows.
    for sign_, x0, x1 in ((-1, -53.0, -68.5), (1, 53.0, 66.0)):
        path = [MAIN.at(x0, 10.5), MAIN.at(x0 + sign_ * 5, 17), MAIN.at(x1, 24), MAIN.at(x1 + sign_ * 1.5, 47.5)]
        m.wall("Cladding_Pale", path, [5, 6, 14, 24.8], [33, 36, 37.5, 41.5])
        m.wall("Brick_Red", path, 0, [5, 6, 14, 24.8])
        # Glazing between the wall and the roof.
        m.wall("Roof_Polycarb", path[:3], [33, 36, 37.5], [38.0, 40.6, 41.6])
        if not low:
            p, q = np.array(path[1]), np.array(path[2])
            n = np.array([-(q - p)[1], (q - p)[0]]) / np.linalg.norm(q - p) * 0.1
            n = n if n[1] < 0 else -n
            for k in np.linspace(0.08, 0.92, 6):
                c = p + (q - p) * k
                t = (q - p) / np.linalg.norm(q - p) * 0.55
                m.wall("Void", [c - t + n, c + t + n], 27.5, 28.6)

    # Outside: brick wings, a red band over brick fins with glass between them, a dark open
    # terrace, and pale metal folded over the top.
    rear = 65.0
    plan = [(-68.5, 24), (-70, 47.5), (-57, 63), (57, 63), (70, 47.5), (66, 24)]
    outline = [MAIN.at(s, d) for s, d in plan]
    m.wall("Brick_Red", outline[1:5], 0, 25, foot=0.75)
    m.slab("Concrete_Light", [MAIN.at(s, d) for s, d in ((-70, 47.5), (-57, 65), (57, 65), (70, 47.5), (70, 40), (-70, 40))], 25.0, shade=0.8)
    for sx in (-1, 1):
        wing = [MAIN.at(s, d) for s, d in ((sx * 44, 62), (sx * 44, rear + 1), (sx * 58, rear + 1), (sx * 58, 62))]
        m.block("Brick_Red", wing, 0, 25, drop="y")
        if not low:
            m.wall("Cladding_Grey", [MAIN.at(sx * 47.5, rear + 1.1), MAIN.at(sx * 54.5, rear + 1.1)], 11.5, 20.5)
            m.wall("Glass_Red_Bay", [MAIN.at(sx * 45, rear + 1.1), MAIN.at(sx * 46.4, rear + 1.1)], 3, 23)
    m.wall("Glass_Red_Bay", [MAIN.at(-44, 63.2), MAIN.at(44, 63.2)], 4.5, 19)
    m.wall("Paint_Red", [MAIN.at(-44, rear + 0.6), MAIN.at(44, rear + 0.6)], 18.6, 24.6)
    m.slab("Paint_Red", [MAIN.at(-44, 63), MAIN.at(-44, rear + 0.6), MAIN.at(44, rear + 0.6), MAIN.at(44, 63)], 18.6, shade=0.6)
    # The club's name, painted by the game.
    sign(m, "Hook_Sign_Main", [p3(MAIN, s, rear + 0.75, y) for s, y in ((17, 19.8), (-17, 19.8), (-17, 23.4), (17, 23.4))])
    for i in range(14):
        s = -42.2 + 84.4 * i / 13
        m.box("Brick_Red", (*[-s - 0.55, 4.0], 40.5 + 62.8), (-s + 0.55, 18.6, 40.5 + rear + 1.0), skip="yYz")
    for i in range(5, 8):
        s = -42.2 + 84.4 * i / 13
        m.wall("Paint_Red", [MAIN.at(s + 0.6, 63.4), MAIN.at(s + 5.9, 63.4)], 4.2, 7.4)
    # The terrace in front, its steps and red ramp.
    m.block("Brick_Red", [MAIN.at(s, d) for s, d in ((-60, 60), (-60, 76), (60, 76), (60, 60))], 0, 4.2, drop="y", top="Paving", shade=0.95)
    for sx in (-1, 1):
        for k in range(1 if low else 5):
            high = 4.2 * (1 - (k + 1) / 6) if not low else 2.1
            deep_ = 76 + (k + 1) * 1.1
            m.block("Paving", [MAIN.at(s, d) for s, d in ((sx * 14, 76), (sx * 14, deep_), (sx * 44, deep_), (sx * 44, 76))], 0, high, drop="yz", shade=0.9 - 0.05 * k)
    m.wall("Paint_Red", [MAIN.at(-46, 82.4), MAIN.at(-20, 82.4)], 0, [4.4, 0.8])
    m.wall("Void", [MAIN.at(-9, 76.1), MAIN.at(9, 76.1)], 0, 3.4)
    m.wall("Steel_Dark", [MAIN.at(s, d) for s, d in ((-68, 45), (-55, 59), (55, 59), (68, 45))], 25, 33, shade=0.5)
    m.wall("Roof_Side", [MAIN.at(s, d) for s, d in ((-68.5, 24), (-70, 47.5), (-57, 66), (57, 66), (70, 47.5), (66, 24))], [24, 30, 33, 33, 30, 24], [42.4, 43.0, 42.0, 42.0, 43.0, 42.4])
    if not low:
        rng = np.random.default_rng(5)
        for s in np.linspace(-52, 52, 14):
            m.beam("Steel_Grey", p3(MAIN, s, 59.5, 25), p3(MAIN, s + 1.5, 64.8, 33.2), 0.2, 4)
            x = float(-s + rng.uniform(-2, 2))
            m.box("Steel_Grey", (x - 1.6, 25, 40.5 + 60.2), (x + 1.6, 25 + rng.uniform(1.4, 3.2), 40.5 + 62.6), skip="y", shade=rng.uniform(0.6, 1))
        m.wall("Steel_Grey", [MAIN.at(-57, 64.9), MAIN.at(57, 64.9)], 25, 26.2)
        for sx in (-1, 1):
            q0, q1 = np.array([sx * 57.0, 63.0]), np.array([sx * 70.0, 47.5])
            t = (q1 - q0) / np.linalg.norm(q1 - q0)
            for k in (0.3, 0.7):
                c = q0 + (q1 - q0) * k + np.array([sx * 0.1, 0.08])
                m.wall("Glass_Red_Bay", [MAIN.at(*(c - t)), MAIN.at(*(c + t))], 3, 22)

    m.at("Cutaway_Near_Roof")
    lip, back_, ylip, yback = 5.5, 21.0, 37.2, 41.4
    la, lb = -50.0, 47.0
    ea, eb = -70.0, 67.0
    band(m, MAIN, la, lb, lip, ylip, lip, ylip + 1.0, "Cladding_Pale")
    band(m, MAIN, la, lb, lip, ylip, lip + 0.8, ylip, "Cladding_Grey", shade=0.7)
    m.grid("Roof_Polycarb", [[p3(MAIN, s, lip + 0.1, ylip + 1.0) for s in (la, lb)], [p3(MAIN, s, back_, yback + 0.8) for s in (la, lb)]])
    for s in np.linspace(la, lb, 8 if low else 15):
        m.beam("Steel_Grey", p3(MAIN, s, lip + 0.6, ylip + 0.3), p3(MAIN, s, back_ + 0.3, 39.0), 0.34, 4, round_=False)
    band(m, MAIN, ea + 8, eb - 6, back_, 36.4, back_, yback, "Roof_Under")
    for s0, s1, skin in ((la, ea, "Roof_Side"), (lb, eb, "Roof_Polycarb")):
        m.polygon(skin, [p3(MAIN, s0, lip, ylip + 1.0), p3(MAIN, s0, back_, yback + 0.8), p3(MAIN, s1, back_ + 5, yback + 0.9)])
        m.polygon("Cladding_Pale", [p3(MAIN, s0, lip, ylip), p3(MAIN, s0, lip, ylip + 1.0), p3(MAIN, s1, back_ + 5, yback + 0.9), p3(MAIN, s1, back_ + 5, yback - 1.0)])
        if skin != "Roof_Polycarb":
            m.polygon("Cladding_Grey", [p3(MAIN, s0, lip, ylip), p3(MAIN, s0, back_, 36.4), p3(MAIN, s1, back_ + 5, yback - 2)], shade=0.8)
    deck = [(ea, back_ + 5), (la, back_), (lb, back_), (eb, back_ + 5), (70.4, 47.5), (57.4, rear + 1.4), (-57.4, rear + 1.4), (-70.4, 47.5)]
    m.slab("Roof_Metal", [MAIN.at(s, d) for s, d in deck], [yback + 0.9] * 4 + [43.2, 42.6, 42.6, 43.2])
    m.slab("Roof_Under", [MAIN.at(s, d) for s, d in deck], [38.5, 36.4, 36.4, 38.5, 40.6, 41.2, 41.2, 40.6], shade=0.6)
    # The truss: a box of heavy tubes on two rails, its ends raked down to the deck.
    foot, top, d0, d1 = 42.7, 49.0, back_ + 1.0, back_ + 6.0
    end, flat = 69.0, 57.0
    n = 11 if low else 19
    xs = np.linspace(-flat, flat, n + 1)
    for d in (d0, d1):
        inset = 0.5 if d == d0 else -0.5
        m.beam("Steel_Grey", p3(MAIN, -end, d, foot), p3(MAIN, end, d, foot), 0.42, 6)
        m.beam("Steel_Grey", p3(MAIN, -flat, d + inset, top), p3(MAIN, flat, d + inset, top), 0.42, 6)
        for e in (-1, 1):
            m.beam("Steel_Grey", p3(MAIN, e * 70.5, d, 35.5), p3(MAIN, e * flat, d + inset, top), 0.42, 6)
            m.beam("Steel_Grey", p3(MAIN, e * flat, d, foot), p3(MAIN, e * flat, d + inset, top), 0.26, 4)
        for x0, x1 in zip(xs[:-1], xs[1:]):
            mid = (x0 + x1) / 2
            m.beam("Steel_Grey", p3(MAIN, x0, d, foot), p3(MAIN, mid, d + inset, top), 0.26, 4)
            m.beam("Steel_Grey", p3(MAIN, mid, d + inset, top), p3(MAIN, x1, d, foot), 0.26, 4)
            if not low:
                m.beam("Steel_Grey", p3(MAIN, mid, d, foot), p3(MAIN, mid, d + inset, top), 0.14, 3)
    for x in np.linspace(-flat, flat, 7 if low else 20):
        m.beam("Steel_Grey", p3(MAIN, x, d0 + 0.5, top), p3(MAIN, x, d1 - 0.5, top), 0.2, 4)
        m.beam("Steel_Grey", p3(MAIN, x, d0, foot), p3(MAIN, x, d1, foot), 0.2, 4)
    lamps(m, MAIN, np.linspace(-44, 41, 8), lip + 0.5, ylip - 0.9, low, tilt=0.2)
    m.box("Steel_Grey", (-22, 42.8, 83), (-15, 44.4, 88))
    m.box("Steel_Grey", (12, 42.8, 83), (24, 44.2, 88))


# --------------------------------------------------------------------------
def corners(m: Mesh, crowd: Crowd, low: bool):
    """What fills the gaps between the four stands."""
    m.at("Bowl_Structure")
    # Anfield Road to the Dalglish: seats on the diagonal, a grey wall and hospitality windows over them.
    r = math.sqrt(0.5)
    nw = Straight((-57.6, -39.4), (r, -r), (-r, -r))
    rows = rake(15, 0.82, 1.6, 0.27, 0.36, d0=4.6)
    seats = [Block(lambda d: 2.6 - d, lambda d: -1.0, 34), Block(lambda d: 0.4, lambda d: d - 1.4, 35)]
    tier(m, nw, rows, seats, crowd, seat="Seats_Red", ways=[Way(-3.5, 1.3, 5, 8)], ao=deep(1, 0.7), low=low)
    way_in(m, nw, rows, Way(-3.5, 1.3, 5, 8), frame="Cladding_Grey")
    band(m, nw, -2.4, 3.6, 4.6, -0.1, 4.6, 1.9, "Concrete_Dark", shade=0.6)
    top = rows[-1].d + 0.82
    band(m, nw, -13.5, 14.5, top, rows[-1].y, top + 3, rows[-1].y, "Concrete_Dark", shade=0.5)
    # The big folded wall under the Anfield Road roof.
    fold = [(-78.5, -47.2), (-71.5, -53.5), (-66.0, -55.5), (-61.0, -57.5)]
    m.wall("Cladding_Pale", fold, [15.5, 15.5, 15.5, 15.5], [32.5, 31.5, 28.5, 24.8], shade=0.95)
    m.wall("Concrete_Light", [(-80, -50), (-73, -56.2), (-61, -60.5)], 6.0, 15.5, shade=0.8)
    m.slab("Cladding_Grey", [(-78.5, -47.2), (-71.5, -53.5), (-73, -56.2), (-80, -50)], 15.5, shade=0.7)
    m.slab("Cladding_Grey", [(-71.5, -53.5), (-66.0, -55.5), (-61, -57.5), (-61, -60.5), (-73, -56.2)], 15.5, shade=0.7)
    for y in (8.6, 12.0):
        m.wall("Fascia_Red", [(-72.4, -55.7), (-61.2, -59.9)], y - 1.0, y)
        m.wall("Glass_Exec_Box", [(-72.4, -55.75), (-61.2, -59.95)], y, y + 1.7)
    outline = [(-96, -50.5), (-96, -56), (-78, -74), (-61, -74)]
    m.wall("Brick_Red", outline, 0, 16, foot=0.7)
    m.slab("Concrete_Light", [(-96, -47), (-96, -56), (-78, -74), (-61, -74), (-61, -57.5), (-78.5, -47.2)], 16.0, shade=0.9)

    # The Dalglish to the Kop: a way out at pitch level under a small block of seats, with red strips over it.
    ne = Straight((55.0, -43.2), (r, r), (r, -r))
    rows = rake(8, 0.82, 5.0, 0.36, 0.4, d0=9.0)
    tier(m, ne, rows, [Block(lambda d: 1.8 - d, lambda d: d - 2.0, 7)], crowd, seat="Seats_Red", ao=deep(0.9, 0.7), low=low)
    band(m, ne, -6.4, 6.4, 9.0, 3.4, 9.0, 5.9, "Cladding_Grey")
    band(m, ne, -6.4, 6.4, 9.2, 0, 9.2, 3.4, "Void")
    m.polygon("Concrete_Light", [p3(ne, -6.4, 9, 5.9), p3(ne, -6.4, 9, 0), p3(ne, -2.0, 4, 0), p3(ne, -2.0, 4, 1.4)], shade=0.8)
    m.polygon("Concrete_Light", [p3(ne, 6.4, 9, 5.9), p3(ne, 6.4, 9, 0), p3(ne, 2.0, 4, 0), p3(ne, 2.0, 4, 1.4)], shade=0.8)
    top = rows[-1].d + 0.82
    m.wall("Concrete_Light", [ne.at(-13, top + 1), ne.at(13, top + 1)], 6.0, 17.6, shade=0.85)
    for y in (9.4, 13.2):
        m.wall("Fascia_Red", [ne.at(-9, top + 0.5), ne.at(9.5, top + 0.5)], y, y + 1.2)
        m.wall("Glass_Exec_Box", [ne.at(-9, top + 0.6), ne.at(9.5, top + 0.6)], y + 1.2, y + 2.8)
    m.slab("Cladding_Grey", [ne.at(-9, top + 0.4), ne.at(9.5, top + 0.4), ne.at(9.5, top + 2), ne.at(-9, top + 2)], 16.3)
    m.wall("Brick_Red", [(50.5, -72), (66, -72), (84, -54), (84, -49)], 0, 17.6, foot=0.7)
    m.slab("Concrete_Light", [(50.5, -56), (50.5, -72), (66, -72), (84, -54), (84, -49), (70, -49)], 17.6)

    # The Main Stand to the Kop: low walls, a gate, and the club shop behind.
    m.wall("Concrete_Light", [(58.6, 47.0), (57.8, 52), (53.4, 54)], 0, 3.2, shade=0.85)
    m.wall("Void", [(58.4, 48.0), (57.9, 51.4)], 0, 2.8)
    m.wall("Cladding_Grey", [(66, 49.5), (74, 55), (69.0, 64)], 0, 14, shade=0.9)
    # The Main Stand to Anfield Road: a tall grey core that both roofs meet.
    core = [(-55.5, 55), (-61.5, 43.5), (-66.5, 41.5), (-78, 49.2), (-78, 62), (-67, 66)]
    m.block("Cladding_Pale", core, 0, [33, 29, 29, 33, 36, 37.5], shade=0.92, drop="y")
    m.wall("Void", [(-60.6, 45.0), (-58.4, 49.3)], 0.2, 4.6)
    m.wall("Brick_Red", [(-99.6, 62), (-88, 72), (-70, 88)], 0, 18, foot=0.7)
    m.slab("Concrete_Light", [(-99.6, 62), (-88, 72), (-70, 88), (-66, 64.5), (-78, 50)], 18)


def scoreboards(m: Mesh):
    """One screen in the corner by the Kop, one on the grey wall by the Main Stand."""
    m.at("Bowl_Structure")
    # NW hook: over the far left corner, on the big wall.
    a, b = np.array([-74.6, -50.2]), np.array([-66.6, -54.6])
    n = np.array([0.48, 0.88]) * 0.35
    for off, pad, name in ((0.0, 0.35, None), (0.12, 0.0, "NW")):
        t = (b - a) / np.linalg.norm(b - a)
        p, q = a + n + n / 0.35 * off - t * pad, b + n + n / 0.35 * off + t * pad
        y0, y1 = 18.4 - pad, 22.9 + pad
        c = [(p[0], y0, p[1]), (q[0], y0, q[1]), (q[0], y1, q[1]), (p[0], y1, p[1])]
        if name:
            screen(m, name, *c)
        else:
            m.quad("Steel_Dark", *c)
    a, b = np.array([61.5, 44.0]), np.array([54.5, 50.5])
    t = (b - a) / np.linalg.norm(b - a)
    n = np.array([-t[1], t[0]])
    n = n if n @ np.array([-1, -1]) > 0 else -n
    for off, pad, name in ((0.0, 0.35, None), (0.12, 0.0, "SE")):
        p, q = a + n * off - t * pad, b + n * off + t * pad
        y0, y1 = 13.0 - pad, 17.4 + pad
        c = [(p[0], y0, p[1]), (q[0], y0, q[1]), (q[0], y1, q[1]), (p[0], y1, p[1])]
        if name:
            screen(m, name, *c)
        else:
            m.quad("Steel_Dark", *c)
    for x, z in ((60.6, 45.2), (55.6, 50.0)):
        m.beam("Steel_Dark", (x, 0, z), (x, 13, z), 0.28, 6)


def site(m: Mesh, low: bool):
    """Streets, terraces of houses, the plaza and Stanley Park's trees."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1892)
    ground = [(-190, -170), (190, -170), (190, 185), (-190, 185)]
    m.slab("Asphalt", ground, -0.14)
    m.slab("Paving", [(-72, 100), (72, 100), (78, 150), (-78, 150)], -0.08)
    m.slab("Paving", [(102, -60), (122, -60), (122, 100), (102, 100)], -0.08, shade=0.95)
    m.slab("Grass_Park", [(-190, -170), (-128, -170), (-128, 185), (-190, 185)], -0.07)
    m.slab("Grass_Park", [(-128, -170), (-70, -170), (-84, -100), (-128, -84)], -0.07)
    # The club shop: a wedge of grey roof over a red glass front.
    shop = [(72, 62), (100, 58), (103, 86), (80, 92)]
    m.block("Paint_Red", shop, 0, [6.5, 9.5, 9.5, 6.5], drop="Y")
    m.slab("Cladding_Grey", [(69, 60), (102, 55.5), (105.5, 88), (78, 95)], [6.6, 9.8, 9.8, 6.6])
    m.wall("Glass_Red_Bay", [(103.1, 60), (103.4, 84)], 0.3, 6.4)

    def terrace(x, z, length, turn, shade):
        """A row of brick houses under one slate roof."""
        c, s = math.cos(turn), math.sin(turn)
        at = lambda u, v: (x + u * c - v * s, z + u * s + v * c)
        w, eaves, ridge = 4.1, 5.6, 8.3
        for v in (-w, w):
            m.wall("House_Brick", [at(-length / 2, v), at(length / 2, v)], 0, eaves, shade=shade)
            a, b, e, f = at(-length / 2, v * 1.07), at(length / 2, v * 1.07), at(length / 2, 0), at(-length / 2, 0)
            m.quad("House_Slate", (a[0], eaves - 0.1, a[1]), (b[0], eaves - 0.1, b[1]), (e[0], ridge, e[1]), (f[0], ridge, f[1]), shade=shade)
        for u in (-length / 2, length / 2):
            p, q, o = at(u, -w), at(u, w), at(u, 0)
            m.polygon("Brick_Dark", [(p[0], 0, p[1]), (q[0], 0, q[1]), (q[0], eaves, q[1]), (o[0], ridge, o[1]), (p[0], eaves, p[1])], shade=shade)
        if not low:
            for u in np.arange(-length / 2 + 5.2, length / 2, 10.4):
                cx, cz = at(u, 0)
                m.block("Brick_Dark", [at(u - 0.4, -0.9), at(u + 0.4, -0.9), at(u + 0.4, 0.9), at(u - 0.4, 0.9)], ridge - 0.8, ridge + 1.2, shade=shade, drop="y")

    # Across Walton Breck Road, behind the Kop.
    for z in (-120, -98, -76, -54, -32, -10, 12, 34, 56, 78, 100, 122, 144):
        terrace(157 + rng.uniform(-2, 2), z, 52, 0, rng.uniform(0.82, 1.0))
    for z in (-95, -45, 5, 55, 110):
        terrace(126, z, 40, math.pi / 2, rng.uniform(0.85, 1.0))
    # Behind the Dalglish.
    for z in (-112, -138, -160):
        for x in (-34, 40, 96):
            terrace(x, z, 70 if x < 90 else 34, 0, rng.uniform(0.82, 1.0))
    # Beyond the plaza.
    for x in np.arange(-108, 112, 22):
        terrace(x, 172, 24, math.pi / 2, rng.uniform(0.82, 1.0))
    trees = 26 if low else 74
    for _ in range(trees):
        m.tree(rng.uniform(-188, -134), rng.uniform(-165, 180), -0.05, rng.uniform(9, 16), rng)
    for x, z in ((-64, 112), (-48, 140), (-24, 146), (24, 146), (48, 140), (64, 112), (110, -52), (111, 98)):
        m.tree(x, z, -0.05, rng.uniform(6, 9), rng)


def boards(m: Mesh):
    """Boards on three sides, and on the Main Stand's own wall either side of the dugouts."""
    pitch_boards(m, "Far", [(-54.5, -38.05), (54.5, -38.05)])
    pitch_boards(m, "Right", [(57.9, -37.2), (57.9, 38.2)])
    pitch_boards(m, "Left", [(-57.9, 38.2), (-57.9, -37.2)])
    pitch_boards(m, "Near", [(50.5, 40.36), (17.5, 40.36)])
    pitch_boards(m, "Near_Left", [(-17.5, 40.36), (-50.5, 40.36)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    dalglish(m, crowd, low)
    kop(m, crowd, low)
    road(m, crowd, low)
    main_stand(m, crowd, low)
    corners(m, crowd, low)
    scoreboards(m)
    site(m, low)
    return m, crowd


META = {
    "name": "Anfield",
    "aliases": ["Anfield Stadium", "Anfield Road"],
    "clearance": {"clearance_x": 5.4, "clearance_z": 4.0},
    "capacity": 61276,
    "cameras": {
        "stadium_pan": {"orbit_radius": 150.0, "height_y": 70.0, "target_y": 12.0, "start_angle_deg": 38.0, "sweep_deg": 32.0},
        "crowd_home": {"pos": [30.0, 2.8, 0.0], "aim": [62.0, 7.5, 0.0]},
        "crowd_away": {"pos": [-36.0, 2.8, 14.0], "aim": [-62.0, 5.5, 27.0]},
    },
    "led_boards": [
        {"node": "Hook_LED_Far", "repeat_x": 3.0},
        {"node": "Hook_LED_Right", "repeat_x": 2.0},
        {"node": "Hook_LED_Left", "repeat_x": 2.0},
        {"node": "Hook_LED_Near", "repeat_x": 1.0},
        {"node": "Hook_LED_Near_Left", "repeat_x": 1.0},
    ],
    "emissive_night": [
        {"material": "Floodlight_Emissive", "day": 0.12, "night": 4.5},
        {"material": "Glass_Exec_Box", "day": 0.08, "night": 0.9},
        {"material": "Glass_Red_Bay", "day": 0.0, "night": 0.8},
        {"material": "Fascia_Red", "day": 0.2, "night": 1.2},
    ],
    "no_shadow_cast": ["Roof_Polycarb", "Roof_Polycarb_Old", "Glass_Exec_Box", "Glass_Red_Bay", "Floodlight_Emissive", bundle.SITE],
    "lettering": [
        {"node": "Hook_Letters_Kop", "text": "club_code", "seats": 132, "rows": 13, "colour": "#f2f2ee", "between": "diamond"},
        {"node": "Hook_Sign_Far", "text": "stadium", "colour": "#b5141b", "ground": "#eceeef", "aspect": 8.2},
        {"node": "Hook_Sign_Main", "text": "club", "colour": "#f4f4f2", "ground": "#b5141b", "aspect": 9.4},
    ],
    "floodlights": [[-40.0, 28.2, -41.6], [40.0, 28.2, -41.6], [-40.0, 36.6, 46.5], [40.0, 36.6, 46.5]],
}


def pictures():
    t = textures.standard()
    t["house_front"] = textures.windows(2, 2, wall=(142, 78, 62), pane=(46, 54, 64), door=True)
    return t


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="anfield", half=(52.5, 34.0), meta=META, out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
