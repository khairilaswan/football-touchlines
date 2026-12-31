#!/usr/bin/env python3
"""Builds the Metropolitano bundle: `python3 tools/stadiums/metropolitano/build.py`.

The ground in the east of Madrid: a sunken red bowl round the great concrete arch of the old
athletics stand, under a white fabric roof that hangs between two rings like the wheel of a
bicycle. The rim of the roof and its opening follow the state's air photos, and the stands were
measured in photos of matches in 2025, which were only looked at. The cameras sit in the old
stand in the west, so the far side of the TV picture is the east, the left end is north and the
right end is south.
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
from groundkit.oval import Oval, apron, flats, outline, ringed  # noqa: E402
from groundkit.stands import WAY_OUT, Block, Crowd, Ring, Row, Way, back, band, pitch_boards, players_way_out, rake, screen, tier, underlay, way_in, way_out  # noqa: E402

MATERIALS = {
    **COMMON,
    "Seats_Red": {**SEATED, "colour": "#b3172b"},
    "Seats_White": {**SEATED, "colour": "#e6e3e0"},
    "Seats_Dark": {**SEATED, "colour": "#7c1322"},
    "Aisle_Grey": {"map": "aisle_plain", "rough": 0.85, "colour": "#b9b4a8", "tile": 1.0},
    "Parapet": {"map": "concrete", "rough": 0.8, "colour": "#cfcabd", "tile": 7.0},
    "Wall_Slots": {"map": "slots", "rough": 0.85, "colour": "#d5cfbf", "tile": (14.4, 9.6)},
    "Wall_Plain": {"map": "concrete", "rough": 0.85, "colour": "#cbc5b5", "tile": 8.0},
    "Arch_Rib": {"map": "concrete", "rough": 0.85, "colour": "#b7b0a1", "tile": 7.0},
    "Under_Steps": {"map": "louvres", "rough": 0.95, "colour": "#8d8779", "tile": 6.4},
    "Membrane": {"map": "fabric", "rough": 0.5, "colour": "#f0f0ec", "glow": "#fff4ea", "tile": (9.0, 9.0)},
    "Membrane_Under": {"map": "fabric", "rough": 0.8, "colour": "#d9d3c6", "glow": "#cfc6b6", "tile": (9.0, 9.0)},
    "Canopy_Under": {"map": "fabric", "rough": 0.85, "colour": "#8d8373", "glow": "#6d6456", "tile": (9.0, 9.0)},
    "Mesh_Panel": {"rough": 0.8, "metal": 0.1, "colour": "#a08f78", "glow": "#6f6250"},
    "Ring_Beige": {"rough": 0.6, "metal": 0.05, "colour": "#cbbda6", "glow": "#8d8272"},
    "Ring_Steel": {"rough": 0.5, "metal": 0.2, "colour": "#b5ad9e"},
    "Cable": {"rough": 0.5, "metal": 0.3, "colour": "#57524b"},
    "Rim_Red": {"rough": 0.45, "colour": "#a80f26"},
    "Box_Glass": {"map": "box_fronts", "rough": 0.14, "metal": 0.1, "colour": "#8f8a86", "glow": "#ffffff", "glow_map": "box_lights", "tile": (12.0, 3.4)},
    "Room_Glass": {"map": "curtain_wall", "rough": 0.14, "metal": 0.2, "colour": "#4f565b", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (12.0, 6.0)},
    "Desk": {"rough": 0.6, "colour": "#b9b6ae"},
    "Rail": {"rough": 0.5, "metal": 0.3, "colour": "#4c4f54"},
    "Lamp_Bar": {"rough": 0.6, "metal": 0.3, "colour": "#55595f"},
    "Shutter": {"map": "ribbed", "rough": 0.6, "metal": 0.2, "colour": "#b9bcbd", "tile": 1.6},
    "Band_Red": {"rough": 0.5, "colour": "#c01f2e"},
    "Drum": {"map": "ribbed", "rough": 0.5, "metal": 0.3, "colour": "#9ea4a6", "tile": 3.0},
    "Deck": {"map": "paving", "rough": 0.9, "colour": "#c4beb3", "tile": 12.0},
    "Street": {"map": "tarmac", "rough": 0.95, "colour": "#77787a", "tile": 14.0},
    "Dry_Ground": {"map": "tarmac", "rough": 0.95, "colour": "#cdbb98", "tile": 40.0},
    "Dry_Grass": {"map": "grass", "rough": 0.95, "colour": "#a3946a", "tile": 26.0},
    "Garden": {"map": "grass", "rough": 0.95, "colour": "#5d7040", "tile": 18.0},
    "Car_Park": {"map": "bays", "rough": 0.95, "colour": "#a3a3a3", "tile": (20.0, 27.0)},
    "Motorway": {"map": "lanes", "rough": 0.95, "colour": "#66676b", "tile": (30.0, 24.0)},
    "Flats_Brick": {"map": "brick_front", "rough": 0.9, "tile": (13.0, 13.0)},
    "Flats_Roof": {"map": "slates", "rough": 0.8, "colour": "#b4a99a", "tile": 8.0},
    "Shed_Roof": {"map": "ribbed", "rough": 0.7, "colour": "#a7aca9", "tile": 26.0},
    "Shell_Frame": {"map": "floors", "rough": 0.85, "colour": "#d2ccc0", "tile": (26.0, 16.0)},
}

DECK = 15.0  # the platform round the ground, above the pitch
STREET = 9.5  # the streets below it

FRONT = Oval(61.8, 44.6, 6.0, 3.5, 3.4, (12, 8, 8))
L = FRONT.length
WHOLE = (0.0, L)
P = FRONT.parts

LOWER = rake(26, 0.76, 0.9, 0.24, 0.42, d0=0.8)
MIDDLE = rake(12, 0.8, 12.0, 0.46, 0.54, d0=21.4)
# These lie behind a line of their own, which follows the roof.
SHELF = [Row(-1.7, 18.7, 0.9, 0.42), Row(-0.8, 19.12, 0.9, 0.42), Row(0.1, 19.54, 0.9, 0.42)]
EXTRA = rake(4, 0.77, 20.6, 0.47, 0.47, d0=-0.6)
UPPER = rake(9, 0.8, 22.5, 0.46, 0.48, d0=2.5)
HIGH = rake(20, 0.75, 27.3, 0.5, 0.66, d0=11.3)
OLD = rake(12, 0.86, 21.6, 0.5, 0.53, d0=32.4)  # the lower part of the old stand's upper tier
OLD_HIGH = rake(27, 0.86, 28.4, 0.54, 0.6, d0=43.9)


# --------------------------------------------------------------------------
# The roof on plan: how far its rim and its opening lie from the middle, every ten degrees from the right end.
CX, CZ = 0.0, 2.0
RIM = [144.3, 144.7, 145.0, 143.8, 141.5, 138.0, 133.8, 129.5, 127.0, 126.0]
OPEN = [70.6, 69.9, 68.3, 65.7, 62.1, 58.0, 54.8, 52.3, 51.0, 50.7]
SPOKES = 96


def loop(quarter, count=SPOKES, inset=0.0):
    """`count` places all the way round, the same way apart, from the tunnel leftwards, and their outward normals."""
    deg = np.arange(0, 100, 10)
    full = np.concatenate([quarter, quarter[-2::-1], quarter[1:], quarter[-2:0:-1]])
    a = np.arange(0, 360, 10)
    c = np.fft.rfft(full)
    t = np.linspace(0, 2 * math.pi, 1441)
    r = sum((np.real(v) * np.cos(k * t) - np.imag(v) * np.sin(k * t)) * (1 if k in (0, len(a) // 2) else 2) for k, v in enumerate(c[:12])) / len(a)
    assert len(full) == len(a) and len(deg) == 10
    # Angles run from the near side leftwards, as places on the front line do.
    p = np.stack([-np.sin(t) * np.interp((90 - np.degrees(t)) % 360, np.degrees(t), r), np.cos(t) * np.interp((90 - np.degrees(t)) % 360, np.degrees(t), r)], 1)
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    at = np.linspace(0, run[-1], count + 1)
    q = np.stack([np.interp(at, run, p[:, k]) for k in (0, 1)], 1)
    g = np.roll(q[:-1], -1, 0) - np.roll(q[:-1], 1, 0)
    n = np.stack([-g[:, 1], g[:, 0]], 1)
    n *= np.sign((n * q[:-1]).sum(1))[:, None]
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    return q[:-1] + [CX, CZ] - n * inset, n


RIM_AT, RIM_N = loop(RIM)
OPEN_AT, OPEN_N = loop(OPEN)
RING_AT = RIM_AT - RIM_N * 14.5  # the compression ring stands on the outer walls


def wave(ends, sides):
    """A height that swings from the ends to the sides, for every spoke."""
    q = RIM_AT - [CX, CZ]
    turn = np.arctan2(abs(q[:, 1]) / 126.0, abs(q[:, 0]) / 144.3)
    return ends + (sides - ends) * np.sin(turn) ** 2


RIM_Y, RING_LOW, RING_TOP = wave(32.0, 50.0), wave(37.0, 45.6), wave(44.2, 52.6)
SOFFIT, LAMPS, SHOW0, SHOW1 = 39.3, 40.75, 41.7, 46.1


def side_of(k):
    x, z = OPEN_AT[k % SPOKES] - [CX, CZ]
    return ("Near" if z > 0 else "Far") if abs(z) / 50.7 > abs(x) / 70.6 else "Right" if x > 0 else "Left"


SIDE = [side_of(k) for k in range(SPOKES)]


def near(line, x, z):
    """The place on a front line whose spoke runs closest to a point."""
    s = np.linspace(0, line.length, 2400, endpoint=False)
    p = np.array([line.at(v, 0) for v in s])
    n = np.array([line.at(v, 1) for v in s]) - p
    d = ((np.array([x, z]) - p) * n).sum(1)
    return float(s[np.argmin(((p + n * d[:, None] - [x, z]) ** 2).sum(1) + (d < -20) * 1e6)])


def hit(origin, along, line):
    """How far from `origin` a ray first meets a closed line of places."""
    a, b = line - origin, np.roll(line, -1, 0) - origin
    sa, sb = a[:, 0] * along[1] - a[:, 1] * along[0], b[:, 0] * along[1] - b[:, 1] * along[0]
    far = []
    for i in np.nonzero((sa * sb <= 0) & (abs(sa - sb) > 1e-9))[0]:
        f = sa[i] / (sa[i] - sb[i])
        t = float((a[i] + (b[i] - a[i]) * f) @ along)
        if t > 0:
            far.append(t)
    return min(far)


OUTER = RIM_AT - RIM_N * 13.0  # the outer wall
# The new upper tier has a front line of its own, 27 m inside the ring that the roof hangs from.
HALL = Ring(np.concatenate([RING_AT, RING_AT[:1]]) - np.concatenate([RIM_N, RIM_N[:1]]) * 27, np.concatenate([RIM_N, RIM_N[:1]]))
H = HALL.length


def to_hall(s, e):
    """How far behind the bowl's front the line `e` of the upper tier lies."""
    p = FRONT.at(s, 0)
    n = FRONT.at(s, 1) - p
    line = np.array([HALL.at(v, e) for v in HALL.k[:-1]])
    return hit(p, n / np.linalg.norm(n), line) / np.linalg.norm(n)


