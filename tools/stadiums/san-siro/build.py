#!/usr/bin/env python3
"""Builds the San Siro bundle: `python3 tools/stadiums/san-siro/build.py`.

The ground in Milan as it stands now, before anything new goes up beside it: three
rings of seats in four colours, no third ring on the far side, eleven round towers
wrapped in ramps, and red girders that carry a white roof and stick out past the
corners. Heights and depths follow a section and a plan that the Politecnico di Milano
published. Photos were only looked at. The cameras sit in the west, so the far side of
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
from groundkit.oval import Oval, apron, flats, outline, ringed, verge  # noqa: E402
from groundkit.stands import Block, Crowd, Way, back, band, flank, lattice, pitch_boards, rake, screen, tier, underlay, way_in  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Red": {**SEATED, "colour": "#b32b38"},
    "Seats_Orange": {**SEATED, "colour": "#dd6a35"},
    "Seats_Green": {**SEATED, "colour": "#2b9a78"},
    "Seats_Blue": {**SEATED, "colour": "#2d62b4"},
    "Aisle_Yellow": {"map": "aisle_steps", "rough": 0.85, "colour": "#e0bd4e", "tile": 1.0},
    "Concrete_Ring": {"map": "concrete", "rough": 0.85, "colour": "#c9c5bb", "tile": 7.0},
    "Concrete_Tower": {"map": "concrete", "rough": 0.85, "colour": "#dedbd2", "tile": 9.0},
    "Drum_Holes": {"map": "drum_holes", "rough": 0.85, "colour": "#d4d1c8", "tile": (14.45, 9.6)},
    "Girder_Red": {"rough": 0.5, "metal": 0.15, "colour": "#a5262c"},
    "Girder_Box": {"map": "ribbed", "rough": 0.5, "metal": 0.15, "colour": "#b52a30", "tile": 9.0},
    "Roof_Sheet": {"map": "sheet", "rough": 0.6, "colour": "#dfe0dc", "tile": (4.4, 8.0)},
    # The sheets let some daylight through.
    "Roof_Lining": {"map": "sheet", "rough": 0.9, "colour": "#746f7c", "glow": "#7e8082", "tile": (4.4, 8.0)},
    "Frame_Dark": {"rough": 0.6, "metal": 0.3, "colour": "#34373b"},
    "Arch_Sheet": {"rough": 0.45, "metal": 0.05, "colour": "#c9b9cf"},
    "Deck_Red": {"map": "concrete", "rough": 0.9, "colour": "#c07a63", "tile": 5.0},
    "Rail": {"rough": 0.5, "metal": 0.4, "colour": "#7d8287"},
    "Fence": {"rough": 0.6, "metal": 0.3, "colour": "#6f757a", "alpha": 0.45},
    "Flats_Pale": {"map": "flats_front", "rough": 0.9, "colour": "#ddd6c8", "tile": (12.0, 12.0)},
    "Flats_Brick": {"map": "flats_front", "rough": 0.9, "colour": "#b9785c", "tile": (12.0, 12.0)},
    "Roof_Tiles": {"rough": 0.95, "colour": "#a85b44"},
    "Car_Park": {"map": "bays", "rough": 0.95, "colour": "#67686b", "tile": (20.0, 34.0)},
}

FRONT = Oval(62.8, 44.8, 10.6, 0.1, 0.1, (4, 2, 6))
L = FRONT.length
WHOLE = (0.0, L)
SECTIONS = 42

LOW_A = rake(13, 0.8, 2.7, 0.375, 0.4, d0=4.1)
LOW_B = rake(14, 0.8, 8.05, 0.42, 0.46, d0=15.8)
MID_A = rake(8, 0.82, 14.85, 0.56, 0.62, d0=16.0)
MID_B = rake(14, 0.83, 20.4, 0.58, 0.65, d0=24.2)
TOP_A = rake(8, 0.855, 33.0, 0.7, 0.76, d0=40.85)
TOP_B = rake(8, 0.855, 40.8, 0.8, 0.86, d0=50.1)

# Corner towers. They stand in the bends, a little nearer to the ends than to the sides.
TOWER = (98.0, 71.5)
RAMP_R, DRUM_R = 8.75, 6.9
LEAN = 0.435  # how far round a corner a tower stands, from the end to the side


def place(part, t):
    """A place along the front line: `t` runs 0 to 1 through a part of it."""
    a, b = FRONT.parts[part]
    return a + (b - a) * t


def aisles(side, end, corner):
    """Aisles at the same distance on every side, end and corner. A block is centred on the tunnel."""
    w = FRONT.parts["near_left"][1]
    out = [(-w + 2 * w * k / side) % L for k in range(side)]
    out += [place("far", k / side) for k in range(side)]
    for name in ("left", "right"):
        out += [place(name, k / end) for k in range(end)]
    for name in ("corner_nl", "corner_fl", "corner_fr", "corner_nr"):
        out += [place(name, k / corner) for k in range(corner)]
    return sorted(out)


LOW_AISLES = aisles(9, 6, 3)
MID_AISLES = aisles(9, 6, 5)


def doors(edges):
    """Every other aisle, but none where a side meets a corner."""
    joints = [v % L for ab in FRONT.parts.values() for v in ab]
    return [s for k, s in enumerate(edges) if k % 2 and min(abs(s - v) for v in joints) > 0.5]


def part_of(s):
    s %= L
    return next(k for k, (a, b) in FRONT.parts.items() if a <= s <= b)


def paint(blocks, ring, front=False):
    """Each side has its colour. The corners go with the sides down below and with the ends higher up."""
    colours = {"near_left": "Red", "near_right": "Red", "far": "Orange", "left": "Green", "right": "Blue"}
    names = []
    for b in blocks:
        s = (b.side("a", 10) + b.side("b", 10)) / 2
        part = part_of(s)
        if part.startswith("corner"):
            if ring == 0:
                part = "near_left" if part[-2] == "n" else "far"
            elif ring == 1:
                part = "left" if part[-1] == "l" else "right"
            else:
                a, c = FRONT.parts[part]
                t = (s % L - a) / (c - a)
                far_end = part in ("corner_nl", "corner_fr")  # these run from a side to an end
                near_end = (1 - t if far_end else t) < LEAN
                part = ("left" if part[-1] == "l" else "right") if near_end else "near_left"
        names.append((f"Seats_{colours[part]}", part.startswith("near") and abs(FRONT.at(s, 0)[0]) < 46))
    # The front rows on the camera side are blue.
    return lambda j, i: "Seats_Blue" if front and names[j][1] and i < 3 else names[j][0]


def deep(front, under):
    return lambda k: front + (under - front) * k**1.2


DECK = 1.9


def deck(m: Mesh):
    """A broad deck lies where the first rows used to be. Behind the goals it has dark openings under it."""
    verge(m, FRONT)
    band(m, FRONT, *WHOLE, 0, -0.1, 0, DECK + 0.1, "Concrete_Light", shade=0.85)
    band(m, FRONT, *WHOLE, 0, DECK + 0.1, 0.2, DECK + 0.1, "Concrete_Light")
    band(m, FRONT, *WHOLE, 0.2, DECK, LOW_A[0].d, DECK, "Concrete_Light", shade=0.75)
    band(m, FRONT, *WHOLE, LOW_A[0].d, DECK, LOW_A[0].d, LOW_A[0].y, "Concrete_Ring", shade=0.8)
    for h in (0.5, 0.95):
        band(m, FRONT, *WHOLE, 0.1, DECK + h, 0.1, DECK + h + 0.07, "Rail")
    for end in ("left", "right"):
        a, b = FRONT.parts[end]
        band(m, FRONT, a, b, 0.2, DECK + 0.02, 2.0, DECK + 0.02, "Deck_Red")
        count = round((b - a) / 5)
        for k in range(count):
            t0, t1 = (a + (b - a) * (k + e) / count for e in (0.07, 0.93))
            band(m, FRONT, t0, t1, -0.03, 0.45, -0.03, 1.55, "Void")


# --------------------------------------------------------------------------
def rings(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    blocks = ringed(FRONT, LOW_AISLES, 0.6, SECTIONS)
    # A deck at the front, and the first ring in two flights.
    deck(m)
    tier(m, FRONT, LOW_A, blocks, crowd, seat=paint(blocks, 0, True), aisle="Aisle_Yellow", low=low, pitch=0.76)
    if low:
        underlay(m, FRONT, *WHOLE, LOW_A)
    d, y = back(LOW_A)
    top = LOW_B[0].y
    band(m, FRONT, *WHOLE, d, y, d, y + 0.4, "Concrete_Ring", shade=0.7)
    band(m, FRONT, *WHOLE, d, y + 0.4, LOW_B[0].d, y + 0.4, "Concrete_Ring", shade=0.72)
    band(m, FRONT, *WHOLE, LOW_B[0].d, y + 0.4, LOW_B[0].d, top, "Concrete_Ring", shade=0.75)
    ways = [Way(s, 1.2, 0, 3) for s in doors(LOW_AISLES)]
    tier(m, FRONT, LOW_B, blocks, crowd, seat=paint(blocks, 0), aisle="Aisle_Yellow", ways=ways, ao=deep(0.92, 0.5), low=low, pitch=0.78, row0=len(LOW_A))
    if low:
        underlay(m, FRONT, *WHOLE, LOW_B)
    for w in ways:
        way_in(m, FRONT, LOW_B, w, frame="Concrete_Light", shade=0.7)
    d, y = back(LOW_B)
    band(m, FRONT, *WHOLE, d, y, d + 1.0, y, "Concrete_Dark", shade=0.4)
    band(m, FRONT, *WHOLE, d + 1.0, y, d + 1.0, 17.2, "Void")

    # The second ring hangs over the first, with a plain front that fans hang their banners on.
    f = 14.6
    band(m, FRONT, *WHOLE, f + 0.1, 14.3, 23.0, 17.2, "Concrete_Dark", shade=0.4)
    band(m, FRONT, *WHOLE, 23.0, 17.2, d + 1.0, 17.2, "Concrete_Dark", shade=0.32)
    band(m, FRONT, *WHOLE, f, 14.2, f, 15.75, "Concrete_Tower")
    band(m, FRONT, *WHOLE, f, 15.75, f + 0.25, 15.75, "Concrete_Tower")
    band(m, FRONT, *WHOLE, f + 0.25, 15.75, f + 0.25, 14.7, "Concrete_Light", shade=0.75)
    band(m, FRONT, *WHOLE, f + 0.25, 14.7, MID_A[0].d, 14.7, "Concrete_Light", shade=0.7)
    band(m, FRONT, *WHOLE, f + 0.1, 16.15, f + 0.1, 16.22, "Rail")
    blocks = ringed(FRONT, MID_AISLES, 0.6, SECTIONS, lambda s: visitors(s, 1))
    tier(m, FRONT, MID_A, blocks, crowd, seat=paint(blocks, 1), aisle="Aisle_Yellow", index=1, low=low, pitch=0.82)
    if low:
        underlay(m, FRONT, *WHOLE, MID_A)
    d, y = back(MID_A)
    y += MID_A[-1].rise
    band(m, FRONT, *WHOLE, d, y, MID_B[0].d, y + 0.1, "Concrete_Ring", shade=0.8)
    band(m, FRONT, *WHOLE, MID_B[0].d, y + 0.1, MID_B[0].d, MID_B[0].y, "Concrete_Light", shade=0.85)
    ways = [Way(s, 1.25, 0, 2) for s in doors(MID_AISLES)]
    tier(m, FRONT, MID_B, blocks, crowd, seat=paint(blocks, 1), aisle="Aisle_Yellow", ways=ways, index=1, ao=deep(0.98, 0.72), low=low, pitch=0.84, row0=len(MID_A))
    if low:
        underlay(m, FRONT, *WHOLE, MID_B)
    for w in ways:
        way_in(m, FRONT, MID_B, w, frame="Concrete_Tower", shade=0.92)
    d, y = back(MID_B)
    band(m, FRONT, *WHOLE, d, y, 37.9, y, "Concrete_Ring", shade=0.6)
    band(m, FRONT, *WHOLE, 37.9, y, 37.9, 30.2, "Concrete_Ring", shade=0.7)
    band(m, FRONT, *WHOLE, 37.9, 30.2, 38.2, 30.2, "Concrete_Tower")


GAP = 0.088  # half the stretch of a corner that a tower takes up
END_L, END_R = 1 - LEAN, LEAN  # where the towers stand in the near corners, along the line
OPEN = (place("corner_fr", 1 - LEAN + GAP) - L, place("corner_fl", LEAN - GAP))  # the third ring, from its far right end to its far left end


def runs():
    """The three stretches of the third ring, cut up into blocks. A tower stands between each two."""
    w = FRONT.parts["near_left"][1]
    cut = lambda a, b, n: [a + (b - a) * k / n for k in range(n)]
    right = [*cut(OPEN[0], FRONT.parts["right"][0] - L, 2), *cut(FRONT.parts["right"][0] - L, FRONT.parts["right"][1] - L, 5)]
    right += [*cut(FRONT.parts["right"][1] - L, place("corner_nr", END_R - GAP) - L, 2), place("corner_nr", END_R - GAP) - L]
    near = [*cut(place("corner_nr", END_R + GAP) - L, -w, 3), *cut(-w, w, 7), *cut(w, place("corner_nl", END_L - GAP), 3), place("corner_nl", END_L - GAP)]
    left = [*cut(place("corner_nl", END_L + GAP), FRONT.parts["left"][0], 2), *cut(*FRONT.parts["left"], 5)]
    left += [*cut(FRONT.parts["left"][1], OPEN[1], 2), OPEN[1]]
    return right, near, left


def visitors(s, ring=2):
    """Visiting fans: the third ring behind the goal on the left. A big away crowd fills the second there too."""
    if ring == 1:
        return 0x20 if FRONT.parts["left"][0] < s < FRONT.parts["left"][1] else 0
    return 0x10 if place("corner_nl", END_L) < s <= OPEN[1] else 0


def third(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    for edges in runs():
        half = lambda s, d: 0.7 / FRONT.stretch(s, d)
        blocks = []
        for a, b in zip(edges[:-1], edges[1:]):
            lo = a if a == edges[0] else (lambda d, a=a: a + half(a, d))
            hi = b if b == edges[-1] else (lambda d, b=b: b - half(b - 1e-4, d))
            mid = (a + b) / 2
            blocks.append(Block(lo, hi, int((mid % L) / L * SECTIONS), visitors(mid)))
        for rows, index, dim in ((TOP_A, 2, 0.8), (TOP_B, 2, 0.62)):
            tier(m, FRONT, rows, blocks, crowd, seat=paint(blocks, 2), aisle="Aisle_Yellow", index=index, ao=deep(dim + 0.08, dim - 0.06), low=low, pitch=0.9, row0=0 if rows is TOP_A else len(TOP_A))
            if low:
                underlay(m, FRONT, edges[0], edges[-1], rows)
            for s in (edges[0], edges[-1]):
                flank(m, FRONT, rows, s, "Concrete_Ring", y0=lambda d, r=rows: r[0].y - 1.6 + (d - r[0].d) * 0.8, parapet=0.95, shade=0.75, every=4)
    a, b = OPEN
    run = lambda d0, y0, d1, y1, mat, shade=1.0: band(m, FRONT, a, b, d0, y0, d1, y1, mat, shade=shade)
    # Front walkway, the hollow beam that the ring rides on, and the rim at the back.
    run(38.25, 30.1, 38.25, 31.6, "Concrete_Tower")
    run(38.25, 31.6, 38.5, 31.6, "Concrete_Tower")
    run(38.5, 31.6, 38.5, 30.5, "Concrete_Ring", 0.7)
    run(38.5, 30.5, 40.85, 30.5, "Concrete_Ring", 0.7)
    run(40.85, 30.5, 40.85, 33.0, "Concrete_Tower", 0.85)
    run(38.4, 31.95, 38.4, 32.05, "Rail")
    d, y = back(TOP_A)
    run(d, y, d, 39.1, "Concrete_Ring", 0.6)
    run(d, 39.1, 50.1, 39.1, "Concrete_Ring", 0.6)
    run(50.1, 39.1, 50.1, 40.8, "Concrete_Tower", 0.7)
    d, y = back(TOP_B)
    run(d, y, 58.7, y, "Concrete_Ring", 0.45)
    run(58.7, y, 58.7, 49.0, "Concrete_Ring", 0.55)
    run(58.7, 49.0, 59.1, 49.0, "Concrete_Tower")
    run(59.1, 49.0, 59.1, 46.5, "Concrete_Tower", 0.98)
    # Below: the soffits, the beam's three faces, and fins under the last rows.
    run(38.25, 30.1, 41.0, 29.8, "Concrete_Ring", 0.55)
    run(41.0, 29.8, 47.7, 36.0, "Concrete_Ring", 0.5)
    run(47.7, 33.3, 47.7, 39.0, "Concrete_Tower", 0.7)
    run(47.7, 33.3, 52.5, 33.3, "Concrete_Ring", 0.55)
    run(52.5, 33.3, 52.5, 39.4, "Concrete_Tower")
    run(52.5, 39.4, 54.8, 43.2, "Concrete_Ring", 0.5)
    run(54.8, 43.2, 59.1, 46.5, "Concrete_Ring", 0.58)
    count = 60 if low else 156
    for k in range(count + 1):
        # Fins, the same distance apart where they are seen: far out, not along the front.
        s = fin(k / count)
        p = lambda d, y: (*FRONT.at(s, d),) and (float(FRONT.at(s, d)[0]), y, float(FRONT.at(s, d)[1]))
        m.polygon("Concrete_Tower", [p(52.5, 39.4), p(53.3, 39.4), p(56.0, 43.0), p(59.1, 45.6), p(59.1, 46.5), p(54.8, 43.2)], shade=0.92)
    # Bare concrete slopes behind the two towers that stand in the middle of the ring.
    for t0, name in ((END_R, "corner_nr"), (END_L, "corner_nl")):
        s0, s1 = place(name, t0 - GAP), place(name, t0 + GAP)
        for d0, y0, d1, y1 in ((40.85, 33.0, 47.7, 38.5), (50.1, 40.8, 57.0, 47.0)):
            band(m, FRONT, s0, s1, d0, y0, d1, y1, "Concrete_Ring", shade=0.55)


FAR_LINE = None


def fin(t):
    """The place along the front whose line comes out `t` of the way round the rim of the third ring."""
    global FAR_LINE
    if FAR_LINE is None:
        s = np.linspace(*OPEN, 600)
        p = np.array([FRONT.at(v, 57.4) for v in s])
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
        FAR_LINE = s, run / run[-1]
    return float(np.interp(t, FAR_LINE[1], FAR_LINE[0]))


def canopy(m: Mesh, low: bool):
    """Small arches in a row over the back of the second ring, on the side that has no third one."""
    m.at("Bowl_Structure")
    a, b = place("corner_fl", LEAN + 0.02), place("corner_fr", 1 - LEAN - 0.02)
    s = np.linspace(a, b, 400)
    p = np.array([FRONT.at(v, 35) for v in s])
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    count = round(run[-1] / 5.4)
    at = [float(np.interp(k / count * run[-1], run, s)) for k in range(count + 1)]
    n = 3 if low else 5
    for s0, s1 in zip(at[:-1], at[1:]):
        rows = []
        for d, y in ((31.2, 32.9), (39.6, 31.6)):
            t = np.linspace(0, math.pi, n + 1)
            rows.append([(*FRONT.at(s0 + (s1 - s0) * (1 - math.cos(v)) / 2, d), y + 1.25 * math.sin(v)) for v in t])
        m.grid("Arch_Sheet", [[(x, y, z) for x, z, y in r] for r in rows], shade=[[0.7, *[1.0] * (n - 1), 0.7]] * 2, smooth=True)
        foot, head = FRONT.at(s0, 37.7), FRONT.at(s0, 31.4)
        m.beam("Girder_Red", (foot[0], 30.2, foot[1]), (head[0], 32.75, head[1]), 0.13, 3)
        if not low:
            tail = FRONT.at(s0, 39.6)
            m.beam("Frame_Dark", (head[0], 32.8, head[1]), (tail[0], 31.5, tail[1]), 0.1, 3)


# --------------------------------------------------------------------------
STOREY = 3.24
RISE = 10  # storeys that a ramp climbs in one lap


def ramps(m: Mesh, low: bool):
    """The outer walls: long ramps that climb round the second ring one above the other."""
    m.at("Bowl_Structure")
    band(m, FRONT, *WHOLE, 31.8, -0.1, 31.8, 20.0, "Concrete_Dark", shade=0.45)
    # Curved brackets hold the second ring up over the last ramp.
    band(m, FRONT, *WHOLE, 31.8, 20.0, 32.8, 24.6, "Concrete_Ring", shade=0.55)
    band(m, FRONT, *WHOLE, 32.8, 24.6, 38.2, 28.0, "Concrete_Ring", shade=0.62)
    band(m, FRONT, *WHOLE, 38.2, 28.0, 38.2, 30.2, "Concrete_Tower", shade=0.95)
    s = np.linspace(0, L, 400)
    p = np.array([FRONT.at(v, 35.1) for v in s])
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    n = 60 if low else 112
    at = [float(np.interp(k / n * run[-1], run, s)) for k in range(n + 1)]
    out, back_ = [FRONT.at(v, 35.1) for v in at], [FRONT.at(v, 31.8) for v in at]
    walls, floors = [], []
    for k in range(-RISE, 7):
        lift = [(k + RISE * j / n) * STOREY for j in range(n + 1)]
        for j in range(n):
            y0, y1 = lift[j], lift[j + 1]
            if y0 < 0 or y1 > 20.4:
                continue
            a, b, c, d = out[j], out[j + 1], back_[j + 1], back_[j]
            walls.append([(a[0], y0 - 0.35, a[1]), (b[0], y1 - 0.35, b[1]), (b[0], y1 + 1.15, b[1]), (a[0], y0 + 1.15, a[1])])
            if not low:
                floors.append([(a[0], y0 - 0.35, a[1]), (b[0], y1 - 0.35, b[1]), (c[0], y1 - 0.35, c[1]), (d[0], y0 - 0.35, d[1])])
    flat = lambda q: [[(0, 0.2), (0.9, 0.2), (0.9, 0), (0, 0)]] * len(q)
    m.quads("Concrete_Ring", walls, flat(walls), 1.0)
    if floors:
        m.quads("Concrete_Ring", floors, flat(floors), 0.42)


def spiral(m: Mesh, x, z, r, core, top, low, step=2.55):
    """A round tower with a ramp that winds up it like stacked hoops."""
    sides = 10 if low else 14
    t = np.linspace(0, 2 * math.pi, sides + 1)
    circle = lambda rad, y: np.stack([x + np.cos(t) * rad, np.broadcast_to(y, len(t)), z + np.sin(t) * rad], 1)
    m.grid("Concrete_Dark", [circle(core, -0.1), circle(core, top)], shade=0.62, smooth=True)
    turns = int((top - 1.6) / step)
    for k in range(turns):
        y = 1.0 + (k + t / (2 * math.pi)) * step
        m.grid("Concrete_Tower", [circle(r, y), circle(r, y + 1.3)], smooth=True)
        if not low:
            m.grid("Concrete_Ring", [circle(core, y), circle(r, y)], shade=0.5)
    m.cone("Concrete_Tower", (x, z), r * 0.84, r * 0.84, top - 1.0, top, sides)


def towers(m: Mesh, low: bool):
    m.at(bundle.OUTWORKS)
    for x in (-53.0, 0.0, 53.0):
        spiral(m, x, 42.2 + 52.7, 8.15, 5.0, 33.3, low)
    for x in (-1, 1):
        for z in (26.0, -28.5):
            spiral(m, x * (60.2 + 52.7), z, 8.15, 5.0, 33.3, low)
    for sx in (-1, 1):
        for sz in (-1, 1):
            x, z = sx * TOWER[0], sz * TOWER[1]
            m.at(bundle.OUTWORKS)
            spiral(m, x, z, RAMP_R, 5.4, 32.0, low)
            # The drum goes on up through the third ring and the roof. It is open on top.
            m.at("Bowl_Structure")
            sides = 14 if low else 24
            m.cone("Concrete_Tower", (x, z), DRUM_R, DRUM_R, 27.0, 42.5, sides, shade=0.95)
            m.cone("Drum_Holes", (x, z), DRUM_R, DRUM_R, 42.5, 52.1, sides)
            m.cone("Concrete_Tower", (x, z), DRUM_R, DRUM_R, 52.1, 68.0, sides)
            m.cone("Concrete_Ring", (x, z), DRUM_R, DRUM_R - 0.5, 68.0, 68.0, sides)
            m.cone("Concrete_Ring", (x, z), DRUM_R - 0.5, DRUM_R - 0.5, 68.0, 65.4, sides, shade=0.7)
            m.disc("Concrete_Dark", (x, z), DRUM_R - 0.5, 65.4, 14, shade=0.8)
            for k in range(3):
                a = k * 2 * math.pi / 3 + 0.4
                m.beam("Girder_Red", (x + math.cos(a) * 4.2, 65.4, z + math.sin(a) * 4.2), (x, 69.6, z), 0.3, 4)


# --------------------------------------------------------------------------
OPEN_X, OPEN_Z = 53.0, 35.0  # half the opening over the pitch
EDGE_X, EDGE_W, EDGE_E = 123.0, 105.0, 77.0  # how far the roof goes: at the ends, on the camera side, on the far side
SHEET_Y = 56.0
UNDER_Y = 52.8
LINES_X = (-53.0, -18.0, 18.0, 53.0)
LINES_Z = (-35.0, 0.0, 35.0)
BAY = 4.4


def side_of(name):
    """What a roof side needs: a point from (along, out), how far it goes, and its half width at the opening."""
    if name in ("Near", "Far"):
        sz = 1 if name == "Near" else -1
        return (lambda u, v, y: (u, y, sz * v)), OPEN_Z, EDGE_W if sz > 0 else EDGE_E, OPEN_X
    sx = 1 if name == "Right" else -1
    return (lambda u, v, y: (sx * v, y, u)), OPEN_X, EDGE_X, OPEN_Z


def reach(name, u):
    """How far out the sheets of a side start, `u` metres along it. They meet in mitres, as far as the big girder."""
    _, inner, _, half = side_of(name)
    return min(inner + max(0.0, abs(u) - half), TOWER[1] if name in ("Near", "Far") else TOWER[0])


def width(name):
    """How far a side goes each way: up to the towers. The corners outside them are open to the sky."""
    return TOWER[0] - 1.0 if name in ("Near", "Far") else TOWER[1] - 1.0


def roof(m: Mesh, low: bool):
    for name in bundle.ROOFS:
        m.at(f"Cutaway_{name}_Roof")
        p, inner, edge, half = side_of(name)
        lo, hi = -width(name), width(name)
        # Half-round sheets side by side, all at right angles to the edge of the roof.
        count = round((hi - lo) / BAY)
        seg = 2 if low else 4
        us = [lo + (hi - lo) * (k + e / seg) / count for k in range(count) for e in range(seg)] + [hi]
        arch = [SHEET_Y + 1.25 * math.sin(math.pi * e / seg) for _ in range(count) for e in range(seg)] + [SHEET_Y]
        tone = [0.74 + 0.26 * math.sin(math.pi * e / seg) for _ in range(count) for e in range(seg)] + [0.74]
        near_, far_ = [], []
        for u, y in zip(us, arch):
            near_.append(p(u, reach(name, u), y))
            far_.append(p(u, edge, y))
        uv = [[((u - lo) / (hi - lo) * count, 0) for u in us], [((u - lo) / (hi - lo) * count, (edge - reach(name, u)) / 8) for u in us]]
        m.grid("Roof_Sheet", [near_, far_], uv=uv, shade=[tone, tone])
        under = [[(x, y - 0.12, z) for x, y, z in edge_] for edge_ in (near_, far_)]
        m.grid("Roof_Lining", under, uv=uv, shade=[tone, tone])
        frame(m, name, lo, hi, count, low)
        girders(m, name, low)
        lamps(m, name, low)
        if name in ("Near", "Far"):
            hang(m, name, low)


def frame(m: Mesh, name, lo, hi, count, low):
    """The dark lattice under the sheets."""
    p, inner, edge, half = side_of(name)
    step = 4 if low else 2
    for k in range(step // 2, count, step):
        u = lo + (hi - lo) * k / count
        a, b = reach(name, u), edge - 0.4
        if b - a < 3:
            continue
        m.beam("Frame_Dark", p(u, a, UNDER_Y), p(u, b, UNDER_Y + 0.6), 0.13, 3)
        if low:
            continue
        n = max(1, round((b - a) / 5.6))
        for i in range(n):
            v0, v1, mid = a + (b - a) * i / n, a + (b - a) * (i + 1) / n, a + (b - a) * (i + 0.5) / n
            m.beam("Frame_Dark", p(u, v0, UNDER_Y), p(u, mid, SHEET_Y - 0.2), 0.075, 3)
            m.beam("Frame_Dark", p(u, mid, SHEET_Y - 0.2), p(u, v1, UNDER_Y), 0.075, 3)
    # Bars the other way, and an edge all along.
    steps = 3 if low else 7
    for i in range(steps + 1):
        v = inner + (edge - 0.4 - inner) * i / steps
        w0, w1 = max(lo, -(half + v - inner)), min(hi, half + v - inner)
        m.beam("Frame_Dark", p(w0, v, UNDER_Y), p(w1, v, UNDER_Y), 0.13, 3)
        if i in (0, steps):
            m.beam("Frame_Dark", p(w0, v, SHEET_Y - 0.1), p(w1, v, SHEET_Y - 0.1), 0.18, 3)
            if not low:
                n = round((w1 - w0) / 5.2)
                for j in range(n):
                    a, b, c = (w0 + (w1 - w0) * (j + e) / n for e in (0, 0.5, 1))
                    m.beam("Frame_Dark", p(a, v, UNDER_Y), p(b, v, SHEET_Y - 0.1), 0.08, 3)
                    m.beam("Frame_Dark", p(b, v, SHEET_Y - 0.1), p(c, v, UNDER_Y), 0.08, 3)


BEAM_Y, BEAM_H = 57.9, 7.4
SMALL_H = 5.8


def girders(m: Mesh, name, low):
    """The big red girder over this side, the trusses that cross it, and the bracing between them."""
    p, inner, edge, half = side_of(name)
    sideways = name in ("Near", "Far")
    line, stop = (TOWER[1], TOWER[0]) if sideways else (TOWER[0], TOWER[1])
    across = np.array([0, 0, 1.0]) if sideways else np.array([1.0, 0, 0])
    face = DRUM_R - 0.3
    lattice(m, "Girder_Red", p(-stop + face, line, BEAM_Y), p(stop - face, line, BEAM_Y), BEAM_H, wide=4.0, bays=14 if low else 26, r=0.55, web=0.3, sides=4, across=across)
    if not low:
        # Flat plates on top, with slots between them.
        for e in (-1.35, 0, 1.35):
            m.quad("Girder_Red", p(-stop + face, line + e - 0.45, BEAM_Y + BEAM_H + 0.56), p(stop - face, line + e - 0.45, BEAM_Y + BEAM_H + 0.56), p(stop - face, line + e + 0.45, BEAM_Y + BEAM_H + 0.56), p(-stop + face, line + e + 0.45, BEAM_Y + BEAM_H + 0.56))
    # Its ends stick out past the towers as solid boxes: past both ends, and on the camera side.
    if sideways:
        tips = [(sx, 0) for sx in (-1, 1)]
        for sx, _ in tips:
            arm(m, lambda u, w, y, sx=sx: (sx * (TOWER[0] + u), y, (1 if name == "Near" else -1) * TOWER[1] + w), 38.0, low)
    else:
        sx = 1 if name == "Right" else -1
        arm(m, lambda u, w, y: (sx * TOWER[0] + w, y, TOWER[1] + u), 41.0, low)
    small = dict(r=0.34, web=0.19, sides=4)
    bays = lambda a, b: max(2, round(abs(b - a) / (12 if low else 5.8)))
    lines = LINES_X if sideways else LINES_Z
    for u in lines:
        # Out over the stands as far as the roof goes. On the far side the trusses stop short behind the girder.
        end = edge - 1.5 if name != "Far" else line + 2.0
        lattice(m, "Girder_Red", p(u, inner, BEAM_Y + 0.6), p(u, end, BEAM_Y + 0.6), SMALL_H, bays=bays(inner, end), **small)
        if name == "Far":
            foot = p(u, line + 5.6, SHEET_Y + 0.4)
            m.beam("Girder_Red", p(u, line + 2.0, BEAM_Y + SMALL_H + 0.6), foot, 0.24, 4)
            m.beam("Girder_Red", p(u, line + 2.0, BEAM_Y + 0.6), foot, 0.24, 4)
    # Along the edge of the opening.
    lattice(m, "Girder_Red", p(-half, inner, BEAM_Y - 0.4), p(half, inner, BEAM_Y - 0.4), SMALL_H + 1.0, bays=bays(-half, half), **small)
    # Crossed bars between the trusses, and one long bar over the outer part.
    y = BEAM_Y + SMALL_H + 0.4
    cuts = [-TOWER[0], *LINES_X, TOWER[0]] if sideways else [*LINES_Z]
    for u0, u1 in zip(cuts[:-1], cuts[1:]):
        for a, b in ((u0, u1), (u1, u0)):
            m.beam("Girder_Red", p(a, inner, y), p(b, line, y), 0.24, 3)
    if name != "Far":
        out, w = (line + edge) / 2, width(name)
        m.beam("Girder_Red", p(-w, out, BEAM_Y + 1.4), p(w, out, BEAM_Y + 1.4), 0.22, 4)


def arm(m: Mesh, p, length, low):
    """The end of a big girder: open lattice by the tower, then a box whose end slopes outwards."""
    y0, y1, w = BEAM_Y, BEAM_Y + BEAM_H, 2.0
    open_ = 17.0
    for e in (-w, w):
        for y in (y0, y1):
            m.beam("Girder_Red", p(DRUM_R - 0.3, e, y), p(open_, e, y), 0.55, 4)
        m.beam("Girder_Red", p(DRUM_R, e, y0), p(open_, e, y1), 0.24, 4)
        m.beam("Girder_Red", p(DRUM_R + 0.5, e, y0), p(DRUM_R + 0.5, e, y1), 0.24, 4)
    low_tip, high_tip = length - 7.0, length
    rise = 0.9
    corners = lambda e: [p(open_, e, y0), p(low_tip, e, y0 + rise), p(high_tip, e, y1 + rise), p(open_, e, y1)]
    a, b = corners(-w), corners(w)
    m.quad("Girder_Box", *a)
    m.quad("Girder_Box", *b)
    for i in range(4):
        j = (i + 1) % 4
        m.quad("Girder_Box", a[i], a[j], b[j], b[i], shade=0.8 if i == 0 else 1.0)


def lamps(m: Mesh, name, low):
    """Floodlights in lines under the lattice, more of them towards the corners."""
    p, inner, edge, half = side_of(name)
    for v, w in ((inner + 2.4, half - 2), (inner + 22.0, half + 14)):
        count = round(w * 2 / (5.2 if low else 2.6))
        for k in range(count):
            u = -w + (k + 0.5) * 2 * w / count
            if not low and v > inner + 10 and abs(u) < 30 and k % 3:
                continue
            e = 1.0 if low else 0.6
            q = lambda s, h, o: p(u + s * e, v + o, UNDER_Y - 0.9 + h)
            m.quad("Floodlight_Emissive", q(-1, 0, 0), q(1, 0, 0), q(1, 0.7, -0.55), q(-1, 0.7, -0.55))


def hang(m: Mesh, name, low):
    """A big screen under each long side, and clusters of loudspeakers on cables."""
    sz = 1 if name == "Near" else -1
    x0, half, y0, z = (4.0, 7.2, 41.4, -73.6) if sz < 0 else (0.0, 6.4, 45.2, 70.0)
    y1 = y0 + half
    d = 0.9 * sz
    m.box("Frame_Dark", (x0 - half - 0.35, y0 - 0.35, min(z + 0.06 * sz, z + d)), (x0 + half + 0.35, y1 + 0.35, max(z + 0.06 * sz, z + d)), shade=0.8)
    for e in (-0.8, -0.3, 0.3, 0.8):
        m.beam("Frame_Dark", (x0 + e * half, y1, z + d / 2), (x0 + e * half, UNDER_Y, z + d / 2), 0.12, 3)
    e = -sz  # which way along x its left edge lies, seen from the pitch
    q = [(x0 - half * e, y0, z), (x0 + half * e, y0, z), (x0 + half * e, y1, z), (x0 - half * e, y1, z)]
    if sz > 0:
        q = [(x0 + half, y0, z), (x0 - half, y0, z), (x0 - half, y1, z), (x0 + half, y1, z)]
    else:
        q = [(x0 - half, y0, z), (x0 + half, y0, z), (x0 + half, y1, z), (x0 - half, y1, z)]
    screen(m, "NW" if sz > 0 else "SE", *q)
    for x in (-34.0, 0.0, 34.0):
        for k in range(1 if low else 4):
            m.box("Concrete_Light", (x - 0.6, 45.6 + k * 0.95, sz * 31.5 - 0.5), (x + 0.6, 46.4 + k * 0.95, sz * 31.5 + 0.5), shade=0.8)
        m.beam("Frame_Dark", (x, 49.0, sz * 31.5), (x, BEAM_Y, sz * OPEN_Z), 0.06, 3)


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    """Tarmac with round canopies over the turnstiles, car parks, the racecourse's stables, flats and trees."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1926)
    y = -0.12
    count = 48
    turn = np.linspace(0, 2 * math.pi, count + 1)
    box = lambda hx, hz: np.stack([hx * np.sign(np.cos(turn)) * abs(np.cos(turn)) ** 0.55, hz * np.sign(np.sin(turn)) * abs(np.sin(turn)) ** 0.55], 1)
    inner = box(88.0, 70.0)
    apron(m, "Asphalt", [inner, box(172, 152)], y)
    apron(m, "Car_Park", [box(172, 152), box(250, 226)], y - 0.02)
    apron(m, "Grass_Park", [box(250, 226), box(340, 310)], y - 0.05, shade=0.85)
    m.slab("Grass_Park", [(-250, -300), (250, -300), (250, -176), (-250, -176)], y + 0.06)
    # Round white canopies on one leg each.
    spots = [(x, 128.0) for x in (-78, -47, -16, 16, 47, 78)] + [(sx * 148.0, z) for sx in (-1, 1) for z in (-44, -13, 18, 49, 80)]
    for x, z in spots:
        m.cone("Concrete_Tower", (x, z), 0.6, 0.6, y, 5.0, 8, shade=0.8)
        m.cone("Concrete_Ring", (x, z), 1.2, 7.4, 4.8, 5.9, 14 if low else 22, shade=0.6)
        m.cone("Concrete_Tower", (x, z), 7.4, 7.4, 5.9, 6.5, 14 if low else 22)
        m.disc("Concrete_Tower", (x, z), 7.4, 6.5, 14 if low else 22)
    # The fence round the ground.
    fence = box(140, 119)
    m.wall("Fence", fence[fence[:, 1] > -60], y, y + 2.6, shade=0.6)
    # Low stables with red roofs on the far side.
    for k in range(5 if low else 9):
        x = -128 + k * (64 if low else 32)
        m.block("Flats_Pale", [(x - 13, -142), (x + 13, -142), (x + 13, -130), (x - 13, -130)], y, y + 4.6, drop="yY")
        m.quad("Roof_Tiles", (x - 14, y + 4.4, -129), (x + 14, y + 4.4, -129), (x + 14, y + 8, -136), (x - 14, y + 8, -136))
        m.quad("Roof_Tiles", (x + 14, y + 4.4, -143), (x - 14, y + 4.4, -143), (x - 14, y + 8, -136), (x + 14, y + 8, -136), shade=0.85)
    for k in range(14 if low else 34):
        a = rng.uniform(0.15, math.pi - 0.15) if k % 3 else rng.uniform(-0.3, 0.3) + (math.pi if k % 2 else 0)
        r = rng.uniform(270, 325)
        x, z = math.cos(a) * r, math.sin(a) * r * 0.92
        flats(m, ("Flats_Pale", "Flats_Brick")[k % 2], "Roof_Tiles", x, z, 34, 13, y, rng.uniform(14, 34), a + math.pi / 2, rng.uniform(0.85, 1))
    for k in range(28 if low else 84):
        a, r = rng.uniform(0, 2 * math.pi), rng.uniform(196, 262)
        x, z = math.cos(a) * r, math.sin(a) * r * 0.9
        m.tree(x, z, y, rng.uniform(6, 12), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-52.0, -39.9), (52.0, -39.9)])
    pitch_boards(m, "Right", [(58.4, -34.0), (58.4, 34.0)])
    pitch_boards(m, "Left", [(-58.4, 34.0), (-58.4, -34.0)])
    pitch_boards(m, "Near", [(48.0, 40.9), (17.5, 40.9)])
    pitch_boards(m, "Near_Left", [(-17.5, 40.9), (-48.0, 40.9)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    rings(m, crowd, low)
    third(m, crowd, low)
    canopy(m, low)
    ramps(m, low)
    towers(m, low)
    roof(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "San Siro",
    "aliases": ["Stadio Giuseppe Meazza", "Giuseppe Meazza", "Stadio San Siro", "Giuseppe Meazza Stadium", "San Siro Stadium"],
    "clearance": {"clearance_x": 5.9, "clearance_z": 5.9},
    "capacity": 75817,
    "nameless": True,
    "under_roof": {"Near": ["Hook_Scoreboard_NW"], "Far": ["Hook_Scoreboard_SE"]},
    "cameras": {
        "stadium_pan": {"orbit_radius": 46.0, "height_y": 27.0, "target_y": 25.0, "start_angle_deg": 58.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [42.0, 2.8, -2.0], "aim": [72.0, 6.2, -4.0]},
        "crowd_away": {"pos": [-20.0, 6.0, 2.0], "aim": [-108.0, 38.0, -8.0]},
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
        {"material": "Roof_Lining", "day": 0.3, "night": 0.02},
    ],
    "no_shadow_cast": ["Roof_Sheet", "Arch_Sheet", "Frame_Dark", "Rail", "Fence", "Floodlight_Emissive", bundle.SITE],
    "estate": {"hide": [bundle.SITE]},
    "floodlights": [[-40.0, 51.0, -40.0], [40.0, 51.0, -40.0], [-40.0, 51.0, 40.0], [40.0, 51.0, 40.0]],
}


def drum_holes() -> Image.Image:
    """Three rows of round holes in smooth concrete."""
    v = np.array(textures.concrete().resize((384, 256)).convert("L"))
    im = Image.fromarray(v)
    d = ImageDraw.Draw(im)
    for r, y in enumerate((44, 120, 196)):
        for c in range(6):
            x = c * 64 + 32
            d.ellipse((x - 15, y - 15, x + 15, y + 15), fill=44)
            d.arc((x - 15, y - 15, x + 15, y + 15), 200, 340, fill=20, width=4)
    return im.convert("RGB")


def sheet() -> Image.Image:
    """One half-round roof sheet with a joint every couple of metres."""
    v = 0.9 + (textures.noise((128, 64), 3, 26) - 0.5) * 0.16
    v[::32] *= 0.82
    v[:, :3] *= 0.7
    v[:, -3:] *= 0.7
    return textures.grey(v)


def bays() -> Image.Image:
    """Two rows of parking bays and the lane between them, with a few cars."""
    rng = np.random.default_rng(12)
    im = np.repeat((0.8 + textures.noise((256, 256), 6, 12) * 0.2)[..., None], 3, 2)
    for y0 in (20, 180):
        for x in range(0, 256, 32):
            im[y0 : y0 + 56, x : x + 2] = 1.5
            if rng.random() < 0.35:
                im[y0 + 6 : y0 + 50, x + 7 : x + 27] = rng.choice([[1.7, 1.7, 1.7], [0.5, 0.5, 0.55], [1.2, 1.25, 1.3], [1.4, 0.4, 0.4], [0.4, 0.6, 1.2]])
                im[y0 + 16 : y0 + 24, x + 9 : x + 25] = 0.35
    return Image.fromarray(np.clip(im * 150, 0, 255).astype("u1"))


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "drum_holes": drum_holes(),
        "sheet": sheet(),
        "bays": bays(),
        "flats_front": textures.windows(4, 4, wall=(236, 236, 236), pane=(72, 80, 88), frame=(206, 206, 206)),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="san-siro", half=(52.5, 34.0), meta=META, played=[(105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
