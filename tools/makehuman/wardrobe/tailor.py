# Sew the details on a draped garment, and lay out its pattern (Blender's Python, for its ray casts).
#
#   python tailor.py <work dir> <man|woman> <garment> <in.npz> <out.npz>
#
# Collars, lapels, a hood and bands are laid round the neck of the sitting body,
# on top of the cloth that fell there. Everything then goes back to the bind pose.
import os
import sys

import bpy  # noqa: F401  (brings mathutils along)
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rig import Body, matrices, normals, seated, skin, spread, unskin  # noqa: E402

WORK, SEX, NAME, IN, OUT = sys.argv[1:6]
CLOTH, BAND, INNER, METAL, LINING = 0, 1, 2, 3, 4
TORSO, SLEEVE, LEGPART = 0, 1, 2

body = Body(WORK, SEX)
J = body.joints
start, sat = matrices(J, spread()), matrices(J, seated(1))
skin_p = skin(body.p, body.w, sat)
skin_n = normals(skin_p, body.t)
skin_tree = BVHTree.FromPolygons(skin_p.tolist(), body.t.tolist())
cut_skin = skin(body.p, body.w, start)
d = np.load(IN)
quads = d["faces"]
tri = np.concatenate([quads[quads[:, 3] >= 0][:, [0, 1, 2]], quads[quads[:, 3] >= 0][:, [0, 2, 3]], quads[quads[:, 3] < 0][:, :3]])
p, cut, w = d["sat"].astype(float), d["cut"].astype(float), d["w"]
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))


def rims(t):
    """The openings, each as a closed row of points, the cloth on the left."""
    half = {}
    for a, b in np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]).tolist():
        half[(a, b)] = half.get((a, b), 0) + 1
    after = {}
    for a, b in half:
        if (b, a) not in half:
            after.setdefault(a, []).append(b)
    loops = []
    while after:
        first = next(iter(after))
        loop, at = [first], after[first].pop()
        if not after[first]:
            del after[first]
        while at != first and at in after:
            loop.append(at)
            nxt = after[at].pop()
            if not after[at]:
                del after[at]
            at = nxt
        loops.append(np.array(loop))
    return sorted(loops, key=len, reverse=True)


def soften(p, t, steps, rim):
    e = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
    count = np.bincount(e.ravel(), minlength=len(p))[:, None].clip(1)
    fixed = np.zeros(len(p), bool)
    for loop in rim:
        fixed[loop] = True
    for k in range(steps):
        mean = np.zeros_like(p)
        np.add.at(mean, e[:, 0], p[e[:, 1]])
        np.add.at(mean, e[:, 1], p[e[:, 0]])
        q = p + (0.5 if k % 2 == 0 else -0.52) * (mean / count - p)
        for loop in rim:
            line = p[loop]
            q[loop] = line + 0.5 * ((np.roll(line, 1, 0) + np.roll(line, -1, 0)) / 2 - line)
        p = q
    return p


def clear(p, tree, n_of, gap, within=0.05):
    """Out of whatever lies below: at least `gap` above its surface."""
    p = p.copy()
    for i, q in enumerate(p):
        at, _, face, far = tree.find_nearest(q.tolist(), within)
        if face is None:
            continue
        n = n_of(face)
        high = (q - np.array(at)) @ n
        if high < gap:
            p[i] += n * (gap - high)
    return p


face_n = np.cross(skin_p[body.t[:, 1]] - skin_p[body.t[:, 0]], skin_p[body.t[:, 2]] - skin_p[body.t[:, 0]])
face_n /= np.linalg.norm(face_n, axis=1, keepdims=True).clip(1e-12)
loops = rims(tri)
# Where the scissors took a corner off a face, a triangle is missing.
gaps = [l[::-1] for l in loops if 2 < len(l) <= 12]
tri = np.concatenate([tri] + [np.array([[l[0], l[k], l[k + 1]] for k in range(1, len(l) - 1)]) for l in gaps])
loops = [l for l in loops if len(l) > 12]
if NAME == "trousers":
    # A hem that is sewn hangs level, and does not run out into points.
    for loop in loops:
        if p[loop][:, 1].mean() > -0.2:
            continue
        k = 3 if p[loop][:, 0].mean() < 0 else 9
        knee, foot = (sat[j, :, :3] @ J[j] + sat[j, :, 3] for j in (k + 1, k + 2))
        way = (foot - knee) / np.linalg.norm(foot - knee)
        e1 = np.array([0, 0, 1.0]) - way * way[2]
        e1 /= np.linalg.norm(e1)
        e2 = np.cross(way, e1)
        v = p - knee
        s, x, y = v @ way, v @ e1, v @ e2
        level = s[loop].mean()
        leg = (np.sign(p[:, 0]) == np.sign(p[loop][:, 0].mean())) & (s > level - 0.2)
        cx, cy = x[loop].mean(), y[loop].mean()
        angle, r = np.arctan2(y - cy, x - cx), np.hypot(x - cx, y - cy)
        waves = lambda a, n: np.stack([np.ones_like(a)] + [f(a * m) for m in range(1, n + 1) for f in (np.cos, np.sin)], 1)
        low = waves(angle[loop], 2)
        drop = waves(angle, 2) @ np.linalg.lstsq(low, s[loop], rcond=None)[0] - level
        share = smooth(level - 0.2, level - 0.02, s) * leg
        # What is left of the crumples is the round part of them.
        own = np.concatenate([waves(angle[leg], 2), waves(angle[leg], 2) * (s[leg] - level)[:, None]], 1)
        fit = own @ np.linalg.lstsq(own * np.sqrt(0.2 + share[leg])[:, None], r[leg] * np.sqrt(0.2 + share[leg]), rcond=None)[0]
        r[leg] += (fit - r[leg]) * 0.88 * share[leg]
        on = np.zeros(len(p), bool)
        on[loop] = True
        s = np.where(on, level + 0.15 * drop, s - share * drop * 0.85)
        q = knee + np.outer(s, way) + np.outer(cx + r * np.cos(angle), e1) + np.outer(cy + r * np.sin(angle), e2)
        p[leg] = q[leg]
