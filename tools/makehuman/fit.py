# Turn the MakeHuman builds (make.py) into the match athlete: our 23-bone rig,
# a fitted kit (shirt, shorts, socks, boots), hair styles, morph targets and
# detail levels, written to src/screens/career/live/three/maps/athlete/.
#
#   python3 fit.py <work dir> <morph variant names...>
import json, os, re, subprocess, sys
import numpy as np
from PIL import Image

WORK, MORPHS = sys.argv[1], sys.argv[2:]
HERE = os.path.dirname(os.path.abspath(__file__))
DST = os.path.join(HERE, "../../src/screens/career/live/three/maps/athlete")
SKINS = os.environ.get("FSW_MH_SKINS", "/root/.config/blender/5.3/extensions/.user/user_default/mpfb/data/skins")
os.makedirs(DST, exist_ok=True)
HIP = 0.967  # pelvis height in the bind pose; geometry is pelvis-relative
LEG = 0.435  # thigh and shin length: gait and foot IK are tuned to these
# MakeHuman's arms are short: joint to joint they come to 0.252 and 0.269 at this
# height. The game stretches them to the mean of de Leva (1996) as it draws them.
ARMS = dict(upper=0.2853, fore=0.2724)

cv = lambda p: np.array([p[0], p[2], -p[1]], np.float64)  # Blender Z-up to three.js Y-up


def joints(d):
    return {k: (cv(h), cv(t)) for k, (h, t) in d["joints"].items()}


V = {n: json.load(open(f"{WORK}/{n}.json")) for n in ["base", *MORPHS]}
objs = {n: {o["name"]: o for o in V[n]["objects"]} for n in V}
J0 = joints(V["base"])
s = (HIP - 0.018) / ((J0["thigh_r"][0][1] + J0["thigh_l"][0][1]) / 2)
S0 = lambda k: J0[k][0] * s

# Our rig, placed on the MakeHuman joints; legs keep the gait lengths.
P = {0: np.array([0, HIP, 0.0])}
P[1] = P[0] + [0, 0.03, 0]
P[16] = np.array([0, S0("spine_03")[1], 0.0])
P[17] = S0("neck_01")
P[2] = S0("head")
P[15] = P[2].copy()
P[22] = P[2] + [0, 0.064, -0.097]
for sd, (th, sh, ft, ar, fa, hd, cl, toe) in {"r": (3, 4, 5, 6, 7, 8, 18, 20), "l": (9, 10, 11, 12, 13, 14, 19, 21)}.items():
    hip = S0("thigh_" + sd)
    P[th] = np.array([hip[0], HIP - 0.018, 0.0])
    P[sh] = P[th] + [0, -LEG, 0]
    P[ft] = P[sh] + [0, -LEG, 0]
    P[ar], P[fa], P[hd] = S0("upperarm_" + sd), S0("lowerarm_" + sd), S0("hand_" + sd)
    # A collarbone turns at the breastbone, not in its middle.
    P[cl] = P[ar] + [np.sign(P[ar][0]) * -0.1762, 0.0299, 0.0041]
    h = S0("foot_" + sd)
    P[toe] = P[ft] + (S0("ball_" + sd) - h) * [1, P[ft][1] / h[1], 1]
PARENTS = [-1, 0, 17, 0, 3, 4, 18, 6, 7, 0, 9, 10, 19, 12, 13, 2, 1, 16, 16, 16, 5, 11, 2]
config = [[PARENTS[i], *((P[i] - P[PARENTS[i]]) if PARENTS[i] >= 0 else np.zeros(3)).round(4).tolist()] for i in range(23)]


def side_of(n):
    return n[-1] if n[-2:] in ("_r", "_l") else None


def target(name):
    """Our bone for a MakeHuman game_engine bone."""
    sd = side_of(name)
    base = name[:-2] if sd else name
    trunk = {"Root": 0, "pelvis": 0, "spine_01": 1, "spine_02": 1, "spine_03": 16, "neck_01": 17, "head": 2}
    if base in trunk:
        return trunk[base]
    limb = {"clavicle": 18, "upperarm": 6, "lowerarm": 7, "hand": 8, "thigh": 3, "calf": 4, "foot": 5, "ball": 20}
    if base in limb:
        return limb[base] if sd == "r" else {18: 19, 20: 21}.get(limb[base], limb[base] + 6)
    return 8 if sd == "r" else 14  # fingers


