"""Fit a recording from the Carnegie Mellon library onto the match rig."""

import os
import urllib.request

import h5py
import numpy as np
from scipy.interpolate import CubicSpline
from scipy.signal import savgol_filter
from scipy.spatial.transform import Rotation as R
from scipy.spatial.transform import Slerp

# The library as cleaned up and shared by Google DeepMind for dm_control (see README.md).
SOURCE = "https://storage.googleapis.com/dm_control/cmu_2020_dfe3e9e0.h5"
LIBRARY = os.environ.get("MOTION_LIBRARY", "/tmp/fsw-motion/cmu_2020_dfe3e9e0.h5")

# The rig in athlete.json: parent and offset of each bone. X is the player's left, Y up, Z ahead.
# The arms have the lengths in "arms", which the game stretches them to.
RIG = [
    [-1, 0, 0, 0],
    [0, 0, 0.03, 0],
    [17, 0, 0.0986, 0.0351],
    [0, -0.1114, -0.018, 0],
    [3, 0, -0.435, 0],
    [4, 0, -0.435, 0],
    [18, -0.1762, -0.0299, -0.0041],
    [6, 0, -0.2853, 0],
    [7, 0, -0.2724, 0],
    [0, 0.1114, -0.018, 0],
    [9, 0, -0.435, 0],
    [10, 0, -0.435, 0],
    [19, 0.1762, -0.0299, -0.0041],
    [12, 0, -0.2853, 0],
    [13, 0, -0.2724, 0],
    [2, 0, 0, 0],
    [1, 0, 0.165, 0],
    [16, 0, 0.3502, 0.0133],
    [16, -0.0233, 0.2738, 0.0245],
    [16, 0.0233, 0.2738, 0.0245],
    [5, 0, -0.0726, 0.1311],
    [11, 0, -0.0726, 0.1311],
    [2, 0, 0.064, -0.097],
]

BONES = [0, 1, 16, 17, 2, 18, 19, 6, 7, 8, 12, 13, 14, 3, 4, 5, 9, 10, 11, 20, 21]

PARENT = {b: RIG[b][0] for b in BONES}

MIRROR = {
    0: 0,
    1: 1,
    16: 16,
    17: 17,
    2: 2,
    18: 19,
    19: 18,
    6: 12,
    7: 13,
    8: 14,
    12: 6,
    13: 7,
    14: 8,
    3: 9,
    4: 10,
    5: 11,
    9: 3,
    10: 4,
    11: 5,
    20: 21,
    21: 20,
}

ORDER = [
    "lhipjoint",
    "lfemur",
    "ltibia",
    "lfoot",
    "ltoes",
    "rhipjoint",
    "rfemur",
    "rtibia",
    "rfoot",
    "rtoes",
    "lowerback",
    "upperback",
    "thorax",
    "lowerneck",
    "upperneck",
    "head",
    "_",
    "lclavicle",
    "lhumerus",
    "lradius",
    "lwrist",
    "lhand",
    "lfingers",
    "lthumb",
    "rclavicle",
    "rhumerus",
    "rradius",
    "rwrist",
    "rhand",
    "rfingers",
    "rthumb",
]


def q(w, x, y, z):
    return R.from_quat([x, y, z, w])


I = R.identity()


def rest():
    lf, rf = q(0.984808, 0, 0, 0.173648), q(0.984808, 0, 0, -0.173648)
    foot = q(0.70710678, -0.70710678, 0, 0)
    lh, rh = q(0.183013, 0.683013, -0.683013, 0.183013), q(0.183013, 0.683013, 0.683013, -0.183013)
    lw, rw = q(-0.5, 0, 0.866025, 0), q(-0.5, 0, -0.866025, 0)
    r = {
        "root": I,
        "lowerback": I,
        "upperback": I,
        "thorax": I,
        "lowerneck": I,
        "upperneck": I,
        "head": I,
        "lclavicle": I,
        "rclavicle": I,
        "lfemur": lf,
        "ltibia": lf,
        "lfoot": lf * foot,
        "ltoes": lf * foot,
        "rfemur": rf,
        "rtibia": rf,
        "rfoot": rf * foot,
        "rtoes": rf * foot,
        "lhumerus": lh,
        "lradius": lh,
        "lwrist": lh * lw,
        "lhand": lh * lw,
        "rhumerus": rh,
        "rradius": rh,
        "rwrist": rh * rw,
        "rhand": rh * rw,
    }
    return r


REST = rest()


