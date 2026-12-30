#!/usr/bin/env python3
"""Builds the Allianz Arena bundle: `python3 tools/stadiums/allianz-arena/build.py`.

The ground in Munich: three tiers in one closed bowl, inside a skin of nearly three
thousand white air cushions that runs from the promenade over the shoulder and in to
the edge of the roof. The bowl, the roof and the skin follow the architects' own plans
and section. Photos were only looked at. The cameras sit in the west, so the far side
of the TV picture is the east, the left end is north and the right end is south.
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
from groundkit.oval import Oval, apron, ringed, shell, verge  # noqa: E402
from groundkit.stands import Block, Crowd, Row, Way, back, band, pitch_boards, rake, screen, tier, underlay, way_in  # noqa: E402

CUSHION = {"map": "cushions", "rough": 0.36, "metal": 0.0}

MATERIALS = {
    **COMMON,
    "Seats_Grey": {**SEATED, "colour": "#c4c6ca"},
    "Seats_Red": {**SEATED, "colour": "#c31522"},
    "Aisle_Red": {"map": "aisle_plain", "rough": 0.85, "colour": "#b5303a", "tile": 1.0},
    "Aisle_Grey": {"map": "aisle_plain", "rough": 0.85, "colour": "#a9abaf", "tile": 1.0},
    "Wall_Red": {"rough": 0.6, "colour": "#b3141f"},
    "Fascia_Grey": {"rough": 0.55, "metal": 0.1, "colour": "#8f9297"},
    "Back_Dark": {"map": "ribbed", "rough": 0.8, "metal": 0.1, "colour": "#4b4d52", "tile": 5.0},
    "Glass_Foot": {"map": "curtain_wall", "rough": 0.14, "metal": 0.2, "colour": "#8d979e", "glow": "#ffffff", "glow_map": "curtain_wall_lit", "tile": (12.0, 4.4)},
    "Skin_Facade": {**CUSHION, "colour": "#f1f2f3", "glow": "#ff1c22", "glow_map": "cushions_lit"},
    "Skin_Roof": {**CUSHION, "colour": "#f3f4f4"},
    "Skin_Vent": {"map": "louvres", "rough": 0.6, "colour": "#75797f", "tile": 2.0},
    "Skin_Lip": {"rough": 0.4, "colour": "#efe8ef", "glow": "#cfccd2"},
    "Gutter": {"rough": 0.6, "metal": 0.3, "colour": "#85898e"},
    "Ceiling": {"map": "ceiling", "rough": 0.85, "colour": "#b3abb8", "glow": "#aca5b0", "glow_map": "ceiling", "tile": (8.0, 60.0)},
    "Girder": {"rough": 0.5, "metal": 0.1, "colour": "#d5d7d9"},
    "Lamp_Bar": {"rough": 0.6, "metal": 0.3, "colour": "#5b5f65"},
    "Promenade": {"map": "paving", "rough": 0.9, "colour": "#aba395", "tile": 11.0},
    "Path": {"map": "tarmac", "rough": 0.95, "colour": "#a09d97", "tile": 14.0},
    "Meadow": {"map": "grass", "rough": 0.95, "colour": "#8b8a55", "tile": 26.0},
    "Light_Well": {"map": "louvres", "rough": 0.6, "colour": "#5e6166", "tile": 5.0},
    "Car_Park": {"map": "bays", "rough": 0.95, "colour": "#5d5f63", "tile": (20.0, 34.0)},
}

STREET = 9.3  # the promenade outside, above the pitch
ROAD = 1.0  # the service road round the foot of it
FRONT = Oval(60.2, 41.4, 6.5, 0.02, 0.02, (2, 8, 2))
L = FRONT.length
WHOLE = (0.0, L)

FIRST = rake(21, 0.8, 0.9, 0.26, 0.34, d0=0.6)
SECOND = rake(20, 0.8, 11.7, 0.42, 0.486, d0=20.0)
THIRD = rake(24, 0.82, 26.9, 0.53, 0.585, d0=39.3)


# --------------------------------------------------------------------------
# Three closed lines on plan, a quarter of each: x along the pitch, z towards a long side.
def quarter(points):
    """A smooth curve through a quarter of a closed line, from the middle of the right end to the middle of a side."""
    p = np.array(points, float)
    # Mirror a few points at both ends, so the curve leaves square to the axes.
    q = np.concatenate([p[1:4][::-1] * [1, -1], p, p[-4:-1][::-1] * [-1, 1]])
    t = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1) ** 0.5)])
    out = []
    for i in range(3, len(q) - 4):
        for u in np.linspace(t[i], t[i + 1], 24, endpoint=False):
            a1, a2, a3 = (((t[i + k] - u) * q[i + k - 1] + (u - t[i + k - 1]) * q[i + k]) / (t[i + k] - t[i + k - 1]) for k in (0, 1, 2))
            b1, b2 = (((t[i + k + 1] - u) * a + (u - t[i + k - 1]) * b) / (t[i + k + 1] - t[i + k - 1]) for k, a, b in ((0, a1, a2), (1, a2, a3)))
            out.append(((t[i + 1] - u) * b1 + (u - t[i]) * b2) / (t[i + 1] - t[i]))
    return np.array([*out, p[-1]])


def closed(points, count):
    """`count` places all the way round, the same way apart, from the tunnel leftwards. The first comes again at the end."""
    q = quarter(points)
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))])
    n = count // 4
    at = np.stack([np.interp(np.linspace(run[-1], 0, n + 1), run, q[:, k]) for k in (0, 1)], 1)
    nl = at * [-1, 1]
    fl, fr, nr = nl[::-1] * [1, -1], nl * [-1, -1], nl[::-1] * [-1, 1]
    return np.concatenate([nl[:-1], fl[:-1], fr[:-1], nr])


TURNS = 48  # cushions in one ring
HALF = 2 * TURNS  # their corners lie on twice as many upright lines
OUTER = closed([(129, 0), (127.5, 30), (124, 50), (118, 64), (110, 79), (100, 90.5), (80, 101), (60, 107), (40, 110.5), (0, 113.5)], HALF)
WALL = closed([(117, 0), (116, 20), (114, 38), (110.5, 55), (100, 72), (90, 82.5), (80, 88.5), (70, 93), (50, 97), (30, 99.3), (0, 100.8)], HALF)
MOUTH = closed([(61, 0), (60.2, 15), (58.5, 23), (55, 30), (50, 36), (45, 39), (38, 41), (20, 42.3), (0, 42.7)], HALF)


def outward(p):
    """Unit normals of a closed line, pointing away from the pitch."""
    q = p[:-1]
    t = np.roll(q, -1, 0) - np.roll(q, 1, 0)
    n = np.stack([t[:, 1], -t[:, 0]], 1)
    n *= np.sign((n * q).sum(1))[:, None]
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    return np.concatenate([n, n[:1]])


OUTER_N, WALL_N, MOUTH_N = outward(OUTER), outward(WALL), outward(MOUTH)


def room(s):
    """How deep the bowl may go behind the place `s` on the front, up to the wall behind the top tier."""
    p, q = FRONT.at(s, 0), FRONT.at(s, 1)
    n = q - p
    a, b = WALL[:-1] - p, WALL[1:] - p
    side = lambda v: v[:, 0] * n[1] - v[:, 1] * n[0]
    sa, sb = side(a), side(b)
    hit = np.nonzero((sa * sb <= 0) & ((a @ n) > 0))[0]
    i = hit[0]
    f = sa[i] / (sa[i] - sb[i])
    return float((a[i] + (b[i] - a[i]) * f) @ n)


def depths():
    """How far behind the front the outer wall stands, at each of its own places."""
    s = np.linspace(0, L, 1200, endpoint=False)
    hits = np.array([FRONT.at(v, room(v)) for v in s])
    deep_ = np.array([room(v) for v in s])
    return np.array([deep_[np.argmin(((hits - w) ** 2).sum(1))] for w in WALL])


DEPTH = depths()


# --------------------------------------------------------------------------
def aisles(sides, ends, corners):
    """Places on the front line for the aisles: metres along the straights, degrees round each corner from the side."""
    parts = FRONT.parts
    out = []
    a, b = parts["corner_nl"]
    turn = lambda deg: a + (b - a) * deg / 90
    first = [*sides, *(turn(c) for c in corners)]
    left = (parts["left"][0] + parts["left"][1]) / 2
    first += [left - z for z in ends[::-1]]
    for base in (0.0, 1.0):
        half = L / 2 * base
        out += [half + s for s in first]
        out += [half + 2 * left - s for s in first[::-1]]
    return sorted(out)


SIDES, ENDS = (7.5, 22.5, 37.5, 52.5), (7.0, 21.0, 34.6)
LOW_AISLES = aisles(SIDES, ENDS, (30, 60))
MID_AISLES = aisles(SIDES, ENDS, (22, 45, 68))
TOP_AISLES = aisles(SIDES, ENDS, (15, 30, 45, 60, 75))
SECTIONS = 36


def visitors(s):
    """Visiting fans sit high up in the corner between the left end and the far side."""
    a, b = FRONT.parts["corner_fl"]
    s %= L
    return 0x10 if a - 22 < s < b + 1 else 0x20 if a - 60 < s < b + 40 else 0


def clipped(blocks):
    """The top tier stops at the wall behind it, which cuts its last rows off in the corners."""
    out = []
    for b in blocks[:-1]:
        places = np.linspace(b.side("a", 40), b.side("b", 40), 13)
        deep = np.array([room(s) for s in places])

        def side(which, d, b=b, places=places, deep=deep):
            ok = places[deep >= d + 0.75]
            lo, hi = b.side("a", d), b.side("b", d)
            if len(ok) == 0:
                return (lo + hi) / 2
            if len(ok) == len(places):
                return lo if which == "a" else hi
            return max(lo, ok[0]) if which == "a" else min(hi, ok[-1])

        out.append(Block(lambda d, f=side: f("a", d), lambda d, f=side: f("b", d), b.section, b.away))
    return [*out, blocks[-1]]


def deep(front, under):
    return lambda k: front + (under - front) * k**1.2


def bowl(m: Mesh, crowd: Crowd, low: bool):
    m.at("Bowl_Structure")
    verge(m, FRONT)
    band(m, FRONT, *WHOLE, 0, -0.1, 0, 1.2, "Fascia_Grey", shade=0.9)
    band(m, FRONT, *WHOLE, 0, 1.2, 0.25, 1.2, "Fascia_Grey")
    band(m, FRONT, *WHOLE, 0.25, 1.2, FIRST[0].d, 0.9, "Concrete_Light", shade=0.75)
    blocks = ringed(FRONT, LOW_AISLES, 0.6, SECTIONS)
    tier(m, FRONT, FIRST, blocks, crowd, seat="Seats_Grey", aisle="Aisle_Red", ao=deep(1.0, 0.82), low=low, pitch=0.74)
    if low:
        underlay(m, FRONT, *WHOLE, FIRST)
    # The walk behind the lower tier, and the dark way through under the middle one.
    d, y = back(FIRST)
    f = SECOND[0].d - 0.25
    band(m, FRONT, *WHOLE, d, y, f, y, "Concrete_Light", shade=0.66)
    band(m, FRONT, *WHOLE, f, y, f, 9.2, "Fascia_Grey", shade=0.8)
    band(m, FRONT, *WHOLE, f, 9.2, f + 3.0, 9.2, "Concrete_Dark", shade=0.4)
    band(m, FRONT, *WHOLE, f + 2.6, 9.2, f + 2.6, 13.0, "Void")
    band(m, FRONT, *WHOLE, f, 10.9, f + 2.7, 11.2, "Concrete_Dark", shade=0.4)
    m.at("Hook_LED_Ribbon")
    band(m, FRONT, *WHOLE, f - 0.04, 11.0, f - 0.04, 11.9, "LED_Perimeter", uv=1.0)
    m.at("Bowl_Structure")
    band(m, FRONT, *WHOLE, f, 10.9, f, 12.5, "Fascia_Grey")
    band(m, FRONT, *WHOLE, f, 12.5, f + 0.25, 12.5, "Fascia_Grey", shade=1.05)
    ways = [Way(s, 1.2, 4, 8) for s in MID_AISLES]
    blocks = ringed(FRONT, MID_AISLES, 0.6, SECTIONS)
    tier(m, FRONT, SECOND, blocks, crowd, seat="Seats_Red", aisle="Aisle_Grey", ways=ways, ao=deep(0.98, 0.76), low=low, pitch=0.78, row0=len(FIRST))
    if low:
        underlay(m, FRONT, *WHOLE, SECOND)
    for w in ways:
        way_in(m, FRONT, SECOND, w, frame="Concrete_Light", shade=0.8)

    # A red band behind the middle tier, then two rows and the boxes in the shade of the top one.
    d, y = back(SECOND)
    g = 22.6
    band(m, FRONT, *WHOLE, d + 0.2, y, d + 0.2, g, "Wall_Red", shade=0.8)
    gallery = [Row(d + 1.0, g, 0.9, 0.5), Row(d + 1.9, g + 0.5, 0.9, 0.5)]
    band(m, FRONT, *WHOLE, d + 0.2, g, gallery[0].d, g, "Concrete_Dark", shade=0.6)
    tier(m, FRONT, gallery, blocks, crowd, seat="Seats_Grey", aisle="Aisle_Grey", ao=lambda k: 0.6, low=low, pitch=0.8, row0=len(FIRST) + len(SECOND))
    e = back(gallery)[0]
    band(m, FRONT, *WHOLE, e, g + 0.5, e, g + 1.0, "Concrete_Dark", shade=0.5)
    band(m, FRONT, *WHOLE, e, g + 1.0, 43.2, g + 1.0, "Concrete_Dark", shade=0.4)
    parts = FRONT.parts
    for name, glass in (("near_left", 1), ("corner_nl", 0), ("left", 0), ("corner_fl", 0), ("far", 1), ("corner_fr", 0), ("right", 0), ("corner_nr", 0), ("near_right", 1)):
        a, b = parts[name]
        band(m, FRONT, a, b, 43.0, g + 1.0, 43.0, 29.2, "Glass_Exec_Box" if glass else "Void", shade=0.9)

    # The top tier.
    f, y = THIRD[0].d - 0.3, THIRD[0].y
    band(m, FRONT, *WHOLE, f, y - 1.2, 43.1, y + 1.5, "Concrete_Dark", shade=0.4)
    band(m, FRONT, *WHOLE, f, y - 1.2, f, y + 0.85, "Fascia_Grey")
    band(m, FRONT, *WHOLE, f, y + 0.85, f + 0.25, y + 0.85, "Fascia_Grey", shade=1.05)
    m.at("Hook_LED_Ribbon")
    band(m, FRONT, *WHOLE, f - 0.04, y - 1.1, f - 0.04, y - 0.2, "LED_Perimeter", uv=1.0)
    m.at("Bowl_Structure")
    blocks = clipped(ringed(FRONT, TOP_AISLES, 0.55, SECTIONS, visitors))
    ways = [Way(s, 1.05, 5, 9) for s in TOP_AISLES]
    tier(m, FRONT, THIRD, blocks, crowd, seat="Seats_Grey", aisle="Aisle_Red", ways=ways, index=1, ao=deep(0.96, 0.72), low=low, pitch=0.82)
    if low:
        band(m, FRONT, *WHOLE, THIRD[0].d, y - 0.8, 52.0, y + (52.0 - THIRD[0].d) * 0.68 - 0.8, "Concrete_Dark", shade=0.6)
    for w in ways:
        way_in(m, FRONT, THIRD, w, frame="Concrete_Light", shade=0.8)
    # The wall behind it: a red band over the last row, wherever that is, and dark sheets up to the roof.
    last = np.array([[r.y + r.rise for r in THIRD if r.d + r.go <= depth][-1] for depth in DEPTH])
    ring = lambda grow, y: lift(WALL + WALL_N * grow, y)
    shell(m, "Concrete_Light", [ring(-0.35, last - 1.4), ring(-0.35, last + 0.7)], shade=0.6)
    shell(m, "Wall_Red", [ring(-0.35, last + 0.7), ring(-0.35, np.minimum(last + 2.1, 42.4))], shade=0.72)
    shell(m, "Back_Dark", [ring(-0.35, np.minimum(last + 2.1, 42.4)), ring(-0.35, 42.7)], shade=0.7)


def lift(p, y):
    return np.stack([p[:, 0], np.broadcast_to(y, len(p)), p[:, 1]], 1)


# --------------------------------------------------------------------------
# The skin: heights of its section, as metres in from its widest line and metres above the pitch.
FACE = np.array([(8.6, 13.7), (4.9, 16.2), (3.0, 19.9), (1.7, 24.7), (0.6, 28.8), (0.0, 32.4), (0.0, 36.8), (1.0, 40.9), (2.6, 44.9), (5.4, 48.8), (8.9, 51.0), (13.3, 52.7), (18.8, 53.2)])
FACE_ROWS, ROOF_ROWS = 12, 18
LIP = 46.6


def face(f):
    """The section at `f`, from 0 at its foot to 1 where the roof begins."""
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(FACE, axis=0), axis=1))])
    return [float(np.interp(f * run[-1], run, FACE[:, k])) for k in (0, 1)]


def level(v):
    """A closed ring of the skin: `v` counts cushions up from the foot, 12 to the shoulder and 18 more to the edge."""
    if v <= FACE_ROWS:
        d, y = face(v / FACE_ROWS)
        return lift(OUTER - OUTER_N * d, y)
    t = (v - FACE_ROWS) / ROOF_ROWS
    f = t * (1.22 - 0.22 * t)  # the cushions get shorter towards the edge
    d, y = FACE[-1]
    p = (OUTER - OUTER_N * d) * (1 - f) + MOUTH * f
    return lift(p, y + (LIP - y) * f**1.35)


def side_of(k):
    """Which roof the upright line `k` belongs to. The corners are shared out down the middle."""
    x, z = MOUTH[k % HALF]
    return ("Near" if z > 0 else "Far") if abs(z) / 42.7 > abs(x) / 61 else "Right" if x > 0 else "Left"


SIDE = [side_of(k) for k in range(HALF)]


def skin(m: Mesh, low: bool):
    rows = FACE_ROWS + ROOF_ROWS
    if low:
        plain(m)
    else:
        cushions(m, rows)
    m.at("Bowl_Structure")
    # One thin gutter runs round the shoulder.
    g = level(FACE_ROWS - 1.0)[:-1] + [0, 0.42, 0]
    for k in range(0, HALF, 2 if low else 1):
        m.beam("Gutter", g[k], g[(k + (2 if low else 1)) % HALF], 0.26, 3)
    # A dark lining inside it throws the shadows, so that the cushions never shade themselves.
    inner = lambda f, w: lift(OUTER - OUTER_N * (face(f)[0] + w), face(f)[1] - (1.6 if f > 0.7 else 0))
    shell(m, "Back_Dark", [inner(f, 1.6)[:: 4 if low else 2] for f in (0, 0.3, 0.6, 0.85, 1)], shade=0.6)
    foot = lambda d, y: lift(OUTER - OUTER_N * d, y)[::2]
    shell(m, "Skin_Lip", [foot(8.6, 13.7), foot(11.6, 13.7)], shade=0.5)
    shell(m, "Glass_Foot", [foot(11.1, STREET - 0.3), foot(9.4, 13.7)], shade=0.95)
    if not low:
        for k in range(0, HALF, 2):
            a, b = lift(OUTER - OUTER_N * 9.9, STREET - 0.2)[k], lift(OUTER - OUTER_N * 7.4, 14.6)[k]
            m.beam("Steel_Grey", a, b, 0.22, 4)


def plain(m: Mesh):
    """The skin as a smooth sheet with the cushions only in its picture."""
    along = np.arange(0, HALF + 1, 2) / 2

    def sheet(material, levels, k0, k1):
        p = np.array([level(v)[::2] for v in levels])[:, :-1]
        n = np.cross(np.roll(p, -1, 1) - np.roll(p, 1, 1), np.gradient(p, axis=0))
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        i = np.arange(k0, k1 + 1)
        g = np.arange(len(levels) * len(i)).reshape(len(levels), len(i))
        a, b, c, d = g[:-1, :-1].ravel(), g[:-1, 1:].ravel(), g[1:, 1:].ravel(), g[1:, :-1].ravel()
        uv = np.stack(np.meshgrid(i * (along[1] - along[0]), -np.asarray(levels, float)), -1)
        m.add(material, p[:, i % p.shape[1]], n[:, i % p.shape[1]], uv, 1.0, np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]))

    m.at("Bowl_Structure")
    sheet("Skin_Facade", (0, 1, 2, 4, 6, 8, 9, 10, 11), 0, TURNS)
    marks = [SIDE[k * 2] for k in range(TURNS)]
    for name in bundle.ROOFS:
        m.at(f"Cutaway_{name}_Roof")
        # The near side starts before the tunnel and ends after it.
        ks = [k for k in range(-TURNS // 2, TURNS // 2) if marks[k % TURNS] == name] if name == "Near" else [k for k in range(TURNS) if marks[k] == name]
        sheet("Skin_Roof", (11, 12, 14, 18, 24, 30), ks[0], ks[-1] + 1)


VENTS = {(7, 21), (11, 20), (16, 21), (21, 20), (27, 21), (33, 20), (38, 21), (43, 20), (48, 21), (53, 20), (57, 21), (63, 20), (68, 21), (73, 20), (79, 21), (84, 20), (89, 21), (93, 20)}


def cushions(m: Mesh, rows):
    """Every cushion on its own: four corners, and a middle that stands out."""
    ring = np.array([level(v / 2)[:-1] for v in range(2 * rows + 1)])
    normal = np.cross(np.roll(ring, -1, 1) - np.roll(ring, 1, 1), np.gradient(ring, axis=0))
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    normal *= np.sign((normal[..., [0, 2]] * OUTER[None, :-1]).sum(-1) + 40 * normal[..., 1])[..., None]
    todo: dict[tuple[str, str], list] = {}
    for v in range(2 * rows + 1):
        for k in range(HALF):
            if (k + v) % 2 == 0:
                continue
            node = "Bowl_Structure" if v < 2 * (FACE_ROWS - 1) else f"Cutaway_{SIDE[k]}_Roof"
            name = "Skin_Vent" if (k, v) in VENTS else "Skin_Facade" if node == "Bowl_Structure" else "Skin_Roof"
            todo.setdefault((node, name), []).append((k, v))
    for (node, name), cells in todo.items():
        m.at(node)
        points, normals, uvs, faces = [], [], [], []
        for k, v in cells:
            c, n = ring[v, k], normal[v, k]
            out = 0.0 if name == "Skin_Vent" else 0.42
            at = [(k, v, c + n * out, n)]
            corners = [(k - 1, v), (k, v - 1), (k + 1, v), (k, v + 1)]
            for a, b in corners:
                inside = 0 <= b <= 2 * rows
                p = ring[b, a % HALF] if inside else c
                lean = p - c
                size = np.linalg.norm(lean)
                q = n + lean / size * (0.30 if a != k else 0.42) if size > 1e-6 and out else n
                at.append((a, b if inside else v, p, q / np.linalg.norm(q)))
            base = len(points)
            for a, b, p, q in at:
                points.append(p)
                normals.append(q)
                uvs.append((a / 2, -b / 2))
            for e in range(4):
                a, b = 1 + e, 1 + (e + 1) % 4
                if 0 <= corners[a - 1][1] <= 2 * rows and 0 <= corners[b - 1][1] <= 2 * rows:
                    # The game turns the light round on the back of a face, so faces wind the way they look.
                    faces.append((base, base + b, base + a))
        m.add(name, points, normals, uvs, 1.0, faces)


def roof(m: Mesh, low: bool):
    """The ceiling with its thin white strips, the smooth lip of the opening, and the lamps."""
    step = 2 if low else 1
    wall, edge = WALL + WALL_N * 0.1, MOUTH + MOUTH_N * 1.1
    for name in bundle.ROOFS:
        ks = [k for k in range(-HALF // 2, HALF // 2) if SIDE[k % HALF] == name] if name == "Near" else [k for k in range(HALF) if SIDE[k] == name]
        i0, i1 = ks[0] // step * step, (ks[-1] + 1 + step - 1) // step * step
        i = np.arange(i0, i1 + 1, step)
        take = lambda p, y: np.stack([p[i % HALF, 0], np.full(len(i), y), p[i % HALF, 1]], 1)
        m.at(f"Cutaway_{name}_Roof")
        steps = (0, 0.5, 1)
        rows = [take(wall * (1 - f) + edge * f, 42.6 + 3.4 * f) for f in steps]
        uv = np.stack(np.meshgrid(i / 2, [0.0, 0.5, 1.0]), -1)
        m.grid("Ceiling", rows, uv=uv, shade=np.array([0.72, 0.86, 1.0])[:, None].repeat(len(i), 1))
        lip = [(1.1, 46.0), (0.45, 45.98), (0.05, 46.15), (0.0, LIP)]
        m.grid("Skin_Lip", [take(MOUTH + MOUTH_N * d, y) for d, y in lip])
        if not low:
            girders(m, i)
        lamps(m, i, low)
    for sx, name, side in ((-1, "NW", "Left"), (1, "SE", "Right")):
        # Big screens hang under the roof in front of both ends.
        m.at(f"Cutaway_{side}_Roof")
        x, y0, y1, w = sx * 70.0, 34.6, 43.8, 10.8
        far_ = x + 0.9 * sx
        m.box("Fascia_Grey", (min(x + 0.05 * sx, far_), y0 - 0.3, -w - 0.3), (max(x + 0.05 * sx, far_), y1 + 0.3, w + 0.3), shade=0.6)
        screen(m, name, (x, y0, -w * sx), (x, y0, w * sx), (x, y1, w * sx), (x, y1, -w * sx))
        for z in (-8, 8):
            m.beam("Lamp_Bar", (x + 0.5 * sx, y1, z), (x + 0.5 * sx, 45.8, z), 0.14, 4)


def girders(m: Mesh, places):
    """White steel under the ceiling: a bar along every second strip, and rings that tie them together."""
    p = lambda k, f, drop: np.array([*(WALL[k % HALF] * (1 - f) + (MOUTH + MOUTH_N * 1.1)[k % HALF] * f), 42.6 + 3.4 * f - drop])[[0, 2, 1]]
    bow = lambda f: 0.5 + 1.5 * math.sin(math.pi * min(1, f * 1.1)) if f < 0.9 else 0.45
    for k in places[:-1]:
        for f0, f1 in ((0.0, 0.3), (0.3, 0.7), (0.7, 1.0)) if k % 2 == 0 else ():
            m.beam("Girder", p(k, f0, bow(f0)), p(k, f1, bow(f1)), 0.17, 3)
        for f in (0.3, 0.7):
            m.beam("Girder", p(k, f, bow(f) if k % 2 == 0 else bow(f) - 0.0), p(k + 1, f, bow(f)), 0.1, 3)


def lamps(m: Mesh, places, low):
    """Floodlights on bars under the ceiling, twelve metres behind the edge, in groups with gaps between them."""
    line = lambda d: MOUTH + MOUTH_N * d
    y = 44.5
    for a, b in zip(places[:-1], places[1:]):
        p, q = (np.array([*line(12.0)[k % HALF]]) for k in (a, b))
        n = MOUTH_N[a % HALF]
        up = lambda v, h, back_=0.0: np.array([v[0] + n[0] * back_, h, v[1] + n[1] * back_])
        m.beam("Lamp_Bar", up(p, y + 0.5, 0.3), up(q, y + 0.5, 0.3), 0.12, 3)
        if a // (2 if low else 1) % 4 == 3:
            continue
        for f in (0.5,) if low else (0.22, 0.5, 0.78):
            c = p + (q - p) * f
            t = (q - p) / np.linalg.norm(q - p) * (0.9 if low else 0.42)
            m.quad("Floodlight_Emissive", up(c - t, y - 0.35, -0.35), up(c + t, y - 0.35, -0.35), up(c + t, y + 0.3, 0.1), up(c - t, y + 0.3, 0.1))


# --------------------------------------------------------------------------
def site(m: Mesh, low: bool):
    """The promenade round the ground, the long esplanade over the car park to the south, and meadows."""
    m.at(bundle.SITE)
    rng = np.random.default_rng(2005)
    count = 72
    turn = np.linspace(0, 2 * math.pi, count + 1)
    inner = (OUTER - OUTER_N * 12.0)[:-1]
    ang = np.arctan2(inner[:, 1], inner[:, 0]) % (2 * math.pi)
    o = np.argsort(ang)
    foot = np.stack([np.interp(turn, ang[o], inner[o, k], period=2 * math.pi) for k in (0, 1)], 1)
    # The edge of the promenade: an oval that opens out to the right, where the esplanade begins.
    rx = np.where(np.cos(turn) > 0, 158.0, 148.0)
    edge = np.stack([np.cos(turn) * rx, np.sin(turn) * 131.0], 1)
    far_ = edge * 1.12
    apron(m, "Promenade", [foot, edge], STREET)
    m.wall("Concrete_Light", edge, STREET, STREET + 1.0, shade=0.95)
    for i in range(count):
        # Meadow slopes down to the service road, but for the side where the esplanade joins.
        if edge[i][0] > 0 and max(abs(edge[i][1]), abs(edge[i + 1][1])) < 68:
            continue
        a, b, c, d = (np.array([p[0], h, p[1]]) for p, h in ((edge[i], STREET), (edge[i + 1], STREET), (far_[i + 1], ROAD), (far_[i], ROAD)))
        m.quad("Meadow", a, b, c, d, shade=0.95)
    span = lambda x0, x1, z0, z1, y, name, shade=1.0: m.quad(name, (x0, y, z1), (x1, y, z1), (x1, y, z0), (x0, y, z0), uv=(x0 / m.tile(name)[0], z0 / m.tile(name)[1], x1 / m.tile(name)[0], z1 / m.tile(name)[1]), shade=shade)
    # The esplanade: strips of dry grass between winding grey paths, with slots that let light into the garage below.
    x0, x1, w = 92.0, 640.0, 68.0
    span(x0, x1, -w, w, STREET - 0.05, "Meadow")
    for z in (-w, w):
        m.quad("Concrete_Light", (x0, ROAD, z), (x1, ROAD, z), (x1, STREET, z), (x0, STREET, z), shade=0.8)
    for k, (z, wide) in enumerate(((-52, 7), (-26, 8), (0, 11), (26, 8), (52, 7))):
        xs = np.linspace(x0, x1, 9 if low else 22)
        sway = z + np.sin(xs / 58 + k * 1.7) * 6.5
        m.grid("Path", [np.stack([xs, np.full_like(xs, STREET), sway + e * wide / 2], 1) for e in (1, -1)])
    for x in np.arange(190, 620, 34):
        for z in (-39, -13, 13, 39):
            u = x + (17 if z % 2 else 0)
            m.box("Light_Well", (u - 6, STREET - 0.1, z - 1.6), (u + 6, STREET + 0.5, z + 1.6), skip="y", shade=0.9)
    apron(m, "Asphalt", [far_, far_ * [1.07, 1.08]], ROAD)
    big = np.stack([np.cos(turn) * 760, np.sin(turn) * 560], 1)
    apron(m, "Meadow", [far_ * [1.07, 1.08], far_ * 1.6, big], ROAD - 0.05, shade=0.92)
    # Coaches park in a long loop to the left.
    span(-262, -186, -96, 96, ROAD + 0.03, "Car_Park")
    for k in range(40 if low else 120):
        t, r = rng.uniform(0, 2 * math.pi), rng.uniform(1.35, 2.5)
        x, z = math.cos(t) * 158 * r, math.sin(t) * 140 * r
        if x > 80 and abs(z) < 90 or -270 < x < -180 and abs(z) < 104:
            continue
        m.tree(x, z, ROAD, rng.uniform(6, 12), rng)
    # Lamp posts along the esplanade and round the promenade.
    for x in np.arange(150, 620, 60 if low else 36):
        for z in (-w + 6, w - 6):
            m.beam("Steel_Grey", (x, STREET, z), (x, STREET + 9, z), 0.12, 4)
    for k in range(0, count, 6 if low else 3):
        p = edge[k] * 0.965
        m.beam("Steel_Grey", (p[0], STREET, p[1]), (p[0], STREET + 8, p[1]), 0.12, 4)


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
    skin(m, low)
    roof(m, low)
    site(m, low)
    return m, crowd


META = {
    "name": "Allianz Arena",
    "aliases": ["Allianz Arena München", "Allianz Arena Munich", "Fußball Arena München", "Munich Football Arena"],
    "clearance": {"clearance_x": 6.1, "clearance_z": 5.9},
    "capacity": 75024,
    "nameless": True,
    "under_roof": {"Left": ["Hook_Scoreboard_NW"], "Right": ["Hook_Scoreboard_SE"]},
    "cameras": {
        "stadium_pan": {"orbit_radius": 46.0, "height_y": 24.0, "target_y": 21.0, "start_angle_deg": 58.0, "sweep_deg": 34.0},
        "crowd_home": {"pos": [44.0, 2.8, -2.0], "aim": [72.0, 5.6, -4.0]},
        "crowd_away": {"pos": [-40.0, 20.0, -20.0], "aim": [-82.0, 31.0, -62.0]},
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
        {"material": "Glass_Foot", "day": 0.0, "night": 0.9},
        # The cushions glow red on match nights, but only on the outside wall.
        {"material": "Skin_Facade", "day": 0.0, "night": 0.85},
        # Grass colours the light from below, so the pale undersides get some grey of their own.
        {"material": "Ceiling", "day": 0.3, "night": 0.06},
        {"material": "Skin_Lip", "day": 0.25, "night": 0.04},
    ],
    "no_shadow_cast": ["Skin_Facade", "Skin_Roof", "Skin_Vent", "Skin_Lip", "Gutter", "Glass_Exec_Box", "Floodlight_Emissive", "Girder", "Lamp_Bar", bundle.SITE],
    # The street, and half the size of the opening in it that the stands cover, for the Club Estate.
    "estate": {"street": STREET, "well": [98.0, 82.0], "hide": [bundle.SITE]},
    "floodlights": [[-40.0, 42.0, -48.0], [40.0, 42.0, -48.0], [-40.0, 42.0, 48.0], [40.0, 42.0, 48.0]],
}


def cushion_card(lit=False) -> Image.Image:
    """One cushion's worth of the skin: thin grey seams that cross in the middle, and soft light on what they hold."""
    w, h = 512, 256
    x, y = (np.arange(w) + 0.5) / w, (np.arange(h) + 0.5) / h
    u, v = np.meshgrid(x, y)
    # Seams run corner to corner. A cushion is about 16 m wide and 4.2 m high.
    a, b = u - v, u + v
    cross = lambda t: abs((t + 0.5) % 1 - 0.5)
    near = np.minimum(cross(a), cross(b)) / math.hypot(1 / 16.0, 1 / 4.2)
    seam = np.clip((near - 0.05) / 0.07, 0, 1)
    if lit:
        return textures.grey((0.34 + 0.66 * np.clip(near / 1.7, 0, 1) ** 0.7) * (0.25 + 0.75 * seam))
    return textures.grey((0.9 + 0.09 * np.clip(near / 1.2, 0, 1)) * (0.58 + 0.42 * seam))