# --------------------------------------------------------------------------
# The old stand fills the near side; its two ends open like a fan. The new upper tier takes the other three sides.
BEND = np.linspace(P["corner_nl"][0] - 20, P["corner_nl"][1] + 20, 400)
LEAN = np.array([math.degrees(math.atan2(n[1], -n[0])) for n in (FRONT.at(v, 1) - FRONT.at(v, 0) for v in BEND)])


def corner(deg):
    """The place on the front in the near left corner whose line runs `deg` degrees off the left end's axis."""
    return float(np.interp(deg, LEAN[::-1], BEND[::-1]))


def old_end(d):
    """Half the width of the old stand's upper tier along the front line, by depth."""
    return corner(52) - 0.08 * (d - 32) / FRONT.stretch(corner(52), d)


# Its two ends: a stair leans back towards the old stand as the rows climb. These places were measured from two photos.
FOOT, HOOK = near(HALL, -90.4, 54.3), near(HALL, -97.0, 70.2)
FORE = near(HALL, -96.9, 43.9)  # up to here the end of the tier reaches further forward
GLASS = near(HALL, -114.4, 43.2)  # and up to here a screen and some rooms stand over it


def new_start(e):
    return FOOT + (HOOK - FOOT) * min(1.0, max(0.0, (e + 1) / 18))


def last_new(s):
    """How deep the new upper tier goes: least behind the goals, most in the middle of the far side."""
    s %= H
    if min(s, H - s) < GLASS:
        return 17.4
    x, z = HALL.at(s, 10)
    turn = math.atan2(abs(z) / 100, abs(x) / 118)
    return (20.4 + 6.0 * math.sin(turn) ** 1.5) if z < 0 else 20.4 + 2.0 * math.sin(turn) ** 1.5


ARCH = [(0, 48.6), (16, 48.0), (40, 45.6), (64, 40.8), (78, 35.0), (83, 30.5), (84.5, 27.0)]


def arch(x):
    return float(np.interp(abs(x), *zip(*ARCH)))


def last_old(s):
    """The old stand's last row lies just under its arch."""
    x = FRONT.at(s, 60)[0]
    top = arch(x) - 2.4
    ok = [r.d + r.go for r in (*OLD, *OLD_HIGH) if r.y < top]
    return ok[-1] if ok else OLD[0].d


def cut(blocks, start, stop, depth):
    """Keeps the rows between two ends that move with depth, and stops them at `depth(place)`."""
    out = []
    for b in blocks:
        def side(which, d, b=b):
            lo, hi = max(b.side("a", d), start(d)), min(b.side("b", d), stop(d))
            if hi <= lo:
                return hi if lo > start(d) else lo
            places = np.linspace(lo, hi, 25)
            ok = places[np.array([depth(v) for v in places]) >= d + 0.45]
            if len(ok) == 0:
                return lo if depth(lo) > depth(hi) else hi
            return lo if which == "a" and ok[0] == places[0] else hi if which == "b" and ok[-1] == places[-1] else ok[0 if which == "a" else -1]

        def steps(d, b=b):
            v = b.side("b", d)
            return start(d) + 0.6 < v < stop(d) - 0.6 and depth(v) >= d + 0.45

        out.append(Block(lambda d, f=side: f("a", d), lambda d, f=side: f("b", d), b.section, b.away, steps=steps))
    return out


def aisles(sides, ends, bend):
    """Places on the front line for the aisles: metres along the sides and ends, degrees round each corner."""
    mid = (P["left"][0] + P["left"][1]) / 2
    first = [*sides, *(corner(v) for v in bend), *(mid - v for v in ends[::-1])]
    out = []
    for base in (0.0, L / 2):
        out += [base + s for s in first] + [base + 2 * mid - s for s in first[::-1]]
    return sorted(v % L for v in out)


SIDES, ENDS = (6.5, 19.5, 32.5, 45.5), (7.15, 21.2, 33.0)
LOW_AISLES = aisles(SIDES, ENDS, (30, 60))
MID_AISLES = aisles((6.5, 18.5, 30.5, 43.0), ENDS, (20, 45, 70))
# Twenty-four ways in, halfway between the aisles above them. The aisles below lead straight to them.
WAYS = [H / 2 + 15.8 * (k + 0.5) for k in range(-12, 12)]
SPLIT = (FORE + WAYS[0]) / 2 - 3
TOP_AISLES = aisles((6.5, 17.5, 28.5, 39.5, 50.0), (6.5, 19.5, 31.0), (15, 27, 40, 52, 64, 76))
SECTIONS = 40


def visitors(s):
    """Visiting fans sit upstairs in the corner between the left end and the old stand."""
    return 0x10 if s < WAYS[2] else 0x20 if s < WAYS[8] else 0


VIP = 17.0


