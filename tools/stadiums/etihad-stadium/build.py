#!/usr/bin/env python3
"""Builds the Etihad Stadium bundle: `python3 tools/stadiums/etihad-stadium/build.py`.

One bowl of two tiers, third tiers on both sides and both ends, and a roof hung
from twelve masts. Measured from map outlines and from photos used only to look
at, as the ground stands since its north end was rebuilt in 2026. The far side of
the TV picture is the East Stand, the left end is north, the right end is south,
and the cameras sit in the Colin Bell Stand to the west.

The pitch lies six metres below the streets outside.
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
    Ring,
    Straight,
    Way,
    band,
    flank,
    lettering,
    pitch_boards,
    rake,
    screen,
    tier,
    way_in,
)

MATERIALS = {
    **COMMON,
    "Paving": {**COMMON["Paving"], "colour": "#96928d"},
    "Seats_Sky": {**SEATED, "colour": "#2f8fe0"},
    "Seats_Navy": {**SEATED, "colour": "#1b2b4c"},
    "Seats_Letters": {"rough": 0.5, "colour": "#eef2f5", "alpha": 0.0, "uv": True},
    "Aisle_Yellow": {"map": "aisle_steps", "rough": 0.85, "colour": "#f0c98a", "tile": 1.0},
    "Paint_Yellow": {"rough": 0.75, "colour": "#c4a87c"},
    "Fascia_Ribbon": {"rough": 0.35, "colour": "#16233a", "glow": "#1d6fb8"},
    "Fascia_Sky": {"rough": 0.45, "colour": "#7cc4ee", "glow": "#2f86bd"},
    "Glass_Band": {"map": "framed_panels", "rough": 0.35, "colour": "#c2cbd1", "tile": (6.0, 5.0)},
    "Glass_Curtain": {"map": "curtain_wall", "rough": 0.12, "metal": 0.2, "colour": "#c9d3da", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (9.0, 7.0)},
    "Glass_Green": {"map": "curtain_wall", "rough": 0.12, "metal": 0.2, "colour": "#9fc4b4", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (9.0, 9.0)},
    "Cladding_Silver": {"map": "ribbed", "rough": 0.42, "metal": 0.45, "colour": "#c3c8cc", "tile": 6.0},
    "Cladding_Louvre": {"map": "louvres", "rough": 0.5, "metal": 0.4, "colour": "#59626b", "tile": 3.2},
    "Panel_Sky": {"rough": 0.6, "colour": "#58b4e6"},
    "Panel_Navy": {"rough": 0.6, "colour": "#1a2f55"},
    "Roof_Grey": {"map": "ribbed", "rough": 0.55, "metal": 0.3, "colour": "#a3a8ac", "tile": 4.0},
    "Roof_White": {"map": "ribbed", "rough": 0.5, "metal": 0.2, "colour": "#e4e8ec", "tile": 4.0},
    "Roof_Under": {"map": "ribbed", "rough": 0.85, "metal": 0.05, "colour": "#4a4d51", "tile": 3.0},
    "Roof_Polycarb": {"map": "framed_panels", "rough": 0.3, "colour": "#eef3f5", "alpha": 0.58, "tile": 4.4},
    "Roof_Polycarb_Dark": {"map": "framed_panels", "rough": 0.3, "colour": "#66727b", "alpha": 0.82, "tile": 4.4},
    "Mast": {"rough": 0.45, "metal": 0.25, "colour": "#cfd2d3"},
    "Cable": {"rough": 0.5, "metal": 0.3, "colour": "#b9bec3"},
    "Ramp_Light": {"rough": 0.4, "colour": "#4fb6ec", "glow": "#38a8ea"},
    "Hotel_Front": {"map": "hotel_front", "rough": 0.5, "metal": 0.05, "tile": (14.0, 13.6)},
    "Roof_Deck": {"map": "tarmac", "rough": 0.95, "colour": "#a58b74", "tile": 12.0},
    "Teal_Roof": {"map": "ribbed", "rough": 0.55, "metal": 0.15, "colour": "#58b8b0", "tile": 6.0},
    "House_Brick": {"map": "house_front", "rough": 0.92, "tile": (5.2, 5.6)},
    "House_Slate": {"map": "slates", "rough": 0.85, "colour": "#75747a", "tile": 4.0},
    "Sign_Plate": {"rough": 0.5, "colour": "#20262e", "uv": True},
}

STREET = 6.0
Y0 = 1.0
HALF_X, HALF_Z, CORNER = 60.5, 42.0, 13.0  # the front row
BEND = 5  # straight pieces in each corner


def front_line() -> Ring:
    """Round the pitch from the tunnel: near side leftwards, north end, far side, south end."""
    p, n = [], []
    cx, cz = HALF_X - CORNER, HALF_Z - CORNER
    # Bends meet their straights at half an angle, so the pieces keep an even width.
    for ox, oz, start in ((-cx, cz, 90), (-cx, -cz, 180), (cx, -cz, 270), (cx, cz, 0)):
        for k in range(BEND + 1):
            t = math.radians(start + 90 * k / BEND)
            out = np.array([math.cos(t), math.sin(t)])
            p.append(np.array([ox, oz]) + out * CORNER)
            n.append(out)
    # Start and finish at the tunnel.
    mid = (np.array([0.0, HALF_Z]), np.array([0.0, 1.0]))
    return Ring([mid[0], *p, mid[0]], [mid[1], *n, mid[1]])


BOWL = front_line()
FAR = Straight((0, -HALF_Z), (1, 0), (0, -1))
NEAR = Straight((0, HALF_Z), (-1, 0), (0, 1))
NORTH = Straight((-HALF_X, 0), (0, -1), (-1, 0))
SOUTH = Straight((HALF_X, 0), (0, 1), (1, 0))


def aisles() -> list[float]:
    """Where the bowl's aisles cross the front line. The first block sits over the tunnel."""
    side = 2 * (HALF_X - CORNER)
    arc = CORNER * math.pi / 2
    end = 2 * (HALF_Z - CORNER)
    half = side / 2
    sides, ends = [5.9, 17.7, 29.5, 41.3], [-23.2, -11.6, 0, 11.6, 23.2]
    out = list(sides)
    at = half + arc  # start of the north end
    turn = at + end / 2 + ends[0] - sides[-1]
    out += [sides[-1] + turn / 3, sides[-1] + turn * 2 / 3]
    out += [at + end / 2 + e for e in ends]
    at += end + arc  # start of the far side
    out += [out[-1] + turn / 3, out[-1] + turn * 2 / 3]
    out += [at + half + e for e in (-41.3, -29.5, -17.7, -5.9, 5.9, 17.7, 29.5, 41.3)]
    at += side + arc  # start of the south end
    out += [out[-1] + turn / 3, out[-1] + turn * 2 / 3]
    out += [at + end / 2 + e for e in ends]
    out += [out[-1] + turn / 3, out[-1] + turn * 2 / 3]
    out += [BOWL.length - s for s in reversed(sides)]
    return out


