#!/usr/bin/env python3
"""Builds the Signal Iduna Park bundle: `python3 tools/stadiums/signal-iduna-park/build.py`.

The ground in Dortmund: one huge standing terrace behind the left goal, two tiers on
the other three sides, corners that hang in the air, and a white roof held up by eight
yellow pylons. The outline comes from an open map. Heights and the places of the roof,
the trusses and the pylons were worked out from photos, by fitting them to the pitch and
to that outline. The photos themselves were only looked at. The dugouts and the tunnel
are in the east, so the cameras sit there: the far side of the TV picture is the west,
the left end is the south terrace and the right end is north.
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
from groundkit.stands import Block, Crowd, Ring, Straight, Way, back, band, flank, lattice, pitch_boards, rake, screen, tier, underlay, way_in  # noqa: E402

YELLOW = "#f7d000"

MATERIALS = {
    **COMMON,
    "Glass_Exec_Box": {**COMMON["Glass_Exec_Box"], "rough": 0.55},
    "Seats_Black": {**SEATED, "colour": "#34373c"},
    "Seats_Yellow": {**SEATED, "colour": "#f2c81a"},
    "Seats_Grey": {**SEATED, "colour": "#9b9ea3"},
    "Seats_Pale": {**SEATED, "colour": "#bcb9b2"},
    "Aisle_Grey": {"map": "aisle_plain", "rough": 0.85, "colour": "#9c9d9f", "tile": 1.0},
    "Terrace": {"map": "terrace", "rough": 0.9, "colour": "#5a626a", "tile": (6.0, 3.0)},
    "Paint_Yellow": {"rough": 0.6, "colour": "#eec211"},
    "Fascia_Dark": {"rough": 0.55, "metal": 0.1, "colour": "#24262a"},
    "Rail_Grey": {"rough": 0.5, "metal": 0.3, "colour": "#a3a8ad"},
    "Steel_Yellow": {"rough": 0.42, "metal": 0.05, "colour": YELLOW},
    "Truss_Grey": {"rough": 0.5, "metal": 0.2, "colour": "#8f949b"},
    "Roof_White": {"map": "ribbed", "rough": 0.5, "metal": 0.1, "colour": "#e8eaec", "tile": (6.4, 60.0)},
    "Roof_Under": {"map": "ribbed", "rough": 0.85, "metal": 0.05, "colour": "#8d8790", "glow": "#5f5a62", "tile": 5.0},
    "Roof_Edge": {"rough": 0.45, "colour": "#eef0f1"},
    "Solar_Panel": {"map": "solar", "rough": 0.22, "metal": 0.2, "colour": "#cfd6e6", "tile": (5.2, 4.4)},
    "Window_Strip": {"map": "strip", "rough": 0.16, "metal": 0.2, "colour": "#77828a", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (10.0, 4.0)},
    "Daylight": {"map": "framed_panels", "rough": 0.5, "colour": "#cfd8df", "glow": "#dfe8f0", "glow_map": "framed_panels", "tile": 9.0},
    "Band_White": {"map": "seams", "rough": 0.45, "metal": 0.05, "colour": "#e9ebed", "tile": (9.0, 5.0)},
    "Concrete_Pale": {"map": "concrete", "rough": 0.88, "colour": "#cbc7bd", "tile": 7.0},
    "Window_Tall": {"map": "tall", "rough": 0.25, "metal": 0.15, "colour": "#59636a", "tile": (4.0, 6.0)},
    "Glass_Street": {"map": "curtain_wall", "rough": 0.14, "metal": 0.2, "colour": "#6f7d86", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (12.0, 5.0)},
    "Track_Red": {"map": "tarmac", "rough": 0.95, "colour": "#9c3b33", "tile": 12.0},
    "Terrace_Old": {"map": "terrace", "rough": 0.95, "colour": "#8a857a", "tile": (6.0, 3.0)},
    "Canopy_Dark": {"map": "ribbed", "rough": 0.7, "metal": 0.1, "colour": "#4c4d50", "tile": 5.0},
    "Hall_Wall": {"map": "ribbed", "rough": 0.8, "colour": "#b98f70", "tile": 9.0},
    "Car_Park": {"map": "bays", "rough": 0.95, "colour": "#5d5f63", "tile": (20.0, 34.0)},
}

NEAR = Straight((0, 40.0), (-1, 0), (0, 1))  # s runs towards the terrace
FAR = Straight((0, -39.7), (1, 0), (0, -1))  # s runs away from it
RIGHT = Straight((59.6, 0), (0, 1), (1, 0))  # s runs towards the cameras
LEFT = Straight((-61.4, 0), (0, -1), (-1, 0))  # s runs away from them

WALKWAY = 15
SIDE_ROWS = rake(31, 0.8, 1.6, 0.46, 0.58, d0=0.6)
END_ROWS = rake(26, 0.8, 1.6, 0.31, 0.4, d0=0.9)
WALL_LOW = rake(36, 0.8, 1.8, 0.37, 0.49, d0=0.6)
WALL_HIGH = rake(25, 0.8, 18.0, 0.6, 0.63, d0=31.6)
WALL_HALF = 51.0

# The upper tier is one long line of rows round three sides. Behind the goal and in the corners it
# starts low; along the pitch the first thirteen rows are left out, for the lower tier's last ones.
RING_ROWS = rake(40, 0.9, 12.6, 0.517, 0.548, d0=0.4)
STEP = 13
STEP_X = 65.5


def upper_line():
    """The upper tier's front, from the middle of the near side leftwards. Its corners are nearly sharp."""
    r, z = 1.5, 57.0
    left, right = 86.0, 82.0
    p, n, marks = [(0.0, z)], [(0.0, 1.0)], {}

    def go(x, z_, nx, nz):
        p.append((x, z_))
        n.append((nx, nz))

    def turn(cx, cz, a0, name):
        marks[name] = len(p) - 1
        for k in range(1, 9):
            a = a0 + k * math.pi / 16
            go(cx - math.sin(a) * r, cz + math.cos(a) * r, -math.sin(a), math.cos(a))
        marks[name + "_end"] = len(p) - 1

    go(-left + r, z, 0, 1)
    turn(-left + r, z - r, 0, "nl")
    go(-left, -z + r, -1, 0)
    turn(-left + r, -z + r, math.pi / 2, "fl")
    go(right - r, -z, 0, -1)
    turn(right - r, -z + r, math.pi, "fr")
    go(right, z - r, 1, 0)
    turn(right - r, z - r, 3 * math.pi / 2, "nr")
    go(0.0, z, 0, 1)
    ring = Ring(p, n)
    return ring, {k: float(ring.k[v]) for k, v in marks.items()}


UPPER, MARK = upper_line()
ROUND = UPPER.length
NEAR_S = lambda x: (-x) % ROUND if x < 0 else ROUND - x
FAR_S = lambda x: MARK["fl_end"] + (x + 84.5)
END_S = lambda z: MARK["fr_end"] + (z + 55.5)


def visitors(z):
    return 0x10 if z > 3 else 0


# --------------------------------------------------------------------------
def deep(front, under):
    return lambda k: front + (under - front) * k**1.2


# Yellow blocks between black ones: where each starts and ends from the halfway line, and whether an aisle follows.
PATTERN = ((0.0, 3.2, 1, 1), (3.2, 5.2, 1, 0), (5.2, 12.4, 0, 1), (12.4, 15.5, 0, 0), (15.5, 26.5, 1, 0), (26.5, 30.0, 0, 2), (30.0, 36.5, 0, 0), (36.5, 40.0, 1, 1), (40.0, 48.5, 1, 0), (48.5, 58.0, 0, 1))
AISLE = 0.6


