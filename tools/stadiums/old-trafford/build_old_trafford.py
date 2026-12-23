#!/usr/bin/env python3
"""
Old Trafford (Manchester United FC) — Architectural 3D Stadium Generator (Blender 4.0+)
=======================================================================================
Builds an architecturally faithful, real-world-scale (1 BU = 1 m) 3D model of
Old Trafford ("The Theatre of Dreams") in Trafford, Greater Manchester M16,
referencing aerial, interior, and exterior photography:

  - Official 105.0m x 68.0m GrassMaster pitch (East-West) with 18 mowed stripes,
    sloped perimeter turf drop, regulation markings, goals with nets, corner flags,
    South-side glass dugouts, SW corner historic players' tunnel, and glowing red
    LED perimeter boards.
  - Sir Alex Ferguson Stand (+Y, North, 3 towering tiers): iconic white-on-red
    "MANCHESTER / UNITED" seat mosaic with black outlines, glazed executive suites,
    massive exposed white tubular steel space-frame cantilever roof truss, bold red
    "SIR ALEX FERGUSON STAND" roof-edge sign, and crimson/charcoal exterior stair towers.
  - Sir Bobby Charlton Stand (-Y, South): iconic lower single-tier main stand
    creating Old Trafford's famous asymmetric skyline, central Directors' & Press Box,
    hanging TV gantry, white cantilever roof with "SIR BOBBY CHARLTON STAND" sign,
    and Manchester-Liverpool railway line immediately behind.
  - Stretford End (-X, West): 2 steep tiers, towering cantilever roof with translucent
    front skylight, huge exposed white tubular space-frame roof trusses, and glazed
    South wind-screen stepping down to Sir Bobby Charlton Stand.
  - East Stand (+X, East): 2 steep tiers with white "UNITED" seat mosaic, matching
    white space-frame cantilever roof, world-famous curved green-tinted glass exterior
    curtain wall with giant red "MANCHESTER UNITED" signage & MUFC crest, red brick
    flanking stair towers, and The United Trinity bronze monument on the East Forecourt.
  - NW & NE Quadrants: sweeping 3-tier curved corner bowls with radial white tubular
    roof trusses, curved dark-green exterior glass, "WELCOME TO OLD TRAFFORD" /
    "THE THEATRE OF DREAMS" crimson bands, and sculptural twin-fin silver corner towers.
  - Site context: East Forecourt Plaza, Bridgewater Canal with red-railed footbridge,
    and South-side Manchester-Liverpool railway embankment.

Coordinate system (Blender Z-up, 1 unit = 1 meter):
  +X = East  (East Stand / Sir Matt Busby Way curved glass facade)
  -X = West  (Stretford End)
  +Y = North (Sir Alex Ferguson Stand / Bridgewater Canal)
  -Y = South (Sir Bobby Charlton Stand / Railway Line)
  +Z = Up    (Pitch surface at Z = 0.0)
"""

import math
import os
import random
import sys
import bpy
import bmesh
from mathutils import Vector, Matrix, Euler

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
TEX_DIR = os.path.join(BASE_DIR, "textures")
RENDER_DIR = os.path.join(BASE_DIR, "renders")
os.makedirs(RENDER_DIR, exist_ok=True)


# ---------------------------------------------------------------------------
# Scene & Collection Helpers
# ---------------------------------------------------------------------------

MATS = {}


def clear_scene():
    MATS.clear()
    bpy.ops.wm.read_factory_settings(use_empty=True)


def get_collection(name: str, parent=None):
    if name in bpy.data.collections:
        return bpy.data.collections[name]
    col = bpy.data.collections.new(name)
    if parent is None:
        bpy.context.scene.collection.children.link(col)
    else:
        parent.children.link(col)
    return col


def link_obj(obj, col):
    for c in list(obj.users_collection):
        c.objects.unlink(obj)
    col.objects.link(obj)
    return obj


def set_smooth(obj, smooth: bool = True):
    if obj.type != "MESH" or not obj.data:
        return
    for p in obj.data.polygons:
        p.use_smooth = smooth


# ---------------------------------------------------------------------------
# PBR Material Library (Calibrated for AgX + glTF 2.0)
# ---------------------------------------------------------------------------

def load_img(filename: str):
    path = os.path.join(TEX_DIR, filename)
    if not os.path.exists(path):
        raise FileNotFoundError(f"Missing texture: {path}. Run generate_textures.py first.")
    if filename in bpy.data.images:
        return bpy.data.images[filename]
    img = bpy.data.images.load(path)
    img.name = filename
    return img


def make_pbr(
    name: str,
    color=(0.5, 0.5, 0.5, 1.0),
    roughness=0.5,
    metallic=0.0,
    emission=None,
    emission_strength=0.0,
    alpha=1.0,
    tex_file=None,
    tex_emission=False,
    ior=1.45,
):
    if name in MATS:
        return MATS[name]
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (420, 0)
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (100, 0)
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    bsdf.inputs["Base Color"].default_value = color
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    if "IOR" in bsdf.inputs:
        bsdf.inputs["IOR"].default_value = ior
    if alpha < 1.0:
        bsdf.inputs["Alpha"].default_value = alpha
        mat.blend_method = "BLEND"

    if tex_file:
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.location = (-280, 0)
        tex.image = load_img(tex_file)
        nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
        if tex_emission:
            nt.links.new(tex.outputs["Color"], bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = emission_strength
        if alpha < 1.0 or tex_file in ("manutd_crest.png", "east_glass_sign.png"):
            nt.links.new(tex.outputs["Alpha"], bsdf.inputs["Alpha"])
            mat.blend_method = "BLEND"
    elif emission is not None and emission_strength > 0.0:
        bsdf.inputs["Emission Color"].default_value = emission
        bsdf.inputs["Emission Strength"].default_value = emission_strength

    MATS[name] = mat
    return mat


def init_materials():
    # Pitch & Field
    make_pbr("Pitch_Turf", roughness=0.86, tex_file="pitch_turf.png")
    make_pbr("Goal_White", color=(0.92, 0.94, 0.95, 1.0), roughness=0.24, metallic=0.2)
    make_pbr("Goal_Net", color=(0.90, 0.92, 0.94, 1.0), roughness=0.6, alpha=0.28)
    make_pbr("Dugout_Glass", color=(0.24, 0.34, 0.38, 1.0), roughness=0.10, metallic=0.18, alpha=0.48)

    # Seating & Interior
    make_pbr("Seats_SAF_Lower", roughness=0.48, tex_file="saf_lower_seats.png")
    make_pbr("Seats_East_Lower", roughness=0.48, tex_file="east_lower_seats.png")
    make_pbr("Seats_Red", roughness=0.48, tex_file="seats_red_standard.png")
    make_pbr("United_Red", color=(0.48, 0.025, 0.032, 1.0), roughness=0.38, metallic=0.15)
    make_pbr("United_Red_Cladding", color=(0.56, 0.035, 0.042, 1.0), roughness=0.34, metallic=0.28)
    make_pbr("United_Dark", color=(0.06, 0.06, 0.07, 1.0), roughness=0.52)
    make_pbr("Concrete_Light", color=(0.54, 0.54, 0.52, 1.0), roughness=0.82)
    make_pbr("Concrete_Dark", color=(0.14, 0.14, 0.16, 1.0), roughness=0.86)

    # Signage, Fascia, LED & Scoreboards
    make_pbr("Fascia_Ribbon", roughness=0.42, tex_file="fascia_ribbon.png")
    make_pbr("Roof_Sign_SAF", roughness=0.36, tex_file="roof_sign_saf.png")
    make_pbr("Roof_Sign_SBC", roughness=0.36, tex_file="roof_sign_sbc.png")
    make_pbr("Banner_Welcome_OT", roughness=0.38, tex_file="banner_welcome_ot.png")
    make_pbr("Banner_Theatre", roughness=0.38, tex_file="banner_theatre_dreams.png")
    make_pbr(
        "East_Glass_Sign",
        roughness=0.16,
        metallic=0.25,
        tex_file="east_glass_sign.png",
        tex_emission=True,
        emission_strength=0.45,
    )
    make_pbr("ManUtd_Crest", roughness=0.32, tex_file="manutd_crest.png")
    make_pbr(
        "LED_Perimeter",
        roughness=0.25,
        tex_file="led_perimeter.png",
        tex_emission=True,
        emission_strength=1.2,
    )
    make_pbr(
        "Scoreboard_Screen",
        roughness=0.18,
        tex_file="scoreboard_screen.png",
        tex_emission=True,
        emission_strength=1.8,
    )

    # Roofs & Structural Steel (Old Trafford's iconic white tubular steel space frames!)
    make_pbr("Steel_White", color=(0.78, 0.80, 0.82, 1.0), roughness=0.30, metallic=0.48)
    make_pbr("Steel_Silver", color=(0.56, 0.59, 0.62, 1.0), roughness=0.30, metallic=0.72)
    make_pbr("Steel_Charcoal", color=(0.18, 0.20, 0.23, 1.0), roughness=0.46, metallic=0.45)
    make_pbr("Steel_Dark", color=(0.08, 0.09, 0.11, 1.0), roughness=0.44, metallic=0.65)
    make_pbr("Roof_White_Deck", color=(0.68, 0.70, 0.72, 1.0), roughness=0.46, metallic=0.20)
    make_pbr("Roof_Silver_Rib", color=(0.52, 0.54, 0.56, 1.0), roughness=0.42, metallic=0.36)
    make_pbr(
        "Roof_Polycarb",
        color=(0.70, 0.76, 0.82, 1.0),
        roughness=0.14,
        metallic=0.05,
        alpha=0.36,
    )
    make_pbr(
        "Glass_Green_Curtain",
        color=(0.04, 0.18, 0.16, 1.0),
        roughness=0.06,
        metallic=0.42,
        alpha=0.88,
    )
    make_pbr(
        "Glass_Exec_Box",
        roughness=0.10,
        metallic=0.38,
        tex_file="exec_boxes_glass.png",
        tex_emission=True,
        emission_strength=0.30,
    )
    make_pbr(
        "Floodlight_Emissive",
        color=(1.0, 0.98, 0.94, 1.0),
        roughness=0.1,
        emission=(1.0, 0.97, 0.90, 1.0),
        emission_strength=14.0,
    )

    # Exterior Architecture, Brick & Statues
    make_pbr("Manchester_Brick", roughness=0.84, tex_file="manchester_brick.png")
    make_pbr("Tower_Aluminium", color=(0.48, 0.51, 0.54, 1.0), roughness=0.26, metallic=0.80)
    make_pbr("Granite_Black", color=(0.06, 0.07, 0.07, 1.0), roughness=0.22, metallic=0.15)
    make_pbr("Statue_Bronze", color=(0.28, 0.21, 0.13, 1.0), roughness=0.32, metallic=0.86)
    make_pbr("Bronze_Plaque", color=(0.64, 0.50, 0.22, 1.0), roughness=0.25, metallic=0.88)
    make_pbr("Clock_Face", roughness=0.35, tex_file="munich_clock.png")

    # Site Context (Forecourt Plaza, Bridgewater Canal, Railway, Trees)
    make_pbr("Asphalt_Plaza", color=(0.14, 0.14, 0.15, 1.0), roughness=0.92)
    make_pbr("Paving_Forecourt", color=(0.34, 0.31, 0.29, 1.0), roughness=0.86)
    make_pbr("Horizon_Urban", color=(0.13, 0.15, 0.12, 1.0), roughness=0.96)
    make_pbr("Canal_Water", color=(0.04, 0.09, 0.08, 1.0), roughness=0.06, metallic=0.22)
    make_pbr("Ballast_Gravel", color=(0.22, 0.20, 0.18, 1.0), roughness=0.95)
    make_pbr("Rail_Steel", color=(0.38, 0.36, 0.34, 1.0), roughness=0.32, metallic=0.88)
    make_pbr("Grass_Embankment", color=(0.10, 0.22, 0.07, 1.0), roughness=0.92)
    make_pbr("Tree_Canopy", color=(0.08, 0.19, 0.05, 1.0), roughness=0.88)
    make_pbr("Tree_Trunk", color=(0.18, 0.12, 0.07, 1.0), roughness=0.92)


# ---------------------------------------------------------------------------
# Procedural Mesh Primitives (bmesh)
# ---------------------------------------------------------------------------

def create_box(name, center, size, mat, col, rot_z=0.0):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = size
    for v in bm.verts:
        v.co.x *= sx
        v.co.y *= sy
        v.co.z *= sz
    uv_layer = bm.loops.layers.uv.new("UVMap")
    for f in bm.faces:
        n = f.normal
        for loop in f.loops:
            co = loop.vert.co
            if abs(n.z) > 0.7:
                loop[uv_layer].uv = ((co.x / max(sx, 1e-4)) + 0.5, (co.y / max(sy, 1e-4)) + 0.5)
            elif abs(n.x) > 0.7:
                loop[uv_layer].uv = ((co.y / max(sy, 1e-4)) + 0.5, (co.z / max(sz, 1e-4)) + 0.5)
            else:
                loop[uv_layer].uv = ((co.x / max(sx, 1e-4)) + 0.5, (co.z / max(sz, 1e-4)) + 0.5)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    obj.location = Vector(center)
    obj.rotation_euler = Euler((0.0, 0.0, rot_z), "XYZ")
    obj.data.materials.append(mat)
    return link_obj(obj, col)


def create_tube(name, p0, p1, radius, mat, col, segs=10):
    v0 = Vector(p0)
    v1 = Vector(p1)
    diff = v1 - v0
    length = diff.length
    if length < 1e-4:
        return None
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=segs, radius1=radius, radius2=radius, depth=length)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    obj.location = (v0 + v1) * 0.5
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = diff.normalized().to_track_quat("Z", "Y")
    obj.data.materials.append(mat)
    set_smooth(obj, True)
    return link_obj(obj, col)


