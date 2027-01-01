# The bodies of the people in clothes, on the rig of the match athlete.
#
# Blender's builds (../build.py) hold a MakeHuman body with its own joints.
# `Body` puts one on our 23 bones, as ../fit.py does for the athlete, but with
# the shoulders, arms and neck where that body has them. `pose` moves it.
import json
import os

import numpy as np

HIP = 0.967  # height of the pelvis in the bind pose
HEAD = 0.6437  # from there to the joint under the skull: the shaders know where eyes and lips are
LEG = 0.435  # length of a thigh and of a shin: the gait and the feet are tuned to it
PARENTS = [-1, 0, 17, 0, 3, 4, 18, 6, 7, 0, 9, 10, 19, 12, 13, 2, 1, 16, 16, 16, 5, 11, 2]
# thigh, shin, foot, arm, forearm, hand, collar bone, toes
SIDES = {"r": (3, 4, 5, 6, 7, 8, 18, 20), "l": (9, 10, 11, 12, 13, 14, 19, 21)}
TRUNK = {"Root": 0, "pelvis": 0, "spine_01": 1, "spine_02": 1, "spine_03": 16, "neck_01": 17, "head": 2}
LIMBS = {"thigh": 0, "calf": 1, "foot": 2, "upperarm": 3, "lowerarm": 4, "hand": 5, "clavicle": 6, "ball": 7}


def split(name):
    side = name[-1] if name[-2:] in ("_r", "_l") else None
    return (name[:-2] if side else name), side


def bone(name):
    """Our bone for one of MakeHuman's."""
    base, side = split(name)
    if base in TRUNK:
        return TRUNK[base]
    return SIDES[side][LIMBS.get(base, 5)]  # fingers go with the hand


def corners(base):
    return np.load(base + "_corner_v.npy").reshape(-1, 3)


class Body:
    """`p` places around the pelvis in the bind pose, `w` weights, `t` triangles, `joints` of the rig."""

    def __init__(self, work, name):
        data = json.load(open(os.path.join(work, name + ".json")))
        body = next(o for o in data["objects"] if o["name"] == "body")
        turn = lambda v: np.array([v[0], v[2], -v[1]], float)
        joint = {k: turn(head) for k, (head, _) in data["joints"].items()}
        hips = (joint["thigh_r"][1] + joint["thigh_l"][1]) / 2
        self.scale = (HEAD + 0.018) / (joint["head"][1] - hips)
        shift = np.array([0, HIP - 0.018 - hips * self.scale, 0])
        at = {k: v * self.scale + shift for k, v in joint.items()}
        j = np.zeros((23, 3))
        j[0] = [0, HIP, 0]
        j[1] = [0, HIP + 0.03, 0]
        j[16] = [0, at["spine_03"][1], 0]
        j[17] = at["neck_01"]
        j[2] = j[15] = at["head"]
        j[22] = j[2] + [0, 0.064, -0.097]
        for side, (thigh, shin, foot, arm, fore, hand, collar, toes) in SIDES.items():
            j[thigh] = [at["thigh_" + side][0], HIP - 0.018, 0]
            j[shin] = j[thigh] - [0, LEG, 0]
            j[foot] = j[shin] - [0, LEG, 0]
            j[arm], j[fore], j[hand] = at["upperarm_" + side], at["lowerarm_" + side], at["hand_" + side]
            # At the breastbone, where a collarbone turns
            j[collar] = [0.16 * j[arm][0], j[arm][1] + 0.0174, j[arm][2] + 0.0004]
            h = at["foot_" + side]
            j[toes] = j[foot] + (at["ball_" + side] - h) * [1, j[foot][1] / (h[1] - shift[1]), 1]
        self.joints, self.ground = j, shift[1]

        raw = np.load(body["base"] + "_pos.npy").astype(float)
        raw = np.stack([raw[:, 0], raw[:, 2], -raw[:, 1]], 1) * self.scale + shift
        out, total, w = np.zeros_like(raw), np.zeros(len(raw)), np.zeros((len(raw), 23))
        for name, shares in body["weights"].items():
            i = np.array([int(k) for k in shares])
            share = np.array(list(shares.values()))
            out[i] += share[:, None] * self._place(name, at, raw[i])
            total[i] += share
            w[i, bone(name)] += share
        lone = total < 1e-6
        out[lone], w[lone, 2], total[lone] = raw[lone], 1, 1
        self.p = out / total[:, None] - [0, HIP, 0]
        self.w = w / w.sum(1, keepdims=True)
        self.t = corners(body["base"])
        self.joints = self.joints - [0, HIP, 0]

    def _place(self, name, at, p):
        base, side = split(name)
        j = self.joints
        if base in ("thigh", "calf"):
            k = SIDES[side][LIMBS[base]]
            h, end = at[name], at[("calf_" if base == "thigh" else "foot_") + side]
            return j[k] + (p - h) * [1, LEG / (h[1] - end[1]), 1]
        if base in ("foot", "ball"):
            h, foot = at["foot_" + side], j[SIDES[side][2]]
            return foot + (p - h) * [1, foot[1] / (h[1] - self.ground), 1]
        return p

    def config(self):
        return [[p, *(self.joints[i] - (self.joints[p] if p >= 0 else 0)).round(4).tolist()] for i, p in enumerate(PARENTS)]


