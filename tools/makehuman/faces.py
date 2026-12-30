# Give the match athlete a face that moves: expressions, teeth, tongue and lashes.
#
#   python3 tools/makehuman/faces.py [--from <dir with the athlete.bin and .json of kit.py>] [--units]
#
# MakeHuman comes with small movements of the face ("expression units"), such
# as one eyebrow going up. A real expression is many of them at once, so each
# line of FACES mixes a few, and the game mixes those. `--units` writes the
# single movements in their place, to look at them one by one.
import gzip, json, os, subprocess, sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

HERE = Path(__file__).resolve().parent
HOME = HERE.parents[1] / "src/screens/career/live/three/maps/athlete"
SOURCE = Path(sys.argv[sys.argv.index("--from") + 1]) if "--from" in sys.argv else HOME
WORK = Path(os.environ.get("FSW_MH_WORK", "/tmp/fsw-makehuman"))
BPY = os.environ.get("FSW_BPY_PYTHON", "/tmp/bpyenv/bin/python")
BLENDER = Path.home() / ".config/blender/5.3/extensions"
UNITS = BLENDER / "user_default/mpfb/data/targets/expression/units"
ASSETS = BLENDER / ".user/user_default/mpfb/data"
RACE = {"african": 0.2, "asian": 0.2, "caucasian": 0.6}  # as in build.py
HIP = 0.967
BROWS, TEETH, TONGUE, LASHES = 6, 7, 8, 9
DROP = 0.004
SLOTS = {LASHES: 10, TEETH: 11}


def both(name, weight):
    a, b = name.split("-", 1)
    return {f"{a}-left-{b}": weight * 1.07, f"{a}-right-{b}": weight * 0.93}


def pair(**weights):
    """Both sides at once: brow_down=1 is eyebrows-left-down and eyebrows-right-down."""
    out = {}
    for short, weight in weights.items():
        name = dict(closed="eye-closure", wide="eye-opened-up", squint="eye-slit", brow_down="eyebrows-down", brow_in="eyebrows-inner-up",
                    brow_out="eyebrows-extern-up", brow_up="eyebrows-up", flare="nose-dilatation", sneer="nose-elevation")[short]
        out.update(both(name, weight))
    return out


# The left and right side differ a little, because no real face is even.
FACES = {
    "blink": {"eye-left-closure": 1, "eye-right-closure": 1},
    "smile": {**pair(squint=0.2, brow_in=0.2, brow_out=0.15, brow_up=0.1), "mouth-corner-puller": 0.75, "mouth-retraction": 0.15},
    "joy": {**pair(squint=0.27, brow_in=0.3, brow_up=0.4, brow_out=0.2), "mouth-corner-puller": 0.75, "mouth-upward-retraction": 0.6, "mouth-open": 0.32},
    "roar": {**pair(squint=0.35, brow_down=0.2, brow_in=0.2, sneer=0.25, flare=0.5), "mouth-open": 0.6, "mouth-corner-puller": 0.4, "mouth-elevation": 0.4, "neck-platysma": 0.4},
    "anger": {**pair(squint=0.28, brow_down=1, sneer=0.3, flare=0.6), "mouth-compression": 0.3, "mouth-depression": 0.45},
    "sad": {**pair(squint=0.2, brow_in=1), "mouth-depression": 0.6, "mouth-eversion": 0.2},
    "pain": {**pair(squint=0.7, brow_down=0.6, brow_in=0.4, sneer=0.5), "mouth-depression-retraction": 0.35, "mouth-elevation": 0.35, "mouth-corner-puller": 0.25},
    "tired": {**pair(squint=0.28, brow_in=0.45), "mouth-open": 0.34},
    "focus": {**pair(squint=0.2, brow_down=0.4), "mouth-compression": 0.2},
    "shock": {**pair(wide=0.6, brow_up=0.9, brow_in=0.4), "mouth-open": 0.5},
}

meta = json.loads((SOURCE / "athlete.json").read_text())
if "faces" in meta:
    sys.exit("Expected the output of kit.py, without faces")
data = (SOURCE / "athlete.bin").read_bytes()


def read(offset, dtype, width):
    return np.frombuffer(data, dtype, meta["count"] * width, offset).reshape(-1, width).copy()


# --- the head as MakeHuman has it ----------------------------------------------
WORK.mkdir(parents=True, exist_ok=True)
if not (WORK / "head.json").exists():
    spec = dict(out=str(WORK / "head"), assets=[["eyes", "low-poly"], ["eyebrows", "eyebrow001"], ["teeth", "teeth_base"],
                                                ["tongue", "tongue01"], ["eyelashes", "eyelashes01"]])
    subprocess.run([BPY, "-I", str(HERE / "build.py"), "--", json.dumps(spec)], check=True, capture_output=True)
