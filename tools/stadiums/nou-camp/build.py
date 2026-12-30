#!/usr/bin/env python3
"""Builds the Nou Camp bundle: `python3 tools/stadiums/nou-camp/build.py`.

One closed oval bowl as it stands in December 2026, halfway through its rebuild:
two tiers in use, two rings of boxes over them, a third tier of bare concrete and
the steel ring that will carry the roof one day. Worked out from published figures
and from photos used only to look at. The far side of the TV picture is the
Lateral, the left end is north, the right end is south, and the cameras sit in the
Tribuna to the west.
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
from groundkit.oval import Oval, apron, flats, outline  # noqa: E402
from groundkit.stands import Block, Crowd, Way, back, band, pitch_boards, rake, screen, tier, way_in  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Blue": {**SEATED, "colour": "#1f4f9e"},
    "Seats_Claret": {**SEATED, "colour": "#a3213f"},
    "Aisle_Grey": {"map": "aisle_steps", "rough": 0.88, "colour": "#bcbcc0", "tile": 1.0},
    "Concrete_Bare": {"map": "concrete", "rough": 0.92, "colour": "#c9c5bd", "tile": 6.0},
    "Concrete_Raw": {"map": "concrete", "rough": 0.9, "colour": "#aaa69e", "tile": 8.0},
    "Concrete_Under": {"map": "concrete", "rough": 0.95, "colour": "#aca4c0", "tile": 8.0},
    "Terrace_White": {"map": "concrete", "rough": 0.7, "colour": "#e9e6df", "tile": 10.0},
    "Fascia_Night": {"rough": 0.4, "metal": 0.2, "colour": "#26344b"},
    "Glass_Rail": {"rough": 0.12, "metal": 0.1, "colour": "#b9c7d2", "alpha": 0.42},
    "Glass_Curtain": {"map": "curtain_wall", "rough": 0.12, "metal": 0.2, "colour": "#b3bec6", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (9.0, 7.0)},
    "Slat_Blue": {"rough": 0.38, "colour": "#1c4c98"},
    "Slat_Violet": {"rough": 0.38, "colour": "#5b2f72"},
    "Slat_Claret": {"rough": 0.38, "colour": "#9b1f3d"},
    "Ring_Steel": {"rough": 0.45, "metal": 0.4, "colour": "#3c4249"},
    "Roof_Green": {"map": "grass", "rough": 0.95, "colour": "#6d8a4a", "tile": 14.0},
    "Flats_Stone": {"map": "flats_front", "rough": 0.9, "colour": "#e3d6c2", "tile": (12.0, 12.0)},
    "Flats_Brick": {"map": "flats_front", "rough": 0.9, "colour": "#c08a6c", "tile": (12.0, 12.0)},
    "Flats_White": {"map": "flats_front", "rough": 0.9, "colour": "#f1eee8", "tile": (12.0, 12.0)},
    "Roof_Deck": {"map": "tarmac", "rough": 0.95, "colour": "#a99a88", "tile": 12.0},
    "Road_Line": {"rough": 0.8, "colour": "#d9d7d0"},
}

STREET = 6.0
BOWL = Oval(61.5, 43.5, 21.0, 2.4, 1.8)
L = BOWL.length
DOORS = 42  # aisles in the lower tier
UPPER_DOORS = 48

LOWER = rake(23, 0.88, 1.0, 0.22, 0.36)
MIDDLE = rake(30, 0.88, 9.6, 0.38, 0.47, d0=21.4)
TOP = rake(26, 0.88, 29.8, 0.56, 0.64, d0=48.6)
RIM = back(TOP)  # 71.5 m back and 44.5 m up
RING_D, RING_Y = 75.6, 47.6

# The terraces outside: how far behind the front row, and how high.
TERRACES = [(62.0, 12.6), (68.0, 20.8), (73.0, 29.6)]
CORE = 55.0  # the wall behind the walkways


def deep(front, under):
    return lambda k: front + (under - front) * k**1.2


def at(s, d, y):
    x, z = BOWL.at(s, d)
    return np.array([x, y, z])


def blocks(edges, half, sections, away=lambda s: 0):
    """Seats between aisles all the way round, and one empty piece that closes the ring."""
    out = []
    for i, a in enumerate(edges):
        b = edges[i + 1] if i + 1 < len(edges) else edges[0] + L
        lo = lambda d, a=a: a + half / BOWL.stretch(a, d)
        hi = lambda d, b=b: b - half / BOWL.stretch(b, d)
        out.append(Block(lo, hi, int(i * sections / len(edges)), away((a + b) / 2)))
    end = lambda d: edges[0] + L + half / BOWL.stretch(edges[0], d)
    return [*out, Block(end, end, 0)]


def visitors(s):
    """Visiting fans: the far corner on the left, and the blocks on either side for bigger games."""
    a, b = BOWL.parts["corner_fl"]
    if a - 4 < s % L < b + 2:
        return 0x10
    return 0x20 if a - 26 < s % L < b + 24 else 0


def patches(edges, rows, seed):
    """Blue and claret in big uneven pieces, as the seats were laid."""
    rng = np.random.default_rng(seed)
    n = len(edges)
    run, colour, plan = 0, 0, []
    for i in range(n):
        if run == 0:
            run, colour = int(rng.integers(2, 5)), 1 - colour
        plan.append(colour)
        run -= 1
    shift = [0, 1, 1, 2, 3, 3]

    def pick(j, i):
        step = shift[min(len(shift) - 1, i * len(shift) // rows)]
        return "Seats_Claret" if plan[(j + step) % n] else "Seats_Blue"

    return pick


# --------------------------------------------------------------------------
def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    whole = (0.0, L)
    edges = BOWL.even(DOORS)
    tier(m, BOWL, LOWER, blocks(edges, 0.6, DOORS), crowd, seat=patches(edges, len(LOWER), 5), aisle="Aisle_Grey", ao=deep(1, 0.7), low=low, pitch=0.8)
    band(m, BOWL, *whole, 0, -0.1, 0, LOWER[0].y + 0.25, "Concrete_Dark", shade=0.7)
    d, y = back(LOWER)
    # The gap under the second tier stays in the dark.
    band(m, BOWL, *whole, d, y, d + 4.5, y, "Concrete_Dark", shade=0.42)
    band(m, BOWL, *whole, d + 4.5, y, d + 4.5, 11.4, "Void")

    f, y = MIDDLE[0].d - 0.55, MIDDLE[0].y
    band(m, BOWL, *whole, f + 0.2, y - 1.5, d + 4.5, y - 0.3, "Concrete_Dark", shade=0.35)
    band(m, BOWL, *whole, f, y - 1.5, f, y - 1.0, "Fascia_Night")
    ribbon(m, f - 0.04, y - 1.0, y + 0.15)
    band(m, BOWL, *whole, f, y + 0.15, f, y + 0.85, "Glass_Rail")
    band(m, BOWL, *whole, f, y + 0.85, f + 0.12, y + 0.85, "Steel_Grey")
    edges = BOWL.even(UPPER_DOORS)
    ways = [Way(s, 1.15, 9, 12) for s in edges]
    tier(m, BOWL, MIDDLE, blocks(edges, 0.4, DOORS, visitors), crowd, seat=patches(edges, len(MIDDLE), 12), aisle="Aisle_Grey", ways=ways, index=1, ao=deep(0.98, 0.62), low=low, pitch=0.8)
    for w in ways:
        way_in(m, BOWL, MIDDLE, w, frame="Concrete_Light", shade=0.86)

    # Two rings of boxes, each under a dark blue fascia.
    d, y = back(MIDDLE)
    band(m, BOWL, *whole, d, y, d + 1.6, y, "Concrete_Dark", shade=0.5)
    band(m, BOWL, *whole, d + 1.6, y, d + 1.6, y + 2.7, "Glass_Exec_Box")
    band(m, BOWL, *whole, d + 1.6, y + 2.7, d + 0.4, y + 2.7, "Concrete_Dark", shade=0.4)
    band(m, BOWL, *whole, d + 0.4, y + 2.7, d + 0.4, y + 3.9, "Fascia_Night")
    band(m, BOWL, *whole, d + 0.4, y + 3.9, d + 1.8, y + 3.9, "Concrete_Dark", shade=0.6)
    band(m, BOWL, *whole, d + 1.8, y + 3.9, d + 1.8, y + 6.5, "Glass_Exec_Box")
    band(m, BOWL, *whole, d + 1.8, y + 6.5, TOP[0].d - 0.5, y + 6.5, "Concrete_Dark", shade=0.4)
    top_tier(m, y + 6.5, low)


def ribbon(m: Mesh, d, y0, y1):
    """The thin screen round the front of the second tier. The game paints its sponsors on it."""
    keep = m.node
    m.at("Hook_LED_Ribbon")
    band(m, BOWL, 0.0, L, d, y0, d, y1, "LED_Perimeter", uv=1.0)
    m.at(keep)


def top_tier(m: Mesh, y_soffit, low):
    """Bare steps, small ways in, and seats in the first part to get them."""
    whole = (0.0, L)
    f, y = TOP[0].d - 0.5, TOP[0].y
    band(m, BOWL, *whole, f, y_soffit, f, y - 0.2, "Fascia_Night")
    band(m, BOWL, *whole, f, y - 0.2, f, y + 0.95, "Concrete_Bare", shade=0.98)
    band(m, BOWL, *whole, f, y + 0.95, f + 0.5, y + 0.95, "Concrete_Bare")
    # The steps: treads catch the light, risers sit in shade.
    every = 2 if low else 1
    cuts = BOWL.cuts(0.0, L)
    lines, shades = [], []
    for r in TOP[::every]:
        go, rise = r.go * every, r.rise * every
        k = 1 - 0.18 * (r.d - TOP[0].d) / (TOP[-1].d - TOP[0].d)
        lines += [(r.d, r.y), (r.d + go, r.y), (r.d + go, r.y + rise)]
        shades += [k, k * 0.82, k * 0.6]
    grid = [[at(s, d, y) for s in cuts] for d, y in lines]
    for a in range(len(lines) - 1):
        if a % 3 == 2:
            continue
        m.grid("Concrete_Bare", grid[a : a + 2], shade=[[shades[a]] * len(cuts), [shades[a] if a % 3 == 0 else shades[a + 1]] * len(cuts)])
    doors = BOWL.even(UPPER_DOORS)
    for s in doors:
        hatch(m, s, 7, 4)
        if not low:
            for r0 in (0, 11):
                stair(m, s, r0, 7 if r0 == 0 else 26)
    # Seats so far: plain rows along the Lateral, still without anyone in them.
    a, b = BOWL.parts["far"]
    mid = (a + b) / 2
    near = sorted(s for s in doors if abs(s - mid) < 30)
    fitted = [Block(p + 0.4, q - 0.4, 0) for p, q in zip(near[:-1], near[1:])]
    tier(m, BOWL, TOP[2:19], fitted, None, seat="Seats_Claret", tread="Concrete_Bare", aisle="Concrete_Bare", ways=[Way(s, 1.3, 5, 9) for s in near], ao=deep(0.95, 0.8), low=low, pitch=0.8)
    d, y = RIM
    band(m, BOWL, *whole, d, y, d, y + 1.2, "Concrete_Bare", shade=0.8)
    band(m, BOWL, *whole, d, y + 1.2, d + 0.5, y + 1.2, "Concrete_Bare")
    band(m, BOWL, *whole, d + 0.5, y + 1.2, d + 0.5, y - 1.2, "Concrete_Raw", shade=0.9)


def hatch(m: Mesh, s, row, rows):
    """A door in a small concrete box that stands out of the steps."""
    h = 1.15 / BOWL.stretch(s, TOP[row].d)
    r0, r1 = TOP[row], TOP[row + rows]
    y0, y1 = r0.y, r0.y + 2.5
    a, b = at(s - h, r0.d, 0), at(s + h, r0.d, 0)
    c, d = at(s + h, r1.d, 0), at(s - h, r1.d, 0)
    up = lambda p, y: (p[0], y, p[2])
    m.quad("Void", up(a, y0), up(b, y0), up(b, y1 - 0.25), up(a, y1 - 0.25))
    m.quad("Concrete_Bare", up(a, y1 - 0.25), up(b, y1 - 0.25), up(b, y1 + 0.5), up(a, y1 + 0.5), shade=0.95)
    m.quad("Concrete_Bare", up(a, y1 + 0.5), up(b, y1 + 0.5), up(c, y1 + 0.5), up(d, y1 + 0.5))
    for p, q in ((a, d), (b, c)):
        m.quad("Concrete_Bare", up(p, y0), up(q, r1.y), up(q, y1 + 0.5), up(p, y1 + 0.5), shade=0.8)


def stair(m: Mesh, s, r0, r1):
    """The worn line of an aisle, a little prouder than the steps."""
    a, b = TOP[r0], TOP[min(r1, len(TOP)) - 1]
    h0, h1 = 0.55 / BOWL.stretch(s, a.d), 0.55 / BOWL.stretch(s, b.d)
    y = lambda r: r.y + r.rise * 0.72
    m.quad("Concrete_Raw", at(s - h0, a.d, y(a)), at(s + h0, a.d, y(a)), at(s + h1, b.d, y(b)), at(s - h1, b.d, y(b)), shade=0.92)


# --------------------------------------------------------------------------
def quarter(name):
    """The stretch of ring that belongs to one side of the ground, corners shared halfway."""
    p = BOWL.parts
    mid = {k: (p[k][0] + p[k][1]) / 2 for k in ("corner_nl", "corner_fl", "corner_fr", "corner_nr")}
    return {
        "Near": (mid["corner_nr"] - L, mid["corner_nl"]),
        "Left": (mid["corner_nl"], mid["corner_fl"]),
        "Far": (mid["corner_fl"], mid["corner_fr"]),
        "Right": (mid["corner_fr"], mid["corner_nr"]),
    }[name]


def crown(m: Mesh, low: bool):
    """The compression ring on its 46 posts, with the lamps under it. It stands where a roof would."""
    n = 46
    for name in bundle.ROOFS:
        m.at(f"Cutaway_{name}_Roof")
        a, b = quarter(name)
        cuts = BOWL.cuts(a, b)
        for d, y, r in ((RING_D, RING_Y, 0.78), (RING_D - 1.9, RING_Y + 1.5, 0.4)):
            m.tube("Ring_Steel", [at(s, d, y) for s in cuts], r, sides=5 if low else 8)
        marks = [s for k in range(-n, 2 * n) if a <= (s := (k + 0.5) * L / n) < b]
        for s in marks:
            m.beam("Ring_Steel", at(s, RIM[0] + 0.3, RIM[1] - 0.5), at(s, RING_D - 0.3, RING_Y - 0.6), 0.34, 5)
            m.beam("Ring_Steel", at(s, RING_D, RING_Y), at(s, RING_D - 1.9, RING_Y + 1.5), 0.2, 4)
            m.beam("Ring_Steel", at(s, RIM[0] + 0.2, RIM[1] + 0.9), at(s, RIM[0] - 1.0, RIM[1] + 3.0), 0.12, 3)
        band(m, BOWL, a, b, RIM[0] - 0.9, RIM[1] + 2.6, RIM[0] - 0.9, RIM[1] + 2.95, "Ring_Steel")
        # Lamps, close together all the way round.
        step = 7.4 if low else 3.7
        count = int((b - a) / (step / 2))
        for k in range(count):
            s = a + (k + 0.5) * (b - a) / count
            half = 0.62 / BOWL.stretch(s, RIM[0])
            p, q = at(s - half, RIM[0] - 1.05, RIM[1] + 2.3), at(s + half, RIM[0] - 1.05, RIM[1] + 2.3)
            u, v = at(s + half, RIM[0] - 0.7, RIM[1] + 3.2), at(s - half, RIM[0] - 0.7, RIM[1] + 3.2)
            m.quad("Floodlight_Emissive", p, q, u, v)


def outside(m: Mesh, low: bool):
    """Three pale terraces that step out as they rise, on concrete piers, with coloured slats between them."""
    m.at("Bowl_Structure")
    whole = (0.0, L)
    # The wall behind the walkways.
    band(m, BOWL, *whole, CORE, STREET - 0.2, CORE, STREET + 5.2, "Glass_Curtain", shade=0.8)
    band(m, BOWL, *whole, CORE, STREET + 5.2, CORE, TERRACES[-1][1], "Concrete_Raw", shade=0.5)
    for k, (d, y) in enumerate(TERRACES):
        band(m, BOWL, *whole, CORE, y, d, y, "Terrace_White", shade=0.85)
        band(m, BOWL, *whole, CORE, y - 1.0, d - 0.6, y - 1.3, "Concrete_Under", shade=0.6)
        band(m, BOWL, *whole, d - 0.6, y - 1.3, d, y - 0.9, "Terrace_White", shade=0.8)
        band(m, BOWL, *whole, d, y - 0.9, d + 0.25, y + 0.9, "Terrace_White")
        band(m, BOWL, *whole, d + 0.25, y + 0.9, d - 0.15, y + 0.9, "Terrace_White")
        band(m, BOWL, *whole, d + 0.05, y + 0.9, d + 0.05, y + 1.5, "Glass_Rail")
    # The third tier's underside leans out over the last terrace.
    band(m, BOWL, *whole, CORE + 1.0, TERRACES[-1][1] + 0.6, RIM[0] + 0.5, RIM[1] - 1.2, "Concrete_Under", shade=0.95)
    n = 46
    for k in range(n):
        s = (k + 0.5) * L / n
        # A raking beam, a post for the steel ring and a pier down to the street.
        fin(m, s, [(CORE + 1.0, 30.0), (RIM[0], 43.6), (RIM[0], 41.6), (CORE + 3.0, 29.4)], 0.55, "Concrete_Raw")
        m.beam("Ring_Steel", at(s, 70.6, 29.6), at(s, RING_D - 0.2, RING_Y - 0.5), 0.4, 5)
        fin(m, s, [(66.4, STREET - 0.2), (63.4, STREET - 0.2), (57.5, 11.4), (61.6, 11.4)], 1.1, "Terrace_White")
        for (d0, y0), (d1, y1) in zip(TERRACES[:-1], TERRACES[1:]):
            m.beam("Terrace_White", at(s, d0 - 2.2, y0), at(s, d1 - 2.6, y1 - 1.1), 0.42, 4, round_=False)
    slats(m, low)


def fin(m: Mesh, s, profile, half, material):
    """An upright slab across the ground's edge, from a list of (depth, height) corners."""
    h = lambda d: half / BOWL.stretch(s, d)
    sides = [[at(s + e * h(d), d, y) for d, y in profile] for e in (-1, 1)]
    for q in sides:
        m.polygon(material, q, shade=0.86)
    n = len(profile)
    for i in range(n):
        j = (i + 1) % n
        m.quad(material, sides[0][i], sides[1][i], sides[1][j], sides[0][j])