STEPS = {"shirt": 6, "trousers": 8, "jumper": 10, "zip": 10, "hoodie": 12, "jacket": 12}[NAME]
p = soften(p, tri, STEPS, loops)
hand = np.isin(body.w.argmax(1), (8, 14, 2, 15))[body.t].all(1)
p = clear(p, skin_tree, lambda f: face_n[f], 0.004)
if NAME != "trousers":
    lower = np.load(os.path.join(WORK, f"{SEX}_trousers.npz"))
    q4 = lower["faces"]
    t2 = np.concatenate([q4[q4[:, 3] >= 0][:, [0, 1, 2]], q4[q4[:, 3] >= 0][:, [0, 2, 3]], q4[q4[:, 3] < 0][:, :3]])
    p2 = lower["sat"].astype(float)
    n2 = np.cross(p2[t2[:, 1]] - p2[t2[:, 0]], p2[t2[:, 2]] - p2[t2[:, 0]])
    n2 /= np.linalg.norm(n2, axis=1, keepdims=True).clip(1e-12)
    under = BVHTree.FromPolygons(p2.tolist(), t2.tolist())
    hips = w[:, [0, 1, 3, 9]].sum(1) > 0.5
    p[hips] = clear(p[hips], under, lambda f: n2[f], 0.007, 0.04)
p = soften(p, tri, 2, loops)
if NAME != "trousers":
    # Cloth that is sewn hangs in a few soft folds, and its hem does not run out into points.
    # The opening of the neck lies just as quietly.
    low = min(loops, key=lambda l: p[l][:, 1].mean() + 9 * (len(l) < 0.5 * max(map(len, loops))))
    high = max(loops, key=lambda l: p[l][:, 1].mean())
    share = np.zeros((len(p), 1))
    for loop, wide, own in ((low, 0.07, w[:, [0, 1, 3, 9]].sum(1) > 0.4), (high, 0.055, NAME != "jacket")):
        far = np.full(len(p), 9.0)
        for i in range(0, len(p), 2000):
            far[i : i + 2000] = np.linalg.norm(p[i : i + 2000, None] - p[loop][None], axis=2).min(1)
        share = np.maximum(share, ((1 - smooth(0.012, wide, far)) * own)[:, None])
    for _ in range(5):
        p += share * (soften(p, tri, 8, loops) - p)
        p[hips] = clear(p[hips], under, lambda f: n2[f], 0.006, 0.04)
if SEX == "woman" and NAME != "trousers":
    # Nobody goes out without something under it: the cloth rounds over the tips of the breasts.
    chest = [i for i in np.where((body.w[:, 16] > 0.3) & (skin_p[:, 2] > 0))[0] if 0.2 < body.p[i, 1] < 0.42]
    far = np.full(len(p), 9.0)
    for e in (-1, 1):
        tip = max((i for i in chest if body.p[i, 0] * e > 0.03), key=lambda i: body.p[i, 2])
        far = np.minimum(far, np.linalg.norm(p - skin_p[tip], axis=1))
    share = (1 - smooth(0.022, 0.06, far))[:, None]
    for _ in range(3):
        p += share * (soften(p, tri, 14, loops) - p)

# --------------------------------------------------------------- pieces
# Each piece: points, triangles, zone, layout (u, v), distance to an opening, part of the body, weights
pieces = []
cloth_n = normals(p, tri)
# In a crumpled spot a point can look inwards, which shows as a dark stain. It looks where the cloth round it does.
pairs = np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
around = cloth_n.copy()
for _ in range(8):
    total = around.copy()
    np.add.at(total, pairs[:, 0], around[pairs[:, 1]])
    np.add.at(total, pairs[:, 1], around[pairs[:, 0]])
    around = total / np.linalg.norm(total, axis=1, keepdims=True).clip(1e-9)
astray = (cloth_n * around).sum(1) < 0.3
cloth_n[astray] = around[astray]
cloth_tree = BVHTree.FromPolygons(p.tolist(), tri.tolist())


def body_weights(q, k=1):
    out = np.zeros((len(q), 23))
    for i, x in enumerate(q):
        at, _, face, _ = skin_tree.find_nearest(x.tolist())
        a, b, c = skin_p[body.t[face]]
        uv = np.linalg.lstsq(np.array([b - a, c - a]).T, np.array(at) - a, rcond=None)[0].clip(0, 1)
        s = np.array([max(0, 1 - uv.sum()), *uv])
        out[i] = s / s.sum() @ body.w[body.t[face]]
    return out


