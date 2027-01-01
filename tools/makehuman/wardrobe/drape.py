# Cut one piece of clothing and let it fall on a sitting body (Blender's Python).
#
#   python drape.py <work dir> <man|woman> <garment> <out.npz>
#
# The cloth starts as an even shell round the body with its arms out. The body
# then sits down inside it, so the folds at the elbows, hips and waist are those
# of real cloth. The result is taken back to the bind pose through its weights:
# whoever sits like this in the game wears exactly the folds that came out here.
import os
import sys

import bpy
import bmesh
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rig import Body, matrices, normals, seated, skin, spread, unskin  # noqa: E402

WORK, SEX, NAME, OUT = sys.argv[1:5]
TRUNK, ARMS, LEGS = (0, 1, 16, 17, 18, 19), (6, 7, 12, 13), (3, 4, 9, 10)

# ease: how far the cloth starts off the body. hem: below the hip joint. neck: where the
# opening lies above the base of the neck, behind and in front, and how much wider it is.
TOPS = {
    "shirt": dict(ease=0.019, sleeve=0.018, hem=-0.075, neck=(0.012, -0.03), wide=0.012, stiff=16, bend=5.0, grid=0.0125),
    "jumper": dict(ease=0.022, sleeve=0.019, hem=-0.03, neck=(0.0, -0.045), wide=0.016, stiff=10, bend=14.0, grid=0.0125, gather=True),
    "zip": dict(ease=0.019, sleeve=0.018, hem=-0.03, neck=(0.016, -0.012), wide=0.012, stiff=12, bend=9.0, grid=0.0125, gather=True),
    "hoodie": dict(ease=0.03, sleeve=0.026, hem=-0.035, neck=(0.0, -0.04), wide=0.02, stiff=10, bend=22.0, grid=0.013, gather=True),
    "jacket": dict(ease=0.027, sleeve=0.02, hem=-0.13, neck=(0.004, -0.02), wide=0.018, stiff=30, bend=45.0, grid=0.0135, open=True),
}
if SEX == "woman":
    TOPS["shirt"].update(ease=0.015, sleeve=0.014)
    TOPS["jacket"].update(ease=0.02, sleeve=0.016)

body = Body(WORK, SEX)
J = body.joints
start, sat = matrices(J, spread()), matrices(J, seated(1))
cut_pose = skin(body.p, body.w, start)
dom = body.w.argmax(1)


def joint(k, m):
    return m[k, :, :3] @ J[k] + m[k, :, 3]


def mesh(name, p, t):
    me = bpy.data.meshes.new(name)
    me.from_pydata(p.tolist(), [], t.tolist() if isinstance(t, np.ndarray) else t)
    me.update()
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    return o


def only(o):
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o


def read(o):
    me = o.data
    p = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", p)
    return p.reshape(-1, 3), [list(f.vertices) for f in me.polygons]


def even(p, t, steps):
    """Smooth, without getting smaller."""
    a = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    a = np.concatenate([a, a[:, ::-1]])
    count = np.bincount(a[:, 0], minlength=len(p))[:, None].clip(1)
    for k in range(steps):
        mean = np.zeros_like(p)
        np.add.at(mean, a[:, 0], p[a[:, 1]])
        p = p + (0.5 if k % 2 == 0 else -0.52) * (mean / count - p)
    return p


def shell(ease, sleeve):
    """The body without its small shapes, blown up."""
    p = even(cut_pose, body.t, 60)
    n = normals(p, body.t)
    arm = body.w[:, ARMS].sum(1)
    p = even(cut_pose + n * (ease * (1 - arm) + sleeve * arm)[:, None], body.t, 24)
    return p


def skirt(ease, low):
    """A smooth tube round hips and thighs, for the part of a top that hangs over both legs."""
    from scipy.spatial import ConvexHull

    ring = cut_pose[np.isin(dom, (0, 1, 3, 9)) & (np.abs(cut_pose[:, 1] + 0.035) < 0.03)]
    hull = ring[ConvexHull(ring[:, [0, 2]]).vertices][:, [0, 2]]
    angle = np.linspace(0, 2 * np.pi, 72, endpoint=False)
    way = np.stack([np.cos(angle), np.sin(angle)], 1)
    reach = (hull @ way.T).max(0)
    smooth = np.real(np.fft.ifft(np.fft.fft(reach) * (np.abs(np.fft.fftfreq(72, 1 / 72)) < 6)))
    # The outline that touches all these tangents.
    turn = np.stack([-way[:, 1], way[:, 0]], 1)
    slope = np.gradient(np.concatenate([smooth[-2:], smooth, smooth[:2]]), 2 * np.pi / 72)[2:-2]
    line = way * (smooth + ease)[:, None] + turn * slope[:, None]
    rows = np.linspace(0.07, low - 0.06, 12)
    middle = line.mean(0)
    # It comes out of the waist without a step.
    wide = 1 - 0.14 * np.clip((rows + 0.01) / 0.08, 0, 1) ** 1.5
    p = np.concatenate([np.stack([q[:, 0], np.full(72, y), q[:, 1]], 1) for y, k in zip(rows, wide) for q in [middle + (line - middle) * k]])
    f = [[r * 72 + i, r * 72 + (i + 1) % 72, (r + 1) * 72 + (i + 1) % 72, (r + 1) * 72 + i] for r in range(11) for i in range(72)]
    return p, f + [list(range(72))[::-1], list(range(11 * 72, 12 * 72))]


