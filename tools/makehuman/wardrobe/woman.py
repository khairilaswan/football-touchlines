# The match athlete as a woman: where each of his points goes, and how it turns.
#
#   python woman.py <work dir> <out.npz>
#
# Both bodies come from MakeHuman, which numbers their points alike. So every
# point of the athlete finds its place on the man's body, and moves as that
# place does from his body to hers. Eyes and teeth keep their shape.
import json
import os
import sys

import numpy as np
import bpy  # noqa: F401  (brings mathutils along)
from mathutils.bvhtree import BVHTree
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from rig import Body, normals  # noqa: E402

ATHLETE = os.path.join(HERE, "../../../src/screens/career/live/three/maps/athlete/athlete")
WORK, OUT = sys.argv[1:3]
SKIN, SHIRT, BOOTS, EYES, BROWS, TEETH, TONGUE, LASHES, HAIR = 0, 1, 4, 5, 6, 7, 8, 9, 10

meta = json.load(open(ATHLETE + ".json"))
data = open(ATHLETE + ".bin", "rb").read()
n = meta["count"]
p = np.frombuffer(data, np.float32, n * 3, meta["position"]).reshape(-1, 3).astype(float)
normal = np.frombuffer(data, np.int8, n * 3, meta["normal"]).reshape(-1, 3) / 127
part = np.frombuffer(data, np.uint8, n, meta["part"])
detail = np.frombuffer(data, np.uint8, n * 4, meta["detail"]).reshape(-1, 4)
index = np.frombuffer(data, np.uint32, meta["levels"][0]["count"], meta["levels"][0]["offset"]).reshape(-1, 3)

man, woman = Body(WORK, "athlete"), Body(WORK, "woman")
move = woman.p - man.p
# The skull sits where his does, because the shaders look for eyes and lips at fixed places.
level = {}
for name, body in (("man", man), ("woman", woman)):
    near = body.p[(body.p[:, 1] > 0.55) & (np.abs(body.p[:, 0]) < 0.004)]
    level[name] = near[near[:, 2].argmax()]
print("tip of the nose", level)

faces_n = np.cross(man.p[man.t[:, 1]] - man.p[man.t[:, 0]], man.p[man.t[:, 2]] - man.p[man.t[:, 0]])
faces_n /= np.linalg.norm(faces_n, axis=1, keepdims=True).clip(1e-12)
tree = BVHTree.FromPolygons(man.p.tolist(), man.t.tolist())


def share(q, face):
    a, b, c = man.p[man.t[face]]
    m = np.array([b - a, c - a]).T
    uv = np.linalg.lstsq(m, q - a, rcond=None)[0].clip(0, 1)
    s = np.array([max(0, 1 - uv.sum()), *uv])
    return s / s.sum()


def follow(q, way):
    """How the place on the body moves that lies at q and faces the same way."""
    best, least = None, 9
    for at, _, face, far in tree.find_nearest_range(q.tolist(), 0.02) or []:
        cost = far + 0.012 * (1 - faces_n[face] @ way)
        if cost < least:
            best, least = face, cost
    if best is None:
        _, _, best, _ = tree.find_nearest(q.tolist())
    return share(q, best) @ move[man.t[best]]


out = np.zeros_like(p)
cloud = cKDTree(man.p)
for i in range(n):
    if part[i] == SKIN or part[i] in (BROWS, LASHES):
        out[i] = follow(p[i], normal[i])
# What lies off the skin takes the mean movement of the skin round it.
off = np.where((part >= HAIR) | ((part >= SHIRT) & (part <= BOOTS)))[0]
far, near = cloud.query(p[off], k=40)
w = np.exp(-((far / (far[:, :1] + 0.012)) ** 2))
out[off] = (w[:, :, None] * move[near]).sum(1) / w.sum(1, keepdims=True)


def rigid(points, ring):
    """Scale and shift, as the skin of the body in `ring` changes."""
    a, b = man.p[ring], woman.p[ring]
    size = np.sqrt(((b - b.mean(0)) ** 2).sum() / ((a - a.mean(0)) ** 2).sum())
    return (points - a.mean(0)) * size + b.mean(0) - points, size


for side in (-1, 1):
    eye = (part == EYES) & (p[:, 0] * side > 0)
    centre = (p[eye].min(0) + p[eye].max(0)) / 2
    ring = np.where(np.linalg.norm(man.p - centre, axis=1) < 0.0185)[0]
    out[eye], size = rigid(p[eye], ring)
    print("eye", centre.round(4), len(ring), "points, size", size.round(3), "moves", out[eye].mean(0).round(4))
mouth = (part == TEETH) | (part == TONGUE)
centre = np.array([0, meta["face"][0], meta["face"][1] - 0.02])
ring = np.where((np.abs(man.p - centre) < [0.03, 0.014, 0.03]).all(1))[0]
out[mouth], size = rigid(p[mouth], ring)
print("teeth", len(ring), "points, size", size.round(3))

# Smooth what the skin does between neighbours: his muscles are drawn finer than MakeHuman's.
_, same = np.unique(p.round(5), axis=0, return_inverse=True)
same = same.ravel()
edges = np.unique(np.sort(np.concatenate([index[:, [0, 1]], index[:, [1, 2]], index[:, [2, 0]]]), 1), axis=0)
edges = edges[(part[edges[:, 0]] == SKIN) & (part[edges[:, 1]] == SKIN)]
total = np.zeros((same.max() + 1, 3))
count = np.bincount(same)[:, None]
np.add.at(total, same, out)
value = total / count
e = np.unique(np.sort(same[edges], 1), axis=0)
degree = np.bincount(e.ravel(), minlength=len(value))[:, None].clip(1)
lone = np.bincount(e.ravel(), minlength=len(value)) == 0
for _ in range(3):
    mean = np.zeros_like(value)
    np.add.at(mean, e[:, 0], value[e[:, 1]])
    np.add.at(mean, e[:, 1], value[e[:, 0]])
    value[~lone] += 0.5 * (mean / degree - value)[~lone]
skinned = part == SKIN
out[skinned] = value[same][skinned]

# Turn each normal as the surface round it turns.
q = p + out
weld = same[index]
first = np.zeros((same.max() + 1, 3))
second = first.copy()
first[same], second[same] = p, q
n0, n1 = normals(first, weld)[same], normals(second, weld)[same]
axis = np.cross(n0, n1)
c = (n0 * n1).sum(1, keepdims=True).clip(-0.9, 1)
turned = normal + np.cross(axis, normal) + np.cross(axis, np.cross(axis, normal)) / (1 + c)
turned /= np.linalg.norm(turned, axis=1, keepdims=True).clip(1e-9)
turned[part == EYES] = normal[part == EYES]

mouth_y, front, nose = meta["face"]
skull = q[(part == SKIN)][:, 1].max()
np.savez_compressed(OUT, move=out, normal=turned, part=part, config=np.array(woman.config()), height=skull, joints=woman.joints)
print("height", skull.round(4), "largest move", np.abs(out).max().round(3))
