"""Whole poses keyed by hand, woven with recorded moments into one-off takes."""

import numpy as np
from gaits import *
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import gaussian_filter1d, maximum_filter1d

SIDE = {"L": (19, 12, 13, 14, 9, 10, 11, 21), "R": (18, 6, 7, 8, 3, 4, 5, 20)}


def recording(n, a, b, fps=30, head=0.0, turn=0.0):
    t = load(n, fps=fps, head=head).cut(a, b)
    d = t.pos[-1] - t.pos[0]
    h = np.arctan2(d[0], d[2]) if np.hypot(d[0], d[2]) > 0.8 else heading(t, 0)
    t = t.turn(-h + turn)
    t.pos -= t.pos[0] * [1, 0, 1]
    return arms_in(t)


def curve(keys, n, fps):
    """keys {t: value(s)} -> n samples, monotone between keys, flat outside."""
    ts = sorted(keys)
    v = np.array([np.atleast_1d(keys[t]) for t in ts], float)
    u = np.clip(np.arange(n) / fps, ts[0], ts[-1])
    return PchipInterpolator(ts, v, axis=0)(u) if len(ts) > 1 else np.repeat(v, n, 0)


def overlay(t, keys):
    """keys {bone: {time: (x,y,z)}}: turn joints further over time."""
    lo = t.local()
    for b, k in keys.items():
        e = curve(k, len(t), t.fps)
        i = BONES.index(b)
        lo[:, i] = (R.from_quat(lo[:, i]) * R.from_euler("YXZ", e[:, [1, 0, 2]])).as_quat()
    return rebuild(t, lo)


def arms(t, side, keys, weight):
    """keys {time: (pitch, out, twist, bend)} in radians; weight {time: 0..1} over the recording."""
    s = 1 if side == "L" else -1
    e = curve(keys, len(t), t.fps)
    w = curve(weight, len(t), t.fps)[:, 0]
    lo = t.local()
    _, up, fore, hand = SIDE[side][:4]
    goal = {up: R.from_euler("ZXY", np.stack([s * e[:, 1], e[:, 0], s * e[:, 2]], 1)), fore: R.from_rotvec(np.outer(e[:, 3], [1, 0, 0]))}
    for b, g in goal.items():
        i = BONES.index(b)
        a = R.from_quat(lo[:, i])
        lo[:, i] = (a * R.from_rotvec((a.inv() * g).as_rotvec() * w[:, None])).as_quat()
    return rebuild(t, lo)


def flight(t, lo=0.04):
    """Takeoff, top and landing times of the highest jump."""
    l = lows(t)[:, 17:].min(1)
    k = int(np.argmax(l))
    a = b = k
    while a > 0 and l[a] > lo:
        a -= 1
    while b < len(t) - 1 and l[b] > lo:
        b += 1
    return a / t.fps, k / t.fps, b / t.fps, float(l[k])


def unit(v):
    v = np.asarray(v, float)
    return v / np.linalg.norm(v)


def frame(up, left):
    u = unit(up)
    l = unit(np.asarray(left, float) - u * np.dot(u, left))
    return R.from_matrix(np.stack([l, u, np.cross(l, u)], 1))


def hinge(d, e, sign, hint):
    """Turn of an upper limb pointing along d whose lower part points along e."""
    d, e = unit(d), unit(e)
    x = np.cross(d, e) * sign
    n = np.linalg.norm(x)
    h = unit(np.asarray(hint, float) - d * np.dot(hint, d))
    x = h if n < 0.05 else unit(x / n * min(1, n / 0.2) + h * max(0, 1 - n / 0.2))
    y = -d
    return R.from_matrix(np.stack([x, y, np.cross(x, y)], 1)), R.from_matrix(np.stack([x, -e, np.cross(x, -e)], 1))


def ankle(shin, foot):
    """The nearest an ankle can get to a foot's direction: it points and flexes, and hardly rolls."""
    r = shin.inv() * foot
    z = r.apply([0, 0, 1])
    a = np.arctan2(-z[1], z[2])
    b = np.arcsin(np.clip(z[0], -1, 1))
    base = R.from_euler("XYZ", [a, b, 0])
    t = (base.inv() * r).as_rotvec()[2]
    if abs(t) > 0.8:
        t = 0
    d = np.pi / 180
    return shin * R.from_euler("XYZ", [np.clip(a, -42 * d, 58 * d), np.clip(b, -32 * d, 32 * d), np.clip(t, -28 * d, 28 * d)])