def frame(down, hinge):
    """Rotation taking (-Y, +X) to the given bone direction and hinge."""
    d = down / np.linalg.norm(down)
    x = hinge - d * np.dot(hinge, d)
    x /= np.linalg.norm(x)
    y = -d
    z = np.cross(x, y)
    return R.from_matrix(np.stack([x, y, z], 1))


def align():
    a = {}
    for s in "lr":
        d = REST[s + "femur"].apply([0, -1, 0])
        a[s + "leg"] = frame(d, REST[s + "femur"].apply([1, 0, 0]))
        # Arm: hinge about their local X, bending the forearm towards the front.
        d = REST[s + "humerus"].apply([0, -1, 0])
        h = REST[s + "humerus"].apply([1, 0, 0])
        a[s + "arm"] = frame(d, h)
        a[s + "hum_x"] = h
    return a


ALIGN = align()

Z2Y = R.from_euler("x", -90, degrees=True)

FILE = None


def raw(name):
    global FILE
    if FILE is None:
        if not os.path.exists(LIBRARY):
            os.makedirs(os.path.dirname(LIBRARY), exist_ok=True)
            urllib.request.urlretrieve(SOURCE, LIBRARY + ".part")
            os.replace(LIBRARY + ".part", LIBRARY)
        FILE = h5py.File(LIBRARY)
    w = FILE["CMU_" + name]["walkers/walker_0"]
    pos = w["body_positions"][:].T.reshape(-1, 31, 3)
    quat = w["body_quaternions"][:].T.reshape(-1, 31, 4)
    rq = w["quaternion"][:].T
    rp = w["position"][:].T
    return pos, quat, rp, rq


LEG = 0.87

THEIRS = (0.404945 + 0.415693) * 1.2

K = LEG / THEIRS

SOLE = 0.067  # ankle joint above the grass in a flat boot: 79 mm to the studs, which press 12 mm into the turf

FOOT = R.from_euler("x", 90, degrees=True)  # our foot frame (toes along +Z) inside theirs (toes along -Y)

ARM = R.from_euler("y", 180, degrees=True)


class Take:
    """World rotations per bone (n x 21 quaternions), the pelvis in metres, frames per second."""

    def __init__(s, rot, pos, fps):
        s.rot, s.pos, s.fps = rot, pos, fps

    def __len__(s):
        return len(s.pos)

    def bone(s, b):
        return R.from_quat(s.rot[:, BONES.index(b)])

    def set(s, b, r):
        s.rot[:, BONES.index(b)] = r.as_quat()

    def copy(s):
        return Take(s.rot.copy(), s.pos.copy(), s.fps)

    def cut(s, a, b):
        i, j = round(a * s.fps), round(b * s.fps)
        return Take(s.rot[i : j + 1].copy(), s.pos[i : j + 1].copy(), s.fps)

    def turn(s, yaw, about=None):
        r = R.from_euler("y", yaw)
        o = s.pos[0] * [1, 0, 1] if about is None else about
        t = s.copy()
        t.pos = r.apply(s.pos - o) + o
        for k in range(len(BONES)):
            t.rot[:, k] = (r * R.from_quat(s.rot[:, k])).as_quat()
        return t

    def mirror(s):
        t = s.copy()
        t.pos[:, 0] *= -1
        for b in BONES:
            v = s.rot[:, BONES.index(MIRROR[b])].copy()
            v[:, 1] *= -1
            v[:, 2] *= -1
            t.rot[:, BONES.index(b)] = v
        return t

    def resample(s, times, fps=None):
        """Sample at the given seconds."""
        times = np.clip(times, 0, (len(s) - 1) / s.fps)
        base = np.arange(len(s)) / s.fps
        pos = CubicSpline(base, s.pos)(times) if len(s) > 3 else np.stack([np.interp(times, base, s.pos[:, k]) for k in range(3)], 1)
        rot = np.stack([Slerp(base, R.from_quat(s.rot[:, k]))(times).as_quat() for k in range(len(BONES))], 1)
        return Take(rot, pos, fps or s.fps)

    def world(s):
        """Joint positions by forward kinematics, n x 23 x 3."""
        P = np.zeros((len(s), 23, 3))
        P[:, 0] = s.pos
        for b in BONES[1:]:
            par = PARENT[b]
            P[:, b] = P[:, par] + s.bone(par).apply(RIG[b][1:])
        return P

    def local(s):
        out = np.zeros_like(s.rot)
        for k, b in enumerate(BONES):
            r = s.bone(b)
            if b:
                r = s.bone(PARENT[b]).inv() * r
            out[:, k] = r.as_quat()
        return out