AISLES = aisles()
SECTIONS = len(AISLES)


def deep(front: float, under: float):
    return lambda k: front + (under - front) * k**1.2


def p3(front, s, d, y):
    x, z = front.at(s, d)
    return (float(x), float(y), float(z))


LOWER = rake(20, 0.82, Y0, 0.26, 0.38)
UPPER = rake(14, 0.84, 9.1, 0.42, 0.48, d0=13.9)
THIRD = rake(22, 0.84, 17.0, 0.54, 0.62, d0=22.6)
NORTH_THIRD = rake(35, 0.8, 17.0, 0.54, 0.62, d0=22.6)
PEAK, FALL = 30.2, 7.0  # the top of the third tier, and how far it sinks towards the corners


# --------------------------------------------------------------------------
# The roof and the walls share one set of places round the ground, so every ring
# of the roof lines up with the next.
SIDE, END, TURN = 12, 8, 5


def around(side, end, turn):
    """Points for one ring: near side leftwards, then north, far, south. `side` and `end` give a
    point for -1..1 along them, `turn` pulls the corners out."""
    pts = []
    for q in range(4):
        n, at = (SIDE, side) if q % 2 == 0 else (END, end)
        a = [np.array(at(u), float) for u in np.linspace(-1, 1, n + 1)]
        # near: x falls; north: z falls; far: x rises; south: z rises
        sign = ((-1, 1), (-1, -1), (1, -1), (1, 1))[q]
        pts.append([np.array([sign[0] * u[0], sign[1] * u[1]]) for u in a])
    out = []
    for q in range(4):
        out += pts[q]
        a, b = pts[q][-1], pts[(q + 1) % 4][0]
        da, db = a - pts[q][-2], b - pts[(q + 1) % 4][1]
        # Where the two sides would meet, pulled in by `turn`.
        m = np.array([[da[0], -db[0]], [da[1], -db[1]]])
        k = np.linalg.solve(m, b - a)
        c = a + da * k[0]
        c = (a + b) / 2 + (c - (a + b) / 2) * turn
        for i in range(1, TURN):
            t = i / TURN
            out.append(a * (1 - t) ** 2 + c * 2 * t * (1 - t) + b * t * t)
    return np.array([*out, out[0]])


def oval(x_side, z_mid, r_side, z_end, x_mid, r_end):
    """Two flat arcs for the sides and two for the ends."""
    side = lambda u: (u * x_side, z_mid - r_side + math.sqrt(r_side**2 - (u * x_side) ** 2))
    end = lambda v: (x_mid - r_end + math.sqrt(r_end**2 - (v * z_end) ** 2), v * z_end)
    return around(side, end, 1.0)


def _flat(hx, hz, r):
    return around(lambda u: (u * (hx - r), hz), lambda v: (hx, v * (hz - r)), 1.0)


LIP = _flat(64.5, 46.5, 24)
BRIGHT = around(lambda u: (u * 46, 56.5 + 1.2 * (1 - u * u)), lambda v: (75.0 + 1.0 * (1 - v * v), v * 28), 1.0)
MIDDLE = around(lambda u: (u * 56, 77 + 4 * (1 - u * u)), lambda v: (91 + 4 * (1 - v * v), v * 37), 1.0)
EAVE = oval(70, 97.5, 118, 50, 116.5, 140)
WALL = oval(68.5, 94.5, 118, 48.5, 113.0, 140)

COUNT = 2 * (SIDE + END) + 4 * TURN
NEAR_I = (0, SIDE)
NORTH_I = (SIDE + TURN, SIDE + TURN + END)
FAR_I = (SIDE + 2 * TURN + END, 2 * SIDE + 2 * TURN + END)
SOUTH_I = (2 * SIDE + 3 * TURN + END, 2 * SIDE + 3 * TURN + 2 * END)


def heights(side_mid, side_end, south_mid, south_end, north_mid, north_end):
    """The height of a ring at each place, eased through the corners."""
    y = np.zeros(COUNT + 1)
    for (i0, i1), mid, end in ((NEAR_I, side_mid, side_end), (NORTH_I, north_mid, north_end), (FAR_I, side_mid, side_end), (SOUTH_I, south_mid, south_end)):
        u = np.linspace(-1, 1, i1 - i0 + 1)
        y[i0 : i1 + 1] = mid + (end - mid) * np.abs(u) ** 2.0
    for a, b in ((NEAR_I[1], NORTH_I[0]), (NORTH_I[1], FAR_I[0]), (FAR_I[1], SOUTH_I[0]), (SOUTH_I[1], COUNT)):
        t = np.arange(b - a + 1) / (b - a)
        end = y[b % COUNT]
        y[a : b + 1] = y[a] + (end - y[a]) * (t * t * (3 - 2 * t))
    y[COUNT] = y[0]
    return y


