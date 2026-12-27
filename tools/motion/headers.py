"""Headers: recorded jumps with the arch, the nod and the arms of a header on top."""

from keys import *


def at(keys, t0):
    return {round(t0 + k, 3): v for k, v in keys.items()}


X = lambda v: (v, 0, 0)


def nod(t, hit, amount=1.0, legs=1.0, arm=1.0, lead=0):
    """Arch back, snap through the ball, and use the arms and legs as the counterweight."""
    a = amount
    k = {
        1: {-0.42: 0, -0.2: -0.10 * a, -0.075: -0.22 * a, 0: 0, 0.07: 0.16 * a, 0.22: 0.12 * a, 0.6: 0},
        16: {-0.42: 0, -0.2: -0.12 * a, -0.075: -0.26 * a, 0: 0.02 * a, 0.07: 0.2 * a, 0.22: 0.12 * a, 0.6: 0},
        17: {-0.42: 0, -0.2: -0.12 * a, -0.075: -0.26 * a, 0: -0.02 * a, 0.06: 0.16 * a, 0.2: 0.05 * a, 0.5: 0},
        2: {-0.42: -0.1 * a, -0.2: -0.2 * a, -0.075: -0.22 * a, 0: -0.10 * a, 0.06: 0.02 * a, 0.25: 0, 0.5: 0},
    }
    if legs:
        for h, s, g in ((9, 10, 1.0), (3, 4, 0.82)):
            k[h] = {-0.24: 0, -0.075: 0.34 * a * legs * g, 0.03: 0, 0.09: -0.24 * a * legs * g, 0.2: -0.1 * legs, 0.32: 0}
            k[s] = {-0.24: 0, -0.075: 0.75 * a * legs * g, 0.03: 0.3 * legs, 0.1: 0.12 * legs, 0.2: 0.16 * legs, 0.32: 0}
    t = overlay(t, {b: {q0: X(v) for q0, v in at(c, hit).items()} for b, c in k.items()})
    if arm:
        L = {
            -0.46: (0.55, 0.28, 0, -0.5),
            -0.24: (-0.42, 0.6, 0.2, -1.3),
            -0.08: (-0.12, 1.12, 0.55, -1.5),
            0: (0.05, 1.08, 0.5, -1.6),
            0.08: (0.42, 0.8, 0.25, -1.65),
            0.22: (0.2, 0.86, 0.1, -1.1),
            0.45: (0.05, 0.55, 0, -0.75),
            0.8: (0, 0.3, 0, -0.5),
        }
        Rr = {q0 + 0.012: (p - 0.08, o * 0.92 + 0.04, w, b + 0.12) for q0, (p, o, w, b) in L.items()}
        w = {-0.5: 0, -0.28: arm, 0.32: arm, 0.75: 0}
        t = arms(t, "L", at(L, hit), at(w, hit))
        t = arms(t, "R", at(Rr, hit), at(w, hit))
    return t


def two(amount=1.0):
    t = recording("016_03", 0, 3.25, 60)
    off, top, land, _ = flight(t)
    t = still(nod(t, top, amount), top, off, land).cut(0.8, 2.75)
    return t, dict(off=off - 0.8, hit=top - 0.8, land=land - 0.8)


def run():
    t = recording("127_25", 0, 1.78, 60)
    off, top, land, _ = flight(t)
    # The runner was clearing a hurdle: open out the tuck and the bow that follow the top.
    t = overlay(
        t,
        {
            b: {q0: X(v) for q0, v in at(c, top).items()}
            for b, c in {
                1: {-0.05: 0, 0.1: -0.2, 0.25: -0.12, 0.45: 0},
                16: {-0.05: 0, 0.1: -0.22, 0.25: -0.14, 0.45: 0},
                9: {0: 0, 0.12: 0.55, 0.24: 0.3, 0.4: 0},
                3: {0: 0, 0.12: 0.6, 0.24: 0.3, 0.4: 0},
                10: {0: 0, 0.12: -0.45, 0.24: -0.2, 0.4: 0},
                4: {0: 0, 0.12: -0.45, 0.24: -0.2, 0.4: 0},
            }.items()
        },
    )
    t = nod(t, top, 0.9, 0.5)
    return still(t, top, off, land), dict(off=off, hit=top, land=land)


def stand():
    t = pingpong("082_08", 3, 8.3, 2.3)
    t = t.resample(np.arange(0, 1.7, 1 / 60), 60)
    t.pos[:] = t.pos[0]
    hit = 0.75
    # Sink a touch, then drive up through the ball with the feet still down.
    t = nod(t, hit, 1.05, 0, 0.7)
    d = curve(at({-0.5: 0, -0.2: -0.075, -0.02: 0.0, 0.1: 0, 0.4: -0.03, 0.8: 0}, hit), len(t), 60)[:, 0]
    z = curve(at({-0.4: 0, -0.1: -0.09, 0.05: 0.1, 0.3: 0.08, 0.8: 0}, hit), len(t), 60)[:, 0]
    t.pos[:, 1] += d
    t.pos[:, 2] += z
    return t, dict(hit=hit)