def slats(m: Mesh, low: bool):
    """Leaning ceramic slats, blue on one side of the ground and claret on the other.

    They hang along both sides so far. The ends are still waiting for theirs."""
    p = BOWL.parts
    spans = [(p["corner_nr"][0] + 8 - L, p["corner_nl"][1] - 8), (p["corner_fl"][0] + 8, p["corner_fr"][1] - 8)]
    step = 1.5 if low else 0.75
    rng = np.random.default_rng(57)
    for (d0, y0), (d1, y1) in zip(TERRACES[:-1], TERRACES[1:]):
        for a, b in spans:
            count = int((b - a) / step)
            for k in range(count):
                u = (k + 0.5) / count
                s = a + (b - a) * u
                tone = u + rng.uniform(-0.16, 0.16)
                name = "Slat_Blue" if tone < 0.4 else "Slat_Violet" if tone < 0.6 else "Slat_Claret"
                w = (0.42 if not low else 0.8) / BOWL.stretch(s, d0)
                lean = 0.55
                # Each turns a little out of the wall, so the row shows its depth.
                m.quad(name, at(s - w, d0 + 0.05, y0 + 1.5), at(s + w, d0 + 0.75, y0 + 1.5), at(s + w + lean, d1 - 0.1, y1 - 0.9), at(s - w + lean, d1 - 0.8, y1 - 0.9), shade=rng.uniform(0.85, 1.05))