Y_LIP = heights(38.0, 33.4, 38.4, 34.6, 39.4, 34.0)
Y_BRIGHT = heights(37.2, 32.8, 38.2, 34.4, 39.6, 34.0)
Y_MIDDLE = heights(35.0, 31.2, 36.4, 33.0, 42.6, 36.0)
Y_EAVE = heights(29.6, 26.4, 30.4, 28.0, 45.6, 38.0)


def ring3(plan, y, drop=0.0):
    return np.stack([plan[:, 0], y - drop, plan[:, 1]], 1)


# --------------------------------------------------------------------------
def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    # Visiting fans: the south end, on the East Stand's side.
    south = [i for i, s in enumerate(AISLES) if 0 < BOWL.at(s + 5, 0)[0] - 50]
    away = {}
    for i in south:
        x, z = BOWL.at(AISLES[i] + 5.5, 0)
        if x > 59.9:
            away[i] = 0x10 if z < -1 else 0x20
        elif z < 0:
            away[i] = 0x20

    def blocks(half):
        out = []
        for i, a in enumerate(AISLES):
            b = AISLES[i + 1] if i + 1 < SECTIONS else AISLES[0] + BOWL.length
            lo = lambda d, a=a: a + half / BOWL.stretch(a, d)
            hi = lambda d, b=b: b - half / BOWL.stretch(b, d)
            out.append(Block(lo, hi, i, away.get(i, 0)))
        # Close the ring, so the last aisle is drawn too.
        end = lambda d: AISLES[0] + BOWL.length + half / BOWL.stretch(AISLES[0], d)
        return [*out, Block(end, end, 0)]

    navy = {SECTIONS - 3, SECTIONS - 2, SECTIONS - 1, 0, 1}
    tier(m, BOWL, LOWER, blocks(0.62), crowd, seat=lambda j, i: "Seats_Navy" if j in navy and i > 3 else "Seats_Sky", aisle="Aisle_Yellow", ao=deep(1, 0.72), low=low, pitch=0.7)
    full = (0.0, BOWL.length)
    band(m, BOWL, *full, 0, -0.1, 0, Y0 + 0.25, "Concrete_Dark", shade=0.6)
    d, y = LOWER[-1].d + 0.82, LOWER[-1].y
    band(m, BOWL, *full, d, y, d + 3.0, y, "Concrete_Dark", shade=0.5)
    band(m, BOWL, *full, d + 3.0, y, d + 3.0, 9.0, "Void")
    # The second tier's front carries the ribbon of screens.
    f = UPPER[0].d - 0.5
    band(m, BOWL, *full, f + 0.3, 7.9, d + 3.0, 8.2, "Concrete_Dark", shade=0.35)
    band(m, BOWL, *full, f, 7.9, f, 8.8, "Fascia_Ribbon")
    band(m, BOWL, *full, f, 8.8, f, 9.7, "Concrete_Light", shade=0.9)
    band(m, BOWL, *full, f, 9.7, f + 0.5, 9.7, "Steel_Grey")
    ways = [Way(s, 1.25, 6, 9) for s in AISLES]
    tier(m, BOWL, UPPER, blocks(0.62), crowd, seat="Seats_Sky", aisle="Aisle_Yellow", ways=ways, index=1, ao=deep(0.9, 0.6), low=low, pitch=0.78)
    for w in ways:
        way_in(m, BOWL, UPPER, w, frame="Paint_Yellow", shade=0.95)
    # Dark ring of boxes behind it, and the open space over the corners.
    d, y = UPPER[-1].d + 0.84, UPPER[-1].y
    band(m, BOWL, *full, d, y, d + 2.0, y, "Concrete_Dark", shade=0.45)
    band(m, BOWL, *full, d + 2.0, y, d + 2.0, y + 2.4, "Glass_Exec_Box")


def top_line(front_y: float, peak: float, fall: float, half: float):
    """How far along the front a row at this height reaches, under a roof that sinks to the ends."""

    def reach(row):
        gap = peak - row.y
        return half if gap >= fall else half * math.sqrt(max(0.0, gap) / fall)

    return reach


def third(m: Mesh, crowd: Crowd, low: bool, front, rows, half, edges, sections, *, peak, fall, away=0, name=None):
    """One of the four top tiers: level at its front, curved along its top."""
    reach = top_line(rows[0].y, peak, fall, half)
    by_depth = {round(r.d + r.go / 2, 3): reach(r) for r in rows}
    lim = lambda d: by_depth.get(round(d, 3), half)
    blocks = []
    cuts = [-1e3, *edges, 1e3]
    for i in range(len(cuts) - 1):
        a, b = cuts[i], cuts[i + 1]
        lo = lambda d, a=a: min(max(a + 0.62, -lim(d)), lim(d))
        hi = lambda d, b=b: max(min(b - 0.62, lim(d)), -lim(d))
        blocks.append(Block(lo, hi, sections[i % len(sections)], away))
    ways = [Way(s, 1.2, 2, 5) for s in edges]
    tier(m, front, rows, blocks, crowd, seat="Seats_Sky", aisle="Aisle_Yellow", ways=ways, index=2, ao=deep(0.9, 0.55), low=low, pitch=0.8)
    for w in ways:
        way_in(m, front, rows, w, frame="Paint_Yellow", shade=0.9)
    f = rows[0].d - 0.5
    y = rows[0].y
    band(m, front, -half, half, f + 0.2, y - 1.0, rows[0].d + 6, y - 0.6, "Concrete_Dark", shade=0.35)
    band(m, front, -half, half, f, y - 1.0, f, y - 0.1, "Fascia_Sky")
    band(m, front, -half, half, f, y - 0.1, f, y + 0.75, "Concrete_Light", shade=0.95)
    band(m, front, -half, half, f, y + 0.75, f + 0.5, y + 0.75, "Steel_Grey")
    whole = [r for r in rows if reach(r) >= half - 1e-6]
    for s in (-half, half):
        flank(m, front, whole, s, "Concrete_Light", y0=y - 1.0, every=4, shade=0.75)
    # The rear parapet steps along the curve.
    q, t = [], []
    for r0, r1 in zip(rows[:-1], rows[1:]):
        x0, x1 = reach(r0), reach(r1)
        if x0 - x1 < 0.05:
            continue
        for sx in (-1, 1):
            q.append([p3(front, sx * x0, r0.d + r0.go, r0.y), p3(front, sx * x1, r0.d + r0.go, r0.y), p3(front, sx * x1, r0.d + r0.go, r0.y + 1.7), p3(front, sx * x0, r0.d + r0.go, r0.y + 1.7)])
            t.append([(0, 1), (1, 1), (1, 0), (0, 0)])
    last = rows[-1]
    x = reach(last)
    q.append([p3(front, -x, last.d + last.go, last.y), p3(front, x, last.d + last.go, last.y), p3(front, x, last.d + last.go, last.y + 1.7), p3(front, -x, last.d + last.go, last.y + 1.7)])
    t.append([(0, 1), (1, 1), (1, 0), (0, 0)])
    m.quads("Concrete_Dark", q, t, 0.55)
    return reach


