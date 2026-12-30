#!/usr/bin/env python3
"""Builds the Santiago Bernabeu bundle: `python3 tools/stadiums/santiago-bernabeu/build.py`.

The ground since its rebuild: five steep tiers, a taller stand to the east, a roof
open over the pitch with a ring of screens round the opening, and a skin of steel
louvres that swells and folds as it goes round. Heights and depths follow the
architects' published section and plan; photos were only looked at. The far side of
the TV picture is the east, the left end is north, the right end is south, and the
cameras sit over the Castellana to the west.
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
from groundkit.oval import Oval, apron, flats, shell  # noqa: E402
from groundkit.stands import Block, Crowd, Straight, Way, back, band, lattice, pitch_boards, rake, screen, tier, way_in  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Navy": {**SEATED, "colour": "#34568f"},
    "Aisle_Grey": {"map": "aisle_steps", "rough": 0.85, "colour": "#b9bcc2", "tile": 1.0},
    "Fascia_Pale": {"rough": 0.55, "colour": "#bfc4cc"},
    "Fascia_Navy": {"rough": 0.4, "metal": 0.1, "colour": "#1b2a4a"},
    "Back_Dark": {"map": "ribbed", "rough": 0.8, "metal": 0.1, "colour": "#3b4048", "tile": 5.0},
    "Glass_Bar": {"map": "curtain_wall", "rough": 0.12, "metal": 0.2, "colour": "#aebbc6", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (10.0, 6.0)},
    "Glass_Street": {"map": "curtain_wall", "rough": 0.14, "metal": 0.2, "colour": "#59636d", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (12.0, 7.5)},
    "Skin_Fine": {"map": "louvres_fine", "rough": 0.34, "metal": 0.55, "colour": "#d3d7da", "tile": (9.0, 5.6)},
    "Skin_Wide": {"map": "louvres_wide", "rough": 0.42, "metal": 0.3, "colour": "#d2cfe6", "tile": (9.0, 6.0)},
    "Skin_Soffit": {"map": "louvres_fine", "rough": 0.6, "metal": 0.1, "colour": "#8f8aa8", "tile": (9.0, 6.0)},
    "Roof_Louvre": {"map": "louvres_soft", "rough": 0.42, "metal": 0.4, "colour": "#dfe2e4", "tile": (9.0, 7.0)},
    "Roof_Under": {"map": "framed_panels", "rough": 0.8, "metal": 0.05, "colour": "#7f7d8f", "tile": 7.0},
    "Truss": {"rough": 0.5, "metal": 0.2, "colour": "#c9ccce"},
    "Tower_Dark": {"map": "curtain_wall", "rough": 0.14, "metal": 0.3, "colour": "#6b7278", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (12.0, 12.0)},
    "Flats_Stone": {"map": "flats_front", "rough": 0.9, "colour": "#e6ded0", "tile": (12.0, 12.0)},
    "Flats_Brick": {"map": "flats_front", "rough": 0.9, "colour": "#b9775a", "tile": (12.0, 12.0)},
    "Church_Brick": {"map": "bricks", "rough": 0.92, "colour": "#a9664a", "tile": 3.0},
    "Roof_Deck": {"map": "tarmac", "rough": 0.95, "colour": "#a08f80", "tile": 12.0},
    "Road_Line": {"rough": 0.8, "colour": "#d9d7d0"},
}

STREET = 8.5
BOWL = Oval(60.4, 43.8, 15.0, 0.9, 0.7, (6, 4, 6))
# The upper tiers come further forward behind the goals, so they have a line of their own.
CROWN = Oval(54.0, 43.8, 15.0, 0.9, 0.7, (6, 4, 6))
L, U = BOWL.length, CROWN.length
FAR = Straight((0, -43.8), (1, 0), (0, -1))
WING = 69.0  # half the width of the tall far stand

FIRST = rake(12, 0.88, 1.0, 0.2, 0.28)
SECOND = rake(12, 0.88, back(FIRST)[1] + 0.3, 0.29, 0.38, d0=back(FIRST)[0] + 1.3)
TIER2 = rake(9, 0.9, 10.3, 0.48, 0.56, d0=15.6)
TIER3 = rake(9, 0.9, 17.4, 0.5, 0.6, d0=24.3)
TIER4 = rake(12, 0.88, 25.3, 0.66, 0.76, d0=25.4)
TIER5 = rake(11, 0.88, 36.8, 0.76, 0.84, d0=36.9)
BOXES = rake(2, 1.1, 22.4, 0.6, 0.6, d0=33.4)
FAR4 = rake(21, 0.88, 27.2, 0.53, 0.62, d0=37.8)
FAR5 = rake(14, 0.88, 41.6, 0.7, 0.8, d0=49.4)


def deep(front, under):
    return lambda k: front + (under - front) * k**1.2


def point(front, s, d, y):
    x, z = front.at(s, d)
    return np.array([x, y, z])


def ringed(front, edges, half, sections, away=lambda s: 0):
    """Seats between aisles all the way round, and one empty piece that closes the ring."""
    turn = front.length
    out = []
    for i, a in enumerate(edges):
        b = edges[i + 1] if i + 1 < len(edges) else edges[0] + turn
        lo = lambda d, a=a: a + half / front.stretch(a, d)
        hi = lambda d, b=b: b - half / front.stretch(b, d)
        out.append(Block(lo, hi, int(i * sections / len(edges)), away((a + b) / 2)))
    end = lambda d: edges[0] + turn + half / front.stretch(edges[0], d)
    return [*out, Block(end, end, 0)]


def low_aisles():
    """Even blocks, and narrow ones in the middle of the far side, where the best seats are."""
    mid = sum(BOWL.parts["far"]) / 2
    return sorted([s for s in BOWL.even(34) if abs(s - mid) > 15.5] + [mid + e for e in (-13.8, -9.2, -4.6, 0, 4.6, 9.2, 13.8)])


AISLES = low_aisles()
SECTIONS = len(AISLES)
RISING = CROWN.even(38)


# --------------------------------------------------------------------------
def lower(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    whole = (0.0, L)
    blocks = ringed(BOWL, AISLES, 0.55, SECTIONS)
    tier(m, BOWL, FIRST, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Grey", ao=lambda k: 1.0, low=low, pitch=0.84)
    tier(m, BOWL, SECOND, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Grey", ao=deep(0.96, 0.5), low=low, pitch=0.84, row0=len(FIRST))
    band(m, BOWL, *whole, 0, -0.1, 0, FIRST[0].y + 0.25, "Fascia_Navy", shade=0.9)
    d, y = back(FIRST)
    band(m, BOWL, *whole, d, y, d, SECOND[0].y, "Concrete_Light", shade=0.7)
    band(m, BOWL, *whole, d, SECOND[0].y, SECOND[0].d, SECOND[0].y, "Concrete_Light", shade=0.85)
    d, y = back(SECOND)
    band(m, BOWL, *whole, d, y, d + 2.0, y, "Concrete_Dark", shade=0.4)
    band(m, BOWL, *whole, d + 2.0, y, d + 2.0, 10.6, "Void")

    # Second tier, with the thin ring of screens on its front.
    f, y = TIER2[0].d - 0.5, TIER2[0].y
    band(m, BOWL, *whole, f + 0.2, y - 1.4, d + 2.0, y + 0.1, "Concrete_Dark", shade=0.32)
    ribbon(m, f, y - 1.4, y - 0.1)
    band(m, BOWL, *whole, f, y - 0.1, f, y + 0.8, "Fascia_Pale", shade=0.95)
    band(m, BOWL, *whole, f, y + 0.8, f + 0.5, y + 0.8, "Steel_Grey")
    edges = BOWL.even(40)
    ways = [Way(s, 1.05, 3, 5) for s in edges[::2]]
    tier(m, BOWL, TIER2, ringed(BOWL, edges, 0.42, SECTIONS), crowd, seat="Seats_Navy", aisle="Aisle_Grey", ways=ways, index=1, ao=deep(0.92, 0.62), low=low, pitch=0.86)
    for w in ways:
        way_in(m, BOWL, TIER2, w, frame="Concrete_Light", shade=0.8)
    boxes(m, TIER2, TIER3[0].y - 1.1, TIER3[0].d + 1.0)

    f, y = TIER3[0].d - 0.5, TIER3[0].y
    band(m, BOWL, *whole, f + 0.2, y - 1.1, TIER3[0].d + 1.2, y - 1.0, "Concrete_Dark", shade=0.35)
    band(m, BOWL, *whole, f, y - 1.1, f, y - 0.3, "Fascia_Navy")
    band(m, BOWL, *whole, f, y - 0.3, f, y + 0.75, "Fascia_Pale", shade=0.85)
    band(m, BOWL, *whole, f, y + 0.75, f + 0.5, y + 0.75, "Steel_Grey")
    tier(m, BOWL, TIER3, ringed(BOWL, edges, 0.42, SECTIONS), crowd, seat="Seats_Navy", aisle="Aisle_Grey", index=2, ao=deep(0.8, 0.5), low=low, pitch=0.9)


def boxes(m: Mesh, rows, top, reach):
    """Glass fronts at the back of a tier, with a post every few metres."""
    d, y = back(rows)
    band(m, BOWL, 0.0, L, d, y, reach, y, "Concrete_Dark", shade=0.42)
    band(m, BOWL, 0.0, L, reach, y, reach, top, "Glass_Exec_Box")


def ribbon(m: Mesh, d, y0, y1):
    keep = m.node
    m.at("Hook_LED_Ribbon")
    band(m, BOWL, 0.0, L, d, y0, d, y1, "LED_Perimeter", uv=1.0)
    m.at(keep)


# --------------------------------------------------------------------------
# The upper tiers run from one far corner round the near side to the other. They stop
# where the walls of the tall far stand come through.
def cut(d, side):
    """How far along the upper line the far stand's wall stands, `d` metres back. side -1 is left."""
    a, b = CROWN.parts["corner_fl" if side < 0 else "corner_fr"]
    s = np.linspace(a, b, 49)
    x = np.array([abs(CROWN.at(v, d)[0]) for v in s])
    if side < 0:  # x shrinks towards the far side
        return float(np.interp(-WING - 0.4, -x, s))
    return float(np.interp(WING + 0.4, x, s)) - U