head = json.loads((WORK / "head.json").read_text())
objects = {o["name"]: o for o in head["objects"]}
SCALE = (HIP - 0.018) / ((head["joints"]["thigh_r"][0][2] + head["joints"]["thigh_l"][0][2]) / 2)


def load(name):
    p = np.load(objects[name]["base"] + "_pos.npy").astype(float)
    return np.stack([p[:, 0], p[:, 2], -p[:, 1]], 1) * SCALE - [0, HIP, 0]


def corners(name):
    base = objects[name]["base"]
    return np.load(base + "_corner_v.npy").reshape(-1, 3), np.load(base + "_corner_uv.npy").reshape(-1, 3, 2)


def bindings(folder):
    """An asset hangs from three points of the body and its helpers. Give their numbers and shares."""
    lines = next((ASSETS / folder).glob("*.mhclo")).read_text().splitlines()
    rows, on = [], False
    for line in lines:
        bits = line.split()
        if bits[:1] == ["verts"]:
            on = True
        elif on and len(bits) in (1, 9) and bits[0].isdigit():
            f = [float(b) for b in bits]
            rows.append((f[:3], f[3:6]) if len(f) == 9 else ((f[0],) * 3, (1, 0, 0)))
        elif on and rows:
            break
    return np.array([r[0] for r in rows], int), np.array([r[1] for r in rows])


def unit(name):
    """How far each point of the body goes, in metres. The files are in decimetres."""
    move = np.zeros((19158, 3))
    for race, share in RACE.items():
        for line in gzip.open(UNITS / race / f"{name}.target.gz", "rt"):
            bits = line.split()
            if len(bits) == 4 and bits[0].isdigit():
                move[int(bits[0])] += share * np.array([float(b) for b in bits[1:]])
    return move * 0.1 * SCALE


NAMES = sorted(f.name.split(".")[0] for f in (UNITS / "caucasian").glob("*.gz"))
if "--units" in sys.argv:
    FACES = {n: {n: 1.0} for n in NAMES}
units = {n: unit(n) for n in NAMES}
moves = {k: sum(w * units[n] for n, w in mix.items()) for k, mix in FACES.items()}

body = load("body")
body_faces, _ = corners("body")