def upper_tiers(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    sides = [-53.1, -41.3, -29.5, -17.7, -5.9, 5.9, 17.7, 29.5, 41.3, 53.1]
    ends = [-34.8, -23.2, -11.6, 0, 11.6, 23.2, 34.8]
    far = third(m, crowd, low, FAR, THIRD, 61.0, sides, range(13, 24), peak=PEAK, fall=FALL)
    third(m, crowd, low, NEAR, THIRD, 61.0, sides, range(0, 11), peak=PEAK, fall=FALL)
    third(m, crowd, low, SOUTH, THIRD, 43.0, ends, range(24, 32), peak=PEAK, fall=5.5)
    third(m, crowd, low, NORTH, NORTH_THIRD, 45.0, ends, range(5, 13), peak=38.2, fall=9.0)

    # White seats spell a word across all three tiers of the far side. It is drawn as it would
    # look from high in the stand opposite, so it holds together from the cameras there.
    eye = np.array([0.0, 24.0, 58.0])

    def cast(p):
        x, y, z = p
        k = 1 / (eye[2] - z)
        return (x - eye[0]) * k, (y - eye[1]) * k

    lo = cast((0, LOWER[1].y, -HALF_Z - LOWER[1].d))[1]
    hi = cast((0, THIRD[18].y + 0.8, -HALF_Z - THIRD[18].d))[1]
    wide = 47.0 / (eye[2] + HALF_Z + 14)
    onto = lambda p: (0.5 + cast(p)[0] / wide / 2, 1 - (cast(p)[1] - lo) / (hi - lo))
    bowl_far = Straight((0, -HALF_Z), (1, 0), (0, -1))
    sides_low = [s for s in sides if abs(s) < 47]
    lettering(m, bowl_far, LOWER, -47, 47, 1, len(LOWER) - 1, "Hook_Letters_Far", aisles=sides_low, half=0.62, low=low, onto=onto)
    lettering(m, bowl_far, UPPER, -47, 47, 0, len(UPPER) - 1, "Hook_Letters_Far", aisles=sides_low, half=0.62, low=low, onto=onto)
    lettering(m, NORTH, LOWER, -21, 21, 6, 14, "Hook_Letters_North", aisles=[-11.6, 0, 11.6], half=0.62, low=low)
    lettering(m, bowl_far, THIRD, -58, 58, 0, 18, "Hook_Letters_Far", aisles=sides, half=0.62, low=low, onto=onto, reach=far)


# --------------------------------------------------------------------------
def pick(a, i0, i1):
    """A run of places round the ground, past the start if need be."""
    idx = [i % COUNT for i in range(i0, i1 + 1)]
    return a[idx]


def roof(m: Mesh, low: bool):
    lip, bright, middle, eave = (ring3(p, y) for p, y in ((LIP, Y_LIP), (BRIGHT, Y_BRIGHT), (MIDDLE, Y_MIDDLE), (EAVE, Y_EAVE)))
    spans = {"Near": (-2, SIDE + 2), "Left": (SIDE + 2, SIDE + 2 * TURN + END - 2), "Far": (SIDE + 2 * TURN + END - 2, 2 * SIDE + 2 * TURN + END + 2), "Right": (2 * SIDE + 2 * TURN + END + 2, COUNT - 2)}
    for name, (i0, i1) in spans.items():
        m.at(f"Cutaway_{name}_Roof")
        a, b, c, d = (pick(r, i0, i1) for r in (lip, bright, middle, eave))
        down = lambda r, h: r - np.array([0, h, 0])
        top = "Roof_White" if name == "Left" else "Roof_Grey"
        ring = "Roof_Polycarb"
        m.grid(ring, [a, b], smooth=True, shade=1.0)
        # The south end has a second, darker band of see-through panels.
        m.grid("Roof_Polycarb_Dark" if name == "Right" else top, [b, (b + c) / 2 + [0, 0.5, 0], c], smooth=True)
        e = (c + d) / 2 + [0, 0.7 if name != "Left" else 0.2, 0]
        m.grid(top, [c, e, d], smooth=True)
        # Underside, a little lower towards the back.
        m.grid("Roof_Under", [down(b, 1.2), down(c, 2.2), down(d, 1.2)], smooth=True, shade=[[1.0] * len(b), [0.7] * len(b), [0.55] * len(b)])
        # Edges
        m.grid("Steel_White", [down(a, 0.9), a], shade=0.95)
        m.grid("Cladding_Silver", [down(d, 1.3), d], shade=0.95)
        m.grid("Steel_White", [b + [0, 0.0, 0], b + [0, 0.75, 0]], shade=1.0)
        # Ribs over and under.
        for k in range(0, len(a), 2 if low else 1):
            if not low:
                m.beam("Steel_White", c[k] + [0, 0.12, 0], e[k] + [0, 0.12, 0], 0.14, 3)
                m.beam("Steel_White", e[k] + [0, 0.12, 0], d[k] + [0, 0.12, 0], 0.14, 3)
                if name != "Right":
                    m.beam("Steel_White", b[k] + [0, 0.12, 0], (b[k] + c[k]) / 2 + [0, 0.62, 0], 0.14, 3)
                    m.beam("Steel_White", (b[k] + c[k]) / 2 + [0, 0.62, 0], c[k] + [0, 0.12, 0], 0.14, 3)
            m.beam("Steel_Dark", down(a[k], 0.6), down(b[k], 1.6), 0.26, 4, round_=False)
            m.beam("Steel_Dark", down(b[k], 1.6), down(c[k], 2.6), 0.3, 4, round_=False)
            if not low and k + 1 < len(a):
                # Extra ribs halfway, as the panels are narrower than the pieces.
                h = lambda r: (r[k] + r[k + 1]) / 2
                m.beam("Steel_Dark", down(h(a), 0.6), down(h(b), 1.6), 0.18, 3)
                m.beam("Steel_Dark", down(h(b), 1.6), down(h(c), 2.6), 0.2, 3)
                m.beam("Steel_White", h(c) + [0, 0.12, 0], h(e) + [0, 0.12, 0], 0.11, 3)
                m.beam("Steel_White", h(e) + [0, 0.12, 0], h(d) + [0, 0.12, 0], 0.11, 3)
        # The band of glazing between the back of the seats and the roof.
        if name in ("Near", "Far"):
            front = NEAR if name == "Near" else FAR
            xs = np.linspace(-60, 60, 13)
            foot, head = [], []
            for x in xs:
                y = PEAK - FALL * (x / 61) ** 2
                foot.append(p3(front, x, 22.6 + 0.84 * (y - 17.0) / 0.58 + 0.6, y + 0.4))
                head.append(p3(front, x, 40.4 - 4 * (x / 60) ** 2, 33.4 - 3.6 * (x / 56) ** 2))
            m.grid("Glass_Band", [foot, head])
            gantry(m, front, 50.0, 13.0, 34.2, 4.0, low)
        elif name == "Right":
            gantry(m, SOUTH, 27.0, 13.5, 35.0, 2.0, low)
        else:
            gantry(m, NORTH, 27.0, 13.5, 35.6, 2.0, low)
    corners(m, low)


def gantry(m: Mesh, front, half, d, y, sag, low):
    """The white walkway of floodlights that hangs under the roof."""
    n = 5 if low else 10
    s = np.linspace(-half, half, n + 1)
    line = [np.array(p3(front, x, d, y - sag * (x / half) ** 2)) for x in s]
    for a, b in zip(line[:-1], line[1:]):
        m.beam("Steel_White", a, b, 0.26, 4)
        m.beam("Steel_White", a + [0, 1.1, 0], b + [0, 1.1, 0], 0.1, 3)
        for k in np.linspace(0.08, 0.92, 1 if low else 4):
            c = a + (b - a) * k
            t = (b - a) / np.linalg.norm(b - a) * (0.42 if not low else 2.2)
            back = np.array(p3(front, 0, 0.5, 0)) - np.array(p3(front, 0, 0, 0))
            up = np.array([0, 0.62, 0]) + back * 0.55
            c = c + [0, 0.25, 0] - back * 0.6
            m.quad("Floodlight_Emissive", c - t, c + t, c + t + up, c - t + up)
    for p in line[:: 2 if low else 1]:
        m.beam("Steel_White", p, p + [0, 3.0, 0], 0.09, 3)


def corners(m: Mesh, low: bool):
    """Glazed gaps between the top tiers, up to the roof."""
    m.at("Bowl_Structure")
    y0 = UPPER[-1].y + 2.4
    arc = CORNER * math.pi / 2
    starts = []
    s = HALF_X - CORNER
    for q in range(4):
        starts.append(s)
        s += arc + (2 * (HALF_Z - CORNER) if q % 2 == 0 else 2 * (HALF_X - CORNER))
    d = UPPER[-1].d + 2.84
    for s in starts:
        band(m, BOWL, s - 1.5, s + arc + 1.5, d - 0.6, y0, d - 0.6, y0 + 0.9, "Fascia_Sky")
        # The top tiers reach round the start of each bend.
        a, b = s + arc * 0.2, s + arc * 0.8
        band(m, BOWL, a, b, d, y0, d + 7, y0 + 0.2, "Concrete_Dark", shade=0.5)
        band(m, BOWL, a, b, d + 7, y0, d + 7, y0 + 5, "Concrete_Dark", shade=0.4)
        band(m, BOWL, a, b, d + 7, y0 + 5, d + 7.5, 32.4, "Glass_Band", shade=0.8)
        for k in np.linspace(0, 1, 3 if low else 6):
            at = a + (b - a) * k
            m.beam("Steel_Grey", p3(BOWL, at, d + 6, y0), p3(BOWL, at, d + 5, 31.5), 0.22, 5)


# --------------------------------------------------------------------------
def outside(m: Mesh, low: bool):
    """Walls, ramps, masts, cables and the north stand's back."""
    m.at("Bowl_Structure")
    plan = [tuple(p) for p in WALL]
    eave = Y_EAVE - 1.2
    pieces = {"near": (0, SIDE), "nw": (SIDE, SIDE + TURN), "north": NORTH_I, "ne": (NORTH_I[1], FAR_I[0]), "far": FAR_I, "se": (FAR_I[1], SOUTH_I[0]), "south": SOUTH_I, "sw": (SOUTH_I[1], COUNT)}
    for name, (i0, i1) in pieces.items():
        path = plan[i0 : i1 + 1]
        top = eave[i0 : i1 + 1]
        if name in ("near", "far"):
            m.wall("Cladding_Silver", path, STREET, 14.0, foot=0.75)
            m.wall("Glass_Curtain", path, 14.0, top)
            for k in range(len(path)):
                x, z = path[k]
                out = np.array([x, z]) / np.hypot(x, z) * 0.7
                m.beam("Cladding_Silver", (x + out[0], STREET, z + out[1]), (x + out[0], top[k], z + out[1]), 0.42, 4)
            sz = 1 if name == "near" else -1
            # Plain panels where the real ground hangs its pictures.
            for k, mat in ((1, "Panel_Navy"), (2, "Panel_Sky"), (3, "Panel_Sky"), (8, "Panel_Sky"), (9, "Panel_Navy"), (10, "Panel_Sky")):
                a, b = np.array(path[k]), np.array(path[k + 1])
                t = (b - a) / np.linalg.norm(b - a) * 0.7
                m.wall(mat, [a + t + [0, sz * 0.35], b - t + [0, sz * 0.35]], 9.0, 17.5)
            continue
        m.wall("Cladding_Silver", path, STREET, top, foot=0.8)
        if name == "north":
            continue
        grown = [tuple(np.array(p) * 1.003) for p in path]
        if name in ("nw", "ne"):
            # The new north end: pale cheeks with two rows of windows.
            m.wall("Cladding_Louvre", grown[1:4], 10.0, 12.4)
            m.wall("Cladding_Louvre", grown[1:4], 15.0, 17.4)
            continue
        m.wall("Glass_Curtain", grown, 19.6, 24.0)
        m.wall("Steel_Dark", grown, 24.6, top - 0.3, shade=0.7)
        if name == "south":
            for y in (8.6, 11.8, 15.0):
                m.wall("Cladding_Louvre", grown[2:7], y, y + 2.1)
        else:
            for y in (9.6, 13.2):
                m.wall("Cladding_Louvre", grown[1:4], y, y + 2.3)
    # South: a plate for the ground's name.
    x = WALL[(SOUTH_I[0] + SOUTH_I[1]) // 2][0]
    sign(m, "Hook_Sign_South", [(x + 0.5, y, z) for z, y in ((11, 20.3), (-11, 20.3), (-11, 23.5), (11, 23.5))])
    z = WALL[SIDE // 2][1]
    sign(m, "Hook_Sign_Near", [(x_, y, z + 1.0) for x_, y in ((-11, 20.0), (11, 20.0), (11, 23.0), (-11, 23.0))])

    # Eight ramps wind up to the top tiers.
    m.at(bundle.OUTWORKS)
    for sx in (-1, 1):
        for sz in (-1, 1):
            for x, z in ((25, 105.8), (65.5, 90.5)):
                ramp(m, sx * x, sz * z, low)
                lean = np.array([sx * (0.05 if x < 30 else 0.2), 1.0, sz * 0.13])
                foot = np.array([sx * x, 29.0, sz * z])
                head = foot + lean / np.linalg.norm(lean) * 40
                mast(m, foot, head, low)
                side = sx * (SIDE / 2) * (x / 78) * -sz
                mid = (SIDE // 2) if sz > 0 else (FAR_I[0] + SIDE // 2)
                i = int(round(mid + side))
                fan(m, head, [e_at(i + k) for k in ((-2, 0, 2) if low else (-3, -1, 0, 1, 3))])
                stay(m, head, (sx * x * 1.12, STREET, sz * (z + 26)))
    # South: two frames of three struts each, on the forecourt.
    for sz in (-1, 1):
        top, foot, node, ground = (np.array(v, float) for v in ((120, 58, sz * 38), (121, 20, sz * 38), (134, 36, sz * 25), (142, STREET, sz * 16)))
        for a, b, r in ((top, foot, 0.62), (top, node, 0.5), (node, foot, 0.5), (node, ground, 0.5)):
            m.beam("Mast", a, b, r, 6)
        m.beam("Mast", foot, (117, 22, sz * 40), 0.4, 4)
        i = SOUTH_I[0] + END // 2 + sz * 2
        fan(m, top, [e_at(i + k) for k in (-2, -1, 0, 1, 2)])
        stay(m, top, (150, STREET, sz * 52))
    # North: three-legged masts on concrete towers.
    for sz in (-1, 1):
        cx, cz = -118.5, sz * 45
        m.block("Concrete_Light", [(cx - 7, cz - 6), (cx + 5, cz - 6), (cx + 5, cz + 6), (cx - 7, cz + 6)], STREET, 42.5, drop="y")
        head = np.array([cx - 1, 64.0, cz])
        for lx, lz in ((-5.5, -4.5), (4, -4.5), (-1, 4.8)):
            m.beam("Mast", (cx + lx, 42.5, cz + lz * sz), head, 0.42, 6)
        i = NORTH_I[0] + END // 2 - sz * 2
        fan(m, head, [e_at(i + k, MIDDLE, Y_MIDDLE) for k in (-2, -1, 0, 1, 2)])
        stay(m, head, (cx - 40, 34, cz + sz * 8))


def stay(m: Mesh, head, foot):
    """A cable that holds a mast from far outside, where the Club Estate has a street."""
    m.at(bundle.SITE)
    m.beam("Cable", head, foot, 0.09, 3)
    m.at(bundle.OUTWORKS)


def e_at(i, plan=BRIGHT, y=Y_BRIGHT):
    i %= COUNT
    return np.array([plan[i][0], y[i] + 0.6, plan[i][1]])


def fan(m, head, points):
    for p in points:
        m.beam("Cable", head, p, 0.07, 3)


def mast(m: Mesh, a, b, low):
    """A cigar: thickest in the middle."""
    k = np.linspace(0, 1, 5 if not low else 3)
    r = 0.32 + 0.4 * np.sin(k * math.pi)
    m.tube("Mast", [a + (b - a) * v for v in k], 1.0, sides=8 if not low else 5, radii=r)


def ramp(m: Mesh, x, z, low):
    n = 14 if low else 26
    r = 10.4
    m.cone("Void", (x, z), r - 1.0, r - 1.0, STREET, 22.4, n)
    for k in range(5):
        y = STREET + 0.8 + k * 3.3
        m.cone("Concrete_Light", (x, z), r, r, y, y + 1.15, n, shade=0.95)
        m.cone("Ramp_Light", (x, z), r - 0.25, r - 0.25, y + 1.15, y + 1.95, n)
    m.cone("Steel_Dark", (x, z), r + 0.2, r + 0.2, 22.4, 23.2, n)
    m.disc("Steel_Dark", (x, z), r + 0.2, 23.2, n)
    m.cone("Concrete_Light", (x, z), 4.4, 4.4, 23.2, 27.2, 12 if low else 18)
    m.cone("Steel_Grey", (x, z), 4.7, 0.9, 27.2, 29.6, 12 if low else 18)


def sign(m: Mesh, node: str, corners_):
    keep = m.node
    m.at(node)
    m.quads("Sign_Plate", [corners_], [[(0, 1), (1, 1), (1, 0), (0, 0)]])
    m.at(keep)


def scoreboards(m: Mesh):
    """A screen in two corners, over the second tier."""
    m.at("Bowl_Structure")
    for name, sx, sz in (("NW", -1, -1), ("SE", 1, 1)):
        c = np.array([sx * (HALF_X - CORNER), sz * (HALF_Z - CORNER)])
        out = np.array([sx * 0.76, sz * 0.65])
        mid = c + out * (CORNER + 27.5)
        t = np.array([-out[1], out[0]])
        if np.cross(np.append(t, 0), np.append(-out, 0))[2] < 0:
            t = -t
        for off, pad, hook in ((0.0, 0.5, None), (0.25, 0.0, name)):
            a, b = mid - out * off - t * (5.6 + pad), mid - out * off + t * (5.6 + pad)
            y0, y1 = 20.0 - pad, 26.4 + pad
            q = [(a[0], y0, a[1]), (b[0], y0, b[1]), (b[0], y1, b[1]), (a[0], y1, a[1])]
            if hook:
                screen(m, hook, *q)
            else:
                m.quad("Steel_Dark", *q)


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    m.at(bundle.SITE)
    rng = np.random.default_rng(2003)
    # The street level is a ring round the bowl, so it never shows inside.
    outer = [(-230, 190), (-230, -190), (230, -190), (230, 190)]
    hole = [tuple(np.array(p) * 0.99) for p in WALL[:-1]]
    ringed(m, "Asphalt", hole, outer, STREET - 0.12)
    disc = [(math.cos(t) * 158, math.sin(t) * 142) for t in np.linspace(0, 2 * math.pi, 49)[:-1]]
    ringed(m, "Paving", hole, disc, STREET - 0.04)
    for a, b in (((-230, 150), (230, 190)), ((160, -190), (230, 150)), ((-230, -190), (120, -152))):
        (x0, z0), (x1, z1) = a, b
        m.slab("Grass_Park", [(x0, z0), (x1, z0), (x1, z1), (x0, z1)], STREET - 0.06)

    # The hotel: two bent wings behind the north stand.
    for sz, mat in ((1, "Hotel_Front"), (-1, "Hotel_Front")):
        inner = [(-124, sz * 38), (-150, sz * 36), (-178, sz * 46)]
        outer_ = [(-182, sz * 62), (-153, sz * 53), (-124, sz * 54)]
        path = inner + outer_
        m.wall(mat, [*path, path[0]], 11, 34, shade=1.0 if sz > 0 else 0.7)
        m.wall("Glass_Curtain", [*path, path[0]], STREET, 11, shade=0.8)
        for quad_ in ([path[0], path[1], path[4], path[5]], [path[1], path[2], path[3], path[4]]):
            m.slab("Roof_Deck", quad_, 34.0)
        if not low:
            for _ in range(12):
                k = rng.uniform(0.05, 0.95)
                a = np.array(path[0]) + (np.array(path[1]) - np.array(path[0])) * k
                b = np.array(path[5]) + (np.array(path[4]) - np.array(path[5])) * k
                c = a + (b - a) * rng.uniform(0.2, 0.8)
                m.box("Steel_Grey", (c[0] - 1.2, 34, c[1] - 0.9), (c[0] + 1.2, 34 + rng.uniform(0.8, 2.2), c[1] + 0.9), skip="y")
    m.wall("Glass_Green", [(-119, -38), (-119, 38)], 14, 40)
    m.slab("Paving", [(-119, -36), (-178, -45), (-178, 45), (-119, 36)], STREET + 0.05, shade=0.9)

    # The indoor sports halls to the north-west, and the arena beyond the hotel.
    m.block("Cladding_Silver", [(-205, 78), (-140, 96), (-150, 134), (-215, 116)], STREET, [17, 13, 13, 17], drop="y", top="Teal_Roof")
    m.block("Cladding_Silver", [(-215, 118), (-150, 136), (-162, 182), (-227, 164)], STREET, [20, 14, 12, 18], drop="y", top="Roof_Grey")
    m.block("Steel_Dark", [(-228, -170), (-168, -150), (-186, -96), (-229, -110)], STREET, 32, drop="y")

    def flats(x, z, w, d, h, tone):
        m.block("House_Brick", [(x - w, z - d), (x + w, z - d), (x + w, z + d), (x - w, z + d)], STREET, STREET + h, drop="y", top="Roof_Deck", shade=tone)

    for x, z, w, d, h in ((-120, -176, 14, 8, 22), (-86, -180, 10, 8, 30), (-60, -172, 16, 8, 17), (-20, -182, 20, 7, 14)):
        flats(x, z, w, d, h, rng.uniform(0.85, 1.0))
    m.block("Cladding_Silver", [(28, -184), (104, -172), (104, -156), (28, -160)], STREET, STREET + 9, drop="y", top="Roof_White")

    def terrace(x, z, length, turn, shade):
        c, s = math.cos(turn), math.sin(turn)
        at = lambda u, v: (x + u * c - v * s, z + u * s + v * c)
        w, eaves, ridge = 4.1, STREET + 5.4, STREET + 7.9
        for v in (-w, w):
            m.wall("House_Brick", [at(-length / 2, v), at(length / 2, v)], STREET, eaves, shade=shade)
            a, b, e, f = at(-length / 2, v * 1.07), at(length / 2, v * 1.07), at(length / 2, 0), at(-length / 2, 0)
            m.quad("House_Slate", (a[0], eaves - 0.1, a[1]), (b[0], eaves - 0.1, b[1]), (e[0], ridge, e[1]), (f[0], ridge, f[1]), shade=shade)

    for z in np.arange(-150, 140, 26):
        for x in (184, 212):
            terrace(x, z, 21, math.pi / 2, rng.uniform(0.82, 1.0))
    for _ in range(24 if low else 72):
        t = rng.uniform(0, 2 * math.pi)
        r = rng.uniform(1.06, 1.2)
        x, z = math.cos(t) * 158 * r, math.sin(t) * 142 * r
        if x < -112 and abs(z) < 150:
            continue
        m.tree(x, z, STREET - 0.05, rng.uniform(6, 12), rng)


def ringed(m: Mesh, material, inner, outer, y):
    """A flat sheet with a hole in it."""
    n = len(inner)
    ang = np.array([math.atan2(z, x) for x, z in inner])
    big = np.array(outer, float)
    pts = []
    for a in ang:
        d = np.array([math.cos(a), math.sin(a)])
        best = 1e9
        for i in range(len(big)):
            p, q = big[i], big[(i + 1) % len(big)]
            e = q - p
            det = d[0] * -e[1] + e[0] * d[1]
            if abs(det) < 1e-9:
                continue
            t = (p[0] * -e[1] + e[0] * p[1]) / det
            u = (d[0] * p[1] - d[1] * p[0]) / det
            if t > 0 and -1e-6 <= u <= 1 + 1e-6:
                best = min(best, t)
        pts.append(d * best)
    tu, tv = m.tile(material)
    q, t = [], []
    corners_ = [tuple(p) for p in big] if len(big) <= 4 else []
    for i in range(n):
        j = (i + 1) % n
        a, b, c, d = inner[i], inner[j], pts[j], pts[i]
        q.append([(a[0], y, a[1]), (b[0], y, b[1]), (c[0], y, c[1]), (d[0], y, d[1])])
        t.append([(p[0] / tu, p[1] / tv) for p in (a, b, c, d)])
        for k in corners_:
            # A corner of the outer box between two rays needs its own triangle.
            ka = math.atan2(k[1], k[0])
            lo, hi = sorted((ang[i], ang[j]))
            if hi - lo < math.pi and lo < ka < hi:
                m.slab(material, [tuple(d), k, tuple(c)], y)
    m.quads(material, q, t)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-52.0, -40.3), (52.0, -40.3)])
    pitch_boards(m, "Right", [(58.4, -34.0), (58.4, 34.0)])
    pitch_boards(m, "Left", [(-58.4, 34.0), (-58.4, -34.0)])
    pitch_boards(m, "Near", [(49.0, 40.9), (17.5, 40.9)])
    pitch_boards(m, "Near_Left", [(-17.5, 40.9), (-49.0, 40.9)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    upper_tiers(m, crowd, low)
    roof(m, low)
    outside(m, low)
    scoreboards(m)
    site(m, low)
    return m, crowd


META = {
    "name": "Etihad Stadium",
    "aliases": ["The Etihad", "Etihad", "City of Manchester Stadium"],
    "clearance": {"clearance_x": 5.9, "clearance_z": 6.3},
    "capacity": 60450,
    "cameras": {
        "stadium_pan": {"orbit_radius": 128.0, "height_y": 92.0, "target_y": 6.0, "start_angle_deg": 44.0, "sweep_deg": 32.0},
        "crowd_home": {"pos": [0.0, 2.8, -22.0], "aim": [0.0, 4.4, -48.0]},
        "crowd_away": {"pos": [40.0, 2.8, -10.0], "aim": [64.0, 6.0, -22.0]},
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
        {"material": "Glass_Curtain", "day": 0.0, "night": 0.7},
        {"material": "Glass_Green", "day": 0.0, "night": 0.5},
        {"material": "Fascia_Ribbon", "day": 0.3, "night": 1.3},
        {"material": "Fascia_Sky", "day": 0.1, "night": 0.8},
        {"material": "Ramp_Light", "day": 0.15, "night": 1.8},
    ],
    "no_shadow_cast": ["Roof_Polycarb", "Roof_Polycarb_Dark", "Glass_Band", "Glass_Exec_Box", "Floodlight_Emissive", "Cable", bundle.SITE, bundle.OUTWORKS],
    # The street, and half the size of the opening in it that the stands cover.
    "estate": {"street": STREET, "well": [76.5, 58.0], "hide": [bundle.SITE]},
    "lettering": [
        {"node": "Hook_Letters_North", "text": "stadium_first_word", "colour": "#eef2f5"},
        {"node": "Hook_Letters_Far", "text": "club_last_word", "colour": "#eef2f5"},
        {"node": "Hook_Sign_South", "text": "stadium", "colour": "#eef2f5", "ground": "#20262e", "aspect": 6.9},
        {"node": "Hook_Sign_Near", "text": "stadium", "colour": "#eef2f5", "ground": "#20262e", "aspect": 7.3},
    ],
    "floodlights": [[-40.0, 33.0, -54.0], [40.0, 33.0, -54.0], [-40.0, 33.0, 54.0], [40.0, 33.0, 54.0]],
}


def pictures():
    t = textures.standard()
    t["house_front"] = textures.windows(2, 2, wall=(150, 92, 74), pane=(46, 54, 64), door=True)
    t["hotel_front"] = textures.floors()
    return t


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="etihad-stadium", half=(52.5, 34.0), meta=META, out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