def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    # Green carpet up to the wall. Matches here use a pitch of 102 by 65 metres, so it starts further in than elsewhere.
    edge = outline(FRONT, 0.1)
    apron(m, "Verge", [edge * 0.87, edge], -0.06)
    # The front wall leaves a gap for the players' way out.
    gap = (WAY_OUT, L - WAY_OUT)
    band(m, FRONT, *gap, 0, -0.1, 0, 1.25, "Parapet", shade=0.92)
    band(m, FRONT, *gap, 0, 1.25, 0.25, 1.25, "Parapet")
    band(m, FRONT, *gap, 0.25, 1.25, 0.25, 0.8, "Parapet", shade=0.7)
    band(m, FRONT, *gap, 0.25, 0.9, LOWER[0].d, 0.9, "Concrete_Light", shade=0.8)
    out = way_out(FRONT, LOWER)
    gates = [Way(s, 2.6, 0, 12) for s in (corner(47), L - corner(47))]
    blocks = ringed(FRONT, LOW_AISLES, 0.6, SECTIONS)
    tier(m, FRONT, LOWER, blocks, crowd, seat="Seats_Red", aisle="Aisle_Grey", ways=gates + out, ao=lambda k: 1.0 - 0.3 * max(0, k - 0.6), low=low, pitch=0.76)
    if low:
        underlay(m, FRONT, *gap, LOWER[: out[0].last + 1])
        underlay(m, FRONT, *WHOLE, LOWER[out[0].last + 1 :])
    players_way_out(m, FRONT, LOWER, 4.8, "Parapet", low=low)
    for w in gates:
        way_in(m, FRONT, LOWER, w, frame="Parapet", high=4.0, parapet=1.0, shade=0.9)
    # The dark walk behind it, and the ribbon on the front of the middle tier.
    d, y = back(LOWER)
    f = MIDDLE[0].d - 0.4
    band(m, FRONT, *WHOLE, d, y, d + 3.4, y, "Concrete_Dark", shade=0.4)
    band(m, FRONT, *WHOLE, d + 3.4, y, d + 3.4, 12.6, "Void")
    band(m, FRONT, *WHOLE, f, 10.4, d + 3.5, 11.4, "Concrete_Dark", shade=0.4)
    band(m, FRONT, *WHOLE, f, 10.4, f, 12.3, "Concrete_Dark")
    band(m, FRONT, *WHOLE, f, 12.3, f + 0.2, 12.3, "Parapet")
    band(m, FRONT, *WHOLE, f + 0.2, 12.3, f + 0.2, MIDDLE[0].y, "Parapet", shade=0.7)
    m.at("Hook_LED_Ribbon")
    band(m, FRONT, *WHOLE, f - 0.05, 10.75, f - 0.05, 11.9, "LED_Perimeter", uv=1.0)
    m.at("Bowl_Structure")

    ways = [Way(s, 1.7, 3, 7) for s in MID_AISLES[:: 2]]
    blocks = ringed(FRONT, MID_AISLES, 0.6, SECTIONS)
    guests = lambda j: abs(((blocks[j].side("a", 0) + blocks[j].side("b", 0)) / 2 + L / 2) % L - L / 2) < 34
    # Plain white bands stand where the real seats spell words.
    far_ = lambda j: 8 < abs((blocks[j].side("a", 0) + blocks[j].side("b", 0)) / 2 - L / 2) < 42
    tier(m, FRONT, MIDDLE, blocks, crowd, seat=lambda j, i: "Seats_Dark" if guests(j) else "Seats_White" if far_(j) and i in (4, 5, 6) else "Seats_Red", aisle="Aisle_Grey", ways=ways, ao=lambda k: 0.95 - 0.3 * k, low=low, pitch=0.78, row0=len(LOWER))
    if low:
        underlay(m, FRONT, *WHOLE, MIDDLE)
    for w in ways:
        way_in(m, FRONT, MIDDLE, w, frame="Parapet", shade=0.8, high=2.1, parapet=0.4)
    shelf(m, crowd, low)
    new_tier(m, crowd, low)
    old_tier(m, crowd, low)
    ends(m, low)


def shelf(m: Mesh, crowd: Crowd, low: bool):
    """The boxes between the tiers: three rows on a balcony before the glass on the new sides, glass alone in the old stand."""
    d, y = back(MIDDLE)
    y0 = y + 0.3
    s = np.linspace(0, L, 73 if low else 145)
    at = lambda depth, h: np.array([(FRONT.at(v, q)[0], h, FRONT.at(v, q)[1]) for v, q in zip(s, np.broadcast_to(depth, len(s)))])
    deep = np.array([to_hall(v, 3.0) for v in s])
    m.grid("Concrete_Dark", [at(d, y), at(d, y0)], shade=0.5)
    m.grid("Concrete_Dark", [at(d, y0), at(deep, y0)], shade=0.38)
    m.grid("Void", [at(deep, y0), at(deep, 18.6)])
    # New sides.
    a, b = FORE, H - FORE
    f = SHELF[0].d - 0.5
    band(m, HALL, a, b, f, 18.1, 3.1, 18.3, "Concrete_Dark", shade=0.45)
    band(m, HALL, a, b, f, 18.1, f, 19.3, "Parapet", shade=0.95)
    band(m, HALL, a, b, f, 19.3, f + 0.2, 19.3, "Parapet")
    band(m, HALL, a, b, f + 0.2, 19.3, f + 0.2, SHELF[0].y, "Parapet", shade=0.7)
    band(m, HALL, a, b, f + 0.2, SHELF[0].y, SHELF[0].d, SHELF[0].y, "Concrete_Dark")
    count = 47 if low else 94
    edges = np.linspace(a, b, count + 1)
    blocks = [Block(lo + 0.35, hi - 0.35, int((i * SECTIONS) / count)) for i, (lo, hi) in enumerate(zip(edges[:-1], edges[1:]))]
    tier(m, HALL, SHELF, blocks, crowd, seat="Seats_Red", aisle="Aisle_Grey", ao=lambda k: 0.62 - 0.12 * k, low=low, pitch=0.86, row0=len(LOWER) + len(MIDDLE))
    e, h = back(SHELF)
    band(m, HALL, a, b, SHELF[0].d, SHELF[0].y - 0.1, e, h - 0.1, "Concrete_Dark", shade=0.4)
    band(m, HALL, a, b, e, h, 2.2, h, "Concrete_Dark", shade=0.5)
    band(m, HALL, a, b, 2.2, h, 2.2, 22.4, "Box_Glass", shade=0.9)
    if not low:
        for v in edges[1:-1]:
            m.quad("Parapet", *[(HALL.at(v, q)[0], w, HALL.at(v, q)[1]) for q, w in ((SHELF[1].d, 18.7), (2.2, 18.7), (2.2, 22.1), (SHELF[1].d, 20.4))], shade=0.5)
    for v in (a, b):
        m.quad("Parapet", *[(HALL.at(v, q)[0], w, HALL.at(v, q)[1]) for q, w in ((f, 18.1), (3.1, 18.1), (3.1, 22.6), (f, 19.9))], shade=0.75)
    # The old stand: a dark band of glass with lit rooms behind it, and plain concrete towards its ends.
    wide = old_end(30)
    f = 30.2
    band(m, FRONT, -wide, wide, f, 18.0, back(MIDDLE)[0] + 2.4, 18.1, "Concrete_Dark", shade=0.4)
    band(m, FRONT, -wide, wide, back(MIDDLE)[0] + 2.4, y, back(MIDDLE)[0] + 2.4, 18.2, "Void")
    a, b = -wide + 17, wide - 17
    band(m, FRONT, a, b, f, 18.0, f, 18.7, "Steel_Dark")
    band(m, FRONT, a, b, f + 0.1, 18.7, f + 0.1, 20.5, "Box_Glass", shade=0.8)
    band(m, FRONT, a, b, f - 0.3, 20.5, f - 0.3, 21.0, "Steel_Dark")
    band(m, FRONT, a, b, f - 0.3, 20.5, f + 0.1, 20.5, "Steel_Dark", shade=0.6)
    for p, q in ((-wide, a), (b, wide)):
        band(m, FRONT, p, q, f - 0.1, 18.0, f - 0.1, 21.1, "Parapet")
        band(m, FRONT, p, q, f - 0.1, 21.1, f + 0.3, 21.1, "Parapet")
    for v in (-wide, wide):
        m.quad("Parapet", *[(FRONT.at(v, q)[0], w, FRONT.at(v, q)[1]) for q, w in ((f - 0.1, 18.0), (32.2, 18.0), (32.2, 22.3), (f - 0.1, 21.1))], shade=0.75)


def ledge(m: Mesh, line, start, stop, d0, y0, d1, y1, name, shade=1.0):
    """A band whose two ends lie at other places at its front and at its back."""
    s = line.cuts(max(start(d0), start(d1)), min(stop(d0), stop(d1)))
    rows = []
    for d, y in ((d0, y0), (d1, y1)):
        q = [start(d), *s[1:-1], stop(d)]
        rows.append([(line.at(v, d)[0], y, line.at(v, d)[1]) for v in q])
    m.grid(name, rows, shade=shade)


