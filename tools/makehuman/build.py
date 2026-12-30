# Build one MakeHuman body variant headless (Blender as a Python module + MPFB).
#
#   python -I build.py -- '{"out": "/tmp/mh/base", "assets": [["eyes", "low-poly"], ["hair", "short02"]]}'
#
# The body is posed into the match rig's bind pose (limbs straight down,
# feet forward, fingers relaxed), the pose is applied as rest, and the
# fitted assets are added afterwards so they follow the posed body.
# Output: <out>.json (joints, per object weights and texture paths) and
# <out>_<object>_{pos,corner_v,corner_uv}.npy.
import bpy, sys, os, json, math
import numpy as np
from mathutils import Vector
import addon_utils

addon_utils.enable("bl_ext.user_default.mpfb", default_set=True)
from bl_ext.user_default.mpfb.services.humanservice import HumanService
from bl_ext.user_default.mpfb.services.targetservice import TargetService
from bl_ext.user_default.mpfb.services.locationservice import LocationService
from bl_ext.user_default.mpfb.services.rigservice import RigService

args = json.loads(sys.argv[sys.argv.index("--") + 1]) if "--" in sys.argv else {}
OUT = args["out"]
USER = LocationService.get_user_data()
SYSTEM = LocationService.get_mpfb_data()
for o in list(bpy.data.objects):
    bpy.data.objects.remove(o)

macro = TargetService.get_default_macro_info_dict()
macro.update(gender=1.0, age=0.5, muscle=0.6, weight=0.4, height=0.45, proportions=1.0)
macro.update(args.get("macro", {}))
macro["race"] = {"african": 0.2, "asian": 0.2, "caucasian": 0.6}
human = HumanService.create_human(macro_detail_dict=macro)
# Footballer's frame: narrower shoulders and a flatter chest than the default.
targets = {
    "torso/measure-shoulder-dist-decr": 1.0,
    "arms/l-upperarm-shoulder-muscle-decr": 0.7,
    "arms/r-upperarm-shoulder-muscle-decr": 0.7,
    "torso/torso-vshape-decr": 0.35,
    "torso/torso-muscle-pectoral-decr": 0.5,
}
targets.update(args.get("targets", {}))
for name, weight in targets.items():
    if weight:
        TargetService.load_target(human, os.path.join(SYSTEM, "targets", name + ".target.gz"), weight=weight)
rig = HumanService.add_builtin_rig(human, "game_engine")
TargetService.bake_targets(human)

# Pose into the bind pose of the match rig.
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="POSE")


def aim(name, direction):
    pb = rig.pose.bones[name]
    bpy.context.view_layer.update()
    m = pb.matrix.copy()
    q = (pb.tail - pb.head).normalized().rotation_difference(Vector(direction).normalized())
    r = q.to_matrix().to_4x4() @ m
    r.translation = m.translation
    pb.matrix = r
    bpy.context.view_layer.update()


for s in "lr":
    for b in ("upperarm", "lowerarm", "hand", "thigh", "calf"):
        aim(f"{b}_{s}", (0, 0, -1))
    foot = rig.pose.bones[f"foot_{s}"]
    d = foot.tail - foot.head
    aim(f"foot_{s}", (0, -math.hypot(d.x, d.y), d.z))
    for f in ("index", "middle", "ring", "pinky"):
        for k, angle in zip(("01", "02", "03"), (22, 32, 22)):
            pb = rig.pose.bones[f"{f}_{k}_{s}"]
            pb.rotation_mode = "XYZ"
            pb.rotation_euler.x += math.radians(angle * (1.15 if f == "pinky" else 1))
    for k, angle in zip(("02", "03"), (12, 15)):
        pb = rig.pose.bones[f"thumb_{k}_{s}"]
        pb.rotation_mode = "XYZ"
        pb.rotation_euler.x += math.radians(angle)
bpy.context.view_layer.update()
bpy.ops.object.mode_set(mode="OBJECT")
for m in human.modifiers:
    if m.type == "ARMATURE":
        m.use_deform_preserve_volume = True
        bpy.context.view_layer.objects.active = human
        bpy.ops.object.modifier_apply(modifier=m.name)
        break
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="POSE")
bpy.ops.pose.select_all(action="SELECT")
bpy.ops.pose.armature_apply(selected=False)
bpy.ops.object.mode_set(mode="OBJECT")
RigService.ensure_armature_modifier(human, rig)

KIND = {"hair": "Hair", "eyebrows": "Eyebrows", "eyes": "Eyes", "clothes": "Clothes", "teeth": "Teeth", "tongue": "Tongue",
        "eyelashes": "Eyelashes"}
assets = []
for kind, name in args.get("assets", []):
    folder = os.path.join(USER, kind, name)
    if not os.path.isdir(folder):
        folder = os.path.join(SYSTEM, kind, name)
    path = [os.path.join(folder, f) for f in sorted(os.listdir(folder)) if f.endswith(".mhclo")][0]
    o = HumanService.add_mhclo_asset(path, human, asset_type=KIND[kind], subdiv_levels=0, material_type="MAKESKIN")
    o["fsw_asset"] = f"{kind}/{name}"
    assets.append(o)

joints = {pb.name: [list(rig.matrix_world @ pb.head), list(rig.matrix_world @ pb.tail)] for pb in rig.pose.bones}
# Never let an asset's delete group hide body vertices: every variant must
# keep the same topology so the differences can become morph targets. The
# "Hide helpers" mask stays: it removes MakeHuman's fitting helpers (tights,
# skirt, hair caps) that are not part of the body.
for o in [human] + assets:
    for m in o.modifiers:
        if m.type == "SUBSURF" or (m.type == "MASK" and m.vertex_group != "body"):
            m.show_viewport = False
        if m.type == "ARMATURE":
            m.use_deform_preserve_volume = True
dg = bpy.context.evaluated_depsgraph_get()
export = {"joints": joints, "objects": []}
for o in [human] + assets:
    ev = o.evaluated_get(dg)
    me = ev.to_mesh()
    me.calc_loop_triangles()
    names = [g.name for g in o.vertex_groups]
    pos = np.array([list(ev.matrix_world @ v.co) for v in me.vertices], np.float32)
    weights = {}
    for v in me.vertices:
        for g in v.groups:
            n = names[g.group] if g.group < len(names) else None
            if n in joints and g.weight > 0:
                weights.setdefault(n, {})[str(v.index)] = g.weight
    uv = me.uv_layers.active
    corner_v, corner_uv = [], []
    for t in me.loop_triangles:
        for li in t.loops:
            corner_v.append(me.loops[li].vertex_index)
            corner_uv.append(list(uv.data[li].uv) if uv else [0, 0])
    textures = []
    for slot in o.material_slots:
        img = None
        if slot.material and slot.material.node_tree:
            for n in slot.material.node_tree.nodes:
                if n.type == "TEX_IMAGE" and n.image and ("diffuse" in (n.name + n.label).lower() or img is None):
                    img = bpy.path.abspath(n.image.filepath)
        textures.append(img)
    base = f"{OUT}_{o.get('fsw_asset', 'body').replace('/', '_')}"
    np.save(base + "_pos.npy", pos)
    np.save(base + "_corner_v.npy", np.array(corner_v, np.int32))
    np.save(base + "_corner_uv.npy", np.array(corner_uv, np.float32))
    export["objects"].append(dict(name=o.get("fsw_asset", "body"), base=base, textures=textures, weights=weights))
    ev.to_mesh_clear()
json.dump(export, open(OUT + ".json", "w"))
print("done", OUT, len(export["objects"]))