def cloth_weights(q):
    out = np.zeros((len(q), 23))
    for i, x in enumerate(q):
        at, _, face, _ = cloth_tree.find_nearest(x.tolist())
        a, b, c = p[tri[face]]
        uv = np.linalg.lstsq(np.array([b - a, c - a]).T, np.array(at) - a, rcond=None)[0].clip(0, 1)
        s = np.array([max(0, 1 - uv.sum()), *uv])
        out[i] = s / s.sum() @ w[tri[face]]
    return out


def sheet(rows, zone, closed=False, edge=0.06, flip=False, weights=None, u=None, sewn=0):
    """A piece through rows of points. v runs over the rows, u along them, in metres.

    The first `sewn` rows take the light as the cloth does that they are sewn to.
    """
    rows = np.array(rows)
    r, c = rows.shape[:2]
    q = rows.reshape(-1, 3)
    t = []
    for i in range(r - 1):
        for j in range(c if closed else c - 1):
            a, b = i * c + j, i * c + (j + 1) % c
            t += [[a, b, b + c], [a, b + c, a + c]]
    t = np.array(t)
    if flip:
        t = t[:, ::-1]
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(rows.mean(0), axis=0), axis=1))]) if u is None else u
    across = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(rows.mean(1), axis=0), axis=1))])
    across = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(rows, axis=0), axis=2).mean(1))])
    uv = np.stack([np.tile(along, r), np.repeat(across, c)], 1)
    piece = dict(p=q, t=t, zone=np.repeat(np.broadcast_to(zone, r), c), uv=uv, edge=np.full(len(q), edge), part=np.full(len(q), TORSO), w=weights(q))
    if sewn:
        n, share = normals(q, t), np.zeros(len(q))
        share[: sewn * c] = np.repeat(1 - np.arange(sewn) / sewn, c)
        below = np.array([cloth_n[tri[cloth_tree.find_nearest(x.tolist())[2]]].mean(0) for x in q[: sewn * c]])
        below[(below * n[: sewn * c]).sum(1) < 0] *= 1
        if (n[: sewn * c] * below).sum() < 0:
            n = -n
        n[: sewn * c] += (below - n[: sewn * c]) * share[: sewn * c, None]
        piece["n"] = n / np.linalg.norm(n, axis=1, keepdims=True).clip(1e-9)
        piece["sewn"] = share
    pieces.append(piece)


def below_seam(ring, wide=0.007):
    """A row under the cloth, so that no gap opens where a piece is sewn on."""
    away = ring - base
    away -= np.outer(away @ axis, axis)
    away /= np.linalg.norm(away, axis=1, keepdims=True).clip(1e-9)
    return onto(ring + away * wide, -0.003)


# The neck: an axis, and how far the skin is from it at each angle (0 in front) and height.
base, top = (sat[k, :, :3] @ J[k] + sat[k, :, 3] for k in (17, 2))
axis = top - base
axis = axis / np.linalg.norm(axis)
ahead = np.array([0, 0, 1.0]) - axis * axis[2]
ahead /= np.linalg.norm(ahead)
left = np.cross(axis, ahead)


def neck(angle, height, off):
    """A point `off` from the skin of the neck, `height` above its lower joint."""
    way = ahead * np.cos(angle) + left * np.sin(angle)
    middle = base + axis * height
    reach = 0.058
    for start_at in (0.0,):
        at, _, _, far = skin_tree.ray_cast(Vector(middle + way * 0.16), Vector(-way), 0.16)
        if at is not None:
            reach = (np.array(at) - middle) @ way
    return middle + way * (min(reach, 0.12) + off)


def ring_of(loop):
    """The opening of the neck as points at even angles, from the middle of the front round the left."""
    q = p[loop] - base
    angle = np.arctan2(q @ left, q @ ahead)
    order = np.argsort(angle)
    a, q = angle[order], p[loop][order]
    a = np.concatenate([a - 2 * np.pi, a, a + 2 * np.pi])
    q = np.concatenate([q, q, q])
    return lambda x: np.stack([np.interp(x, a, q[:, k]) for k in range(3)], -1)


def loops_at(loop, angles):
    """The point of an opening that is nearest to each angle."""
    q = p[loop] - base
    own = np.arctan2(q @ left, q @ ahead)
    return loop[np.abs((own[None] - angles[:, None] + np.pi) % (2 * np.pi) - np.pi).argmin(1)]


def reach(angles, height):
    """Smooth distance of the neck's skin from its axis."""
    r = np.array([(neck(a, height, 0) - base - axis * height) @ (ahead * np.cos(a) + left * np.sin(a)) for a in angles])
    k = np.fft.fftfreq(len(angles), 1 / len(angles))
    return np.real(np.fft.ifft(np.fft.fft(r) * np.exp(-((k / 7) ** 2))))


FULL = np.linspace(-np.pi, np.pi, 96, endpoint=False)
heights = np.linspace(-0.035, 0.1, 10)
table = np.array([reach(FULL, h) for h in heights])


def at_neck(angle, height, off):
    """Like `neck`, without the small shapes, for many angles at once. Height and distance may differ by angle."""
    angle, height, off = np.broadcast_arrays(np.asarray(angle, float), height, off)
    wrapped = (angle + np.pi) % (2 * np.pi) - np.pi
    f = np.interp(height, heights, np.arange(len(heights)))
    low = np.floor(f).astype(int).clip(0, len(heights) - 2)
    extended = np.concatenate([FULL, [np.pi]])
    rows = np.concatenate([table, table[:, :1]], 1)
    each = np.array([np.interp(wrapped, extended, r) for r in rows])
    i = np.arange(len(wrapped))
    r = each[low, i] * (1 - f + low) + each[low + 1, i] * (f - low)
    way = ahead * np.cos(wrapped)[:, None] + left * np.sin(wrapped)[:, None]
    return base + axis * height[:, None] + way * (r + off)[:, None]