def transform(name, J):
    """Where a MakeHuman bone's vertices go on our rig, for a variant with joints J."""
    S = lambda k: J[k][0] * s
    sd = side_of(name)
    base = name[:-2] if sd else name
    if base in ("thigh", "calf"):
        nxt = "calf_" if base == "thigh" else "foot_"
        h = S(base + "_" + sd)
        r = LEG / (h[1] - S(nxt + sd)[1])
        a = P[{"thigh": 3, "calf": 4}[base] + (0 if sd == "r" else 6)]
        return lambda p: a + (p * s - h) * [1, r, 1]
    if base in ("foot", "ball"):
        h = S("foot_" + sd)
        a = P[5 if sd == "r" else 11]
        return lambda p: a + (p * s - h) * [1, a[1] / h[1], 1]
    off = S0(name) - S(name) if name in J0 else 0
    return lambda p: p * s + off


def load(o, J):
    raw = np.load(o["base"] + "_pos.npy").astype(np.float64)
    raw = np.stack([raw[:, 0], raw[:, 2], -raw[:, 1]], 1)
    n = len(raw)
    W = np.zeros((n, 23))
    out = np.zeros((n, 3))
    tot = np.zeros(n)
    for b, ws in o["weights"].items():
        idx = np.array([int(i) for i in ws])
        w = np.array(list(ws.values()))
        out[idx] += w[:, None] * transform(b, J)(raw[idx])
        tot[idx] += w
        W[idx, target(b)] += w
    lone = tot < 1e-6
    out[lone] = raw[lone] * s
    W[lone, 2] = 1
    tot[lone] = 1
    out[~lone] /= tot[~lone, None]
    W /= W.sum(1, keepdims=True)
    return out, W, np.load(o["base"] + "_corner_v.npy").reshape(-1, 3), np.load(o["base"] + "_corner_uv.npy").reshape(-1, 3, 2)


def normals(p, t):
    fn = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    vn = np.zeros_like(p)
    for k in range(3):
        np.add.at(vn, t[:, k], fn)
    return vn / np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-9)


def boundary(t):
    e = set()
    for a, b in ((0, 1), (1, 2), (2, 0)):
        e.update(zip(t[:, a].tolist(), t[:, b].tolist()))
    return np.array(sorted({i for (i, j) in e if (j, i) not in e}), int)


Jv = {n: joints(V[n]) for n in V}
pos, Wm, tri, uv = load(objs["base"]["body"], J0)
delta = {m: load(objs[m]["body"], Jv[m])[0] - pos for m in MORPHS}
dom = Wm.argmax(1)
x, y, z = pos.T
shoulder, neck = P[6][1], P[17][1]
arm_set = np.isin(dom, [6, 12])
lower_arm = np.isin(dom, [7, 8, 13, 14, 2, 15])
nbrs = [set() for _ in range(len(pos))]
for a, b in ((0, 1), (1, 2), (2, 0)):
    for i, j in zip(tri[:, a], tri[:, b]):
        nbrs[i].add(j)
        nbrs[j].add(i)
nbr = [np.array(sorted(q)) for q in nbrs]
vn = normals(pos, tri)


def smooth(p, mask, iterations):
    """Taubin smoothing (no shrinking) of the masked vertices."""
    p = p.copy()
    idx = np.where(mask)[0]
    nb = [nbr[i] for i in idx]
    for k in range(iterations):
        lam = 0.5 if k % 2 == 0 else -0.53
        p[idx] += lam * (np.array([p[n].mean(0) for n in nb]) - p[idx])
    return p


def smooth_shrink(p, mask, iterations):
    """Plain Laplacian smoothing: shrinks, which pulls the shorts in between the legs."""
    p = p.copy()
    idx = np.where(mask)[0]
    nb = [nbr[i] for i in idx]
    for _ in range(iterations):
        p[idx] += 0.5 * (np.array([p[n].mean(0) for n in nb]) - p[idx])
    return p