def ceiling() -> Image.Image:
    """Dark sheets between thin white strips, two to a picture."""
    size = 128
    x = np.arange(size) / size
    strip = (abs((x * 2) % 1 - 0.5) > 0.47).astype(float)
    v = np.repeat((0.6 + 0.4 * strip)[None], size, 0) * (0.95 + textures.noise((size, size), 3, 8) * 0.1)
    v[:: size // 8] *= 0.86
    return textures.grey(v)


def bays() -> Image.Image:
    """Two rows of parking bays and the lane between them, with some cars."""
    rng = np.random.default_rng(10)
    im = np.repeat((0.8 + textures.noise((256, 256), 6, 10) * 0.2)[..., None], 3, 2)
    for y0 in (20, 180):
        for x in range(0, 256, 32):
            im[y0 : y0 + 56, x : x + 2] = 1.6
            if rng.random() < 0.5:
                im[y0 + 6 : y0 + 50, x + 7 : x + 27] = rng.choice([[1.7, 1.7, 1.7], [0.5, 0.5, 0.55], [1.2, 1.25, 1.3], [1.4, 0.4, 0.4], [0.4, 0.6, 1.2]])
                im[y0 + 16 : y0 + 24, x + 9 : x + 25] = 0.35
    return Image.fromarray(np.clip(im * 150, 0, 255).astype("u1"))


def pictures() -> dict[str, Image.Image]:
    return {
        **textures.standard(),
        "aisle_plain": textures.aisle_steps().convert("L").convert("RGB"),
        "cushions": cushion_card(),
        "cushions_lit": cushion_card(True),
        "ceiling": ceiling(),
        "bays": bays(),
    }


if __name__ == "__main__":
    bundle.write(build, pictures(), slug="allianz-arena", half=(52.5, 34.0), meta=META, played=[(105.0, 68.0)], out=Path(sys.argv[1]) if len(sys.argv) > 1 else None)