def side_blocks(first_section):
    """The lower tier along the pitch, as blocks and the colour of each. An aisle of kind 2 only runs through its upper half."""
    half = []
    for a, b, yellow, aisle in PATTERN:
        half.append((a, b, yellow, aisle, half[-1][3] if half else 0))
    out, colours = [], []
    whole = [(-b, -a, y, before, after) for a, b, y, after, before in half[::-1]] + [(a, b, y, after, before) for a, b, y, after, before in half]
    split = SIDE_ROWS[WALKWAY].d
    gap = lambda kind, d: AISLE if kind == 1 or (kind == 2 and d > split) else 0.0
    for i, (a, b, y, hi, lo) in enumerate(whole):
        out.append(Block(lambda d, a=a, k=lo: a + gap(k, d) * (a != 0), lambda d, b=b, k=hi: b - gap(k, d) * (b != 0), first_section + i // 3))
        colours.append(y)
    # The two halves meet at the halfway line without an aisle.
    return out, colours


def side(m: Mesh, crowd: Crowd, low: bool, front, first_section: int):
    """A lower tier along the pitch: black seats with yellow blocks in them."""
    far = front is FAR
    m.at("Bowl_Structure")
    a, b = -58.0, 58.0
    band(m, front, a, b, 0, -0.1, 0, 1.5, "Fascia_Dark", shade=0.9)
    band(m, front, a, b, 0, 1.5, SIDE_ROWS[0].d, 1.6, "Concrete_Light", shade=0.8)
    blocks, colours = side_blocks(first_section)
    middle = [abs(k.side("a", 1) + k.side("b", 1)) / 2 < 30 for k in blocks]

    def seat(j, i):
        # In the west the business seats behind the walkway are all black.
        return "Seats_Yellow" if colours[j] and not (far and middle[j] and i >= WALKWAY) else "Seats_Black"

    ways = [Way(0.0, 1.3, 2, 5), Way(0.0, 1.3, WALKWAY, WALKWAY + 3), Way(-11.6, 2.4, 26, 29), Way(11.6, 2.4, 26, 29)] if far else []
    ways += [Way(s, 1.3, *rows) for s in (-40, 40) for rows in ((16, 20), (27, 30))]
    ways += [] if far else [Way(s, 1.3, 7, 10) for s in (-22.0, 22.0)]
    tier(m, front, SIDE_ROWS, blocks, crowd, seat=seat, aisle="Aisle_Grey", ways=ways, ao=deep(1.0, 0.66), low=low, pitch=0.74)
    if low:
        underlay(m, front, a, b, SIDE_ROWS)
    for w in ways:
        way_in(m, front, SIDE_ROWS, w, frame="Paint_Yellow", shade=0.95)
    for s in (a, b):
        flank(m, front, SIDE_ROWS, s, "Concrete_Pale", every=6 if low else 3, shade=0.7, parapet=0.9)
    # The dark slot under the upper tier, with daylight or lit rooms behind it.
    d, y = back(SIDE_ROWS)
    band(m, front, a, b, d, y, d, y + 0.9, "Concrete_Light", shade=0.6)
    band(m, front, a, b, d, y + 0.9, d + 5.0, y + 0.9, "Concrete_Dark", shade=0.4)
    band(m, front, -52, 52, d + 3.0, y + 0.2, d + 3.0, 21.5, "Glass_Exec_Box", shade=0.9)
    for s0, s1 in ((-65.5, -52), (52, 65.5)):
        band(m, front, s0, s1, d + 3.0, 0, d + 3.0, 21.5, "Concrete_Pale", shade=0.45)
    if not low:
        # A yellow rail along the walkway halfway up.
        r = SIDE_ROWS[WALKWAY]
        for s0, s1 in ((-29, -3), (3, 29)):
            for h in (0.55, 1.05):
                p, q = front.at(s0, r.d), front.at(s1, r.d)
                m.beam("Paint_Yellow" if not far else "Rail_Grey", (p[0], r.y + h, p[1]), (q[0], r.y + h, q[1]), 0.045, 3)


def north(m: Mesh, crowd: Crowd, low: bool):
    """The lower tier behind the right goal. Its two ends have rails to stand behind in place of seats."""
    m.at("Bowl_Structure")
    a, b = -50.0, 50.0
    band(m, RIGHT, a, b, 0, -0.1, 0, 1.5, "Fascia_Dark", shade=0.9)
    band(m, RIGHT, a, b, 0, 1.5, END_ROWS[0].d, 1.6, "Concrete_Light", shade=0.8)
    edges = [a, -32, -16, 0, 16, 32, b]
    blocks = [Block(p + (0.6 if i else 0), q - (0.6 if i < 5 else 0), 14 + i, visitors((p + q) / 2)) for i, (p, q) in enumerate(zip(edges[:-1], edges[1:]))]
    ways = [Way(s, 1.4, 9, 13) for s in (-16, 16)]
    tier(m, RIGHT, END_ROWS, blocks, crowd, seat=lambda j, i: "Seats_Black" if j in (0, 5) else "Seats_Grey", aisle="Aisle_Grey", ways=ways, ao=deep(1.0, 0.6), low=low, pitch=0.74)
    if low:
        underlay(m, RIGHT, a, b, END_ROWS)
    for w in ways:
        way_in(m, RIGHT, END_ROWS, w, frame="Paint_Yellow", shade=0.95)
    for s in (a, b):
        flank(m, RIGHT, END_ROWS, s, "Concrete_Pale", every=6 if low else 3, shade=0.7)
    d, y = back(END_ROWS)
    band(m, RIGHT, a, b, d, y, d, y + 0.5, "Concrete_Light", shade=0.6)
    band(m, RIGHT, a, b, d, y + 0.5, d + 5, y + 0.5, "Concrete_Dark", shade=0.4)
    band(m, RIGHT, a, b, d + 3.4, y, d + 3.4, 14.0, "Paint_Yellow", shade=0.35)
    # A grey fence stands between this end and the pitch.
    if not low:
        fence(m, RIGHT, a, b, -0.5, 2.3)


def fence(m: Mesh, front, a, b, d, high):
    """Upright bars and two rails, bent in at the top."""
    p = lambda s, y, e=0.0: (float(front.at(s, d + e)[0]), y, float(front.at(s, d + e)[1]))
    for y in (0.15, high):
        m.beam("Rail_Grey", p(a, y), p(b, y), 0.05, 3)
    for s in np.linspace(a, b, int((b - a) / 2.6)):
        m.beam("Rail_Grey", p(s, 0), p(s, high), 0.05, 3)
        m.beam("Rail_Grey", p(s, high), p(s, high + 0.45, -0.5), 0.045, 3)


# --------------------------------------------------------------------------
def terrace(m: Mesh, crowd: Crowd, low: bool):
    """The south: 24,000 people stand on one slope, with a walkway across it two thirds of the way back."""
    m.at("Bowl_Structure")
    h = WALL_HALF
    band(m, LEFT, -h, h, 0, -0.1, 0, 1.75, "Concrete_Dark", shade=0.8)
    band(m, LEFT, -h, h, 0, 1.75, WALL_LOW[0].d, 1.8, "Paint_Yellow")
    ways = {0: [Way(s, 1.5, 7, 11) for s in (-10.0, 10.0)] + [Way(s, 1.5, 30, 35) for s in (-31.0, -10.5, 10.5, 31.0)], 1: [Way(s, 1.4, 9, 12) for s in (-20.0, 0.0, 20.0)]}
    for part, rows in enumerate((WALL_LOW, WALL_HIGH)):
        light = deep(1.0, 0.8) if part == 0 else deep(0.74, 0.55)
        for i in range(0, len(rows), 2 if low else 1):
            r = rows[i]
            last = rows[min(len(rows) - 1, i + (1 if low else 0))]
            gaps = sorted(w.sides(LEFT, r.d) for w in ways[part] if w.first <= i <= w.last)
            at = -h
            k = light(i / (len(rows) - 1))
            for s0, s1 in [*gaps, (h, h)]:
                if s0 - at > 0.3:
                    d1 = last.d + last.go
                    band(m, LEFT, at, s0, r.d, r.y, d1, r.y, "Terrace", shade=k)
                    band(m, LEFT, at, s0, d1, r.y, d1, last.y + last.rise, "Terrace", shade=k * 0.62)
                at = s1
        for i, r in enumerate(rows):
            count = int(2 * h / 0.66)
            for g in range(count):
                s = -h + (g + 0.5 + 0.22 * ((i * 7 + g * 3) % 5 - 2) / 2) * 2 * h / count
                if any(w.first <= i <= w.last and w.sides(LEFT, r.d)[0] - 0.3 < s < w.sides(LEFT, r.d)[1] + 0.3 for w in ways[part]):
                    continue
                x, z = LEFT.at(s, r.d + r.go * 0.55)
                crowd.seat(x, r.y, z, LEFT.yaw(s), 20 + int((s + h) / (2 * h) * 5.999) + 6 * part, i + part * len(WALL_LOW), part, light(i / (len(rows) - 1)))
        for w in ways[part]:
            way_in(m, LEFT, rows, w, frame="Paint_Yellow", parapet=1.1, shade=0.95 if part == 0 else 0.75)
    d, y = back(WALL_LOW)
    e = WALL_HIGH[0].d
    y += WALL_LOW[-1].rise
    band(m, LEFT, -h, h, d, y, e, y, "Paint_Yellow", shade=0.7)
    band(m, LEFT, -h, h, e, y, e, WALL_HIGH[0].y, "Concrete_Dark", shade=0.7)
    if not low:
        for q in (0.55, 1.1):
            a, b = LEFT.at(-h, d + 0.1), LEFT.at(h, d + 0.1)
            m.beam("Paint_Yellow", (a[0], y + q, a[1]), (b[0], y + q, b[1]), 0.05, 3)
        # Barriers to lean on, set like bricks in a wall.
        rng = np.random.default_rng(1974)
        for rows, first in ((WALL_LOW, 3), (WALL_HIGH, 3)):
            for i in range(first, len(rows) - 1, 5):
                r = rows[i]
                for s in np.arange(-h + 3 + (i // 5 % 2) * 4.2, h - 5, 8.4):
                    s += rng.uniform(-0.8, 0.8)
                    a, b = LEFT.at(s, r.d), LEFT.at(s + 4.4, r.d)
                    m.beam("Rail_Grey", (a[0], r.y + 1.1, a[1]), (b[0], r.y + 1.1, b[1]), 0.05, 3)
                    for c in (a, b):
                        m.beam("Rail_Grey", (c[0], r.y, c[1]), (c[0], r.y + 1.1, c[1]), 0.045, 3)
        fence(m, LEFT, -h, h, -2.6, 2.4)
    for s in (-h, h):
        flank(m, LEFT, WALL_LOW, s, "Concrete_Pale", every=6 if low else 3, shade=0.6, parapet=1.2)
        flank(m, LEFT, WALL_HIGH, s, "Concrete_Pale", every=5, shade=0.5, parapet=1.2)
    d, y = back(WALL_HIGH)
    band(m, LEFT, -57, 57, d, y, d + 0.3, y + 1.2, "Concrete_Dark", shade=0.5)
    band(m, LEFT, -57, 57, d + 0.3, y + 1.2, d + 2.0, y + 1.2, "Concrete_Dark", shade=0.45)
    band(m, LEFT, -57, 57, d + 2.0, y + 1.2, d + 2.0, 40.6, "Daylight")


# --------------------------------------------------------------------------
def upper(m: Mesh, crowd: Crowd, low: bool):
    """The upper tier on three sides and in all four corners."""
    m.at("Bowl_Structure")
    cut = lambda deg, name: MARK[name] + (MARK[name + "_end"] - MARK[name]) * deg / 90
    half = lambda s, d: 0.55 / UPPER.stretch(s, d)

    def block(a, b, section, away=0, limit=36.6, open_=(True, True)):
        ok = lambda d: d + 0.9 <= limit
        lo = lambda d: a + (half(a + 1e-3, d) if open_[0] else 0)
        hi = lambda d: b - (half(b - 1e-3, d) if open_[1] else 0)
        return Block(lambda d: lo(d) if ok(d) else (lo(d) + hi(d)) / 2, lambda d: hi(d) if ok(d) else (lo(d) + hi(d)) / 2, section, away)

    turn = ROUND
    # Corners and the end first: these have all the rows.
    pieces = {"near_left": [], "far_left": [], "right": []}
    s0, s1 = NEAR_S(-STEP_X), MARK["nl"]
    e = [s0, (s0 + s1) / 2, s1 - 0.4, cut(24, "nl"), cut(48, "nl"), cut(72, "nl"), MARK["nl_end"]]
    pieces["near_left"] = [block(p, q, 32 + i // 2, open_=(i > 0, i < 5)) for i, (p, q) in enumerate(zip(e[:-1], e[1:]))]
    s0, s1 = MARK["fl_end"], FAR_S(-STEP_X)
    e = [MARK["fl"], cut(18, "fl"), cut(42, "fl"), cut(66, "fl"), s0 + 0.4, (s0 + s1) / 2, s1]
    pieces["far_left"] = [block(p, q, 35 + i // 2, open_=(i > 0, i < 5)) for i, (p, q) in enumerate(zip(e[:-1], e[1:]))]
    s0, s1 = FAR_S(STEP_X), MARK["fr"]
    e = [s0, (s0 + s1) / 2, s1 - 0.4, cut(24, "fr"), cut(48, "fr"), cut(72, "fr")]
    e += [END_S(z) for z in (-53, -36, -18, 0, 18, 36, 53)]
    s0, s1 = MARK["nr_end"], NEAR_S(STEP_X)
    e += [cut(18, "nr"), cut(42, "nr"), cut(66, "nr"), s0 + 0.4, (s0 + s1) / 2, s1]
    right = []
    for i, (p, q) in enumerate(zip(e[:-1], e[1:])):
        end = 5 <= i <= 12
        away = 0x20 if i >= 9 else 0
        right.append(block(p, q, 38 + i // 2, away, 33.4 if end else 36.6, (i > 0, i < len(e) - 2)))
    pieces["right"] = right
    colour = lambda name: (lambda j, i: "Seats_Pale" if name == "right" and 5 <= j <= 12 and i < 16 else "Seats_Grey")
    spots = {
        "near_left": [cut(36, "nl"), cut(84, "nl")],
        "far_left": [cut(6, "fl"), cut(54, "fl")],
        "right": [cut(36, "fr"), cut(54, "nr")],
    }
    boxes = [END_S(z) for z in (-27, -9, 9, 27)]
    for name, blocks in pieces.items():
        ways = [Way(s, 1.3, 4, 7) for s in spots[name]] + [Way(s, 1.3, 19, 22) for s in spots[name]]
        if name == "right":
            ways += [Way(s, 2.3, 3, 7) for s in boxes] + [Way(END_S(z), 1.3, 19, 22) for z in (-36, 0, 36)]
        tier(m, UPPER, RING_ROWS, blocks, crowd, seat=colour(name), aisle="Aisle_Grey", ways=ways, index=1, ao=deep(0.95, 0.58), low=low, pitch=0.9)
        for w in ways:
            way_in(m, UPPER, RING_ROWS, w, frame="Paint_Yellow" if w.s in boxes else "Concrete_Light", shade=0.85)
        a, b = blocks[0].a(0), blocks[-1].b(0)
        front(m, a, b, 0.0, RING_ROWS[0].y)
        if low:
            underlay(m, UPPER, a, b, RING_ROWS)
        lining(m, a, b)

    # The two long sides, thirteen rows further back.
    rows = RING_ROWS[STEP:]
    for name, place, section in (("far", FAR_S, 46), ("near", lambda x: -x, 50)):
        xs = [-STEP_X, -56, -40, -24, -8, 8, 24, 40, 56, STEP_X]
        e = sorted(place(x) for x in xs)
        blocks = [block(p, q, section + i // 3, 0, 36.6, (i > 0, i < len(e) - 2)) for i, (p, q) in enumerate(zip(e[:-1], e[1:]))]
        ways = [Way(place(x), 1.3, 5, 8) for x in (-56, -24, 0, 24, 56)]
        tier(m, UPPER, rows, blocks, crowd, seat="Seats_Grey", aisle="Aisle_Grey", ways=ways, index=1, ao=deep(0.9, 0.58), low=low, pitch=0.9, row0=STEP)
        for w in ways:
            way_in(m, UPPER, rows, w, frame="Concrete_Light", shade=0.85)
        front(m, e[0], e[-1], rows[0].d - 0.4, rows[0].y)
        if low:
            underlay(m, UPPER, e[0], e[-1], rows)
        lining(m, e[0], e[-1])

    # Where the two levels meet, a slanting front joins them.
    for sx in (-1, 1):
        for sz in (-1, 1):
            x = sx * STEP_X
            r = RING_ROWS[STEP]
            p = lambda d, y: (x, y, sz * (57.0 + d))
            m.polygon("Fascia_Dark", [p(0, 10.9), p(r.d, r.y - 1.6), p(r.d, r.y + 0.9), p(0, 13.4)])
            m.polygon("Concrete_Pale", [p(0, 0), p(r.d, 0), p(r.d, r.y - 1.6), p(0, 10.9)], shade=0.5)


def front(m: Mesh, a, b, d, y):
    """The front of the upper tier: a dark parapet with a strip of screens on it."""
    band(m, UPPER, a, b, d, y - 1.7, d, y + 0.85, "Fascia_Dark")
    band(m, UPPER, a, b, d, y + 0.85, d + 0.3, y + 0.85, "Steel_Grey")
    band(m, UPPER, a, b, d, y - 1.7, d + 9.0, y - 0.6, "Concrete_Dark", shade=0.4)
    keep = m.node
    m.at("Hook_LED_Ribbon")
    band(m, UPPER, a, b, d - 0.05, y - 1.45, d - 0.05, y - 0.15, "LED_Perimeter", uv=max(1, round((b - a) / 44)))
    m.at(keep)


def lining(m: Mesh, a, b):
    """Behind the last row: a plain wall, and the strip of windows under the eaves."""
    lift = lambda s: 0.0
    s = UPPER.cuts(a, b)
    deep_ = [min(36.9, room(v)) for v in s]
    p = np.array([UPPER.at(v, d) for v, d in zip(s, deep_)])
    high = np.array([[r.y + r.rise for r in RING_ROWS if r.d + r.go <= d + 0.1][-1] for d in deep_])
    del lift
    sheet = lambda y: np.stack([p[:, 0], np.broadcast_to(y, len(p)), p[:, 1]], 1)
    m.grid("Concrete_Pale", [sheet(high - 1.0), sheet(38.2)], shade=0.5)
    m.grid("Daylight", [sheet(38.2), sheet(41.0)])


# --------------------------------------------------------------------------
# The outer walls and the roof follow one line, each place of which belongs to a place on the opening.
OPEN = (60.5, 37.2, 31.0)  # half the opening, and its height
EAVE = 42.0
WALLS = {"left": -122.3, "right": 116.2, "z": 95.8}
CORNERS = {"nl": (-84.3, 58.0), "fl": (-84.3, -58.0), "fr": (78.2, -58.0), "nr": (78.2, 58.0)}
R = 38.0
BENDS = 8


def outline():
    """Places on the outer walls from the middle of the near side leftwards: the wall, the opening, and which corner."""
    ox, oz, _ = OPEN
    out = []
    add = lambda x, z, u, v, corner="": out.append(((x, z), (u, v), corner))
    z = WALLS["z"]
    for x in (0.0, -30.0, -ox):
        add(x, z, x, oz)
    steps = [("nl", 0, (-ox, oz)), ("fl", 1, (-ox, -oz)), ("fr", 2, (ox, -oz)), ("nr", 3, (ox, oz))]
    for name, q, at in steps:
        cx, cz = CORNERS[name]
        for k in range(BENDS + 1):
            a = q * math.pi / 2 + k * math.pi / 2 / BENDS
            add(cx - math.sin(a) * R, cz + math.cos(a) * R, *at, name)
        if name == "nl":
            for v in (oz, 0.0, -oz):
                add(WALLS["left"], v, -ox, v)
        elif name == "fl":
            for x in (-ox, 0.0, ox):
                add(x, -z, x, -oz)
        elif name == "fr":
            for v in (-oz, 0.0, oz):
                add(WALLS["right"], v, ox, v)
    for x in (ox, 30.0, 0.0):
        add(x, z, x, oz)
    return out


LINE = outline()
OUT = np.array([v[0] for v in LINE])
IN = np.array([v[1] for v in LINE])
CORNER = [v[2] for v in LINE]
RUN = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(OUT, axis=0), axis=1))])


def room(s):
    """How far behind the upper tier's front the outer wall stands."""
    p, q = UPPER.at(s, 0), UPPER.at(s, 1)
    n = q - p
    side_ = lambda v: v[:, 0] * n[1] - v[:, 1] * n[0]
    a, b = OUT[:-1] - p, OUT[1:] - p
    sa, sb = side_(a), side_(b)
    hit = np.nonzero((sa * sb <= 0) & (a @ n > 0) & (abs(sa - sb) > 1e-9))[0]
    if not len(hit):
        return 36.9
    i = hit[0]
    f = sa[i] / (sa[i] - sb[i])
    return float((a[i] + (b[i] - a[i]) * f) @ n) - 1.6


def middle_of(name):
    """The place in the line halfway round a corner."""
    k = [i for i, c in enumerate(CORNER) if c == name]
    return k[len(k) // 2]


SPANS = {
    "Near": (middle_of("nr") - (len(LINE) - 1), middle_of("nl")),
    "Left": (middle_of("nl"), middle_of("fl")),
    "Far": (middle_of("fl"), middle_of("fr")),
    "Right": (middle_of("fr"), middle_of("nr")),
}


def on_roof(x, z, drop=0.0):
    """The height of the roof over a place, on the slope of the side it belongs to."""
    ox, oz, y = OPEN
    fz = (abs(z) - oz) / (WALLS["z"] - oz)
    fx = (abs(x) - ox) / ((abs(WALLS["left"]) if x < 0 else WALLS["right"]) - ox)
    return y + (EAVE - y) * max(0.0, fx, fz) - drop


def roof(m: Mesh, low: bool):
    """White ribbed sheets that fall towards the pitch, a yellow edge, and lattice beams under them."""
    ox, oz, y0 = OPEN
    n = len(LINE) - 1
    for name, (i0, i1) in SPANS.items():
        m.at(f"Cutaway_{name}_Roof")
        i = np.arange(i0, i1 + 1)
        a, b = IN[i % n], OUT[i % n]
        run = np.array([RUN[k % n] + (k // n) * RUN[-1] for k in i])
        at = lambda f, drop=0.0: np.stack([*(a + (b - a) * f).T, np.full(len(i), y0 + (EAVE - y0) * f - drop)], 1)[:, [0, 2, 1]]
        tu, tv = m.tile("Roof_White")
        uv = lambda fs, u, v: np.stack(np.meshgrid(run / u, [-f * 60 / v for f in fs]), -1)
        m.grid("Roof_White", [at(0), at(0.5), at(1.0)], uv=uv((0, 0.5, 1), tu, tv))
        m.grid("Roof_Under", [at(0.01, 0.9), at(0.99, 0.9)], uv=uv((0, 1), 5, 5), shade=0.75)
        m.grid("Roof_Edge", [at(1.0), at(1.0) - [0, 0.9, 0]], shade=0.95)
        # Two dark gutters bend round every corner.
        for f in (0.5, 0.74):
            pts = at(f, -0.12)
            for k in range(len(i) - 1):
                if CORNER[i[k] % n] and CORNER[i[k + 1] % n] and CORNER[i[k] % n] == CORNER[i[k + 1] % n]:
                    m.beam("Steel_Dark", pts[k], pts[k + 1], 0.22, 3)
        long_ = name in ("Near", "Far")
        sign = 1 if name in ("Near", "Right") else -1
        half = ox if long_ else oz
        inner, wall = (oz, WALLS["z"]) if long_ else (ox, abs(WALLS["left"]) if name == "Left" else WALLS["right"])
        put = lambda s, d, y, long_=long_, sign=sign: np.array([s, y, sign * d] if long_ else [sign * d, y, s])
        slope = lambda d, inner=inner, wall=wall: y0 + (EAVE - y0) * (d - inner) / (wall - inner)
        # The yellow beam round the opening.
        for h0, h1, name_ in ((0.25, -0.75, "Steel_Yellow"),):
            m.quad(name_, put(-half, inner, y0 + h1), put(half, inner, y0 + h1), put(half, inner, y0 + h0), put(-half, inner, y0 + h0))
            m.quad(name_, put(-half, inner, y0 + h1), put(half, inner, y0 + h1), put(half, inner + 0.7, y0 + h1), put(-half, inner + 0.7, y0 + h1), shade=0.8)
        solar(m, name, put, slope, inner, wall, low)
        truss(m, name, put, slope, low)
        bays = (9 if long_ else 6) if not low else 4
        for k in range(bays + 1):
            s = -half + 2 * half * k / bays
            if not low:
                lattice(m, "Steel_Dark", put(s, inner + 1.0, slope(inner + 1) - 3.2), put(s, wall - 6, slope(wall - 6) - 3.2), 2.3, bays=8, r=0.14, web=0.08, sides=3, ends=False)
            # Yellow struts under the edge.
            m.beam("Steel_Yellow", put(s, inner + 0.3, y0 - 0.7), put(s, inner + 3.6, y0 - 3.0), 0.16, 3)
            m.beam("Steel_Yellow", put(s, inner + 3.6, y0 - 3.0), put(s, inner + 8.0, slope(inner + 8) - 1.2), 0.16, 3)
        # Floodlights in groups just behind the edge, below the sheets.
        groups = (-50, -30, -10, 10, 30, 50) if long_ else (-28, -10, 10, 28)
        for g in groups:
            for k in range(2 if low else 6):
                s, w = g + (k - (0.5 if low else 2.5)) * (3.4 if low else 1.15), 1.5 if low else 0.45
                m.quad("Floodlight_Emissive", put(s - w, inner + 3.2, y0 - 2.75), put(s + w, inner + 3.2, y0 - 2.75), put(s + w, inner + 3.6, y0 - 2.0), put(s - w, inner + 3.6, y0 - 2.0))
        # Plain yellow strips hang between the struts, where the real ones carry names.
        if not low:
            for k in range(bays):
                p, q = -half + 2 * half * (k + 0.1) / bays, -half + 2 * half * (k + 0.9) / bays
                m.quad("Paint_Yellow", put(p, inner + 1.5, y0 - 1.75), put(q, inner + 1.5, y0 - 1.75), put(q, inner + 1.4, y0 - 0.85), put(p, inner + 1.4, y0 - 0.85), shade=0.85)


def solar(m: Mesh, name, put, slope, inner, wall, low):
    """Solar panels lie on three of the four roofs, never on the one over the terrace."""
    fields = {"Near": ((-50, 48, 63.0, 88.0), (-46, 46, 39.5, 53.0)), "Far": ((-50, 48, 63.0, 88.0), (-46, 46, 39.5, 53.0)), "Right": ((-50, 50, 84.5, 113.0), (-40, 40, 62.5, 75.0)), "Left": ()}
    for s0, s1, d0, d1 in fields[name]:
        cols, rows = (1, 1) if low else (4, 2)
        for c in range(cols):
            for r in range(rows):
                a, b = s0 + (s1 - s0) * c / cols + 0.5, s0 + (s1 - s0) * (c + 1) / cols - 0.5
                p, q = d0 + (d1 - d0) * r / rows + 0.4, d0 + (d1 - d0) * (r + 1) / rows - 0.4
                m.quad("Solar_Panel", put(a, p, slope(p) + 0.22), put(b, p, slope(p) + 0.22), put(b, q, slope(q) + 0.22), put(a, q, slope(q) + 0.22))


TRUSS = {"Near": (58.6, -67.5, 69.0), "Far": (58.6, -67.5, 69.0), "Left": (81.2, -58.5, 58.5), "Right": (79.7, -57.0, 57.0)}
TRUSS_TOP = 45.5


def truss(m: Mesh, name, put, slope, low):
    """The long truss on each roof: one bar on top, and legs that stand on the sheets in fours."""
    d, a, b = TRUSS[name]
    bays = 10 if name in ("Near", "Far") else 9
    m.beam("Truss_Grey", put(a, d, TRUSS_TOP), put(b, d, TRUSS_TOP), 0.55, 4, round_=False)
    foot = lambda s, e: put(s, d + e * 2.9, slope(d + e * 2.9) + 0.15)
    for e in (-1, 1):
        m.beam("Truss_Grey", foot(a, e), foot(b, e), 0.24, 3)
    size = (b - a) / bays
    for k in range(bays + 1):
        s = a + size * k
        for e in (-1, 1):
            for t in (-1, 1):
                q = s + t * size * 0.36
                if a - 0.1 <= q <= b + 0.1:
                    m.beam("Truss_Grey", put(s, d, TRUSS_TOP - 0.3), foot(q, e), 0.24, 3 if low else 4)
        if k in (0, bays):
            for e in (-1, 1):
                m.beam("Truss_Grey", put(s, d, TRUSS_TOP - 0.3), foot(s, e), 0.3, 4)


# --------------------------------------------------------------------------
PYLONS = [
    # The foot of each pylon on the wall, the way out from it, and the end of the truss it holds.
    ((-123.0, 57.0), (-1, 0), (-81.2, 58.5)),
    ((-123.0, -57.0), (-1, 0), (-81.2, -58.5)),
    ((116.9, 57.0), (1, 0), (79.7, 57.0)),
    ((116.9, -57.0), (1, 0), (79.7, -57.0)),
    ((-67.6, 96.5), (0, 1), (-67.5, 58.6)),
    ((68.8, 96.5), (0, 1), (69.0, 58.6)),
    ((-67.6, -96.5), (0, -1), (-67.5, -58.6)),
    ((68.8, -96.5), (0, -1), (69.0, -58.6)),
]
PYLON_TOP = 66.5


def pylons(m: Mesh, low: bool):
    """Eight yellow pylons. Arms inwards hold a truss and go with its roof, and arms outwards run to the ground."""
    name = "Steel_Yellow"
    for (x, z), (nx, nz), (tx, tz) in PYLONS:
        m.at(bundle.OUTWORKS)
        n = np.array([nx, 0.0, nz], float)
        t = np.array([abs(nz), 0.0, abs(nx)], float)
        base = np.array([x, 0.0, z]) + n * 0.6
        up = lambda y, o=0.0, base=base, n=n: base + n * o + [0, y, 0]
        # The upright is a flat box, a little wider at the bottom.
        for w0, w1, y0, y1 in ((1.45, 1.15, 33.0, PYLON_TOP),):
            corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
            ring = lambda w, y: [up(y) + n * w * 0.8 * a + t * w * b for a, b in corners]
            lo, hi = ring(w0, y0), ring(w1, y1)
            for k in range(4):
                m.quad(name, lo[k], lo[(k + 1) % 4], hi[(k + 1) % 4], hi[k], shade=1.0 if k % 2 else 0.92)
            m.quad(name, *hi, shade=1.0)
        end = np.array([tx, TRUSS_TOP + 0.4, tz])
        rest = up(0) + (np.array([tx, 0, tz]) - up(0)) * 0.36
        rest[1] = on_roof(rest[0], rest[2]) + 0.2
        sides = 5 if low else 7
        m.at("Cutaway_" + ("Left" if nx < 0 else "Right" if nx > 0 else "Near" if nz > 0 else "Far") + "_Roof")
        m.beam(name, up(PYLON_TOP - 1.0), end, 0.52, sides)
        m.beam(name, end, rest, 0.72, sides)
        m.beam(name, up(PYLON_TOP - 1.8), rest + (end - rest) * 0.42, 0.2, 4)
        m.at(bundle.OUTWORKS)
        # Outside: a strut that sticks out, a tie from the top to its end, and a leg down to the foot of the wall.
        out = up(37.5, 18.6)
        m.beam(name, up(34.0), out, 0.62, sides)
        m.tube(name, [up(PYLON_TOP - 1.0) + (out - up(PYLON_TOP - 1.0)) * v for v in (0, 0.3, 0.75, 1)], 0.6, sides, radii=[0.45, 0.62, 0.68, 0.6])
        m.beam(name, up(47.0), up(PYLON_TOP) + (out - up(PYLON_TOP)) * 0.62, 0.18, 4)
        m.beam(name, out, up(0.4, 1.2), 0.66, sides)
        g = up(0, 1.2)
        m.box("Concrete_Light", (g[0] - 1.6, -0.1, g[2] - 1.6), (g[0] + 1.6, 1.3, g[2] + 1.6), skip="y")


# --------------------------------------------------------------------------
def walls(m: Mesh, low: bool):
    """Outside: windows under the eaves, a white band below them, and concrete, glass or open decks under that."""
    m.at("Bowl_Structure")
    n = len(LINE) - 1
    path = lambda i0, i1: [OUT[k % n] for k in range(i0, i1 + 1)]
    corner = {c: ([i for i, v in enumerate(CORNER) if v == c][0], [i for i, v in enumerate(CORNER) if v == c][-1]) for c in CORNERS}
    whole = path(0, n)
    del whole
    # All round but for the middle of the south.
    south = (corner["nl"][1], corner["fl"][0])
    rest = path(south[1], n + south[0])
    m.wall("Window_Strip", rest, 38.2, EAVE - 0.3)
    m.wall("Band_White", rest, 33.0, 38.2)
    back_ = path(*south)
    m.wall("Window_Strip", back_, 30.0, EAVE - 0.3)
    m.wall("Band_White", back_, 25.6, 30.0)
    # South: pale concrete with tall windows between broad piers.
    x = WALLS["left"]
    m.wall("Concrete_Pale", [(x + 0.4, 58.0), (x + 0.4, -58.0)], 0, 25.6)
    for k in range(7):
        z = -48 + k * 16
        m.quad("Window_Tall", (x + 0.3, 1.0 if k % 2 else 8.0, z + 2.4), (x + 0.3, 1.0 if k % 2 else 8.0, z - 2.4), (x + 0.3, 25.0, z - 2.4), (x + 0.3, 25.0, z + 2.4))
        if k < 6:
            for y in (11.0, 16.5, 22.0):
                m.quad("Window_Tall", (x + 0.3, y, z + 11.5), (x + 0.3, y, z + 4.5), (x + 0.3, y + 1.8, z + 4.5), (x + 0.3, y + 1.8, z + 11.5))
            m.quad("Paint_Yellow", (x + 0.25, 0.0, z + 10.4), (x + 0.25, 0.0, z + 5.6), (x + 0.25, 4.2, z + 5.6), (x + 0.25, 4.2, z + 10.4), shade=0.6)
    # North: glass from top to bottom.
    x = WALLS["right"]
    m.wall("Glass_Street", [(x - 0.4, -58.0), (x - 0.4, 58.0)], 4.6, 33.0)
    m.wall("Concrete_Pale", [(x - 0.2, -58.0), (x - 0.2, 58.0)], 0, 4.6, shade=0.8)
    # The long sides: the upper tier leans out over glass and white piers, on dark raking beams.
    for sz in (-1, 1):
        z0, z1 = sz * WALLS["z"], sz * 85.0
        a, b = -82.4, 76.3
        m.quad("Concrete_Dark", (a, 20.5, z1), (b, 20.5, z1), (b, 33.0, z0), (a, 33.0, z0), shade=0.8)
        m.wall("Glass_Street", [(a, z1), (b, z1)], 5.0, 20.5)
        m.wall("Concrete_Pale", [(a, z1), (b, z1)], 0, 5.0, shade=0.75)
        for x in np.linspace(a, b, 9 if low else 18):
            m.beam("Concrete_Dark", (x, 19.0, z1), (x, 32.6, z0 - sz * 0.6), 0.8, 4, shade=0.7, round_=False)
            m.box("Concrete_Pale", (x - 1.3, 0, min(z1, z1 + sz * 1.8)), (x + 1.3, 19.6, max(z1, z1 + sz * 1.8)), skip="y")
        if sz < 0:
            # Low blocks with the ways in stand in front of the west side.
            for x0, x1 in ((-60, -20), (-10, 22)):
                m.block("Concrete_Pale", [(x0, -84.9), (x1, -84.9), (x1, -105.0), (x0, -105.0)], 0, 9.5, drop="y", top="Asphalt")
                m.wall("Glass_Street", [(x0 + 1.5, -105.1), (x1 - 1.5, -105.1)], 0.4, 8.4)
    for c, (cx, cz) in CORNERS.items():
        decks(m, c, cx, cz, low)


def decks(m: Mesh, name, cx, cz, low):
    """A corner: rings of open concrete decks on columns, between two tall stair towers."""
    i = [k for k, c in enumerate(CORNER) if c == name]
    p = OUT[i]
    centre = np.array([cx, cz])
    at = lambda r: centre + (p - centre) * r / R
    for y in (6.6, 12.4, 18.2, 24.0) if not low else (6.6, 18.2):
        rim, inner = at(35.6), at(26.0)
        m.wall("Concrete_Pale", rim, y, y + 1.5)
        ring = lambda q, h: np.stack([q[:, 0], np.full(len(q), h), q[:, 1]], 1)
        m.grid("Concrete_Light", [ring(rim, y + 0.25), ring(inner, y + 0.25)], shade=0.7)
        if not low:
            m.grid("Concrete_Dark", [ring(rim, y), ring(inner, y)], shade=0.5)
    m.wall("Glass_Street", at(34.8), 13.9, 18.2, shade=0.9)
    m.wall("Concrete_Dark", at(26.0), 0, 33.0, shade=0.45)
    ring = lambda q, h: np.stack([q[:, 0], np.full(len(q), h), q[:, 1]], 1)
    m.grid("Concrete_Dark", [ring(at(R), 33.0), ring(at(26.0), 33.0)], shade=0.5)
    for q in at(34.6)[1:-1]:
        m.beam("Concrete_Pale", (q[0], 0, q[1]), (q[0], 33.0, q[1]), 0.6, 4, round_=False)
        m.beam("Paint_Yellow", (q[0], 0, q[1]), (q[0], 1.6, q[1]), 0.66, 4, round_=False)
        m.beam("Fascia_Dark", (q[0], 1.6, q[1]), (q[0], 2.4, q[1]), 0.66, 4, round_=False)
    # The towers, with a dark strip of windows up the front of each.
    sx, sz = np.sign(cx), np.sign(cz)
    x1 = WALLS["left"] if sx < 0 else WALLS["right"]
    box = lambda a, b: [(min(a[0], b[0]), min(a[1], b[1])), (max(a[0], b[0]), min(a[1], b[1])), (max(a[0], b[0]), max(a[1], b[1])), (min(a[0], b[0]), max(a[1], b[1]))]
    # One on the end wall, one on the long side.
    m.block("Concrete_Pale", box((x1 + sx * 0.6, sz * 59.0), (x1 - sx * 12, sz * 71.0)), 0, 32.4, drop="y")
    m.quad("Window_Tall", (x1 + sx * 0.7, 3, sz * 62.6), (x1 + sx * 0.7, 3, sz * 67.4), (x1 + sx * 0.7, 30, sz * 67.4), (x1 + sx * 0.7, 30, sz * 62.6))
    z1 = sz * (WALLS["z"] + 0.6)
    a, b = (cx + sx * -2.0 - sx * 0.0, z1), (cx + sx * 11.0, z1 - sz * 12)
    m.block("Concrete_Pale", box(a, b), 0, 32.4, drop="y")
    mid = cx + sx * 4.5
    m.quad("Window_Tall", (mid - 2.4, 3, z1 + sz * 0.1), (mid + 2.4, 3, z1 + sz * 0.1), (mid + 2.4, 30, z1 + sz * 0.1), (mid - 2.4, 30, z1 + sz * 0.1))


def corners_inside(m: Mesh, low: bool):
    """What shows between the stands from the pitch: white columns and lit rooms under the corners, and the big screens."""
    m.at("Bowl_Structure")
    for sx in (-1, 1):
        for sz in (-1, 1):
            far_x = 84.0 if sx < 0 else 80.0
            end = 51.0 if sx < 0 else 50.0
            floor = [(sx * 58, sz * end), (sx * far_x, sz * end), (sx * far_x, sz * 64), (sx * 58, sz * 64)]
            m.slab("Concrete_Light", floor, 1.4, shade=0.6)
            m.slab("Concrete_Light", [(sx * 58, sz * 40), (sx * 61.4, sz * 40), (sx * 61.4, sz * end), (sx * 58, sz * end)], 1.4, shade=0.75)
            m.wall("Fascia_Dark", [(sx * 58, sz * 40), (sx * 59.6, sz * 41.0), (sx * 59.6, sz * end)], 0, 1.5)
            m.wall("Concrete_Pale", [(sx * 58, sz * 63), (sx * far_x, sz * 63)], 1.4, 12.0, shade=0.42)
            m.wall("Concrete_Pale", [(sx * (far_x - 1), sz * end), (sx * (far_x - 1), sz * 63)], 1.4, 12.0, shade=0.42)
            m.wall("Glass_Exec_Box", [(sx * 75.5, sz * 58.6), (sx * (far_x - 1.5), sz * 58.6)], 7.2, 10.6)
            for x in (62.0, 75.0):
                m.beam("Concrete_Light", (sx * x, 1.4, sz * 58.4), (sx * x, 11.0, sz * 58.4), 0.5, 4, round_=False, shade=0.85)
            # The screen hangs from the corner's front, square to the pitch.
            x0, x1, y0, y1, z = 65.8, 74.4, 6.3, 11.1, 57.3
            m.box("Fascia_Dark", (min(sx * x0, sx * x1) - 0.2, y0 - 0.2, min(sz * z, sz * (z + 0.7)) + (0.05 if sz > 0 else 0)), (max(sx * x0, sx * x1) + 0.2, y1 + 0.2, max(sz * z, sz * (z + 0.7)) - (0.05 if sz < 0 else 0)))
            left_, right_ = (sx * x0, sx * x1) if sx * sz < 0 else (sx * x1, sx * x0)
            screen(m, "NW" if sx < 0 else "SE", (left_, y0, sz * z), (right_, y0, sz * z), (right_, y1, sz * z), (left_, y1, sz * z))


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    """Paving, the old athletics ground on the camera side, car parks, exhibition halls and trees."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1909)
    n = len(LINE) - 1
    span = lambda x0, x1, z0, z1, y, name, shade=1.0: m.quad(name, (x0, y, z1), (x1, y, z1), (x1, y, z0), (x0, y, z0), uv=(x0 / m.tile(name)[0], z0 / m.tile(name)[1], x1 / m.tile(name)[0], z1 / m.tile(name)[1]), shade=shade)
    ring = lambda q, y: np.stack([q[:, 0], np.full(len(q), y), q[:, 1]], 1)
    inner = OUT * 0.86
    m.grid("Paving", [ring(inner, -0.12), ring(OUT * 1.0, -0.12), ring(OUT * [1.13, 1.12], -0.12)], uv=np.stack([inner, OUT, OUT * [1.13, 1.12]]) / 9.0)
    edge = OUT * [1.13, 1.12]
    far_ = edge / np.linalg.norm(edge / [420, 400], axis=1)[:, None]
    rim = edge * 1.22
    m.grid("Asphalt", [ring(edge, -0.14), ring(rim, -0.14)], uv=np.stack([edge, rim]) / 14.0)
    m.grid("Grass_Park", [ring(rim, -0.18), ring((rim + far_) / 2, -0.18), ring(far_, -0.18)], uv=np.stack([rim, (rim + far_) / 2, far_]) / 22.0, shade=0.9)
    del n
    # The athletics ground: red track, an old main stand with a dark canopy that backs onto the stadium, and low terraces.
    cz = 168.0
    t = np.linspace(0, 2 * math.pi, 41 if not low else 25)
    oval = lambda a, b, r: np.stack([np.where(np.cos(t) >= 0, a, -a) + np.cos(t) * r, cz + np.sin(t) * (r + b)], 1)
    span(-92, 92, cz - 60, cz + 62, -0.1, "Grass_Park", 0.8)
    m.grid("Track_Red", [ring(oval(42, 0, 46), 0.02), ring(oval(42, 0, 36.4), 0.02)], shade=0.95)
    inner_ = oval(42, 0, 36.4)
    m.slab("Verge", inner_[:-1], 0.0)
    for r in range(3 if low else 6):
        a, b = 48.0 + r * 1.6, 0.35 + r * 0.42
        half_ = np.nonzero(np.sin(t[:-1]) > -0.35)[0]
        half_ = np.roll(half_, -int(np.argmax(np.diff(half_) > 1)) - 1)
        q0, q1 = oval(42, 0, a)[half_], oval(42, 0, a + 1.6)[half_]
        m.grid("Terrace_Old", [ring(q0, b - 0.42), ring(q0, b), ring(q1, b)], shade=0.95)
    m.quad("Terrace_Old", (-50, 0.5, 120.5), (50, 0.5, 120.5), (50, 5.6, 109.5), (-50, 5.6, 109.5))
    m.quad("Canopy_Dark", (-51, 8.6, 119.0), (51, 8.6, 119.0), (51, 10.2, 104.0), (-51, 10.2, 104.0))
    m.wall("Concrete_Pale", [(-51, 104.0), (51, 104.0)], 0, 10.1, shade=0.8)
    for x in np.linspace(-48, 48, 5 if low else 11):
        m.beam("Steel_Grey", (x, 4.0, 113), (x, 9.0, 113), 0.16, 4)
    # Car parks west and north, a training pitch south, and the halls beyond.
    span(-110, 60, -205, -142, -0.09, "Car_Park")
    span(160, 250, -70, 60, -0.09, "Car_Park")
    span(-265, -175, -40, 60, -0.09, "Verge", 1.05)
    for x0, x1, z0, z1, h in ((175, 300, 95, 165, 13), (190, 320, 178, 250, 16), (70, 150, 232, 290, 12)):
        m.block("Hall_Wall", [(x0, z1), (x1, z1), (x1, z0), (x0, z0)], -0.1, h, drop="yY")
        m.slab("Solar_Panel", [(x0, z1), (x1, z1), (x1, z0), (x0, z0)], h, shade=0.95)
    for k in range(60 if low else 190):
        a, r = rng.uniform(0, 2 * math.pi), rng.uniform(1.0, 2.0)
        x, z = math.cos(a) * 178 * r, math.sin(a) * 150 * r
        if (abs(x) < 100 and 98 < z < 226) or (-114 < x < 66 and -210 < z < -138) or (156 < x < 325 and -75 < z < 255) or (-270 < x < -170 and -46 < z < 66) or (60 < x < 160 and 225 < z < 295) or abs(x) > 395:
            continue
        if ((x / 150) ** 2 + (z / 122) ** 2) < 1.12:
            continue
        m.tree(x, z, -0.1, rng.uniform(8, 15), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-53.0, -38.7), (53.0, -38.7)])
    pitch_boards(m, "Right", [(57.4, -34.5), (57.4, 34.5)])
    pitch_boards(m, "Left", [(-57.4, 34.5), (-57.4, -34.5)])
    pitch_boards(m, "Near", [(49.0, 39.4), (17.5, 39.4)])
    pitch_boards(m, "Near_Left", [(-17.5, 39.4), (-49.0, 39.4)])


def verge(m: Mesh):
    """Green carpet from the game's own turf to the walls."""
    m.at("Bowl_Structure")
    x0, x1, z0 = 56.0, 61.8, 41.0
    q = lambda a, b, c, d: m.quad("Verge", (a, -0.06, d), (b, -0.06, d), (b, -0.06, c), (a, -0.06, c), uv=(a / 9, c / 9, b / 9, d / 9))
    q(-x1, -x0, -52, 52)
    q(x0, x1, -52, 52)
    q(-x0, x0, 37.0, z0)
    q(-x0, x0, -z0, -37.0)


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    verge(m)
    side(m, crowd, low, FAR, 0)
    side(m, crowd, low, NEAR, 7)
    north(m, crowd, low)
    terrace(m, crowd, low)
    upper(m, crowd, low)
    corners_inside(m, low)
    walls(m, low)
    roof(m, low)
    pylons(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "Signal Iduna Park",
    "aliases": ["Westfalenstadion", "Westfalenstadion Dortmund"],
    "clearance": {"clearance_x": 4.9, "clearance_z": 4.7},
    "capacity": 81365,
    "nameless": True,
    "cameras": {
        "stadium_pan": {"orbit_radius": 46.0, "height_y": 22.0, "target_y": 16.0, "start_angle_deg": 118.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [-44.0, 3.0, -2.0], "aim": [-78.0, 10.0, -4.0]},
        "crowd_away": {"pos": [40.0, 3.2, 10.0], "aim": [70.0, 5.6, 24.0]},
    },
    "led_boards": [
        {"node": "Hook_LED_Far", "repeat_x": 3.0},
        {"node": "Hook_LED_Right", "repeat_x": 2.0},
        {"node": "Hook_LED_Left", "repeat_x": 2.0},
        {"node": "Hook_LED_Near", "repeat_x": 1.0},
        {"node": "Hook_LED_Near_Left", "repeat_x": 1.0},
        {"node": "Hook_LED_Ribbon", "repeat_x": 1.0},
    ],
    "emissive_night": [
        {"material": "LED_Perimeter", "day": 0.75, "night": 1.0},
        {"material": "Scoreboard_Screen", "day": 0.85, "night": 1.0},
        {"material": "Floodlight_Emissive", "day": 0.12, "night": 1.35},
        {"material": "Glass_Exec_Box", "day": 0.05, "night": 0.45},
        {"material": "Glass_Street", "day": 0.0, "night": 0.75},
        {"material": "Window_Strip", "day": 0.0, "night": 0.25},
        # Daylight comes in through the windows behind the last rows.
        {"material": "Daylight", "day": 0.75, "night": 0.0},
        {"material": "Roof_Under", "day": 0.16, "night": 0.05},
    ],
    "no_shadow_cast": ["Glass_Exec_Box", "Glass_Street", "Floodlight_Emissive", "Rail_Grey", "Daylight", bundle.SITE],
    "estate": {"hide": [bundle.SITE]},
    "floodlights": [[-40.0, 30.0, -40.0], [40.0, 30.0, -40.0], [-40.0, 30.0, 40.0], [40.0, 30.0, 40.0]],
}


def terrace_card() -> Image.Image:
    """Painted concrete with joints and worn edges."""
    v = 0.86 + (textures.noise((128, 128), 6, 14) - 0.5) * 0.3
    v[:, ::64] *= 0.8
    v[::32] *= 1.12
    return textures.grey(v)


def strip() -> Image.Image:
    """Windows in dark frames, two panes high."""
    im = Image.new("RGB", (256, 96), (196, 200, 204))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(3)
    for c in range(8):
        for r in range(2):
            t = rng.uniform(0.75, 1.15)
            d.rectangle((c * 32 + 3, r * 44 + 6, c * 32 + 29, r * 44 + 44), fill=(int(74 * t), int(84 * t), int(88 * t)))
    d.rectangle((0, 0, 4, 96), fill=(236, 238, 240))
    return im


def tall() -> Image.Image:
    """A tall strip of small dark panes."""
    im = Image.new("RGB", (128, 192), (150, 154, 156))
    d = ImageDraw.Draw(im)
    for c in range(4):
        for r in range(6):
            d.rectangle((c * 32 + 2, r * 32 + 2, c * 32 + 29, r * 32 + 29), fill=(70, 80, 88) if (c + r) % 3 else (92, 104, 112))
    return im


def seams() -> Image.Image:
    v = 0.95 + (textures.noise((64, 128), 3, 5) - 0.5) * 0.06
    v[:, :2] *= 0.72
    v[31:33] *= 0.86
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
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "terrace": terrace_card(),
        "strip": strip(),
        "tall": tall(),
        "seams": seams(),
        "bays": bays(),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="signal-iduna-park", half=(52.5, 34.0), meta=META, played=[(105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