def gaussian(p, dst, src, sigma):
    """Area-weighted Gaussian over 3D distance. Unlike a graph Laplacian it also
    flattens dense patches (nipples, toes) instead of leaving cones."""
    fa = 0.5 * np.linalg.norm(np.cross(p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]]), axis=1)
    area = np.zeros(len(p))
    for k in range(3):
        np.add.at(area, tri[:, k], fa / 3)
    out = p.copy()
    d_, s_ = np.where(dst)[0], np.where(src)[0]
    for c in range(0, len(d_), 500):
        dd = d_[c:c + 500]
        w = np.exp(-((p[dd, None, :] - p[None, s_, :]) ** 2).sum(-1) / (2 * sigma * sigma)) * area[s_][None, :]
        out[dd] = (w @ p[s_]) / w.sum(1, keepdims=True)
    return out


def hang(p, idx, A, B, k, start):
    """Cloth hanging from its widest point: around the A->B axis, per angle,
    the radius never shrinks faster than k per metre going down."""
    d = (B - A) / np.linalg.norm(B - A)
    e1 = np.array([0, 0, 1.0]) - d * d[2]
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(d, e1)
    v = p[idx] - A
    t = v @ d
    rad = v - t[:, None] * d
    r = np.linalg.norm(rad, axis=1) + 1e-9
    nb = 48
    th = np.clip(((np.arctan2(rad @ e2, rad @ e1) + np.pi) / (2 * np.pi) * nb).astype(int), 0, nb - 1)
    ts = start(rad / r[:, None])
    ti = np.floor((t - t.min()) / 0.01).astype(int)
    R = np.full((nb, ti.max() + 1), -1.0)
    ok = t >= ts
    np.maximum.at(R, (th[ok], ti[ok]), r[ok])
    for j in range(1, R.shape[1]):
        R[:, j] = np.maximum(R[:, j], R[:, j - 1] - k * 0.01)
    R = 0.25 * np.roll(R, 1, 0) + 0.5 * R + 0.25 * np.roll(R, -1, 0)
    w = np.clip((t - ts) / 0.03, 0, 1) * ok
    out = p.copy()
    out[idx] = A + t[:, None] * d + rad / r[:, None] * (r + w * np.maximum(R[th, ti] - r, 0))[:, None]
    return out


def clearance(p, idx, A, d, gap):
    """Push vertices out from the A+t*d axis to at least the body radius + gap."""
    def radial(q):
        v = q[idx] - A
        v = v - (v @ d)[:, None] * d
        return v, np.linalg.norm(v, axis=1) + 1e-9
    v1, r1 = radial(p)
    _, r0 = radial(pos)
    p[idx] += v1 / r1[:, None] * np.maximum(r0 + gap - r1, 0)[:, None]


# --- kit regions on the body -------------------------------------------------
SHIRT_HEM, SHORTS_TOP = 0.97, 1.0
neckline = neck + 0.012 - 0.028 * np.clip(z / 0.07, 0, 1)
sleeve_end = shoulder - 0.16
shirt = ~lower_arm & (y > SHIRT_HEM) & (y < neckline) & (~arm_set | (y > sleeve_end))
shorts_hem = P[4][1] + 0.12
shorts = np.isin(dom, [0, 1, 3, 9]) & (y > shorts_hem) & (y < SHORTS_TOP)
torso = shirt & ~arm_set
band = torso & (y > 1.15) & (y < 1.42)
chest_y = y[band][np.argmax(z[band])]
mid_z = lambda m: 0.5 * (z[m].max() + z[m].min())
chest_z = mid_z(torso & (np.abs(y - chest_y) < 0.01))
crotch_y = y[shorts & (np.abs(x) < 0.015)].min()
down = np.array([0, -1.0, 0])


def shirt_shape(p):
    A = np.array([0, chest_y, chest_z])
    p = hang(p, np.where(torso & (p[:, 1] < chest_y + 0.05))[0], A, A + down, 0.12, lambda r: 0.0)
    for a, b in ((6, 7), (12, 13)):
        idx = np.where(shirt & arm_set & (np.sign(p[:, 0]) == np.sign(P[a][0])))[0]
        p = hang(p, idx, P[a], P[b], 0.0, lambda r: 0.03)
    p = smooth(p, shirt, 20)
    idx = np.where(torso & (y < chest_y))[0]
    v = p[idx] - A
    v[:, 1] = 0
    r1 = np.linalg.norm(v, axis=1) + 1e-9
    v0 = pos[idx] - A
    v0[:, 1] = 0
    r0 = np.linalg.norm(v0, axis=1)
    rn = r1 + np.clip((1.15 - y[idx]) / 0.08, 0, 1) * np.maximum(r0 + 0.012 - r1, 0)  # clear of the hips
    p[idx, 0] = A[0] + v[:, 0] / r1 * rn
    p[idx, 2] = A[2] + v[:, 2] / r1 * rn
    for a, b in ((6, 7), (12, 13)):
        idx = np.where(shirt & arm_set & (np.sign(x) == np.sign(P[a][0])))[0]
        clearance(p, idx, P[a], (P[b] - P[a]) / np.linalg.norm(P[b] - P[a]), 0.008)
    return p