def onto(q, off, tree=None, n=None):
    """Lay points on the cloth, `off` above it."""
    tree, n = tree or cloth_tree, cloth_n if n is None else n
    out = q.copy()
    off = np.broadcast_to(off, len(q))
    for i, x in enumerate(q):
        at, _, face, _ = tree.find_nearest(x.tolist())
        a, b, c = p[tri[face]]
        uv = np.linalg.lstsq(np.array([b - a, c - a]).T, np.array(at) - a, rcond=None)[0].clip(0, 1)
        s = np.array([max(0, 1 - uv.sum()), *uv])
        m = s @ cloth_n[tri[face]]
        out[i] = np.array(at) + m / np.linalg.norm(m) * off[i]
    return out


def resting(rows, off):
    """Smooth rows of points that lie on the cloth, and none of them in it."""
    rows = np.array(rows)
    for _ in range(3):
        for _ in range(5):
            rows[:, 1:-1] = (rows[:, :-2] + 2 * rows[:, 1:-1] + rows[:, 2:]) / 4
        for k in range(len(rows)):
            rows[k] = clear(rows[k], cloth_tree, lambda f: cloth_n[tri[f]].mean(0), off)
    return rows


def shirt_collar(loop_at, gap=0.3, stand=0.03, fall=0.042, spread_by=0.016, zone=CLOTH, seat=None):
    """A collar on a stand that folds over, open at the top button."""
    a = np.linspace(gap, 2 * np.pi - gap, 61)
    # The two ends nearly meet at the button below, and lean apart from there.
    k = 1 if seat is None else 0.72
    shut = lambda s: np.pi + (a - np.pi) * (np.pi - 0.05 - (gap - 0.05) * s) / (np.pi - gap)
    back = smooth(0.2, 2.4, np.pi - np.abs(a - np.pi))
    front = 1 - smooth(gap, gap + 0.75, np.pi - np.abs(a - np.pi))
    h = 0.006 + 0.012 * back
    up = stand * (0.72 + 0.28 * back)
    under = [at_neck(shut(0), h - 0.022, 0.012)]
    if seat is None:
        ring = loop_at(shut(0))
        under = [below_seam(ring), ring]
    rows = [*under, at_neck(shut(0), h, 0.006), at_neck(shut(0.5), h + up * 0.55, 0.0055 + 0.002 * front), at_neck(a, h + up, 0.0075 * k + 0.006 * front)]
    rows += [at_neck(a, h + up + 0.0018, 0.0105 * k + 0.008 * front), at_neck(a, h + up - 0.002, 0.0135 * k + 0.01 * front)]
    point = 1 - smooth(gap, gap + 0.42, np.pi - np.abs(a - np.pi))
    for s in (0.3, 0.62, 1.0):
        drop = fall * s * (1 + 0.25 * front + 0.6 * point)
        # The points lean to the front and lie off the neck.
        lean = np.sign(a - np.pi) * front * 0.07 * s
        rows.append(at_neck(a + lean, h + up - drop, 0.0145 * k + spread_by * s * k**3 + front * 0.014 * s * k))
    if seat is None:
        for j in (-3, -2, -1):
            rows[j] = clear(rows[j], cloth_tree, lambda f: cloth_n[tri[f]].mean(0), 0.0035)
    sheet(rows, zone, weights=body_weights, u=a * 0.07, sewn=0 if seat else 3)


def undershirt(h):
    """The neck of a T-shirt, two centimetres of it above the opening in front."""
    a = FULL
    up = h + 0.021 * (1 - smooth(0.5, 1.6, np.abs(a))) - 0.012 * smooth(0.9, 2, np.abs(a))
    rows = [at_neck(a, up - s, off) for s, off in ((0.034, 0.0015), (0.024, 0.0035), (0.014, 0.0046), (0.002, 0.005), (0, 0.0042), (0.004, 0.0))]
    rows[:-1] = [clear(r, skin_tree, lambda f: face_n[f], 0.0034) for r in rows[:-1]]
    sheet(rows, INNER, closed=True, weights=body_weights, u=a * 0.068)


def turned_in(loop, wide, zone, edge=0.0):
    """The hem goes round the edge and a little way up the inside."""
    line = p[loop]
    n = cloth_n[loop]
    along = np.roll(line, -1, 0) - np.roll(line, 1, 0)
    along /= np.linalg.norm(along, axis=1, keepdims=True).clip(1e-9)
    inward = np.cross(n, along)
    inward /= np.linalg.norm(inward, axis=1, keepdims=True).clip(1e-9)
    for _ in range(4):
        inward = (np.roll(inward, 1, 0) + np.roll(inward, -1, 0) + 2 * inward) / 4
        n = (np.roll(n, 1, 0) + np.roll(n, -1, 0) + 2 * n) / 4
    thick = {"shirt": 0.0016, "trousers": 0.002}.get(NAME, 0.0032)
    inside = line - n * (thick + 0.003) + inward * wide
    for i, x in enumerate(inside):
        # Where the hem is crumpled, straight inwards is not always under the cloth.
        at, _, face, _ = cloth_tree.find_nearest(x.tolist())
        m = cloth_n[tri[face]].mean(0)
        m /= np.linalg.norm(m)
        if (x - np.array(at)) @ m > -0.004:
            inside[i] = np.array(at) - m * 0.004
    rows = [line, line - n * thick * 0.5 - inward * thick * 0.5, line - n * thick, inside]
    weights = np.concatenate([w[loop]] * 4)
    sheet(rows, zone, closed=True, edge=edge, weights=lambda q: weights)


