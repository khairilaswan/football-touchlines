"""Putting the ball down for a restart, with both hands or with one."""

from keys import *

# Both arms swing down over a deep bend of the hips and knees, with the left boot ahead.
LEGS = dict(L=((0.16, -0.42, 0.89), (0.04, -0.68, -0.73)), R=((-0.20, -0.72, 0.66), (-0.12, -0.36, -0.93)))
FEET = dict(L=((0.18, -0.02, 0.98),), R=((-0.16, -0.62, 0.77),))
HALF = dict(L=((0.12, -0.80, 0.58), (0.05, -0.86, -0.50)), R=((-0.14, -0.88, 0.45), (-0.10, -0.76, -0.64)))
FLAT = dict(L=((0.18, -0.02, 0.98),), R=((-0.16, -0.12, 0.98),))


def upright():
    return body(
        (0, 0.895, 0),
        (0, 0.995, 0.07),
        (1, 0, 0),
        bend=(0.10, 0, 0),
        look=(0, -0.25, 0.97),
        legs=dict(L=((0.10, -0.97, 0.20), (0.03, -0.98, -0.12)), R=((-0.10, -0.98, 0.10), (-0.03, -0.97, -0.20))),
        feet_=dict(L=((0.16, -0.02, 0.98),), R=((-0.16, -0.02, 0.98),)),
        arms_=dict(L=((0.22, -0.95, 0.12), (-0.02, -0.86, 0.50)), R=((-0.22, -0.95, 0.12), (0.02, -0.86, 0.50))),
    )


def both():
    s = upright()
    down = body(
        (0, 0.57, -0.10),
        (0, 0.415, 0.91),
        (1, 0, 0),
        bend=(0.26, 0, 0),
        look=(0, -0.72, 0.70),
        legs=LEGS,
        feet_=FEET,
        arms_=dict(L=((0.10, -0.95, 0.28), (-0.10, -0.96, 0.24)), R=((-0.10, -0.95, 0.28), (0.10, -0.96, 0.24))),
    )
    half = body(
        (0, 0.76, -0.06),
        (0, 0.76, 0.65),
        (1, 0, 0),
        bend=(0.22, 0, 0),
        look=(0, -0.55, 0.83),
        legs=HALF,
        feet_=FLAT,
        arms_=dict(L=((0.20, -0.90, 0.38), (-0.12, -0.72, 0.68)), R=((-0.20, -0.90, 0.38), (0.12, -0.72, 0.68))),
    )
    t = weave([(0, s), (0.32, half), (0.62, down), (0.76, down), (1.12, half), (1.55, s)])
    return seat(t), dict(hit=0.66, up=1.42)


def single():
    """The right hand on the ball and the left on the knee."""
    s = upright()
    down = body(
        (0.02, 0.58, -0.10),
        (-0.10, 0.47, 0.88),
        (0.96, 0.27, -0.02),
        bend=(0.18, -0.10, 0.05),
        look=(-0.05, -0.75, 0.66),
        legs=LEGS,
        feet_=FEET,
        arms_=dict(L=((0.42, -0.62, 0.66), (-0.30, -0.72, 0.62)), R=((0.05, -0.97, 0.22), (0.14, -0.96, 0.24))),
    )
    half = body(
        (0.01, 0.77, -0.06),
        (-0.05, 0.78, 0.62),
        (0.98, 0.12, 0),
        bend=(0.18, 0, 0),
        look=(0, -0.55, 0.83),
        legs=HALF,
        feet_=FLAT,
        arms_=dict(L=((0.34, -0.85, 0.40), (-0.05, -0.70, 0.71)), R=((-0.12, -0.93, 0.34), (0.10, -0.80, 0.59))),
    )
    t = weave([(0, s), (0.32, half), (0.62, down), (0.76, down), (1.12, half), (1.55, s)])
    return seat(t), dict(hit=0.66, up=1.42)


def put(C):
    for k, f in (("place", both), ("place1", single)):
        t, m = f()
        i = int(m["hit"] * 60)
        P = t.world()[i]
        hand = lambda j: P[j] + t.bone(j)[i].apply([0, -0.085, 0])
        m["x"], m["y"], m["z"] = (hand(14) + hand(8)) / 2 if k == "place" else hand(8)
        C[k] = action(t, m)
        print(k, round(len(t) / 60, 2), C[k]["marks"])