def shorts_shape(p):
    for a, b in ((3, 4), (9, 10)):
        side = np.sign(P[a][0])
        idx = np.where(shorts & (p[:, 1] < 0.92) & (np.sign(p[:, 0]) == side))[0]
        inward = np.array([-side, 0, 0])
        tc = P[a][1] - crotch_y
        p = hang(p, idx, P[a], P[b], -0.2, lambda r: np.where(r @ inward > 0.3, tc + 0.01, 0.05))
        p[idx, 0] = side * np.maximum(side * p[idx, 0], 0.004)
        # Close the crotch: the inner edges meet at the midline down to a short notch above the hem.
        r = p[idx] - P[a]
        r[:, 1] = 0
        r /= np.linalg.norm(r, axis=1, keepdims=True) + 1e-9
        inner_w = np.clip((r @ inward) / 0.7, 0, 1) ** 1.5
        yi = p[idx, 1]
        rows = np.round(yi / 0.01).astype(int)
        innermost = {}
        for row, xv in zip(rows, side * p[idx, 0]):
            innermost[row] = min(innermost.get(row, 9), xv)
        xin = np.array([innermost[row] for row in rows])
        goal = 0.005 + np.maximum(shorts_hem + 0.06 - yi, 0) * 0.4
        p[idx, 0] -= side * inner_w * np.maximum(xin - goal, 0) * np.clip((P[a][1] - 0.02 - yi) / 0.05, 0, 1)
    return smooth(p, shorts, 10)


def shell(mask, offset, cut, flatten, shape, tuck=None):
    keep = mask[tri].all(1)
    p = smooth(pos, mask, 30)
    if flatten is not None:
        p = gaussian(p, mask & flatten, mask | ((y > 0.8) & ~lower_arm & ~arm_set), 0.03)
    if tuck is not None:
        p = smooth_shrink(p, mask & tuck, 30)
    p = shape(p)
    p = p + normals(p, tri) * offset[:, None]
    edge = np.zeros(len(pos), bool)
    for a, b in ((0, 1), (1, 2), (2, 0)):
        e = mask[tri[:, a]] & ~mask[tri[:, b]]
        edge[tri[e, a]] = True
    ei = np.where(edge)[0]
    p[ei, 1] = cut(ei)
    for _ in range(3):  # straighten the opening
        for i in ei:
            q = [j for j in nbrs[i] if edge[j]]
            if len(q) == 2:
                p[i, [0, 2]] = 0.5 * p[i, [0, 2]] + 0.25 * (p[q[0], [0, 2]] + p[q[1], [0, 2]])
    return p, tri[keep], uv[keep]


shirt_pos, shirt_tri, shirt_uv = shell(
    shirt, np.where(arm_set, 0.006, 0.01),
    lambda i: np.where(y[i] > shoulder, neckline[i], np.where(arm_set[i], sleeve_end, SHIRT_HEM)),
    ~arm_set & (y > 0.9) & (y < neck - 0.03), shirt_shape)
shorts_pos, shorts_tri, shorts_uv = shell(
    shorts, np.full(len(pos), 0.006), lambda i: np.where(y[i] > 0.9, SHORTS_TOP, shorts_hem), None, shorts_shape,
    (np.abs(x) < 0.09) & (y < 1.0) & (y > 0.78))

# --- parts --------------------------------------------------------------------
PART = {"skin": 0, "shirt": 1, "shorts": 2, "socks": 3, "boots": 4, "eyes": 5, "brows": 6}
HAIR0 = 10
parts = []


