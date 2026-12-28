"""Fast running, built joint by joint.

The library has no upright runner above about 3.5 m/s: its quick takes are of
people who run crouched, and carrying them further on made every sprint a
lunge. These cycles take the trunk from a recorded run and set the legs and
arms from how people run at 5 and 8 m/s: the boot lands just ahead of the
hips, the hips stay high, and the leg behind folds up and comes through
instead of trailing.
"""

import numpy as np
from gaits import *
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import gaussian_filter1d

D = np.pi / 180
THIGH = SHIN = 0.435
BALL = np.array([0.131, 0.0726])  # the ball of the foot, ahead of the ankle and below it
FINE = 8  # samples worked out for each one kept


def cycle(keys, p):
    """Round curve through {phase: value} that closes on itself."""
    t = np.array(sorted(keys))
    v = np.array([keys[k] for k in t], float)
    return PchipInterpolator(np.concatenate([t - 1, t, t + 1]), np.tile(v, 3))(p % 1)


def leg(form, p):
    """One leg from its own landing: thigh from the vertical, bend of the knee, pitch of the boot (toes down), hips' height."""
    c, L = form["contact"], form["length"]
    hips = lambda x: form["hips"] - form["bounce"] * np.cos(4 * np.pi * (x - c / 2))
    x = np.linspace(0, c, 25)
    pitch = PchipInterpolator(np.array(sorted(form["roll"])) * c, [form["roll"][k] * D for k in sorted(form["roll"])])(x)
    # The ball of the foot stays on one spot of grass while the hips pass over it.
    ball = form["land"] - L * x
    sn, cs = np.sin(pitch), np.cos(pitch)
    az = ball + BALL[1] * sn - BALL[0] * cs
    ay = np.where(pitch > 0, SOLE - BALL[1] + BALL[1] * cs + BALL[0] * sn, SOLE * cs - 0.055 * sn)
    dy = hips(x) - 0.018 - ay
    r = np.minimum(np.hypot(az, dy), (THIGH + SHIN) * 0.997)
    knee = np.pi - np.arccos(np.clip((THIGH**2 + SHIN**2 - r * r) / (2 * THIGH * SHIN), -1, 1))
    thigh = np.arctan2(az, dy) + knee / 2
    tk, kk, pk = ({float(a): v for a, v in zip(x, y)} for y in (thigh, knee, pitch))
    for t, (a, b, d) in form["swing"].items():
        tk[t], kk[t], pk[t] = a * D, b * D, d * D
    return cycle(tk, p), cycle(kk, p), cycle(pk, p)


def runner(donor, form):
    n = N * FINE
    p = np.arange(n) / n
    t = donor.copy()
    wrapped = Take(np.concatenate([t.rot, t.rot[:1]]), np.concatenate([t.pos, t.pos[:1]]), N)
    for i in range(1, len(wrapped.rot)):
        f = np.sum(wrapped.rot[i] * wrapped.rot[i - 1], -1) < 0
        wrapped.rot[i][f] *= -1
    c = wrapped.resample(p, n)
    lo = c.local()
    w = {0: c.bone(0)}
    # Lean from the ankles, with the back long and the head up.
    e = w[0].as_euler("YXZ")
    e[:, 1] = form["tilt"] * D + 0.5 * (e[:, 1] - e[:, 1].mean())
    e[:, 0] *= form.get("yaw", 1)
    w[0] = R.from_euler("YXZ", e)
    for b in (1, 16, 17, 2, 18, 19):
        w[b] = w[PARENT[b]] * R.from_quat(lo[:, BONES.index(b)])
    lean = np.arcsin(np.clip(w[16].apply([0, 1, 0])[:, 2], -1, 1)).mean()
    fix = R.from_rotvec([(form["lean"] * D - lean) / 2, 0, 0])
    w[1] = w[0] * fix * R.from_quat(lo[:, BONES.index(1)])
    w[16] = w[1] * fix * R.from_quat(lo[:, BONES.index(16)])
    for b in (17, 2, 18, 19):
        w[b] = w[PARENT[b]] * R.from_quat(lo[:, BONES.index(b)])
    look = np.arcsin(np.clip(-w[2].apply([0, 0, 1])[:, 1], -1, 1)).mean()
    up = R.from_rotvec([-(look - 0.05) / 2, 0, 0])
    w[17] = w[16] * up * R.from_quat(lo[:, BONES.index(17)])
    w[2] = w[17] * up * R.from_quat(lo[:, BONES.index(2)])
    for s, (hip, shin, ank, toe), off in ((1, (9, 10, 11, 21), 0), (-1, (3, 4, 5, 20), 0.5)):
        x = (p - off) % 1
        thigh, knee, pitch = leg(form, x)
        # Fast feet land close to the line the hips run on.
        narrow = R.from_rotvec(np.outer(np.full(n, -s * form["narrow"] * D), [0, 0, 1]))
        out = R.from_rotvec(np.outer(np.full(n, s * 6 * D), [0, 1, 0]))
        w[hip] = narrow * R.from_rotvec(np.outer(-thigh, [1, 0, 0]))
        w[shin] = narrow * R.from_rotvec(np.outer(-(thigh - knee), [1, 0, 0]))
        # The ankle can only point so far.
        point = np.clip(pitch - (knee - thigh), -24 * D, 48 * D)
        pitch = np.where(x < form["contact"], pitch, point + knee - thigh)
        w[ank] = out * R.from_rotvec(np.outer(pitch, [1, 0, 0]))
        on = np.clip((form["contact"] + 0.03 - x) / 0.03, 0, 1)
        w[toe] = out * R.from_rotvec(np.outer(np.where(pitch > 0, pitch * (1 - on), pitch) - 0.12 * (1 - on), [1, 0, 0]))
    for s, (cl, ua, fa, hd), off in ((1, (19, 12, 13, 14), 0.5), (-1, (18, 6, 7, 8), 0)):
        # Each arm swings with the other leg: hand to the chin, then elbow to the shoulder blade.
        x = (p - off + 0.04) % 1
        sw = np.cos(2 * np.pi * x)
        a = form["arms"]
        pitch = -(a["mid"] + a["swing"] * (sw + 0.08 * np.cos(4 * np.pi * x))) * D
        bend = -(a["bend"] + a["fold"] * sw) * D
        across = (a["in"] * np.clip(sw * 0.5 + 0.5, 0, 1)) * D
        level = R.from_rotvec(np.outer(w[16].as_euler("YXZ")[:, 0], [0, 1, 0]))
        w[ua] = level * R.from_euler("ZXY", np.stack([s * np.full(n, a["out"] * D), pitch, -s * across], 1))
        w[fa] = w[ua] * R.from_euler("XY", np.stack([bend, -s * 0.25 * across], 1))
        w[hd] = w[fa]
    out = c.copy()
    for k, b in enumerate(BONES):
        out.rot[:, k] = w[b].as_quat()
    for k in range(len(BONES)):
        r = out.rot[:, k]
        for i in range(1, n):
            if np.dot(r[i], r[i - 1]) < 0:
                r[i] *= -1
        sign = -1 if np.dot(r[0], r[-1]) < 0 else 1
        r = gaussian_filter1d(np.concatenate([r * sign, r, r * sign]), 2.0, axis=0)[n : 2 * n]
        out.rot[:, k] = r / np.linalg.norm(r, axis=1, keepdims=True)
    mid = form["contact"] / 2
    out.pos[:, 1] = form["hips"] - form["bounce"] * np.cos(4 * np.pi * (p - mid))
    out.pos[:, 0] = form["sway"] * np.cos(2 * np.pi * (p - mid))
    out.pos[:, 2] = 0
    k = np.arange(N) * FINE
    fast = form["speed"]
    # The boot holds its spot until the toes start to leave it.
    x = np.stack([k / n % 1, (k / n - 0.5) % 1], 1)
    on = (x < form["contact"] - 0.02).astype(float)
    return Take(out.rot[k], out.pos[k], N * fast / form["length"]), dict(
        name="built on " + form["donor"], speed=fast, dist=form["length"], dur=round(form["length"] / fast, 3), contact=on
    )


