# Render one stadium fan in every crowd pose (Blender as a Python module + MPFB).
#
#   python -I fans.py -- '{"out": "/tmp/fsw-fans/f00", "macro": {...}, "skin": "young_african_male",
#                          "hair": "short02", "clothes": ["male_casualsuit04"], "team": ["male_casualsuit04"]}'
#
# The fan is posed and rendered from the pitch with a fixed orthographic
# frame around the hips, so the game can swap poses on one card. Clothes in
# "team" are rendered in a marker red that the game recolours to the club.
# Output: <out>_<pose>.png (RGBA, straight alpha).
import bpy, sys, os, json, math
from mathutils import Vector
import addon_utils

addon_utils.enable("bl_ext.user_default.mpfb", default_set=True)
from bl_ext.user_default.mpfb.services.humanservice import HumanService
from bl_ext.user_default.mpfb.services.targetservice import TargetService
from bl_ext.user_default.mpfb.services.locationservice import LocationService

args = json.loads(sys.argv[sys.argv.index("--") + 1])
OUT = args["out"]
W, H = args.get("size", [192, 340])
# The frame: 0.633 m wide, 1.12 m tall, from 0.12 m below the hips. Arms
# raised in celebration reach the top edge, as in the photo cards.
FRAME_H = 1.12
FRAME_BELOW = 0.12
USER = LocationService.get_user_data()
SYSTEM = LocationService.get_mpfb_data()
for o in list(bpy.data.objects):
    bpy.data.objects.remove(o)


def asset(kind, name):
    for root in (USER, SYSTEM):
        folder = os.path.join(root, kind, name)
        if os.path.isdir(folder):
            return folder
    raise FileNotFoundError(f"{kind}/{name}")


def first(folder, ext):
    return next(os.path.join(folder, f) for f in sorted(os.listdir(folder)) if f.endswith(ext))


macro = TargetService.get_default_macro_info_dict()
macro.update(args.get("macro", {}))
race = args.get("race", {"african": 0.33, "asian": 0.33, "caucasian": 0.34})
macro["race"] = race
human = HumanService.create_human(macro_detail_dict=macro)
for name, weight in args.get("targets", {}).items():
    TargetService.load_target(human, os.path.join(SYSTEM, "targets", name + ".target.gz"), weight=weight)
rig = HumanService.add_builtin_rig(human, "game_engine")
TargetService.bake_targets(human)

# Face expression units stay as shape keys so each pose can set them.
units = max(race, key=race.get)
EXPRESSION = ["mouth-open", "eyebrows-left-inner-up", "eyebrows-right-inner-up", "eyebrows-left-extern-up",
              "eyebrows-right-extern-up", "mouth-retraction", "eye-left-slit", "eye-right-slit"]
for unit in EXPRESSION:
    path = os.path.join(SYSTEM, "targets", "expression", "units", units, unit + ".target.gz")
    if os.path.exists(path):
        TargetService.load_target(human, path, weight=0.0, name=unit)

HumanService.set_character_skin(first(asset("skins", args["skin"]), ".mhmat"), human, skin_type="MAKESKIN")
KIND = {"hair": "Hair", "eyebrows": "Eyebrows", "eyes": "Eyes", "eyelashes": "Eyelashes", "clothes": "Clothes"}
worn = {}
parts = [["eyes", "low-poly"], ["eyebrows", args.get("brows", "eyebrow001")], ["eyelashes", "eyelashes01"]]
parts += [["hair", args["hair"]]] if args.get("hair") else []
parts += [["clothes", c] for c in args.get("clothes", [])]
for kind, name in parts:
    o = HumanService.add_mhclo_asset(first(asset(kind, name), ".mhclo"), human, asset_type=KIND[kind], subdiv_levels=0,
                                     material_type="MAKESKIN")
    worn[name] = o

# Hair colour: the system hair textures are mid brown; tint them.
hair_tint = args.get("hair_tint")
# Team clothes: keep the texture's light and shade, in marker magenta (a
# colour no skin, hair or other clothing has; the game swaps in the club's).
TEAM_MARKER = (0.6, 0.0, 0.6, 1)