def unit_length(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def normals(p, t):
    fn = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    vn = np.zeros_like(p)
    for k in range(3):
        np.add.at(vn, t[:, k], fn)
    return unit_length(vn)


# --- what the game has already -------------------------------------------------
columns = {"position": ("<f4", 3), "normal": ("i1", 3), "uv": ("<f4", 2), "skinIndex": ("u1", 4), "skinWeight": ("u1", 4),
           "part": ("u1", 1), "detail": ("u1", 4)}
arrays = {k: read(meta[k], *kind) for k, kind in columns.items()}
morphs = {m["name"]: read(m["offset"], "<i2", 3) for m in meta["morphs"]}
pos, part = arrays["position"].astype(float), arrays["part"][:, 0]
count = len(pos)

# --- teeth ---------------------------------------------------------------------------
# MakeHuman's teeth are 7,000 triangles and get ragged with fewer. Ours are two
# bent strips along the same arch, with the teeth and gums drawn on them.
WIDTHS = [[8.5, 6.6, 7.6, 7, 6.8, 10], [5.4, 6, 6.9, 7, 7.1, 11]]  # from the middle tooth to the first molar, upper and lower, in mm
CROWN, STRIP, COLUMNS = [0.0098, 0.0085], 0.015, 14  # metres
BITE, MIDDLE = 0.6145, 0.090  # height of the bite at the front, and the middle of the arch


def arches(p, t):
    """Two strips on the outside of the teeth `p`: places, normals, triangles, picture places and the nearest point of `p`."""
    around, out = np.arctan2(p[:, 0], p[:, 2] - MIDDLE), np.hypot(p[:, 0], p[:, 2] - MIDDLE)
    links = coo_matrix((np.ones(len(t) * 2), (t[:, [0, 1]].T.ravel(), t[:, [1, 2]].T.ravel())), shape=(len(p),) * 2)
    piece = connected_components(links, directed=False)[1]
    teeth = np.flatnonzero(np.bincount(piece) < 100)  # each is a piece of its own, and the gums are one big one
    points, looks, faces, places, near = [], [], [], [], []
    for lower in (0, 1):
        row = np.isin(piece, [k for k in teeth if (p[piece == k, 1].mean() < 0.6172) == bool(lower)])
        bins = np.radians(np.arange(0, 57, 8))
        reach = [out[row & (abs(abs(around) - a) < 0.08)].max() for a in bins]
        arch = lambda a: np.interp(abs(a), bins, reach)
        a = np.linspace(-1.4, 1.4, 400)
        line = np.stack([np.sin(a), np.cos(a)], 1) * arch(a)[:, None]
        length = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
        half = sum(WIDTHS[lower]) / 1000
        at = np.interp(np.linspace(-half, half, COLUMNS + 1) + length[-1] / 2, length, a)
        x, z = np.sin(at) * arch(at), np.cos(at) * arch(at)
        side = np.stack([-np.gradient(z), np.gradient(x)], 1)
        side = side[:, [0, 1]] / np.linalg.norm(side, axis=1, keepdims=True)
        jaw, bite = np.flatnonzero(row), BITE + 0.003 * (at / 1.2) ** 2
        for up in (0, 1):
            y = bite + 0.001 - STRIP * (1 - up) if lower else bite + STRIP * up
            points.append(np.stack([x, y, z + MIDDLE], 1))
            near.append(jaw[cKDTree(p[jaw]).query(points[-1])[1]])
            looks.append(np.stack([side[:, 0], np.full(len(x), 0.1), side[:, 1]], 1))
            places.append(np.stack([np.linspace(0, 1, len(x)), np.full(len(x), (0 if lower else 0.5) + 0.5 * up)], 1))
        first = lower * 2 * (COLUMNS + 1)
        for i in range(COLUMNS):
            a0, b0 = first + i, first + i + COLUMNS + 1
            faces += [[a0, a0 + 1, b0], [a0 + 1, b0 + 1, b0]]
    q, faces, places = np.concatenate(points), np.array(faces), np.concatenate(places)
    return q, unit_length(np.concatenate(looks)), faces, places[faces], np.concatenate(near)


def teeth_picture():
    big = 4
    image = Image.new("RGBA", (512 * big, 512 * big), (118, 42, 40, 255))
    draw = ImageDraw.Draw(image)
    for lower in (0, 1):
        # The upper teeth hang in the top half; the lower ones stand in the bottom half.
        scale, half = 256 * big / STRIP, sum(WIDTHS[lower]) / 1000
        wide = 512 * big / (2 * half)
        tip = 256 * big
        gap = (0, tip - 0.0045 * scale, 512 * big, tip) if not lower else (0, tip, 512 * big, tip + 0.0045 * scale)
        draw.rectangle(gap, fill=(60, 20, 18, 0))
        x = half
        for side in (1, -1):
            x = half
            for k, width in enumerate(WIDTHS[lower]):
                x0, x1 = sorted((x * wide, (x + side * width / 1000) * wide))
                short = [0, 0.0009, 0.0002, 0.0008, 0.0012, 0.0014][k] if not lower else 0.0003 * (k % 2)
                y0, y1 = (tip - CROWN[0] * scale, tip - short * scale) if not lower else (tip + short * scale, tip + CROWN[1] * scale)
                for inset, light in ((0, 0.5), (0.03, 0.8), (0.08, 0.92), (0.16, 0.97), (0.26, 1)):
                    d = inset * (x1 - x0)
                    colour = tuple(int(c * light * (1 - 0.05 * k)) for c in (250, 240, 218))
                    draw.rounded_rectangle((x0 + d, y0 + d, x1 - d, y1 - d), radius=0.26 * (x1 - x0), fill=(*colour, 255))
                x += side * width / 1000
    return image.resize((512, 512), Image.LANCZOS)


# --- the parts that are new ------------------------------------------------------
skin = np.flatnonzero((part == 0) & (pos[:, 1] > 0.52))
to_skin = cKDTree(pos[skin])
levels = {TEETH: [1, 1, 1, 0], TONGUE: [0.1, 0.1, 0, 0], LASHES: [0.3, 0.3, 0, 0]}
added, extra_index = [], [[], [], [], []]
node = WORK / "node"
if not (node / "node_modules/meshoptimizer").is_dir():
    subprocess.run(["npm", "install", "--silent", "--prefix", str(node), "meshoptimizer@1.3.0"], check=True)


def simplify(points, faces, ratios, lock=False):
    job = [dict(name="", positions=points.ravel().round(6).tolist(), indices=faces.ravel().tolist(), ratios=ratios, lock=lock)]
    (WORK / "face_in.json").write_text(json.dumps(job))
    subprocess.run(["node", str(HERE / "lod.mjs"), str(node), str(WORK / "face_in.json"), str(WORK / "face_out.json")], check=True)
    return [np.array(l, int) for l in json.loads((WORK / "face_out.json").read_text())[0]]


start = count
for kind, name, folder in ((TEETH, "teeth/teeth_base", "teeth/teeth_base"), (TONGUE, "tongue/tongue01", "tongue/tongue01"),
                           (LASHES, "eyelashes/eyelashes01", "eyelashes/eyelashes01")):
    p, (t, uv) = load(name), corners(name)
    n = normals(p, t)
    ids, shares = bindings(folder)
    if kind == TEETH:
        p, n, t, uv, near = arches(p, t)
        ids, shares = ids[near], shares[near]
    # One vertex for each place in the picture that a point has.
    key, where = np.unique(np.column_stack([t.ravel(), np.round(uv.reshape(-1, 2) * 4096).astype(int)]), axis=0, return_inverse=True)
    owner, faces = key[:, 0], where.reshape(-1, 3)
    if kind == LASHES:  # only the upper ones; a man's lower lashes look like make-up
        faces = faces[key[faces, 2].mean(1) >= 2048]
    lists = simplify(p[owner], faces, levels[kind])
    kept = np.unique(np.concatenate(lists))
    place = np.full(len(owner), -1)
    place[kept] = np.arange(len(kept)) + start
    owner, coords = owner[kept], key[kept, 1:] / 4096
    for into, l in zip(extra_index, lists):
        into.append(place[l])
    if kind != TONGUE:  # their pictures go in free places of the shared one
        at = SLOTS[kind]
        coords = np.stack([(at % 4 + coords[:, 0] * 0.996 + 0.002) / 4, 1 - (at // 4 + 1 - (coords[:, 1] * 0.996 + 0.002)) / 4], 1)
    # MakeHuman's upper teeth end above the lips, so an open mouth shows only the
    # lower ones. Lower them all to where they are in a real mouth.
    p = p - ([0, 0, 0] if kind == LASHES else [0, DROP, 0.0012])
    near = skin[to_skin.query(p[owner])[1]]
    side = dict(position=p[owner].astype("<f4"), normal=np.round(n[owner] * 127).astype("i1"), uv=coords.astype("<f4"),
                skinIndex=np.tile(np.array([2, 0, 0, 0], np.uint8), (len(kept), 1)),
                skinWeight=np.tile(np.array([255, 0, 0, 0], np.uint8), (len(kept), 1)),
                part=np.full((len(kept), 1), kind, np.uint8), detail=np.zeros((len(kept), 4), np.uint8))
    added.append((side, {k: m[near] for k, m in morphs.items()}, ids[owner], shares[owner]))
    start += len(kept)

# --- the mouth is dark ---------------------------------------------------------------
# `detail.x` of the skin is 1 on the outside and 0 inside the mouth, behind the lips.
mouth = np.flatnonzero((part == 0) & (abs(pos[:, 0]) < 0.045) & (pos[:, 1] > 0.54) & (pos[:, 1] < 0.655) & (pos[:, 2] > 0.02))
grid, front = np.round(pos[mouth, :2] / 0.002).astype(int), {}
for (a, b), z in zip(grid, pos[mouth, 2]):
    for at in ((a + i, b + j) for i in range(-2, 3) for j in range(-2, 3)):
        front[at] = max(front.get(at, -9), z)
inside = (np.array([front[tuple(c)] for c in grid]) - pos[mouth, 2] > 0.007) & (abs(pos[mouth, 0]) < 0.036)
# The sides of the nose and the throat lie behind something too, but only the mouth hangs together with its own middle.
_, place = np.unique(pos.round(5), axis=0, return_inverse=True)
place = place.ravel()
hidden = np.zeros(place.max() + 1, bool)
hidden[place[mouth[inside]]] = True
first = np.frombuffer(data, "<u4", meta["levels"][0]["count"], meta["levels"][0]["offset"]).reshape(-1, 3)
edges = place[np.concatenate([first[:, [0, 1]], first[:, [1, 2]], first[:, [2, 0]]])]
edges = edges[hidden[edges].all(1)]
groups = connected_components(coo_matrix((np.ones(len(edges)), edges.T), shape=(len(hidden),) * 2), directed=False)[1]
middle = mouth[inside][np.linalg.norm(pos[mouth[inside]] - [0, 0.615, 0.11], axis=1).argmin()]
arrays["detail"][(part == 0) & (groups[place] == groups[place[middle]]), 0] = 0
# Its walls are dark, so in the closest level they need few triangles. That pays for the teeth.
walls = (arrays["detail"][first, 0] == 0).all(1) & (part[first] == 0).all(1)
closest = np.concatenate([first[~walls].ravel(), simplify(pos, first[walls], [0.3], lock=True)[0]])

# --- how far each vertex goes ----------------------------------------------------
gap, match = cKDTree(body).query(pos)
on_head = (part == 0) & (pos[:, 1] > 0.50)
# `limbs.py` gave the neck another shape. The movement fades out before it gets there.
hold = (np.clip((0.006 - gap) / 0.003, 0, 1) * np.clip((pos[:, 1] - 0.50) / 0.04, 0, 1))[on_head, None]
brow_ids, brow_shares = bindings("eyebrows/eyebrow001")
brow_match = cKDTree(load("eyebrows/eyebrow001")).query(pos)[1]
rest = normals(body, body_faces)
total = start
shift, turn = np.zeros((len(moves), total, 3)), np.zeros((len(moves), total, 3))
for k, move in enumerate(moves.values()):
    shift[k, :count][on_head] = move[match[on_head]] * hold
    turn[k, :count][on_head] = (normals(body + move[: len(body)], body_faces) - rest)[match[on_head]] * hold
    hung = lambda ids, shares: (move[ids] * shares[..., None]).sum(1)
    brows = part == BROWS
    shift[k, :count][brows] = hung(brow_ids[brow_match[brows]], brow_shares[brow_match[brows]])
    at = count
    for side, _, ids, shares in added:
        shift[k, at : at + len(ids)] = hung(ids, shares)
        kind, low = side["part"][0, 0], side["position"][:, 1] < 0.614
        if kind == TEETH:
            jaw = shift[k, at : at + len(ids)][low & (side["position"][:, 2] > 0.13)].mean(0)
        elif kind == TONGUE:  # it lies in the lower jaw, which turns about the ears
            shift[k, at : at + len(ids)] = jaw * np.clip(side["position"][:, 2:] / 0.14, 0, 1)
        at += len(ids)

# --- write -------------------------------------------------------------------------
# Few vertices move, so only those have a place in the table.
moving = np.flatnonzero((np.abs(shift).max((0, 2)) > 2e-5) | (np.abs(turn).max((0, 2)) > 0.01))
rows = np.zeros((total, 1), "<u2")
rows[moving, 0] = np.arange(len(moving)) + 1
table = np.concatenate([np.round(shift[:, moving] * 1e5), np.round(turn[:, moving] * 1e4)], 2).clip(-32767, 32767).astype("<i2")
blob = bytearray()


def write(a):
    blob.extend(bytes(-len(blob) % 4))
    offset = len(blob)
    blob.extend(np.ascontiguousarray(a).tobytes())
    return offset


for k in columns:
    meta[k] = write(np.concatenate([arrays[k]] + [side[k] for side, *_ in added]))
for m in meta["morphs"]:
    m["offset"] = write(np.concatenate([morphs[m["name"]]] + [more[m["name"]] for _, more, *_ in added]))


def again(entry, more=(), old=None):
    old = np.frombuffer(data, "<u4", entry["count"], entry["offset"]) if old is None else old
    index = np.concatenate([old, *more]).astype("<u4")
    entry.update(count=int(index.size), offset=write(index))


for level, more in zip(meta["levels"], extra_index):
    again(level, more, closest if level is meta["levels"][0] else None)
    for kind in level["worn"].values():
        for entry in kind:
            again(entry)
meta["count"] = int(total)
meta["faces"] = dict(names=list(moves), count=int(len(moving)), rows=write(rows), table=write(table))
picture = Image.open(SOURCE / "features.webp").convert("RGBA")
lashes = Image.open(ASSETS / "eyelashes/eyelashes01/eyelashes01.png").convert("RGBA").resize((512, 512), Image.LANCZOS)
for kind, tile in ((LASHES, lashes), (TEETH, teeth_picture())):
    picture.paste(tile, (SLOTS[kind] % 4 * 512, SLOTS[kind] // 4 * 512))
picture.save(HOME / "features.webp", quality=90, method=6)
(HOME / "athlete.bin").write_bytes(blob)
(HOME / "athlete.json").write_text(json.dumps(meta))
print("faces", len(moves), "moving vertices", len(moving), "new vertices", total - count, "bytes", len(blob), "was", len(data))