def remeshed(parts, grid):
    objects = [mesh("part", p, t) for p, t in parts]
    bpy.ops.object.select_all(action="DESELECT")
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    if len(objects) > 1:
        bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.mesh.fill_holes(sides=0)
    bpy.ops.object.mode_set(mode="OBJECT")
    o.data.remesh_voxel_size = grid
    o.data.remesh_voxel_adaptivity = 0
    o.data.use_remesh_fix_poles = True
    bpy.ops.object.voxel_remesh()
    return o


def slice_off(o, point, way, where):
    """Cut along a plane and throw away what lies beyond it, but only `where` says so."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    near = [v for v in bm.verts if where(v.co)]
    inside = set(near)
    geom = near + [e for e in bm.edges if all(v in inside for v in e.verts)] + [f for f in bm.faces if all(v in inside for v in f.verts)]
    bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-5, plane_co=Vector(point), plane_no=Vector(way))
    point, way = Vector(point), Vector(way)
    gone = [f for f in bm.faces if (f.calc_center_median() - point).dot(way) > 1e-6 and all(where(v.co) for v in f.verts)]
    bmesh.ops.delete(bm, geom=gone, context="FACES")
    # Keep the largest piece.
    bm.verts.ensure_lookup_table()
    seen, best = set(), []
    for v in bm.verts:
        if v in seen:
            continue
        stack, piece = [v], []
        seen.add(v)
        while stack:
            a = stack.pop()
            piece.append(a)
            for e in a.link_edges:
                b = e.other_vert(a)
                if b not in seen:
                    seen.add(b)
                    stack.append(b)
        if len(piece) > len(best):
            best = piece
    keep = set(best)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if v not in keep], context="VERTS")
    # No slivers along the cut.
    edge = [v for v in bm.verts if v.is_boundary]
    bmesh.ops.remove_doubles(bm, verts=list({*edge, *(e.other_vert(v) for v in edge for e in v.link_edges)}), dist=0.0035)
    bm.to_mesh(o.data)
    bm.free()


def spot(k, t=0.0, m=start):
    """A point on the way from joint k to the next one."""
    after = {6: 7, 7: 8, 12: 13, 13: 14, 3: 4, 4: 5, 9: 10, 10: 11}[k]
    a, b = joint(k, m), joint(after, m)
    return a + (b - a) * t, (b - a) / np.linalg.norm(b - a)


def nearest(p, source, t, w):
    """Weights of the closest place on the body."""
    tree = BVHTree.FromPolygons(source.tolist(), t.tolist())
    out = np.zeros((len(p), w.shape[1]))
    for i, q in enumerate(p):
        at, _, face, _ = tree.find_nearest(q)
        a, b, c = source[t[face]]
        m = np.array([b - a, c - a]).T
        uv = np.linalg.lstsq(m, np.array(at) - a, rcond=None)[0].clip(0, 1)
        share = np.array([max(0, 1 - uv.sum()), *uv])
        out[i] = share / share.sum() @ w[t[face]]
    return out


def links(faces, n):
    e = np.array([(f[i], f[(i + 1) % len(f)]) for f in faces for i in range(len(f))])
    e = np.unique(np.sort(e, 1), axis=0)
    return e


def spread_out(v, e, steps, share=0.5):
    count = np.bincount(e.ravel(), minlength=len(v))[:, None].clip(1)
    for _ in range(steps):
        mean = np.zeros_like(v)
        np.add.at(mean, e[:, 0], v[e[:, 1]])
        np.add.at(mean, e[:, 1], v[e[:, 0]])
        v = v + share * (mean / count - v)
    return v


for o in list(bpy.data.objects):
    bpy.data.objects.remove(o)
scene = bpy.context.scene
neck = joint(17, start)
trousers = NAME == "trousers"
if trousers:
    spec = dict(stiff=20, bend=14.0, grid=0.0135)
    p = even(cut_pose, body.t, 60)
    n = normals(p, body.t)
    low = np.clip((-0.1 - cut_pose[:, 1]) / 0.75, 0, 1)
    p = even(cut_pose + n * (0.009 + 0.017 * low)[:, None], body.t, 16)
    o = remeshed([(p, body.t)], spec["grid"])
    slice_off(o, (0, 0.085, 0), (0, 1, 0), lambda c: True)
    for k in (4, 10):
        at, way = spot(k, 1.05)
        slice_off(o, at, way, lambda c, k=k: c.x * (1 if k == 10 else -1) > 0)
else:
    spec = TOPS[NAME]
    hem = spec["hem"]
    o = remeshed([(shell(spec["ease"], spec["sleeve"]), body.t), skirt(spec["ease"] * 0.9, hem)], spec["grid"])
    slice_off(o, (0, hem, 0), (0, -1, 0), lambda c: abs(c.x) < 0.3)
    behind, front = spec["neck"]
    slope = np.arctan2(behind - front, 0.12)
    slice_off(
        o,
        (0, neck[1] + (behind + front) / 2, neck[2] + 0.005),
        (0, np.cos(slope), np.sin(slope)),
        lambda c: c.y > neck[1] - 0.075 and abs(c.x) < 0.1 + 0.5 * spec["wide"],
    )
    for k in (7, 13):
        at, way = spot(k, 0.985)
        slice_off(o, at, way, lambda c, k=k: c.x * (1 if k == 13 else -1) > 0.18 and (Vector(joint(k, start)) - c).length < 0.5)
    if spec.get("open"):
        # The V of a jacket, closed by one button.
        low, high = 0.14, neck[1] + 0.03
        for e in (-1, 1):
            wide = 0.085
            way = np.array([-e * (high - low), wide, 0]) * -1
            # Two planes that meet at the button. What lies between them goes, in front only.
        bm = bmesh.new()
        bm.from_mesh(o.data)
        for e in (-1, 1):
            a = Vector((0, low, 0))
            no = Vector((high - low, -e * wide, 0)).normalized() * e
            geom = [v for v in bm.verts if v.co.z > neck[2] + 0.0 and v.co.y > low - 0.03]
            inside = set(geom)
            geom += [x for x in bm.edges if all(v in inside for v in x.verts)] + [f for f in bm.faces if all(v in inside for v in f.verts)]
            bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-5, plane_co=a, plane_no=no)
        gone = []
        for f in bm.faces:
            c = f.calc_center_median()
            if c.z > neck[2] + 0.0 and c.y > low and abs(c.x) < wide * (c.y - low) / (high - low):
                gone.append(f)
        bmesh.ops.delete(bm, geom=gone, context="FACES")
        edge = [v for v in bm.verts if v.is_boundary]
        bmesh.ops.remove_doubles(bm, verts=list({*edge, *(x.other_vert(v) for v in edge for x in v.link_edges)}), dist=0.0035)
        bm.to_mesh(o.data)
        bm.free()

p0, faces = read(o)
edges = links(faces, len(p0))
w = nearest(p0, cut_pose, body.t, body.w)
w = spread_out(w, edges, 14)
if not trousers:
    # A hem that lies on the lap follows the thighs only a little.
    for thigh in (3, 9):
        for k in (thigh, thigh + 1):
            extra = w[:, k] * 0.35
            w[:, k] -= extra
            w[:, 0] += extra
w /= w.sum(1, keepdims=True)

# ------------------------------------------------------------------ the fall
FRAMES = 34
REST = 30 if not trousers else 22
scene.frame_start, scene.frame_end = 1, FRAMES + REST
collider = mesh("body", cut_pose, body.t)
collider.shape_key_add(name="Basis")
steps = 12
for k in range(1, steps + 1):
    share = k / steps
    key = collider.shape_key_add(name=f"k{k}")
    # Halfway between two shapes of the skeleton lies a third one, not the mean of the two.
    key.data.foreach_set("co", skin(body.p, body.w, matrices(J, {**spread(), **seated(share)})).ravel())
    key.value = 0
keys = collider.data.shape_keys.key_blocks
for k in range(1, steps + 1):
    at = 2 + (FRAMES - 2) * k / steps
    gap = (FRAMES - 2) / steps
    for frame, value in ((at - gap, 0.0), (at, 1.0), (at + gap, 0.0 if k < steps else 1.0)):
        keys[k].value = value
        keys[k].keyframe_insert("value", frame=frame)
action = collider.data.shape_keys.animation_data.action
curves = action.fcurves if hasattr(action, "fcurves") else [c for l in action.layers for s in l.strips for b in s.channelbags for c in b.fcurves]
for c in curves:
    for point in c.keyframe_points:
        point.interpolation = "LINEAR"
only(collider)
bpy.ops.object.modifier_add(type="COLLISION")
collider.collision.thickness_outer = 0.004 if (trousers or NAME == "shirt") else 0.006
collider.collision.thickness_inner = 0.05
collider.collision.cloth_friction = 12

chair = mesh("chair", *(
    (np.array([[x, y, z] for y in (-0.5, 0) for x in (-0.3, 0.3) for z in (-0.35, 0.28)]) + [0, body.p[dom == 0][:, 2].min() - 0.012, 0]),
    [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]],
))

only(o)
bpy.ops.object.modifier_add(type="CLOTH")
cloth = o.modifiers[-1]
c = cloth.settings
c.quality = 7
c.mass = 0.25
c.air_damping = 1.5
c.tension_stiffness = c.shear_stiffness = spec["stiff"]
c.compression_stiffness = spec["stiff"]
c.bending_stiffness = spec["bend"]
c.tension_damping = c.compression_damping = 8
c.shear_damping = 8
c.bending_damping = 1.0
c.effector_weights.gravity = 0.55
cloth.collision_settings.collision_quality = 3
cloth.collision_settings.distance_min = 0.004
cloth.collision_settings.use_self_collision = not trousers
cloth.collision_settings.self_distance_min = 0.004
cloth.collision_settings.self_friction = 4
scene.gravity = (0, -9.81, 0)
# What holds the cloth: the neck and the cuffs of a top, the waist of the trousers.
hold = o.vertex_groups.new(name="hold")
b = {}
for f in faces:
    for i in range(len(f)):
        e = (min(f[i], f[(i + 1) % len(f)]), max(f[i], f[(i + 1) % len(f)]))
        b[e] = b.get(e, 0) + 1
rim = np.unique([v for e, n in b.items() if n == 1 for v in e])
follow = skin(unskin(p0, w, start), w, sat)
if trousers:
    held = [(i, 1.0) for i in range(len(p0)) if p0[i, 1] > 0.05]
else:
    held = [(i, 0.9) for i in rim if p0[i, 1] > neck[1] - 0.09]
    if spec.get("gather"):
        held += [(i, 0.35) for i in rim if p0[i, 1] < hem + 0.02 and abs(p0[i, 0]) < 0.28]
for i, k in held:
    hold.add([int(i)], k, "REPLACE")
c.vertex_group_mass = "hold"
c.pin_stiffness = 1.0
# The held parts move with the body: a key for each step of the way.
o.shape_key_add(name="Basis")
rest = unskin(p0, w, start)
for k in range(1, steps + 1):
    key = o.shape_key_add(name=f"k{k}")
    key.data.foreach_set("co", skin(rest, w, matrices(J, {**spread(), **seated(k / steps)})).ravel())
    key.value = 0
keys = o.data.shape_keys.key_blocks
for k in range(1, steps + 1):
    at = 2 + (FRAMES - 2) * k / steps
    gap = (FRAMES - 2) / steps
    for frame, value in ((at - gap, 0.0), (at, 1.0), (at + gap, 0.0 if k < steps else 1.0)):
        keys[k].value = value
        keys[k].keyframe_insert("value", frame=frame)
action = o.data.shape_keys.animation_data.action
curves = action.fcurves if hasattr(action, "fcurves") else [c_ for l in action.layers for s in l.strips for b_ in s.channelbags for c_ in b_.fcurves]
for c_ in curves:
    for point in c_.keyframe_points:
        point.interpolation = "LINEAR"
c.rest_shape_key = o.data.shape_keys.key_blocks["Basis"]
cloth.point_cache.frame_start, cloth.point_cache.frame_end = 1, FRAMES + REST
for frame in range(1, FRAMES + REST + 1):
    scene.frame_set(frame)
dg = bpy.context.evaluated_depsgraph_get()
ev = o.evaluated_get(dg)
me = ev.to_mesh()
p1 = np.empty(len(me.vertices) * 3)
me.vertices.foreach_get("co", p1)
p1 = p1.reshape(-1, 3)
quads = np.full((len(faces), 4), -1, int)
for i, f in enumerate(faces):
    quads[i, : len(f)] = f[:4]
np.savez_compressed(OUT, cut=p0, sat=p1, faces=quads, w=w, rim=rim, follow=follow)
move = np.linalg.norm(p1 - follow, axis=1)
print("draped", SEX, NAME, len(p0), "points", len(faces), "faces, off the skinned place by", move.mean().round(3), move.max().round(3))
