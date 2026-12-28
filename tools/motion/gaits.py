"""Walking, running, side steps and standing, as cycles that repeat without a seam."""

import numpy as np
from fit import *
from scipy.signal import find_peaks

N = 32


def arms_in(t, amount=0.15):
    """The recordings carry relaxed arms about ten degrees too far out for our shoulders."""
    chest = t.bone(16)
    for up, fore, hand, s in ((12, 13, 14, 1), (6, 7, 8, -1)):
        d = chest.inv().apply(t.bone(up).apply([0, -1, 0]))
        out = np.arctan2(s * d[:, 0], -d[:, 1])
        w = np.clip((1.25 - out) / 0.8, 0, 1) * np.clip((out + 0.05) / 0.3, 0, 1)
        w = w * w * (3 - 2 * w)
        r = chest * R.from_rotvec(np.outer(-s * amount * w, [0, 0, 1])) * chest.inv()
        for b in (up, fore, hand):
            t.set(b, r * t.bone(b))
    return t


def feet(t):
    """Per foot: ankle in the pelvis' ground frame, sole pitch, splay, toe bend; plus world ankle."""
    P = t.world()
    out = {}
    for s, hip, shin, ank, toe in ((1, 9, 10, 11, 21), (-1, 3, 4, 5, 20)):
        f = t.bone(ank).apply([0, 0, 1])
        pitch = -np.arcsin(np.clip(f[:, 1], -1, 1))
        yaw = np.arctan2(f[:, 0], f[:, 2])
        bend = (t.bone(ank).inv() * t.bone(toe)).as_rotvec()[:, 0]
        out[s] = dict(
            pos=P[:, ank],
            pitch=pitch,
            yaw=yaw,
            bend=bend,
            heel=P[:, ank] + t.bone(ank).apply([0, 0.023 - SOLE, -0.05]),
            tip=P[:, ank] + t.bone(ank).apply([0, 0.023 - SOLE, 0.17]),
        )
    return out