def front_first(loops, k):
    """The opening nearest to joint k."""
    at = sat[k, :, :3] @ J[k] + sat[k, :, 3]
    return min(loops, key=lambda l: np.linalg.norm(p[l].mean(0) - at))


if NAME == "trousers":
    for loop in loops:
        if p[loop][:, 1].mean() < -0.2:
            turned_in(loop, 0.008, LINING)
else:
    neckline = front_first(loops, 17)
    cuffs = [front_first(loops, 8), front_first(loops, 14)]
    hem = min((l for l in loops if not any(l is x for x in (neckline, *cuffs))), key=lambda l: p[l][:, 1].mean())
    for loop in (*cuffs, hem):
        turned_in(loop, 0.007, CLOTH if NAME in ("jumper", "zip", "hoodie") else LINING)

if NAME == "shirt":
    shirt_collar(ring_of(neckline))
if NAME == "jumper":
    a = FULL
    ring = ring_of(neckline)(a)
    h = 0.006 + 0.012 * smooth(0.3, 2.6, np.abs(a)) - 0.014 * (1 - smooth(0, 1.2, np.abs(a)))
    # The cloth goes on up to the neck, and ends in a knitted band of two and a half centimetres.
    top_of = at_neck(a, h, 0.0075)
    rows = [below_seam(ring), ring]
    far = np.linalg.norm(top_of - ring, axis=1)
    start_ = (1 - 0.024 / far.clip(0.03))[:, None]
    lift = lambda s: (0.004 * np.sin(np.pi * s)) * np.ones(len(a))
    way_up = cloth_n[loops_at(neckline, a)]
    for s in (0.34, 0.68, 1.0):
        rows.append(ring + (top_of - ring) * start_ * s + way_up * lift(s)[:, None])
    rows += [rows[-1] + way_up * 0.0012, ring + (top_of - ring) * (start_ * 0.5 + 0.5) + way_up * 0.0035, top_of]
    rows += [at_neck(a, h + 0.0012, 0.005), at_neck(a, h - 0.004, 0.0032), at_neck(a, h - 0.014, 0.0028)]
    rows[2:-2] = [clear(r, skin_tree, lambda f: face_n[f], 0.0045) for r in rows[2:-2]]
    sheet(rows, [CLOTH] * 5 + [BAND] * (len(rows) - 5), closed=True, weights=body_weights, u=a * 0.068, edge=0.06, sewn=3)
    undershirt(h)
if NAME == "zip":
    a = np.linspace(0.02, 2 * np.pi - 0.02, 73)
    side = np.pi - np.abs(a - np.pi)
    front = 1 - smooth(0, 0.8, side)
    h = 0.006 + 0.014 * smooth(0.3, 2.5, side)
    ring = ring_of(neckline)(a)
    # The zip is a hand's width open: the two ends lean apart towards the top.
    open_by = lambda s: np.sign(np.pi - a) * front * 0.5 * s ** 1.3
    tall = 0.046
    rows = [below_seam(ring), ring, at_neck(a, h, 0.009 + 0.004 * front)]
    rows += [at_neck(a + open_by(s), h + tall * s, 0.009 + 0.007 * s + 0.012 * front * s) for s in (0.33, 0.66, 0.93)]
    rows += [at_neck(a + open_by(1), h + tall, 0.0145 + 0.012 * front), at_neck(a + open_by(1), h + tall * 0.94, 0.0115 + 0.011 * front)]
    rows += [at_neck(a + open_by(s), h + tall * s, 0.0045 + 0.006 * s + 0.012 * front * s) for s in (0.6, 0.15)]
    sheet(rows, BAND, weights=body_weights, u=a * 0.07, sewn=3)
if NAME == "hoodie":
    # The hood lies in folds on the back and comes round to the throat.
    a = np.linspace(0.012, 2 * np.pi - 0.012, 91)
    side = np.pi - np.abs(a - np.pi)
    back = smooth(0.5, 2.9, side)
    ring = ring_of(neckline)(a)
    rows = [below_seam(ring), ring]
    wave = lambda k, s: 1 + 0.035 * np.sin(a * k + s * 5) * smooth(0.5, 1.5, side)
    for s in np.linspace(0.08, 1, 13):
        turn = np.pi * 1.16 * s
        thick, tall = 0.013 + 0.038 * back, 0.018 + 0.03 * back
        fold = wave(5, s) * (1 + 0.08 * np.sin(s * 19) * back)
        off = 0.009 + thick * (1 + np.cos(turn)) * fold * (0.75 + 0.35 * back)
        h = -0.014 + 0.016 * smooth(0.2, 1.5, side) - 0.012 * back + tall * np.sin(turn) * (1.1 + 0.25 * back) * wave(4, s + 2)
        rows.append(at_neck(a, h, off.clip(0.006)))
    sheet(rows, CLOTH, weights=body_weights, u=a * 0.09, sewn=3)
    undershirt(-0.004 + 0 * FULL)
    for e in (-1, 1):
        # Strings
        line = np.array([at_neck(np.array([e * 0.2]), np.array([-0.012]), np.array([0.026]))[0]] * 9)
        line += np.linspace(0, 1, 9)[:, None] * np.array([e * 0.018, -0.15, 0.035])
        line[2:] = onto(line[2:], 0.004)
        tube = [line + 0.0026 * np.stack([np.cos(t) * np.ones(9), np.zeros(9), np.sin(t) * np.ones(9)], 1) for t in np.linspace(0, 2 * np.pi, 7)]
        sheet(tube, INNER, weights=cloth_weights)
