# Muscle, tendons and skin for the parts of a player that the kit leaves bare.
#
# kit.py calls this before it cuts the kit. Every limb is laid out flat, by
# angle round it and height up it, and its anatomy is drawn there as strands:
# a path on the skin with a width and a height at each point. The broad shape
# goes into the body itself (`sculpt`), on a finer mesh in the closest view.
# What is too small for the mesh, such as the edges of the muscles, tendons,
# veins and creases, goes into free corners of the kit's shared picture
# (`draw`), which the shader reads by the same angle and height.
import numpy as np
from scipy.interpolate import LinearNDInterpolator, PchipInterpolator
from scipy.ndimage import gaussian_filter, map_coordinates
from scipy.spatial import cKDTree

TONE_DEPTH = 0.25  # how far the blue channel goes either side of 0.75


def ease(lo, hi, v):
    t = np.clip((v - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-12)


# A strand is (points, sharpness): each point is (angle in degrees, height,
# half width, thickness), all in metres but the angle. Limbs are drawn as the
# player's left one and mirrored. In the bind pose the arm hangs straight with
# the thumb forward. Its angle runs from the outside (0) to the front (90),
# the leg's from the front (0) to the outside (90).
ARM_MUSCLES = [
    # upper arm: biceps, brachialis beside it, and two heads of the triceps with a flat tendon between
    ([(98, .380, .034, .0050), (98, .300, .036, .0070), (96, .245, .031, .0062), (92, .212, .018, .0036), (90, .190, .008, .0016)], 1.0),
    ([(40, .330, .018, .0010), (38, .270, .022, .0036), (44, .225, .018, .0030), (60, .195, .012, .0008)], 1.0),
    ([(-48, .390, .030, .0040), (-54, .310, .030, .0056), (-62, .262, .020, .0040), (-74, .228, .010, .0012)], 1.1),
    ([(-140, .380, .030, .0040), (-134, .300, .031, .0056), (-128, .248, .023, .0044), (-108, .216, .011, .0014)], 1.1),
    # forearm: the bulge on the thumb side, which starts well above the elbow
    ([(18, .262, .014, .0012), (28, .222, .022, .0048), (46, .178, .029, .0082), (60, .135, .028, .0080), (74, .090, .021, .0052), (84, .040, .012, .0022), (92, -.030, .006, .0008)], 1.0),
    ([(-6, .215, .012, .0014), (4, .180, .019, .0044), (12, .135, .022, .0058), (22, .085, .017, .0040), (34, .030, .009, .0016)], 1.0),
    # the extensors on the outside, running to the back of the hand
    ([(-24, .188, .012, .0016), (-26, .150, .021, .0052), (-22, .105, .021, .0050), (-12, .055, .015, .0030), (-2, .000, .009, .0016), (2, -.060, .006, .0010)], 1.0),
    ([(-54, .170, .012, .0012), (-56, .130, .017, .0036), (-54, .080, .015, .0028), (-46, .020, .009, .0012)], 1.0),
    # the flexors on the inside, from the knob of the elbow to the palm
    ([(176, .196, .014, .0014), (150, .168, .021, .0048), (136, .130, .022, .0060), (138, .085, .019, .0042), (152, .025, .011, .0018)], 1.0),
    ([(-172, .188, .016, .0020), (178, .150, .026, .0060), (176, .105, .025, .0058), (178, .055, .016, .0032), (180, -.010, .008, .0014)], 1.0),
    ([(-142, .172, .016, .0020), (-140, .130, .021, .0046), (-142, .080, .018, .0036), (-150, .020, .010, .0016)], 1.0),
]
ARM_BONES = [  # (angle, height, radius, thickness): elbow point, its two knobs, the bump on the little finger's side of the wrist
    (-92, .190, .0165, .0066), (-104, .172, .013, .0028), (-168, .197, .0135, .0044), (-14, .196, .0125, .0022), (-44, -.060, .0105, .0040), (98, -.066, .014, .0020),
    (-38, .176, .010, -.0026), (-126, .196, .010, -.0026), (90, .182, .017, -.0030), (30, -.050, .012, -.0012),
]
ARM_TENDONS = [
    ([(164, .020, .0030, .0004), (166, -.030, .0028, .0013), (168, -.078, .0026, .0014), (170, -.100, .0024, .0004)], 1.0),
    ([(144, .010, .0032, .0004), (142, -.035, .0030, .0012), (138, -.080, .0028, .0010)], 1.0),
    ([(-160, .010, .0034, .0004), (-158, -.040, .0032, .0012), (-156, -.085, .0030, .0010)], 1.0),
    ([(76, -.030, .0030, .0003), (70, -.065, .0028, .0012), (62, -.092, .0028, .0010)], 1.0),
    ([(90, .230, .0060, .0004), (92, .205, .0052, .0022), (96, .186, .0050, .0012)], 1.0),
    ([(-88, .262, .0100, .0004), (-90, .230, .0085, .0016), (-91, .206, .0080, .0012)], 1.0),
]
ARM_VEINS = [
    [(70, -.080), (58, -.040), (66, .010), (54, .055), (66, .100), (74, .145), (70, .190), (58, .235), (52, .300)],
    [(-170, -.060), (170, -.010), (160, .040), (168, .090), (150, .140), (128, .178), (140, .225), (150, .290)],
    [(74, .145), (92, .165), (110, .182), (128, .178)],
    [(20, -.085), (6, -.045), (14, .000), (-4, .045), (2, .090), (24, .120), (54, .128)],
    [(-4, .045), (-20, .020), (-30, -.030), (-22, -.085)],
    [(142, -.050), (130, .000), (138, .050), (120, .095), (110, .150), (110, .182)],
]
ARM_CREASES = [
    ([(58, .193), (78, .187), (96, .185), (118, .188), (134, .194)], .00045, .0021),
    ([(74, .180), (92, .176), (110, .177)], .00030, .0019),
    ([(116, -.074), (145, -.079), (175, -.080), (205, -.076), (226, -.070)], .0006, .0014),
    ([(124, -.084), (150, -.089), (180, -.090), (212, -.084)], .0005, .0014),
    ([(-112, .212), (-92, .216), (-72, .211)], .0006, .0013),
    ([(-116, .203), (-92, .206), (-68, .202)], .0007, .0013),
    ([(-114, .180), (-90, .176), (-70, .181)], .0006, .0013),
]

LEG_MUSCLES = [
    # the teardrop above the inside of the knee, its partner outside, and the middle one between them
    ([(-40, -.200, .036, .0040), (-44, -.280, .038, .0066), (-47, -.340, .036, .0100), (-46, -.378, .029, .0098), (-38, -.405, .016, .0044), (-28, -.420, .008, .0010)], 1.1),
    ([(52, -.200, .042, .0050), (50, -.270, .041, .0072), (45, -.320, .034, .0076), (37, -.360, .022, .0050), (28, -.392, .011, .0014)], 1.1),
    ([(2, -.200, .036, .0050), (2, -.280, .033, .0060), (1, -.325, .025, .0044), (0, -.360, .016, .0024), (0, -.395, .012, .0014)], 1.0),
    # the outer band, and the hamstrings that split into two cords behind the knee
    ([(86, -.200, .026, .0024), (84, -.300, .020, .0032), (80, -.370, .012, .0026), (72, -.430, .009, .0020), (62, -.470, .009, .0016)], 1.0),
    ([(150, -.200, .042, .0060), (146, -.290, .036, .0070), (136, -.350, .022, .0062), (126, -.400, .012, .0056), (118, -.445, .009, .0040), (112, -.480, .008, .0014)], 1.1),
    ([(-150, -.200, .042, .0060), (-148, -.290, .036, .0070), (-140, -.350, .021, .0062), (-130, -.400, .012, .0054), (-120, -.445, .010, .0036), (-108, -.485, .010, .0014)], 1.1),
    ([(-92, -.200, .036, .0040), (-92, -.300, .030, .0046), (-94, -.370, .021, .0040), (-92, -.430, .015, .0032), (-80, -.480, .013, .0016)], 1.0),
    # the two heads of the calf: just showing above a sock, and bare above a low one
    ([(152, -.455, .014, .0012), (152, -.500, .030, .0060), (150, -.560, .034, .0080), (150, -.605, .030, .0066), (154, -.645, .020, .0030), (160, -.690, .012, .0008)], 1.0),
    ([(-150, -.450, .014, .0012), (-150, -.495, .031, .0064), (-148, -.560, .036, .0084), (-148, -.620, .032, .0074), (-152, -.665, .022, .0036), (-160, -.710, .012, .0008)], 1.0),
    # beside the shin bone, and the flat muscle under the calf
    ([(34, -.500, .010, .0008), (32, -.545, .017, .0030), (28, -.600, .018, .0036), (22, -.660, .014, .0024), (14, -.720, .009, .0010)], 1.0),
    ([(100, -.520, .012, .0010), (100, -.580, .017, .0026), (104, -.650, .015, .0024), (110, -.715, .010, .0010)], 1.0),
]
LEG_BONES = [  # kneecap, the soft pads under it, the ends of the thigh bone, and the hollows round them
    (2, -.4360, .0240, .0074), (4, -.4220, .0190, .0026), (-24, -.4720, .0140, .0026), (28, -.4720, .0140, .0026), (-78, -.4400, .0230, .0040), (74, -.4420, .0200, .0030),
    (0, -.5060, .0130, .0044), (-42, -.4370, .0125, -.0034), (42, -.4370, .0125, -.0034), (0, -.3960, .0150, -.0024), (180, -.4350, .0220, -.0036), (0, -.4760, .0100, -.0010),
]
LEG_TENDONS = [([(1, -.462, .0100, .0010), (1, -.482, .0090, .0024), (1, -.505, .0100, .0014)], 1.0)]
LEG_VEINS = [
    [(-100, -.480), (-88, -.430), (-98, -.380), (-86, -.330), (-92, -.260)],
    [(172, -.480), (166, -.430), (176, -.390), (160, -.350)],
    [(60, -.300), (66, -.345), (58, -.390), (70, -.430)],
    [(-72, -.560), (-64, -.600), (-74, -.645), (-62, -.700)],
]
LEG_CREASES = [
    ([(138, -.4430), (160, -.4400), (182, -.4415), (204, -.4390), (224, -.4430)], .0007, .0019),
    ([(150, -.4560), (175, -.4540), (200, -.4560)], .0006, .0015),
    ([(-24, -.4120), (0, -.4090), (26, -.4120)], .0006, .0016),
    ([(-20, -.4030), (4, -.4000), (24, -.4030)], .0004, .0015),
    ([(-26, -.4580), (-6, -.4625), (16, -.4620), (30, -.4575)], .0006, .0015),
]


class Limb:
    """One limb laid flat: `place` maps the skin to it, `points` maps it back onto the skin."""

    def __init__(self, axis, bottom, top, front, muscles, bones, tendons, veins, creases, seed):
        self.axis, self.bottom, self.top, self.front, self.seed = axis, bottom, top, front, seed
        self.muscles, self.bones, self.tendons, self.veins, self.creases = muscles, bones, tendons, veins, creases

    def place(self, p):
        x, z = np.abs(p[:, 0]) - self.axis[0], p[:, 2] - self.axis[1]
        return (np.arctan2(x, z) if self.front else np.arctan2(z, x)), p[:, 1]

    def fit(self, p):
        """Learn the radius of the bare limb from its own points."""
        a, y = self.place(p)
        r = np.hypot(np.abs(p[:, 0]) - self.axis[0], p[:, 2] - self.axis[1])
        at = np.concatenate([np.stack([a + k, y * 9], 1) for k in (-2 * np.pi, 0, 2 * np.pi)])
        rows, columns = round((self.top - self.bottom) * 375), 180
        gy, ga = np.meshgrid(np.linspace(self.bottom, self.top, rows), np.linspace(-np.pi, np.pi, columns, endpoint=False), indexing="ij")
        grid = LinearNDInterpolator(at, np.tile(r, 3))(np.stack([ga.ravel(), gy.ravel() * 9], 1)).reshape(rows, columns)
        # Rows past the last ring of points repeat the nearest whole one.
        whole = np.flatnonzero(np.isfinite(grid).all(1))
        grid = grid[whole[np.abs(np.arange(rows)[:, None] - whole).argmin(1)]]
        self.radius = gaussian_filter(grid, (1.5, 2.5), mode=("nearest", "wrap"))

    def points(self, a, y):
        """Where an angle and a height lie on the skin."""
        rows, columns = self.radius.shape
        at = [(np.clip(y, self.bottom, self.top) - self.bottom) / (self.top - self.bottom) * (rows - 1), (a / (2 * np.pi) + .5) % 1 * columns]
        r = map_coordinates(self.radius, at, order=1, mode="grid-wrap")
        x, z = (np.sin(a), np.cos(a)) if self.front else (np.cos(a), np.sin(a))
        return np.stack([self.axis[0] + r * x, y, self.axis[1] + r * z], -1)

    def strand(self, points, per=500):
        """A smooth path through the points, unwrapped, as samples on the skin with widths and heights."""
        points = np.array(points, float)
        points[:, 0] = np.unwrap(np.radians(points[:, 0]))
        t = np.r_[0, np.cumsum(np.hypot(np.diff(points[:, 0]) * .045, np.diff(points[:, 1])))]
        s = np.linspace(0, t[-1], per)
        q = np.stack([PchipInterpolator(t, c)(s) for c in points.T], 1)
        return self.points(q[:, 0], q[:, 1]), q

    def forms(self, p):
        """Muscles and bones: height over the bare limb at points on the skin."""
        h = np.zeros(len(p))
        for points, sharp in self.muscles:
            on, q = self.strand(points)
            d, i = cKDTree(on).query(p)
            w, high = q[i, 2], q[i, 3]
            belly = np.clip(1 - (d / (w * 1.26)) ** 2, 0, 1) ** (1.35 / sharp)
            # Bellies meet in a groove, softened a little by the skin over it.
            a, b = h, high * belly
            k = .0016
            m = np.clip(.5 + .5 * (a - b) / k, 0, 1)
            h = b * (1 - m) + a * m + k * m * (1 - m) * (np.maximum(a, b) > 1e-6)
        for a, y, r, high in self.bones:
            c = self.points(np.radians([a]), np.array([y]))[0]
            d = np.linalg.norm(p - c, axis=1) / r
            h += high * np.exp(-1.15 * d ** 2.4)
        return h

    def detail(self, p, y):
        """Tendons, veins, creases and the skin itself: too fine for the mesh. Returns height and tone."""
        h, tone = np.zeros(len(p)), np.zeros(len(p))
        for points, _ in self.tendons:
            on, q = self.strand(points)
            d, i = cKDTree(on).query(p)
            h += q[i, 3] * np.exp(-(d / q[i, 2]) ** 2)
        wander = np.stack([noise(p, .022, self.seed + k) for k in range(3)], 1) * .0075
        for path in self.veins:
            on, _ = self.strand([(a, b, 0, 0) for a, b in path], 500)
            ends = cKDTree(on[[0, -1]]).query(p)[0]
            d = cKDTree(on).query(p + wander)[0]
            swell = ease(0, .03, ends) * np.clip(.62 + 1.5 * noise(p, .055, self.seed + 5), .08, 1)
            h += .00052 * swell * np.exp(-(d / .0024) ** 2)
            tone -= .13 * swell * np.exp(-(d / .0032) ** 2)
        for path, deep, wide in self.creases:
            on, _ = self.strand([(a, b, 0, 0) for a, b in path], 500)
            ends = cKDTree(on[[0, -1]]).query(p)[0]
            d = cKDTree(on).query(p + wander * .5)[0]
            fade = ease(0, .014, ends)
            h -= deep * fade * np.exp(-(d / wide) ** 2)
            tone -= deep * 300 * fade * np.exp(-(d / (wide * 1.5)) ** 2)
        h += .00042 * noise(p, .0075, self.seed + 11) + .00055 * noise(p, .017, self.seed + 12)
        # Blood and sun never colour skin evenly, and fine hair streaks it down the limb.
        tone += .46 * noise(p, .030, self.seed + 21) + .34 * noise(p, .011, self.seed + 22) + .16 * noise(p, .0045, self.seed + 23) + .30 * noise(p * [1, .22, 1], .0024, self.seed + 24)
        return h, tone


ARM = Limb((.197, .024), -.090, .360, False, ARM_MUSCLES, ARM_BONES, ARM_TENDONS, ARM_VEINS, ARM_CREASES, 3)
LEG = Limb((.108, .008), -.730, -.240, True, LEG_MUSCLES, LEG_BONES, LEG_TENDONS, LEG_VEINS, LEG_CREASES, 40)
MESH = .0065  # what is finer than this, in metres, is left to the picture

tables = {}


def noise(p, size, seed=0):
    """Smooth value noise, about -0.5 to 0.5."""
    if seed not in tables:
        tables[seed] = np.random.default_rng(900 + seed).random((32, 32, 32)) - .5
    q = p / size + 7.31 * (seed + 1)
    return map_coordinates(tables[seed], q.T % 32, order=3, mode="grid-wrap", prefilter=False) * 2.2


def flat(limb, rows, columns, margin=0, span=None):
    """Every pixel of a limb's chart: its angle, height and point on the skin."""
    bottom, top = span or (limb.bottom, limb.top)
    a = ((np.arange(-margin, columns + margin) + .5) / columns - .5) * 2 * np.pi
    y = bottom + (np.arange(rows) + .5) / rows * (top - bottom)
    yy, aa = np.meshgrid(y, a, indexing="ij")
    return aa, yy, limb.points(aa.ravel(), yy.ravel())


def split(limb, columns=320):
    """The limb's forms in two layers: what the mesh can carry, and what is left for the picture."""
    rows = round((limb.top - limb.bottom) * 1405)
    aa, yy, p = flat(limb, rows, columns)
    full = limb.forms(p).reshape(rows, columns)
    across = 2 * np.pi * limb.radius.mean() / columns
    up = (limb.top - limb.bottom) / rows
    broad = gaussian_filter(full, (MESH / up, MESH / across), mode=("nearest", "wrap"))
    limb.broad, limb.fine = broad, gaussian_filter(full, (.0024 / up, .0024 / across), mode=("nearest", "wrap")) - broad


def lookup(limb, layer, a, y):
    rows, columns = layer.shape
    return map_coordinates(layer, [np.clip((y - limb.bottom) / (limb.top - limb.bottom) * rows - .5, 0, rows - 1), (a / (2 * np.pi) + .5) % 1 * columns - .5], order=1, mode="grid-wrap")


# The neck is no simple tube, so its cords are laid straight through space:
# (from, to, radius, thickness) for the left side.
NECK = [
    ((.063, .632, .018), (.013, .486, .078), .0135, .0052),   # the strap from behind the ear to the breastbone
    ((.050, .590, .000), (.060, .500, -.020), .0220, .0030),  # the slope of the shoulder muscle
]
THROAT = [((0, .566, .076), .0125, .0034), ((0, .552, .078), .0090, .0016)]  # Adam's apple


def neck_height(p):
    q = p * [1, 1, 1]
    q[:, 0] = np.abs(q[:, 0])
    h = np.zeros(len(p))
    for a, b, r, high in NECK:
        a, b = np.array(a), np.array(b)
        t = np.clip((q - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
        d = np.linalg.norm(q - a - t[:, None] * (b - a), axis=1)
        h += high * np.exp(-(d / r) ** 2) * ease(0, .16, t)
    for c, r, high in THROAT:
        h += high * np.exp(-(np.linalg.norm(p - c, axis=1) / r) ** 2)
    return h * ease(.622, .596, p[:, 1])


def weld(points):
    return np.unique(np.round(points, 6), axis=0, return_inverse=True)[1].ravel()


def face_normals(points, faces, ids):
    """Smooth normals that ignore the seams of the skin texture."""
    n = np.cross(points[faces[:, 1]] - points[faces[:, 0]], points[faces[:, 2]] - points[faces[:, 0]])
    out = np.zeros((ids.max() + 1, 3))
    for k in range(3):
        np.add.at(out, ids[faces[:, k]], n)
    return unit(out)[ids]


def refine(body, morphs, weights, faces, chosen):
    """Halve every edge of the chosen triangles, and close the gap to their neighbours."""
    ids = weld(body["position"])
    key = lambda a, b: (min(ids[a], ids[b]), max(ids[a], ids[b]))
    cut = {key(t[k], t[(k + 1) % 3]) for t in faces[chosen] for k in range(3)}
    count, made, pairs, out = len(ids), {}, [], []

    def middle(a, b):
        e = (min(a, b), max(a, b))
        if e not in made:
            made[e] = count + len(pairs)
            pairs.append(e)
        return made[e]

    for t in faces:
        m = [middle(t[k], t[(k + 1) % 3]) if key(t[k], t[(k + 1) % 3]) in cut else -1 for k in range(3)]
        n = sum(v >= 0 for v in m)
        if n == 0:
            out.append(tuple(t))
        elif n == 3:
            out += [(t[0], m[0], m[2]), (m[0], t[1], m[1]), (m[2], m[1], t[2]), (m[0], m[1], m[2])]
        else:
            k = next(k for k in range(3) if (m[k] >= 0 and (n == 1 or m[(k + 1) % 3] >= 0)))
            a, b, c, x, y = t[k], t[(k + 1) % 3], t[(k + 2) % 3], m[k], m[(k + 1) % 3]
            out += [(a, x, c), (x, b, c)] if n == 1 else [(x, b, y), (a, x, y), (a, y, c)]
    a, b = np.array(pairs).T
    p, n = body["position"].astype(float), unit(body["normal"] / 127.0)
    mid, half = (p[a] + p[b]) / 2, (p[b] - p[a]) / 2
    # Bend the new points out to the curve that the two normals describe.
    lift = ((half * n[a]).sum(1, keepdims=True) * n[a] - (half * n[b]).sum(1, keepdims=True) * n[b]) / 4
    body["position"] = np.concatenate([p, mid - lift]).astype("<f4")
    body["normal"] = np.concatenate([body["normal"], np.round(unit(n[a] + n[b]) * 127).astype("i1")])
    body["uv"] = np.concatenate([body["uv"], (body["uv"][a] + body["uv"][b]) / 2]).astype("<f4")
    body["part"] = np.concatenate([body["part"], body["part"][a]])
    body["detail"] = np.concatenate([body["detail"], ((body["detail"][a].astype(int) + body["detail"][b]) // 2).astype("u1")])
    for name in morphs:
        morphs[name] = np.concatenate([morphs[name], np.round((morphs[name][a].astype(int) + morphs[name][b]) / 2).astype("<i2")])
    weights = np.concatenate([weights, (weights[a] + weights[b]) / 2])
    top = np.argsort(-weights[count:], 1)[:, :4]
    w = np.take_along_axis(weights[count:], top, 1)
    w = np.round(w / w.sum(1, keepdims=True) * 255).astype(int)
    w[:, 0] += 255 - w.sum(1)
    body["skinIndex"] = np.concatenate([body["skinIndex"], top.astype("u1")])
    body["skinWeight"] = np.concatenate([body["skinWeight"], w.astype("u1")])
    return weights, np.array(out, faces.dtype)


def on_limb(p, hand):
    """Which points are bare arm, bare leg and neck."""
    ax = np.abs(p[:, 0])
    return (ax > .13) & (p[:, 1] > -.105) & (p[:, 1] < .42) & (hand < 128), (p[:, 1] < -.215) & (p[:, 1] > -.62) & (ax < .2), (ax < .11) & (p[:, 1] > .47) & (p[:, 1] < .635)


def sculpt(body, morphs, weights, levels):
    """Shape the arms, legs and neck. Changes the body in place; returns its new weights and levels."""
    skin = body["part"][:, 0] == 0
    p = body["position"].astype(float)
    arm, leg, _ = (w & skin for w in on_limb(p, body["detail"][:, 1]))
    ARM.fit(p[arm])
    # The body has no skin inside its socks, which stand 4 mm off the calf.
    shell = (body["part"][:, 0] == 3) & (p[:, 1] < -.565) & (p[:, 1] > -.80) & (np.abs(p[:, 0]) < .2)
    LEG.fit(np.concatenate([p[leg], p[shell] - unit(body["normal"][shell] / 127.0) * .004]))
    for limb in (ARM, LEG):
        split(limb)
    near = levels[0]
    c, hand = p[near].mean(1), body["detail"][near, 1].max(1)
    a, l, _ = on_limb(c, hand)
    # Only what shows between the kit's edges gets the finer mesh.
    chosen = skin[near[:, 0]] & ((a & (c[:, 1] < .285) & (c[:, 1] > -.065)) | (l & (c[:, 1] < -.272) & (c[:, 1] > -.490)))
    weights, near = refine(body, morphs, weights, near, chosen)
    levels = [near, *levels[1:]]

    skin = body["part"][:, 0] == 0
    p = body["position"].astype(float)
    ids = weld(p)
    faces = near[skin[near[:, 0]]]
    before = face_normals(p, faces, ids)
    arm, leg, neck = (w & skin for w in on_limb(p, body["detail"][:, 1]))
    high = np.zeros(len(p))
    for limb, w in ((ARM, arm), (LEG, leg)):
        high[w] = lookup(limb, limb.broad, *limb.place(p[w]))
    y = p[:, 1]
    # The kit is cut for the bare limb, so the muscles fade away under its edges.
    high *= np.where(arm, ease(-.098, -.070, y) * ease(.292, .246, y), ease(-.520, -.480, y) * ease(-.240, -.275, y))
    high[neck] = neck_height(p[neck])
    direction = unit(body["normal"] / 127.0)
    # The same point can appear on both sides of a texture seam.
    total = np.zeros((ids.max() + 1, 3))
    np.add.at(total, ids, direction * skin[:, None])
    direction = unit(total[ids])
    q = p + direction * high[:, None]
    after = face_normals(q, faces, ids)
    moved = np.zeros(ids.max() + 1, bool)
    np.logical_or.at(moved, ids[faces[np.abs(high[faces]).max(1) > 0].ravel()], True)
    moved = moved[ids] & skin
    body["position"] = q.astype("<f4")
    body["normal"][moved] = np.round(unit(body["normal"][moved] / 127.0 + after[moved] - before[moved]) * 127).astype("i1")
    # A stronger player shows more of it, and a heavier one less.
    limbs = arm | leg
    push = direction[limbs] * high[limbs, None] / 1e-5
    morphs["muscle"][limbs] = np.round(morphs["muscle"][limbs] + .55 * push).astype("<i2")
    morphs["mass"][limbs] = np.round(morphs["mass"][limbs] - .35 * push).astype("<i2")
    print("sculpted", int(limbs.sum()), "limb points and", int(neck.sum()), "of the neck, by up to", round(float(high.max()), 4), "m;", len(faces), "skin triangles close up")
    return weights, levels


# --- the flat pictures -------------------------------------------------------------------
# Where each chart lies in the kit's shared picture, in metres: x, y, width, height.
CHARTS = {"arm": (1.160, 1.082, .290, .425), "leg": (.022, 1.359, .420, .152), "calf": (.476, 1.376, .330, .130), "hand": (.840, 1.334, .185, .172)}
SPANS = {"arm": (-.090, .360), "leg": (-.560, -.240), "calf": (-.730, -.560)}  # the heights each covers
HAND = (.018, .140, -.260, -.090)  # the back of the hand is flat: middle, width, bottom and top
KNUCKLES = [(-.030, -.168), (-.009, -.182), (.011, -.191), (.034, -.190)]


def hand_detail(z, y):
    p = np.stack([z * 0, y, z], 1)
    h, tone = np.zeros(len(z)), np.zeros(len(z))
    for i, (kz, ky) in enumerate(KNUCKLES):
        a, b = np.array([.012 + (kz - .012) * .22, -.095]), np.array([kz, ky + .006])
        t = np.clip(((np.stack([z, y], 1) - a) @ (b - a)) / ((b - a) @ (b - a)), 0, 1)
        d = np.linalg.norm(np.stack([z, y], 1) - a - t[:, None] * (b - a), axis=1)
        h += .00075 * np.exp(-(d / .0030) ** 2) * ease(0, .3, t) * ease(1.05, .8, t)
        near = np.hypot(z - kz, (y - ky) * .9)
        h += .0010 * np.exp(-(near / .0080) ** 2)
        tone -= .30 * np.exp(-(near / .0085) ** 2)
        for k in (-1, 0, 1):
            line = np.abs(y - ky - .0030 * k - .10 * (z - kz) ** 2 / .01)
            h -= .00022 * np.exp(-(line / .0010) ** 2) * np.exp(-((z - kz) / .0055) ** 2)
    for i, (z0, y0, z1, y1) in enumerate([(.026, -.096, .029, -.168), (.028, -.136, .008, -.166), (-.004, -.112, -.013, -.166)]):
        t = np.clip(((z - z0) * (z1 - z0) + (y - y0) * (y1 - y0)) / ((z1 - z0) ** 2 + (y1 - y0) ** 2), 0, 1)
        d = np.hypot(z - z0 - t * (z1 - z0) + .010 * noise(p, .020, 60 + i), y - y0 - t * (y1 - y0))
        h += .00050 * np.exp(-(d / .0024) ** 2)
        tone -= .12 * np.exp(-(d / .0030) ** 2)
    h += .00030 * noise(p, .0045, 70)
    return h, tone + .28 * noise(p, .018, 71) + .24 * noise(p, .006, 72)


def draw(metres, pixels):
    """Yield rows, columns and colours of every chart, for a picture `metres` across."""
    size = pixels / metres
    margin = 9
    for name, (x, y, w, h) in CHARTS.items():
        columns, rows = round(w * size), round(h * size)
        left, bottom = round(x * size), round(y * size)
        if name == "hand":
            c = np.arange(-margin, columns + margin)
            r = np.arange(-margin, rows + margin)
            yy, zz = np.meshgrid(HAND[2] + (r + .5) / rows * (HAND[3] - HAND[2]), HAND[0] + ((c + .5) / columns - .5) * HAND[1], indexing="ij")
            high, tone = (v.reshape(yy.shape) for v in hand_detail(zz.ravel(), yy.ravel()))
            across, up = np.full(yy.shape, HAND[1] / columns), (HAND[3] - HAND[2]) / rows
        else:
            limb, span = ARM if name == "arm" else LEG, SPANS[name]
            aa, yy, p = flat(limb, rows, columns, margin, span)
            high, tone = (v.reshape(yy.shape) for v in limb.detail(p, yy.ravel()))
            # Shallow muscle edges would drown in a match, so they are drawn a little deeper.
            high = high + 1.35 * lookup(limb, limb.fine, aa.ravel(), yy.ravel()).reshape(yy.shape)
            grid = p.reshape(*yy.shape, 3)
            across, up = np.linalg.norm(np.gradient(grid, axis=1), axis=2), (span[1] - span[0]) / rows
            c, r = np.arange(-margin, columns + margin), np.arange(rows)
        slope = np.stack([-np.gradient(high, axis=1) / across, -np.gradient(high, axis=0) / up], -1)
        slope /= np.sqrt(1 + (slope ** 2).sum(-1, keepdims=True))
        tone = np.clip(tone - 90 * np.clip(gaussian_filter(high, 4) - high, 0, .004), -1, 1)
        colour = np.concatenate([slope * .5 + .5, (.75 + TONE_DEPTH * tone)[..., None]], -1)
        rr, cc = np.meshgrid(r + bottom, c + left, indexing="ij")
        yield pixels - 1 - rr.ravel(), cc.ravel(), np.clip(colour.reshape(-1, 3), 0, 1)