def new_tier(m: Mesh, crowd: Crowd, low: bool):
    start, stop = new_start, lambda d: H - new_start(d)
    put = lambda *a, **k: ledge(m, HALL, start, stop, *a, **k)
    half = lambda v, d, side: v + side * 0.6 / HALL.stretch(v, d)
    f = UPPER[0].d - 0.5
    # The front, which steps forward and down at both ends.
    a, b = FORE, H - FORE
    band(m, HALL, a, b, f, 21.4, f + 1.8, 21.9, "Concrete_Dark", shade=0.4)
    band(m, HALL, a, b, f, 21.4, f, 23.1, "Parapet")
    band(m, HALL, a, b, f, 23.1, f + 0.25, 23.1, "Parapet", shade=1.05)
    band(m, HALL, a, b, f + 0.25, 23.1, f + 0.25, UPPER[0].y, "Parapet", shade=0.7)
    band(m, HALL, a, b, f + 0.25, UPPER[0].y, UPPER[0].d, UPPER[0].y, "Concrete_Light", shade=0.7)
    g = EXTRA[0].d - 0.4
    for one, two in ((start, lambda d: FORE), (lambda d: H - FORE, stop)):
        part = lambda *a, **k: ledge(m, HALL, one, two, *a, **k)
        part(g, 19.6, 8.0, 19.1, "Concrete_Dark", 0.5)
        part(g, 19.6, g, 21.3, "Parapet")
        part(g, 21.3, g + 0.2, 21.3, "Parapet", 1.05)
        part(g + 0.2, 21.3, g + 0.2, EXTRA[0].y, "Parapet", 0.7)
        ends_ = [Block(lambda d, o=one: o(d) + 0.6, lambda d, w=two: w(d) - 0.6, 0 if one is start else SECTIONS - 1, 0x10 if one is start else 0)]
        tier(m, HALL, EXTRA, ends_, crowd, seat="Seats_Red", index=1, low=low, pitch=0.8)
        if low:
            part(EXTRA[0].d, EXTRA[0].y - 0.7, EXTRA[-1].d + 0.7, EXTRA[-1].y - 0.4, "Concrete_Dark", 0.6)
    for v in (a, b):
        m.quad("Parapet", *[(HALL.at(v, q)[0], w, HALL.at(v, q)[1]) for q, w in ((g, 19.6), (f + 0.2, 19.6), (f + 0.2, 23.1), (g, 21.3))], shade=0.85)
    lay = lambda places: [Block(lambda d, p=p: half(p, d, 1), lambda d, q=q: half(q, d, -1), int(i * SECTIONS / len(places)), visitors((p + q) / 2)) for i, (p, q) in enumerate(zip(places[:-1], places[1:]))]
    tier(m, HALL, UPPER, cut(lay([FOOT - 12, SPLIT, *WAYS, H - SPLIT, H - FOOT + 12]), start, stop, lambda s: 99), crowd, seat="Seats_Red", aisle="Aisle_Grey", index=1, ao=lambda k: 0.94 - 0.06 * k, low=low, pitch=0.8, row0=4)
    if low:
        put(UPPER[0].d, UPPER[0].y - 0.7, *np.add(back(UPPER), (0, -0.5)), "Concrete_Dark", 0.6)
    d, y = back(UPPER)
    g = HIGH[0].d - 0.15
    put(d, y, d, y + 0.5, "Parapet", 0.7)
    put(d, y + 0.5, g, y + 0.5, "Concrete_Light", 0.75)
    put(g, y + 0.5, g, HIGH[0].y + 0.15, "Parapet", 0.85)
    ways = [Way(s, 1.7, 0, 4) for s in WAYS]
    between = [(p + q) / 2 for p, q in zip(WAYS[:-1], WAYS[1:])]
    tops = cut(lay([FOOT - 12, SPLIT, WAYS[0] - 7.9, *between, WAYS[-1] + 7.9, H - SPLIT, H - FOOT + 12]), start, stop, last_new)
    tier(m, HALL, HIGH, tops, crowd, seat="Seats_Red", aisle="Aisle_Grey", ways=ways, index=1, ao=lambda k: 0.88 - 0.22 * k, low=low, pitch=0.8, row0=len(UPPER) + 4)
    if low:
        put(HIGH[0].d, HIGH[0].y - 0.7, HIGH[7].d, HIGH[7].y - 0.7, "Concrete_Dark", 0.6)
    for w in ways:
        way_in(m, HALL, HIGH, w, frame="Parapet", shade=0.85, high=2.2, parapet=0.5)
    # Behind the last row a terrace runs out to the wall, with the sky over it behind the goals.
    s = np.linspace(GLASS, H - GLASS, 73 if low else 145)
    y = high_row(s)
    at = lambda d, h: np.array([(HALL.at(v, q)[0], e, HALL.at(v, q)[1]) for v, q, e in zip(s, np.broadcast_to(d, len(s)), np.broadcast_to(h, len(s)))])
    near_ = np.array([last_new(v) for v in s])
    m.grid("Parapet", [at(near_, y - 2.2), at(near_, y + 0.5)], shade=0.7)
    m.grid("Concrete_Light", [at(near_, y + 0.5), at(28.3, y + 0.5)], shade=0.6)
    if not low:
        p = at(near_, y + 0.5)
        for a, b in zip(p[:-1], p[1:]):
            m.beam("Rail", a + [0, 1.5, 0], b + [0, 1.5, 0], 0.04, 3)
            m.beam("Rail", a, a + [0, 1.5, 0], 0.035, 3)


def high_row(s):
    """The height of the last row at each place, smoothed along the stand."""
    y = np.array([[r.y + r.rise for r in HIGH if r.d + r.go <= last_new(v) + 0.4][-1] for v in s])
    return np.convolve(np.pad(y, 4, mode="edge"), np.ones(9) / 9, "valid")


def old_tier(m: Mesh, crowd: Crowd, low: bool):
    start, stop = lambda d: -old_end(d), old_end
    f = OLD[0].d - 0.4
    ledge(m, FRONT, start, stop, 30.0, 21.0, f, 21.2, "Parapet", 0.8)
    ledge(m, FRONT, start, stop, f, 21.0, f, 22.3, "Parapet")
    ledge(m, FRONT, start, stop, f, 22.3, f + 0.2, 22.3, "Parapet", 1.05)
    ledge(m, FRONT, start, stop, f + 0.2, 22.3, f + 0.2, OLD[0].y, "Parapet", 0.7)
    base = [v for v in TOP_AISLES if v < L / 4]
    edges = sorted({*base, *(-v for v in base)})
    edges = [-(P["left"][0]), *edges, P["left"][0]]
    blocks = [Block(lambda d, a=a: a + 0.6 / FRONT.stretch(a, d), lambda d, b=b: b - 0.6 / FRONT.stretch(b - 1e-3, d), int(i * 12 / len(edges))) for i, (a, b) in enumerate(zip(edges[:-1], edges[1:]))]
    # Desks for the press take the place of the first rows right of the middle.
    press = [Way(-16.0, 19.0, 1, 7)]
    tier(m, FRONT, OLD, cut(blocks, start, stop, last_old), crowd, seat="Seats_Red", aisle="Aisle_Grey", ways=press, index=1, ao=lambda k: 0.95 - 0.06 * k, low=low, pitch=0.8)
    if low:
        ledge(m, FRONT, start, stop, OLD[0].d, OLD[0].y - 0.7, *np.add(back(OLD), (0, -0.5)), "Concrete_Dark", 0.6)
    for i in range(1, 8):
        r = OLD[i]
        lo, hi = press[0].sides(FRONT, r.d)
        for k in range(3):
            a, b = lo + (hi - lo) * (k + 0.03) / 3, lo + (hi - lo) * (k + 0.97) / 3
            band(m, FRONT, a, b, r.d, r.y, r.d + r.go, r.y, "Concrete_Light", shade=0.8)
            band(m, FRONT, a, b, r.d + r.go, r.y, r.d + r.go, r.y + r.rise, "Concrete_Light", shade=0.7)
            if i % 2:
                band(m, FRONT, a, b, r.d + 0.05, r.y, r.d + 0.05, r.y + 1.05, "Desk", shade=0.9)
                band(m, FRONT, a, b, r.d + 0.05, r.y + 1.05, r.d + 0.6, r.y + 1.05, "Desk")
    d, y = back(OLD)
    g = OLD_HIGH[0].d - 0.15
    # The walk between the two halves runs as far as the rows behind it do.
    far = max(v for v in np.linspace(0, stop(g), 400) if last_old(v) >= g + 0.6) + 0.4
    walk = lambda d: -far, lambda d: far
    ledge(m, FRONT, *walk, d, y, d, y + 0.5, "Parapet", 0.7)
    ledge(m, FRONT, *walk, d, y + 0.5, g, y + 0.5, "Concrete_Light", 0.75)
    ledge(m, FRONT, *walk, g, y + 0.5, g, OLD_HIGH[0].y + 0.15, "Parapet", 0.85)
    ways = [Way(s, 1.7, 0, 4) for s in (-0.5 * (p + q) for p, q in zip(edges[:-1], edges[1:])) if abs(s) < stop(46) - 5]
    tier(m, FRONT, OLD_HIGH, cut(blocks, start, stop, last_old), crowd, seat="Seats_Red", aisle="Aisle_Grey", ways=ways, index=1, ao=lambda k: 0.9 - 0.26 * k, low=low, pitch=0.8, row0=len(OLD))
    if low:
        ledge(m, FRONT, start, stop, OLD_HIGH[0].d, OLD_HIGH[0].y - 0.7, OLD_HIGH[9].d, OLD_HIGH[9].y - 0.7, "Concrete_Dark", 0.6)
    # A low wall follows the ends of the rows up to the arch.
    where = np.linspace(0, stop(OLD[0].d), 400)
    until = np.array([last_old(v) for v in where])
    line = []
    for r in (*OLD, *OLD_HIGH):
        d = r.d + r.go / 2
        ok = where[(until >= d + 0.45) & (where <= stop(d))]
        if len(ok):
            line.append((ok[-1], r))
    v = np.array([e for e, _ in line])
    calm = np.convolve(np.pad(v, 3, mode="edge"), np.ones(7) / 7, "valid")
    calm = np.minimum.accumulate(np.maximum(calm, v) + 0.12)
    line = [(e, r) for e, (_, r) in zip(calm, line)][:: 6 if low else 3]
    for side in (1, -1):
        at = lambda v, d, y: (FRONT.at(side * v, d)[0], y, FRONT.at(side * v, d)[1])
        rows = [[at(v + e, r.d, r.y + y) for v, r in line] for e, y in ((0, -0.2), (0, 0.95), (0.3, 0.95), (0.3, -1.6))]
        for a, b, light in ((0, 1, 0.8), (1, 2, 1.05), (2, 3, 0.95)):
            m.grid("Parapet", [rows[a], rows[b]], shade=light)
    for w in ways:
        way_in(m, FRONT, OLD_HIGH, w, frame="Parapet", shade=0.85, high=2.2, parapet=0.5)