def scoreboards(m: Mesh):
    """Two screens over the boxes, in opposite corners."""
    m.at("Bowl_Structure")
    for name, part in (("NW", "corner_fl"), ("SE", "corner_nr")):
        s = sum(BOWL.parts[part]) / 2
        mid, yaw = at(s, 45.6, 0), BOWL.yaw(s)
        across = np.array([math.cos(yaw), 0, -math.sin(yaw)])
        inward = np.array([math.sin(yaw), 0, math.cos(yaw)])
        for off, pad, hook in ((0.0, 0.45, None), (0.3, 0.0, name)):
            a, b = mid + inward * off - across * (8.4 + pad), mid + inward * off + across * (8.4 + pad)
            y0, y1 = 23.4 - pad, 29.0 + pad
            q = [(a[0], y0, a[2]), (b[0], y0, b[2]), (b[0], y1, b[2]), (a[0], y1, a[2])]
            screen(m, hook, *q) if hook else m.quad("Steel_Dark", *q)
        for e in (-6, 0, 6):
            foot = mid + across * e
            m.beam("Steel_Dark", (foot[0], 20.6, foot[2]), (foot[0], 24.0, foot[2]), 0.2, 4)


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    """The open plaza with its low green-roofed halls, trees, streets and the flats beyond."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1957)
    y = STREET - 0.1
    apron(m, "Paving", [outline(BOWL, 54.5), outline(BOWL, 92.0)], y)
    apron(m, "Paving", [outline(BOWL, 92.0), outline(BOWL, 112.0)], y, shade=0.93)
    apron(m, "Asphalt", [outline(BOWL, 112.0), outline(BOWL, 126.0)], y + 0.02)
    apron(m, "Road_Line", [outline(BOWL, 118.7), outline(BOWL, 119.1)], y + 0.06)
    apron(m, "Paving", [outline(BOWL, 126.0), outline(BOWL, 230.0)], y, shade=0.8)
    # Lawns between the paths.
    for k in range(18):
        s = (k + 0.5) * L / 18
        if k % 3 == 1:
            continue
        h = 5.6
        plan = [BOWL.at(s - h, 95), BOWL.at(s + h * 0.7, 93), BOWL.at(s + h * 0.8, 108), BOWL.at(s - h * 0.6, 110)]
        m.slab("Grass_Park", plan, y + 0.1)
    # Low angular halls with planted roofs.
    halls = []
    for k, size in ((1, 1.0), (4, 0.8), (7, 1.15), (10, 0.9), (13, 1.0), (16, 0.85)):
        s = (k + 0.5) * L / 18
        h = 6.2 * size
        plan = [BOWL.at(s - h, 90), BOWL.at(s + h * 0.5, 87), BOWL.at(s + h, 101), BOWL.at(s - h * 0.4, 107)]
        high = [y + 5.0, y + 8.6, y + 6.0, y + 3.6]
        m.block("Terrace_White", plan, y, high, drop="yY", skip={}, shade=0.95)
        grown = [np.array(p) + (np.array(p) - np.mean(plan, axis=0)) * 0.07 for p in plan]
        m.slab("Roof_Green", grown, [v + 0.15 for v in high])
        front = [np.array(p) + (np.array(p) - np.mean(plan, axis=0)) * 0.015 for p in plan]
        for i, tall in enumerate((3.9, 4.6, 2.8, 2.6)):
            a, b = front[i], front[(i + 1) % 4]
            m.wall("Glass_Curtain", [a + (b - a) * 0.08, a + (b - a) * 0.92], y + 0.3, y + tall)
        halls.append(np.mean(plan, axis=0))
    # The streets of flats around, all of one height, as the city was laid out.
    fronts = ("Flats_Stone", "Flats_Brick", "Flats_White")
    for ring_, count, base in ((146.0, 26, 21.0), (182.0, 30, 25.0)):
        for k in range(count):
            s = (k + rng.uniform(0.35, 0.65)) * L / count
            x, z = BOWL.at(s, ring_)
            w = L / count * BOWL.stretch(s, ring_) * rng.uniform(0.62, 0.86)
            flats(m, fronts[int(rng.integers(3))], "Roof_Deck", x, z, w, rng.uniform(14, 20), y, base + 3.0 * int(rng.integers(-2, 3)), -BOWL.yaw(s), rng.uniform(0.86, 1.0))
    for k in range(26 if low else 64):
        s = rng.uniform(0, L)
        x, z = BOWL.at(s, rng.choice([97.0, 104.0, 109.5, 128.5]) + rng.uniform(-1, 1))
        if any(math.hypot(x - hx, z - hz) < 14 for hx, hz in halls):
            continue
        m.tree(x, z, y, rng.uniform(7, 11), rng)


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-52.5, -40.6), (52.5, -40.6)])
    pitch_boards(m, "Right", [(58.6, -34.5), (58.6, 34.5)])
    pitch_boards(m, "Left", [(-58.6, 34.5), (-58.6, -34.5)])
    pitch_boards(m, "Near", [(49.0, 41.0), (17.5, 41.0)])
    pitch_boards(m, "Near_Left", [(-17.5, 41.0), (-49.0, 41.0)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    crown(m, low)
    outside(m, low)
    scoreboards(m)
    site(m, low)
    return m, crowd


META = {
    "name": "Nou Camp",
    "aliases": ["Camp Nou", "Spotify Camp Nou", "Estadi Camp Nou", "Estadio Camp Nou"],
    "clearance": {"clearance_x": 6.1, "clearance_z": 6.6},
    "capacity": 62652,
    "nameless": True,
    "cameras": {
        "stadium_pan": {"orbit_radius": 58.0, "height_y": 27.0, "target_y": 15.0, "start_angle_deg": 50.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [0.0, 2.8, -22.0], "aim": [0.0, 4.6, -50.0]},
        "crowd_away": {"pos": [-30.0, 3.4, -10.0], "aim": [-66.0, 14.0, -52.0]},
    },
    "led_boards": [
        {"node": "Hook_LED_Far", "repeat_x": 3.0},
        {"node": "Hook_LED_Right", "repeat_x": 2.0},
        {"node": "Hook_LED_Left", "repeat_x": 2.0},
        {"node": "Hook_LED_Near", "repeat_x": 1.0},
        {"node": "Hook_LED_Near_Left", "repeat_x": 1.0},
        {"node": "Hook_LED_Ribbon", "repeat_x": 18.0},
    ],
    "emissive_night": [
        {"material": "Floodlight_Emissive", "day": 0.12, "night": 4.5},
        {"material": "Glass_Exec_Box", "day": 0.08, "night": 1.0},
        {"material": "Glass_Curtain", "day": 0.0, "night": 0.8},
    ],
    "no_shadow_cast": ["Glass_Rail", "Glass_Exec_Box", "Floodlight_Emissive", bundle.SITE],
    # The street, and half the size of the opening in it that the stands cover, for the Club Estate.
    "estate": {"street": STREET, "well": [82.0, 63.5], "hide": [bundle.SITE]},
    "floodlights": [[-44.0, 45.0, -92.0], [44.0, 45.0, -92.0], [-44.0, 45.0, 92.0], [44.0, 45.0, 92.0]],
}


def pictures() -> dict[str, Image.Image]:
    return {**textures.standard(), "flats_front": textures.windows(4, 4, wall=(236, 236, 236), pane=(72, 80, 88), frame=(206, 206, 206))}


if __name__ == "__main__":
    played = [(105.0, 68.0)]
    bundle.write(build, pictures(), slug="nou-camp", half=(52.5, 34.0), meta=META, played=played, out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
