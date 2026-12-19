"""Final tailoring on fit.py output. Run once per fresh fit, in Blender's Python."""
import json
from pathlib import Path

import bpy
import numpy as np

root = Path(__file__).resolve().parents[2] / "src/screens/career/live/three/maps/athlete"
meta = json.loads((root / "athlete.json").read_text())
if meta.get("tailored"):
    raise ValueError("Expected fresh fit.py output")
data = (root / "athlete.bin").read_bytes()
count = meta["count"]
arrays = {}


def read(key, dtype, width, offset=None):
    offset = meta[key] if offset is None else offset
    arr = np.frombuffer(data, dtype, count * width, offset).reshape(-1, width).copy()
    arrays[key] = arr
    return arr


pos = read("position", "<f4", 3)
norm = read("normal", "i1", 3)
read("uv", "<f4", 2)
read("skinIndex", "u1", 4)
read("skinWeight", "u1", 4)
part = read("part", "u1", 1)[:, 0]
detail = read("detail", "u1", 4)
for target in meta["morphs"]:
    read(target["name"], "<i2", 3, target["offset"])
levels = [np.frombuffer(data, "<u4", item["count"], item["offset"]).reshape(-1, 3) for item in meta["levels"]]


def ease(lo, hi, v):
    t = np.clip((v - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def tailor():
    x, y, z = pos.T
    # Fall from the chest, with the hem resting on the hips. Limit movement
    # at the side seams so the arm and shirt don't intersect on the downswing.
    shirt = part == 1
    waist = shirt * (1 - ease(.08, .34, y)) * (1 - ease(.14, .19, abs(x)))
    z -= waist * (.005 * ease(.055, .145, z) - .002 * ease(-.04, -.09, z))
    y -= shirt * .018 * (1 - ease(.0, .12, y)) * (.8 + .2 * np.cos(x * 30))
    y -= shirt * .014 * ease(.45, .52, y) * ease(.05, .09, z) * (1 - ease(0, .072, abs(x)))
    inset = (part == 2) * ease(-.065, .005, y)
    x -= inset * x * .035
    z -= inset * z * .094
    # Taper the shorts around each thigh and soften the flared front flap.
    hem = (part == 2) * ease(-.10, -.32, y)
    x -= hem * .055 * (x - np.sign(x) * .104)
    z -= hem * .021 * ease(.055, .153, z)
    y += hem * (.004 + .003 * ease(.135, .185, abs(x)))
    # Lift the front of the swept style and break up its straight fringe.
    quiff = (part == 13) * ease(.685, .79, y) * ease(.025, .13, z)
    y += quiff * (.007 + .002 * np.cos(x * 40 + .9))
    z += quiff * .004
    # Lift the outsole to make room for studs. Keep the original foot pivot
    # and the top edge at the sock. Relax the angular toe of the loft.
    boots = part == 4
    y += boots * (.009 * (1 - ease(-.967, -.89, y)) + .006 * ease(.168, .21, z))
    for side in (-1, 1):
        boot = boots & (x * side > 0)
        for zz in np.unique(z[boot]):
            row = boot & (z == zz)
            centre = (x[row].min() + x[row].max()) / 2
            contour = np.interp(zz, [-.070, .01, .115, .18, .21], [.109, .115, .115, .108, .101])
            x[row] += side * contour - centre
    # Weld coincident points temporarily for the shading normals. The kit's
    # UV splits and all the animation weights remain intact.
    for kind in (1, 2, 4):
        ids = np.flatnonzero(part == kind)
        faces = levels[0][part[levels[0][:, 0]] == kind]
        points, index = np.unique(pos[ids], axis=0, return_inverse=True)
        index = index.ravel()
        triangles = index[np.searchsorted(ids, faces)]
        mesh = bpy.data.meshes.new("Tailored shell")
        mesh.from_pydata(points.tolist(), [], triangles.tolist())
        mesh.update()
        normals = np.array([v.normal[:] for v in mesh.vertices])
        norm[ids] = np.rint(normals[index] * 127)
        bpy.data.meshes.remove(mesh)


def laces(side):
    # Convert crossed bevelled curves into skinned geometry. The middle of
    # a crossing arches over its partner. All coordinates here are in metres.
    curve = bpy.data.curves.new("Cross lacing", "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth = .00165
    curve.bevel_resolution = 0
    curve.use_fill_caps = True
    for row in range(6):
        for over in (-1, 1):
            spline = curve.splines.new("POLY")
            spline.points.add(4)
            for point, t in zip(spline.points, np.linspace(-1, 1, 5)):
                z = .058 + row * .013 + t * over * .0065
                x = .115 + t * (.018 - row * .0008)
                top = np.interp(z, [.05, .065, .087, .109, .132], [-.877, -.879, -.888, -.901, -.910])
                y = top + .0015 + over * .0011 - (.0075 - row * .00045) * t ** 2
                point.co = (x * side, y, z, 1)
    obj = bpy.data.objects.new("Laces", curve)
    bpy.context.collection.objects.link(obj)
    deps = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(deps))
    mesh.calc_loop_triangles()
    yield ([v.co[:] for v in mesh.vertices], [tri.vertices[:] for tri in mesh.loop_triangles])
    bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.meshes.remove(mesh)
    bpy.data.curves.remove(curve)


def studs(side):
    for z, centre, spread in [(-.035, .11, .016), (.002, .114, .019), (.089, .115, .029),
                              (.126, .115, .031), (.165, .110, .027)]:
        for x in (centre - spread, centre + spread):
            ring = np.arange(6) * (np.pi / 3)
            verts = [(side * x + r * np.cos(a), y, z + r * np.sin(a))
                     for y, r in [(-.967, .005), (-.954, .008)] for a in ring]
            faces = []
            for i in range(6):
                j = (i + 1) % 6
                faces.extend([(i, i + 6, j), (j, i + 6, j + 6)])
            faces.extend((0, i, i + 1) for i in range(1, 5))
            yield verts, faces


def hardware():
    chunks = []
    start = count
    for side in (-1, 1):
        for kind, parts in enumerate([studs(side), laces(side)], 1):
            for verts, faces in parts:
                mesh = bpy.data.meshes.new("Boot detail")
                mesh.from_pydata(verts, [], faces)
                mesh.update()
                extra = {k: np.zeros((len(verts), a.shape[1]), dtype=a.dtype) for k, a in arrays.items()}
                extra["position"][:] = verts
                extra["normal"][:] = np.rint(np.array([v.normal[:] for v in mesh.vertices]) * 127)
                extra["part"][:] = 4
                extra["detail"][:, 1] = 100 * kind
                # Match fit.py's blend between the foot and toe.
                toe = np.rint(255 * np.clip((extra["position"][:, 2] - .1311) / .03 + .5, 0, 1))
                extra["skinIndex"][:, :2] = [5, 20] if side < 0 else [11, 21]
                extra["skinWeight"][:, 0] = 255 - toe
                extra["skinWeight"][:, 1] = toe
                chunks.append(extra)
                levels[0] = np.vstack([levels[0], np.asarray(faces, dtype="<u4") + start])
                start += len(verts)
                bpy.data.meshes.remove(mesh)
    return chunks


def pack(chunks):
    blob = bytearray()

    def write(a):
        blob.extend(bytes(-len(blob) % 4))
        offset = len(blob)
        blob.extend(a.tobytes())
        return offset

    targets = {item["name"]: item for item in meta["morphs"]}
    for key, a in arrays.items():
        offset = write(np.concatenate([a] + [chunk[key] for chunk in chunks]))
        if key in targets:
            targets[key]["offset"] = offset
        else:
            meta[key] = offset
    for entry, indices in zip(meta["levels"], levels):
        entry.update(count=indices.size, offset=write(indices))
    meta["count"] += sum(len(chunk["part"]) for chunk in chunks)
    meta["tailored"] = True
    (root / "athlete.bin").write_bytes(blob)
    (root / "athlete.json").write_text(json.dumps(meta))
    print("Tailored MakeHuman athlete:", meta["count"], "vertices")


tailor()
pack(hardware())