def ends(m: Mesh, low: bool):
    """Where the new upper tier stops, on either side of the old stand: a leaning stair, a pillar and a big screen."""
    for mirror in (1, -1):
        at = lambda s, e, y: (lambda p: (p[0] * mirror, y, p[1]))(HALL.at(s, e))
        # The parapet of the stair follows its rows up and hooks round at the top. Its deep beam leaves a dark opening below.
        rows = [r for r in (*EXTRA, *UPPER, *HIGH) if r.d + r.go < 17.4]
        side = lambda e: new_start(e)
        top = [at(side(r.d), r.d, r.y + 1.3) for r in rows]
        foot = [at(side(r.d), r.d + 0.4, min(r.y - 0.4, max(18.0, r.y - 3.6))) for r in rows]
        inner = [at(side(r.d) + 0.5, r.d, r.y + 1.3) for r in rows]
        m.grid("Parapet", [foot, top], shade=0.95)
        m.grid("Parapet", [top, inner], shade=1.05)
        m.grid("Parapet", [inner, [at(side(r.d) + 0.5, r.d, r.y) for r in rows]], shade=0.8)
        m.grid("Concrete_Dark", [foot, [at(side(r.d) + 9, r.d + 0.4, min(r.y - 0.4, max(18.0, r.y - 3.6))) for r in rows]], shade=0.5)
        # The pillar: a wall that points away from the pitch.
        s = HOOK
        plan = [HALL.at(v, e) for v, e in ((s - 2.6, 16.4), (s + 0.4, 16.4), (s + 0.4, 33.0), (s - 2.6, 33.0))]
        plan = [(x * mirror, z) for x, z in plan]
        m.block("Parapet", plan if mirror > 0 else plan[::-1], 14.0, 40.5, shade=0.95, drop="y", skip={})
        m.quad("Parapet", at(s - 2.6, 9, 14.6), at(s - 2.6, 16.5, 14.6), at(s - 2.6, 16.5, 27.5), at(s - 2.6, 9, 19.5), shade=0.8)
        m.quad("Void", at(s + 0.4, 8.0, 17.5), at(s + 9, 8.0, 17.5), at(s + 9, 8.0, 24), at(s + 0.4, 8.0, 24))
        # The screen, and the rooms beside it that look over the last rows.
        a, b, c = near(HALL, -98.0, 67.3), near(HALL, -108.6, 56.0), GLASS
        d = 18.0
        y0, y1 = 29.4, 35.2
        p, q = at(a, d, y0), at(b, d, y0)
        if mirror > 0:
            screen(m, "NW", p, q, (q[0], y1, q[2]), (p[0], y1, p[2]))
        else:
            screen(m, "SE", q, p, (p[0], y1, p[2]), (q[0], y1, q[2]))
        sheet = lambda s0, s1, d0, h0, d1, h1, name, shade=1.0: m.quad(name, at(s0, d0, h0), at(s1, d0, h0), at(s1, d1, h1), at(s0, d1, h1), shade=shade)
        sheet(a, b, d + 0.02, y1, d + 0.02, y1 + 0.9, "Steel_Dark")
        sheet(a, b, d + 0.15, y0 - 4, d + 0.15, y1 + 0.9, "Steel_Dark", 0.7)
        sheet(HOOK, a, d + 0.1, y0 - 4, d + 0.1, y1 + 2, "Parapet", 0.95)
        sheet(b, c, d + 0.05, y0 - 1, d + 0.05, y1 + 0.3, "Room_Glass")
        sheet(b, c, d - 0.2, 32.0, d - 0.2, 32.9, "Steel_Dark")
        sheet(HOOK, c, d + 0.05, y1 + 0.9, d + 0.3, 41.0, "Parapet", 0.8)
        for v in (b, c):
            m.quad("Parapet", at(v, d - 1.2, y0 - 1.2), at(v, 28, y0 - 1.2), at(v, 28, 39.0), at(v, d - 1.2, y1 + 0.9), shade=0.85)


# --------------------------------------------------------------------------
def ring(places, y, normals=None, out=0.0):
    p = places if normals is None else places + normals * out
    return np.stack([p[:, 0], np.broadcast_to(y, len(p)), p[:, 1]], 1)


# The fabric is folded: every other spoke pulls it up to the upper cable, the ones between down to the lower.
FOLD = np.arange(SPOKES) % 2
STOPS = (0.0, 0.14, 0.32, 0.52, 0.72, 0.88, 1.0)


def cloth(f, drop=0.0):
    """The roof at `f` of the way from the compression ring to the opening."""
    a, b = RING_AT - RIM_N * 0.5, OPEN_AT + OPEN_N * 3.4
    p = a * (1 - f) + b * f
    high = RING_TOP - 0.7 + (47.0 - RING_TOP + 0.7) * f - 2.0 * math.sin(math.pi * f)
    deep = (3.7 - 0.9 * f) * FOLD
    return ring(p, high - deep - drop)


def strips(m: Mesh, name, rows, side, uv=None, shade=1.0, step=1, flip=False):
    """The parts of closed rings that belong to one side of the roof, spoke by spoke."""
    rows = np.asarray(rows)
    for k in range(0, SPOKES, step):
        if SIDE[k] != side:
            continue
        j = (k + step) % SPOKES
        pts = np.stack([rows[:, k], rows[:, j]], 1)
        m.grid(name, pts[:, ::-1] if flip else pts, shade=shade if np.isscalar(shade) else np.asarray(shade)[:, None].repeat(2, 1), smooth=len(rows) > 2)


def roof(m: Mesh, low: bool):
    stops = (0.0, 0.3, 0.7, 1.0) if low else STOPS
    for name in bundle.ROOFS:
        m.at(f"Cutaway_{name}_Roof")
        strips(m, "Membrane", [cloth(f) for f in stops], name)
        strips(m, "Membrane_Under", [cloth(f, 0.35) for f in stops], name, shade=np.interp(stops, [0, 0.5, 1], [0.78, 0.95, 1.0]))
        canopy(m, name, low)
        inner_ring(m, name, low)
        if not low:
            cables(m, name)


def canopy(m: Mesh, side, low):
    """From the compression ring out to the red rim, and the ring itself with its mesh panels."""
    out = lambda f, y: ring(RING_AT + RIM_N * 14.5 * f, y)
    bend = lambda f: RING_TOP + (RIM_Y - RING_TOP) * f**1.5
    strips(m, "Membrane", [out(f, bend(f)) for f in ((0, 1) if low else (0, 0.33, 0.66, 1.0))], side)
    strips(m, "Canopy_Under", [out(1.0, RIM_Y - 0.5), out(0.25, RING_LOW + 0.3)], side, shade=0.9)
    strips(m, "Rim_Red", [out(1.0, RIM_Y - 0.55), out(1.012, RIM_Y - 0.1), out(1.0, RIM_Y + 0.12)], side)
    # Its soffit and the pale edge that faces the pitch.
    strips(m, "Ring_Beige", [out(-0.24, RING_LOW), out(0.25, RING_LOW + 0.3)], side, shade=0.75)
    strips(m, "Ring_Beige", [out(-0.24, RING_LOW), out(-0.24, RING_LOW + 1.1)], side)
    strips(m, "Ring_Beige", [out(-0.24, RING_LOW + 1.1), out(-0.1, RING_LOW + 1.1)], side, shade=0.9)
    top = cloth(0.0, 0.4)
    low_ = out(-0.1, RING_LOW + 1.1)
    strips(m, "Mesh_Panel", [low_, top], side, shade=0.85)
    if low:
        return
    for k in range(SPOKES):
        if SIDE[k] != side or k % 2:
            continue
        a, b = out(-0.12, RING_LOW + 1.1), top
        for j in ((k - 1) % SPOKES, (k + 1) % SPOKES):
            m.beam("Ring_Steel", a[j], b[k], 0.22, 4)
        # Struts under the canopy.
        m.beam("Ring_Beige", out(0.2, RING_LOW)[k], out(0.93, RIM_Y - 0.9)[k], 0.24, 4, shade=0.8)