def body(pelvis, up, left, chest=None, look=None, legs={}, arms_={}, feet_={}, bend=(0, 0, 0), nod=(0, 0, 0)):
    """World turns. chest: (up, left) or None to bend the spine by `bend`; look: head direction."""
    w = {}
    w[0] = frame(up, left)
    half = R.from_euler("YXZ", [bend[1] / 2, bend[0] / 2, bend[2] / 2])
    w[1] = w[0] * half
    w[16] = w[1] * half
    if chest is not None:
        c = frame(*chest)
        w[16] = c
        w[1] = w[0] * R.from_rotvec((w[0].inv() * c).as_rotvec() * 0.5)
    n = R.from_euler("YXZ", [nod[1] / 2, nod[0] / 2, nod[2] / 2])
    w[17] = w[16] * n
    w[2] = w[17] * n
    if look is not None:
        f = unit(look)
        u = unit(w[16].apply([0, 1, 0]) * 0.4 + np.array([0, 0.6, 0]))
        l = unit(np.cross(u, f))
        g = R.from_matrix(np.stack([l, np.cross(f, l), f], 1))
        d = (w[16].inv() * g).as_rotvec()
        m = np.linalg.norm(d)
        d = d * min(1, 1.15 / max(m, 1e-6))
        w[17] = w[16] * R.from_rotvec(d * 0.42)
        w[2] = w[16] * R.from_rotvec(d)
    left_ = w[0].apply([1, 0, 0])
    for s, (c, ua, fa, hd, th, sh, an, to) in SIDE.items():
        w[c] = w[16]
        d, e = legs[s][:2]
        w[th], w[sh] = hinge(d, e, 1, legs[s][2] if len(legs[s]) > 2 else left_)
        f = feet_.get(s)
        if f is None:
            w[an] = w[sh] * R.from_rotvec([0.35, 0, 0])
            w[to] = w[an]
        else:
            z = unit(f[0])
            upf = np.asarray(f[1] if len(f) > 1 else [0, 1, 0], float)
            x = unit(np.cross(upf, z))
            w[an] = ankle(w[sh], R.from_matrix(np.stack([x, np.cross(z, x), z], 1)))
            w[to] = w[an]
        d, e = arms_[s][:2]
        w[ua], w[fa] = hinge(d, e, -1, arms_[s][2] if len(arms_[s]) > 2 else w[16].apply([1, 0, 0]))
        w[hd] = w[fa] * R.from_euler("XYZ", arms_[s][3] if len(arms_[s]) > 3 else [0, 0, 0])
    rot = np.stack([w[b].as_quat() for b in BONES])
    return rot, np.asarray(pelvis, float)


def moment(t, s):
    c = t.resample(np.array([s]), t.fps)
    return c.rot[0], c.pos[0]


class PchipSlerp:
    """Joint turns eased through the keys: tangents as in a monotone cubic, so nothing overshoots."""

    def __init__(s, ts, q_):
        s.f = PchipInterpolator(ts, q_, axis=0)

    def __call__(s, u):
        v = s.f(u)
        return v / np.linalg.norm(v, axis=1, keepdims=True)


def weave(keys, fps=60, ease_pos=True):
    """keys [(time, (world turns, pelvis))] -> Take, smooth through every key."""
    keys = sorted(keys, key=lambda k: k[0])
    ts = np.array([k[0] for k in keys], float)
    n = int(round((ts[-1] - ts[0]) * fps)) + 1
    u = ts[0] + np.arange(n) / fps
    u[-1] = min(u[-1], ts[-1])
    base = Take(np.stack([k[1][0] for k in keys]), np.stack([k[1][1] for k in keys]), fps)
    lo = base.local()
    out = np.zeros((n, len(BONES), 4))
    for k in range(len(BONES)):
        q_ = lo[:, k].copy()
        for i in range(1, len(q_)):
            if np.dot(q_[i], q_[i - 1]) < 0:
                q_[i] *= -1
        out[:, k] = PchipSlerp(ts, q_)(u)
    pos = PchipInterpolator(ts, base.pos, axis=0)(u)
    t = Take(np.zeros((n, len(BONES), 4)), pos, fps)
    return rebuild(t, out)