def create_textured_quad(name, corners, mat, col, uvs=None):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    verts = [bm.verts.new(Vector(c)) for c in corners]
    face = bm.faces.new(verts)
    uv_layer = bm.loops.layers.uv.new("UVMap")
    if uvs is None:
        uvs = [(0, 0), (1, 0), (1, 1), (0, 1)]
    for loop, uv in zip(face.loops, uvs):
        loop[uv_layer].uv = uv
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat)
    return link_obj(obj, col)


def add_tube_to_bm(bm, p0, p1, radius, segs=8):
    v0 = Vector(p0)
    v1 = Vector(p1)
    diff = v1 - v0
    length = diff.length
    if length < 1e-4:
        return
    quat = diff.normalized().to_track_quat("Z", "Y")
    mat = Matrix.Translation((v0 + v1) * 0.5) @ quat.to_matrix().to_4x4()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=segs, radius1=radius, radius2=radius, depth=length, matrix=mat)


def add_box_to_bm(bm, center, size, rot_euler=(0.0, 0.0, 0.0)):
    mat = (
        Matrix.Translation(Vector(center))
        @ Euler(rot_euler, "XYZ").to_matrix().to_4x4()
        @ Matrix.Diagonal((size[0], size[1], size[2], 1.0))
    )
    bmesh.ops.create_cube(bm, size=1.0, matrix=mat)


def finalize_bm(name, bm, mat, col, smooth=False):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat)
    set_smooth(obj, smooth)
    return link_obj(obj, col)


def build_stepped_straight_tier(
    name: str,
    side: str,  # 'W', 'E', 'N', 'S'
    span_min: float,
    span_max: float,
    dist_front: float,
    dist_back: float,
    z_front: float,
    z_back: float,
    n_steps: int,
    mat_seats,
    mat_concrete,
    col,
    soffit_drop: float = 1.4,
    u_flip: bool = False,
):
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")

    def to_world(s, d, z):
        if side == "W":
            return Vector((-d, s, z))
        elif side == "E":
            return Vector((d, s, z))
        elif side == "N":
            return Vector((s, d, z))
        elif side == "S":
            return Vector((s, -d, z))
        raise ValueError(side)

    dr = (dist_back - dist_front) / n_steps
    dz = (z_back - z_front) / n_steps

    if side in ("W", "S"):
        s0, s1 = span_min, span_max
    else:
        s0, s1 = span_max, span_min

    u0, u1 = (1.0, 0.0) if u_flip else (0.0, 1.0)
    prof0, prof1 = [], []

    v0_base = bm.verts.new(to_world(s0, dist_front, z_front - soffit_drop))
    v1_base = bm.verts.new(to_world(s1, dist_front, z_front - soffit_drop))
    prof0.append(v0_base)
    prof1.append(v1_base)

    v0_prev = bm.verts.new(to_world(s0, dist_front, z_front))
    v1_prev = bm.verts.new(to_world(s1, dist_front, z_front))
    prof0.append(v0_prev)
    prof1.append(v1_prev)

    f_front = bm.faces.new([v0_base, v1_base, v1_prev, v0_prev])
    f_front.material_index = 1

    for i in range(n_steps):
        d_b = dist_front + (i + 1) * dr
        z_a = z_front + i * dz
        z_b = z_front + (i + 1) * dz
        v_a = i / n_steps
        v_b = (i + 1) / n_steps
        v_mid = (i + 0.65) / n_steps

        v0_t = bm.verts.new(to_world(s0, d_b, z_a))
        v1_t = bm.verts.new(to_world(s1, d_b, z_a))
        prof0.append(v0_t)
        prof1.append(v1_t)
        f_tread = bm.faces.new([v0_prev, v1_prev, v1_t, v0_t])
        f_tread.material_index = 0
        for lp, uv in zip(f_tread.loops, [(u0, v_a), (u1, v_a), (u1, v_mid), (u0, v_mid)]):
            lp[uv_layer].uv = uv

        v0_r = bm.verts.new(to_world(s0, d_b, z_b))
        v1_r = bm.verts.new(to_world(s1, d_b, z_b))
        prof0.append(v0_r)
        prof1.append(v1_r)
        f_riser = bm.faces.new([v0_t, v1_t, v1_r, v0_r])
        f_riser.material_index = 0
        for lp, uv in zip(f_riser.loops, [(u0, v_mid), (u1, v_mid), (u1, v_b), (u0, v_b)]):
            lp[uv_layer].uv = uv

        v0_prev, v1_prev = v0_r, v1_r

    v0_back_bot = bm.verts.new(to_world(s0, dist_back, z_back - soffit_drop * 1.4))
    v1_back_bot = bm.verts.new(to_world(s1, dist_back, z_back - soffit_drop * 1.4))
    prof0.append(v0_back_bot)
    prof1.append(v1_back_bot)

    bm.faces.new([v0_prev, v1_prev, v1_back_bot, v0_back_bot]).material_index = 1
    bm.faces.new([v0_back_bot, v1_back_bot, v1_base, v0_base]).material_index = 1
    bm.faces.new(list(reversed(prof0))).material_index = 1
    bm.faces.new(prof1).material_index = 1

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()

    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat_seats)
    obj.data.materials.append(mat_concrete)
    return link_obj(obj, col)


def build_curved_corner_tier(
    name: str,
    corner_center,
    r_inner: float,
    r_outer: float,
    ang_start: float,
    ang_end: float,
    z_front: float,
    z_back: float,
    n_steps: int,
    n_arc: int,
    mat_seats,
    mat_concrete,
    col,
    soffit_drop: float = 1.4,
):
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    cx, cy = corner_center
    dr = (r_outer - r_inner) / n_steps
    dz = (z_back - z_front) / n_steps

    rings = []
    for j in range(n_arc + 1):
        ang = ang_start + (ang_end - ang_start) * (j / n_arc)
        ca, sa = math.cos(ang), math.sin(ang)
        ring = [
            bm.verts.new(Vector((cx + r_inner * ca, cy + r_inner * sa, z_front - soffit_drop))),
            bm.verts.new(Vector((cx + r_inner * ca, cy + r_inner * sa, z_front))),
        ]
        for i in range(n_steps):
            rb = r_inner + (i + 1) * dr
            za = z_front + i * dz
            zb = z_front + (i + 1) * dz
            ring.append(bm.verts.new(Vector((cx + rb * ca, cy + rb * sa, za))))
            ring.append(bm.verts.new(Vector((cx + rb * ca, cy + rb * sa, zb))))
        ring.append(bm.verts.new(Vector((cx + r_outer * ca, cy + r_outer * sa, z_back - soffit_drop * 1.4))))
        rings.append(ring)

    n_prof = len(rings[0])
    for j in range(n_arc):
        u0, u1 = j / n_arc, (j + 1) / n_arc
        rA, rB = rings[j], rings[j + 1]
        for k in range(n_prof):
            kn = (k + 1) % n_prof
            f = bm.faces.new([rA[k], rB[k], rB[kn], rA[kn]])
            if 1 <= k < n_prof - 2:
                f.material_index = 0
                v0 = (k - 1) / (n_prof - 3)
                v1 = k / (n_prof - 3)
                for lp, uv in zip(f.loops, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]):
                    lp[uv_layer].uv = uv
            else:
                f.material_index = 1

    bm.faces.new(list(reversed(rings[0]))).material_index = 1
    bm.faces.new(rings[-1]).material_index = 1

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()

    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat_seats)
    obj.data.materials.append(mat_concrete)
    return link_obj(obj, col)


def build_curved_wall(
    name: str,
    corner_center,
    r_inner: float,
    r_outer: float,
    ang_start: float,
    ang_end: float,
    z_bot: float,
    z_top: float,
    n_arc: int,
    mat,
    col,
    u_repeat: float = 1.0,
    u_flip: bool = False,
):
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    cx, cy = corner_center
    for j in range(n_arc):
        a0 = ang_start + (ang_end - ang_start) * (j / n_arc)
        a1 = ang_start + (ang_end - ang_start) * ((j + 1) / n_arc)
        c0, s0 = math.cos(a0), math.sin(a0)
        c1, s1 = math.cos(a1), math.sin(a1)
        pts = [
            (cx + r_inner * c0, cy + r_inner * s0, z_bot),
            (cx + r_inner * c1, cy + r_inner * s1, z_bot),
            (cx + r_outer * c1, cy + r_outer * s1, z_bot),
            (cx + r_outer * c0, cy + r_outer * s0, z_bot),
            (cx + r_inner * c0, cy + r_inner * s0, z_top),
            (cx + r_inner * c1, cy + r_inner * s1, z_top),
            (cx + r_outer * c1, cy + r_outer * s1, z_top),
            (cx + r_outer * c0, cy + r_outer * s0, z_top),
        ]
        v = [bm.verts.new(Vector(p)) for p in pts]
        bm.faces.new([v[7], v[6], v[5], v[4]])  # top (+Z)
        bm.faces.new([v[0], v[1], v[2], v[3]])  # bot (-Z)
        bm.faces.new([v[1], v[0], v[4], v[5]])  # inner (-radial)
        f_out = bm.faces.new([v[3], v[2], v[6], v[7]])  # outer (+radial, CCW a0->a1)
        u0 = (j / n_arc) * u_repeat
        u1 = ((j + 1) / n_arc) * u_repeat
        if u_flip:
            u0, u1 = u_repeat - u0, u_repeat - u1
        # Viewing from outside: a0 (v3/v7) is LEFT, a1 (v2/v6) is RIGHT; z_bot (v3/v2) is v=0, z_top (v7/v6) is v=1
        for lp, uv in zip(f_out.loops, [(u0, 0), (u1, 0), (u1, 1), (u0, 1)]):
            lp[uv_layer].uv = uv
        if j == 0:
            bm.faces.new([v[0], v[3], v[7], v[4]])
        if j == n_arc - 1:
            bm.faces.new([v[2], v[1], v[5], v[6]])
    return finalize_bm(name, bm, mat, col, smooth=False)


# ---------------------------------------------------------------------------
# 1. Pitch (105m x 68m East-West), Sloped Apron, Goals, Dugouts & SW Tunnel
# ---------------------------------------------------------------------------