if NAME == "jacket":
    # A shirt under it: the chest, a collar, and a line at the cuffs.
    chest = np.where((cut_skin[:, 1] > 0.08) & (body.p[:, 1] < J[17][1] + 0.012) & (np.abs(body.p[:, 0]) < 0.135) & (skin_n[:, 2] > -0.25))[0]
    keep = np.isin(body.t, chest).all(1)
    number = np.full(len(body.p), -1)
    used = np.unique(body.t[keep])
    number[used] = np.arange(len(used))
    t = number[body.t[keep]]
    q = soften(skin_p[used], t, 40, [])
    q = clear(q, skin_tree, lambda f: face_n[f], 0.005)
    q = soften(q, t, 6, [])
    pieces.append(dict(p=q, t=t, zone=np.full(len(q), INNER), uv=np.stack([q[:, 0], body.p[used][:, 1]], 1), edge=np.full(len(q), 0.06),
                       part=np.full(len(q), TORSO), w=body.w[used]))
    shirt_collar(None, zone=INNER, seat=True)
    for loop in cuffs:
        line, k = p[loop], 8 if p[loop][:, 0].mean() < 0 else 14
        hand_at, elbow = (sat[j, :, :3] @ J[j] + sat[j, :, 3] for j in (k, k - 1))
        way = (hand_at - elbow) / np.linalg.norm(hand_at - elbow)
        middle = line.mean(0)
        flat = line - np.outer((line - middle) @ way, way)
        inner = middle + (flat - middle) * 0.84
        rows = [inner - way * 0.02, inner + way * 0.011, middle + (flat - middle) * 0.78 + way * 0.012, middle + (flat - middle) * 0.76 - way * 0.01]
        weights = np.concatenate([w[loop]] * 4)
        sheet(rows, INNER, closed=True, weights=lambda q, weights=weights: weights)
    # The edge of the opening, from the button up the left side, round the neck and down the right.
    line = p[neckline]
    first = np.argmin(line[:, 1] - 0.2 * line[:, 2])
    line = np.roll(line, -first, 0)
    if line[len(line) // 4, 0] < line[-len(line) // 4, 0]:
        line = line[::-1]
    far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.concatenate([line, line[:1]]), axis=0), axis=1))])
    closed = np.concatenate([line, line[:1]])
    along = lambda s: np.stack([np.interp(s, far, closed[:, k]) for k in range(3)], -1)
    total = far[-1]
    # Where the V ends and the neck begins
    s = np.linspace(0, total / 2, 400)
    high = s[np.argmax(along(s)[:, 1] > base[1] - 0.045)]
    for e in (1, -1):
        place = lambda s, e=e: along(s if e > 0 else total - s)
        out_way = np.array([e * 1.0, -0.05, 0])

        def lay(s, wide, lift, tilt):
            """From the edge outwards over the cloth."""
            edge = place(s)
            tangent = place(s + 0.004) - place(s - 0.004)
            tangent /= np.linalg.norm(tangent, axis=1, keepdims=True).clip(1e-9)
            inside = onto(edge, 0)
            n = np.array([np.array(cloth_tree.find_nearest(x.tolist())[1]) for x in edge])
            over = np.cross(tangent, n) * e
            over[(over @ out_way) < 0] *= -1
            return edge + over * wide[:, None] + tangent * tilt[:, None], n

        s = np.linspace(0.004, high - 0.004, 30)
        t = s / high
        broad = 0.082 * smooth(-0.05, 0.92, t) ** 0.85
        roll = smooth(0, 0.2, t)
        rows = [place(s) + lay(s, 0 * s, 0, 0 * s)[1] * (0.011 * roll)[:, None]]
        for share_ in (0.1, 0.3, 0.55, 0.8, 1.0):
            q, _ = lay(s, broad * share_, 0, broad * share_ * 0.2 * smooth(0.5, 1, t))
            rows.append(onto(q, 0.006 + 0.008 * (1 - share_) ** 2 * roll))
        rows = list(resting(rows, 0.0055))
        rows.append(rows[-1] - (rows[-1] - onto(rows[-1], 0.0005)) + (rows[-2] - rows[-1]) * 0.12)
        sheet(rows, CLOTH, weights=cloth_weights, flip=e < 0, edge=0.02)
    # The collar: it stands up from the neckline at the back, and folds down over it.
    s = np.linspace(high - 0.006, total - high + 0.006, 61)
    edge = along(s)
    q = edge - base
    a = np.unwrap(np.arctan2(q @ left, q @ ahead))
    back = smooth(0, 0.5, 0.5 - np.abs(np.linspace(-0.5, 0.5, 61)))
    fold = 0.01 + 0.014 * back
    rise = (edge - base) @ axis
    rows = [at_neck(a, rise - 0.012, 0.016), at_neck(a, rise + fold * 0.6, 0.0155), at_neck(a, rise + fold, 0.018), at_neck(a, rise + fold - 0.001, 0.0225)]
    wide = 0.046 + 0.012 * (1 - back)
    # Straight away from the neck, and down over the shoulders.
    out_way = ahead * np.cos(a)[:, None] + left * np.sin(a)[:, None]
    down = [onto(edge + (out_way * 0.8 - axis * 0.45) * (wide * k)[:, None], 0.007) for k in (0.3, 0.55, 0.8, 1.0)]
    rows += list(resting(down, 0.006))
    rows.append(onto(rows[-1], 0.0005) + (rows[-2] - rows[-1]) * 0.12)
    sheet(rows, CLOTH, weights=cloth_weights, edge=0.02)