CUTS = {round(r.d + e * r.go, 3): (cut(r.d + e * r.go, 1), cut(r.d + e * r.go, -1)) for r in (*TIER4, *TIER5) for e in (0, 0.5, 1)}


def ends(d):
    return CUTS.get(round(d, 3)) or (cut(d, 1), cut(d, -1))


def visitors(s):
    """Visiting fans: high up behind the goal on the left, towards the far side."""
    a, b = CROWN.parts["left"][0], CROWN.parts["corner_fl"][1]
    if a + 6 < s % U < b:
        return 0x10
    return 0x20 if CROWN.parts["corner_nl"][0] + 4 < s % U < b else 0


def upper(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    inner = sorted([s for s in RISING if s < ends(30)[1] - 2] + [s - U for s in RISING if s - U > ends(30)[0] + 2])
    lines = [None, *inner, None]
    blocks = []
    for i in range(len(lines) - 1):
        a, b = lines[i], lines[i + 1]
        lo = (lambda d: ends(d)[0] + 0.3) if a is None else (lambda d, a=a: a + 0.5 / CROWN.stretch(a, d))
        hi = (lambda d: ends(d)[1] - 0.3) if b is None else (lambda d, b=b: b - 0.5 / CROWN.stretch(b, d))
        mid = ((a if a is not None else ends(30)[0]) + (b if b is not None else ends(30)[1])) / 2
        blocks.append(Block(lo, hi, int((mid % U) / U * SECTIONS), visitors(mid)))

    # Fourth tier: hangs over the third.
    f, y = TIER4[0].d - 0.5, TIER4[0].y
    a, b = ends(f)
    band(m, CROWN, a, b, f + 0.2, y - 1.2, TIER4[-1].d + 1, y + 5.6, "Concrete_Dark", shade=0.3)
    band(m, CROWN, a, b, f, y - 1.2, f, y - 0.2, "Fascia_Pale")
    band(m, CROWN, a, b, f, y - 0.2, f, y + 0.8, "Fascia_Navy")
    band(m, CROWN, a, b, f, y + 0.8, f + 0.5, y + 0.8, "Steel_Grey")
    tier(m, CROWN, TIER4, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Grey", index=3, ao=deep(0.95, 0.66), low=low, pitch=0.92)
    d, y = back(TIER4)
    a, b = ends(d)
    band(m, CROWN, a, b, d, y, d + 1.4, y, "Concrete_Light", shade=0.6)
    band(m, CROWN, a, b, d + 1.4, y, d + 1.4, TIER5[0].y, "Concrete_Dark", shade=0.5)

    # Fifth tier: every aisle comes down in two flights, which leave a row of pale triangles.
    f, y = TIER5[0].d - 0.4, TIER5[0].y
    band(m, CROWN, a, b, f, y - 0.7, f, y + 0.55, "Fascia_Pale")
    band(m, CROWN, a, b, f, y + 0.55, f + 0.4, y + 0.55, "Steel_Grey")
    band(m, CROWN, a, b, f, y - 0.7, d + 1.4, y - 0.7, "Concrete_Dark", shade=0.4)
    ledge = back(TIER4)[1]
    for s in inner:
        k = 1 / CROWN.stretch(s, f)
        for e in (-1, 1):
            foot, head = s + e * 4.6 * k, s + e * 0.7 * k
            p = [point(CROWN, foot, f - 0.12, ledge - 0.1), point(CROWN, foot + e * 0.9 * k, f - 0.12, ledge - 0.1), point(CROWN, head + e * 0.9 * k, f - 0.12, y - 0.1), point(CROWN, head, f - 0.12, y - 0.1)]
            m.quad("Concrete_Light", *p, shade=0.98)
        w = 0.95 * k
        m.quad("Void", point(CROWN, s - w, f - 0.06, ledge), point(CROWN, s + w, f - 0.06, ledge), point(CROWN, s + w, f - 0.06, ledge + 2.2), point(CROWN, s - w, f - 0.06, ledge + 2.2))
    tier(m, CROWN, TIER5, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Grey", index=4, ao=deep(0.85, 0.55), low=low, pitch=0.92)
    d, y = back(TIER5)
    a, b = ends(d)
    band(m, CROWN, a, b, d, y, d, y + 1.1, "Fascia_Pale", shade=0.7)
    band(m, CROWN, a, b, d, y + 1.1, d + 5.0, y + 1.1, "Concrete_Dark", shade=0.5)
    # The long glass bar over the near side.
    a, b = -44.0, 44.0
    for d0, y0, d1, y1, mat in ((d + 2.6, y + 1.1, d + 1.6, y + 2.6, "Fascia_Pale"), (d + 1.6, y + 2.6, d + 0.6, y + 7.4, "Glass_Bar"), (d + 0.6, y + 7.4, d + 1.2, y + 8.4, "Fascia_Pale"), (d + 1.2, y + 8.4, d + 9, y + 8.0, "Back_Dark")):
        band(m, CROWN, a, b, d0, y0, d1, y1, mat, shade=0.85)
    for s in (a, b):
        m.polygon("Back_Dark", [point(CROWN, s, d + 2.6, y + 1.1), point(CROWN, s, d + 1.6, y + 2.6), point(CROWN, s, d + 0.6, y + 7.4), point(CROWN, s, d + 1.2, y + 8.4), point(CROWN, s, d + 9, y + 8.0), point(CROWN, s, d + 9, y + 1.1)], shade=0.4)


def tall(m: Mesh, crowd: Crowd, low: bool):
    """The far side above the third tier: a few rows of boxes and two deep tiers between two walls."""
    m.at("Bowl_Structure")
    span = (-WING, WING)
    d, y = back(TIER3)
    band(m, FAR, -52, 52, d, y, BOXES[0].d, y, "Concrete_Dark", shade=0.5)
    band(m, FAR, -52, 52, BOXES[0].d, y, BOXES[0].d, BOXES[0].y + 0.7, "Fascia_Pale", shade=0.85)
    cells = [Block(x + 0.5, x + 8.2, int((x + 52) / 104 * 8) + SECTIONS // 2 - 4) for x in np.arange(-52, 51, 8.67)]
    tier(m, FAR, BOXES, cells, crowd, seat="Seats_Navy", aisle="Concrete_Light", index=2, ao=lambda k: 0.7, low=low, pitch=1.05)
    d, y = back(BOXES)
    band(m, FAR, *span, d, y - 0.4, d + 1.4, y - 0.4, "Concrete_Dark", shade=0.45)
    band(m, FAR, *span, d + 1.4, y - 2.6, d + 1.4, y + 2.6, "Glass_Exec_Box")
    edges = [-57.5, -46, -34.5, -23, -11.5, 0, 11.5, 23, 34.5, 46, 57.5]
    cuts = [-WING, *edges, WING]
    where = lambda x: SECTIONS // 2 + int(round(x / 11.5))
    blocks = [Block(a + 0.5, b - 0.5, where((a + b) / 2)) for a, b in zip(cuts[:-1], cuts[1:])]
    for rows, index, first, frame in ((FAR4, 3, 9, 0.9), (FAR5, 4, 2, 0.8)):
        f, y = rows[0].d - 0.5, rows[0].y
        under = f - 4.0 if index == 3 else rows[0].d + 7.5
        band(m, FAR, *span, f + 0.2, y - 1.2, max(under, f + 1.4), y - 1.0 if index == 3 else y + 1.0, "Concrete_Dark", shade=0.32)
        band(m, FAR, *span, f, y - 1.2, f, y - 0.2, "Fascia_Pale")
        band(m, FAR, *span, f, y - 0.2, f, y + 0.75, "Fascia_Navy")
        band(m, FAR, *span, f, y + 0.75, f + 0.5, y + 0.75, "Steel_Grey")
        ways = [Way(s, 1.1, first, first + 3) for s in edges]
        tier(m, FAR, rows, blocks, crowd, seat="Seats_Navy", aisle="Aisle_Grey", ways=ways, index=index, ao=deep(frame, 0.55), low=low, pitch=0.92)
        for w in ways:
            way_in(m, FAR, rows, w, frame="Concrete_Light", shade=0.8)
        d, y = back(rows)
        band(m, FAR, *span, d, y, d, y + 2.4, "Glass_Exec_Box")
    # The walls at both ends stand up into the roof.
    for x in span:
        p = [(-65.5, 23.0), (-65.5, 33.0), (-80.0, 52.0), (-104.0, 56.0), (-104.0, 23.0)]
        for off, mat in ((0.0, "Back_Dark"), (0.9 * math.copysign(1, x), "Back_Dark")):
            m.polygon(mat, [(x + off, y, z) for z, y in p], shade=0.8)
        e = 0.9 * math.copysign(1, x)
        for (z0, y0), (z1, y1) in zip(p[:3], p[1:4]):
            m.quad("Concrete_Dark", (x, y0, z0), (x + e, y0, z0), (x + e, y1, z1), (x, y1, z1))


# --------------------------------------------------------------------------
# The skin and the roof share one set of places round the ground.
PLAN = [(0, 106.6), (-40, 105.6), (-70, 101), (-92, 86), (-103.5, 62), (-106.5, 30), (-106.5, 0), (-106, -36), (-101, -68), (-90, -94), (-70, -113), (-40, -124.5), (0, -131)]
PLAN += [(40, -124.5), (70, -113), (92, -94), (104, -68), (109, -36), (110, 0), (110, 30), (107, 62), (95, 86), (71, 101), (40, 105.6)]
ROUND = 96


def closed_curve(points, n):
    """A smooth loop through the points, with its outward normals."""
    p = np.asarray(points, float)
    k = len(p)
    out = []
    for i in range(k):
        a, b, c, d = p[i - 1], p[i], p[(i + 1) % k], p[(i + 2) % k]
        for t in np.linspace(0, 1, 24, endpoint=False):
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    out = np.array([*out, out[0]])
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(out, axis=0), axis=1))])
    at = np.linspace(0, run[-1], n, endpoint=False)
    q = np.stack([np.interp(at, run, out[:, i]) for i in (0, 1)], 1)
    t = np.roll(q, -1, 0) - np.roll(q, 1, 0)
    t /= np.linalg.norm(t, axis=1, keepdims=True)
    return q, np.stack([-t[:, 1], t[:, 0]], 1) * np.sign(np.sum(np.stack([-t[:, 1], t[:, 0]], 1) * q, 1, keepdims=True))


HULL, OUT = closed_curve(PLAN, ROUND)
TURN = np.arctan2(HULL[:, 1] / 118, HULL[:, 0] / 107)
EAST = np.exp(-((HULL[:, 0] / 46) ** 2)) * (HULL[:, 1] < 0)  # 1 in the middle of the far side


def opening(hx, hz, power=0.24):
    c, s = np.cos(TURN), np.sin(TURN)
    return np.stack([hx * np.sign(c) * np.abs(c) ** power, hz * np.sign(s) * np.abs(s) ** power], 1)


def loop(plan, y):
    """A closed ring in space."""
    p = np.stack([plan[:, 0], np.broadcast_to(y, ROUND), plan[:, 1]], 1)
    return np.concatenate([p, p[:1]])


def fold():
    """The height of the fold between the two zones of louvres, which wanders up and down."""
    return 31.8 + 7.6 * np.sin(2 * TURN + 0.9) + 3.4 * np.sin(5 * TURN - 0.6)


FOOT = 17.6 + 1.8 * np.sin(TURN) + 1.4 * np.sin(3 * TURN + 1.0)
HEAD = 50.2 + 2.4 * EAST
EAVE_OFF = -3.2 - 6.4 * EAST


def skin(m: Mesh, low: bool):
    """Steel louvres in two zones, tucked in at the bottom over a dark ground floor."""
    m.at("Bowl_Structure")
    y = fold()
    ring = lambda off, h: loop(HULL + OUT * np.broadcast_to(off, ROUND)[:, None], h)
    lower_ = [ring(-5.0, FOOT), ring(-2.6, FOOT + (y - FOOT) * 0.3), ring(-0.4, FOOT + (y - FOOT) * 0.68), ring(1.5, y)]
    upper_ = [ring(1.5, y), ring(0.2 + EAVE_OFF * 0.12, y + (HEAD - y) * 0.3), ring(EAVE_OFF * 0.5, y + (HEAD - y) * 0.65), ring(EAVE_OFF, HEAD)]
    shell(m, "Skin_Wide", lower_, shade=[0.82, 0.92, 1.0, 1.05])
    shell(m, "Skin_Fine", upper_, shade=[0.86, 0.96, 1.0, 1.0])
    # A dark lining. It throws the shadows, so the louvres outside never shade themselves.
    lining = [ring(-6.2, FOOT + 0.3), ring(-0.9, y), ring(EAVE_OFF * 0.5 - 1.6, y + (HEAD - y) * 0.65), ring(EAVE_OFF - 1.5, HEAD - 0.2)]
    shell(m, "Back_Dark", lining, shade=0.8)
    # A lip along the fold, so its line shows from far away.
    m.grid("Steel_White", [ring(1.55, y - 0.25), ring(1.6, y + 0.25)], shade=0.95)
    shell(m, "Skin_Soffit", [ring(-5.0, FOOT), ring(-17.0, FOOT - 3.4)], shade=0.75)
    m.grid("Glass_Street", [ring(-17.0, STREET - 0.2), ring(-17.0, FOOT - 3.4)], shade=0.9)
    # The shadow gap under the roof.
    m.grid("Steel_Dark", [ring(EAVE_OFF, HEAD), ring(EAVE_OFF - 2.4, HEAD), ring(EAVE_OFF - 2.4, HEAD + 2.6)], shade=0.6)


OPEN_X, OPEN_Z = 57.0, 37.5


def roof(m: Mesh, low: bool):
    """A low dome of louvres, open over the pitch, on deep white trusses."""
    rim = loop(opening(OPEN_X, OPEN_Z), 64.4)
    out_ = HULL + OUT * (EAVE_OFF - 0.6)[:, None]
    shoulder = HULL + OUT * (EAVE_OFF - 8.4)[:, None]
    crown = shoulder + (opening(OPEN_X, OPEN_Z) - shoulder) * 0.38
    eave, knee, top = loop(out_, HEAD + 2.3), loop(shoulder, 59.0 + 0.8 * EAST), loop(crown, 63.2)
    down = lambda r, h: r - np.array([0, h, 0])
    # Which places belong to which side: split where the plan turns its corners.
    corner = {"nl": (-92, 86), "fl": (-90, -94), "fr": (92, -94), "nr": (95, 86)}
    idx = {k: int(np.argmin(np.linalg.norm(HULL - np.array(v), axis=1))) for k, v in corner.items()}
    spans = {"Near": (idx["nr"] - ROUND, idx["nl"]), "Left": (idx["nl"], idx["fl"]), "Far": (idx["fl"], idx["fr"]), "Right": (idx["fr"], idx["nr"])}
    for name, (i0, i1) in spans.items():
        m.at(f"Cutaway_{name}_Roof")
        pick = lambda r: np.array([r[i % ROUND] for i in range(i0, i1 + 1)])
        a, b, c, d = pick(eave), pick(knee), pick(top), pick(rim)
        shell(m, "Roof_Louvre", [eave, knee], i0, i1, shade=0.95)
        shell(m, "Roof_Louvre", [knee, top, rim], i0, i1)
        shell(m, "Roof_Under", [down(rim, 1.6), down(top, 1.8), down(knee, 1.6)], i0, i1, shade=[1.0, 0.8, 0.62])
        m.grid("Roof_Under", [down(b, 1.6), down(a, 0.4)], shade=0.55)
        m.grid("Steel_White", [down(d, 1.7), d + [0, 0.5, 0]])
        # Ribs, one for every few places, with a lattice under each.
        step = 6 if low else 3
        for k in range(1, len(a) - 1, step):
            p, q = down(d[k], 2.2), down(b[k], 2.6)
            mid = down(c[k], 2.4)
            m.beam("Truss", p, mid, 0.22, 4)
            m.beam("Truss", mid, q, 0.22, 4)
            if low:
                continue
            p2, q2 = down(d[k], 5.4), down(b[k], 5.0)
            m.beam("Truss", p2, q2, 0.2, 4)
            n = 7
            for j in range(n):
                u0, u1 = j / n, (j + 1) / n
                hi = lambda u: p + (mid - p) * u / 0.62 if u < 0.62 else mid + (q - mid) * (u - 0.62) / 0.38
                lo_ = lambda u: p2 + (q2 - p2) * u
                m.beam("Truss", lo_(u0) if j % 2 else hi(u0), hi(u1) if j % 2 else lo_(u1), 0.1, 3)
        side = {"Near": (1, 0), "Far": (-1, 0), "Left": (0, -1), "Right": (0, 1)}[name]
        trusses(m, side, low)
        lamps(m, side, low)
        halo(m, name, side)


def trusses(m: Mesh, side, low):
    """The main truss along this edge of the opening, its V struts, and the bars that tie them back."""
    sz, sx = side
    if sz:
        a, b, across = (-68.0, 55.4, sz * 42.0), (68.0, 55.4, sz * 42.0), (0, 0, 1)
        feet = [(x, sz * 42.0) for x in (-34.0, 34.0)]
    else:
        a, b, across = (sx * 62.0, 55.4, -46.0), (sx * 62.0, 55.4, 46.0), (1, 0, 0)
        feet = [(sx * 62.0, 0.0)]
    lattice(m, "Truss", a, b, 6.4, wide=0 if low else 4.0, bays=8 if low else 16, r=0.3, web=0.15, across=across)
    for x, z in feet:
        tip = np.array([x, 48.6, z])
        t = np.array([1.0, 0, 0]) if sz else np.array([0, 0, 1.0])
        for e in (-1, 1):
            m.beam("Truss", np.array([x, 55.4, z]) + t * e * 4.2, tip, 0.28, 5)
    if sz:
        for x, z in feet:
            m.beam("Truss", (x, 48.6, z), (math.copysign(92.0, x), 52.6, sz * 56.0), 0.24, 5)


def lamps(m: Mesh, side, low):
    """Two lines of floodlights under the roof on each side."""
    sz, sx = side
    count = 14 if low else 34
    half = 46.0 if sz else 33.0
    for y, back_ in ((52.6, 47.5), (53.7, 48.2)):
        for k in range(count):
            u = -half + (k + 0.5) * 2 * half / count
            w = 0.95 if low else 0.5
            if sz:
                p = lambda e, h, o: (u + e * w, y + h, sz * (back_ + o))
            else:
                p = lambda e, h, o: (sx * (back_ + 21.0 + o), y + h, u + e * w)
            m.quad("Floodlight_Emissive", p(-1, 0, 0), p(1, 0, 0), p(1, 0.75, 0.45), p(-1, 0.75, 0.45))


# The ring of screens: along the sides it is a band, and over each goal it drops to a big screen.
HALO_X, HALO_Z, HALO_R = 58.4, 38.6, 12.0
BAND = (48.4, 54.7)
BIG = 14.0  # half the width of the big screens


def halo(m: Mesh, name, side):
    sz, sx = side
    keep = m.node
    pts = []
    if sz:
        # From one corner's middle to the other's, facing the pitch.
        for t in np.linspace(45, 0, 5):
            pts.append((-(HALO_X - HALO_R) - math.sin(math.radians(t)) * HALO_R, HALO_Z - HALO_R + math.cos(math.radians(t)) * HALO_R))
        path = [*pts, *[(-x, z) for x, z in reversed(pts)]]
        path = [(x, z * sz) for x, z in path]
        if sz > 0:
            path = path[::-1]
        strips = [(name, path)]
    else:
        for t in np.linspace(45, 0, 5):
            pts.append((HALO_X - HALO_R + math.cos(math.radians(t)) * HALO_R, HALO_Z - HALO_R + math.sin(math.radians(t)) * HALO_R))
        first = [*pts, (HALO_X, BIG)]
        strips = []
        for e, tag in ((1, "A"), (-1, "B")):
            path = [(x * sx, z * e) for x, z in first]
            if e * sx > 0:
                path = path[::-1]
            strips.append((name + "_" + tag, path))
    y0, y1 = BAND
    for tag, path in strips:
        path = np.array(path)
        m.at(f"Hook_LED_Halo_{tag}")
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
        u = run / run[-1]
        m.grid("LED_Perimeter", [[(x, y0, z) for x, z in path], [(x, y1, z) for x, z in path]], uv=[[(v, 1) for v in u], [(v, 0) for v in u]])
        m.at(keep)
        away = path * 1.012
        m.wall("Steel_Dark", away, y0 - 0.5, y1 + 0.5, shade=0.8)
    if sx:
        # The big screen, and dark cheeks that slope up to the band beside it.
        x, z = HALO_X * sx, BIG
        low_, high_, foot = 43.9, 53.2, 42.9
        q = [(x, low_, -z * sx), (x, low_, z * sx), (x, high_, z * sx), (x, high_, -z * sx)]
        screen(m, "SE" if sx > 0 else "NW", *q)
        back_ = x + 0.5 * sx
        m.polygon("Steel_Dark", [(back_, y1 + 0.5, -26.0), (back_, y0 - 0.5, -26.0), (back_, foot, -z - 0.4), (back_, foot, z + 0.4), (back_, y0 - 0.5, 26.0), (back_, y1 + 0.5, 26.0)], shade=0.8)


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    """The avenue with its rows of trees, the streets round the other sides, flats, towers and a church."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1947)
    y = STREET - 0.1
    ring = lambda off: HULL + OUT * off
    shut = lambda p: np.concatenate([p, p[:1]])
    big = np.stack([np.cos(TURN) * 250, np.sin(TURN) * 250], 1)
    apron(m, "Paving", [shut(ring(-18.0)), shut(ring(14.0))], y)
    apron(m, "Asphalt", [shut(ring(14.0)), shut(ring(27.0))], y - 0.02)
    apron(m, "Paving", [shut(ring(27.0)), shut(big)], y - 0.04, shade=0.82)
    # The avenue: two wide roads with trees and lawn between them.
    for z0, z1 in ((134.0, 150.0), (168.0, 184.0)):
        m.slab("Asphalt", [(-190, z0), (190, z0), (190, z1), (-190, z1)], y + 0.05)
        m.slab("Road_Line", [(-190, (z0 + z1) / 2 - 0.12), (190, (z0 + z1) / 2 - 0.12), (190, (z0 + z1) / 2 + 0.12), (-190, (z0 + z1) / 2 + 0.12)], y + 0.1)
    m.slab("Grass_Park", [(-190, 152), (190, 152), (190, 166), (-190, 166)], y + 0.08)
    for x in np.arange(-180, 181, 24 if low else 12):
        for z in (122.0, 156.0, 162.0):
            if z < 130 and abs(x) > 96:
                continue
            m.tree(x + rng.uniform(-2, 2), z + rng.uniform(-1, 1), y, rng.uniform(8, 12), rng)
    # Round planters on the square in front.
    for x, z, r in ((-62, 126, 5.0), (-34, 124, 6.2), (-6, 126, 4.6), (24, 124, 6.0), (52, 126, 5.2)):
        m.cone("Concrete_Light", (x, z), r, r - 0.4, y, y + 0.8, 14)
        m.disc("Grass_Park", (x, z), r - 0.4, y + 0.8, 14)
    # Flats along the streets.
    kinds = ("Flats_Stone", "Flats_Brick")
    for x in np.arange(-170, 171, 34):
        flats(m, kinds[int(rng.integers(2))], "Roof_Deck", x, 204, 30, 18, y, rng.uniform(24, 36), 0, rng.uniform(0.86, 1))
        if abs(x) > 40:
            flats(m, kinds[int(rng.integers(2))], "Roof_Deck", x, -178, 30, 18, y, rng.uniform(20, 32), 0, rng.uniform(0.86, 1))
    for z in np.arange(-150, 121, 34):
        for sx in (-1, 1):
            flats(m, kinds[int(rng.integers(2))], "Roof_Deck", sx * 158, z, 18, 30, y, rng.uniform(20, 34), 0, rng.uniform(0.86, 1))
            if not low:
                flats(m, kinds[int(rng.integers(2))], "Roof_Deck", sx * 194, z, 18, 30, y, rng.uniform(20, 40), 0, rng.uniform(0.86, 1))
    # Dark office towers over the avenue, and a brick church across the square behind.
    for x, z, w, high in ((-206, 226, 30, 104), (184, 232, 34, 78), (-120, 236, 26, 62)):
        flats(m, "Tower_Dark", "Steel_Dark", x, z, w, w, y, high)
    m.block("Church_Brick", [(-17, -186), (17, -186), (17, -166), (-17, -166)], y, y + 15, drop="y", top="Roof_Deck")
    m.box("Church_Brick", (9, y, -164), (17, y + 34, -156), skip="y")
    m.cone("Church_Brick", (0, -176), 11, 2.0, y + 15, y + 23, 8, smooth=False)
    for _ in range(10 if low else 30):
        i = int(rng.integers(ROUND))
        if HULL[i][1] > 60:
            continue
        x, z = HULL[i] + OUT[i] * rng.uniform(29, 34)
        m.tree(x, z, y, rng.uniform(6, 10), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-53.0, -40.4), (53.0, -40.4)])
    pitch_boards(m, "Right", [(58.8, -34.5), (58.8, 34.5)])
    pitch_boards(m, "Left", [(-58.8, 34.5), (-58.8, -34.5)])
    pitch_boards(m, "Near", [(49.0, 41.0), (17.5, 41.0)])
    pitch_boards(m, "Near_Left", [(-17.5, 41.0), (-49.0, 41.0)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    lower(m, crowd, low)
    upper(m, crowd, low)
    tall(m, crowd, low)
    skin(m, low)
    roof(m, low)
    site(m, low)
    return m, crowd


HALO = {"Near": ["Hook_LED_Halo_Near"], "Far": ["Hook_LED_Halo_Far"], "Left": ["Hook_LED_Halo_Left_A", "Hook_LED_Halo_Left_B", "Hook_Scoreboard_NW"], "Right": ["Hook_LED_Halo_Right_A", "Hook_LED_Halo_Right_B", "Hook_Scoreboard_SE"]}

META = {
    "name": "Santiago Bernabéu",
    "aliases": ["Bernabéu", "Estadio Santiago Bernabéu", "Santiago Bernabéu Stadium", "Bernabéu Stadium"],
    "clearance": {"clearance_x": 6.3, "clearance_z": 6.4},
    "capacity": 81044,
    "nameless": True,
    "under_roof": HALO,
    "cameras": {
        "stadium_pan": {"orbit_radius": 46.0, "height_y": 23.0, "target_y": 22.0, "start_angle_deg": 58.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [0.0, 2.8, -22.0], "aim": [0.0, 4.6, -50.0]},
        "crowd_away": {"pos": [-22.0, 4.0, 2.0], "aim": [-86.0, 33.0, -26.0]},
    },
    "led_boards": [
        {"node": "Hook_LED_Far", "repeat_x": 3.0},
        {"node": "Hook_LED_Right", "repeat_x": 2.0},
        {"node": "Hook_LED_Left", "repeat_x": 2.0},
        {"node": "Hook_LED_Near", "repeat_x": 1.0},
        {"node": "Hook_LED_Near_Left", "repeat_x": 1.0},
        {"node": "Hook_LED_Ribbon", "repeat_x": 16.0},
        {"node": "Hook_LED_Halo_Near", "repeat_x": 2.0},
        {"node": "Hook_LED_Halo_Far", "repeat_x": 2.0},
        *[{"node": f"Hook_LED_Halo_{e}_{k}", "repeat_x": 0.5} for e in ("Left", "Right") for k in "AB"],
    ],
    "emissive_night": [
        {"material": "Floodlight_Emissive", "day": 0.35, "night": 4.5},
        {"material": "Glass_Exec_Box", "day": 0.12, "night": 0.9},
        {"material": "Glass_Bar", "day": 0.08, "night": 0.9},
        {"material": "Glass_Street", "day": 0.0, "night": 0.9},
        {"material": "Tower_Dark", "day": 0.0, "night": 0.6},
    ],
    "no_shadow_cast": ["Skin_Fine", "Skin_Wide", "Skin_Soffit", "Roof_Louvre", "Glass_Exec_Box", "Glass_Bar", "Floodlight_Emissive", bundle.SITE],
    # The street, and half the size of the opening in it that the stands cover, for the Club Estate.
    "estate": {"street": STREET, "well": [83.5, 67.0], "hide": [bundle.SITE]},
    "floodlights": [[-40.0, 52.0, -47.0], [40.0, 52.0, -47.0], [-40.0, 52.0, 47.0], [40.0, 52.0, 47.0]],
}


def slats(count, open_, seed, gap=0.24) -> Image.Image:
    """Level steel slats, `count` to the picture. `open_` is the share of gap between them, `gap` its tone."""
    size = 256
    y = np.arange(size) / size * count
    f = y - np.floor(y)
    v = np.where(f < 1 - open_, 1.0 - 0.2 * f / (1 - open_), gap)
    v = np.repeat(v[:, None], size, 1) * (0.95 + textures.noise((size, size), 4, seed) * 0.1)
    v[:, :2] *= 0.86
    return textures.grey(v)


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "flats_front": textures.windows(4, 4, wall=(236, 236, 236), pane=(72, 80, 88), frame=(206, 206, 206)),
        "louvres_fine": slats(9, 0.2, 61),
        "louvres_wide": slats(4, 0.34, 62),
        "louvres_soft": slats(8, 0.25, 63, 0.62),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="santiago-bernabeu", half=(52.5, 34.0), meta=META, played=[(105.0, 68.0), (108.0, 67.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