def inner_ring(m: Mesh, side, low):
    """The ring round the opening: a pale soffit, a walk with the floodlights, and one screen that runs all the way round."""
    at_ = lambda d, y: ring(OPEN_AT, y, OPEN_N, d)
    strips(m, "Ring_Beige", [at_(-0.6, SOFFIT + 0.9), at_(-0.2, SOFFIT + 0.05), at_(1.4, SOFFIT - 0.15), at_(3.2, SOFFIT + 0.2)], side)
    strips(m, "Ring_Steel", [at_(-0.6, SOFFIT + 0.9), at_(1.0, SOFFIT + 0.9)], side, shade=0.7)
    strips(m, "Ring_Steel", [at_(3.2, SOFFIT + 0.2), at_(3.3, 47.0)], side, shade=0.5)
    strips(m, "Ring_Steel", [at_(1.0, SOFFIT + 0.9), at_(1.0, SHOW1 + 0.35), at_(3.4, 47.1)], side, shade=0.7)
    keep = m.node
    m.at(f"Hook_LED_Halo_{side}")
    ks = [k for k in range(-SPOKES // 2, SPOKES // 2) if SIDE[k % SPOKES] == side] if side == "Near" else [k for k in range(SPOKES) if SIDE[k] == side]
    i = np.array([*ks, ks[-1] + 1])
    lo, hi = at_(0.9, SHOW0)[i % SPOKES], at_(0.9, SHOW1)[i % SPOKES]
    # The picture reads from the pitch, so it runs the other way round the ring.
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(lo, axis=0), axis=1))])
    u = run / run[-1]
    m.grid("LED_Perimeter", [lo, hi], uv=[np.stack([u, np.ones(len(i))], 1), np.stack([u, np.zeros(len(i))], 1)])
    m.at(keep)
    for k in ks:
        k %= SPOKES
        j = (k + 1) % SPOKES
        p, q = at_(0.1, LAMPS)[k], at_(0.1, LAMPS)[j]
        along = q - p
        n = np.array([OPEN_N[k][0], 0, OPEN_N[k][1]])
        m.beam("Lamp_Bar", p + n * 0.5 + [0, -0.35, 0], q + n * 0.5 + [0, -0.35, 0], 0.12, 3)
        count = 1 if low else 3
        for g in range(count):
            c = p + along * (g + 0.5) / count
            w = along / np.linalg.norm(along) * (1.2 if low else 0.55)
            m.quad("Floodlight_Emissive", c - w - [0, 0.38, 0], c + w - [0, 0.38, 0], c + w + n * 0.3 + [0, 0.35, 0], c - w + n * 0.3 + [0, 0.35, 0])


def cables(m: Mesh, side):
    """Dark cables along the folds on the underside, and hangers between the upper and the lower ones."""
    lines = [cloth(f, 0.5) for f in STOPS]
    low_in = ring(OPEN_AT, SOFFIT + 0.4, OPEN_N, 3.2)
    low_out = ring(RING_AT - RIM_N * 3.4, RING_LOW + 0.9)
    for k in range(SPOKES):
        if SIDE[k] != side:
            continue
        if k % 2:
            for a, b in zip(lines[:-1], lines[1:]):
                m.beam("Cable", a[k], b[k], 0.1, 3)
        else:
            m.beam("Cable", low_out[k], low_in[k], 0.09, 3)
            for i in (2, 4):
                f = STOPS[i]
                m.beam("Cable", lines[i][k], low_out[k] * (1 - f) + low_in[k] * f, 0.04, 3)


# --------------------------------------------------------------------------
def walls(m: Mesh, low: bool):
    """The new outside walls with their rows of narrow slots, from the platform up to the terrace."""
    m.at("Bowl_Structure")
    n = 72 if low else 144
    s = np.linspace(HOOK - 1.0, H - HOOK + 1.0, n + 1)
    line = lambda e: np.array([HALL.at(v, 28.5 + e) for v in s])
    top = high_row(np.clip(s, GLASS + 0.1, H - GLASS - 0.1)) + 1.6
    top = np.where((s < GLASS) | (s > H - GLASS), 37.5, top)
    a, b = line(0.0), line(0.7)
    lift = lambda q, y: np.stack([q[:, 0], np.broadcast_to(y, len(q)), q[:, 1]], 1)
    m.wall("Shutter", a, DECK - 0.4, DECK + 3.4, shade=0.9)
    m.grid("Parapet", [lift(a, DECK + 3.4), lift(b, DECK + 3.4)], shade=0.6)
    m.wall("Wall_Slots", b, DECK + 3.4, top)
    m.grid("Parapet", [lift(b, top), lift(line(-0.4), top)])
    m.wall("Parapet", line(-0.4), top - 1.4, top, shade=0.7)
    # Columns carry the ring of the roof over the open terrace.
    for k in range(0, SPOKES, 8 if low else 4):
        x, z = RING_AT[k]
        if z > 58 and abs(x) < 112:
            continue
        m.beam("Parapet", (x, 33.0, z), (x, float(RING_LOW[k]) + 0.2, z), 0.8, 6)
    # Strips of glass that step out break the wall up.
    for part, wide in ((0.27, 17), (0.5, 26), (0.73, 17)):
        c = s[0] + (s[-1] - s[0]) * part
        w = np.linspace(c - wide * 0.8, c + wide * 0.8, 9)
        q, r = (np.array([HALL.at(v, 28.5 + e) for v in w]) for e in (1.6, 0.6))
        m.wall("Room_Glass", q, DECK + 5.0, DECK + 8.6)
        for y, up in ((DECK + 8.6, 1.0), (DECK + 5.0, 0.6)):
            m.grid("Parapet", [lift(q, y), lift(r, y)], shade=up)
        for e in (0, -1):
            m.quad("Parapet", (q[e][0], DECK + 5, q[e][1]), (r[e][0], DECK + 5, r[e][1]), (r[e][0], DECK + 8.6, r[e][1]), (q[e][0], DECK + 8.6, q[e][1]), shade=0.8)


def old_back(m: Mesh, low: bool):
    """The back of the old stand: the arch, the ribs that lean under it, and the pale block of rooms in front."""
    m.at("Bowl_Structure")
    xs = np.array(sorted({*np.linspace(-84.5, 84.5, 25 if low else 57), -83, 83, -78, 78}))
    y = np.array([arch(x) for x in xs])
    z = np.array([line_z(x) for x in xs])
    band_ = lambda dz, h: np.stack([xs, h, z + dz], 1)
    # The arch: a deep band that faces out, with a lip on top.
    m.grid("Parapet", [band_(0, y - 2.6), band_(0.4, y)], shade=1.0)
    m.grid("Parapet", [band_(0.4, y), band_(-1.4, y)], shade=1.05)
    m.grid("Parapet", [band_(-1.4, y - 2.4), band_(-1.4, y)], shade=0.8)
    m.grid("Parapet", [band_(0, y - 2.6), band_(-2.2, y - 2.6)], shade=0.55)
    # The stepped underside of the tier, and the wall of the floors below it.
    foot = np.minimum(24.0, y - 4)
    m.grid("Under_Steps", [np.stack([xs, foot, np.full(len(xs), 88.0)], 1), band_(-1.6, y - 2.4)], shade=np.array([0.55, 0.9])[:, None].repeat(len(xs), 1))
    m.grid("Concrete_Dark", [np.stack([xs * 0.99, np.full(len(xs), DECK - 0.4), np.full(len(xs), 88.0)], 1), np.stack([xs, foot, np.full(len(xs), 88.0)], 1)], shade=0.5)
    for x in np.linspace(-77, 77, 12 if low else 23):
        for e in (-0.9, 0.9) if not low else (0,):
            u = x + e
            top_ = arch(u) - 2.6
            a, b = (u, min(22.0, top_ - 5), 91.0), (u, top_, line_z(u) - 0.8)
            m.quad("Arch_Rib", a, b, (u, b[1] - 1.7, b[2]), (u, a[1] - 2.4, a[2] + 1.0), shade=0.8)
            m.beam("Arch_Rib", a, (u, b[1] - 0.9, b[2]), 0.42, 4, shade=0.9)
    # The block of rooms: a tall middle, lower wings, and slots all over.
    for x0, x1, z0, z1, high in ((-53, 50, 99.5, 111.5, 34.4), (-71, -53, 91, 107.5, 28.6), (50, 67, 91, 107.5, 28.6)):
        m.box("Wall_Slots", (x0, DECK + 3.2, z0), (x1, high, z1), skip="yYz")
        m.box("Shutter", (x0 + 0.4, DECK - 0.4, z0), (x1 - 0.4, DECK + 3.2, z1 - 0.7), skip="yYz", shade=0.85)
        m.slab("Parapet", [(x0, z0), (x1, z0), (x1, z1), (x0, z1)], high)
        m.slab("Parapet", [(x0, z0), (x1, z0), (x1, z1), (x0, z1)], DECK + 3.2, shade=0.5)
    for x0, x1, y0, y1 in ((-52, -42, 24, 32.5), (28, 36, 24.5, 28.5), (39, 49, 24, 32.5)):
        m.quad("Void", (x0, y0, 111.56), (x1, y0, 111.56), (x1, y1, 111.56), (x0, y1, 111.56))
        m.box("Parapet", (x0 - 1, y0 - 0.8, 111.4), (x1 + 1, y0, 113.6), shade=0.95)
        m.beam("Rail", (x0 - 1, y0 + 1.1, 113.5), (x1 + 1, y0 + 1.1, 113.5), 0.05, 3)
    # Wide flat roofs link it to the new building on both sides.
    for sx in (-1, 1):
        m.box("Wall_Slots", (min(sx * 71, sx * 104), DECK + 3.2, 82), (max(sx * 71, sx * 104), 21.4, 103), skip="yYz")
        m.box("Shutter", (min(sx * 71, sx * 104), DECK - 0.4, 82), (max(sx * 71, sx * 104), DECK + 3.2, 102.4), skip="yYz", shade=0.8)
        m.slab("Parapet", [(sx * 71, 78), (sx * 104, 78), (sx * 104, 103), (sx * 71, 103)], 21.4)