def turn(x=0.0, y=0.0, z=0.0, order="XYZ"):
    """A rotation as three.js makes it from angles in this order."""
    cx, sx, cy, sy, cz, sz = np.cos(x), np.sin(x), np.cos(y), np.sin(y), np.cos(z), np.sin(z)
    m = {
        "X": np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]]),
        "Y": np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]),
        "Z": np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]]),
    }
    return m[order[0]] @ m[order[1]] @ m[order[2]]


def spread():
    """Arms out, so that no sleeve touches the body. Clothes are cut in this pose."""
    r = {}
    for e, (thigh, _, _, arm, *_) in ((-1, SIDES["r"]), (1, SIDES["l"])):
        r[arm] = turn(z=e * 0.95)
        r[thigh] = turn(z=e * 0.1)
    return r


def seated(share=1.0):
    """On a chair with the hands over the lap, as somebody sits who writes."""
    k = share
    r = {1: turn(x=0.1 * k), 16: turn(x=0.05 * k)}
    out = spread()
    for e, (thigh, shin, _, arm, fore, hand, collar, _) in ((-1, SIDES["r"]), (1, SIDES["l"])):
        r[thigh] = turn(x=-1.5 * k, z=e * (0.1 - 0.03 * k), order="ZXY")
        r[shin] = turn(x=1.45 * k)
        r[arm] = turn(x=-0.62 * k, z=e * (0.95 * (1 - k) ** 1.5 + 0.2 * k), order="ZXY")
        r[fore] = turn(x=-1.05 * k, y=-e * 0.42 * k, order="YXZ")
    return r if share > 0 else out


def matrices(joints, rotations):
    """Where each bone takes a point of the bind pose: turn and shift."""
    world = [None] * 23

    def of(i):
        if world[i] is None:
            own = rotations.get(i, np.eye(3))
            parent = PARENTS[i]
            if parent < 0:
                world[i] = (own, joints[i])
            else:
                r, p = of(parent)
                world[i] = (r @ own, p + r @ (joints[i] - joints[parent]))
        return world[i]

    out = np.zeros((23, 3, 4))
    for i in range(23):
        r, p = of(i)
        out[i, :, :3], out[i, :, 3] = r, p - r @ joints[i]
    return out


def skin(p, w, m):
    b = np.einsum("ij,jkl->ikl", w, m)
    return np.einsum("ikl,il->ik", b[:, :, :3], p) + b[:, :, 3]


def unskin(p, w, m):
    """The place in the bind pose that `skin` takes to `p`."""
    b = np.einsum("ij,jkl->ikl", w, m)
    return np.linalg.solve(b[:, :, :3], (p - b[:, :, 3])[:, :, None])[:, :, 0]


def normals(p, t):
    n = np.zeros_like(p)
    face = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    for k in range(3):
        np.add.at(n, t[:, k], face)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