def build_pitch_and_field():
    col = get_collection("01_Pitch_And_Field")

    # Main textured turf + subtle sloped Old Trafford perimeter collar (116m x 78m)
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    # 3x3 grid so outer apron slopes gently down by -0.45m like Old Trafford's real banked touchlines!
    xs = [-58.0, -54.0, 54.0, 58.0]
    ys = [-39.0, -35.5, 35.5, 39.0]
    grid = []
    for iy, y in enumerate(ys):
        row = []
        for ix, x in enumerate(xs):
            is_outer = ix in (0, 3) or iy in (0, 3)
            z = -0.45 if is_outer else 0.0
            row.append(bm.verts.new((x, y, z)))
        grid.append(row)
    for iy in range(3):
        for ix in range(3):
            v00 = grid[iy][ix]
            v10 = grid[iy][ix + 1]
            v11 = grid[iy + 1][ix + 1]
            v01 = grid[iy + 1][ix]
            f = bm.faces.new([v00, v10, v11, v01])
            for lp in f.loops:
                co = lp.vert.co
                lp[uv_layer].uv = ((co.x + 58.0) / 116.0, (co.y + 39.0) / 78.0)
    finalize_bm("Pitch_Surface", bm, MATS["Pitch_Turf"], col)

    # Goals at West (-X = -52.5, Stretford End) and East (+X = +52.5, East Stand)
    for label, sign in [("West_Goal_Stretford", -1), ("East_Goal", 1)]:
        gx = sign * 52.5
        back_x = gx + sign * 2.2
        half_w = 3.66
        h = 2.44
        r_post = 0.065

        bm_f = bmesh.new()
        add_tube_to_bm(bm_f, (gx, -half_w, 0), (gx, -half_w, h), r_post, 12)
        add_tube_to_bm(bm_f, (gx, half_w, 0), (gx, half_w, h), r_post, 12)
        add_tube_to_bm(bm_f, (gx, -half_w, h), (gx, half_w, h), r_post, 12)
        add_tube_to_bm(bm_f, (gx, -half_w, h), (back_x, -half_w, h * 0.88), 0.035, 8)
        add_tube_to_bm(bm_f, (gx, half_w, h), (back_x, half_w, h * 0.88), 0.035, 8)
        add_tube_to_bm(bm_f, (back_x, -half_w, h * 0.88), (back_x, -half_w, 0.04), 0.035, 8)
        add_tube_to_bm(bm_f, (back_x, half_w, h * 0.88), (back_x, half_w, 0.04), 0.035, 8)
        add_tube_to_bm(bm_f, (back_x, -half_w, 0.04), (back_x, half_w, 0.04), 0.035, 8)
        add_tube_to_bm(bm_f, (gx, -half_w, 0.04), (back_x, -half_w, 0.04), 0.035, 8)
        add_tube_to_bm(bm_f, (gx, half_w, 0.04), (back_x, half_w, 0.04), 0.035, 8)
        finalize_bm(f"{label}_Frame", bm_f, MATS["Goal_White"], col, smooth=True)

        bm_n = bmesh.new()
        v_fl_b = bm_n.verts.new((gx, -half_w, 0.05))
        v_fr_b = bm_n.verts.new((gx, half_w, 0.05))
        v_fl_t = bm_n.verts.new((gx, -half_w, h))
        v_fr_t = bm_n.verts.new((gx, half_w, h))
        v_bl_b = bm_n.verts.new((back_x, -half_w, 0.05))
        v_br_b = bm_n.verts.new((back_x, half_w, 0.05))
        v_bl_t = bm_n.verts.new((back_x, -half_w, h * 0.88))
        v_br_t = bm_n.verts.new((back_x, half_w, h * 0.88))
        bm_n.faces.new([v_fl_t, v_fr_t, v_br_t, v_bl_t])
        bm_n.faces.new([v_bl_b, v_br_b, v_br_t, v_bl_t])
        bm_n.faces.new([v_fl_b, v_bl_b, v_bl_t, v_fl_t])
        bm_n.faces.new([v_fr_b, v_fr_t, v_br_t, v_br_b])
        finalize_bm(f"{label}_Net", bm_n, MATS["Goal_Net"], col)

    # Corner flags (red flags!)
    for sx in (-1, 1):
        for sy in (-1, 1):
            fx, fy = sx * 52.5, sy * 34.0
            create_tube(f"CornerFlag_Pole_{sx}_{sy}", (fx, fy, 0), (fx, fy, 1.55), 0.025, MATS["Goal_White"], col, 8)
            create_box(f"CornerFlag_Cloth_{sx}_{sy}", (fx, fy - sy * 0.22, 1.38), (0.02, 0.42, 0.28), MATS["United_Red"], col)

    # Glowing Red Perimeter LED Boards sitting along the recessed track apron
    z0, z1 = -0.45, 0.55
    # North (+Y) facing -Y (viewer left = -X, right = +X)
    create_textured_quad(
        "LED_North",
        [(-56.0, 38.2, z0), (56.0, 38.2, z0), (56.0, 38.35, z1), (-56.0, 38.35, z1)],
        MATS["LED_Perimeter"],
        col,
        uvs=[(0, 0), (3, 0), (3, 1), (0, 1)],
    )
    # South (-Y) facing +Y (viewer left = +X, right = -X)
    create_textured_quad(
        "LED_South",
        [(56.0, -38.2, z0), (-56.0, -38.2, z0), (-56.0, -38.35, z1), (56.0, -38.35, z1)],
        MATS["LED_Perimeter"],
        col,
        uvs=[(0, 0), (3, 0), (3, 1), (0, 1)],
    )
    # East (+X) facing -X (viewer left = +Y, right = -Y)
    create_textured_quad(
        "LED_East",
        [(57.2, 37.5, z0), (57.2, -37.5, z0), (57.35, -37.5, z1), (57.35, 37.5, z1)],
        MATS["LED_Perimeter"],
        col,
        uvs=[(0, 0), (2, 0), (2, 1), (0, 1)],
    )
    # West (-X) facing +X (viewer left = -Y, right = +Y)
    create_textured_quad(
        "LED_West",
        [(-57.2, -37.5, z0), (-57.2, 37.5, z0), (-57.35, 37.5, z1), (-57.35, -37.5, z1)],
        MATS["LED_Perimeter"],
        col,
        uvs=[(0, 0), (2, 0), (2, 1), (0, 1)],
    )

    # Home & Away Dugouts centered on Sir Bobby Charlton Stand touchline (Y = -37.6, X = +/- 10.5)
    for tag, dx in [("Dugout_Home", -10.5), ("Dugout_Away", 10.5)]:
        create_box(f"{tag}_Base", (dx, -37.8, 0.05), (9.0, 2.0, 0.85), MATS["United_Dark"], col)
        create_box(f"{tag}_Seats", (dx, -38.0, 0.65), (8.2, 0.9, 0.8), MATS["United_Red"], col)
        create_box(f"{tag}_Canopy", (dx, -37.9, 1.95), (9.2, 2.1, 0.12), MATS["Dugout_Glass"], col)

    # Historic South-West Corner Players' Tunnel (iconic Old Trafford feature!)
    create_box("SW_Players_Tunnel_Arch", (-55.0, -37.0, 1.8), (6.5, 4.5, 0.5), MATS["United_Red"], col, rot_z=math.radians(-42))
    create_box("SW_Players_Tunnel_Void", (-55.8, -37.8, 0.6), (5.0, 3.6, 2.2), MATS["Concrete_Dark"], col, rot_z=math.radians(-42))


# ---------------------------------------------------------------------------
# 2. Sir Alex Ferguson Stand (+Y, North) — 3 Towering Tiers + White Space-Frame Roof
# ---------------------------------------------------------------------------

