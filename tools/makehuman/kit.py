# Cut and sew the match kit: shirt, shorts, socks and boots for the athlete.
#
#   python3 tools/makehuman/kit.py [--from <dir with the athlete.bin and .json of finish.py>]
#
# Runs after finish.py and needs numpy, scipy and Pillow, not Blender. Every
# garment is a set of rectangular patches, like the panels of a real shirt.
# Each patch is laid on a smooth shape, so the detail levels are simply every
# second or fourth row and column of the same vertices. Bone weights and body
# morphs come from the fitted shells of fit.py. Creases, seams and padding are
# drawn into one shared picture, maps/athlete/kit.webp (see `relief`).
#
# Players don't all wear it alike. The shirt and shorts are cut twice, and the
# way from the usual cut to a loose one is a morph; a tight fit goes a little
# the other way. Three socks and three boots are separate groups of triangles
# (`worn` in athlete.json), so nobody pays for what they don't wear.
import json, sys
from concurrent.futures import ProcessPoolExecutor
from multiprocessing import get_context
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import distance_transform_edt, map_coordinates
from scipy.spatial import cKDTree

import limbs

HOME = Path(__file__).resolve().parents[2] / "src/screens/career/live/three/maps/athlete"
SOURCE = Path(sys.argv[sys.argv.index("--from") + 1]) if "--from" in sys.argv else HOME
SHIRT, SHORTS, SOCKS, BOOTS = 1, 2, 3, 4
ROWS, STEPS = [1, 2, 4, 4], [1, 2, 2, 4]  # every which row and column is kept at each detail level
GROUND = -0.967  # everything is measured from the pelvis, in metres
ATLAS, PIXELS = 1.52, 1536  # metres across the shared picture, and its size

# --- the fitted body ----------------------------------------------------------
meta = json.loads((SOURCE / "athlete.json").read_text())
if not meta.get("tailored") or meta.get("kit"):
    raise SystemExit("Expected the output of finish.py; pass its folder with --from")
data = (SOURCE / "athlete.bin").read_bytes()


def read(offset, dtype, width):
    return np.frombuffer(data, dtype, meta["count"] * width, offset).reshape(-1, width).copy()


body = {k: read(meta[k], t, w) for k, t, w in [("position", "<f4", 3), ("normal", "i1", 3), ("uv", "<f4", 2), ("skinIndex", "u1", 4),
                                              ("skinWeight", "u1", 4), ("part", "u1", 1), ("detail", "u1", 4)]}
body_morphs = {m["name"]: read(m["offset"], "<i2", 3) for m in meta["morphs"]}
body_levels = [np.frombuffer(data, "<u4", l["count"], l["offset"]).reshape(-1, 3) for l in meta["levels"]]
body_weights = np.zeros((meta["count"], 23))
np.put_along_axis(body_weights, body["skinIndex"].astype(int), body["skinWeight"] / 255.0, 1)
body_weights, body_levels = limbs.sculpt(body, body_morphs, body_weights, body_levels)
body_part = body["part"][:, 0]


def joint(i):
    parent, *offset = meta["config"][i]
    return np.array(offset) + (joint(parent) if parent >= 0 else 0)


joints = np.array([joint(i) for i in range(23)])

# --- shapes as distance functions (negative inside) -----------------------------
interp = np.interp


def mirrored(p):
    q = p.copy()
    q[:, 0] = np.abs(q[:, 0])
    return q