def emit(name, part, p, W, t, u, morphs, detail):
    """One part: split vertices at UV seams, keep the 4 strongest weights.
    detail: (n, 4) values 0..1: trim distance (x 0.05 m), sleeve/hand, beard, scalp."""
    nrm = normals(p, t)
    key, verts, idx = {}, [], []
    for f in range(len(t)):
        for k in range(3):
            kk = (int(t[f, k]), round(float(u[f, k, 0]), 5), round(float(u[f, k, 1]), 5))
            if kk not in key:
                key[kk] = len(verts)
                verts.append(kk)
            idx.append(key[kk])
    vi = np.array([v[0] for v in verts])
    top = np.argsort(-W[vi], 1)[:, :4]
    tw = np.take_along_axis(W[vi], top, 1)
    tw /= tw.sum(1, keepdims=True)
    parts.append(dict(name=name, part=part, pos=p[vi] - [0, HIP, 0], nrm=nrm[vi], uv=np.array([v[1:] for v in verts]),
                      si=top, sw=tw, idx=np.array(idx, np.uint32), morphs={m: morphs[m][vi] for m in MORPHS},
                      detail=np.clip(detail[vi], 0, 1)))


def ring_distance(p, ring):
    if not len(ring):
        return np.full(len(p), 1.0)
    out = np.full(len(p), 9.0)
    for c in range(0, len(ring), 400):
        r = ring[c:c + 400]
        out = np.minimum(out, np.sqrt(((p[:, None, :] - p[None, r, :]) ** 2).sum(-1)).min(1))
    return out


def garment(name, p, t, u, opening, lip=0.005):
    """A kit shell with a thin lip turned in at every opening."""
    n = len(pos)
    W, mo = Wm, delta
    detail = np.zeros((n, 4))
    detail[:, 0] = opening(p) / 0.05
    detail[:, 1] = Wm[:, [6, 7, 12, 13]].sum(1) > 0.5
    edges = set()
    for a, b in ((0, 1), (1, 2), (2, 0)):
        edges.update(zip(t[:, a].tolist(), t[:, b].tolist()))
    rim = [(i, j) for (i, j) in edges if (j, i) not in edges]
    inner = p - normals(p, t) * lip
    allp = np.concatenate([p, inner])
    uvof = {}
    for f in range(len(t)):
        for k in range(3):
            uvof[int(t[f, k])] = u[f, k]
    rt, ru = [], []
    for i, j in rim:
        rt += [[j, i, i + n], [j, i + n, j + n]]
        ru += [[uvof[j], uvof[i], uvof[i]], [uvof[j], uvof[i], uvof[j]]]
    emit(name, PART[name], allp, np.concatenate([W, W]), np.concatenate([t, np.array(rt, int).reshape(-1, 3)]),
         np.concatenate([u, np.array(ru).reshape(-1, 3, 2)]), {m: np.concatenate([v, v]) for m, v in mo.items()},
         np.concatenate([detail, detail]))


shirt_open = boundary(shirt_tri)
neck_ring = shirt_open[shirt_pos[shirt_open, 1] > shoulder]
arm_w = Wm[:, [6, 7, 12, 13]].sum(1)
cuffs = shirt_open[(arm_w[shirt_open] > 0.5) & (shirt_pos[shirt_open, 1] < shoulder)]
garment("shirt", shirt_pos, shirt_tri, shirt_uv,
        lambda p: np.minimum(ring_distance(p, neck_ring), np.where(arm_w > 0.35, ring_distance(p, cuffs), 1)))
garment("shorts", shorts_pos, shorts_tri, shorts_uv, lambda p: np.ones(len(p)))

# Skin: the body minus what the kit, socks and boots hide.
cover = shirt | shorts
inner = cover.copy()
for _ in range(2):
    nb = inner.copy()
    for a, b in ((0, 1), (1, 2), (2, 0)):
        e = inner[tri[:, a]] & ~inner[tri[:, b]]
        nb[tri[e, a]] = False
    inner = nb
visible = ~inner[tri].all(1)
sock_top = P[4][1] - 0.07
BOOT_TOP = 0.088
legs = np.isin(dom, [4, 5, 10, 11, 20, 21])
sock_faces = (legs & (y < sock_top))[tri].all(1) & ~(y < BOOT_TOP - 0.01)[tri].all(1)
visible &= ~(legs & (y < sock_top))[tri].all(1)