def seat(t, only=None, until=None, w=7):
    """Lift the body wherever part of it would sink into the grass."""
    l = lows(t)
    n = len(t)
    need = np.maximum(0, -l.min(1))
    t.pos[:, 1] += np.maximum(need, gaussian_filter1d(maximum_filter1d(need, w), w / 4))
    return t


def settle_down(t, a=None):
    """From a moment on, let the body rest on the grass, neither above nor below."""
    l = lows(t).min(1)
    w = np.ones(len(t))
    if a is not None:
        u = np.arange(len(t)) / t.fps
        w = np.clip((u - a) / 0.12, 0, 1)
    t.pos[:, 1] -= gaussian_filter1d(l, 2) * w
    l = lows(t).min(1)
    t.pos[:, 1] += np.maximum(0, -l)
    return t


def join(a, b, over):
    """Cross-fade the end of a into the start of b."""
    k = int(over * a.fps)
    n = len(a) - k
    out = Take(np.concatenate([a.rot, b.rot[k:]]), np.concatenate([a.pos, b.pos[k:]]), a.fps)
    la, lb = a.local(), b.local()
    lo = np.concatenate([la, lb[k:]])
    for i in range(k):
        u = (i + 0.5) / k
        u = u * u * (3 - 2 * u)
        for j in range(len(BONES)):
            p, q_ = R.from_quat(la[n + i, j]), R.from_quat(lb[i, j])
            lo[n + i, j] = (p * R.from_rotvec((p.inv() * q_).as_rotvec() * u)).as_quat()
        out.pos[n + i] = a.pos[n + i] * (1 - u) + b.pos[i] * u
    return rebuild(out, lo)


def still(t, hit, off, land):
    """Take the travel out of a take, so the match can carry it: flat through the air, eased either side."""
    n = len(t)
    u = np.arange(n) / t.fps
    out = t.copy()
    for k in (0, 2):
        path = savgol_filter(t.pos[:, k], min(n // 2 * 2 - 1, 31), 1)
        a, b = int(off * t.fps), int(land * t.fps)
        path[a : b + 1] = np.linspace(path[a], path[b], b - a + 1)
        path = savgol_filter(path, 9, 1)
        out.pos[:, k] = t.pos[:, k] - path
    return out


def lie(t, at, x, z):
    """Turn a take so the head points along (x, z) at a moment on the ground."""
    u = t.bone(0)[int(at * t.fps)].apply([0, 1, 0])
    return t.turn(np.arctan2(x, z) - np.arctan2(u[0], u[2]))


def pace(t, k):
    return t.resample(np.arange(0, (len(t) - 1) / t.fps + 1e-9, k / 60), 60)


CYCLES = {}


def stride(name, phase):
    """One moment of a running cycle, to start a move from or end it in."""
    if not CYCLES:
        CYCLES.update(gaits())
    c = CYCLES[name][0]
    i = int(round(phase * N)) % N
    p = c.pos[i].copy()
    p[0] = p[2] = 0
    return c.rot[i], p


def soles(t):
    l = lows(t)[:, 17:]
    return l[:, 0::2].min(1), l[:, 1::2].min(1)


def action(t, marks, contact=None, fps=45):
    """Pack a one-off take. Boots bear weight while they are low and slow."""
    e = (len(t) - 1) / t.fps
    c = t.resample(np.arange(0, e + 1e-9, 1 / fps), fps)
    if contact is None:
        F = feet(c)
        con = []
        for k, s in enumerate((-1, 1)):
            tip = c.world()[:, (20, 21)[k]]
            v = np.gradient(tip, 1 / fps, axis=0)
            low = soles(c)[k]
            con.append(((low < 0.035) & (np.hypot(v[:, 0], v[:, 2]) < 1.1)).astype(float))
        contact = np.stack([con[1], con[0]], 1)
    return dict(take=c, contact=contact, loop=0, length=0, marks={k: round(float(v), 3) for k, v in marks.items()}, source="")