def ease(lo, hi, v):
    t = np.clip((v - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def blend(a, b, k):
    """The union of two shapes with a soft fillet of width k."""
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b * (1 - h) + a * h - k * h * (1 - h)


def capsule(p, a, b, ra, rb, deep=1.0):
    """A rounded cone from a to b, `deep` times as thick front to back."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = b - a
    t = np.clip((p - a) @ d / (d @ d), 0, 1)
    q = p - a - t[:, None] * d
    q[:, 2] /= deep
    return np.linalg.norm(q, axis=1) - (ra + (rb - ra) * t)


def tube(p, table, e):
    """An upright tube: half width, half depth and centre by height, squared off by e."""
    y, a, b, c = table
    a, b, c = interp(p[:, 1], y, a), interp(p[:, 1], y, b), interp(p[:, 1], y, c)
    k = (np.abs(p[:, 0] / a) ** e + np.abs((p[:, 2] - c) / b) ** e) ** (1 / e)
    return (k - 1) * np.minimum(a, b)


def gradient(f, p, e=1e-3):
    g = np.stack([f(p + e * axis) - f(p - e * axis) for axis in np.eye(3)], 1)
    return g / (np.linalg.norm(g, axis=1, keepdims=True) + 1e-9)


def settle(f, p, off=0.0, n=8):
    for _ in range(n):
        p = p - gradient(f, p) * (f(p) - off)[:, None] * 0.85
    return p


def cast(f, start, way, far=0.32, step=0.002):
    """From inside a shape, the first point on its surface along each direction."""
    start, way = np.broadcast_to(start, way.shape), way / np.linalg.norm(way, axis=1, keepdims=True)
    t = np.zeros(len(way))
    live = np.ones(len(way), bool)
    while live.any() and t.max() < far:
        inside = f(start + way * (t + step)[:, None]) < 0
        live &= inside
        t += step * live
    lo, hi = t, t + step
    for _ in range(12):
        mid = (lo + hi) / 2
        inside = f(start + way * mid[:, None]) < 0
        lo, hi = np.where(inside, mid, lo), np.where(inside, hi, mid)
    return start + way * lo[:, None]


def even(points, cells):
    """The same open curve with evenly spaced points."""
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))]
    return np.stack([interp(np.linspace(0, s[-1], cells + 1), s, c) for c in points.T], 1)


def coons(bottom, top, left, right):
    """A grid of points between four curves that share their corners."""
    v, u = np.linspace(0, 1, len(left))[:, None, None], np.linspace(0, 1, len(bottom))[None, :, None]
    ruled = (1 - v) * bottom[None] + v * top[None] + (1 - u) * left[:, None] + u * right[:, None]
    corners = (1 - v) * ((1 - u) * bottom[0] + u * bottom[-1]) + v * ((1 - u) * top[0] + u * top[-1])
    return ruled - corners


# --- garments made of patches ---------------------------------------------------
class Patch:
    """A grid of points [rows + 1, columns + 1, 3] and where it lies in the shared picture."""

    def __init__(self, points, part, uv=None, detail=(1, 0, 0, 0), levels=None, inside=False):
        self.points, self.part, self.inside = np.asarray(points, float), part, inside
        rows, columns = self.points.shape[0] - 1, self.points.shape[1] - 1
        self.uv = np.zeros((rows + 1, columns + 1, 2)) if uv is None else uv
        self.detail = np.broadcast_to(np.asarray(detail, float), (rows + 1, columns + 1, 4)).copy()
        # Per level: which rows and columns to keep. None drops the patch.
        self.levels = levels or [(range(0, rows + 1, r), range(0, columns + 1, s)) for r, s in zip(ROWS, STEPS)]
        self.shape = (rows + 1, columns + 1)

    def quads(self, level=0):
        if self.levels[level] is None:
            return np.zeros((0, 4), int)
        r, c = (np.array(list(q)) for q in self.levels[level])
        ids = np.arange(self.shape[0] * self.shape[1]).reshape(self.shape)[np.ix_(r, c)]
        return np.stack([ids[:-1, :-1], ids[:-1, 1:], ids[1:, 1:], ids[1:, :-1]], -1).reshape(-1, 4)


def triangles(quads):
    return np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])


class Garment:
    """Patches sewn together where their points coincide."""

    def __init__(self, patches):
        self.patches = patches
        flat = np.concatenate([p.points.reshape(-1, 3) for p in patches])
        _, first, self.ids = np.unique(np.round(flat, 6), axis=0, return_index=True, return_inverse=True)
        self.ids = self.ids.ravel()
        self.points = flat[first]
        self.starts = np.cumsum([0] + [p.points.shape[0] * p.points.shape[1] for p in patches])
        self.quads = np.concatenate([self.ids[p.quads() + s] for p, s in zip(patches, self.starts)])
        e = np.concatenate([self.quads[:, [k, (k + 1) % 4]] for k in range(4)])
        e = np.unique(np.sort(e, 1), axis=0)
        self.edges = e[e[:, 0] != e[:, 1]]

    def near(self, points):
        """The sewn points at these places."""
        return np.unique(cKDTree(self.points).query(np.asarray(points).reshape(-1, 3))[1])

    def average(self, values):
        a, b = np.r_[self.edges[:, 0], self.edges[:, 1]], np.r_[self.edges[:, 1], self.edges[:, 0]]
        n = np.maximum(np.bincount(a, minlength=len(values)), 1)
        return np.stack([np.bincount(a, v[b], len(values)) for v in values.T], 1) / n[:, None]

    def relax(self, f, fixed, rounds=60, keep=None):
        """Even out the grid while it slides over the shape."""
        free = np.ones(len(self.points), bool)
        free[fixed] = False
        p = self.points
        for _ in range(rounds):
            q = 0.5 * p + 0.5 * self.average(p)
            q = q - gradient(f, q) * f(q)[:, None]
            p = np.where(free[:, None], q, p)
            if keep:
                p = keep(p)
        self.points = p

    def normals(self, points):
        p = points[self.quads]
        n = np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 1])
        out = np.stack([np.bincount(self.quads.ravel(), np.repeat(c, 4), len(points)) for c in n.T], 1)
        return out / (np.linalg.norm(out, axis=1, keepdims=True) + 1e-12)

    def face(self, f):
        """Turn the patches that look inwards."""
        flat, normal = self.points[self.ids], self.normals(self.points)[self.ids]
        for patch, s in zip(self.patches, self.starts):
            n = patch.shape[0] * patch.shape[1]
            q = patch.points = flat[s:s + n].reshape(*patch.shape, 3)
            d = np.cross(q[1:, 1:] - q[:-1, :-1], q[1:, :-1] - q[:-1, 1:]).reshape(-1, 3)
            middle = (q[1:, 1:] + q[:-1, :-1]).reshape(-1, 3) / 2
            if (d * gradient(f, middle)).sum() < 0:
                patch.points, patch.uv, patch.detail = patch.points[:, ::-1], patch.uv[:, ::-1], patch.detail[:, ::-1]
        return Garment(self.patches)


def flatten(points, rounds=400):
    """Lay a patch flat, as its paper pattern: distances along rows, columns and diagonals are kept."""
    rows, columns = points.shape[:2]
    across = np.linalg.norm(np.diff(points, axis=1), axis=2)
    along = np.linalg.norm(np.diff(points, axis=0), axis=2)
    u = np.concatenate([np.zeros((rows, 1)), np.cumsum(across, 1)], 1)
    u -= u[:, [columns // 2]]
    v = np.repeat(np.r_[0, np.cumsum(along.mean(1))][:, None], columns, 1)
    q = np.stack([u, v], -1).reshape(-1, 2)
    ids = np.arange(rows * columns).reshape(rows, columns)
    pairs = np.concatenate([np.stack([ids[a].ravel(), ids[b].ravel()], 1) for a, b in [
        (np.s_[:, :-1], np.s_[:, 1:]), (np.s_[:-1], np.s_[1:]), (np.s_[:-1, :-1], np.s_[1:, 1:]), (np.s_[:-1, 1:], np.s_[1:, :-1])]])
    flat = points.reshape(-1, 3)
    rest = np.linalg.norm(flat[pairs[:, 0]] - flat[pairs[:, 1]], axis=1)
    count = np.bincount(pairs.ravel(), minlength=len(q))[:, None]
    for _ in range(rounds):
        d = q[pairs[:, 0]] - q[pairs[:, 1]]
        l = np.linalg.norm(d, axis=1) + 1e-12
        move = d * ((l - rest) / l / 2)[:, None]
        push = np.zeros_like(q)
        np.add.at(push, pairs[:, 0], -move)
        np.add.at(push, pairs[:, 1], move)
        q = q + push / count * 1.6
    q -= q.min(0)
    return q.reshape(rows, columns, 2)


def place(patch, x, y, scale=1.0):
    """Give a patch its place in the shared picture; returns the room it takes, in metres."""
    q = flatten(patch.points)
    patch.uv = (q * scale + [x, y]) / ATLAS
    size = q.reshape(-1, 2).max(0) * scale
    if x + size[0] > ATLAS or y + size[1] > ATLAS:
        raise SystemExit("The shared picture is too small")
    return size


def lip(ring, inner, normal, depth, thickness=0.0016):
    """Fold an edge in, so cloth has a thickness: the edge, just behind it, and `depth` inside."""
    way = inner - ring
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    return np.stack([ring, ring - normal * thickness - way * 0.0004, ring - normal * (thickness + 0.0012) + way * depth])


# --- wearing it: bone weights, morphs and the way back to the bind pose ------------
def turn(angle):
    c, s = np.cos(angle), np.sin(angle)
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1.0]])


def unpose(points, weights, turns):
    """Undo a pose: `turns` maps bones to a rotation about the front axis at their joint."""
    m, o = np.zeros((len(points), 3, 3)), np.zeros((len(points), 3))
    for bone in range(23):
        r = turn(turns.get(bone, 0.0))
        m += weights[:, bone, None, None] * r
        o += weights[:, bone, None] * (joints[bone] - r @ joints[bone])
    return np.linalg.solve(m, (points - o)[..., None])[..., 0]


def donor(parts, bones, near=48, reach=0.014):
    """Read weights and morphs off the fitted shells, blended over a couple of centimetres.

    Only from places that move with `bones` and look the same way: the hands hang
    beside the shorts, and the inside of an arm against the side of the shirt.
    """
    others = np.setdiff1d(np.arange(23), bones)
    ids = np.flatnonzero(np.isin(body_part, parts) & (body_weights[:, others].sum(1) < .3))
    tree = cKDTree(body["position"][ids])

    out = body["normal"][ids] / 127.0

    def sample(points, normals):
        d, i = tree.query(points, k=near)
        away = np.clip(1 - (out[i] * normals[:, None]).sum(2), 0, 2) * .03
        d = d + away
        w = np.exp(-((d - d.min(1, keepdims=True)) / reach) ** 2)
        w /= w.sum(1, keepdims=True)
        mix = lambda a: (a[ids[i]] * w[..., None]).sum(1)
        weights = mix(body_weights)
        weights[:, others] = 0
        return weights / weights.sum(1, keepdims=True), {k: mix(v.astype(float)) for k, v in body_morphs.items()}

    return sample


def wear(garment, parts, bones, turns, guess, soften=6, smooth=12, steady=None):
    """Bind-pose points, weights and morphs of a garment cut in a pose."""
    sample = donor(parts, bones)
    bind = guess(garment.points)
    for _ in range(4):
        weights, morphs = sample(bind, garment.normals(bind))
        for _ in range(soften):
            weights = 0.5 * weights + 0.5 * garment.average(weights)
        if steady:
            weights = steady(bind, weights)
        bind = unpose(garment.points, weights, turns)
    for name in morphs:
        for _ in range(smooth):
            morphs[name] = 0.5 * morphs[name] + 0.5 * garment.average(morphs[name])
    return bind, weights, morphs


# --- fit --------------------------------------------------------------------------
LOOSE = 0.0  # 0 cuts the usual kit, 1 the loose one


def loosely(cut):
    global LOOSE, ARM, ALONG, OUT
    usual = ARM, ALONG, OUT
    LOOSE, (ARM, ALONG, OUT) = 1.0, hold_arms(LOOSE_ARM)  # wide sleeves would touch the shirt's sides
    garment = cut()
    LOOSE, (ARM, ALONG, OUT) = 0.0, usual
    return garment


def looser(garment, loose, bind, weights, turns):
    """The morph from the usual cut to the loose one, in the bind pose."""
    points = np.zeros_like(garment.points)
    points[garment.ids] = np.concatenate([p.points.reshape(-1, 3) for p in loose.patches])
    move = unpose(points, weights, turns) - bind
    print("a loose fit moves the cloth by up to", round(float(np.linalg.norm(move, axis=1).max()), 3), "m")
    return move / meta["morphStep"]


# --- shirt ----------------------------------------------------------------------
# Cut with the arms a little away from the body, as a standing player holds them.
LOOSE_ARM = 0.46
hold_arms = lambda angle: (angle, np.array([np.sin(angle), -np.cos(angle), 0]), np.array([np.cos(angle), np.sin(angle), 0]))
ARM, ALONG, OUT = hold_arms(0.26)
SHOULDER = joints[12] - [.004, 0, 0]  # the middle of the upper arm is a little inside the joint
HEM, CUFF = 0.0465, 0.166  # the shirt's lower edge, and the sleeve's length from the shoulder
TORSO = np.array([
    [.040, .047, .053, .062, .078, .11, .16, .21, .27, .33, .38, .43, .47, .52, .545, .575, .64],
    [.139, .149, .1555, .1600, .1625, .1590, .1545, .1530, .1545, .1575, .158, .150, .130, .088, .069, .060, .058],
    [.106, .116, .1225, .1265, .1275, .1210, .1130, .1090, .1125, .1185, .1180, .1070, .090, .066, .059, .054, .052],
    [.018, .021, .024, .026, .029, .033, .035, .034, .033, .028, .022, .015, .012, .012, .015, .019, .024]])
# How much wider and deeper a loose shirt is, by the same heights; it is longer too.
ROOM = np.array([
    [.010, .012, .0135, .015, .016, .017, .0175, .0170, .0145, .0095, .005, .001, 0, 0, 0, 0, 0],
    [.010, .011, .0120, .013, .014, .015, .0155, .0150, .0125, .0080, .004, .001, 0, 0, 0, 0, 0]])
DROP, REACH = .024, .020  # the hem and the cuffs of a loose shirt
down_arm = lambda u, z: SHOULDER + ALONG * u + [0, 0, z]
hanging = lambda y: np.where(y < .165, .165 - (.165 - y) * (1 + LOOSE * DROP / (.165 - HEM)), y)
cuff_at = lambda: CUFF + LOOSE * REACH


def torso_shape(p):
    y = np.where(p[:, 1] < .165, .165 - (.165 - p[:, 1]) / (1 + LOOSE * DROP / (.165 - HEM)), p[:, 1])
    table = TORSO + LOOSE * np.array([0 * TORSO[0], *ROOM, 0 * TORSO[0]])
    d = tube(np.stack([p[:, 0], y, p[:, 2]], 1), table, 2.35)
    return blend(d, capsule(mirrored(p), (.085, .41, -.045), (.085, .33, -.045), .048, .045), .04)


def shirt_shape(p):
    q = mirrored(p)
    yoke = [(.056, .508, -.010), (.108, .478, -.002), (.156, .460, .004), (.189, .433, .008)]  # out to the round of the shoulder
    arm = [*yoke, down_arm(.10, -.004), down_arm(.17, .0055), down_arm(.30, .020)]
    girth = np.array([.0455, .0470, .0490, .0505, .0530, .0530, .0530]) + LOOSE * np.array([0, 0, .0005, .0025, .0065, .0095, .0110])
    deep = [1.10, 1.10, 1.10, 1.12, 1.13, 1.14, 1.14]
    sleeve = np.full(len(p), 9.0)
    for a, b, ra, rb, dz in zip(arm, arm[1:], girth, girth[1:], deep):
        sleeve = np.minimum(sleeve, capsule(q, a, b, ra, rb, dz))
    return blend(torso_shape(p), sleeve, .024)


def neckline(angles):
    """The collar's upper edge, and the shirt surface below it, by angle round the neck."""
    angles = (angles + np.pi) % (2 * np.pi) - np.pi
    a = np.degrees(np.abs(angles))
    k = [0, 20, 40, 60, 80, 100, 120, 140, 160, 180]
    r = PchipInterpolator(k, [.0630, .0640, .0665, .0690, .0710, .0715, .0695, .0640, .0595, .0585])(a)
    y = PchipInterpolator(k, [.5125, .5150, .5225, .5345, .5480, .5555, .5560, .5530, .5500, .5490])(a)
    away = np.stack([np.sin(angles), 0 * angles, np.cos(angles)], 1)
    top = away * r[:, None] + np.stack([0 * y, y, 0 * y + .022], 1)
    rows = [settle(shirt_shape, top)]
    for _ in range(8):
        g = gradient(shirt_shape, rows[-1])
        d = away - np.array([0, .8, 0])
        d -= (d * g).sum(1, keepdims=True) * g
        d /= np.linalg.norm(d, axis=1, keepdims=True)
        rows.append(settle(shirt_shape, rows[-1] + d * .0024))
    return top, np.array(rows)


def cut_shirt():
    across, below, above, shoulder_cells, neck_cells, sleeve_rows = 28, 12, 12, 8, 12, 8
    f = shirt_shape
    # Rings round the body from the hem to the armpit, starting at the right side seam.
    heights = hanging(np.array([HEM, .054, .064, .080, .105, .135, .165, .195, .225, .255, .285, .313, .340]))
    front, back = np.zeros((below + 1, across + 1, 3)), np.zeros((below + 1, across + 1, 3))
    turnabout = np.linspace(-np.pi / 2, np.pi / 2, 181)
    for r, y in enumerate(heights):
        centre = np.array([0, y, interp(y, TORSO[0], TORSO[3])])
        for panel, sign in ((front, 1), (back, -1)):
            panel[r] = even(cast(f if y < .3 else torso_shape, centre, np.stack([np.sin(turnabout), 0 * turnabout, sign * np.cos(turnabout)], 1)), across)
    # Armholes: a loop from the armpit over the front to the shoulder and down the back.
    holes = {}
    for side in (1, -1):
        up = np.array([-.10 * side, 1, 0]) / np.hypot(.10, 1)
        a = np.linspace(0, 2 * np.pi, 361)
        loop = cast(f, np.array([.160 * side, .408, .012]), -np.cos(a)[:, None] * up + np.sin(a)[:, None] * [0, 0, 1])
        tip = np.argmax(loop[90:271, 1]) + 90
        holes[side] = even(loop[:tip + 1], above), even(loop[tip:], above)[::-1]
    for panel, k in ((front, 0), (back, 1)):
        panel[below, 0], panel[below, -1] = holes[-1][k][0], holes[1][k][0]
        panel[below - 1, [0, -1], 1] -= .004
    # Shoulder seams run from the neck to the top of the armhole.
    seam_angle = np.radians(97)
    ring = lambda a: neckline(a)[1][5]
    neck_front = ring(np.linspace(-seam_angle, seam_angle, neck_cells + 1))
    neck_back = ring(np.linspace(-seam_angle, seam_angle - 2 * np.pi, neck_cells + 1))
    upper = []
    for k, (panel, neck) in enumerate(((front, neck_front), (back, neck_back))):
        def seam(a, b):
            t = np.linspace(0, 1, 60)[:, None]
            line = a + (b - a) * t
            line = cast(f, line - [0, .03, 0], np.tile([0.0, 1, 0], (60, 1)), .08, .001)
            line[0], line[-1] = a, b
            return even(line, shoulder_cells)
        top = np.concatenate([seam(holes[-1][k][-1], neck[0]), neck[1:-1], seam(neck[-1], holes[1][k][-1])])
        grid = coons(panel[below], top, holes[-1][k], holes[1][k])
        upper.append(grid)
    sleeves = []
    for side in (1, -1):
        loop = np.concatenate([holes[side][0], holes[side][1][::-1][1:]])
        mirror = np.array([side, 1, 1])
        end = down_arm(cuff_at(), .0055)
        a = np.linspace(0, 2 * np.pi, 2 * above + 1)
        cuff = cast(f, end * mirror, (-np.cos(a)[:, None] * OUT + np.sin(a)[:, None] * [0, 0, 1]) * mirror)
        cuff[-1] = cuff[0]
        grid = [loop]
        for r in range(1, sleeve_rows):
            t = r / sleeve_rows
            q = loop * (1 - t) + cuff * t
            axis = (np.array([.165, .408, .012]) * (1 - t) + end * t) * mirror
            grid.append(settle(f, axis + (q - axis) * 1.02))
        sleeves.append(np.array([*grid, cuff]))
    # A sleeve is too thin to lose more than every other column.
    wide = lambda points, sleeve=0: Patch(points, SHIRT, detail=(1, sleeve, 0, 0), levels=[(range(0, len(points), r), range(0, len(points[0]), min(s, 2))) for r, s in zip(ROWS, STEPS)] if sleeve else None)
    g = Garment([wide(front), wide(back), wide(upper[0]), wide(upper[1]), wide(sleeves[0], 1), wide(sleeves[1], 1)])
    hem = g.near(front[0]), g.near(back[0])
    edge = np.concatenate([*hem, g.near(neck_front), g.near(neck_back), g.near(sleeves[0][-1]), g.near(sleeves[1][-1])])
    g.relax(f, edge)
    g = g.face(f)
    # Trim at the cuffs, by distance from the edge.
    for patch in g.patches[4:]:
        u = (np.abs(patch.points[..., 0]) - SHOULDER[0]) * ALONG[0] + (patch.points[..., 1] - SHOULDER[1]) * ALONG[1]
        patch.detail[..., 0] = np.clip((cuff_at() - u) / .05, 0, 1)
    return g


def shirt_edges(g):
    """The folded hem and cuffs, and the ribbed collar band."""
    n = g.normals(g.points)
    flat = lambda patch, s, a: a[g.ids[s:s + patch.shape[0] * patch.shape[1]]].reshape(*patch.shape, 3)
    folds = []
    first = [range(3), [0, 2], None, None]
    for k in (0, 1, 4, 5):
        patch = g.patches[k]
        p, m = flat(patch, g.starts[k], g.points), flat(patch, g.starts[k], n)
        # The edge is the first row of the body and the last row of a sleeve.
        r, inner = (0, 1) if k < 2 else (-1, -2)
        fold = lip(p[r], p[inner], m[r], .012)
        columns = patch.shape[1]
        levels = [None if q is None else (q, range(0, columns, s)) for q, s in zip(first, STEPS)]
        uv = np.repeat(patch.uv[r][None], 3, 0)
        detail = np.repeat(patch.detail[r][None], 3, 0)
        folds.append(Patch(fold[::-1] if k < 2 else fold, SHIRT, uv, detail[0, 0], levels, inside=True))
        folds[-1].detail[:] = detail
    a = np.linspace(-np.pi, np.pi, 49)
    top, rows = neckline(a)
    away = np.stack([np.sin(a), 0 * a, np.cos(a)], 1)
    last = len(rows) - 1
    lift = (1 - np.arange(last + 1) / last) ** 1.6
    band = np.array([r + gradient(shirt_shape, r) * (.0030 if i < last else -.0014) + (top - rows[0]) * lift[i] for i, r in enumerate(rows)])
    inside = [band[0] - away * .0020 - [0, .010, 0], band[0] - away * .0018 - [0, .0008, 0]]
    points = np.array([*inside, band[0], band[2], band[5], band[8]])
    rows_kept = [range(6), [1, 2, 4, 5], [2, 5], [2, 5]]
    collar = Patch(points[:, ::-1], SHIRT, detail=(.004 / .05, 0, 0, 0), levels=[(r, range(0, 49, s)) for r, s in zip(rows_kept, STEPS)])
    return folds, collar


def shirt_pose(points):
    """Where the shirt goes with the arms down: a first guess for `wear`."""
    side = np.sign(points[:, 0])[:, None]
    q = np.abs(points[:, :1]) * [1, 0, 0] + points * [0, 1, 1]
    share = ease(-.02, .05, (q - [.160, .408, .012]) @ (OUT * .8 + ALONG * .6))[:, None]
    arm = (q - SHOULDER) @ turn(-ARM).T + SHOULDER
    q = q * (1 - share) + arm * share
    return q * np.hstack([side, np.ones((len(q), 2))])


def printed(bind, weights):
    """The crest, sponsor and name ride on the chest: raised arms pull at the cloth beside them."""
    calm = ease(.158, .116, np.abs(bind[:, 0])) * ease(.462, .420, bind[:, 1])
    arms = weights[:, [6, 12]].sum(1) * calm
    weights = weights.copy()
    weights[:, [6, 12]] *= 1 - calm[:, None]
    rest = np.delete(np.arange(23), [6, 12])
    weights[:, rest] *= (1 + arms / np.maximum(weights[:, rest].sum(1), 1e-6))[:, None]
    return weights


# --- shorts ----------------------------------------------------------------------
# Cut with the feet apart, like the shirt, then brought back to the bind pose.
STANCE = 0.068
WAIST, LEG_HEM = 0.060, -0.300
HIPS = np.array([
    [-.165, -.13, -.103, -.05, .003, .035, .055, .062, .12],
    [.1885, .1850, .1815, .1735, .1655, .1590, .1530, .1510, .1360],
    [.112, .1165, .1195, .1240, .1235, .1180, .1130, .1110, .0960],
    [.006, .004, .004, .008, .014, .020, .024, .024, .028]])


def shorts_shape(p):
    q, y = mirrored(p), p[:, 1]
    outer = interp(-y, [.05, .10, .156, .209, .262, .300, .34], [.1735, .1812, .1875, .1935, .1985, .2020, .2055])
    inner = interp(-y, [.05, .10, .156, .170, .209, .262, .300, .34], [-.03, -.02, -.006, .0025, .0085, .0195, .0275, .035])
    outer, inner = outer + LOOSE * interp(-y, [.05, .15, .25, .33], [0, .004, .008, .011]), inner - LOOSE * interp(-y, [.17, .33], [0, .004])
    centre, half = (outer + inner) / 2, (outer - inner) / 2
    deep, z = interp(-y, [.03, .10, .156, .300], [.1235, .1190, .1140, .1050]) + LOOSE * interp(-y, [.05, .18, .33], [0, .005, .010]), interp(-y, [.05, .30], [.007, .012])
    leg = ((np.abs((q[:, 0] - centre) / half) ** 2.3 + np.abs((p[:, 2] - z) / deep) ** 2.3) ** (1 / 2.3) - 1) * np.minimum(half, deep)
    w = ease(-.085, -.160, y)
    hips = HIPS + LOOSE * np.array([[0], [1], [1], [0]]) * interp(HIPS[0], [-.13, 0], [.005, 0])
    return tube(p, hips, 2.5) * (1 - w) + leg * w


def leg_hem(x):
    return LEG_HEM - .032 * LOOSE - .013 * np.clip((.19 - np.abs(x)) / .16, 0, 1)


def cut_shorts():
    f, outside, between, down, legs = shorts_shape, 24, 8, 12, 8
    # The middle seam runs from the front of the waist, under the crotch, to the back.
    a = np.linspace(-np.pi / 2, np.pi * 1.5, 721)
    middle = cast(f, np.array([0, -.04, .012]), np.stack([0 * a, -np.cos(a - np.pi), np.sin(a - np.pi)], 1))
    order = np.argsort(np.arctan2(middle[:, 2] - .012, -(middle[:, 1] + .04)))[::-1]
    middle = middle[order]
    low = middle[:, 1] <= -.128
    under = even(middle[low], between)
    under[:, 0] = 0
    turnabout = np.linspace(0, np.pi, 181)
    heights = np.r_[.110, .080, np.linspace(WAIST - .006, -.128, down - 1)]
    pelvis = []
    for y in heights:
        ring = cast(f, np.array([0, y, .012]), np.stack([np.sin(turnabout), 0 * turnabout, np.cos(turnabout)], 1))
        pelvis.append(even(ring, outside))
    pelvis = np.array(pelvis)
    pelvis[:, [0, -1], 0] = 0
    pelvis[-1, 0], pelvis[-1, -1] = under[0], under[-1]
    # Each leg: the outside carries on from the hips, the inside starts at the crotch.
    top = np.concatenate([pelvis[-1], under[::-1][1:]])
    a = np.linspace(0, 2 * np.pi, 361)
    hem = cast(f, np.array([.1147, LEG_HEM - .032 * LOOSE - .006, .012]), np.stack([-np.cos(a), 0 * a, np.sin(a)], 1))
    start = np.argmin(np.abs(np.r_[0, np.cumsum(np.linalg.norm(np.diff(hem, axis=0), axis=1))] - .125 * np.linalg.norm(np.diff(hem, axis=0), axis=1).sum()))
    hem = np.concatenate([hem[start:-1], hem[:start + 1]])
    hem = even(hem, outside + between)
    hem[:, 1] = leg_hem(hem[:, 0])
    hem = settle(f, hem)
    hem[-1] = hem[0]
    grid = np.array([top * (1 - t) + hem * t for t in np.linspace(0, 1, legs + 1)])
    halves = []
    for side in (1, -1):
        m = np.array([side, 1, 1])
        halves += [Patch(pelvis * m, SHORTS), Patch(grid[:, :outside + 1] * m, SHORTS), Patch(grid[:, outside:] * m, SHORTS)]
    g = Garment(halves)
    seam = np.flatnonzero(np.abs(g.points[:, 0]) < 1e-7)
    fixed = np.concatenate([g.near(grid[-1]), g.near(grid[-1] * [-1, 1, 1]), g.near(pelvis[:2]), g.near(pelvis[:2] * [-1, 1, 1])])

    def straight(p):
        p[seam, 0] = 0
        return p

    g.relax(f, fixed, keep=straight)
    for patch, s in zip(g.patches, g.starts):
        p = g.points[g.ids[s:s + patch.shape[0] * patch.shape[1]]]
        patch.detail[..., 0] = np.clip((p[:, 1] - leg_hem(p[:, 0])) / .05, 0, 1).reshape(patch.shape)
    # The top of the shorts is tucked under the shirt.
    tuck = ease(.045, .075, g.points[:, 1])[:, None]
    centre = np.stack([0 * tuck[:, 0], g.points[:, 1], 0 * tuck[:, 0] + .022], 1)
    g.points = centre + (g.points - centre) * (1 - .055 * tuck)
    return g.face(f)


def shorts_edges(g):
    n, folds = g.normals(g.points), []
    for k in (1, 2, 4, 5):
        patch, s = g.patches[k], g.starts[k]
        ids = g.ids[s:s + patch.shape[0] * patch.shape[1]].reshape(patch.shape)
        fold = lip(g.points[ids[-1]], g.points[ids[-2]], n[ids[-1]], .014)
        levels = [None if q is None else (q, range(0, patch.shape[1], step)) for q, step in zip([range(3), [0, 2], None, None], STEPS)]
        folds.append(Patch(fold, SHORTS, np.repeat(patch.uv[-1][None], 3, 0), levels=levels, inside=True))
    return folds


# --- socks -----------------------------------------------------------------------
SOCK_TOP, SOCK_END = -.474, -.905


# Up to the knee as most players wear them, pulled up over it, or pushed down to
# the middle of the calf: height of every ring, how far it stands off the leg,
# the rings kept at each detail level, and where the ring meets the usual sock's.
REGULAR, HIGH, LOW = range(3)
SOCK = {
    REGULAR: (SOCK_TOP, [-.482, -.4745, -.480, -.495, -.512, -.5275, -.5335, -.545, -.575, -.612, -.655, -.70, -.745, -.79, -.825, -.855, -.88, -.905],
              None, [range(18), [1, 3, 5, 6, 8, 10, 12, 14, 16, 17], [1, 5, 9, 13, 17], [1, 5, 9, 13, 17]]),
    HIGH: (-.366, [-.374, -.3665, -.372, -.388, -.405, -.420, -.436, -.452, -.470, -.490, -.515, -.545, -.575, -.612, -.655, -.70, -.745, -.79, -.825, -.855, -.88, -.905],
           [.0012, .0050, .0052, .0048] + [.0042] * 18, [range(22), [1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 21], [1, 5, 8, 11, 13, 17, 21], [1, 5, 8, 11, 17, 21]]),
    LOW: (-.655, [-.664, -.6555, -.673, -.6950, -.7010, -.7085, -.7155, -.7225, -.7295, -.7370, -.7445, -.7530, -.79, -.825, -.855, -.88, -.905],
          [.0010, .0063, .0062, .0062, .0040, .0092, .0042, .0088, .0040, .0080, .0042, .0060] + [.0042] * 5,
          [range(17), [1, 3, 5, 8, 10, 12, 14, 16], [1, 5, 10, 12, 16], [1, 5, 10, 12, 16]]),
}
JOIN = {HIGH: 11, LOW: 12}  # from this ring down, a sock lies where the usual one does in the shared picture


def cut_socks(kind=REGULAR):
    """A folded cuff under the knee, a shin pad behind the knit and loose cloth at the ankle."""
    top, heights, off, keep = SOCK[kind]
    p = body["position"][(body_part == SOCKS) | ((body_part == 0) & (body["position"][:, 1] > -.52) & (body["position"][:, 1] < top + .094))]
    p = p[(p[:, 0] > 0) & (p[:, 0] < .2)].astype(float)
    snug = np.where(p[:, 1] < -.517, -.004, 0.0)  # today's socks already stand 4 mm off the skin
    y, th = np.linspace(top, SOCK_END, 300), np.linspace(0, 2 * np.pi, 96, endpoint=False)
    even_out = 20 if kind == REGULAR else 9

    def smooth(a, sigma):
        k = np.exp(-np.arange(-3 * sigma, 3 * sigma + 1) ** 2 / (2 * sigma * sigma))
        return np.convolve(np.pad(a, 3 * sigma, "reflect", reflect_type="odd"), k / k.sum(), "valid")

    centre, radius = np.zeros((300, 2)), np.zeros((300, 96))
    rows = []
    for i, h in enumerate(y):
        w = .016 if kind == REGULAR else .007
        while (np.abs(p[:, 1] - h) < w).sum() < 16:
            w += .004
        rows.append(np.abs(p[:, 1] - h) < w)
        q = p[rows[-1]]
        centre[i] = (q[:, 0].max() + q[:, 0].min()) / 2, (q[:, 2].max() + q[:, 2].min()) / 2
    centre = np.stack([smooth(c, 20) for c in centre.T], 1)
    for i, k in enumerate(rows):
        q = p[k][:, [0, 2]] - centre[i]
        r, a = np.hypot(*q.T) + snug[k], np.arctan2(q[:, 0], q[:, 1]) % (2 * np.pi)
        o = np.argsort(a)
        radius[i] = interp(th, np.r_[a[o] - 2 * np.pi, a[o], a[o] + 2 * np.pi], np.tile(r[o], 3))
    radius = np.stack([smooth(c, even_out) for c in radius.T], 1)
    around = np.exp(-np.linspace(-2, 2, 13) ** 2 / 2)
    radius = np.stack([np.convolve(np.r_[r[-6:], r, r[:6]], around / around.sum(), "valid") for r in radius])
    ankle = 1 - .10 * ease(-.835, -.885, y)  # slim enough to disappear into the boot
    heights = np.array(heights)
    a = np.linspace(-np.pi, np.pi, 21)
    if kind == REGULAR:
        off = .0042 + .0030 * ease(-.533, -.5285, heights)
        off[0], off[1] = .0010, .0052
    grid, dark = [], []
    for h, o in zip(heights, off):
        bunch, wave = 0 * a, 0 * a
        if kind == LOW:  # pushed down, it piles up in soft rolls, less so over the pad
            pile = ease(-.692, -.701, h) * ease(-.761, -.747, h)
            wave = pile * (.0030 * np.sin(2 * a + 1.1) + .0016 * np.sin(3 * a + h * 90))
            bunch = pile * (o - .0062) * (.35 * np.sin(2 * a + h * 160) - .55 * np.exp(-(a / .65) ** 2))
        r = np.array([map_coordinates(np.c_[radius, radius[:, :1]], [[interp(-h, -y, np.arange(300))], [(t % (2 * np.pi)) / (2 * np.pi) * 96]], order=1)[0] for t in a])
        r = r * interp(-h, -y, ankle) + o + bunch + pad_bulge(a * r, h, kind)
        c = [interp(-h, -y, q) for q in centre.T]
        grid.append(np.stack([c[0] + np.sin(a) * r, h + wave, c[1] + np.cos(a) * r], 1))
        dark.append(np.full(21, .30 * np.clip((.0062 - o) / .0022, 0, 1) if kind == LOW and -.755 < h < -.69 else 0))
    grid, dark = np.array(grid), np.array(dark)
    grid[:, -1] = grid[:, 0]
    detail = np.zeros((*grid.shape[:2], 4))
    detail[..., 0], detail[..., 3] = np.clip((top - heights) / .05, 0, 1)[:, None], dark
    halves, n = [], len(heights)
    cuts = [(0, n - 1)] if kind == REGULAR else [(0, JOIN[kind]), (JOIN[kind], n - 1)]
    for side in (1, -1):
        for lo, hi in cuts:
            levels = [([r - lo for r in rows if lo <= r <= hi], range(0, 21, step)) for rows, step in zip(keep, [1, 2, 2, 2])]
            halves.append(Patch(grid[lo:hi + 1] * [side, 1, 1], SOCKS, detail=detail[lo:hi + 1], levels=levels))
    g = Garment(halves)
    leg = lambda q: np.hypot(np.abs(q[:, 0]) - .12, q[:, 2] + .02) - .001
    return g.face(leg)


def pad_bulge(arc, height, kind=REGULAR):
    """How far the shin pad pushes the sock out, by distance from the middle of the shin."""
    if kind == LOW:  # a small one
        corner = np.hypot(np.maximum(np.abs(arc) - .031 + .012, 0), max(max(height + .672, -.772 - height) + .012, 0)) - .012
        return .0050 * (1 - ease(-.0035, .0045, corner))
    half = .040 - .008 * np.clip((-.60 - height) / .2, 0, 1)
    corner = np.hypot(np.maximum(np.abs(arc) - half + .018, 0), np.maximum(np.maximum(height + .600, -.800 - height) + .018, 0)) - .018
    return .0056 * (1 - ease(-.0035, .0045, corner))


CALF_ROWS = np.array([0, .20, .46, .76, 1])


def cut_calf(side):
    """Bare skin from where the body ends, inside its socks, to just below the top of a low sock."""
    points = np.unique(np.round(body["position"], 6), axis=0, return_inverse=True)[1].ravel()

    def border(faces):
        f = faces[(body_part[faces[:, 0]] == 0)]
        e = np.sort(np.concatenate([points[f[:, [k, (k + 1) % 3]]] for k in range(3)]), 1)
        e, times = np.unique(e, axis=0, return_counts=True)
        return e[times == 1]

    first = np.zeros(points.max() + 1, int)
    first[points[::-1]] = np.arange(len(points))[::-1]
    here = lambda e: e[((body["position"][first[e], 1] < -.5) & (body["position"][first[e], 0] * side > 0)).all(1)]
    edges = here(border(body_levels[0]))
    if any(set(here(border(l)).ravel()) != set(edges.ravel()) for l in body_levels):
        raise SystemExit("The detail levels of the leg end on different points")
    # Walk round the edge, towards a growing angle.
    walk = [*edges[0]]
    while len(walk) < len(edges):
        a, b = edges[(edges == walk[-1]).any(1)]
        walk.append(((set(a) | set(b)) - {walk[-1], walk[-2]}).pop())
    angle, _ = limbs.LEG.place(body["position"][first[walk]].astype(float))
    if np.median(np.angle(np.exp(1j * np.diff(angle)))) < 0:
        walk = walk[::-1]
    # Start at the seam of the skin texture, whose points come twice.
    twins = [np.flatnonzero((points == i) & (body_part == 0)) for i in walk]
    seam = max(range(len(twins)), key=lambda k: np.ptp(body["uv"][twins[k], 0]))
    twins = twins[seam:] + twins[:seam + 1]
    around = body["uv"][[t[0] for t in twins]].copy()
    a, b = body["uv"][twins[0][0]], body["uv"][twins[0][-1]]
    if np.linalg.norm(around[1] - a) > np.linalg.norm(around[1] - b):
        a, b = b, a
    around[0], around[-1] = a, b
    ring = np.array([t[0] for t in twins])
    p = body["position"][ring].astype(float)
    angle, y0 = limbs.LEG.place(p)
    # The texture runs on down the leg as it does just above.
    leg = np.flatnonzero((body_part == 0) & (body["position"][:, 1] < -.44) & (body["position"][:, 0] * side > 0) & (np.abs(body["position"][:, 0]) < .2))
    slope = np.zeros((len(ring), 2))
    for k in range(len(ring)):
        near = leg[(np.linalg.norm(body["uv"][leg] - around[k], axis=1) < .05)]
        fit = np.linalg.lstsq(np.c_[body["position"][near, 1] - y0[k], limbs.LEG.place(body["position"][near].astype(float))[0] - angle[k], np.ones(len(near))], body["uv"][near], rcond=None)[0]
        slope[k] = np.clip(fit[0], -.6, .6)
    slope = np.stack([np.convolve(np.pad(c, 3, "edge"), np.ones(7) / 7, "valid") for c in slope.T], 1)
    # The body ends in a ragged edge; further down, the columns run straight.
    angle = np.unwrap(angle)
    steady = angle.copy()
    for _ in range(200):
        steady[1:-1] = .5 * steady[1:-1] + .25 * (steady[2:] + steady[:-2])
    ragged = angle
    grid, uv = [], []
    for t in CALF_ROWS:
        angle = ragged + (steady - ragged) * ease(0, .36, t)
        y = y0 * (1 - t) + (SOCK[LOW][0] - .034) * t
        q = limbs.LEG.points(angle, y)
        out = q - np.stack([0 * y + limbs.LEG.axis[0], y, 0 * y + limbs.LEG.axis[1]], 1)
        out /= np.linalg.norm(out, axis=1, keepdims=True)
        q = q + out * (limbs.lookup(limbs.LEG, limbs.LEG.broad, angle, y) * .85 * ease(-.545, -.600, y))[:, None]
        q = q - out * (.0045 * ease(SOCK[LOW][0] + .004, SOCK[LOW][0] - .014, y))[:, None]
        q[:, 0] *= side
        grid.append(q)
        uv.append(around + slope * (y - y0)[:, None])
    grid = np.array(grid) + (p - grid[0])[None] * (1 - ease(0, .56, CALF_ROWS))[:, None, None]
    grid[:, -1] = grid[:, 0]
    keep = [range(5), range(5), [0, 2, 3, 4], [0, 2, 4]]
    columns = grid.shape[1]
    patch = Patch(grid, 0, np.array(uv), detail=(0, 0, 0, 0), levels=[(r, range(columns)) for r in keep])
    leg_axis = lambda q: np.hypot(np.abs(q[:, 0]) - limbs.LEG.axis[0], q[:, 2] - limbs.LEG.axis[1]) - .001
    garment = Garment([patch]).face(leg_axis)
    flipped = not np.allclose(garment.patches[0].points[0, 1], p[1], atol=1e-5)
    return garment, ring[::-1] if flipped else ring


# --- boots -----------------------------------------------------------------------
# One right-hand last, by distance from the ankle to the toe: half width, instep
# height, middle and the lift of the sole. No maker's design is copied.
LAST = np.array([
    [-.0750, -.0735, -.0700, -.0630, -.0500, -.0200, .0150, .0500, .0900, .1250, .1580, .1820, .1980, .2070, .2115, .2130],
    [.0030, .0110, .0185, .0265, .0342, .0382, .0385, .0390, .0428, .0466, .0455, .0395, .0305, .0215, .0125, .0040],
    [.1160, .1220, .1280, .1330, .1370, .1370, .1310, .1165, .0935, .0765, .0640, .0560, .0498, .0440, .0385, .0330],
    [.1120, .1120, .1120, .1120, .1120, .1122, .1130, .1138, .1145, .1145, .1132, .1112, .1098, .1090, .1086, .1085],
    [.0060, .0040, .0025, .0012, 0, 0, 0, 0, 0, .0005, .0025, .0052, .0078, .0100, .0125, .0145]])
HEEL, TOE, SOLE = LAST[0, 0], LAST[0, -1], .0172
fine = np.linspace(HEEL, TOE, 1500)
half_width, instep, middle_x, spring = (lambda z, c=PchipInterpolator(LAST[0], row)(fine): interp(z, fine, c) for row in LAST[1:])
LACES, EYELETS = (.046, .1265), 6
throat = lambda z: interp(z, [.030, .050, .090, .120, .1275, .133], [.0225, .0205, .0160, .0125, .0085, 0])
ANKLE = np.array([.1130, 0, -.0035])  # the opening round the ankle is an oval


def last_shape(p):
    x, y, z = p[:, 0], p[:, 1] - GROUND, p[:, 2]
    # The heel curves in towards the collar and out again at its tab.
    z = z - interp(y, [.02, .045, .075, .095, .115, .13], [.0025, -.0005, .0030, .0052, .0010, -.004]) * np.clip((-.01 - z) / .05, 0, 1)
    w, t, low = half_width(z), instep(z), SOLE + spring(z)
    waist = low + (t - low) * interp(z, [0, .12, .21], [.26, .34, .42])
    v = np.where(y > waist, (y - waist) / np.maximum(t - waist, .004), (waist - y) / np.maximum(waist - low, .004))
    e = np.where(y > waist, interp(z, [0, .09, .16], [2.5, 1.95, 2.05]), 2.7)
    k = (np.abs((x - middle_x(z)) / w) ** e + np.abs(v) ** e) ** (1 / e)
    return np.maximum((k - 1) * np.minimum(w, (t - low) * .5), np.maximum(HEEL - z, z - TOE))


def collar_height(p):
    c = np.cos(np.arctan2(p[:, 0] - ANKLE[0], p[:, 2] + .004))
    return GROUND + np.where(c < 0, .0835 + .0265 * np.abs(c) ** 2.6, .0835 + .020 * np.abs(c) ** 1.6)


def tongue_shape(p):
    x, v = p[:, 0] - middle_x(p[:, 2]), np.stack([p[:, 1] - GROUND, p[:, 2]], 1)
    points, best = np.array([[.1370, .0355], [.0870, .0930], [.0715, .1280]]), np.full(len(p), 9.0)
    for a, b, ra, rb, wa, wb in zip(points, points[1:], [.0034, .0030], [.0030, .0022], [.0195, .0165], [.0165, .0110]):
        d = b - a
        t = np.clip((v - a) @ d / (d @ d), 0, 1)
        q = v + (.0085 * (x / .02) ** 2 * (1 - .3 * t))[:, None] * [.82, .55]
        t = np.clip((q - a) @ d / (d @ d), 0, 1)
        r = np.linalg.norm(q - a - t[:, None] * d, axis=1)
        best = np.minimum(best, np.hypot(np.maximum(np.abs(x) - (wa + (wb - wa) * t) + .004, 0), np.maximum(r - (ra + (rb - ra) * t) + .0015, 0)) - .0015)
    return best


def outline(height, side, grow=0.0, cells=20):
    """Half the boot's outline, heel to toe, at a height above the sole's lowest line."""
    z = (HEEL + TOE) / 2 - (TOE - HEEL) / 2 * np.cos(np.linspace(.12, np.pi - .10, 160)) * .985
    y = GROUND + SOLE + spring(z) + height(z)
    line = cast(last_shape, np.stack([middle_x(z), y, z], 1), np.tile([side, 0, 0.0], (160, 1)), .07, .001)
    ends = []
    for z0, way in ((-.04, -1), (.17, 1)):
        z_end = HEEL if way < 0 else TOE
        start = np.array([[middle_x(z_end), GROUND + SOLE + spring(z_end) + height(np.array([z_end]))[0], z0]])
        ends.append(cast(last_shape, start, np.array([[0, 0, way * 1.0]]), .07, .001))
    line = even(np.concatenate([ends[0], line, ends[1]]), cells)
    return line + gradient(last_shape, line) * [1, 0, 1] * grow


def opening(side, cells=20):
    """Half the edge of the upper: round the ankle, then down the lacing."""
    a = np.linspace(0, 2.25, 120)
    ankle = ANKLE + np.stack([side * .0345 * np.sin(a), 0 * a, -.0515 * np.cos(a)], 1)
    ankle[:, 1] = collar_height(ankle)
    z = np.linspace(.050, .1325, 120)
    edge = np.stack([middle_x(z) + side * throat(z), 0 * z, z], 1)
    edge[:, 1] = GROUND + instep(z) - .002
    edge = cast(last_shape, edge - [0, .03, 0], np.tile([0, 1.0, 0], (120, 1)), .08, .001)
    edge[:, 1] = np.where(z < .066, np.minimum(edge[:, 1], collar_height(edge)), edge[:, 1])
    return even(np.concatenate([ankle, edge]), cells)


def into_boot(points):
    """Draw a sock in where the boot and its tongue go over it; also says how far it is inside."""
    p = mirrored(points)
    for _ in range(12):
        above = p[:, 1] - collar_height(p)
        g = gradient(last_shape, p) * [1, 0, 1]
        g /= np.linalg.norm(g, axis=1, keepdims=True) + 1e-9
        p = p - g * np.maximum(last_shape(p) + .0042 - .03 * ease(0, .022, above), 0)[:, None] * ((p[:, 2] < .045) * ease(.022, .008, above))[:, None] * .7
    # Behind the tongue, all the way across it.
    x, y = (p[:, 0] - middle_x(p[:, 2])) / .02, p[:, 1] - GROUND
    front = interp(y, [.0715, .0870, .1370, .1550, .1770], [.1280, .0930, .0355, .0390, .0470]) - .0062 - .0060 * np.minimum(x * x, 3)
    p[:, 2] -= np.maximum(p[:, 2] - front, 0) * (y < .18)
    return p * np.stack([np.sign(points[:, 0]), 0 * p[:, 0] + 1, 0 * p[:, 0] + 1], 1), ease(.030, -.004, p[:, 1] - collar_height(p))


def both(half):
    """Join the inside and the outside of a boot at the toe."""
    return np.concatenate([half(1), half(-1)[::-1][1:]])


def on_boot(points, lift):
    """Points over the lacing, a little above the last and the tongue."""
    p = np.array(points, float)
    p[:, 1] = GROUND + instep(p[:, 2]) - .004
    p = settle(last_shape, p, n=14)
    out = gradient(last_shape, p, 8e-4)
    p = p + out * np.asarray(lift)[:, None]
    for _ in range(4):  # clear of the tongue, except where a lace dives into its eyelet
        p = p + out * (np.clip(.0016 + .35 * np.maximum(np.asarray(lift) - .0024, 0) - tongue_shape(p), 0, .004) * (np.asarray(lift) > .0008))[:, None]
    return p, out


def curve(control, per):
    """A smooth line through the control points."""
    t, k = np.arange(len(control)), np.linspace(0, len(control) - 1, (len(control) - 1) * per + 1)
    return np.stack([PchipInterpolator(t, c)(k) for c in np.asarray(control, float).T], 1)


eyelet = lambda row, side: np.array([middle_x(z := np.linspace(LACES[0] + .006, LACES[1] - .004, EYELETS)[row]) + side * (throat(z) + .0050), 0, z])


def boot_laces():
    """Flat laces: a straight bar, crosses over the tongue and a bow."""
    out = []

    def lace(points, lift, per=1, half=.0024, thick=.00095):
        path = curve(np.c_[np.asarray(points, float), lift], per)
        p, up = on_boot(path[:, :3], path[:, 3])
        along = np.gradient(p, axis=0)
        along /= np.linalg.norm(along, axis=1, keepdims=True)
        up = up - (up * along).sum(1, keepdims=True) * along
        up /= np.linalg.norm(up, axis=1, keepdims=True)
        wide = np.cross(along, up)
        ring = [(-1, -.35), (-.62, 1), (.62, 1), (1, -.35)]  # nobody sees the underside
        out.append(np.stack([p + wide * half * a + up * thick * b for a, b in ring], 1))

    t = np.array([0, .10, .25, .5, .75, .90, 1.0])[:, None]
    a, b = eyelet(EYELETS - 1, 1), eyelet(EYELETS - 1, -1)
    lace(a + (b - a) * t, [-.0012, .0016, .0020, .0018, .0020, .0016, -.0012])
    for row in range(EYELETS - 1, 0, -1):
        for side in (1, -1):
            a, b = eyelet(row, side), eyelet(row - 1, -side)
            over = (row % 2 == 0) == (side > 0)
            lace(a + (b - a) * t, [-.0012, .0016, .0021, .0035 if over else .0017, .0021, .0016, -.0012])
    knot = np.array([middle_x(.0445), 0, .0445])
    for side in (1, -1):
        e = eyelet(0, side)
        lace([e, e + (knot - e) * .12, e + (knot - e) * .5, knot + [side * .001, 0, .001]], [-.0012, .0018, .0032, .0048], 2)
        at = lambda steps: [knot + [side * dx, 0, dz] for dx, dz, _ in steps]
        loop = [(0, 0, .0050), (.018, .005, .0052), (.0385, .0225, .0028), (.0425, .0310, .0026), (.0300, .0285, .0028), (.0095, .0070, .0050), (0, .001, .0056)]
        end = [(0, 0, .0048), (.0105, .0180, .0042), (.0190, .0310, .0030), (.0400, .0470, .0022)]
        lace(at(loop), [q[2] for q in loop], 2)
        lace(at(end), [q[2] for q in end], 2)
    p, up = on_boot(knot[None], [.0036])
    x, z = np.array([1.0, 0, 0]), np.cross(up[0], [1.0, 0, 0])
    a = np.linspace(0, 2 * np.pi, 7)
    dome = [(1, -.2), (.8, .6), (0, 1)]
    out.append(np.array([p[0] + (x * .0055 * np.cos(a)[:, None] + z * .0042 * np.sin(a)[:, None]) * r + up[0] * .0030 * h for r, h in dome]))
    return out


STUDS = [(-.056, -.0165, 1), (-.056, .0165, 1), (-.022, -.0200, 1), (-.022, .0200, 1), (.066, -.0265, .9), (.066, .0255, .9), (.100, -.0310, 1),
         (.100, .0310, 1), (.136, -.0315, 1), (.136, .0300, 1), (.170, -.0215, .9), (.170, .0195, .9), (.112, 0, .8)]
TONGUE, PLATE, STUD, BAND, LACE = 13 / 255, 30 / 255, 100 / 255, 160 / 255, 200 / 255  # detail.y
LACED, LACELESS, COLLARED = range(3)


def cut_boots():
    """Garments for the right foot (x > 0): what is sewn, and the parts laid on top."""
    wave = lambda z: .0070 + .0050 * np.exp(-((z - .045) / .030) ** 2) + .0050 * np.exp(-((z + .066) / .016) ** 2) + .0045 * np.clip((z - .185) / .028, 0, 1)
    base, edge = both(lambda s: outline(wave, s)), both(opening)
    steps = np.array([0, .10, .22, .36, .50, .64, .77, .89, 1])
    grid = np.array([base, *[settle(last_shape, base + (edge - base) * t, n=12) for t in steps[1:-1]], edge])
    grid[:, -1] = grid[:, 0]
    upper = Garment([Patch(grid, BOOTS)])
    below = lambda p: np.where((p[:, 2] < .066) & (p[:, 1] > collar_height(p)), collar_height(p), p[:, 1])
    upper.relax(last_shape, np.concatenate([upper.near(base), upper.near(edge)]), 40, lambda p: np.stack([p[:, 0], below(p), p[:, 2]], 1))
    upper = upper.face(last_shape)
    # Distance from the edge, for the knitted collar.
    q = upper.patches[0]
    q.detail[..., 0] = 0
    q.detail[..., 2] = np.clip(cKDTree(np.repeat(edge, 2, 0)[1:] * .5 + np.repeat(edge, 2, 0)[:-1] * .5).query(q.points.reshape(-1, 3))[0].reshape(q.shape) / .04, 0, 1)
    parts = [upper]
    # The padded edge turns in and down.
    ring = q.points[-1]
    inwards = np.stack([np.where(ring[:, 2] < .045, ANKLE[0], middle_x(ring[:, 2])) - ring[:, 0], 0 * ring[:, 0], np.where(ring[:, 2] < .045, ANKLE[2] - ring[:, 2], 0)], 1)
    inwards /= np.linalg.norm(inwards, axis=1, keepdims=True) + 1e-6
    fold = np.array([ring, ring + inwards * .0030 + [0, .0004, 0], ring + inwards * .0045 - [0, .013, 0]])
    keep = lambda rows, columns: [None if r is None else (r, range(0, columns, s)) for r, s in zip(rows, STEPS)]
    parts.append(Garment([Patch(fold, BOOTS, detail=(1, 0, 0, 0), levels=keep([range(3), [0, 2], None, None], 41), inside=True)]))
    # Sole plate: a rim that stands a little proud, and a flat underside.
    low = both(lambda s: outline(lambda z: 0 * z + .0010, s, .0012))
    plate = np.array([base, both(lambda s: outline(wave, s, .0018)), both(lambda s: outline(lambda z: wave(z) * .45, s, .0018)), low])
    middle = (low[:21] + low[40:19:-1]) / 2
    under = np.stack([low[:21], middle, low[40:19:-1]], 1)
    parts.append(Garment([Patch(plate, BOOTS, detail=(0, PLATE, 0, 0), levels=keep([range(4), [0, 1, 3], [0, 3], [0, 3]], 41)),
                          Patch(under, BOOTS, detail=(0, PLATE, 0, 0), levels=[(range(0, 21, s), [0, 2] if s > 1 else range(3)) for s in STEPS])]).face(last_shape))
    # Tongue: from the lacing up to a tip above the knot.
    t = np.linspace(0, 1, 9)
    c = np.array([.0715, .1280]), np.array([.0870, .0930]), np.array([.1370, .0355])
    spine = curve(np.stack(c), 4)
    wide = interp(t, [0, .35, .8, 1], [.0110, .0165, .0170, .0110])
    rows = []
    for (y, z), w in zip(spine, wide):
        x = np.linspace(-1, 1, 5) * w
        rows.append(np.stack([middle_x(z) + x, GROUND + y + .0018 - .0085 * (x / .02) ** 2 * .82, z - .0085 * (x / .02) ** 2 * .55], 1))
    rows = np.array(rows)
    rows = np.concatenate([rows, rows[-1:] - [0, .004, .0045]])
    parts.append(Garment([Patch(rows, BOOTS, detail=(0, TONGUE, 0, 0), levels=[(r, range(0, 5, s)) for r, s in zip([range(10), [0, 2, 4, 6, 8], [0, 4, 8], [0, 8]], [1, 2, 4, 4])])]).face(last_shape))
    only_near = lambda q: [(range(q.shape[0]), range(q.shape[1])), None, None, None]
    parts += [Garment([Patch(q, BOOTS, detail=(0, LACE, 0, 0), levels=only_near(q))]) for q in boot_laces()]
    a = np.linspace(0, 2 * np.pi, 7)
    for z, dx, k in STUDS:
        top, tip = np.array([middle_x(z) + dx, GROUND + .0245 + spring(z), z]), np.array([middle_x(z) + dx * .94, GROUND + spring(z) * .4, z - .0015])
        ring = np.stack([np.cos(a), 0 * a, 1.45 * np.sin(a)], 1)
        q = np.array([top + ring * .0080 * k, tip + ring * .0046 * k, tip + ring * 0])
        parts.append(Garment([Patch(q, BOOTS, detail=(0, STUD, 0, 0), levels=only_near(q))]))
    return parts


def cut_band():
    """For boots without laces: a stretchy knitted band closes the throat over the tongue."""
    z, across = np.linspace(.0615, .1360, 10), np.linspace(-1, 1, 9)
    rows = [np.stack([middle_x(q) + across * (max(throat(q), .004) + .0118), 0 * across, 0 * across + q], 1) for q in z]
    lift = [.0026 * (1 - abs(x) ** 6) * (1 - ((k - 4.5) / 4.5) ** 8 * .8) + .0002 for k in range(10) for x in across]
    p, _ = on_boot(np.concatenate(rows), lift)
    p = p.reshape(10, 9, 3)
    levels = [(range(10), range(9)), ([0, 3, 6, 9], range(0, 9, 2)), None, None]
    patch = Patch(p, BOOTS, detail=(0, BAND, 0, 0), levels=levels)
    patch.detail[..., 0] = 1 - np.maximum(np.abs(across)[None], np.abs(np.linspace(-1, 1, 10))[:, None])
    return Garment([patch]).face(last_shape)


def cut_collar(socks, bind, weights, morphs):
    """A knitted collar for the high boots, drawn over the sock from inside the boot to above the ankle."""
    normal, made = socks.normals(bind), []
    heights = np.array([-.8245, -.8215, -.8255, -.838, -.850, -.862, -.874, -.892])
    off = np.array([.0004, .0030, .0036, .0034, .0033, .0032, .0030, .0014])
    patches, columns = [], socks.patches[0].shape[1]
    values = [bind + 0, normal, weights] + [morphs[k] for k in morphs]
    for k in (0, 1):
        ids = socks.ids[socks.starts[k]:socks.starts[k] + socks.patches[k].shape[0] * columns].reshape(-1, columns)
        y = bind[ids][:, :, 1].mean(1)
        order = np.argsort(y)
        rows = [np.stack([[interp(h, y[order], v[ids[order, c], d]) for d in range(v.shape[1])] for h in heights for c in range(columns)]).reshape(len(heights), columns, -1) for v in values]
        p = rows[0] + rows[1] / np.linalg.norm(rows[1], axis=2, keepdims=True) * off[:, None, None]
        p[:, :, 1] = heights[:, None]
        detail = np.zeros((len(heights), columns, 4))
        detail[..., 0], detail[..., 1] = np.clip((heights[1] - heights) / .05, 0, 1)[:, None], 1
        patches.append(Patch(p, SOCKS, detail=detail, levels=[(r, range(0, columns, s)) for r, s in zip([[0, 1, 4, 7], [1, 3, 5, 7], [1, 4, 7], [1, 7]], [1, 2, 2, 2])]))
        made.append(rows[2:])
    g = Garment(patches)
    leg = lambda q: np.hypot(np.abs(q[:, 0]) - .12, q[:, 2] + .02) - .001
    first = g.face(leg)
    # What it is sewn to says how it moves.
    near = cKDTree(np.concatenate([q.points.reshape(-1, 3) for q in patches])).query(first.points)[1]
    flat = [np.concatenate([m[k].reshape(-1, m[k].shape[2]) for m in made])[near] for k in range(len(made[0]))]
    return first, flat[0], dict(zip(morphs, flat[1:]))


# --- the shared picture: creases, seams and padding ----------------------------------
# Red and green hold the slope of the cloth along the picture's axes, blue how
# deep a spot lies. Heights are worked out in 3D, so a crease runs on across a seam.
CREASE_DEPTH = 0.0016  # metres of depth that turn blue to black


class Texels:
    """Every pixel a patch covers: its place on the garment and the picture's two directions there."""

    def __init__(self, garment, patches):
        n, blank = garment.normals(garment.points), np.zeros((0, 3))
        got = {k: [] for k in ("pixel", "p", "n", "u", "v")}
        for k, (patch, s) in enumerate(zip(garment.patches, garment.starts)):
            if k not in patches:
                continue
            size = patch.shape[0] * patch.shape[1]
            p, m = garment.points[garment.ids[s:s + size]], n[garment.ids[s:s + size]]
            at = patch.uv.reshape(-1, 2) * PIXELS
            du, dv = np.gradient(patch.uv[..., 0]), np.gradient(patch.uv[..., 1])
            dp = np.gradient(p.reshape(*patch.shape, 3), axis=(0, 1))
            det = (du[1] * dv[0] - du[0] * dv[1])[..., None]
            u = ((dp[1] * dv[0][..., None] - dp[0] * dv[1][..., None]) / det).reshape(-1, 3)
            v = ((dp[0] * du[1][..., None] - dp[1] * du[0][..., None]) / det).reshape(-1, 3)
            for a, b, c in triangles(patch.quads()):
                box = at[[a, b, c]]
                lo, hi = np.floor(box.min(0)).astype(int), np.ceil(box.max(0)).astype(int) + 1
                x, y = np.meshgrid(np.arange(lo[0], hi[0]), np.arange(lo[1], hi[1]))
                q = np.stack([x.ravel() + .5, y.ravel() + .5], 1)
                e = np.stack([box[1] - box[0], box[2] - box[0]], 1)
                w = np.linalg.solve(e, (q - box[0]).T).T
                w = np.c_[1 - w.sum(1), w]
                k_in = (w > -.02).all(1)
                w, q = w[k_in], q[k_in].astype(int)
                got["pixel"].append(q)
                for name, values in (("p", p), ("n", m), ("u", u), ("v", v)):
                    got[name].append(w @ values[[a, b, c]])
        for name, chunks in got.items():
            setattr(self, name, np.concatenate(chunks) if chunks else blank)
        for name in ("n", "u", "v"):
            a = getattr(self, name)
            setattr(self, name, a / (np.linalg.norm(a, axis=1, keepdims=True) + 1e-12))


lattice = np.random.default_rng(5).random((40, 40, 40))


def noise(p, size, seed=0):
    return map_coordinates(lattice, (p / size + 17.3 * seed + 7).T, order=3, mode="grid-wrap") - .5


class Folds:
    """Soft folds: each is a ridge with a valley beside it, from a to b."""

    def __init__(self, texels, seed):
        self.t, self.random, self.folds = texels, np.random.default_rng(seed), []
        self.tree = cKDTree(texels.p)

    def jitter(self, amount):
        return self.random.normal(0, amount)

    def add(self, a, b, depth, width, bow=0.0):
        a, b = np.array(a, float), np.array(b, float)
        length = np.linalg.norm(b - a)
        way, middle = (b - a) / length, (a + b) / 2
        out = self.t.n[self.tree.query(middle)[1]]
        side = np.cross(way, out)
        side /= np.linalg.norm(side)
        near = np.array(self.tree.query_ball_point(middle, length / 2 + .06), int)
        near = near[self.t.n[near] @ out > .1]
        self.folds.append((near, a, way, side, out, length, depth, width, bow))

    def __call__(self, p):
        h = np.zeros(len(p))
        for near, a, way, side, out, length, depth, width, bow in self.folds:
            v = p[near] - a
            t = v @ way / length
            s = (v @ side + bow * 4 * t * (1 - t)) / width
            off = (v - (v @ way)[:, None] * way - (v @ side)[:, None] * side) @ out
            ends = ease(0, .28, np.minimum(t, 1 - t))
            h[near] += depth * ends * (np.exp(-s * s) - .75 * np.exp(-(s - 1.7) ** 2)) * np.exp(-(off / .045) ** 2)
        return h


def stitches(lines, depth=.0007, width=.0013):
    """A seam pressed into the cloth, with a slight pucker on both sides."""
    tree = cKDTree(np.concatenate([np.concatenate([a + (b - a) * t for t in np.linspace(0, 1, 12)[:, None, None]]) for a, b in [(l[:-1], l[1:]) for l in lines]]))

    def height(p):
        d = tree.query(p, distance_upper_bound=.02)[0]
        d = np.where(np.isfinite(d), d, 1.0)
        return -depth * np.exp(-(d / width) ** 2) + depth * .5 * np.exp(-((d - .0032) / .0022) ** 2)

    return height, tree


def shirt_relief(g, t):
    f = Folds(t, 11)
    j = f.jitter
    for m in (1, -1):
        for z, front in ((.10, 1), (-.07, 0)):  # pulled from the armpit across the chest and the back
            a = (m * (.160 + j(.003)), .338, .055 if front else -.030)
            for x, y, depth, width in ((.075, .385, .0042, .0050), (.085, .328, .0034, .0052), (.100, .275, .0038, .0056), (.118, .222, .0032, .0062), (.118, .430, .0036, .0050)):
                f.add(a, (m * x + j(.008), y + j(.008), z), depth * (1 + j(.2)), width, j(.008))
        s, way, out = SHOULDER * [m, 1, 1], ALONG * [m, 1, 1], OUT * [m, 1, 1]
        for u0, u1, o0, o1, z, depth in ((.055, .115, -.050, .030, .055, .0036), (.075, .150, -.052, .012, .058, .0032), (.050, .125, -.050, .022, -.040, .0034),
                                         (.090, .155, -.048, -.004, -.044, .0026), (.020, .075, -.040, .040, .052, .0026), (.110, .160, -.050, .030, .052, .0022)):
            f.add(s + way * u0 + out * o0 + [0, 0, z * .55], s + way * u1 + out * o1 + [0, 0, z], depth, .0048, j(.006))
        for y0, y1, x0, x1, z, depth in ((.115, .082, .150, .070, .140, .0034), (.150, .098, .150, .085, .130, .0026), (.118, .080, .150, .075, -.085, .0036),
                                         (.165, .105, .148, .080, -.075, .0030), (.205, .150, .146, .095, -.070, .0024), (.190, .130, .150, .092, .125, .0020)):
            f.add((m * x0, y0, z * .35), (m * x1, y1, z), depth, .0066, j(.01))
    front, back, up_front, up_back, left, right = (g.points[g.ids[s:s + p.shape[0] * p.shape[1]]].reshape(*p.shape, 3) for p, s in zip(g.patches, g.starts))
    seams, _ = stitches([front[:, 0], front[:, -1], up_front[-1, :9], up_front[-1, -9:], left[0], right[0]])
    hems, _ = stitches([left[-1] * .93 + left[-2] * .07 for left in (left, right)], .0005)
    edges = cKDTree(np.concatenate([front[0], back[0], left[-1], right[-1]]))

    def height(p):
        calm = ease(.002, .018, edges.query(p)[0])
        roll = .0005 * np.sin(p[:, 0] * 260 + 5 * noise(p, .05, 2)) * ease(.085, .055, p[:, 1])  # gathered where the hem rolls in
        return calm * (f(p) + .0026 * noise(p * [1, .55, 1], .050) + .0016 * noise(p, .022, 3)) + roll * calm + seams(p) + hems(p)

    return height


def shorts_relief(g, t):
    f = Folds(t, 4)
    j = f.jitter
    for m in (1, -1):
        for z, k in ((.12, 1.0), (-.105, .85)):  # fanning out from the crotch, and across the hem
            for a, b, depth, width in (((.010, -.150), (.040, -.060), .0044, .0046), ((.014, -.158), (.070, -.085), .0040, .0050), ((.018, -.165), (.095, -.125), .0038, .0046),
                                       ((.022, -.180), (.105, -.170), .0028, .0046), ((.006, -.135), (.016, -.040), .0034, .0044)):
                f.add((m * a[0] + j(.002), a[1] + j(.003), z), (m * b[0] + j(.006), b[1] + j(.006), z), depth * k, width, j(.010))
            for a, b, depth, width in (((.030, -.283), (.112, -.258), .0034, .0042), ((.036, -.262), (.090, -.236), .0024, .0042), ((.186, -.270), (.120, -.243), .0026, .0046),
                                       ((.150, -.075), (.120, -.150), .0024, .0066), ((.165, -.170), (.140, -.235), .0024, .0066)):
                f.add((m * a[0], a[1] + j(.004), z * (.75 if a[0] > .14 else 1)), (m * b[0], b[1] + j(.004), z), depth, width, j(.008))
    gathers = [(a + j(.035), .012 + .014 * f.random.random(), .5 + .7 * f.random.random()) for a in np.arange(-np.pi, np.pi, .17)]
    grids = [g.points[g.ids[s:s + p.shape[0] * p.shape[1]]].reshape(*p.shape, 3) for p, s in zip(g.patches, g.starts)]
    lines = []
    for hips, outer, inner in (grids[:3], grids[3:]):
        lines += [hips[2:, 0], hips[2:, -1], hips[2:, 12], outer[:, 12], inner[:, 4]]
    seams, _ = stitches(lines, .0006)
    hems, _ = stitches([outer[-1] + [0, .013, 0] for q in (grids[:3], grids[3:]) for outer in q[1:]], .0006)
    edge = cKDTree(np.concatenate([q[-1] for q in (grids[1], grids[2], grids[4], grids[5])]))
    ridge = lambda p, size, seed: .25 - np.abs(noise(p, size, seed)) * 2

    def height(p):
        around = np.arctan2(p[:, 0], p[:, 2] - .018)
        h = np.zeros(len(p))
        for a, length, depth in gathers:
            q = np.angle(np.exp(1j * (around - a))) * .140
            h += .0030 * depth * np.exp(-(q / .0044) ** 2) * np.exp(-np.clip(WAIST - .022 - p[:, 1], 0, 1) / length)
        crumple = .0008 * ridge(p, .034, 1) + .0004 * ridge(p, .015, 2) + .0020 * noise(p * [1, .5, 1], .055, 4)
        return (h + f(p) + crumple) * ease(0, .014, edge.query(p)[0]) + seams(p) + hems(p)

    return height


def socks_relief(g, t):
    q = g.points[g.ids[:g.starts[1]]].reshape(*g.patches[0].shape, 3)
    middle, y = q[:, :-1].mean(1), q[:, 0, 1]

    def height(p):
        order = np.argsort(y)
        c = np.stack([interp(p[:, 1], y[order], middle[order, k]) for k in (0, 2)], 1)
        d = p[:, [0, 2]] - c
        r, a = np.hypot(*d.T), np.arctan2(d[:, 0], d[:, 1])
        half = .040 - .008 * np.clip((-.60 - p[:, 1]) / .2, 0, 1)
        corner = np.hypot(np.maximum(np.abs(a * r) - half + .018, 0), np.maximum(np.maximum(p[:, 1] + .600, -.800 - p[:, 1]) + .018, 0)) - .018
        h = .0022 * (1 - ease(-.0030, .0035, corner)) + .0008 * np.exp(-(corner / .004) ** 2)
        for y0, depth, width in ((-.822, .0020, .007), (-.838, .0026, .006), (-.853, .0030, .006), (-.868, .0024, .006)):
            h += depth * np.exp(-((p[:, 1] - y0 - .006 * np.sin(2 * a + y0 * 90)) / width) ** 2) * (.6 + .4 * np.sin(a + y0 * 300))
        return h + .0008 * noise(p * [1, .5, 1], .035, 6) - .0014 * np.exp(-((p[:, 1] + .5325) / .0022) ** 2)

    return height


def boots_relief(g, t):
    holes = cKDTree(on_boot([eyelet(r, s) for r in range(EYELETS) for s in (1, -1)], np.full(2 * EYELETS, .001))[0])
    edge = np.concatenate([opening(1, 200), opening(-1, 200)])
    collar, lacing = cKDTree(edge[edge[:, 2] < .050]), cKDTree(edge[edge[:, 2] > .046])

    def height(p):
        d = holes.query(p)[0]
        rim, side = collar.query(p)[0], lacing.query(p)[0]
        h = .0007 * np.exp(-((d - .0030) / .0009) ** 2) - .0024 * ease(.0024, .0014, d)
        h += .0010 * (1 - ease(.0085, .0105, side)) - .0004 * np.exp(-((side - .0125) / .0007) ** 2)
        h += .0022 * np.exp(-((rim - .0060) / .0045) ** 2) - .0008 * np.exp(-((rim - .0125) / .0010) ** 2)
        x, z, up = p[:, 0] - middle_x(p[:, 2]), p[:, 2], p[:, 1] - GROUND
        seam = z + .012 - .62 * (up - .02) - 4.5 * (up - .05) ** 2  # the heel panel
        h -= .0006 * np.exp(-((seam - .0016) / .0007) ** 2) + .0006 * np.exp(-((seam + .0016) / .0007) ** 2)
        ribs = .5 + .5 * np.sin(1250 * (z + 7.6 * x * x))
        return h + .00045 * ribs * ease(.112, .126, z) * ease(.026, .038, up) * ease(.206, .196, z) * ease(.012, .018, side)

    return height


def paint(garment, relief, patches, scale=1.0):
    """Slopes and depth of a garment's relief, for every pixel its patches cover."""
    t = Texels(garment, patches)
    height = relief(garment, t)
    step = .7e-3 / scale
    around = lambda e: [height(t.p + w * e * k) for w in (t.u, t.v) for k in (1, -1)]
    a, b, c, d = around(step)
    centre, wide = height(t.p), np.mean(around(3.5e-3 / scale), 0)
    slope = np.stack([a - b, c - d], 1) / (2 * step)
    n = np.c_[-slope, np.ones(len(slope))]
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    depth = .75 + (centre - wide) / CREASE_DEPTH * .25 * scale
    x, y = np.clip(t.pixel.T, 0, PIXELS - 1)
    return PIXELS - 1 - y, x, np.c_[n[:, 0] * .5 + .5, n[:, 1] * .5 + .5, np.clip(depth, 0, 1)]


# --- run: make everything, then swap it for the fitted kit ------------------------------
GAP = .010


def lay(y, patches, x=GAP, scale=1.0):
    """Lay patterns side by side in the shared picture."""
    for patch in patches:
        x += place(patch, x, y, scale)[0] + GAP


SPARE = np.array([.004, .004]) / ATLAS  # a flat, empty corner



def tuck(garment, bind, morphs, patches, bones, clear, margin, far, edges, hidden=None, draw_in=True):
    """Skin under a garment: drawn in a little near the edges, and left out further in."""
    hidden = under_kit if hidden is None else hidden
    normal = garment.normals(bind)
    t = np.array([(a, b) for a in (0, .25, .5, .75, 1) for b in (0, .25, .5, .75, 1)])
    mix = np.stack([(1 - t[:, 0]) * (1 - t[:, 1]), (1 - t[:, 0]) * t[:, 1], t[:, 0] * t[:, 1], t[:, 0] * (1 - t[:, 1])], 1)
    cells = [(p.shape[0] - 1) * (p.shape[1] - 1) for p in garment.patches]
    quads = garment.quads[np.isin(np.repeat(np.arange(len(cells)), cells), patches)]
    cloth, out = (np.einsum("kc,qcd->qkd", mix, a[quads]).reshape(-1, 3) for a in (bind, normal))
    skin = np.flatnonzero((body_part == 0) & (body_weights[:, bones].sum(1) > .6))
    p = body["position"][skin].astype(float)
    d, i = cKDTree(cloth).query(p, k=60)
    v, n = p[:, None] - cloth[i], out[i]
    depth = (v * n).sum(2)
    aside = np.linalg.norm(v - depth[..., None] * n, axis=2) + 9 * ((body["normal"][skin][:, None] / 127.0 * n).sum(2) < 0)
    best = aside.argmin(1)
    at = np.arange(len(p)), best
    depth, aside, n = depth[at], aside[at], n[at]
    inside = cKDTree(np.concatenate(edges)).query(p)[0]
    under = (aside < .007) & (depth > -.07) & (depth < .016)
    push = np.where(under, np.maximum(depth + clear * ease(0, .02, inside), 0), 0) * draw_in
    if draw_in:
        body["position"][skin] = (p - n * push[:, None]).astype("<f4")
        # It grows with the cloth on a heavier body, or it would come through there.
        share = np.where(under, 1, ease(.030, 0, inside) * (aside < 9))[:, None]
        nearest = cKDTree(bind).query(p)[1]
        for name, change in body_morphs.items():
            if name not in ("shirt", "shorts"):  # skin doesn't care how loose the kit is
                change[skin] = np.round(change[skin] * (1 - share) + morphs[name][nearest] * share).astype("<i2")
    hidden[0, skin[under & (inside > margin)]] = True
    hidden[1, skin[under & (inside > far)]] = True  # coarse cloth, far away, can't hide much
    print("tucked", len(skin), "skin points,", int(under.sum()), "covered,", int((push > 0).sum()), "drawn in by up to", round(float(push.max()), 4), "hidden", int(hidden[0].sum()))


def rim(garment, bind, k, row):
    """A patch's edge in the bind pose."""
    patch, s = garment.patches[k], garment.starts[k]
    return bind[garment.ids[s:s + patch.shape[0] * patch.shape[1]].reshape(patch.shape)[row]]


def follow(points, garment, weights, morphs):
    """Weights and morphs for a trim, from the cloth it is sewn to."""
    d, i = cKDTree(garment.points).query(points, k=3)
    w = 1 / (d + 1e-5)
    w /= w.sum(1, keepdims=True)
    mix = lambda a: (a[i] * w[..., None]).sum(1)
    return mix(weights), {k: mix(v) for k, v in morphs.items()}


def shade(garment, places, reach):
    """Soft shadow in the tight corners, kept in detail.w."""
    for patch in garment.patches:
        d = cKDTree(np.array(places)).query(patch.points.reshape(-1, 3))[0].reshape(patch.shape)
        patch.detail[..., 3] = np.maximum(patch.detail[..., 3], .38 * np.exp(-(d / reach) ** 2))


with ProcessPoolExecutor(mp_context=get_context("fork")) as pool:
    jobs = [pool.submit(cut) for cut in (cut_shirt, cut_shorts, cut_socks, cut_boots, cut_band)]
    jobs += [pool.submit(loosely, cut) for cut in (cut_shirt, cut_shorts)] + [pool.submit(cut_socks, kind) for kind in (HIGH, LOW)]
    shirt, shorts, socks, right, band, loose_shirt, loose_shorts, high_socks, low_socks = [job.result() for job in jobs]
for name in ("shirt", "shorts"):
    body_morphs[name] = np.zeros((len(body_part), 3), "<i2")
    meta["morphs"].append({"name": name})
lay(.010, shirt.patches[:3])
lay(.303, [shirt.patches[3], shorts.patches[0], shirt.patches[4]])
lay(.591, [shorts.patches[3], shirt.patches[5], shorts.patches[2], shorts.patches[5]])
lay(.872, [socks.patches[0], shorts.patches[1], shorts.patches[4]])
drawings = [(shirt, shirt_relief, range(6))]
made = []  # (garment, bind-pose points, weights, morphs, who wears it) per part
under_kit = np.zeros((2, len(body_part)), bool)  # close up, and far away
under_socks = {kind: np.zeros((2, len(body_part)), bool) for kind in (REGULAR, HIGH)}
shade(shirt, [(s * .166, .345, z) for s in (1, -1) for z in (-.02, .01, .04)], .035)
folds, collar = shirt_edges(shirt)
collar.uv[:] = SPARE
turns = {12: ARM, 6: -ARM}
bind, weights, morphs = wear(shirt, [SHIRT, 0], [0, 1, 2, 3, 6, 9, 12, 16, 17, 18, 19], turns, shirt_pose, steady=printed)
morphs["shirt"] = looser(shirt, loose_shirt, bind, weights, {12: LOOSE_ARM, 6: -LOOSE_ARM})
made.append((shirt, bind, weights, morphs))
for trim in (Garment(folds), Garment([collar])):
    w, m = follow(trim.points, shirt, weights, morphs)
    made.append((trim, unpose(trim.points, w, turns), w, m))
neck = made[-1][1]
tuck(shirt, bind, morphs, [0, 1, 2, 3], [0, 1, 2, 16, 17, 18, 19], .006, .022, .005, [neck])
tuck(shirt, bind, morphs, [4, 5], [6, 12], .006, .030, .014, [rim(shirt, bind, 4, -1), rim(shirt, bind, 5, -1)])

drawings.append((shorts, shorts_relief, range(6)))
shade(shorts, [(0, -.165, z) for z in np.linspace(-.08, .10, 7)], .032)
turns = {9: STANCE, 3: -STANCE}
bind, weights, morphs = wear(shorts, [SHORTS, 0], [0, 1, 2, 3, 4, 9, 10], turns, lambda p: p)
morphs["shorts"] = looser(shorts, loose_shorts, bind, weights, turns)
made.append((shorts, bind, weights, morphs))
# Short shorts end higher up, so the thigh goes on further inside.
tuck(shorts, bind, morphs, range(6), [0, 3, 9], .009, .060, .048, [rim(shorts, bind, k, -1) for k in (1, 2, 4, 5)])
trim = Garment(shorts_edges(shorts))
w, m = follow(trim.points, shorts, weights, morphs)
made.append((trim, unpose(trim.points, w, turns), w, m))

socks.patches[1].uv = socks.patches[0].uv[:, ::-1]
drawings.append((socks, socks_relief, [0]))
BLANK = 1.350  # an empty strip of the picture, for knitting with no creases of its own
for kind, garment in ((HIGH, high_socks), (LOW, low_socks)):
    for side in (0, 2):
        for k, patch in enumerate(garment.patches[side:side + 2]):
            rows, usual = patch.shape[0], socks.patches[side // 2].uv
            patch.uv = np.repeat(usual[[-5]], rows, 0) if k == 0 else usual[-rows:].copy()
            if k == 0:
                patch.uv[..., 1] = BLANK / ATLAS
for kind, garment in ((REGULAR, socks), (HIGH, high_socks), (LOW, low_socks)):
    thighs = [3, 9] if kind == HIGH else []
    bind, weights, morphs = wear(garment, [SOCKS, 0], [*thighs, 4, 5, 10, 11, 20, 21], {}, lambda p: p, 2, 3)
    bind, foot = into_boot(bind)
    for bone, x in ((11, 1), (5, -1)):  # what the boot covers moves with it
        share = (foot * (bind[:, 0] * x > 0))[:, None]
        weights = weights * (1 - share) + share * (np.arange(23) == bone)
    made.append((garment, bind, weights, morphs, {"socks": [kind]}))
    if kind != LOW:
        tuck(garment, bind, morphs, range(len(garment.patches)), [*thighs, 4, 10], .004, .022, .016, [bind[bind[:, 1] > bind[:, 1].max() - .006]], under_socks[kind], kind == REGULAR)
    if kind == REGULAR:
        collared = cut_collar(garment, bind, weights, morphs)
        for patch in collared[0].patches:
            patch.uv[:] = np.repeat(socks.patches[0].uv[[-5]], patch.shape[0], 0)
            patch.uv[..., 1] = BLANK / ATLAS
        made.append((collared[0], collared[0].points, collared[1], collared[2], {"boots": [COLLARED]}))
for side in (1, -1):
    calf, ring = cut_calf(side)
    bind, weights, morphs = wear(calf, [SOCKS, 0], [4, 5, 10, 11], {}, lambda p: p, 2, 3)
    # Its first ring is the last one of the body.
    top = calf.ids[:len(ring)]
    weights[top] = body_weights[ring]
    for name in morphs:
        morphs[name][top] = body_morphs[name][ring]
    calf.top = top, body["normal"][ring] / 127.0
    made.append((calf, bind, weights, morphs, {"socks": [LOW]}))

FINE = 2.2  # boots get more pixels
upper = right[0].patches[0]
half = Patch(upper.points[:, :21], BOOTS)
lay(1.062, [half], .430, FINE)
upper.uv = np.concatenate([half.uv, half.uv[:, -2::-1]], 1)
one_side = Garment([half])
drawings.append((one_side, boots_relief, [0], FINE))
right[1].patches[0].uv = np.repeat(upper.uv[-1][None], 3, 0)
shade(right[0], [ANKLE + [0, GROUND + .075, 0]], .02)
right.append(band)
for garment in right:
    for patch in garment.patches:
        if patch is not upper and not patch.inside:
            patch.uv[:] = SPARE
for side in (1, -1):
    for garment in right:
        patches = [Patch(p.points[:, ::side] * [side, 1, 1], BOOTS, p.uv[:, ::side], levels=[None if l is None else (l[0], [p.shape[1] - 1 - c for c in l[1]][::-1] if side < 0 else l[1]) for l in p.levels], inside=p.inside) for p in garment.patches]
        for new, old in zip(patches, garment.patches):
            new.detail = old.detail[:, ::side]
        g = Garment(patches)
        toe = np.clip((g.points[:, 2] - joints[20][2]) / .03 + .5, 0, 1)
        w = np.zeros((len(g.points), 23))
        w[:, 11 if side > 0 else 5], w[:, 21 if side > 0 else 20] = 1 - toe, toe
        worn_by = {"boots": [LACED, COLLARED]} if any(p.detail[0, 0, 1] == LACE for p in patches) else {"boots": [LACELESS]} if garment is band else {}
        made.append((g, g.points, w, {k: np.zeros((len(g.points), 3)) for k in body_morphs}, worn_by))

picture, covered = np.full((PIXELS, PIXELS, 3), [.5, .5, .75]), np.zeros((PIXELS, PIXELS), bool)
with ProcessPoolExecutor(mp_context=get_context("fork")) as pool:
    for y, x, colours in pool.map(paint, *zip(*[(*d, 1.0)[:4] for d in drawings])):
        picture[y, x], covered[y, x] = colours, True
for y, x, colours in limbs.draw(ATLAS, PIXELS):
    assert not covered[y, x].any(), "a limb's chart overlaps a garment"
    picture[y, x], covered[y, x] = colours, True
strip = np.s_[round(PIXELS * (1 - BLANK / ATLAS)) - 4:round(PIXELS * (1 - BLANK / ATLAS)) + 5, :round(.45 * PIXELS / ATLAS)]
assert not covered[strip].any(), "the empty strip is taken"
# Bleed the edges outwards, so the small mip levels stay clean.
far, (iy, ix) = distance_transform_edt(~covered, return_indices=True)
spill = (far > 0) & (far < 14)
picture[spill] = picture[iy[spill], ix[spill]]
picture[-14:, :14] = picture[strip] = [.5, .5, .75]
Image.fromarray(np.round(picture * 255).astype(np.uint8)).save(HOME / "kit.webp", lossless=True, quality=100, method=6)

# --- one vertex buffer, as finish.py wrote it --------------------------------------------
body_levels = [l[~under_kit[int(k > 1)][l].all(1)] for k, l in enumerate(body_levels)]
keep = ~np.isin(body_part, [SHIRT, SHORTS, SOCKS, BOOTS])
seen = np.zeros(len(keep), bool)
for l in body_levels:
    seen[l.ravel()] = True
keep &= seen
renumber = np.cumsum(keep) - 1
columns = {k: [a[keep]] for k, a in body.items()}
columns.update({k: [a[keep]] for k, a in body_morphs.items()})
# Everybody's triangles, and those that go with each kind of socks and boots.
levels, worn = [], []
for k, l in enumerate(body_levels):
    l = l[keep[l[:, 0]]]
    usual, high = (under_socks[kind][int(k > 1)][l].all(1) for kind in (REGULAR, HIGH))
    knee, calf = renumber[l[high & ~usual]], renumber[l[usual]]
    levels.append([renumber[l[~high & ~usual]]])
    worn.append({"socks": [[knee], [], [knee, calf]], "boots": [[], [], []]})
start = int(keep.sum())
for garment, points, weights, morphs, *worn_by in made:
    normal = garment.normals(points)
    if hasattr(garment, "top"):
        normal[garment.top[0]] = garment.top[1]
    top = np.argsort(-weights, 1)[:, :4]
    w = np.take_along_axis(weights, top, 1)
    w = np.round(w / w.sum(1, keepdims=True) * 255).astype(int)
    w[:, 0] += 255 - w.sum(1)  # exactly 255: players far from the origin would tear otherwise
    if garment.patches[0].part == BOOTS:  # the heel bone always comes first
        top = np.tile([11, 21, 0, 0] if points[:, 0].mean() > 0 else [5, 20, 0, 0], (len(points), 1))
        toe = np.round(weights[:, top[0, 1]] * 255).astype(int)
        w = np.stack([255 - toe, toe, 0 * toe, 0 * toe], 1)
    for patch, s in zip(garment.patches, garment.starts):
        n = patch.shape[0] * patch.shape[1]
        i = garment.ids[s:s + n]
        columns["position"].append(points[i].astype("<f4"))
        columns["normal"].append(np.round(normal[i] * 127).astype("i1"))
        columns["uv"].append(patch.uv.reshape(-1, 2).astype("<f4"))
        columns["skinIndex"].append(top[i].astype("u1"))
        columns["skinWeight"].append(w[i].astype("u1"))
        columns["part"].append(np.full((n, 1), patch.part, "u1"))
        columns["detail"].append(np.round(np.clip(patch.detail.reshape(-1, 4), 0, 1) * 255).astype("u1"))
        for name in body_morphs:
            columns[name].append(np.round(morphs[name][i]).clip(-32767, 32767).astype("<i2"))
        for level in range(len(levels)):
            t = triangles(patch.quads(level))
            q = i[t]
            t = t[(q[:, 0] != q[:, 1]) & (q[:, 1] != q[:, 2]) & (q[:, 0] != q[:, 2])]
            if worn_by and worn_by[0]:
                for what, kinds in worn_by[0].items():
                    for kind in kinds:
                        worn[level][what][kind].append(t + start)
            else:
                levels[level].append(t + start)
        start += n

blob = bytearray()


def write(a):
    blob.extend(bytes(-len(blob) % 4))
    at = len(blob)
    blob.extend(np.ascontiguousarray(a).tobytes())
    return at


for name in body:
    meta[name] = write(np.concatenate(columns[name]))
for target in meta["morphs"]:
    target["offset"] = write(np.concatenate(columns[target["name"]]))
def listed(faces):
    faces = np.concatenate([np.zeros((0, 3), int), *faces]).astype("<u4")
    return dict(count=int(faces.size), offset=write(faces))


for entry, faces, choices in zip(meta["levels"], levels, worn):
    entry.update(listed(faces), worn={what: [listed(f) for f in kinds] for what, kinds in choices.items()})
meta.update(count=start, kit=ATLAS, charts={name: [round(v / ATLAS, 6) for v in at] for name, at in limbs.CHARTS.items()})
(HOME / "athlete.bin").write_bytes(blob)
(HOME / "athlete.json").write_text(json.dumps(meta))
part = np.concatenate(columns["part"])[:, 0]
for l, faces in enumerate(levels):
    p = part[np.concatenate(faces)[:, 0].astype(int)]
    choices = {what: [sum(map(len, f)) for f in kinds] for what, kinds in worn[l].items()}
    print("level", l, {name: int((p == k).sum()) for name, k in (("skin", 0), ("shirt", 1), ("shorts", 2), ("socks", 3), ("boots", 4))}, "with hair", len(p), "and by choice", choices)
print(start, "vertices,", len(blob), "bytes, picture", (HOME / "kit.webp").stat().st_size, "bytes, used", round(float(covered.mean()), 2))