# ------------------------------------------------------- layout of the cloth itself
joint = lambda k, m=start: m[k, :, :3] @ J[k] + m[k, :, 3]
where = np.full(len(tri), TORSO)
limb = np.zeros(len(tri), int)
if NAME == "trousers":
    where[:] = LEGPART
    limb = np.where(cut[tri].mean(1)[:, 0] > 0, 9, 3)
else:
    for k in (6, 12):
        arm = w[:, [k, k + 1, k + 2]].sum(1)[tri].mean(1) > 0.62
        where[arm], limb[arm] = SLEEVE, k
middle = (cut[w[:, [0, 1, 16]].sum(1) > 0.8][:, 2].min() + cut[w[:, [0, 1, 16]].sum(1) > 0.8][:, 2].max()) / 2 if NAME != "trousers" else 0


def lay_out(q, kind, k):
    """Metres round the body and up it, as the cloth was cut, and how far once round is."""
    if kind == TORSO:
        angle = np.arctan2(q[:, 0], q[:, 2] - middle)
        r, half = 0.165, np.pi * 0.165
        # Flat on the chest and on the back, so that stripes hang straight, and round the sides.
        flat = np.where(np.abs(angle) < np.pi / 2, np.abs(q[:, 0]), half - np.abs(q[:, 0]))
        share = smooth(0.55, 1.25, np.minimum(np.abs(angle), np.pi - np.abs(angle)))
        return np.sign(angle) * (flat + (np.abs(angle) * r - flat) * share), q[:, 1], 2 * half
    a, b = joint(k), joint(k + 2)
    way = (b - a) / np.linalg.norm(b - a)
    e1 = np.array([0, 0, 1.0]) - way * way[2]
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(way, e1)
    v = q - a
    r = 0.056 if kind == SLEEVE else 0.085
    return np.arctan2(v @ e2, v @ e1) * r, -(v @ way), 2 * np.pi * r


corner = np.zeros((len(tri), 3, 2))
for kind in (TORSO, SLEEVE, LEGPART):
    for k in np.unique(limb[where == kind]):
        f = (where == kind) & (limb == k)
        u, v, once = lay_out(cut[tri[f]].reshape(-1, 3), kind, k)
        u = u.reshape(-1, 3)
        # A triangle across the seam at the back goes on past it.
        u = u[:, :1] + (u - u[:, :1] + once / 2) % once - once / 2
        corner[f] = np.stack([u, v.reshape(-1, 3)], 2)

# Distance to the nearest opening along the cloth, for bands and stitches.
import heapq  # noqa: E402

e = np.unique(np.sort(np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]]), 1), axis=0)
length = np.linalg.norm(cut[e[:, 0]] - cut[e[:, 1]], axis=1)
near = [[] for _ in range(len(p))]
for (a, b), l in zip(e.tolist(), length.tolist()):
    near[a].append((b, l))
    near[b].append((a, l))
edge = np.full(len(p), 0.08)
heap = []
for loop in loops:
    if NAME != "trousers" and loop is neckline:
        continue
    for i in loop:
        edge[i] = 0
        heap.append((0.0, int(i)))
heapq.heapify(heap)
while heap:
    far, i = heapq.heappop(heap)
    if far > edge[i]:
        continue
    for j, l in near[i]:
        if far + l < edge[j]:
            edge[j] = far + l
            heapq.heappush(heap, (far + l, j))

key = np.concatenate([tri.reshape(-1, 1), np.round(corner.reshape(-1, 2) * 2e4).astype(int), np.repeat(where, 3)[:, None]], 1)
unique, back_to = np.unique(key, axis=0, return_inverse=True)
v = unique[:, 0]
pieces.insert(0, dict(p=p[v], t=back_to.reshape(-1, 3), zone=np.full(len(v), CLOTH), uv=unique[:, 1:3] / 2e4, edge=edge[v], part=unique[:, 3], w=w[v], n=cloth_n[v]))

# ------------------------------------------------------- together, with its soft shadows
q, t, n = [], [], []
count = 0
for piece in pieces:
    q.append(piece["p"])
    t.append(piece["t"] + count)
    own = piece.get("n")
    n.append(own if own is not None else normals(piece["p"], piece["t"]))
    count += len(piece["p"])
q, t, n = np.concatenate(q), np.concatenate(t), np.concatenate(n)
get = lambda name: np.concatenate([x[name] for x in pieces])
weights = get("w")
order = np.argsort(-weights, axis=1)[:, :4]
four = np.take_along_axis(weights, order, 1)
four /= four.sum(1, keepdims=True)
byte = np.floor(four * 255).astype(int)
byte[:, 0] += 255 - byte.sum(1)
exact = np.zeros_like(weights)
np.put_along_axis(exact, order, byte / 255, 1)