def build_sir_alex_ferguson_stand():
    col = get_collection("02_Sir_Alex_Ferguson_Stand")
    x_min, x_max = -53.5, 53.5
    span_x = x_max - x_min

    # --- Tier 1 (Lower Tier with iconic 'MANCHESTER / UNITED' white seat mosaic!) ---
    build_stepped_straight_tier(
        "SAF_Tier1_Lower",
        "N",
        x_min,
        x_max,
        dist_front=38.8,
        dist_back=57.2,
        z_front=1.1,
        z_back=9.6,
        n_steps=20,
        mat_seats=MATS["Seats_SAF_Lower"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.5,
        u_flip=True,  # ensures u=0 at -X (left) and u=1 at +X (right) when viewed from pitch!
    )
    create_box("SAF_Pitch_Wall", (0.0, 38.75, 0.4), (span_x, 0.4, 1.7), MATS["United_Red"], col)

    # Executive Box Glazed Ring recessed behind Tier 1
    create_box("SAF_Exec_Glass", (0.0, 57.6, 11.1), (span_x - 2.0, 0.5, 2.6), MATS["Glass_Exec_Box"], col)

    # --- Tier 2 (Middle Tier) ---
    build_stepped_straight_tier(
        "SAF_Tier2_Middle",
        "N",
        x_min,
        x_max,
        dist_front=53.5,
        dist_back=69.5,
        z_front=12.8,
        z_back=22.4,
        n_steps=16,
        mat_seats=MATS["Seats_Red"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.5,
        u_flip=True,
    )
    create_textured_quad(
        "SAF_Tier2_Fascia",
        [(x_min, 53.35, 11.4), (x_max, 53.35, 11.4), (x_max, 53.35, 12.95), (x_min, 53.35, 12.95)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.2, 0), (2.2, 1), (0, 1)],
    )

    # --- Tier 3 (Towering Steep Upper Tier) ---
    build_stepped_straight_tier(
        "SAF_Tier3_Upper",
        "N",
        x_min,
        x_max,
        dist_front=61.0,
        dist_back=76.8,
        z_front=24.2,
        z_back=34.2,
        n_steps=15,
        mat_seats=MATS["Seats_Red"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.5,
        u_flip=True,
    )
    create_textured_quad(
        "SAF_Tier3_Fascia",
        [(x_min, 60.85, 22.8), (x_max, 60.85, 22.8), (x_max, 60.85, 24.35), (x_min, 60.85, 24.35)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.2, 0), (2.2, 1), (0, 1)],
    )

    # --- Iconic Red-and-Charcoal North Exterior Facade & Projecting Stair Towers (aerial_2023.jpg!) ---
    create_box("SAF_Rear_MainWall", (0.0, 77.8, 17.5), (span_x + 4.0, 2.0, 35.0), MATS["Steel_Charcoal"], col)
    # Bold horizontal crimson-red architectural bands wrapping the North facade (aerial_2023.jpg left foreground!)
    for bz, bh in [(9.5, 4.2), (18.5, 4.5), (27.5, 4.8)]:
        create_box(f"SAF_RedBand_{int(bz)}", (0.0, 79.1, bz), (span_x + 2.0, 1.0, bh), MATS["United_Red_Cladding"], col)
    # Continuous dark-green glass concourse bands between the red panels
    for gz in [14.0, 23.0, 32.0]:
        create_box(f"SAF_GlassStrip_{int(gz)}", (0.0, 79.0, gz), (span_x + 1.0, 0.7, 3.8), MATS["Glass_Green_Curtain"], col)
    # 4 Massive Projecting Dark-Grey Stair & Escalator Monolith Towers along North face!
    for tx in [-39.0, -14.0, 14.0, 39.0]:
        create_box(f"SAF_StairTower_{int(tx)}", (tx, 82.2, 17.0), (10.5, 6.8, 34.0), MATS["Steel_Charcoal"], col)
        create_box(f"SAF_StairTowerCap_{int(tx)}", (tx, 82.2, 34.4), (11.2, 7.4, 0.9), MATS["Tower_Aluminium"], col)
        create_box(f"SAF_StairTowerRedAccent_{int(tx)}", (tx, 85.65, 24.0), (10.8, 0.35, 3.5), MATS["United_Red_Cladding"], col)

    # --- Iconic Towering Cantilever Roof + Giant White Tubular Space-Frame Superstructure ---
    y_rf = 37.5   # Overhanging leading edge
    y_mid = 52.0  # Split between translucent polycarbonate skylight & ribbed rear deck
    y_rb = 81.5   # Rear overhang
    z_rf = 37.8
    z_rb = 35.6

    def roof_z(y):
        t = (y - y_rf) / (y_rb - y_rf)
        return z_rf + (z_rb - z_rf) * t

    # Front polycarbonate skylight + Rear ribbed roof deck
    bm_poly = bmesh.new()
    v0 = bm_poly.verts.new((x_min, y_rf, roof_z(y_rf)))
    v1 = bm_poly.verts.new((x_max, y_rf, roof_z(y_rf)))
    v2 = bm_poly.verts.new((x_max, y_mid, roof_z(y_mid)))
    v3 = bm_poly.verts.new((x_min, y_mid, roof_z(y_mid)))
    bm_poly.faces.new([v0, v1, v2, v3])
    bmesh.ops.solidify(bm_poly, geom=list(bm_poly.faces), thickness=0.10)
    finalize_bm("SAF_Roof_Polycarbonate", bm_poly, MATS["Roof_Polycarb"], col)

    bm_deck = bmesh.new()
    d0 = bm_deck.verts.new((x_min, y_mid, roof_z(y_mid)))
    d1 = bm_deck.verts.new((x_max, y_mid, roof_z(y_mid)))
    d2 = bm_deck.verts.new((x_max, y_rb, roof_z(y_rb)))
    d3 = bm_deck.verts.new((x_min, y_rb, roof_z(y_rb)))
    bm_deck.faces.new([d0, d1, d2, d3])
    bmesh.ops.solidify(bm_deck, geom=list(bm_deck.faces), thickness=0.45)
    finalize_bm("SAF_Roof_Deck", bm_deck, MATS["Roof_White_Deck"], col)

    # Bold White Leading Roof Fascia carrying iconic red "SIR ALEX FERGUSON STAND" lettering!
    create_box("SAF_Roof_FrontFascia", (0.0, y_rf, z_rf + 0.1), (span_x, 0.8, 2.3), MATS["Steel_White"], col)
    create_textured_quad(
        "SAF_Roof_Sign",
        [(-34.0, y_rf - 0.45, z_rf - 0.95), (34.0, y_rf - 0.45, z_rf - 0.95), (34.0, y_rf - 0.45, z_rf + 1.15), (-34.0, y_rf - 0.45, z_rf + 1.15)],
        MATS["Roof_Sign_SAF"],
        col,
    )

    # MASSIVE WHITE TUBULAR SPACE-FRAME ROOF TRUSS SUPERSTRUCTURE (aerial_2023.jpg & saf_stand.jpg!)
    bm_truss = bmesh.new()
    bm_lights = bmesh.new()

    n_bays = 10
    xs_truss = [x_min + i * (span_x / n_bays) for i in range(n_bays + 1)]
    n_p = 7
    ys_p = [y_rf + k * ((y_rb - y_rf) / n_p) for k in range(n_p + 1)]

    # Tapered arch profile height along X (ends gently taper down into the quadrants just like saf_stand.jpg!)
    def truss_depth(x, k):
        u = abs(x) / (span_x * 0.5)
        x_scale = 1.0 - 0.25 * (u ** 4)
        # Tallest over front-middle cantilever (6.8m high!), tapering at very front & rear
        k_profile = [0.55, 0.88, 1.0, 1.0, 0.96, 0.85, 0.72, 0.55][k]
        return 6.4 * x_scale * k_profile

    for tx in xs_truss:
        bot_pts = [Vector((tx, y, roof_z(y) + 0.4)) for y in ys_p]
        top_pts = [Vector((tx, y, roof_z(y) + 0.4 + truss_depth(tx, k))) for k, y in enumerate(ys_p)]
        for k in range(n_p):
            add_tube_to_bm(bm_truss, bot_pts[k], bot_pts[k + 1], 0.26, 8)
            add_tube_to_bm(bm_truss, top_pts[k], top_pts[k + 1], 0.28, 8)
            add_tube_to_bm(bm_truss, bot_pts[k], top_pts[k], 0.16, 6)
            if k % 2 == 0:
                add_tube_to_bm(bm_truss, bot_pts[k], top_pts[k + 1], 0.16, 6)
            else:
                add_tube_to_bm(bm_truss, top_pts[k], bot_pts[k + 1], 0.16, 6)
        add_tube_to_bm(bm_truss, bot_pts[-1], top_pts[-1], 0.18, 6)

    # Longitudinal white spine trusses & roof-plane diagonal bracing
    for k in range(n_p + 1):
        y = ys_p[k]
        for i in range(n_bays):
            x0, x1 = xs_truss[i], xs_truss[i + 1]
            t0 = Vector((x0, y, roof_z(y) + 0.4 + truss_depth(x0, k)))
            t1 = Vector((x1, y, roof_z(y) + 0.4 + truss_depth(x1, k)))
            b0 = Vector((x0, y, roof_z(y) + 0.4))
            b1 = Vector((x1, y, roof_z(y) + 0.4))
            add_tube_to_bm(bm_truss, t0, t1, 0.22, 6)
            if k in (0, 2, 4, 6, 7):
                add_tube_to_bm(bm_truss, b0, b1, 0.16, 6)
            if k < n_p and (i + k) % 2 == 0:
                yn = ys_p[k + 1]
                tn = Vector((x1, yn, roof_z(yn) + 0.4 + truss_depth(x1, k + 1)))
                add_tube_to_bm(bm_truss, t0, tn, 0.12, 6)

    # Floodlight array mounted along SAF leading edge
    for i in range(30):
        fx = -48.0 + i * (96.0 / 29.0)
        add_box_to_bm(bm_lights, (fx, y_rf - 0.1, z_rf - 1.25), (1.5, 0.4, 0.55), (0.35, 0.0, 0.0))

    finalize_bm("SAF_SpaceFrame_Trusses", bm_truss, MATS["Steel_White"], col, smooth=True)
    finalize_bm("SAF_Floodlights", bm_lights, MATS["Floodlight_Emissive"], col)


# ---------------------------------------------------------------------------
# 3. Sir Bobby Charlton Stand (-Y, South) — Iconic Lower Single-Tier Main Stand
# ---------------------------------------------------------------------------

def build_sir_bobby_charlton_stand():
    col = get_collection("03_Sir_Bobby_Charlton_Stand")
    x_min, x_max = -53.5, 53.5
    span_x = x_max - x_min

    # --- Deep Iconic Single Main Tier (Noticeably lower than SAF Stand! — sbc_stand.jpg) ---
    build_stepped_straight_tier(
        "SBC_Main_Tier",
        "S",
        x_min,
        x_max,
        dist_front=39.2,
        dist_back=61.5,
        z_front=1.0,
        z_back=12.6,
        n_steps=24,
        mat_seats=MATS["Seats_Red"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.5,
    )
    create_box("SBC_Pitch_Wall", (0.0, -39.15, 0.35), (span_x, 0.4, 1.6), MATS["United_Red"], col)

    # Central Directors' Box / Executive Hospitality Strip along rear of main tier
    create_box("SBC_Exec_Boxes", (0.0, -62.0, 14.4), (span_x - 2.0, 1.0, 3.6), MATS["Glass_Exec_Box"], col)
    # Iconic Central Hanging Broadcast / TV Gantry under South roof (visible in sbc_stand.jpg!)
    create_box("SBC_TV_Gantry", (0.0, -49.5, 18.8), (18.0, 3.2, 1.9), MATS["Steel_Charcoal"], col)
    create_box("SBC_TV_Gantry_Glass", (0.0, -47.85, 18.8), (16.5, 0.2, 1.2), MATS["Glass_Exec_Box"], col)

    # Solid Historic Manchester Red-Brick & Grey Rear Wall facing the Railway (-Y)
    create_box("SBC_Rear_BrickWall", (0.0, -64.5, 10.2), (span_x + 4.0, 2.2, 20.4), MATS["Manchester_Brick"], col)
    create_box("SBC_Rear_RedStripe", (0.0, -65.7, 15.8), (span_x + 2.0, 0.4, 2.4), MATS["United_Red_Cladding"], col)

    # --- Lower Cantilevered Roof (Z = 21.6m vs 37.8m on SAF Stand — THE Old Trafford silhouette!) ---
    y_rf = -38.8
    y_rb = -66.5
    z_rf = 21.8
    z_rb = 19.8

    def sbc_z(y):
        t = (y_rf - y) / (y_rf - y_rb)
        return z_rf + (z_rb - z_rf) * t

    bm_deck = bmesh.new()
    v0 = bm_deck.verts.new((x_min - 2.0, y_rf, sbc_z(y_rf)))
    v1 = bm_deck.verts.new((x_max + 2.0, y_rf, sbc_z(y_rf)))
    v2 = bm_deck.verts.new((x_max + 2.0, y_rb, sbc_z(y_rb)))
    v3 = bm_deck.verts.new((x_min - 2.0, y_rb, sbc_z(y_rb)))
    bm_deck.faces.new([v0, v3, v2, v1])
    bmesh.ops.solidify(bm_deck, geom=list(bm_deck.faces), thickness=0.45)
    finalize_bm("SBC_Roof_Deck", bm_deck, MATS["Roof_Silver_Rib"], col)

    # Crisp White Leading Roof Fascia + bold red "SIR BOBBY CHARLTON STAND" sign (sbc_stand.jpg!)
    create_box("SBC_Roof_FrontFascia", (0.0, y_rf, z_rf + 0.1), (span_x + 4.0, 0.75, 2.1), MATS["Steel_White"], col)
    create_textured_quad(
        "SBC_Roof_Sign",
        [(34.0, y_rf + 0.42, z_rf - 0.85), (-34.0, y_rf + 0.42, z_rf - 0.85), (-34.0, y_rf + 0.42, z_rf + 1.05), (34.0, y_rf + 0.42, z_rf + 1.05)],
        MATS["Roof_Sign_SBC"],
        col,
    )

    # Neat Exposed White Steel Cantilever Truss Rails on top of Sir Bobby Charlton Roof (aerial_2023.jpg!)
    bm_truss = bmesh.new()
    bm_lights = bmesh.new()
    n_bays = 10
    xs_t = [x_min + i * (span_x / n_bays) for i in range(n_bays + 1)]
    ys_t = [y_rf, -46.0, -54.0, -61.0, y_rb]
    for tx in xs_t:
        for k in range(len(ys_t) - 1):
            y0, y1 = ys_t[k], ys_t[k + 1]
            p0b, p1b = Vector((tx, y0, sbc_z(y0) + 0.3)), Vector((tx, y1, sbc_z(y1) + 0.3))
            p0t, p1t = p0b + Vector((0, 0, 2.2)), p1b + Vector((0, 0, 2.2))
            add_tube_to_bm(bm_truss, p0b, p1b, 0.16, 6)
            add_tube_to_bm(bm_truss, p0t, p1t, 0.18, 6)
            add_tube_to_bm(bm_truss, p0b, p0t, 0.12, 6)
            add_tube_to_bm(bm_truss, p0b, p1t, 0.11, 6)
    for y in [y_rf, -54.0, y_rb]:
        for i in range(n_bays):
            add_tube_to_bm(bm_truss, (xs_t[i], y, sbc_z(y) + 2.5), (xs_t[i + 1], y, sbc_z(y) + 2.5), 0.16, 6)

    for i in range(28):
        fx = -48.0 + i * (96.0 / 27.0)
        add_box_to_bm(bm_lights, (fx, y_rf + 0.1, z_rf - 1.15), (1.4, 0.38, 0.5), (-0.35, 0.0, 0.0))

    finalize_bm("SBC_Roof_Trusses", bm_truss, MATS["Steel_White"], col, smooth=True)
    finalize_bm("SBC_Floodlights", bm_lights, MATS["Floodlight_Emissive"], col)


# ---------------------------------------------------------------------------
# 4. Stretford End (-X, West) & East Stand (+X, East) + Iconic Curved Glass Facade
# ---------------------------------------------------------------------------

def build_end_stand(side: str):
    """Builds either the Stretford End ('W', -X) or East Stand ('E', +X) with 2 steep tiers & towering white cantilever truss roof."""
    is_east = side == "E"
    sgn = 1.0 if is_east else -1.0
    prefix = "East" if is_east else "Stretford"
    col = get_collection("05_East_Stand_And_Plaza" if is_east else "04_Stretford_End")

    y_min, y_max = -36.5, 36.5
    span_y = y_max - y_min

    # --- Tier 1 (Lower Tier) ---
    build_stepped_straight_tier(
        f"{prefix}_Tier1_Lower",
        side,
        y_min,
        y_max,
        dist_front=58.0,
        dist_back=77.5,
        z_front=1.1,
        z_back=11.0,
        n_steps=20,
        mat_seats=MATS["Seats_East_Lower"] if is_east else MATS["Seats_Red"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.5,
    )
    create_box(f"{prefix}_Pitch_Wall", (sgn * 57.95, 0.0, 0.4), (0.4, span_y, 1.7), MATS["United_Red"], col)

    # Executive Box Glazed Ring between Tier 1 & Tier 2
    create_box(f"{prefix}_Exec_Glass", (sgn * 77.9, 0.0, 12.6), (0.5, span_y - 2.0, 2.5), MATS["Glass_Exec_Box"], col)

    # --- Tier 2 (Steep Towering Upper Tier) ---
    build_stepped_straight_tier(
        f"{prefix}_Tier2_Upper",
        side,
        y_min,
        y_max,
        dist_front=71.8,
        dist_back=91.0,
        z_front=14.4,
        z_back=29.2,
        n_steps=20,
        mat_seats=MATS["Seats_Red"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.5,
    )
    if is_east:
        fascia_pts = [(71.65, y_max, 13.0), (71.65, y_min, 13.0), (71.65, y_min, 14.55), (71.65, y_max, 14.55)]
    else:
        fascia_pts = [(-71.65, y_min, 13.0), (-71.65, y_max, 13.0), (-71.65, y_max, 14.55), (-71.65, y_min, 14.55)]
    create_textured_quad(
        f"{prefix}_Tier2_Fascia",
        fascia_pts,
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (1.8, 0), (1.8, 1), (0, 1)],
    )

    # --- Towering Cantilever Roof + Massive White External Space-Frame Truss (aerial_2023.jpg & east_facade.jpg!) ---
    x_rf = sgn * 56.8
    x_mid = sgn * 72.5
    x_rb = sgn * 96.0
    z_rf = 35.0
    z_rb = 32.8

    def end_roof_z(x):
        t = abs(x - x_rf) / abs(x_rb - x_rf)
        return z_rf + (z_rb - z_rf) * t

    # Front translucent skylight + rear ribbed metal roof
    bm_poly = bmesh.new()
    p0 = bm_poly.verts.new((x_rf, y_min, end_roof_z(x_rf)))
    p1 = bm_poly.verts.new((x_rf, y_max, end_roof_z(x_rf)))
    p2 = bm_poly.verts.new((x_mid, y_max, end_roof_z(x_mid)))
    p3 = bm_poly.verts.new((x_mid, y_min, end_roof_z(x_mid)))
    bm_poly.faces.new([p0, p1, p2, p3] if is_east else [p0, p3, p2, p1])
    bmesh.ops.solidify(bm_poly, geom=list(bm_poly.faces), thickness=0.10)
    finalize_bm(f"{prefix}_Roof_Polycarb", bm_poly, MATS["Roof_Polycarb"], col)

    bm_deck = bmesh.new()
    d0 = bm_deck.verts.new((x_mid, y_min, end_roof_z(x_mid)))
    d1 = bm_deck.verts.new((x_mid, y_max, end_roof_z(x_mid)))
    d2 = bm_deck.verts.new((x_rb, y_max, end_roof_z(x_rb)))
    d3 = bm_deck.verts.new((x_rb, y_min, end_roof_z(x_rb)))
    bm_deck.faces.new([d0, d1, d2, d3] if is_east else [d0, d3, d2, d1])
    bmesh.ops.solidify(bm_deck, geom=list(bm_deck.faces), thickness=0.45)
    finalize_bm(f"{prefix}_Roof_Deck", bm_deck, MATS["Roof_White_Deck"], col)

    create_box(f"{prefix}_Roof_FrontFascia", (x_rf, 0.0, z_rf + 0.1), (0.8, span_y, 2.2), MATS["Steel_White"], col)

    # Glazed South Side Wind-Screen closing the dramatic height step down to Sir Bobby Charlton Stand (east_stand_inside.jpg!)
    z_ws_bot = 21.5
    ws_y = y_min + 0.4
    create_textured_quad(
        f"{prefix}_South_WindScreen",
        [(x_rf, ws_y, z_ws_bot), (x_rb - sgn * 4.0, ws_y, z_ws_bot), (x_rb - sgn * 4.0, ws_y, z_rb), (x_rf, ws_y, z_rf)],
        MATS["Roof_Polycarb"],
        col,
    )
    bm_wm = bmesh.new()
    for k in range(8):
        wx = x_rf + (x_rb - sgn * 4.0 - x_rf) * (k / 7.0)
        add_tube_to_bm(bm_wm, (wx, ws_y, z_ws_bot), (wx, ws_y, end_roof_z(wx)), 0.16, 6)
    finalize_bm(f"{prefix}_South_WindScreen_Mullions", bm_wm, MATS["Steel_Charcoal"], col)

    # Massive White External Space-Frame Cantilever Trusses over Roof + Dramatic Rear Overhang Cage!
    bm_truss = bmesh.new()
    bm_lights = bmesh.new()
    n_bays = 7
    ys_t = [y_min + i * (span_y / n_bays) for i in range(n_bays + 1)]
    n_p = 6
    xs_p = [x_rf + k * ((x_rb - x_rf) / n_p) for k in range(n_p + 1)]

    for ty in ys_t:
        bot_pts = [Vector((x, ty, end_roof_z(x) + 0.4)) for x in xs_p]
        top_pts = []
        for k, x in enumerate(xs_p):
            th = 6.2 * [0.45, 0.78, 0.96, 1.0, 0.96, 0.85, 0.65][k]
            top_pts.append(Vector((x, ty, end_roof_z(x) + 0.4 + th)))
        for k in range(n_p):
            add_tube_to_bm(bm_truss, bot_pts[k], bot_pts[k + 1], 0.25, 8)
            add_tube_to_bm(bm_truss, top_pts[k], top_pts[k + 1], 0.27, 8)
            add_tube_to_bm(bm_truss, bot_pts[k], top_pts[k], 0.16, 6)
            if k % 2 == 0:
                add_tube_to_bm(bm_truss, bot_pts[k], top_pts[k + 1], 0.16, 6)
            else:
                add_tube_to_bm(bm_truss, top_pts[k], bot_pts[k + 1], 0.16, 6)
        add_tube_to_bm(bm_truss, bot_pts[-1], top_pts[-1], 0.18, 6)

        # Iconic overhanging rear space-frame cantilever beak (visible in aerial_2023.jpg & east_facade.jpg!)
        p_beak_top = top_pts[-1] + Vector((sgn * 4.5, 0, -1.2))
        p_beak_bot = bot_pts[-1] + Vector((sgn * 3.0, 0, -4.8))
        add_tube_to_bm(bm_truss, top_pts[-1], p_beak_top, 0.24, 6)
        add_tube_to_bm(bm_truss, p_beak_top, p_beak_bot, 0.24, 6)
        add_tube_to_bm(bm_truss, bot_pts[-1], p_beak_bot, 0.22, 6)
        add_tube_to_bm(bm_truss, bot_pts[-1], p_beak_top, 0.15, 6)

    for k in range(n_p + 1):
        x = xs_p[k]
        th = 6.2 * [0.45, 0.78, 0.96, 1.0, 0.96, 0.85, 0.65][k]
        zt = end_roof_z(x) + 0.4 + th
        zb = end_roof_z(x) + 0.4
        for i in range(n_bays):
            add_tube_to_bm(bm_truss, (x, ys_t[i], zt), (x, ys_t[i + 1], zt), 0.22, 6)
            if k in (0, 2, 4, 6):
                add_tube_to_bm(bm_truss, (x, ys_t[i], zb), (x, ys_t[i + 1], zb), 0.16, 6)

    for i in range(20):
        fy = -32.0 + i * (64.0 / 19.0)
        add_box_to_bm(bm_lights, (x_rf - sgn * 0.1, fy, z_rf - 1.15), (0.38, 1.4, 0.5), (0.0, -sgn * 0.35, 0.0))

    finalize_bm(f"{prefix}_SpaceFrame_Trusses", bm_truss, MATS["Steel_White"], col, smooth=True)
    finalize_bm(f"{prefix}_Floodlights", bm_lights, MATS["Floodlight_Emissive"], col)

    # --- Exterior Facades ---
    if is_east:
        build_east_exterior_and_plaza(col)
    else:
        # Stretford End Exterior (-X): Iconic red brick + crimson cladding + projecting grey stair towers
        create_box("Stretford_Rear_Wall", (-92.2, 0.0, 16.0), (2.2, span_y + 2.0, 32.0), MATS["Manchester_Brick"], col)
        create_box("Stretford_RedBand_High", (-93.4, 0.0, 24.5), (0.8, span_y, 4.8), MATS["United_Red_Cladding"], col)
        create_box("Stretford_GlassBand", (-93.3, 0.0, 17.5), (0.6, span_y - 4.0, 6.0), MATS["Glass_Green_Curtain"], col)
        for ty in [-22.0, 22.0]:
            create_box(f"Stretford_Tower_{int(ty)}", (-95.0, ty, 15.5), (5.5, 9.0, 31.0), MATS["Steel_Charcoal"], col)
            create_box(f"Stretford_TowerCap_{int(ty)}", (-95.0, ty, 31.4), (6.0, 9.5, 0.8), MATS["Tower_Aluminium"], col)


def build_east_exterior_and_plaza(col):
    """
    World-famous Old Trafford East Stand Curved Glass Exterior Facade (east_facade.jpg):
    - Sweeping bowed dark-green tinted glass curtain wall with crisp steel mullions
    - Giant illuminated red 'MANCHESTER UNITED' sign across the curved glass crest
    - Circular Manchester United crest medallion
    - Flanking Manchester red-brick & charcoal stair towers + Munich Memorial Clock (SE corner)
    - East Forecourt Plaza with The United Trinity bronze monument (Best, Law, Charlton)!
    """
    # Solid inner concrete backing behind curved glass atrium
    create_box("East_Rear_Core", (92.0, 0.0, 15.8), (2.0, 74.0, 31.6), MATS["Steel_Charcoal"], col)

    # Sweeping Bowed Green-Tinted Glass Curtain Wall (center at X=68, R=30m -> bows out to X=98m at Y=0!)
    bm_glass = bmesh.new()
    bm_mul = bmesh.new()
    n_arc = 22
    y_min, y_max = -26.0, 26.0

    def east_curve_x(y):
        u = y / 26.0
        return 98.2 - 5.2 * (u * u)

    for i in range(n_arc):
        y0 = y_min + (y_max - y_min) * (i / n_arc)
        y1 = y_min + (y_max - y_min) * ((i + 1) / n_arc)
        x0, x1 = east_curve_x(y0), east_curve_x(y1)
        v0 = bm_glass.verts.new((x0, y0, 4.5))
        v1 = bm_glass.verts.new((x1, y1, 4.5))
        v2 = bm_glass.verts.new((x1, y1, 29.5))
        v3 = bm_glass.verts.new((x0, y0, 29.5))
        bm_glass.faces.new([v0, v1, v2, v3])
        # Vertical dark mullions
        add_tube_to_bm(bm_mul, (x0 + 0.12, y0, 4.5), (x0 + 0.12, y0, 29.5), 0.12, 6)
        # Horizontal transoms every 4m
        for hz in [4.5, 8.8, 13.2, 17.6, 22.0, 26.4, 29.5]:
            add_tube_to_bm(bm_mul, (x0 + 0.12, y0, hz), (x1 + 0.12, y1, hz), 0.10, 6)

    bmesh.ops.solidify(bm_glass, geom=list(bm_glass.faces), thickness=0.4)
    finalize_bm("East_Curved_GlassFacade", bm_glass, MATS["Glass_Green_Curtain"], col)
    finalize_bm("East_Glass_Mullions", bm_mul, MATS["Steel_Dark"], col)

    # Curved Giant Red "MANCHESTER UNITED" Illuminated Sign Panel cresting the glass atrium!
    bm_sign = bmesh.new()
    uv_s = bm_sign.loops.layers.uv.new("UVMap")
    n_s = 16
    sy_min, sy_max = -22.5, 22.5
    for i in range(n_s):
        y0 = sy_min + (sy_max - sy_min) * (i / n_s)
        y1 = sy_min + (sy_max - sy_min) * ((i + 1) / n_s)
        x0, x1 = east_curve_x(y0) + 0.35, east_curve_x(y1) + 0.35
        v0 = bm_sign.verts.new((x0, y0, 23.2))
        v1 = bm_sign.verts.new((x1, y1, 23.2))
        v2 = bm_sign.verts.new((x1, y1, 28.4))
        v3 = bm_sign.verts.new((x0, y0, 28.4))
        f = bm_sign.faces.new([v0, v1, v2, v3])
        u0, u1 = i / n_s, (i + 1) / n_s
        for lp, uv in zip(f.loops, [(u0, 0), (u1, 0), (u1, 1), (u0, 1)]):
            lp[uv_s].uv = uv
    finalize_bm("East_Curved_ManUtd_Sign", bm_sign, MATS["East_Glass_Sign"], col)

    # Curved Red Roof Parapet Brow & Ground Megastore Entrance Canopy
    bm_brow = bmesh.new()
    for i in range(n_arc):
        y0 = y_min + (y_max - y_min) * (i / n_arc)
        y1 = y_min + (y_max - y_min) * ((i + 1) / n_arc)
        x0, x1 = east_curve_x(y0), east_curve_x(y1)
        add_tube_to_bm(bm_brow, (x0 + 0.3, y0, 29.8), (x1 + 0.3, y1, 29.8), 0.55, 8)
    finalize_bm("East_Curved_RedBrow", bm_brow, MATS["United_Red_Cladding"], col)

    create_box("East_Megastore_Base", (94.0, 0.0, 2.25), (6.0, 52.0, 4.5), MATS["Steel_Charcoal"], col)
    create_box("East_Entrance_Canopy", (98.5, 0.0, 4.6), (4.5, 36.0, 0.45), MATS["Tower_Aluminium"], col)

    # Circular Manchester United Crest Medallion centered above entrance canopy (facing +X)
    create_textured_quad(
        "East_Crest_Medallion",
        [(98.7, -2.4, 15.6), (98.7, 2.4, 15.6), (98.7, 2.4, 20.4), (98.7, -2.4, 20.4)],
        MATS["ManUtd_Crest"],
        col,
    )

    # Flanking Warm Manchester Red-Brick & Charcoal Corner Towers (matching east_facade.jpg!)
    for tag, ty in [("East_BrickTower_S", -31.5), ("East_BrickTower_N", 31.5)]:
        create_box(tag, (93.5, ty, 13.5), (9.0, 11.5, 27.0), MATS["Manchester_Brick"], col)
        create_box(f"{tag}_Trim", (93.5, ty, 27.4), (9.6, 12.0, 0.9), MATS["Steel_Charcoal"], col)
        create_box(f"{tag}_SideGrey", (95.5, ty - (5.8 if ty < 0 else -5.8), 11.5), (6.5, 3.2, 23.0), MATS["Steel_Charcoal"], col)

    # Munich Memorial Clock mounted on the South-East Red Brick corner tower (hands frozen at 3:04, Feb 6th 1958!)
    create_box("Munich_Clock_Housing", (98.2, -31.5, 11.5), (0.4, 2.5, 2.5), MATS["Steel_Dark"], col)
    create_textured_quad(
        "Munich_Clock_Dial",
        [(98.45, -32.6, 10.4), (98.45, -30.4, 10.4), (98.45, -30.4, 12.6), (98.45, -32.6, 12.6)],
        MATS["Clock_Face"],
        col,
    )

    # --- The United Trinity Monument (Best, Law, Charlton) on East Forecourt Plaza! ---
    tx, ty = 118.0, 0.0
    create_box("Trinity_Plinth_Base", (tx, ty, 0.35), (4.4, 7.8, 0.7), MATS["Granite_Black"], col)
    create_box("Trinity_Plinth_Main", (tx, ty, 1.55), (2.5, 6.0, 1.8), MATS["Granite_Black"], col)
    create_box("Trinity_Plinth_Plaque", (tx + 1.28, ty, 1.55), (0.06, 2.8, 0.75), MATS["Bronze_Plaque"], col)
    # 3 Sculpted Bronze Figures (George Best, Denis Law with iconic raised right arm, Sir Bobby Charlton)
    bm_br = bmesh.new()
    for fig_y, pose in [(-1.55, "left"), (0.0, "center"), (1.55, "right")]:
        # Athletic stride legs, torso, broad shoulders, head
        add_tube_to_bm(bm_br, (tx - 0.10, ty + fig_y - 0.18, 2.45), (tx, ty + fig_y - 0.14, 3.80), 0.14, 8)
        add_tube_to_bm(bm_br, (tx + 0.10, ty + fig_y + 0.18, 2.45), (tx, ty + fig_y + 0.14, 3.80), 0.14, 8)
        add_tube_to_bm(bm_br, (tx, ty + fig_y, 3.72), (tx, ty + fig_y, 4.82), 0.27, 10)
        add_tube_to_bm(bm_br, (tx, ty + fig_y - 0.42, 4.65), (tx, ty + fig_y + 0.42, 4.65), 0.14, 8)
        bmesh.ops.create_icosphere(bm_br, subdivisions=2, radius=0.23, matrix=Matrix.Translation((tx, ty + fig_y, 5.14)))
        if pose == "center":
            # Denis Law's iconic raised celebration arm + arm around Charlton
            add_tube_to_bm(bm_br, (tx, ty + fig_y - 0.38, 4.65), (tx + 0.18, ty + fig_y - 0.58, 5.95), 0.095, 8)
            add_tube_to_bm(bm_br, (tx, ty + fig_y + 0.38, 4.62), (tx, ty + fig_y + 1.15, 4.55), 0.09, 8)
        elif pose == "left":
            # George Best gesturing outward + arm linking toward Law
            add_tube_to_bm(bm_br, (tx, ty + fig_y - 0.38, 4.62), (tx + 0.22, ty + fig_y - 0.72, 4.95), 0.09, 8)
            add_tube_to_bm(bm_br, (tx, ty + fig_y + 0.38, 4.62), (tx, ty + fig_y + 1.05, 4.58), 0.09, 8)
        else:
            # Sir Bobby Charlton arm linked with Law + outstretched celebratory fist
            add_tube_to_bm(bm_br, (tx, ty + fig_y - 0.38, 4.62), (tx, ty + fig_y - 1.05, 4.56), 0.09, 8)
            add_tube_to_bm(bm_br, (tx, ty + fig_y + 0.38, 4.62), (tx + 0.22, ty + fig_y + 0.75, 5.10), 0.09, 8)
    finalize_bm("Trinity_Bronze_Statues", bm_br, MATS["Statue_Bronze"], col, smooth=True)


# ---------------------------------------------------------------------------
# 5. NW & NE Towering 3-Tier Quadrants + SW & SE Lower Corners + Scoreboards
# ---------------------------------------------------------------------------

def build_quadrants_and_corners():
    col = get_collection("06_Quadrants_And_Corners")

    # --- NW Quadrant (-X, +Y) & NE Quadrant (+X, +Y): Towering 3-Tier Curved Corner Bowls! ---
    quads = [
        ("NW_Quad", (-53.5, 36.5), math.pi * 0.5, math.pi, "Banner_Welcome_OT", "Banner_Theatre"),
        ("NE_Quad", (53.5, 36.5), 0.0, math.pi * 0.5, "Banner_Theatre", "Banner_Welcome_OT"),
    ]
    for qname, qctr, a0, a1, ban_a, ban_b in quads:
        cx, cy = qctr
        # 3 Sweeping Curved Seating Tiers matching SAF + Stretford/East seamlessly!
        build_curved_corner_tier(
            f"{qname}_Tier1", qctr, 3.0, 21.5, a0, a1, 1.1, 10.2, 18, 14,
            MATS["Seats_Red"], MATS["Concrete_Dark"], col, 1.4,
        )
        build_curved_corner_tier(
            f"{qname}_Tier2", qctr, 17.0, 33.0, a0, a1, 12.8, 22.4, 15, 14,
            MATS["Seats_Red"], MATS["Concrete_Dark"], col, 1.4,
        )
        build_curved_corner_tier(
            f"{qname}_Tier3", qctr, 24.5, 39.2, a0, a1, 24.2, 33.8, 14, 14,
            MATS["Seats_Red"], MATS["Concrete_Dark"], col, 1.4,
        )

        # Iconic Curved Dark-Green Exterior Curtain-Wall Enclosure + Crimson Banner Bands (aerial_2023.jpg!)
        build_curved_wall(f"{qname}_BaseConcrete", qctr, 39.6, 41.4, a0, a1, 0.0, 8.5, 14, MATS["Steel_Charcoal"], col)
        build_curved_wall(
            f"{qname}_LowerRedBanner", qctr, 40.0, 41.7, a0, a1, 8.5, 12.2, 14, MATS[ban_a], col, u_repeat=2.0, u_flip=False,
        )
        build_curved_wall(f"{qname}_GlassCurtain", qctr, 39.8, 41.3, a0, a1, 12.2, 26.5, 14, MATS["Glass_Green_Curtain"], col)
        build_curved_wall(f"{qname}_UpperRedBand", qctr, 39.9, 41.6, a0, a1, 26.5, 31.8, 14, MATS["United_Red_Cladding"], col)
        build_curved_wall(f"{qname}_ParapetSilver", qctr, 39.6, 41.8, a0, a1, 31.8, 34.4, 14, MATS["Tower_Aluminium"], col)

        # Sculptural Twin-Fin Silver Aluminium Corner Atrium Tower at 45° Quadrant Apex (aerial_2023.jpg bottom-center!!)
        amid = 0.5 * (a0 + a1)
        dir_out = Vector((math.cos(amid), math.sin(amid), 0.0))
        tan_v = Vector((-math.sin(amid), math.cos(amid), 0.0))
        t_pos = Vector((cx, cy, 0.0)) + dir_out * 42.6
        rot_t = amid - math.pi * 0.5
        # Central glass lift shaft + twin dramatic angled silver aluminium fins with dark horizontal cladding reveals!
        create_box(f"{qname}_ApexGlassShaft", (t_pos.x, t_pos.y, 17.2), (6.5, 6.2, 34.4), MATS["Glass_Green_Curtain"], col, rot_z=rot_t)
        for f_sgn in (-1.0, 1.0):
            fp = t_pos + tan_v * (f_sgn * 4.4) + dir_out * 1.2
            f_rot = rot_t + f_sgn * math.radians(14)
            create_box(f"{qname}_ApexFin_{int(f_sgn)}", (fp.x, fp.y, 17.8), (3.8, 7.6, 35.6), MATS["Tower_Aluminium"], col, rot_z=f_rot)
            for rz in [8.5, 17.5, 26.5]:
                create_box(f"{qname}_ApexFinReveal_{int(f_sgn)}_{int(rz)}", (fp.x, fp.y, rz), (3.95, 7.75, 0.35), MATS["Steel_Charcoal"], col, rot_z=f_rot)

        # Curved White Quadrant Roof Deck + Radial White Tubular Space-Frame Roof Trusses (aerial_2023.jpg!)
        bm_qr = bmesh.new()
        bm_qt = bmesh.new()
        n_q = 12
        r_in_q = 4.5
        r_out_q = 43.2
        z_in_q = 36.2
        z_out_q = 34.2
        ring_in, ring_out = [], []
        for j in range(n_q + 1):
            ang = a0 + (a1 - a0) * (j / n_q)
            ca, sa = math.cos(ang), math.sin(ang)
            pi_v = Vector((cx + r_in_q * ca, cy + r_in_q * sa, z_in_q))
            po_v = Vector((cx + r_out_q * ca, cy + r_out_q * sa, z_out_q))
            ring_in.append(bm_qr.verts.new(pi_v))
            ring_out.append(bm_qr.verts.new(po_v))
            # Radial white tubular roof truss every 2nd segment
            if j % 2 == 0:
                pm_v = pi_v.lerp(po_v, 0.52)
                add_tube_to_bm(bm_qt, pi_v + Vector((0, 0, 0.4)), po_v + Vector((0, 0, 0.4)), 0.22, 6)
                add_tube_to_bm(bm_qt, pi_v + Vector((0, 0, 3.2)), pm_v + Vector((0, 0, 5.2)), 0.22, 6)
                add_tube_to_bm(bm_qt, pm_v + Vector((0, 0, 5.2)), po_v + Vector((0, 0, 2.8)), 0.22, 6)
                add_tube_to_bm(bm_qt, pm_v + Vector((0, 0, 0.4)), pm_v + Vector((0, 0, 5.2)), 0.16, 6)
                add_tube_to_bm(bm_qt, pi_v + Vector((0, 0, 0.4)), pm_v + Vector((0, 0, 5.2)), 0.14, 6)
                add_tube_to_bm(bm_qt, po_v + Vector((0, 0, 0.4)), pm_v + Vector((0, 0, 5.2)), 0.14, 6)

        for j in range(n_q):
            bm_qr.faces.new([ring_in[j], ring_in[j + 1], ring_out[j + 1], ring_out[j]])
            # Concentric curved truss purlins
            ang0 = a0 + (a1 - a0) * (j / n_q)
            ang1 = a0 + (a1 - a0) * ((j + 1) / n_q)
            for rr, zh in [(16.0, 4.4), (28.0, 4.8), (39.0, 3.2)]:
                z_base = z_in_q + (z_out_q - z_in_q) * ((rr - r_in_q) / (r_out_q - r_in_q))
                add_tube_to_bm(
                    bm_qt,
                    (cx + rr * math.cos(ang0), cy + rr * math.sin(ang0), z_base + zh),
                    (cx + rr * math.cos(ang1), cy + rr * math.sin(ang1), z_base + zh),
                    0.18,
                    6,
                )

        bmesh.ops.solidify(bm_qr, geom=list(bm_qr.faces), thickness=0.45)
        finalize_bm(f"{qname}_Roof_Deck", bm_qr, MATS["Roof_White_Deck"], col)
        finalize_bm(f"{qname}_Roof_Trusses", bm_qt, MATS["Steel_White"], col, smooth=True)

    # --- SW & SE Lower Corners (connecting Sir Bobby Charlton Stand to Stretford End & East Stand) ---
    for cname, cctr, a0, a1, sgn in [
        ("SW_Corner", (-53.5, -36.5), math.pi, math.pi * 1.5, -1.0),
        ("SE_Corner", (53.5, -36.5), math.pi * 1.5, math.pi * 2.0, 1.0),
    ]:
        build_curved_corner_tier(
            f"{cname}_Tier1", cctr, 4.2, 24.5, a0, a1, 1.0, 12.4, 22, 12,
            MATS["Seats_Red"], MATS["Concrete_Dark"], col, 1.4,
        )
        build_curved_wall(f"{cname}_BrickDrum", cctr, 24.8, 26.8, a0, a1, 0.0, 20.6, 12, MATS["Manchester_Brick"], col)
        # Solid Manchester brick infill wall & silver roof deck sealing the corner cleanly to the East/Stretford flank!
        create_box(f"{cname}_FlankInfillWall", (sgn * 86.0, -36.4, 10.7), (14.5, 2.2, 21.4), MATS["Manchester_Brick"], col)
        create_box(f"{cname}_FlankRoofDeck", (sgn * 86.0, -34.0, 21.3), (14.5, 7.0, 0.5), MATS["Roof_Silver_Rib"], col)
        # Matching lower curved corner roof joining SBC roof smoothly!
        cx, cy = cctr
        bm_cr = bmesh.new()
        ri_v, ro_v = [], []
        for j in range(11):
            ang = a0 + (a1 - a0) * (j / 10.0)
            ri_v.append(bm_cr.verts.new((cx + 3.2 * math.cos(ang), cy + 3.2 * math.sin(ang), 21.6)))
            ro_v.append(bm_cr.verts.new((cx + 27.5 * math.cos(ang), cy + 27.5 * math.sin(ang), 19.8)))
        for j in range(10):
            bm_cr.faces.new([ri_v[j], ri_v[j + 1], ro_v[j + 1], ro_v[j]])
        bmesh.ops.solidify(bm_cr, geom=list(bm_cr.faces), thickness=0.45)
        finalize_bm(f"{cname}_Roof", bm_cr, MATS["Roof_Silver_Rib"], col)

    # --- Compact Corner Electronic Scoreboards (aimed straight at pitch center!) ---
    build_corner_scoreboard("Scoreboard_NW", center=(-55.0, 38.5, 31.5), target=(0.0, 0.0, 8.0), col=col)
    build_corner_scoreboard("Scoreboard_SE", center=(55.0, -38.5, 19.2), target=(0.0, 0.0, 8.0), col=col)


def build_corner_scoreboard(name: str, center, target, col):
    c = Vector(center)
    t = Vector(target)
    fwd = t - c
    fwd.z = 0.0
    fwd.normalize()
    right_screen = Vector((0.0, 0.0, 1.0)).cross(fwd).normalized()
    up = Vector((0.0, 0.0, 1.0))

    w, h, d = 10.6, 5.2, 0.9
    rot_z = math.atan2(fwd.y, fwd.x) + math.pi * 0.5
    create_box(f"{name}_Frame", c, (w, d, h), MATS["Steel_Dark"], col, rot_z=rot_z)

    p_face = c + fwd * (d * 0.56)
    hw, hh = w * 0.46, h * 0.45
    corners = [
        p_face - right_screen * hw - up * hh,
        p_face + right_screen * hw - up * hh,
        p_face + right_screen * hw + up * hh,
        p_face - right_screen * hw + up * hh,
    ]
    create_textured_quad(f"{name}_LED", corners, MATS["Scoreboard_Screen"], col, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])


# ---------------------------------------------------------------------------
# 6. Site Context: East Forecourt, Bridgewater Canal & South Railway Line
# ---------------------------------------------------------------------------

def build_site_context():
    col = get_collection("07_Site_Context")

    # Wide distant Greater Manchester urban horizon ground disc
    bm_hor = bmesh.new()
    bmesh.ops.create_circle(bm_hor, cap_ends=True, radius=1600.0, segments=48, matrix=Matrix.Translation((0, 0, -0.8)))
    finalize_bm("Manchester_Horizon_Ground", bm_hor, MATS["Horizon_Urban"], col)

    # Stadium Perimeter Concourse Baseplate
    create_box("Ground_Concourse", (4.0, 6.0, -0.4), (310.0, 270.0, 0.5), MATS["Asphalt_Plaza"], col)

    # Warm Paved East Forecourt Plaza (Sir Matt Busby Way approach in front of East Stand!)
    create_box("East_Forecourt_Plaza", (126.0, 4.0, -0.10), (54.0, 130.0, 0.14), MATS["Paving_Forecourt"], col)

    # --- Bridgewater Canal along the North-East / North side (aerial_2023.jpg bottom-left!) ---
    create_box("Bridgewater_Canal_Water", (0.0, 118.0, -0.55), (300.0, 18.0, 0.4), MATS["Canal_Water"], col)
    create_box("Canal_South_Wall", (0.0, 108.5, 0.1), (300.0, 1.2, 1.1), MATS["Concrete_Light"], col)
    create_box("Canal_North_Wall", (0.0, 127.5, 0.1), (300.0, 1.2, 1.1), MATS["Concrete_Light"], col)
    # Iconic Red-Railed Pedestrian Footbridge over Bridgewater Canal (aerial_2023.jpg bottom-left!)
    create_box("Canal_Footbridge_Deck", (24.0, 118.0, 1.4), (6.5, 22.0, 0.45), MATS["Concrete_Light"], col)
    create_box("Canal_Footbridge_RailW", (20.9, 118.0, 2.3), (0.25, 22.0, 1.4), MATS["United_Red_Cladding"], col)
    create_box("Canal_Footbridge_RailE", (27.1, 118.0, 2.3), (0.25, 22.0, 1.4), MATS["United_Red_Cladding"], col)

    # --- Manchester–Liverpool Railway Line immediately behind Sir Bobby Charlton Stand (-Y = -74..-90)! ---
    create_box("Railway_Retaining_Wall", (0.0, -71.5, 1.3), (280.0, 0.8, 2.6), MATS["Concrete_Light"], col)
    create_box("Railway_Ballast", (0.0, -80.5, -0.1), (280.0, 17.0, 0.16), MATS["Ballast_Gravel"], col)

    bm_rails = bmesh.new()
    for ry in [-76.2, -77.65, -82.2, -83.65]:
        add_box_to_bm(bm_rails, (0.0, ry, 0.08), (276.0, 0.14, 0.18))
    finalize_bm("Railway_Steel_Rails", bm_rails, MATS["Rail_Steel"], col)

    bm_sleepers = bmesh.new()
    for sx in range(-136, 138, 2):
        add_box_to_bm(bm_sleepers, (sx, -76.92, -0.02), (0.28, 2.4, 0.12))
        add_box_to_bm(bm_sleepers, (sx, -82.92, -0.02), (0.28, 2.4, 0.12))
    finalize_bm("Railway_Sleepers", bm_sleepers, MATS["Concrete_Dark"], col)

    # Leafy green embankment trees behind railway (-Y) and along canal (+Y)
    create_box("Railway_Green_Embankment", (0.0, -104.0, 1.0), (290.0, 30.0, 2.4), MATS["Grass_Embankment"], col)
    bm_trunks = bmesh.new()
    bm_canopy = bmesh.new()
    rng = random.Random(1910)
    for tx in range(-130, 135, 12):
        for ty_base in [-94.0, -106.0, 131.0]:
            tx_j = tx + rng.uniform(-3.5, 3.5)
            ty_j = ty_base + rng.uniform(-2.5, 2.5)
            h_tr = rng.uniform(5.0, 8.0)
            rad_c = rng.uniform(3.8, 6.0)
            z0 = 1.8 if ty_base < 0 else 0.0
            add_tube_to_bm(bm_trunks, (tx_j, ty_j, z0), (tx_j, ty_j, z0 + h_tr), 0.34, 6)
            mat_c = Matrix.Translation((tx_j, ty_j, z0 + h_tr + rad_c * 0.55)) @ Matrix.Diagonal((rad_c, rad_c, rad_c * 0.85, 1.0))
            bmesh.ops.create_icosphere(bm_canopy, subdivisions=2, radius=1.0, matrix=mat_c)
    finalize_bm("Site_Tree_Trunks", bm_trunks, MATS["Tree_Trunk"], col)
    finalize_bm("Site_Tree_Canopies", bm_canopy, MATS["Tree_Canopy"], col, smooth=True)


# ---------------------------------------------------------------------------
# 7. World Sky Lighting & Reference-Matched Cameras
# ---------------------------------------------------------------------------

def add_camera(name: str, loc, target, lens: float, col):
    cam_data = bpy.data.cameras.new(name)
    cam_data.lens = lens
    cam_data.clip_start = 0.2
    cam_data.clip_end = 2500.0
    cam_obj = bpy.data.objects.new(name, cam_data)
    cam_obj.location = Vector(loc)
    direction = Vector(target) - Vector(loc)
    cam_obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    return link_obj(cam_obj, col)


def setup_lighting_and_cameras(twilight: bool = False):
    col = get_collection("08_Lighting_And_Cameras")
    scene = bpy.context.scene

    world = bpy.data.worlds.new("OldTrafford_World")
    scene.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")
    if twilight:
        # Deep Manchester matchday night sky (matching from_stretford_2023.jpg!)
        tex_coord = nt.nodes.new("ShaderNodeTexCoord")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.0
        ramp.color_ramp.elements[0].color = (0.045, 0.06, 0.14, 1.0)
        ramp.color_ramp.elements[1].position = 0.45
        ramp.color_ramp.elements[1].color = (0.008, 0.012, 0.038, 1.0)
        nt.links.new(tex_coord.outputs["Generated"], sep.inputs["Vector"])
        nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])
        nt.links.new(ramp.outputs["Color"], bg.inputs["Color"])
        bg.inputs["Strength"].default_value = 0.70
    else:
        sky = nt.nodes.new("ShaderNodeTexSky")
        sky.sky_type = "NISHITA"
        sky.sun_disc = True
        sky.sun_size = math.radians(1.1)
        sky.sun_intensity = 0.48
        sky.air_density = 1.25
        sky.dust_density = 1.15
        sky.ozone_density = 1.4
        sky.sun_elevation = math.radians(36.0)
        sky.sun_rotation = math.radians(140.0)  # Crisp SE afternoon sun illuminating SAF facade, East curved glass & pitch!
        bg.inputs["Strength"].default_value = 0.26
        nt.links.new(sky.outputs["Color"], bg.inputs["Color"])

    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

    # Stadium floodlight area lamps (calibrated for vibrant turf & even interior stand illumination!)
    fl_power = 21000.0 if twilight else 14000.0
    for ly, rot_x in [(37.5, math.radians(-48)), (-38.5, math.radians(48))]:
        for lx in [-32.0, 0.0, 32.0]:
            ld = bpy.data.lights.new(f"FloodLight_{int(lx)}_{int(ly)}", type="AREA")
            ld.energy = fl_power
            ld.size = 20.0
            ld.size_y = 3.0
            ld.shape = "RECTANGLE"
            ld.color = (0.97, 0.98, 1.0)
            lo = bpy.data.objects.new(ld.name, ld)
            lo.location = (lx, ly, 34.0 if ly > 0 else 21.0)
            lo.rotation_euler = Euler((rot_x, 0.0, 0.0), "XYZ")
            link_obj(lo, col)

    # Subtle East/West end-stand roof fill lights so shadowed East 'UNITED' & Stretford tiers stay crisp
    for lx, rot_y in [(56.0, math.radians(52)), (-56.0, math.radians(-52))]:
        ld = bpy.data.lights.new(f"FloodLight_End_{int(lx)}", type="AREA")
        ld.energy = fl_power * 0.55
        ld.size = 3.0
        ld.size_y = 26.0
        ld.shape = "RECTANGLE"
        ld.color = (0.97, 0.98, 1.0)
        lo = bpy.data.objects.new(ld.name, ld)
        lo.location = (lx, 0.0, 33.0)
        lo.rotation_euler = Euler((0.0, rot_y, 0.0), "XYZ")
        link_obj(lo, col)

    # 5 Signature Reference Cameras:
    # 1. Aerial NW Hero (matches aerial_2023.jpg! Shows NW Quadrant twin-fin tower, SAF Stand red/grey exterior & white trusses, Bridgewater Canal footbridge, Stretford End, pitch & lower SBC Stand!)
    cam_hero = add_camera("Cam_Aerial_Hero_NW", loc=(-168.0, 168.0, 110.0), target=(2.0, 8.0, 8.0), lens=30.0, col=col)
    # 2. Interior looking at Sir Alex Ferguson Stand (matches saf_stand.jpg! Shows MANCHESTER UNITED seats & giant white roof trusses!)
    add_camera("Cam_Interior_SAF_Stand", loc=(0.0, -45.0, 7.2), target=(0.0, 56.0, 18.0), lens=18.5, col=col)
    # 3. Interior looking back at Sir Bobby Charlton Stand & East Stand (matches sbc_stand.jpg!)
    add_camera("Cam_Interior_SBC_Stand", loc=(-36.0, 42.0, 12.0), target=(18.0, -44.0, 10.0), lens=20.0, col=col)
    # 4. East Stand Curved Glass Exterior + United Trinity Monument (matches east_facade.jpg!)
    add_camera("Cam_East_Exterior", loc=(152.0, -34.0, 9.5), target=(95.0, 2.0, 15.0), lens=25.0, col=col)
    # 5. Opposite Aerial SE showing East Stand curved glass, NE Quadrant, lower SBC Stand + railway, and full 4-stand bowl!
    add_camera("Cam_Aerial_SE", loc=(172.0, -138.0, 98.0), target=(0.0, 4.0, 8.0), lens=32.0, col=col)

    scene.camera = cam_hero