def recolour(obj, rgba, keep=0.0):
    for slot in obj.material_slots:
        mat = slot.material
        if not mat or not mat.node_tree:
            continue
        nodes, links = mat.node_tree.nodes, mat.node_tree.links
        for node in list(nodes):
            for inp in node.inputs:
                if inp.name not in ("Base Color", "Color", "diffuseColor", "DiffuseColor") or not inp.is_linked:
                    continue
                if node.type == "TEX_IMAGE":
                    continue
                src = inp.links[0].from_socket
                bw = nodes.new("ShaderNodeRGBToBW")
                links.new(src, bw.inputs[0])
                tint = nodes.new("ShaderNodeMix")
                tint.data_type = "RGBA"
                tint.blend_type = "MULTIPLY"
                tint.inputs["Factor"].default_value = 1.0
                links.new(bw.outputs[0], tint.inputs["A"])
                tint.inputs["B"].default_value = rgba
                if keep:
                    mix = nodes.new("ShaderNodeMix")
                    mix.data_type = "RGBA"
                    mix.inputs["Factor"].default_value = keep
                    links.new(tint.outputs["Result"], mix.inputs["A"])
                    links.new(src, mix.inputs["B"])
                    links.new(mix.outputs["Result"], inp)
                else:
                    links.new(tint.outputs["Result"], inp)


for name in args.get("team", []):
    recolour(worn[name], TEAM_MARKER)
for name, rgba in args.get("tint", {}).items():
    recolour(worn[name], rgba)
if hair_tint and args.get("hair"):
    recolour(worn[args["hair"]], hair_tint, keep=0.25)

# ---- poses -------------------------------------------------------------
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="POSE")
REST = {pb.name: pb.matrix_basis.copy() for pb in rig.pose.bones}


def aim(name, direction):
    pb = rig.pose.bones[name]
    bpy.context.view_layer.update()
    m = pb.matrix.copy()
    q = (pb.tail - pb.head).normalized().rotation_difference(Vector(direction).normalized())
    r = q.to_matrix().to_4x4() @ m
    r.translation = m.translation
    pb.matrix = r
    bpy.context.view_layer.update()


def curl(side, amount, thumb=0.6):
    for f in ("index", "middle", "ring", "pinky"):
        for k, scale in zip(("01", "02", "03"), (1.0, 1.25, 0.9)):
            pb = rig.pose.bones[f"{f}_{k}_{side}"]
            pb.rotation_mode = "XYZ"
            pb.rotation_euler.x = math.radians(amount * scale)
    for k in ("02", "03"):
        pb = rig.pose.bones[f"thumb_{k}_{side}"]
        pb.rotation_mode = "XYZ"
        pb.rotation_euler.x = math.radians(amount * thumb)


def reset():
    for pb in rig.pose.bones:
        pb.matrix_basis = REST[pb.name].copy()
    bpy.context.view_layer.update()


def seated():
    # Thighs forward and a little apart, shins down: the fan sits on a seat.
    for s, x in (("l", 1), ("r", -1)):
        aim(f"thigh_{s}", (0.12 * x, -1, -0.08))
        aim(f"calf_{s}", (0.03 * x, 0.12, -1))


def arms(left, right):
    for s, (upper, lower) in (("l", left), ("r", right)):
        aim(f"upperarm_{s}", upper)
        aim(f"lowerarm_{s}", lower)
        aim(f"hand_{s}", lower)


def face(**units):
    keys = human.data.shape_keys.key_blocks if human.data.shape_keys else {}
    for unit in EXPRESSION:
        if unit in keys:
            keys[unit].value = units.get(unit.replace("-", "_"), 0.0)


lean = args.get("lean", 0.0)


def torso(forward=0.0, turn=0.0):
    for name, share in (("spine_01", 0.3), ("spine_02", 0.35), ("spine_03", 0.35)):
        pb = rig.pose.bones[name]
        pb.rotation_mode = "XYZ"
        pb.rotation_euler.x += math.radians((forward + lean) * share)
        pb.rotation_euler.y += math.radians(turn * share)
    bpy.context.view_layer.update()