all_p = np.concatenate([q, skin_p])
all_t = np.concatenate([t, body.t + len(q)])
tree = BVHTree.FromPolygons(all_p.tolist(), all_t.tolist())
rng = np.random.default_rng(1)
RAYS = 28
u1, u2 = (np.arange(RAYS) + 0.5) / RAYS, (np.arange(RAYS) * 0.61803) % 1
local = np.stack([np.sqrt(u1) * np.cos(2 * np.pi * u2), np.sqrt(u1) * np.sin(2 * np.pi * u2), np.sqrt(1 - u1)], 1)


def open_to(i, z):
    """Share of the light that reaches a point from the side that z points to."""
    x = np.cross(z, [0.3, 0.9, 0.2])
    x /= np.linalg.norm(x) + 1e-9
    y = np.cross(z, x)
    from_ = Vector(q[i] + z * 0.003)
    shut = 0.0
    for a, b, c in local:
        hit = tree.ray_cast(from_, Vector(x * a + y * b + z * c), 0.22)
        if hit[0] is not None:
            shut += 1 - 0.5 * hit[3] / 0.22
    return 1 - shut / RAYS


# Somebody sees both sides of a collar. The open one counts.
main = len(pieces[0]["p"])
light = np.array([open_to(i, n[i]) if i < main else max(open_to(i, n[i]), open_to(i, -n[i])) for i in range(len(q))])
light_of_cloth = np.zeros(len(p))
np.maximum.at(light_of_cloth, v, light[:main])
# A single dark point in a fold would look like a stain.
e = np.unique(np.sort(np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]]), 1), axis=0)
degree = np.bincount(e.ravel(), minlength=len(p)).clip(1)
for _ in range(3):
    mean = (np.bincount(e[:, 0], light_of_cloth[e[:, 1]], len(p)) + np.bincount(e[:, 1], light_of_cloth[e[:, 0]], len(p))) / degree
    light_of_cloth = (light_of_cloth + mean) / 2
light[:main] = light_of_cloth[v]
at = 0
for piece in pieces:
    for i in np.where(piece.get("sewn", np.zeros(1)) > 0)[0]:
        k = cloth_tree.find_nearest(piece["p"][i].tolist())[2]
        light[at + i] += piece["sewn"][i] * (light_of_cloth[tri[k]].mean() - light[at + i])
    at += len(piece["p"])
m = np.einsum("ij,jkl->ikl", exact, sat)[:, :, :3]
bind_n = np.linalg.solve(m, n[:, :, None])[:, :, 0]
bind_n /= np.linalg.norm(bind_n, axis=1, keepdims=True).clip(1e-9)
bind = unskin(q, exact, sat)
# Cloth falls over the arms of an athlete. Whoever writes for a living has thinner ones.
slim = {"man": 0.2, "woman": 0.12}[SEX]
if NAME != "trousers":
    for k in (6, 12):
        a, b, c = J[k], J[k + 1], J[k + 2]
        share = exact[:, k] + exact[:, k + 1]
        axis_at = np.zeros_like(bind)
        along = np.zeros(len(bind))
        best = np.full(len(bind), 9.0)
        for u, v, base_at in ((a, b, 0.0), (b, c, 1.0)):
            t_ = ((bind - u) @ (v - u) / ((v - u) @ (v - u))).clip(0 if base_at else -0.3, 1)
            at = u + t_[:, None] * (v - u)
            far = np.linalg.norm(bind - at, axis=1)
            near_ = far < best
            best[near_], axis_at[near_], along[near_] = far[near_], at[near_], t_[near_] + base_at
        k_ = slim * share * (1 - smooth(1.15, 1.9, along))
        bind += (axis_at - bind) * k_[:, None]

# A heavier body in the same clothes: the cloth moves out with the skin under it.
heavy = Body(WORK, SEX + "_mass")
move = heavy.p - body.p
extra = np.zeros_like(bind)
for i, x in enumerate(q):
    at, _, face, _ = skin_tree.find_nearest(x.tolist())
    a, b, c = skin_p[body.t[face]]
    uv = np.linalg.lstsq(np.array([b - a, c - a]).T, np.array(at) - a, rcond=None)[0].clip(0, 1)
    s = np.array([max(0, 1 - uv.sum()), *uv])
    extra[i] = s / s.sum() @ move[body.t[face]]
weld = {}
number = np.array([weld.setdefault(tuple(k), len(weld)) for k in np.round(q, 5)])
e = np.unique(np.sort(np.concatenate([number[t][:, [0, 1]], number[t][:, [1, 2]], number[t][:, [2, 0]]]), 1), axis=0)
value = np.zeros((len(weld), 3))
np.add.at(value, number, extra)
value /= np.bincount(number)[:, None]
degree = np.bincount(e.ravel(), minlength=len(weld))[:, None].clip(1)
for _ in range(14):
    mean = np.zeros_like(value)
    np.add.at(mean, e[:, 0], value[e[:, 1]])
    np.add.at(mean, e[:, 1], value[e[:, 0]])
    value += 0.5 * (mean / degree - value)
np.savez_compressed(OUT, bind=bind, normal=bind_n, sat=q, tri=t, uv=get("uv"), zone=get("zone"), edge=get("edge"), part=get("part"),
                    bones=order, shares=byte, light=light, mass=value[number])
print("tailored", SEX, NAME, len(q), "points", len(t), "triangles, light", light.min().round(2), light.mean().round(2))