# Face masks for beards and close-cut hair, from landmarks on the head.
head = np.isin(dom, [2, 15]) & (y > neck)
nose = np.argmax(np.where(head, z, -9))
brows_o = objs["base"]["eyebrows/eyebrow001"]
brow_y = load(brows_o, J0)[0][:, 1].mean()
nose_y, front_z = y[nose], z[nose]
mouth = np.array([0, nose_y - 0.032, front_z - 0.012])
beard = (head & (z > front_z - 0.115) & (y < nose_y - 0.004)).astype(float)
beard *= np.clip((np.linalg.norm(pos - mouth, axis=1) - 0.016) / 0.008, 0, 1)  # lips stay bare
beard *= np.clip((z - (front_z - 0.115)) / 0.02, 0, 1)
hairline = brow_y + 0.03 - 0.085 * np.clip((front_z - 0.03 - z) / 0.12, 0, 1)
scalp = head & (y > hairline)
skin_detail = np.zeros((len(pos), 4))
skin_detail[:, 0] = 1
skin_detail[:, 1] = Wm[:, [8, 14]].sum(1)  # hands: goalkeeper gloves
skin_detail[:, 2] = beard
skin_detail[:, 3] = scalp * np.clip((y - hairline) / 0.012, 0, 1)
emit("skin", PART["skin"], pos, Wm, tri[visible], uv[visible], delta, skin_detail)

# Socks: the leg surface below the knee, with a straight top edge.
sock_pos = pos + vn * 0.004
st = tri[sock_faces]
top_edge = boundary(st)
top_edge = top_edge[y[top_edge] > 0.2]
sock_pos[top_edge, 1] = sock_top + 0.006
sock_detail = np.zeros((len(pos), 4))
sock_detail[:, 0] = np.clip(sock_top - y, 0, None) * 0.5 / 0.05
emit("socks", PART["socks"], sock_pos, Wm, st, uv[sock_faces], delta, sock_detail)

# Boots: lofted from the foot outline (slices along the foot), flat sole, low collar.
bv, bw, bd, bt = [], [], [], []
for fb, tb in ((5, 20), (11, 21)):
    side = np.sign(P[fb][0])
    q = pos[legs & (y < BOOT_TOP) & (np.sign(x) == side)]
    pad, NS, NA = 0.006, 26, 20
    z0, z1 = q[:, 2].min() - pad, q[:, 2].max() + pad
    zs = np.linspace(z0, z1, NS)
    half, height, xc = np.zeros(NS), np.zeros(NS), np.zeros(NS)
    for k, zz in enumerate(zs):
        m = np.abs(q[:, 2] - zz) < (z1 - z0) / NS
        if m.any():
            xc[k] = 0.5 * (q[m, 0].max() + q[m, 0].min())
            half[k] = 0.5 * (q[m, 0].max() - q[m, 0].min())
            height[k] = min(q[m, 1].max(), BOOT_TOP)
    for arr in (half, height, xc):
        for _ in range(2):
            arr[1:-1] = 0.25 * arr[:-2] + 0.5 * arr[1:-1] + 0.25 * arr[2:]
    u_ = (zs - z0) / (z1 - z0)
    ends = np.sqrt(np.clip(1 - np.clip((np.abs(u_ - 0.5) - 0.38) / 0.12, 0, 1) ** 2, 0.05, 1))
    half = (half + pad) * ends
    height = np.maximum(height + pad * 0.5, 0.03) * np.where(u_ > 0.5, 0.6 + 0.4 * ends, 1)
    first = len(bv)
    for k in range(NS):
        for j in range(NA):
            a = 2 * np.pi * j / NA
            c, sn = np.cos(a), np.sin(a)
            yy = height[k] * 0.5 * (1 + np.sign(sn) * abs(sn) ** (0.35 if sn < 0 else 0.9))
            bv.append([xc[k] + half[k] * np.sign(c) * abs(c) ** 0.7, yy, zs[k]])
            w = np.zeros(23)
            toe = np.clip((zs[k] - P[tb][2]) / 0.03 + 0.5, 0, 1)
            w[fb], w[tb] = 1 - toe, toe
            bw.append(w)
            bd.append([0.0 if yy < 0.016 else 1.0, 0, 0, 0])
    for k in range(NS - 1):
        for j in range(NA):
            a0, a1 = first + k * NA + j, first + k * NA + (j + 1) % NA
            bt += [[a1, a1 + NA, a0], [a1 + NA, a0 + NA, a0]]
    for k, outward in ((0, 1), (NS - 1, -1)):
        c = len(bv)
        ring = [first + k * NA + j for j in range(NA)]
        bv.append(np.mean([bv[r] for r in ring], 0))
        bw.append(bw[ring[0]])
        bd.append([1.0, 0, 0, 0])
        for j in range(NA):
            r0, r1 = ring[j], ring[(j + 1) % NA]
            bt.append([r1, r0, c] if outward > 0 else [r0, r1, c])