def configure_render(samples: int = 40, res_x: int = 1280, res_y: int = 720, exposure: float = -1.15):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.02
    scene.cycles.sample_clamp_direct = 8.0
    scene.cycles.sample_clamp_indirect = 3.0
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 2
    scene.cycles.transmission_bounces = 4
    scene.cycles.transparent_max_bounces = 4
    scene.cycles.use_denoising = False

    scene.render.resolution_x = res_x
    scene.render.resolution_y = res_y
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"

    try:
        scene.view_settings.view_transform = "AgX"
        scene.view_settings.look = "AgX - Medium High Contrast"
    except Exception:
        scene.view_settings.view_transform = "Filmic"
    scene.view_settings.exposure = exposure


# ---------------------------------------------------------------------------
# Main Build, Export & Render Entrypoint
# ---------------------------------------------------------------------------

def build_stadium(twilight: bool = False):
    clear_scene()
    init_materials()
    build_pitch_and_field()
    build_sir_alex_ferguson_stand()
    build_sir_bobby_charlton_stand()
    build_end_stand("W")
    build_end_stand("E")
    build_quadrants_and_corners()
    build_site_context()
    setup_lighting_and_cameras(twilight=twilight)

    bpy.ops.file.pack_all()

    total_verts = sum(len(o.data.vertices) for o in bpy.data.objects if o.type == "MESH")
    total_polys = sum(len(o.data.polygons) for o in bpy.data.objects if o.type == "MESH")
    total_objs = len([o for o in bpy.data.objects if o.type == "MESH"])
    print(f"[Old Trafford] Built {total_objs} meshes | {total_verts:,} verts | {total_polys:,} polys")