def half(name, a=0, b=99, direction="forward", pick=None, side=None):
    """Half a cycle, from one foot's landing to the other's, joined to its own mirror image."""
    t = load(name)
    e = (len(t) - 1) / t.fps
    t = t.cut(a, min(b, e))
    d = t.pos[-1] - t.pos[0]
    want = {"forward": 0, "back": np.pi}[direction]
    t = t.turn(want - np.arctan2(d[0], d[2]))
    t = arms_in(t)
    F = feet(t)
    ev = []
    for s in (1, -1):
        rel = (F[s]["pos"] - t.pos)[:, 2] * (1 if direction == "forward" else -1)
        rel = savgol_filter(rel, 7, 2)
        pk, _ = find_peaks(rel, distance=int(0.35 * t.fps), prominence=0.15)
        # The landing: first time after the furthest reach that the foot is down and still.
        w = savgol_filter(F[s]["pos"], 7, 2, 1, delta=1 / t.fps, axis=0)
        sp = np.hypot(np.median(np.gradient(t.pos[:, 0], 1 / t.fps)), np.median(np.gradient(t.pos[:, 2], 1 / t.fps)))
        low = np.minimum(F[s]["heel"][:, 1], F[s]["tip"][:, 1])
        for k in pk:
            for i in range(k, min(k + int(0.2 * t.fps), len(t))):
                if np.hypot(w[i, 0], w[i, 2]) < 0.5 * sp and low[i] < 0.06:
                    ev.append((i, s))
                    break
    ev.sort()
    best = None
    rows = []
    for (i, s), (j, r) in zip(ev, ev[1:]):
        if s == r or not 0.2 < (j - i) / t.fps < 0.8:
            continue
        m = t.mirror()
        err = np.linalg.norm(t.rot[i] * np.sign(np.sum(t.rot[i] * m.rot[j], -1, keepdims=True)) - m.rot[j])
        rows.append((round(float(err), 2), i, j, s))
    if not rows:
        return None, (name, ev)
    err, i, j, s = min(rows) if pick is None else rows[pick]
    # Start on the left foot.
    if s < 0:
        t = t.mirror()
    dur = (j - i) / t.fps
    times = i / t.fps + np.arange(N // 2 + 1) / (N // 2) * dur
    c = t.resample(times, N / 2 / dur)
    go = c.pos[-1] - c.pos[0]
    m = c.mirror()
    u = np.arange(N // 2 + 1) / (N // 2)
    for k in range(len(BONES)):
        q0, q1 = R.from_quat(m.rot[0, k]), R.from_quat(c.rot[-1, k])
        gap = (q0 * q1.inv()).as_rotvec()
        g0 = (R.from_quat(m.rot[-1, k]) * R.from_quat(c.rot[0, k]).inv()).as_rotvec()
        c.rot[:, k] = (
            R.from_rotvec(np.outer(u * u / 2 + 0 * u, gap) + np.outer((1 - u) ** 2 / 2, g0)) * R.from_quat(c.rot[:, k])
        ).as_quat()
    c.pos = c.pos - np.outer(u, go * [0, 0, 1]) - c.pos[0] * [0, 0, 1]
    x0, x1 = c.pos[0, 0], c.pos[-1, 0]
    c.pos[:, 0] -= (x0 + x1) / 2
    y = c.pos[:, 1]
    c.pos[:, 1] = y + np.outer(u - 0.5, [y[0] - y[-1]])[:, 0]
    # The sideways drift of one step becomes the sway between the two.
    m = c.mirror()
    rot = np.concatenate([c.rot[:-1], m.rot[:-1]])
    pos = np.concatenate([c.pos[:-1], m.pos[:-1]])
    pos[:, 2] -= pos[:, 2].mean()
    dist = 2 * float(np.hypot(go[0], go[2]))
    return Take(rot, pos, N / (2 * dur)), dict(
        name=name, err=round(float(err), 2), dur=round(2 * dur, 3), dist=round(dist, 3), speed=round(dist / (2 * dur), 2), n=len(rows)
    )


def loop(name, a, i, j, mirror=False, turn=0.0):
    """A repeating stretch that already returns to its own pose. i, j count 1/60 s from a."""
    t = arms_in(load(name))
    t = t.cut(a, a + (j + 6) / 60)
    h = np.mean([heading(t, k) for k in range(len(t))])
    t = t.turn(-h + turn)
    if mirror:
        t = t.mirror()
    dur = (j - i) / 60
    c = t.resample(i / 60 + np.arange(N + 1) / N * dur, N / dur)
    go = c.pos[-1] - c.pos[0]
    u = np.arange(N + 1) / N
    for k in range(len(BONES)):
        q0, q1 = R.from_quat(c.rot[0, k]), R.from_quat(c.rot[-1, k])
        gap = (q0 * q1.inv()).as_rotvec()
        c.rot[:, k] = (R.from_rotvec(np.outer(u - 0.5, gap)) * R.from_quat(c.rot[:, k])).as_quat()
    c.pos = c.pos - np.outer(u, go) - c.pos[0] * [1, 0, 1]
    c.pos[:, 0] -= c.pos[:-1, 0].mean()
    c.pos[:, 2] -= c.pos[:-1, 2].mean()
    return Take(c.rot[:N], c.pos[:N], N / dur), dict(
        name=name, dur=round(dur, 3), dist=round(float(np.hypot(go[0], go[2])), 3), speed=round(float(np.hypot(go[0], go[2]) / dur), 2)
    )


def ground(c, soft=True):
    """Rest the lowest sole on the grass while a foot is down, and leave the flight alone."""
    l = lows(c)[:, 17:].min(1)
    c.pos[:, 1] -= max(np.percentile(l, 12), -0.03)
    l = lows(c)[:, 17:].min(1)
    c.pos[:, 1] += np.clip(-l, 0, 0.05)
    c.pos[:, 1] = np.fft.irfft(np.fft.rfft(c.pos[:, 1]) * np.concatenate([np.ones(5), np.zeros(N // 2 + 1 - 5)]), N)
    return c


def rebuild(c, lo):
    out = c.copy()
    w = {}
    for k, bn in enumerate(BONES):
        r = R.from_quat(lo[:, k])
        w[bn] = r if bn == 0 else w[PARENT[bn]] * r
        out.rot[:, k] = w[bn].as_quat()
    return out


def beyond(a, b, w):
    """Carry the change from one pace to the next further on."""
    out = b.copy()
    for k in range(len(BONES)):
        p, q_ = R.from_quat(a.rot[:, k]), R.from_quat(b.rot[:, k])
        out.rot[:, k] = (q_ * R.from_rotvec((p.inv() * q_).as_rotvec() * w)).as_quat()
    # World rotations do not add up along a chain, so extrapolate the joints instead.
    la, lb = a.local(), b.local()
    lo = np.zeros_like(la)
    for k in range(len(BONES)):
        p, q_ = R.from_quat(la[:, k]), R.from_quat(lb[:, k])
        lo[:, k] = (q_ * R.from_rotvec((p.inv() * q_).as_rotvec() * w)).as_quat()
    world = {}
    for k, bn in enumerate(BONES):
        r = R.from_quat(lo[:, k])
        world[bn] = r if bn == 0 else world[PARENT[bn]] * r
        out.rot[:, k] = world[bn].as_quat()
    out.pos = b.pos + (b.pos - a.pos) * w
    return out


def reverse(c, info):
    r = Take(c.rot[::-1].copy(), c.pos[::-1].copy(), c.fps)
    r.rot = np.roll(r.rot, 1, 0)
    r.pos = np.roll(r.pos, 1, 0)
    return r, dict(info, name=info["name"] + " reversed")


def knees(c, drive=0.3, fold=0.25, arm=0.25, upright=0.12):
    """What a sprint adds to a fast run: higher knees, heels to the seat, harder arms, a straighter back."""
    p = np.arange(N) / N
    out = c.copy()
    lo = c.local()
    bump = lambda c0, w: np.clip(1 - np.abs((p - c0 + 0.5) % 1 - 0.5) / w, 0, 1)
    sm = lambda x: x * x * (3 - 2 * x)

    def add(b, x):
        k = BONES.index(b)
        lo[:, k] = (R.from_quat(lo[:, k]) * R.from_rotvec(np.outer(x, [1, 0, 0]))).as_quat()

    for hip, shin, sh, off in ((9, 10, 6, 0), (3, 4, 12, 0.5)):
        b = lambda c0, w: sm(bump((c0 + off) % 1, w))
        add(hip, -drive * b(0.80, 0.26))
        add(shin, fold * b(0.55, 0.22) + drive * 0.55 * b(0.78, 0.2))
        add(sh, arm * (b(0.0, 0.3) - 0.9 * b(0.5, 0.3)))
    add(1, -upright * np.ones(N))
    add(17, upright * 0.4 * np.ones(N))
    add(2, upright * 0.4 * np.ones(N))
    w = {}
    for k, bn in enumerate(BONES):
        r = R.from_quat(lo[:, k])
        w[bn] = r if bn == 0 else w[PARENT[bn]] * r
        out.rot[:, k] = w[bn].as_quat()
    return out


def add(c, turns):
    """Turn joints further: {bone: (x, y, z)} in radians, held through the take."""
    lo = c.local()
    for b, v in turns.items():
        k = BONES.index(b)
        lo[:, k] = (R.from_quat(lo[:, k]) * R.from_euler("YXZ", [v[1], v[0], v[2]])).as_quat()
    return rebuild(c, lo)


def flat(c):
    """Soles level with the grass."""
    for ank, toe in ((11, 21), (5, 20)):
        f = c.bone(ank).apply([0, 0, 1])
        y = R.from_rotvec(np.outer(np.arctan2(f[:, 0], f[:, 2]), [0, 1, 0]))
        c.set(ank, y)
        c.set(toe, y)
    return c


def pingpong(name, a, b, secs):
    t = load(name, fps=30, window=9).cut(a, b)
    h = np.mean([heading(t, k) for k in range(0, len(t), 5)])
    t = arms_in(t.turn(-h))
    t.pos -= t.pos.mean(0) * [1, 0, 1]
    # The recordings stand with the hips ahead of the boots; bring them back over the arches.
    for _ in range(3):
        P = t.world()
        z = (P[:, 11, 2] + P[:, 5, 2]) / 2 - t.pos[:, 2]
        a = np.arctan2(-0.045 - z.mean(), t.pos[:, 1].mean() - 0.1)
        r = R.from_rotvec([-a, 0, 0])
        f = {b: t.bone(b) for b in (11, 5, 21, 20)}
        o = np.array([0, 0.1, 0])
        t.pos = r.apply(t.pos - o) + o
        for k in range(len(BONES)):
            t.rot[:, k] = (r * R.from_quat(t.rot[:, k])).as_quat()
        for b in f:
            t.set(b, f[b])
        for b, w in ((16, 0.5), (17, 0.8), (2, 1.0), (18, 0.5), (19, 0.5)):
            t.set(b, r.inv() ** w * t.bone(b))
    print(name, "tilt", round(float(np.degrees(a)), 2), "ankles", z.mean().round(3))
    e = (len(t) - 1) / t.fps
    n = round(2 * secs * 8)
    u = np.arange(n) / n
    x = (1 - np.cos(2 * np.pi * u)) / 2
    c = flat(t.resample(x * e, 8))
    c = add(c, {1: (-0.16, 0, 0), 16: (-0.16, 0, 0), 17: (-0.12, 0, 0), 2: (-0.12, 0, 0)}) if name == "077_34" else c
    l = lows(c)[:, 17:].min(1).mean()
    c.pos[:, 1] -= l
    return c


def onfoot(c, info):
    """A cycle's support phases: from the landing until the toe leaves."""
    F = feet(c)
    out = np.zeros((N, 2))
    L = info["dist"]
    lat = info.get("lateral")
    for k, s in enumerate((1, -1)):
        P = c.world()
        ank, toe = ((11, 21), (5, 20))[k]
        tip = P[:, toe] - c.pos * [1, 0, 1]
        heel = P[:, ank] + c.bone(ank).apply([0, 0.023 - SOLE, -0.05])
        low = np.minimum(tip[:, 1] - (SOLE - 0.074), heel[:, 1])
        ax = 0 if lat else 2
        sg = np.sign(info.get("go", 1))
        v = np.roll(tip[:, ax], -1) - np.roll(tip[:, ax], 1)
        v = -v * sg * N / 2 / L  # 1 when moving back exactly as fast as the ground
        on = (low < 0.055) & (v > 0.35)
        out[:, k] = on
    return out


def gaits():
    G = {}

    def put(k, pair):
        G[k] = (ground(pair[0]), pair[1])

    put("stroll", half("035_30"))
    put("walk", half("016_21"))
    put("jog", half("016_35"))
    put("run", half("009_01"))
    put("fast", half("016_45"))
    put("quick", half("127_08"))
    s = beyond(G["run"][0], G["quick"][0], 0.42)
    G["sprint"] = (ground(s), dict(name="127_08 beyond 009_01", speed=6.6, dist=3.4, dur=0.515))
    put("stroll2", half("008_01"))
    put("walk2", half("007_11"))
    put("jog2", half("035_17"))
    put("run2", half("035_24"))
    put("fast2", half("127_06"))
    s = beyond(G["run2"][0], G["fast2"][0], 0.5)
    G["sprint2"] = (ground(s), dict(name="127_06 beyond 035_24", speed=6.4, dist=3.3, dur=0.515))
    put("side", loop("006_09", 0, 80, 117))
    put("shuffle", loop("078_29", 0, 46, 69, True))
    put("skip", loop("143_07", 0.6, 60, 81, True))
    return G


def pack():
    G = gaits()
    clips = {}
    for k in ("sprint", "sprint2"):
        G[k] = (ground(knees(G[k][0])), G[k][1])
    G["back"] = reverse(*G["walk"])
    G["backjog"] = reverse(*G["jog2"])
    for k, (c, i) in G.items():
        i = dict(i)
        i["go"] = -1 if k.startswith("back") else 1
        i["lateral"] = k in ("side", "shuffle", "skip")
        on = onfoot(c, i)
        if i["lateral"] or k.startswith("back"):
            # Every cycle starts as the left boot lands.
            j = next(j for j in range(N) if on[j, 0] and not on[j - 1, 0])
            c = Take(np.roll(c.rot, -j, 0), np.roll(c.pos, -j, 0), c.fps)
            on = np.roll(on, -j, 0)
        if k != "stroll2":
            clips[k] = dict(take=c, contact=on, loop=1, length=i["dist"], source=i["name"])
    for k, (n, a, b) in dict(
        stand=("077_02", 0.1, 5),
        stand2=("015_05", 0.5, 7.5),
        stand3=("082_08", 3, 8.3),
        stand4=("090_07", 0.1, 4),
        ready=("077_34", 6.8, 10.9),
    ).items():
        c = pingpong(n, a, b, min(b - a, 5))
        clips[k] = dict(take=c, contact=np.ones((len(c), 2)), loop=1, length=0, source=n)
    return clips