bv = np.array(bv)
zero = np.zeros_like(bv)
emit("boots", PART["boots"], bv, np.array(bw), np.array(bt), np.zeros((len(bt), 3, 2)), {m: zero for m in MORPHS}, np.array(bd))

# --- head assets: eyes, brows, hair styles ------------------------------------
def nearest(q, ref):
    out = np.empty(len(q), int)
    rr = (ref ** 2).sum(1)
    for c in range(0, len(q), 2000):
        out[c:c + 2000] = (rr[None, :] - 2 * q[c:c + 2000] @ ref.T).argmin(1)
    return out


head_verts = np.where(np.isin(dom, [2, 15, 17]))[0]


def from_body(p):
    """Morphs for head assets: they move with the closest point of the head."""
    near = head_verts[nearest(p, pos[head_verts])]
    return {m: delta[m][near] for m in MORPHS}
atlas_slots = []


def asset(name, part, key):
    o = objs["base"][key]
    p, W, t, u = load(o, J0)
    if part >= HAIR0:  # hair rides the hair bone, which follows the head
        W = np.zeros_like(W)
        W[:, 15] = 1
    slot = len(atlas_slots)
    atlas_slots.append(o["textures"][0])
    col, row = slot % 4, slot // 4
    u = np.stack([(col + np.clip(u[..., 0], 0, 1) * 0.996 + 0.002) / 4, 1 - (row + 1 - (np.clip(u[..., 1], 0, 1) * 0.996 + 0.002)) / 4], -1)
    emit(name, part, p, W, t, u, from_body(p), np.zeros((len(p), 4)))


asset("eyes", PART["eyes"], "eyes/low-poly")
asset("brows", PART["brows"], "eyebrows/eyebrow001")
hair_names = [k.split("/")[1] for k in objs["base"] if k.startswith("hair/")]
for i, h in enumerate(hair_names):
    asset("hair:" + h, HAIR0 + i, "hair/" + h)