def plunge():
    """Throw the whole body at a ball below head height, land on the hands and chest, and get up."""
    k = [(0, stride("fast", 0.56)), (0.09, stride("fast", 0.72))]
    k.append(
        (
            0.24,
            body(
                (0, 0.78, 0),
                (0, 0.60, 0.80),
                (1, 0, 0.06),
                bend=(-0.06, 0.04, 0),
                look=(0, 0.02, 1),
                legs=dict(L=((0.08, -0.80, -0.60), (0.04, -0.62, -0.78)), R=((-0.10, -0.88, 0.46), (-0.06, -0.40, -0.92))),
                feet_=dict(L=((0, -0.92, 0.38),), R=((0, -0.80, 0.6),)),
                arms_=dict(L=((0.50, -0.75, 0.42), (0.20, -0.20, 0.96)), R=((-0.50, -0.75, 0.42), (-0.20, -0.20, 0.96))),
            ),
        )
    )
    k.append(
        (
            0.42,
            body(
                (0, 0.80, 0),
                (0, 0.20, 0.98),
                (1, 0, 0.04),
                bend=(-0.16, 0.03, 0),
                look=(0, 0.10, 1),
                legs=dict(L=((0.10, -0.16, -0.98), (0.05, 0.06, -1)), R=((-0.12, -0.30, -0.95), (-0.06, 0.18, -0.98))),
                feet_=dict(L=((0, -0.95, -0.3), (0, 0.3, -0.95)), R=((0, -0.90, -0.43), (0, 0.43, -0.90))),
                arms_=dict(L=((0.86, -0.32, 0.40), (0.42, -0.38, 0.82)), R=((-0.86, -0.32, 0.40), (-0.42, -0.38, 0.82))),
            ),
        )
    )
    k.append(
        (
            0.62,
            body(
                (0, 0.50, 0),
                (0, -0.05, 1),
                (1, 0, 0),
                bend=(-0.24, 0, 0),
                look=(0, 0.05, 1),
                legs=dict(L=((0.12, 0.04, -0.99), (0.05, 0.30, -0.95)), R=((-0.12, -0.06, -0.99), (-0.05, 0.34, -0.94))),
                feet_=dict(L=((0, -0.6, -0.8), (0, 0.8, -0.6)), R=((0, -0.7, -0.7), (0, 0.7, -0.7))),
                arms_=dict(L=((0.62, -0.66, 0.42), (-0.02, -0.95, 0.30)), R=((-0.62, -0.66, 0.42), (0.02, -0.95, 0.30))),
            ),
        )
    )
    k.append(
        (
            0.78,
            body(
                (0, 0.19, 0),
                (0, -0.02, 1),
                (1, 0, 0),
                bend=(-0.26, 0, 0),
                look=(0, 0.08, 1),
                legs=dict(L=((0.12, 0.10, -0.99), (0.05, 0.42, -0.90)), R=((-0.12, 0.02, -1), (-0.05, 0.50, -0.86))),
                feet_=dict(L=((0, -0.3, -0.95), (0, 0.95, -0.3)), R=((0, -0.4, -0.9), (0, 0.9, -0.4))),
                arms_=dict(L=((0.84, -0.30, 0.46), (-0.16, -0.72, 0.67)), R=((-0.84, -0.30, 0.46), (0.16, -0.72, 0.67))),
            ),
        )
    )
    r = lie(recording("139_16", 0, 5.2, 60), 0.9, 0, 1)
    q0, p0 = moment(r, 0.9)
    p0 = p0 * [0, 1, 0]
    a = weave(k + [(1.12, (q0, p0))])
    b = r.cut(0.9, 4.0)
    b.pos -= b.pos[0] * [1, 0, 1]
    b = pace(b, 1.12)
    t = join(a.cut(0, 1.12), b, 0.02)
    l = lows(t).min(1)
    w = np.clip((np.arange(len(t)) / 60 - 0.80) / 0.25, 0, 1)
    t.pos[:, 1] -= l * w
    l = lows(t).min(1)
    t.pos[:, 1] += np.maximum(0, -l)
    return t, dict(hit=0.42, down=0.80, up=1.12 + 2.3)


def put(C):
    C["plunge"] = action(*plunge())
    for k, f in (("headTwo", two), ("headRun", run), ("headStand", stand), ("leap", lambda: two(0.35))):
        t, m = f()
        y = lambda q0: float(np.interp(q0, np.arange(len(t)) / t.fps, t.pos[:, 1]))
        m["rise"] = y(m["hit"]) - y(m["off"]) if "off" in m else 0
        print(k, "rise", round(m["rise"], 3))
        C[k] = action(t, m)
        if k == "headRun":
            C[k]["contact"][:] = [[float(x) for x in r] for r in C[k]["contact"]]