def head(pitch=0.0, turn=0.0):
    pb = rig.pose.bones["head"]
    pb.rotation_mode = "XYZ"
    pb.rotation_euler.x += math.radians(pitch)
    pb.rotation_euler.y += math.radians(turn)
    bpy.context.view_layer.update()


# Directions are in world space: the fan faces -Y, their left is +X.
POSES = {
    # Watching: hands together in the lap.
    "watch": lambda: (seated(), torso(6), arms(((0.2, -0.45, -1), (-0.55, -1, -0.05)), ((-0.2, -0.45, -1), (0.55, -1, -0.05))),
                      curl("l", 35), curl("r", 35), head(-4, args.get("look", 0)), face()),
    # Clapping in front of the chest.
    "clap": lambda: (seated(), torso(4), arms(((0.28, -0.62, -0.72), (-0.72, -0.55, 0.42)), ((-0.28, -0.62, -0.72), (0.72, -0.55, 0.42))),
                     curl("l", 8), curl("r", 8), head(2), face(mouth_open=0.35, eyebrows_left_extern_up=0.3, eyebrows_right_extern_up=0.3)),
    # A fist pumped while singing.
    "chant": lambda: (seated(), torso(0, -6), arms(((0.3, -0.5, -0.8), (-0.6, -0.7, 0.4)), ((-0.3, -0.62, 0.5), (-0.04, -0.35, 1))),
                      curl("l", 30), curl("r", 85), head(6, 4), face(mouth_open=0.75, eyebrows_left_extern_up=0.5, eyebrows_right_extern_up=0.5)),
    # On their feet, elbows out and fists up.
    "cheer": lambda: (torso(-4), arms(((0.36, -0.55, 0.55), (0.04, -0.3, 1)), ((-0.36, -0.55, 0.55), (-0.04, -0.3, 1))),
                      curl("l", 85), curl("r", 85), head(10), face(mouth_open=1.0, eyebrows_left_extern_up=0.8, eyebrows_right_extern_up=0.8,
                                                                     eye_left_slit=0.3, eye_right_slit=0.3)),
    # On their feet, hands on head.
    "despair": lambda: (torso(2), arms(((0.7, -0.35, 0.6), (-0.9, 0.05, 0.42)), ((-0.7, -0.35, 0.6), (0.9, 0.05, 0.42))),
                        curl("l", 20), curl("r", 20), head(-6), face(mouth_open=0.45, eyebrows_left_inner_up=1.0, eyebrows_right_inner_up=1.0)),
}

# ---- render ------------------------------------------------------------
bpy.ops.object.mode_set(mode="OBJECT")
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = args.get("samples", 48)
scene.cycles.use_denoising = True
scene.cycles.max_bounces = 4
scene.cycles.transparent_max_bounces = 16
scene.render.film_transparent = True
scene.render.resolution_x, scene.render.resolution_y = W, H
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.view_settings.view_transform = "Standard"
scene.view_settings.look = "None"
scene.view_settings.exposure = args.get("exposure", 0.0)

world = bpy.data.worlds.new("stadium")
world.use_nodes = True
bg = world.node_tree.nodes["Background"]
bg.inputs["Color"].default_value = (0.42, 0.45, 0.5, 1)
bg.inputs["Strength"].default_value = 0.85
scene.world = world
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy = 3.2
sun.data.angle = math.radians(8)
sun.rotation_euler = (math.radians(42), 0, math.radians(-24))
scene.collection.objects.link(sun)

cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
cam.data.type = "ORTHO"
cam.data.ortho_scale = FRAME_H
scene.collection.objects.link(cam)
scene.camera = cam

bpy.context.view_layer.objects.active = rig
for pose, apply in POSES.items():
    if args.get("poses") and pose not in args["poses"]:
        continue
    bpy.ops.object.mode_set(mode="POSE")
    reset()
    apply()
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.context.view_layer.update()
    hips = rig.matrix_world @ rig.pose.bones["pelvis"].head
    cam.location = (hips.x, hips.y - 6, hips.z - FRAME_BELOW + FRAME_H / 2)
    cam.rotation_euler = (math.radians(90), 0, 0)
    scene.render.filepath = f"{OUT}_{pose}.png"
    bpy.ops.render.render(write_still=True)
print("done", OUT)