# --- textures -----------------------------------------------------------------
atlas = Image.new("RGBA", (2048, 2048), (0, 0, 0, 0))
feature_lum = []  # mean brightness of the opaque texels, so hair can be recoloured
for slot, path in enumerate(atlas_slots):
    im = Image.open(path).convert("RGBA").resize((512, 512), Image.LANCZOS)
    a = np.asarray(im).reshape(-1, 4) / 255.0
    solid = a[:, 3] > 0.5
    feature_lum.append(round(float((a[solid, :3] @ [0.3, 0.59, 0.11]).mean()), 4))
    atlas.paste(im, ((slot % 4) * 512, (slot // 4) * 512))
atlas.save(os.path.join(DST, "features.webp"), quality=88, method=6)
skins = []
for name in ("young_caucasian_male", "middleage_caucasian_male", "young_asian_male", "middleage_asian_male", "young_african_male", "middleage_african_male"):
    mhmat = open(os.path.join(SKINS, name, name + ".mhmat")).read()
    path = os.path.join(SKINS, name, re.search(r"^diffuseTexture\s+(\S+)", mhmat, re.M).group(1).split("/")[-1])
    im = Image.open(path).convert("RGB").resize((1024, 1024), Image.LANCZOS)
    # Mean linear colour of the skin the body uses (texels under visible skin
    # faces): the shader tints the texture by player colour / this mean.
    a = np.asarray(im).astype(np.float64) / 255.0
    a = np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
    st = np.clip((uv[visible].reshape(-1, 2) * [1023, 1023]).astype(int), 0, 1023)
    texels = a[1023 - st[:, 1], st[:, 0]]
    mean = texels.mean(0)
    skins.append((float(mean @ [0.3, 0.59, 0.11]), name, im, [round(float(c), 4) for c in mean]))
skins.sort(key=lambda q: -q[0])  # light to dark, like SKIN_TONES
for i, (_, name, im, _) in enumerate(skins):
    im.save(os.path.join(DST, f"skin{i}.webp"), quality=86, method=6)

# --- detail levels (meshoptimizer) --------------------------------------------
LEVELS = [1.0, 0.5, 0.25, 0.1]
lod_in = os.path.join(WORK, "lod_in.json")
json.dump([dict(name=q["name"], positions=q["pos"].ravel().round(5).tolist(), indices=q["idx"].tolist(),
                ratios=[r if (q["part"] not in (5, 6) or k < 3) else 0 for k, r in enumerate(LEVELS)],
                lock=q["part"] in (1, 2, 3, 0)) for q in parts], open(lod_in, "w"))
node_dir = os.path.join(WORK, "node")
if not os.path.isdir(os.path.join(node_dir, "node_modules", "meshoptimizer")):
    subprocess.run(["npm", "install", "--silent", "--prefix", node_dir, "meshoptimizer@1.3.0"], check=True)
subprocess.run(["node", os.path.join(HERE, "lod.mjs"), node_dir, lod_in, os.path.join(WORK, "lod_out.json")], check=True)
lods = json.load(open(os.path.join(WORK, "lod_out.json")))

# --- binary -------------------------------------------------------------------
blob = bytearray()


def put(arr):
    while len(blob) % 4:
        blob.append(0)
    at = len(blob)
    blob.extend(np.ascontiguousarray(arr).tobytes())
    return at


cat = lambda k: np.concatenate([q[k] for q in parts])


def byte_weights(w):
    """Skin weights as bytes summing to exactly 255. Players stand tens of
    metres from the origin, so a sum of 1.004 would shift a vertex by 20 cm."""
    b = np.round(w * 255).astype(np.int32)
    top = b.argmax(1)
    b[np.arange(len(b)), top] += 255 - b.sum(1)
    return b.astype(np.uint8)

count = sum(len(q["pos"]) for q in parts)
starts = np.cumsum([0] + [len(q["pos"]) for q in parts])
part_ids = np.concatenate([np.full(len(q["pos"]), q["part"]) for q in parts]).astype(np.uint8)
MORPH_STEP = 1e-5
meta = dict(
    config=config, arms=ARMS, count=count, hairStyles=hair_names, morphStep=MORPH_STEP,
    skins=[q[3] for q in skins], features=feature_lum,
    # Pelvis-relative landmarks for the face shader: mouth centre and the front of the face.
    face=[round(float(v), 4) for v in (mouth[1] - HIP, front_z, nose_y - HIP)],
    height=round(float(pos[:, 1].max() - HIP), 4),
    position=put(cat("pos").astype(np.float32)),
    normal=put(np.round(cat("nrm") * 127).astype(np.int8)),
    uv=put(cat("uv").astype(np.float32)),
    skinIndex=put(cat("si").astype(np.uint8)),
    skinWeight=put(byte_weights(cat("sw"))),
    part=put(part_ids),
    detail=put(np.round(cat("detail") * 255).astype(np.uint8)),
    morphs=[dict(name=m, offset=put(np.round(np.concatenate([q["morphs"][m] for q in parts]) / MORPH_STEP).clip(-32767, 32767).astype(np.int16))) for m in MORPHS],
    levels=[],
)
for level in range(len(LEVELS)):
    idx = np.concatenate([np.array(lods[i][level], np.uint32) + starts[i] for i in range(len(parts))]).astype(np.uint32)
    meta["levels"].append(dict(offset=put(idx), count=len(idx)))
open(os.path.join(DST, "athlete.bin"), "wb").write(blob)
json.dump(meta, open(os.path.join(DST, "athlete.json"), "w"))
for q in parts:
    print(f"{q['name']:16s} {len(q['pos']):6d} verts {len(q['idx']) // 3:6d} tris")
print("levels", [l["count"] // 3 for l in meta["levels"]], "bytes", len(blob), "skins", [q[1] for q in skins], "height", meta["height"])