def smooth(rot, w=5):
    if w < 3 or len(rot) < w:
        return rot
    out = rot.copy()
    for i in range(1, len(out)):
        f = np.sum(out[i] * out[i - 1], -1) < 0
        out[i][f] *= -1
    out = savgol_filter(out, w, 2, axis=0, mode="interp")
    return out / np.linalg.norm(out, axis=-1, keepdims=True)


def load(name, fps=60, head=0.0, window=5, foot=0.0):
    pos, quat, rp, rq = raw(name)
    n = len(pos)
    W = {k: Z2Y * R.from_quat(quat[:, i][:, [1, 2, 3, 0]]) for i, k in enumerate(ORDER) if k != "_"}
    root = Z2Y * R.from_quat(rq[:, [1, 2, 3, 0]])
    mix = lambda a, b, t: a * R.from_rotvec((a.inv() * b).as_rotvec() * t)
    rot = np.zeros((n, len(BONES), 4))

    def put(b, r):
        rot[:, BONES.index(b)] = r.as_quat()

    put(0, root)
    put(1, mix(W["lowerback"], W["upperback"], 0.4))
    put(16, mix(W["upperback"], W["thorax"], 0.7))
    put(17, mix(W["lowerneck"], W["upperneck"], 0.5))
    put(2, W["head"] * R.from_euler("x", head))
    for s, c, arm, leg, toe in (("l", 19, (12, 13, 14), (9, 10, 11), 21), ("r", 18, (6, 7, 8), (3, 4, 5), 20)):
        put(c, W[s + "clavicle"])
        hum, rad = W[s + "humerus"] * ARM, W[s + "radius"] * ARM
        put(arm[0], hum)
        put(arm[1], rad)
        put(arm[2], rad)
        put(leg[0], W[s + "femur"])
        put(leg[1], W[s + "tibia"])
        f = W[s + "foot"] * FOOT * R.from_euler("x", foot)
        put(leg[2], f)
        put(toe, W[s + "toes"] * FOOT * R.from_euler("x", foot))
    rot = smooth(rot, window)
    P = Z2Y.apply(pos.reshape(-1, 3)).reshape(n, 31, 3)
    hip = (P[:, 1] + P[:, 6]) / 2
    ankle = np.minimum(P[:, 3, 1], P[:, 8, 1])
    z0 = np.percentile(ankle, 3)
    r0 = R.from_quat(rot[:, 0])
    p = hip * K
    p[:, 1] = (hip[:, 1] - z0) * K + SOLE
    p += r0.apply([0, 0.018, 0])
    p = savgol_filter(p, 5, 2, axis=0) if n >= 5 else p
    t = Take(rot, p, 1 / 0.03)
    return t.resample(np.arange(0, (n - 1) * 0.03 + 1e-9, 1 / fps), fps) if fps else t


def heading(t, i=0):
    f = t.bone(0)[i].apply([0, 0, 1])
    return np.arctan2(f[0], f[2])


# Points that can touch the grass: bone, offset, radius.
SKIN = [
    (2, (0, 0.06, 0.02), 0.1),
    (16, (0, 0.2, 0.1), 0.05),
    (16, (0, 0.15, -0.09), 0.045),
    (0, (0, 0, -0.09), 0.05),
    (0, (0, 0.02, 0.09), 0.04),
    (0, (0.12, -0.02, 0), 0.055),
    (0, (-0.12, -0.02, 0), 0.055),
    (6, (0, 0, 0), 0.068),
    (12, (0, 0, 0), 0.068),
    (7, (0, 0, 0), 0.045),
    (13, (0, 0, 0), 0.045),
    (8, (0, 0, 0), 0.035),
    (14, (0, 0, 0), 0.035),
    (8, (0, -0.13, 0), 0.018),
    (14, (0, -0.13, 0), 0.018),
    (4, (0, 0, 0.01), 0.058),
    (10, (0, 0, 0.01), 0.058),
    # The boot, less what the turf swallows: heel, ball of the foot, toes and their tip.
    (5, (0, -0.055, -0.045), 0.012),
    (11, (0, -0.055, -0.045), 0.012),
    (5, (0, -0.055, 0.12), 0.012),
    (11, (0, -0.055, 0.12), 0.012),
    (20, (0, 0.0176, 0.035), 0.012),
    (21, (0, 0.0176, 0.035), 0.012),
    (20, (0, 0.04, 0.075), 0.012),
    (21, (0, 0.04, 0.075), 0.012),
]


def lows(t):
    P = t.world()
    return np.stack([(P[:, b] + t.bone(b).apply(o))[:, 1] - r for b, o, r in SKIN], 1)