# Phases run from a boot's landing to its next. Swing: thigh ahead, knee bent, toes down, in degrees.
STRIDE = dict(
    speed=5.0, length=3.15, contact=0.29, land=0.43, hips=0.912, bounce=0.024, sway=0.014, narrow=4.2, tilt=5, lean=8,
    roll={0: -9, 0.16: 0, 0.5: 3, 0.72: 17, 0.88: 38, 1: 54},
    swing={
        0.36: (-26, 34, 78), 0.44: (-20, 66, 98), 0.50: (-9, 88, 100), 0.57: (8, 104, 92), 0.64: (25, 104, 70),
        0.71: (39, 92, 44), 0.78: (48, 72, 20), 0.85: (50, 47, 2), 0.92: (43, 23, -8), 0.965: (36, 14, -11),
    },
    arms=dict(mid=-17, swing=34, bend=92, fold=8, out=12, **{"in": 34}),
)
SPRINT = dict(
    speed=8.0, length=4.05, contact=0.22, land=0.39, hips=0.918, bounce=0.022, sway=0.008, narrow=5.2, tilt=7, lean=11,
    roll={0: 5, 0.2: 6, 0.45: 9, 0.7: 25, 0.86: 42, 1: 57},
    swing={
        0.28: (-29, 30, 80), 0.36: (-22, 68, 104), 0.43: (-7, 103, 112), 0.50: (11, 121, 108), 0.57: (31, 124, 90),
        0.64: (50, 112, 62), 0.71: (63, 94, 32), 0.77: (67, 74, 12), 0.83: (63, 52, 0), 0.89: (53, 31, -4), 0.95: (41, 19, 0),
    },
    arms=dict(mid=-19, swing=48, bend=96, fold=12, out=13, **{"in": 40}),
)


def variant(form, **change):
    out = dict(form, **{k: v for k, v in change.items() if k not in ("arms", "heel", "drive")})
    out["arms"] = dict(form["arms"], **change.get("arms", {}))
    heel, drive = change.get("heel", 0), change.get("drive", 0)
    bump = lambda t, c, w: max(0, 1 - abs(t - c) / w)
    out["swing"] = {
        t: (a + drive * bump(t, 0.76, 0.2), b + heel * bump(t, 0.55, 0.2), d + heel * 0.6 * bump(t, 0.55, 0.2)) for t, (a, b, d) in form["swing"].items()
    }
    return out


STRIDE2 = variant(STRIDE, lean=5, tilt=3, heel=-13, drive=-4, narrow=3.4, arms=dict(swing=28, bend=78, out=16, **{"in": 26}))
SPRINT2 = variant(SPRINT, lean=12, tilt=8, heel=-8, drive=-5, narrow=4.4, arms=dict(swing=42, bend=84, out=17, **{"in": 32}))