def run_game_export(out_dir: str):
    """Export pitch-stripped, merged, yaw-normalized fsw.stadium.v1 bundle for the game runtime."""
    tools_root = os.path.dirname(BASE_DIR)
    if tools_root not in sys.path:
        sys.path.insert(0, tools_root)
    from export_game_bundle import SeatCollector, export_game_bundle

    seats = SeatCollector()
    sec = 0
    # Sir Alex Ferguson Stand (+Y in Blender -> -Z hero TV-facing stand)
    sec = seats.add_straight_tier("N", -53.5, 53.5, 38.8, 57.2, 1.1, 9.6, tier=0, section_base=sec, n_sections=4, row_pitch=0.95, seat_pitch=0.72)
    sec = seats.add_straight_tier("N", -53.5, 53.5, 53.5, 69.5, 12.8, 22.4, tier=1, section_base=sec, n_sections=4, row_pitch=0.98, seat_pitch=0.74)
    sec = seats.add_straight_tier("N", -53.5, 53.5, 61.0, 76.8, 24.2, 34.2, tier=2, section_base=sec, n_sections=4, row_pitch=1.0, seat_pitch=0.76)
    # Sir Bobby Charlton Stand (-Y in Blender -> +Z near TV stand)
    sec = seats.add_straight_tier("S", -53.5, 53.5, 39.2, 61.5, 1.0, 12.6, tier=0, section_base=sec, n_sections=4, row_pitch=0.95, seat_pitch=0.72)
    # Stretford End (-X in Blender -> -X left end)
    sec = seats.add_straight_tier("W", -36.5, 36.5, 58.0, 77.5, 1.1, 11.0, tier=0, section_base=sec, n_sections=3, row_pitch=0.95, seat_pitch=0.72)
    sec = seats.add_straight_tier("W", -36.5, 36.5, 71.8, 91.0, 14.4, 29.2, tier=2, section_base=sec, n_sections=3, row_pitch=1.0, seat_pitch=0.76)
    # East Stand (+X in Blender -> +X right end; away fans sit in SE corner + south end of East Lower, cup overflow into East Upper)
    sec = seats.add_straight_tier(
        "E", -36.5, 36.5, 58.0, 77.5, 1.1, 11.0, tier=0, section_base=sec, n_sections=3, row_pitch=0.95, seat_pitch=0.72,
        away_fn=lambda s, r, t: (s <= 0.0, s > 0.0),
    )
    sec = seats.add_straight_tier(
        "E", -36.5, 36.5, 71.8, 91.0, 14.4, 29.2, tier=2, section_base=sec, n_sections=3, row_pitch=1.0, seat_pitch=0.76,
        away_fn=lambda s, r, t: (False, True),
    )
    # NW & NE 3-tier quadrants
    for qctr, a0, a1 in [((-53.5, 36.5), math.pi * 0.5, math.pi), ((53.5, 36.5), 0.0, math.pi * 0.5)]:
        sec = seats.add_curved_corner_tier(qctr, 3.0, 21.5, a0, a1, 1.1, 10.2, tier=0, section_id=sec, row_pitch=0.98, seat_pitch=0.75)
        sec = seats.add_curved_corner_tier(qctr, 17.0, 33.0, a0, a1, 12.8, 22.4, tier=1, section_id=sec, row_pitch=1.02, seat_pitch=0.78)
        sec = seats.add_curved_corner_tier(qctr, 24.5, 39.2, a0, a1, 24.2, 33.8, tier=2, section_id=sec, row_pitch=1.05, seat_pitch=0.80)
    # SW & SE lower corners (SE Corner is the iconic Old Trafford away end!)
    sec = seats.add_curved_corner_tier((-53.5, -36.5), 4.2, 24.5, math.pi, math.pi * 1.5, 1.0, 12.4, tier=0, section_id=sec, row_pitch=0.98, seat_pitch=0.75)
    sec = seats.add_curved_corner_tier((53.5, -36.5), 4.2, 24.5, math.pi * 1.5, math.pi * 2.0, 1.0, 12.4, tier=0, section_id=sec, row_pitch=0.98, seat_pitch=0.75, away_primary=True)

    config = {
        "slug": "old-trafford",
        "version": "1.0.0",
        "name": "Old Trafford",
        "aliases": ["Theatre of Dreams", "Old Trafford Stadium"],
        "source_ids": {"main_db": "stadium:old-trafford"},
        "author": "Football Touchlines",
        "license": "CC-BY-4.0",
        "yaw_deg": 0.0,
        "pitch": {"length": 105.0, "width": 68.0, "clearance_x": 5.5, "clearance_z": 4.8},
        "capacity": 74310,
        "strip_patterns": [
            "Pitch_Surface",
            "*_Goal_*",
            "CornerFlag_*",
            "Dugout_*",
            "Manchester_Horizon_Ground",
        ],
        "ground_slabs_under_pitch": ["Ground_Concourse"],
        "hook_renames": {
            "Scoreboard_NW_LED": "Hook_Scoreboard_NW",
            "Scoreboard_SE_LED": "Hook_Scoreboard_SE",
            "LED_South": "Hook_LED_Near",
            "LED_North": "Hook_LED_Far",
            "LED_West": "Hook_LED_Left",
            "LED_East": "Hook_LED_Right",
        },
        "bucket_rules": [
            ("SBC_Roof_*", "Cutaway_Near_Roof"),
            ("SBC_Floodlights", "Cutaway_Near_Roof"),
            ("SW_Corner_Roof", "Cutaway_Near_Roof"),
            ("SW_Corner_FlankRoofDeck", "Cutaway_Near_Roof"),
            ("SE_Corner_Roof", "Cutaway_Near_Roof"),
            ("SE_Corner_FlankRoofDeck", "Cutaway_Near_Roof"),
            ("SAF_Roof_*", "Cutaway_Far_Roof"),
            ("SAF_SpaceFrame_Trusses", "Cutaway_Far_Roof"),
            ("SAF_Floodlights", "Cutaway_Far_Roof"),
            ("NW_Quad_Roof_*", "Cutaway_Far_Roof"),
            ("NE_Quad_Roof_*", "Cutaway_Far_Roof"),
            ("Stretford_Roof_*", "Cutaway_Left_Roof"),
            ("Stretford_SpaceFrame_Trusses", "Cutaway_Left_Roof"),
            ("Stretford_Floodlights", "Cutaway_Left_Roof"),
            ("Stretford_South_WindScreen*", "Cutaway_Left_Roof"),
            ("East_Roof_*", "Cutaway_Right_Roof"),
            ("East_SpaceFrame_Trusses", "Cutaway_Right_Roof"),
            ("East_Floodlights", "Cutaway_Right_Roof"),
            ("East_South_WindScreen*", "Cutaway_Right_Roof"),
            ("Ground_Concourse", "Site_Exterior_Context"),
            ("East_Forecourt_Plaza", "Site_Exterior_Context"),
            ("Bridgewater_Canal_*", "Site_Exterior_Context"),
            ("Canal_*", "Site_Exterior_Context"),
            ("Railway_*", "Site_Exterior_Context"),
            ("Site_Tree_*", "Site_Exterior_Context"),
            ("Trinity_*", "Site_Exterior_Context"),
        ],
        "lod_low_drop_patterns": [
            "East_Glass_Mullions",
            "*_ApexFinReveal_*",
            "SBC_TV_Gantry*",
        ],
        "scoreboards_meta": [
            {"node": "Hook_Scoreboard_NW", "aspect": 2.0},
            {"node": "Hook_Scoreboard_SE", "aspect": 2.0},
        ],
        "led_boards_meta": [
            {"node": "Hook_LED_Far", "repeat_x": 3.0},
            {"node": "Hook_LED_Near", "repeat_x": 3.0},
            {"node": "Hook_LED_Left", "repeat_x": 2.0},
            {"node": "Hook_LED_Right", "repeat_x": 2.0},
        ],
        "emissive_night": [
            {"material": "Floodlight_Emissive", "day": 0.12, "night": 4.5},
            {"material": "Glass_Exec_Box", "day": 0.10, "night": 0.9},
            {"material": "Fascia_Ribbon", "day": 0.25, "night": 0.85},
            {"material": "East_Glass_Sign", "day": 0.15, "night": 1.15},
        ],
        "no_shadow_cast": [
            "Roof_Polycarb",
            "Glass_Exec_Box",
            "Glass_Green_Curtain",
            "Floodlight_Emissive",
            "Site_Exterior_Context",
        ],
        "floodlights_blender": [
            (-34.0, 37.4, 36.5),
            (34.0, 37.4, 36.5),
            (-34.0, -38.7, 20.6),
            (34.0, -38.7, 20.6),
        ],
        "cameras": {
            "stadium_pan": {
                "orbit_radius": 146.0,
                "height_y": 66.0,
                "target_y": 11.0,
                "start_angle_deg": 38.0,
                "sweep_deg": 32.0,
            },
            "crowd_home": {"pos": [0.0, 2.8, -24.0], "aim": [0.0, 8.5, -50.0]},
            "crowd_away": {"pos": [44.0, 2.8, 22.0], "aim": [62.0, 6.0, 44.0]},
        },
        "preview_source": os.path.join(RENDER_DIR, "01_aerial_hero_nw.png"),
    }
    export_game_bundle(config, seats, out_dir)


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    do_render = "--render" in argv
    do_twilight = "--twilight" in argv
    do_game_export = "--game-export" in argv
    samples = 40
    if "--samples" in argv:
        samples = int(argv[argv.index("--samples") + 1])

    build_stadium(twilight=False)

    if do_game_export:
        out_dir = (
            argv[argv.index("--out") + 1]
            if "--out" in argv
            else os.path.abspath(os.path.join(BASE_DIR, "..", "..", "..", "assets", "stadiums", "old-trafford"))
        )
        run_game_export(out_dir)
        return

    blend_path = os.path.join(BASE_DIR, "old_trafford.blend")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    print(f"[Old Trafford] Saved Blender project: {blend_path}")

    glb_path = os.path.join(BASE_DIR, "old_trafford.glb")
    bpy.ops.export_scene.gltf(
        filepath=glb_path,
        export_format="GLB",
        export_materials="EXPORT",
        export_texcoords=True,
        export_normals=True,
        export_cameras=True,
        export_lights=False,
    )
    print(f"[Old Trafford] Exported glTF 2.0 GLB: {glb_path}")

    if do_render:
        configure_render(samples=samples, res_x=1280, res_y=720, exposure=-1.15)
        cameras = [
            ("Cam_Aerial_Hero_NW", "01_aerial_hero_nw.png"),
            ("Cam_Interior_SAF_Stand", "02_interior_saf_stand.png"),
            ("Cam_Interior_SBC_Stand", "03_interior_sbc_stand.png"),
            ("Cam_East_Exterior", "04_east_exterior.png"),
            ("Cam_Aerial_SE", "05_aerial_se.png"),
        ]
        scene = bpy.context.scene
        for cam_name, fname in cameras:
            scene.camera = bpy.data.objects[cam_name]
            scene.render.filepath = os.path.join(RENDER_DIR, fname)
            print(f"[Render] Rendering {fname} ({samples} samples)...")
            bpy.ops.render.render(write_still=True)

    if do_twilight:
        build_stadium(twilight=True)
        configure_render(samples=samples, res_x=1280, res_y=720, exposure=-0.50)
        bpy.context.scene.camera = bpy.data.objects["Cam_Interior_SAF_Stand"]
        bpy.context.scene.render.filepath = os.path.join(RENDER_DIR, "06_twilight_floodlights.png")
        print(f"[Render] Rendering 06_twilight_floodlights.png ({samples} samples)...")
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