def line_z(x):
    """How far back the old stand's arch stands: it bends a little with the rows."""
    return 113.4 - 9.0 * (abs(x) / 84.5) ** 2.2


def columns(m: Mesh):
    """Two great columns on the old stand carry the roof over the longest span."""
    for x in (-40.5, 40.5):
        i = int(np.argmin(abs(RING_AT[:, 0] - x) + (RING_AT[:, 1] < 0) * 999))
        px, pz = RING_AT[i]
        y = arch(px)
        m.at("Cutaway_Near_Roof")
        m.beam("Parapet", (px, y - 1.0, pz - 1.4), (px, float(RING_LOW[i]) + 0.4, pz - 1.4), 1.1, 8)


# --------------------------------------------------------------------------
def outworks(m: Mesh, low: bool):
    """The round huts with a red band where fans go down from the platform, and flagpoles."""
    m.at(bundle.OUTWORKS)
    for x, z, r, high in ((-77, 139, 5.4, 4.6), (-47, 139, 5.4, 4.6), (-16, 139, 5.4, 4.6), (15, 139, 5.4, 4.6), (45, 139, 5.4, 4.6), (75, 139, 5.4, 4.6), (-108, 140, 10, 6.4), (107, 140, 9.6, 6.4), (-142, 142, 8.4, 5.0), (152, 119, 9.8, 6.4), (-160, 112, 6, 4.6)):
        n = 12 if low else 24
        m.cone("Drum", (x, z), r, r, DECK - 0.2, DECK + high * 0.55, n)
        m.cone("Band_Red", (x, z), r * 1.02, r * 1.02, DECK + high * 0.5, DECK + high * 0.78, n)
        m.cone("Steel_Dark", (x, z), r * 0.97, r * 0.97, DECK + high * 0.78, DECK + high, n)
        m.disc("Steel_Dark", (x, z), r * 0.97, DECK + high * 0.93, n, 0.8)


def site(m: Mesh, low: bool):
    """The square platform, streets, car parks, the park to the west and the motorway to the east."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(1903)
    count = 96
    x0, x1, z0, z1 = -182.0, 172.0, -158.0, 163.0
    # The four corners of the platform come among the directions.
    turn = np.linspace(0, 2 * math.pi, count + 1)
    for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1)):
        turn[1 + np.argmin(abs(turn[1:-1] - math.atan2(z, x) % (2 * math.pi)))] = math.atan2(z, x) % (2 * math.pi)
    way = np.stack([np.cos(turn), np.sin(turn)], 1)
    foot = np.array([hit(np.zeros(2), w, RIM_AT - RIM_N * 46.0) for w in way])
    reach = np.array([min((x1 if c > 0 else x0) / c if abs(c) > 1e-9 else 1e9, (z1 if s > 0 else z0) / s if abs(s) > 1e-9 else 1e9) for c, s in way])
    apron(m, "Deck", [way * foot[:, None], way * reach[:, None]], DECK)
    span = lambda a, b, c, d, y, name, shade=1.0: m.quad(name, (a, y, d), (b, y, d), (b, y, c), (a, y, c), uv=(a / m.tile(name)[0], c / m.tile(name)[1], b / m.tile(name)[0], d / m.tile(name)[1]), shade=shade)
    for a, b in (((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))):
        m.wall("Room_Glass" if a[1] == b[1] == z1 else "Wall_Plain", [a, b], STREET - 0.2, DECK - 0.9, shade=0.8)
        m.wall("Band_Red" if a[1] == b[1] == z1 else "Parapet", [a, b], DECK - 0.9, DECK + 0.1)
        if not low:
            p, q = np.array([a[0], DECK + 1.1, a[1]]), np.array([b[0], DECK + 1.1, b[1]])
            m.beam("Rail", p, q, 0.06, 3)
    ground = lambda r: np.stack([np.cos(turn) * r, np.sin(turn) * r], 1)
    apron(m, "Dry_Ground", [way * reach[:, None] * 0.98, ground(420), ground(900)], STREET - 0.05)
    # Streets on all four sides.
    span(-218, -186, -330, 175, STREET, "Street")
    span(-218, 330, -226, -196, STREET, "Street")
    span(-190, 172, 163, 200, STREET, "Deck", 0.95)
    span(172, 182, -196, 163, STREET, "Street")
    # Car parks to the right, with trees between the rows.
    span(182, 306, -192, 92, STREET + 0.02, "Car_Park")
    span(176, 300, -350, -240, STREET + 0.02, "Car_Park")

    def strip(name, a, b, wide, y, shade=1.0):
        a, b = np.array(a, float), np.array(b, float)
        n = np.array([a[1] - b[1], b[0] - a[0]]) / np.linalg.norm(b - a) * wide / 2
        long = np.linalg.norm(b - a)
        tu, tv = m.tile(name)
        p = lambda v: (v[0], y, v[1])
        m.quad(name, p(a - n), p(b - n), p(b + n), p(a + n), uv=(0, 0, long / tu, wide / tv), shade=shade)

    strip("Motorway", (120, -470), (700, -170), 62, STREET + 0.05)
    strip("Street", (640, 10), (330, 130), 20, STREET + 0.05)
    strip("Street", (330, 130), (170, 420), 26, STREET + 0.05)
    strip("Street", (-520, 150), (-60, 460), 24, STREET + 0.05)
    strip("Car_Park", (-215, 250), (-60, 400), 74, STREET + 0.03)
    # The park: sandy walks between gardens.
    for x, z, w, d, a in ((-120, 232, 52, 34, 0.5), (-42, 226, 34, 56, 0.1), (22, 240, 30, 70, -0.1), (110, 216, 80, 34, 0.1), (88, 268, 44, 34, 0.6), (-40, 300, 70, 26, 0.3), (40, 320, 46, 40, 0.2), (130, 300, 40, 60, 0.4), (-20, 372, 90, 40, 0.1), (110, 376, 60, 34, 0.2)):
        c, s = math.cos(a), math.sin(a)
        plan = [(x + u * c - v * s, z + u * s + v * c) for u, v in ((-w / 2, -d / 3), (-w / 3, -d / 2), (w / 3, -d / 2), (w / 2, -d / 3), (w / 2, d / 3), (w / 3, d / 2), (-w / 3, d / 2), (-w / 2, d / 3))]
        m.slab("Garden", plan, STREET + 0.06)
        for _ in range(3 if low else 9):
            u, v = rng.uniform(-w / 2.4, w / 2.4), rng.uniform(-d / 2.4, d / 2.4)
            m.tree(x + u * c - v * s, z + u * s + v * c, STREET, rng.uniform(4, 8), rng)
    span(-470, -230, -420, -240, STREET + 0.02, "Dry_Grass")
    span(300, 460, -190, 60, STREET + 0.02, "Dry_Grass")
    # The unfinished pools across the street to the left, with their long ribbed roof.
    m.box("Shell_Frame", (-398, STREET, -98), (-238, STREET + 17, -16), skip="yY")
    m.slab("Shed_Roof", [(-398, -98), (-238, -98), (-238, -16), (-398, -16)], STREET + 17)
    m.box("Shell_Frame", (-398, STREET, 6), (-236, STREET + 12, 72), skip="yY")
    m.slab("Parapet", [(-398, 6), (-236, 6), (-236, 72), (-398, 72)], STREET + 12, shade=0.85)
    # Blocks of flats beyond the park and to the south-west.
    for x, z, a in ((420, 160, 0.4), (480, 210, 0.4), (430, 280, 0.4), (500, 330, 0.4), (360, 360, 0.4), (430, 420, 0.4), (-560, 60, 0.6), (-600, 140, 0.6), (-330, 460, 0.6), (-420, 400, 0.6)):
        flats(m, "Flats_Brick", "Flats_Roof", x, z, 62, 46, STREET, 21, a, 0.95)
    for x in np.arange(196, 300, 26 if low else 13):
        for z in np.arange(-180, 90, 60 if low else 27):
            m.tree(x, z, STREET, rng.uniform(3.5, 5.5), rng)
    for x in np.arange(-176, 170, 40 if low else 20):
        for z in (-190, 188):
            m.tree(x, z, STREET, rng.uniform(5, 8), rng)
    # Tall lamp posts on the platform.
    for x, z in [(x, 128) for x in (-92, -62, -31, 0, 30, 60, 91)] + [(x, -146) for x in (-150, -90, -30, 30, 90, 150)] + [(-168, z) for z in (-100, -40, 20, 80)] + [(160, z) for z in (-100, -40, 20, 80)]:
        m.beam("Steel_Grey", (x, DECK, z), (x, DECK + 19, z), 0.2, 5)
        m.box("Steel_Dark", (x - 1.1, DECK + 18.8, z - 0.5), (x + 1.1, DECK + 19.2, z + 0.5))


def boards(m: Mesh):
    pitch_boards(m, "Far", [(-54.0, -39.6), (54.0, -39.6)])
    pitch_boards(m, "Right", [(57.6, -34.0), (57.6, 34.0)])
    pitch_boards(m, "Left", [(-57.6, 34.0), (-57.6, -34.0)])
    pitch_boards(m, "Near", [(50.0, 40.4), (17.5, 40.4)])
    pitch_boards(m, "Near_Left", [(-17.5, 40.4), (-50.0, 40.4)])


def build(low: bool):
    m = Mesh(MATERIALS)
    crowd = Crowd()
    boards(m)
    bowl(m, crowd, low)
    walls(m, low)
    old_back(m, low)
    columns(m)
    roof(m, low)
    outworks(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "Metropolitano",
    "aliases": ["Estadio Metropolitano", "Riyadh Air Metropolitano", "Cívitas Metropolitano", "Wanda Metropolitano", "Metropolitano Stadium", "Metropolitano de Madrid"],
    # Barranquilla and other cities have a ground of the same name.
    "towns": ["Madrid"],
    "clearance": {"clearance_x": 5.1, "clearance_z": 5.6},
    "capacity": 70692,
    "nameless": True,
    "under_roof": {side: [f"Hook_LED_Halo_{side}"] for side in bundle.ROOFS},
    "cameras": {
        "stadium_pan": {"orbit_radius": 46.0, "height_y": 27.0, "target_y": 23.0, "start_angle_deg": 58.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [42.0, 2.8, -2.0], "aim": [72.0, 6.2, -4.0]},
        "crowd_away": {"pos": [-40.0, 16.0, 6.0], "aim": [-104.0, 28.0, 34.0]},
    },
    "led_boards": [
        {"node": "Hook_LED_Far", "repeat_x": 3.0},
        {"node": "Hook_LED_Right", "repeat_x": 2.0},
        {"node": "Hook_LED_Left", "repeat_x": 2.0},
        {"node": "Hook_LED_Near", "repeat_x": 1.0},
        {"node": "Hook_LED_Near_Left", "repeat_x": 1.0},
        {"node": "Hook_LED_Ribbon", "repeat_x": 16.0},
        *[{"node": f"Hook_LED_Halo_{side}", "repeat_x": 2.0 if side in ("Near", "Far") else 1.0} for side in bundle.ROOFS],
    ],
    "emissive_night": [
        {"material": "LED_Perimeter", "day": 0.75, "night": 1.0},
        {"material": "Scoreboard_Screen", "day": 0.85, "night": 1.0},
        {"material": "Floodlight_Emissive", "day": 0.12, "night": 1.35},
        {"material": "Box_Glass", "day": 0.05, "night": 0.8},
        {"material": "Room_Glass", "day": 0.0, "night": 0.7},
        # The fabric lets daylight through, and lamps make it glow at night.
        {"material": "Membrane", "day": 0.0, "night": 0.22},
        {"material": "Membrane_Under", "day": 0.42, "night": 0.2},
        {"material": "Canopy_Under", "day": 0.25, "night": 0.05},
        {"material": "Mesh_Panel", "day": 0.25, "night": 0.05},
        {"material": "Ring_Beige", "day": 0.25, "night": 0.05},
    ],
    "no_shadow_cast": ["Membrane", "Rim_Red", "Cable", "Rail", "Box_Glass", "Room_Glass", "Floodlight_Emissive", "Lamp_Bar", "Ring_Steel", bundle.SITE],
    # The street, and half the size of the opening in it that the stands cover, for the Club Estate.
    "estate": {"street": DECK, "well": [104.0, 84.0], "hide": [bundle.SITE]},
    "floodlights": [[-40.0, 41.0, -46.0], [40.0, 41.0, -46.0], [-40.0, 41.0, 46.0], [40.0, 41.0, 46.0]],
}


def slots() -> Image.Image:
    """Smooth pale concrete with rows of narrow level gaps, each row shifted by half a gap."""
    w, h = 384, 256
    v = 0.9 + (textures.noise((h, w), 4, 93) - 0.5) * 0.1
    for r in range(4):
        y = r * h // 4
        v[y : y + 2] *= 0.86
        for c in range(4):
            x = int((c + (0.5 if r % 2 else 0.0)) * w / 4) + 14
            v[y + 26 : y + 34, np.arange(x, x + 46) % w] = 0.2
            v[y + 34 : y + 36, np.arange(x, x + 46) % w] = 1.0
    return textures.grey(v)


def fabric() -> Image.Image:
    """White cloth with thin welded seams."""
    v = 0.94 + (textures.noise((128, 128), 3, 96) - 0.5) * 0.07
    v[:, ::32] *= 0.9
    return textures.grey(v)


def bays() -> Image.Image:
    """Two rows of parking bays and the lane between them, with a few cars."""
    rng = np.random.default_rng(70)
    im = np.repeat((0.8 + textures.noise((256, 256), 6, 70) * 0.2)[..., None], 3, 2)
    for y0 in (20, 180):
        for x in range(0, 256, 32):
            im[y0 : y0 + 56, x : x + 2] = 1.5
            if rng.random() < 0.3:
                im[y0 + 6 : y0 + 50, x + 7 : x + 27] = rng.choice([[1.7, 1.7, 1.7], [0.5, 0.5, 0.55], [1.2, 1.25, 1.3], [1.4, 0.4, 0.4], [0.4, 0.6, 1.2]])
                im[y0 + 16 : y0 + 24, x + 9 : x + 25] = 0.35
    return Image.fromarray(np.clip(im * 150, 0, 255).astype("u1"))


def lanes() -> Image.Image:
    """Six lanes with dashes and some traffic."""
    rng = np.random.default_rng(40)
    im = np.repeat((0.8 + textures.noise((256, 256), 6, 40) * 0.2)[..., None], 3, 2)
    for k in range(6):
        y = k * 256 // 6
        for x in range(0, 256, 64):
            im[y : y + 3, x : x + 26] = 1.7
        for x in range(8, 256, 64):
            if rng.random() < 0.5:
                im[y + 12 : y + 31, x : x + 34] = rng.choice([[1.7, 1.7, 1.7], [0.5, 0.5, 0.55], [1.2, 1.25, 1.3], [0.4, 0.6, 1.2]])
                im[y + 14 : y + 29, x + 20 : x + 27] = 0.35
    return Image.fromarray(np.clip(im * 150, 0, 255).astype("u1"))


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "slots": slots(),
        "fabric": fabric(),
        "bays": bays(),
        "lanes": lanes(),
        "floors": textures.floors(3, 6, stone=(210, 204, 190), glass=(70, 74, 76)),
        "brick_front": textures.windows(5, 4, wall=(178, 104, 74), pane=(58, 64, 72), frame=(226, 218, 200)),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="metropolitano", half=(52.5, 34.0), meta=META, played=[(105.0, 68.0), (102.0, 65.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
