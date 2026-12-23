#!/usr/bin/env python3
"""
Stamford Bridge (Chelsea FC) — Architectural 3D Stadium Generator for Blender 4.0+
==================================================================================
Builds an architecturally faithful, multi-era 3D model of Stamford Bridge in Fulham,
London SW6, referencing aerial, interior, and street-level photography:

  - Official 103.0m x 67.5m GrassMaster pitch with 18 mowed bands, regulation
    markings, goals with nets, corner flags, East-side dugouts, and players' tunnel.
  - West Stand (-X, 2001): 3 tiers + Millennium Executive Suites glass strip,
    iconic double-row white "CHELSEA" seats on West Lower, curved arched roof with
    translucent polycarbonate glazing, blue space-truss ribs, glazed wind-screens,
    twin blue tubular A-frame masts & struts, and curved Millennium Reception exterior.
  - East Stand (+X, 1974): 3 steep cantilevered tiers, iconic exposed external
    white steel space-frame exoskeleton roof & sloping rear cantilever trusses,
    angled front fin brackets, monumental dark-grey "CHELSEA FOOTBALL CLUB" SE wall,
    and twin blue-and-white striped flue chimneys.
  - Matthew Harding Stand (+Y, 1996): 2 tiers wrapping into NW & NE corners,
    chamfered charcoal roof with exposed tubular A-frame masts & tension cables,
    NW corner giant LED scoreboard, and NE Chelsea Museum annex.
  - Shed End (-Y, 1997) & Chelsea Village: 2 compact tiers wrapping into SW & SE
    corners, SE corner giant LED scoreboard, blue "THE SHED END" entrance facade,
    Millennium & Copthorne Hotels (terracotta/cream brick + sage-green barrel roofs),
    SW curved Megastore, Fulham plaza, and East-side West London railway embankment.

Coordinate system (Blender Z-up, 1 unit = 1 meter):
  +X = East  (East Stand / Railway)
  -X = West  (West Stand / Fulham Road facade)
  +Y = North (Matthew Harding Stand)
  -Y = South (Shed End / Chelsea Village Hotels)
  +Z = Up    (Pitch surface at Z = 0.0)

Usage:
  blender --background --python build_stamford_bridge.py
  blender --background --python build_stamford_bridge.py -- --render --samples 48
"""

import math
import os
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
# Material Library (PBR Principled BSDF — Cycles + glTF 2.0 compatible)
# ---------------------------------------------------------------------------

MATS = {}


def load_img(filename: str):
    path = os.path.join(TEX_DIR, filename)
    if not os.path.exists(path):
        raise FileNotFoundError(f"Missing texture: {path}. Run generate_textures.py first.")
    name = filename
    if name in bpy.data.images:
        return bpy.data.images[name]
    img = bpy.data.images.load(path)
    img.name = name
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
        if alpha < 1.0 or tex_file == "chelsea_crest.png":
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
    make_pbr("Goal_White", color=(0.92, 0.94, 0.95, 1.0), roughness=0.25, metallic=0.2)
    make_pbr("Goal_Net", color=(0.90, 0.92, 0.94, 1.0), roughness=0.6, alpha=0.28)
    make_pbr("Dugout_Glass", color=(0.32, 0.52, 0.58, 1.0), roughness=0.10, metallic=0.15, alpha=0.48)

    # Seating & Interior
    make_pbr("Seats_West_Lower", roughness=0.48, tex_file="west_lower_seats.png")
    make_pbr("Seats_Blue", roughness=0.48, tex_file="seats_blue_standard.png")
    make_pbr("Chelsea_Blue", color=(0.012, 0.095, 0.38, 1.0), roughness=0.38, metallic=0.15)
    make_pbr("Chelsea_Blue_Steel", color=(0.018, 0.13, 0.44, 1.0), roughness=0.28, metallic=0.68)
    make_pbr("Chelsea_Navy", color=(0.008, 0.032, 0.12, 1.0), roughness=0.45)
    make_pbr("Yellow_Aisle", color=(0.64, 0.44, 0.05, 1.0), roughness=0.72)
    make_pbr("Concrete_Light", color=(0.48, 0.47, 0.44, 1.0), roughness=0.84)
    make_pbr("Concrete_Dark", color=(0.14, 0.15, 0.17, 1.0), roughness=0.86)
    make_pbr("Concrete_Cream", color=(0.64, 0.60, 0.52, 1.0), roughness=0.78)

    # Fascia, LED & Scoreboards
    make_pbr("Fascia_Ribbon", roughness=0.40, tex_file="fascia_ribbon.png")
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
    make_pbr("East_SE_Signage", roughness=0.68, tex_file="east_se_signage.png")
    make_pbr("Shed_End_Sign", roughness=0.42, tex_file="shed_end_sign.png")
    make_pbr("Chelsea_Crest", roughness=0.35, tex_file="chelsea_crest.png")

    # Roofs & Structural Steel
    make_pbr("Steel_White", color=(0.76, 0.79, 0.82, 1.0), roughness=0.30, metallic=0.52)
    make_pbr("Steel_Silver", color=(0.52, 0.55, 0.59, 1.0), roughness=0.32, metallic=0.72)
    make_pbr("Steel_Gold_Mast", color=(0.56, 0.41, 0.16, 1.0), roughness=0.34, metallic=0.62)
    make_pbr("Steel_Dark", color=(0.09, 0.10, 0.12, 1.0), roughness=0.42, metallic=0.68)
    make_pbr("Roof_Charcoal", color=(0.11, 0.12, 0.14, 1.0), roughness=0.56, metallic=0.35)
    make_pbr("Roof_Silver_Metal", color=(0.58, 0.61, 0.65, 1.0), roughness=0.38, metallic=0.48)
    make_pbr("Roof_White_Deck", color=(0.68, 0.71, 0.74, 1.0), roughness=0.46, metallic=0.18)
    make_pbr(
        "Roof_Polycarb",
        color=(0.64, 0.76, 0.86, 1.0),
        roughness=0.15,
        metallic=0.05,
        alpha=0.38,
    )
    make_pbr(
        "Glass_Green_Facade",
        color=(0.04, 0.19, 0.17, 1.0),
        roughness=0.06,
        metallic=0.38,
        alpha=0.88,
    )
    make_pbr(
        "Glass_Exec_Box",
        color=(0.08, 0.12, 0.16, 1.0),
        roughness=0.08,
        metallic=0.35,
        emission=(0.95, 0.68, 0.30, 1.0),
        emission_strength=0.45,
    )
    make_pbr(
        "Floodlight_Emissive",
        color=(1.0, 0.98, 0.94, 1.0),
        roughness=0.1,
        emission=(1.0, 0.97, 0.90, 1.0),
        emission_strength=14.0,
    )

    # Exterior Architecture & Chelsea Village
    make_pbr("West_Cladding", roughness=0.34, metallic=0.44, tex_file="west_facade_panel.png")
    make_pbr("Brick_Buff", color=(0.58, 0.49, 0.34, 1.0), roughness=0.84)
    make_pbr("Brick_Terracotta", color=(0.40, 0.15, 0.10, 1.0), roughness=0.84)
    make_pbr("Limestone_White", color=(0.72, 0.70, 0.66, 1.0), roughness=0.68)
    make_pbr("Limestone_Band", color=(0.48, 0.48, 0.45, 1.0), roughness=0.72)
    make_pbr("Copper_Patina", color=(0.24, 0.44, 0.32, 1.0), roughness=0.44, metallic=0.45)
    make_pbr("Gate_Brown", color=(0.12, 0.09, 0.08, 1.0), roughness=0.65)
    make_pbr("Hotel_Facade", roughness=0.72, tex_file="hotel_facade_brick.png")

    # Site Context (Fulham Plaza, Railway, Foliage, Distant Urban Ground)
    make_pbr("Asphalt_Plaza", color=(0.13, 0.13, 0.14, 1.0), roughness=0.92)
    make_pbr("Paving_Warm", color=(0.40, 0.33, 0.27, 1.0), roughness=0.86)
    make_pbr("Horizon_Urban", color=(0.14, 0.16, 0.13, 1.0), roughness=0.96)
    make_pbr("Ballast_Gravel", color=(0.22, 0.19, 0.17, 1.0), roughness=0.95)
    make_pbr("Rail_Steel", color=(0.38, 0.36, 0.34, 1.0), roughness=0.32, metallic=0.88)
    make_pbr("Grass_Embankment", color=(0.10, 0.22, 0.07, 1.0), roughness=0.92)
    make_pbr("Tree_Canopy", color=(0.08, 0.20, 0.05, 1.0), roughness=0.88)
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
        # Simple box UV projection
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
    """Creates a clean structural steel tube / strut / mast between 3D points p0 and p1."""
    v0 = Vector(p0)
    v1 = Vector(p1)
    diff = v1 - v0
    length = diff.length
    if length < 1e-4:
        return None
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=segs,
        radius1=radius,
        radius2=radius,
        depth=length,
    )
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
    """Creates a single oriented quad from 4 CCW corners [c0, c1, c2, c3]."""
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
    """Appends a cylinder between p0 and p1 directly into an existing bmesh (batching!)."""
    v0 = Vector(p0)
    v1 = Vector(p1)
    diff = v1 - v0
    length = diff.length
    if length < 1e-4:
        return
    quat = diff.normalized().to_track_quat("Z", "Y")
    mat = Matrix.Translation((v0 + v1) * 0.5) @ quat.to_matrix().to_4x4()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=segs,
        radius1=radius,
        radius2=radius,
        depth=length,
        matrix=mat,
    )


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
    """
    Builds a solid 3D stepped seating tier with physical terrace risers & treads,
    clean UV mapping for seating texture, concrete side cheeks, and structural underside.
    """
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")

    # Helper converting (span s, depth d >= 0 outward from pitch, height z) -> world (x, y, z)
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

    # Profile polyline along depth (front wall -> stepped risers/treads -> back wall -> underside)
    # Build top stepped surface (material slot 0: mat_seats)
    dr = (dist_back - dist_front) / n_steps
    dz = (z_back - z_front) / n_steps

    # Determine span ordering so faces point INWARD toward the pitch and UPWARD
    # Check cross product: we want outward/upward normal. We'll recalc or order cleanly.
    # For W (-X), inward is +X. Increasing s (+Y) x increasing d (-X) = (0,1,0)x(-1,0,0) = (0,0,+1) UP!
    # For E (+X), inward is -X. Decreasing s (-Y) x increasing d (+X) = (0,-1,0)x(1,0,0) = (0,0,+1) UP!
    # For N (+Y), inward is -Y. Decreasing s (-X) x increasing d (+Y) = (-1,0,0)x(0,1,0) = (0,0,+1) UP!
    # For S (-Y), inward is +Y. Increasing s (+X) x increasing d (-Y) = (1,0,0)x(0,-1,0) = (0,0,+1) UP!
    if side in ("W", "S"):
        s0, s1 = span_min, span_max
    else:
        s0, s1 = span_max, span_min

    u0, u1 = (1.0, 0.0) if u_flip else (0.0, 1.0)

    # Keep track of profile vertices at s0 and s1 to close ends and underside cleanly
    prof0 = []
    prof1 = []

    # Front lip base
    v0_base = bm.verts.new(to_world(s0, dist_front, z_front - soffit_drop))
    v1_base = bm.verts.new(to_world(s1, dist_front, z_front - soffit_drop))
    prof0.append(v0_base)
    prof1.append(v1_base)

    # Front parapet top
    v0_prev = bm.verts.new(to_world(s0, dist_front, z_front))
    v1_prev = bm.verts.new(to_world(s1, dist_front, z_front))
    prof0.append(v0_prev)
    prof1.append(v1_prev)

    # Front fascia strip (concrete, slot 1)
    f_front = bm.faces.new([v0_base, v1_base, v1_prev, v0_prev])
    f_front.material_index = 1

    for i in range(n_steps):
        d_a = dist_front + i * dr
        d_b = dist_front + (i + 1) * dr
        z_a = z_front + i * dz
        z_b = z_front + (i + 1) * dz
        v_a = i / n_steps
        v_b = (i + 1) / n_steps
        v_mid = (i + 0.65) / n_steps

        # Tread (horizontal)
        v0_t = bm.verts.new(to_world(s0, d_b, z_a))
        v1_t = bm.verts.new(to_world(s1, d_b, z_a))
        prof0.append(v0_t)
        prof1.append(v1_t)
        f_tread = bm.faces.new([v0_prev, v1_prev, v1_t, v0_t])
        f_tread.material_index = 0
        for lp, uv in zip(f_tread.loops, [(u0, v_a), (u1, v_a), (u1, v_mid), (u0, v_mid)]):
            lp[uv_layer].uv = uv

        # Riser (vertical up to next row)
        v0_r = bm.verts.new(to_world(s0, d_b, z_b))
        v1_r = bm.verts.new(to_world(s1, d_b, z_b))
        prof0.append(v0_r)
        prof1.append(v1_r)
        f_riser = bm.faces.new([v0_t, v1_t, v1_r, v0_r])
        f_riser.material_index = 0
        for lp, uv in zip(f_riser.loops, [(u0, v_mid), (u1, v_mid), (u1, v_b), (u0, v_b)]):
            lp[uv_layer].uv = uv

        v0_prev, v1_prev = v0_r, v1_r

    # Rear concourse lip & underside return
    v0_back_bot = bm.verts.new(to_world(s0, dist_back, z_back - soffit_drop * 1.4))
    v1_back_bot = bm.verts.new(to_world(s1, dist_back, z_back - soffit_drop * 1.4))
    prof0.append(v0_back_bot)
    prof1.append(v1_back_bot)

    f_back = bm.faces.new([v0_prev, v1_prev, v1_back_bot, v0_back_bot])
    f_back.material_index = 1

    f_under = bm.faces.new([v0_back_bot, v1_back_bot, v1_base, v0_base])
    f_under.material_index = 1

    # End caps (side concrete cheeks)
    f_cap0 = bm.faces.new(list(reversed(prof0)))
    f_cap0.material_index = 1
    f_cap1 = bm.faces.new(prof1)
    f_cap1.material_index = 1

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
    """Builds a smooth curved 3D stepped corner seating tier connecting adjacent stands."""
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    cx, cy = corner_center

    dr = (r_outer - r_inner) / n_steps
    dz = (z_back - z_front) / n_steps

    # Build grid of profile points along arc segments
    # Profile has: base_front, top_front, then (tread, riser) x n_steps, then back_bot
    rings = []
    for j in range(n_arc + 1):
        t = j / n_arc
        ang = ang_start + (ang_end - ang_start) * t
        ca, sa = math.cos(ang), math.sin(ang)
        ring = []
        ring.append(bm.verts.new(Vector((cx + r_inner * ca, cy + r_inner * sa, z_front - soffit_drop))))
        ring.append(bm.verts.new(Vector((cx + r_inner * ca, cy + r_inner * sa, z_front))))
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
        u0 = j / n_arc
        u1 = (j + 1) / n_arc
        rA = rings[j]
        rB = rings[j + 1]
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

    # Cap ends
    f0 = bm.faces.new(list(reversed(rings[0])))
    f0.material_index = 1
    f1 = bm.faces.new(rings[-1])
    f1.material_index = 1

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()

    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat_seats)
    obj.data.materials.append(mat_concrete)
    return link_obj(obj, col)


def build_curved_corner_wall(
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
):
    """Builds a solid curved exterior drum wall tightly enclosing a curved corner stand."""
    bm = bmesh.new()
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
        bm.faces.new([v[4], v[5], v[6], v[7]])
        bm.faces.new([v[3], v[2], v[1], v[0]])
        bm.faces.new([v[0], v[1], v[5], v[4]])
        bm.faces.new([v[2], v[3], v[7], v[6]])
        if j == 0:
            bm.faces.new([v[3], v[0], v[4], v[7]])
        if j == n_arc - 1:
            bm.faces.new([v[1], v[2], v[6], v[5]])
    return finalize_bm(name, bm, mat, col, smooth=False)


# ---------------------------------------------------------------------------
# 1. Pitch, Goals, Corner Flags, LED Boards, Dugouts & Tunnel
# ---------------------------------------------------------------------------

def build_pitch_and_field():
    col = get_collection("01_Pitch_And_Field")

    # Main textured turf + apron plane (76m x 112m at Z = 0.0)
    create_textured_quad(
        "Pitch_Surface",
        [(-38.0, -56.0, 0.0), (38.0, -56.0, 0.0), (38.0, 56.0, 0.0), (-38.0, 56.0, 0.0)],
        MATS["Pitch_Turf"],
        col,
        uvs=[(0, 0), (1, 0), (1, 1), (0, 1)],
    )

    # Goals at North (Y = +51.5) and South (Y = -51.5)
    for label, sign in [("North_Goal", 1), ("South_Goal", -1)]:
        gy = sign * 51.5
        back_y = gy + sign * 2.2
        half_w = 3.66
        h = 2.44
        r_post = 0.065

        bm_frame = bmesh.new()
        # Left & right posts + crossbar
        add_tube_to_bm(bm_frame, (-half_w, gy, 0), (-half_w, gy, h), r_post, 12)
        add_tube_to_bm(bm_frame, (half_w, gy, 0), (half_w, gy, h), r_post, 12)
        add_tube_to_bm(bm_frame, (-half_w, gy, h), (half_w, gy, h), r_post, 12)
        # Rear stanchions & ground bar
        add_tube_to_bm(bm_frame, (-half_w, gy, h), (-half_w, back_y, h * 0.88), 0.035, 8)
        add_tube_to_bm(bm_frame, (half_w, gy, h), (half_w, back_y, h * 0.88), 0.035, 8)
        add_tube_to_bm(bm_frame, (-half_w, back_y, h * 0.88), (-half_w, back_y, 0.04), 0.035, 8)
        add_tube_to_bm(bm_frame, (half_w, back_y, h * 0.88), (half_w, back_y, 0.04), 0.035, 8)
        add_tube_to_bm(bm_frame, (-half_w, back_y, 0.04), (half_w, back_y, 0.04), 0.035, 8)
        add_tube_to_bm(bm_frame, (-half_w, gy, 0.04), (-half_w, back_y, 0.04), 0.035, 8)
        add_tube_to_bm(bm_frame, (half_w, gy, 0.04), (half_w, back_y, 0.04), 0.035, 8)
        finalize_bm(f"{label}_Frame", bm_frame, MATS["Goal_White"], col, smooth=True)

        # Translucent net mesh (back, top, sides)
        bm_net = bmesh.new()
        v_fl_b = bm_net.verts.new((-half_w, gy, 0.05))
        v_fr_b = bm_net.verts.new((half_w, gy, 0.05))
        v_fl_t = bm_net.verts.new((-half_w, gy, h))
        v_fr_t = bm_net.verts.new((half_w, gy, h))
        v_bl_b = bm_net.verts.new((-half_w, back_y, 0.05))
        v_br_b = bm_net.verts.new((half_w, back_y, 0.05))
        v_bl_t = bm_net.verts.new((-half_w, back_y, h * 0.88))
        v_br_t = bm_net.verts.new((half_w, back_y, h * 0.88))
        bm_net.faces.new([v_fl_t, v_fr_t, v_br_t, v_bl_t])  # top
        bm_net.faces.new([v_bl_b, v_br_b, v_br_t, v_bl_t])  # back
        bm_net.faces.new([v_fl_b, v_bl_b, v_bl_t, v_fl_t])  # left
        bm_net.faces.new([v_fr_b, v_fr_t, v_br_t, v_br_b])  # right
        finalize_bm(f"{label}_Net", bm_net, MATS["Goal_Net"], col, smooth=False)

    # Corner flags
    for sx in (-1, 1):
        for sy in (-1, 1):
            fx, fy = sx * 33.75, sy * 51.5
            create_tube(f"CornerFlag_Pole_{sx}_{sy}", (fx, fy, 0), (fx, fy, 1.55), 0.025, MATS["Goal_White"], col, 8)
            create_box(f"CornerFlag_Cloth_{sx}_{sy}", (fx - sx * 0.22, fy, 1.38), (0.42, 0.02, 0.28), MATS["Chelsea_Blue"], col)

    # Perimeter LED advertising boards (height 0.95m, slight lean)
    bh = 0.92
    # West (-X) facing +X
    create_textured_quad(
        "LED_West",
        [(-37.1, -54.0, 0.0), (-37.1, 54.0, 0.0), (-37.25, 54.0, bh), (-37.25, -54.0, bh)],
        MATS["LED_Perimeter"],
        col,
        uvs=[(0, 0), (3, 0), (3, 1), (0, 1)],
    )
    # East (+X) facing -X — split around players' tunnel (-3.2 .. +3.2)
    for tag, y0, y1 in [("LED_East_S", -54.0, -3.2), ("LED_East_N", 3.2, 54.0)]:
        create_textured_quad(
            tag,
            [(37.1, y1, 0.0), (37.1, y0, 0.0), (37.25, y0, bh), (37.25, y1, bh)],
            MATS["LED_Perimeter"],
            col,
            uvs=[(0, 0), (1.5, 0), (1.5, 1), (0, 1)],
        )
    # North (+Y) facing -Y
    create_textured_quad(
        "LED_North",
        [(36.5, 55.1, 0.0), (-36.5, 55.1, 0.0), (-36.5, 55.25, bh), (36.5, 55.25, bh)],
        MATS["LED_Perimeter"],
        col,
        uvs=[(0, 0), (2, 0), (2, 1), (0, 1)],
    )
    # South (-Y) facing +Y
    create_textured_quad(
        "LED_South",
        [(-36.5, -55.1, 0.0), (36.5, -55.1, 0.0), (36.5, -55.25, bh), (-36.5, -55.25, bh)],
        MATS["LED_Perimeter"],
        col,
        uvs=[(0, 0), (2, 0), (2, 1), (0, 1)],
    )

    # Home & Away Dugouts on East touchline (+X = 36.8, Y = +/- 10.5)
    for tag, dy in [("Dugout_Home", 10.5), ("Dugout_Away", -10.5)]:
        create_box(f"{tag}_Base", (36.8, dy, 0.25), (1.8, 8.2, 0.5), MATS["Chelsea_Navy"], col)
        create_box(f"{tag}_Seats", (37.0, dy, 0.72), (0.8, 7.6, 0.7), MATS["Chelsea_Blue"], col)
        create_box(f"{tag}_Canopy", (36.8, dy, 2.05), (1.9, 8.4, 0.10), MATS["Dugout_Glass"], col)
        create_box(f"{tag}_Back", (37.65, dy, 1.15), (0.08, 8.4, 1.9), MATS["Dugout_Glass"], col)

    # Players' Tunnel Surround centered on East Stand (X = +37.6, Y = 0)
    create_box("Players_Tunnel_Arch", (38.8, 0.0, 2.2), (3.4, 5.4, 0.5), MATS["Chelsea_Blue"], col)
    create_box("Players_Tunnel_Void", (39.6, 0.0, 1.0), (2.2, 4.2, 2.0), MATS["Concrete_Dark"], col)


# ---------------------------------------------------------------------------
# 2. West Stand (-X, 2001) — 3 Tiers, Curved Roof, Twin Blue Masts & Facade
# ---------------------------------------------------------------------------

def west_roof_z_front(y: float) -> float:
    """Graceful parabolic arch along the West Stand roof leading edge (aerial_2023 & interior_clear_skies)."""
    u = max(-1.0, min(1.0, y / 58.0))
    return 33.4 - 3.6 * (u * u)


def build_west_stand():
    col = get_collection("02_West_Stand")
    y_min, y_max = -55.5, 55.5

    # --- 1. Lower Tier (Iconic double-row white 'CHELSEA' seats!) ---
    build_stepped_straight_tier(
        "West_Lower_Tier",
        "W",
        y_min,
        y_max,
        dist_front=37.6,
        dist_back=51.8,
        z_front=1.05,
        z_back=7.0,
        n_steps=16,
        mat_seats=MATS["Seats_West_Lower"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.05,
    )
    # Front low royal-blue pitch wall
    create_box("West_Lower_Wall", (-37.55, 0.0, 0.55), (0.35, 111.0, 1.1), MATS["Chelsea_Blue"], col)

    # --- 2. Middle Tier (Hospitality) ---
    build_stepped_straight_tier(
        "West_Middle_Tier",
        "W",
        y_min,
        y_max,
        dist_front=47.2,
        dist_back=56.2,
        z_front=8.6,
        z_back=13.4,
        n_steps=10,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.2,
    )
    # Middle tier fascia ribbon ("chelseafc.com")
    create_textured_quad(
        "West_Middle_Fascia",
        [(-47.05, y_min, 7.5), (-47.05, y_max, 7.5), (-47.05, y_max, 8.75), (-47.05, y_min, 8.75)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.5, 0), (2.5, 1), (0, 1)],
    )

    # --- 3. Millennium Suites (Continuous Glazed Executive Box Strip) ---
    create_box("West_Exec_Boxes_Glass", (-56.4, 0.0, 14.9), (0.4, 110.0, 2.8), MATS["Glass_Exec_Box"], col)
    # Vertical mullions across executive boxes
    bm_mul = bmesh.new()
    for i in range(29):
        my = y_min + 1.0 + i * (109.0 / 28.0)
        add_box_to_bm(bm_mul, (-56.15, my, 14.9), (0.25, 0.18, 2.9))
    finalize_bm("West_Exec_Mullions", bm_mul, MATS["Steel_Dark"], col)
    # Fascia strip below boxes ("CHELSEA FOOTBALL CLUB")
    create_textured_quad(
        "West_Exec_Fascia",
        [(-55.9, y_min, 13.0), (-55.9, y_max, 13.0), (-55.9, y_max, 14.0), (-55.9, y_min, 14.0)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.5, 0), (2.5, 1), (0, 1)],
    )

    # --- 4. Upper Tier (Steep panoramic tier) ---
    build_stepped_straight_tier(
        "West_Upper_Tier",
        "W",
        y_min,
        y_max,
        dist_front=49.8,
        dist_back=65.2,
        z_front=16.8,
        z_back=27.6,
        n_steps=16,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.5,
    )
    create_textured_quad(
        "West_Upper_Fascia",
        [(-49.65, y_min, 15.5), (-49.65, y_max, 15.5), (-49.65, y_max, 16.95), (-49.65, y_min, 16.95)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.5, 0), (2.5, 1), (0, 1)],
    )

    # Rear solid enclosure wall & curved upper back concourse
    create_box("West_Rear_Concourse_Wall", (-65.8, 0.0, 14.5), (1.4, 113.0, 29.0), MATS["Concrete_Light"], col)

    # --- 5. Iconic Arched Translucent + Silver Roof & Blue Steel Trusses ---
    n_seg = 24
    y_roof_min, y_roof_max = -58.0, 58.0
    x_front = -36.8
    x_mid = -52.2   # Split between front translucent polycarbonate and rear silver metal
    x_back = -68.2

    # Build front polycarbonate translucent roof surface + rear silver metal roof surface
    bm_poly = bmesh.new()
    bm_metal = bmesh.new()
    bm_steel = bmesh.new()
    bm_lights = bmesh.new()

    def roof_pt(x, y):
        zf = west_roof_z_front(y)
        # Gentle rearward slope (~1.8m drop from front leading edge to rear parapet)
        t = (x_front - x) / (x_front - x_back)
        return Vector((x, y, zf - 2.0 * t))

    # Front polycarbonate panels + rear corrugated metal deck
    poly_f = []
    poly_m = []
    met_m = []
    met_b = []
    for i in range(n_seg + 1):
        y = y_roof_min + (y_roof_max - y_roof_min) * (i / n_seg)
        pf = roof_pt(x_front, y)
        pm = roof_pt(x_mid, y)
        pb = roof_pt(x_back, y)
        poly_f.append(bm_poly.verts.new(pf))
        poly_m.append(bm_poly.verts.new(pm))
        met_m.append(bm_metal.verts.new(pm))
        met_b.append(bm_metal.verts.new(pb))

    for i in range(n_seg):
        bm_poly.faces.new([poly_f[i], poly_f[i + 1], poly_m[i + 1], poly_m[i]])
        bm_metal.faces.new([met_m[i], met_m[i + 1], met_b[i + 1], met_b[i]])

    # Give metal rear roof a neat thickness (solidify via duplicate extrusion)
    bmesh.ops.solidify(bm_metal, geom=list(bm_metal.faces), thickness=0.35)
    bmesh.ops.solidify(bm_poly, geom=list(bm_poly.faces), thickness=0.08)
    finalize_bm("West_Roof_Polycarbonate", bm_poly, MATS["Roof_Polycarb"], col)
    finalize_bm("West_Roof_MetalDeck", bm_metal, MATS["Roof_Silver_Metal"], col)

    # Blue structural steel trusses underneath & leading curved main girder
    for i in range(n_seg + 1):
        y = y_roof_min + (y_roof_max - y_roof_min) * (i / n_seg)
        pf = roof_pt(x_front, y)
        pb = roof_pt(x_back, y)
        # Main radial truss top & bottom chords + vertical web struts
        add_tube_to_bm(bm_steel, pf - Vector((0, 0, 0.25)), pb - Vector((0, 0, 0.25)), 0.16, 8)
        add_tube_to_bm(bm_steel, pf - Vector((0, 0, 1.35)), pb - Vector((0, 0, 1.05)), 0.14, 8)
        # Vertical web posts along each rib
        for k in range(1, 6):
            tk = k / 6.0
            pt_top = pf.lerp(pb, tk) - Vector((0, 0, 0.25))
            pt_bot = (pf - Vector((0, 0, 1.35))).lerp(pb - Vector((0, 0, 1.05)), tk)
            add_tube_to_bm(bm_steel, pt_top, pt_bot, 0.08, 6)

    # Longitudinal purlins + deep curved royal-blue leading front edge box truss
    for px in [x_front, -40.5, -44.2, -48.0, x_mid, -57.5, -63.0, x_back]:
        rad = 0.28 if px == x_front else 0.11
        for i in range(n_seg):
            y0 = y_roof_min + (y_roof_max - y_roof_min) * (i / n_seg)
            y1 = y_roof_min + (y_roof_max - y_roof_min) * ((i + 1) / n_seg)
            p0 = roof_pt(px, y0)
            p1 = roof_pt(px, y1)
            add_tube_to_bm(bm_steel, p0 - Vector((0, 0, 0.3)), p1 - Vector((0, 0, 0.3)), rad, 8)
            if px == x_front:
                # Deep arched leading edge girder (2 parallel blue chords)
                add_tube_to_bm(bm_steel, p0 - Vector((0, 0, 1.45)), p1 - Vector((0, 0, 1.45)), 0.24, 8)
                add_tube_to_bm(bm_steel, p0 - Vector((0, 0, 0.3)), p1 - Vector((0, 0, 1.45)), 0.09, 6)

    # Continuous floodlight array along the arched West Stand leading truss
    for i in range(30):
        fy = -52.0 + i * (104.0 / 29.0)
        fp = roof_pt(x_front + 0.35, fy) - Vector((0, 0, 1.15))
        add_box_to_bm(bm_lights, fp, (0.35, 1.4, 0.55), (0.0, 0.35, 0.0))

    # --- 6. Twin Signature Blue Tubular A-Frame Masts & White Tension Struts ---
    # Very prominent in aerial_2023.jpg & west_interior.jpg at North-West & South-West corners!
    bm_struts = bmesh.new()
    for sign in (-1, 1):
        my = sign * 48.0
        base_r = Vector((-65.0, my, 27.5))
        apex = Vector((-60.5, my, 44.5))
        front_anchor_mid = roof_pt(x_front + 1.0, my)
        front_anchor_in = roof_pt(x_front + 1.0, my - sign * 11.0)
        rear_anchor_out = Vector((-67.5, my + sign * 8.5, 27.5))
        rear_anchor_in = Vector((-67.5, my - sign * 8.5, 27.5))
        mid_roof_anchor = roof_pt(-50.0, my)

        # Tall royal-blue A-frame main mast legs
        add_tube_to_bm(bm_steel, base_r, apex, 0.55, 12)
        add_tube_to_bm(bm_steel, rear_anchor_out, apex, 0.38, 10)
        add_tube_to_bm(bm_steel, rear_anchor_in, apex, 0.38, 10)
        # Forward sloping silver/white tubular struts spanning out to the leading roof girder
        add_tube_to_bm(bm_struts, apex, front_anchor_mid, 0.30, 10)
        add_tube_to_bm(bm_struts, apex, front_anchor_in, 0.24, 10)
        add_tube_to_bm(bm_struts, apex, mid_roof_anchor, 0.24, 10)
        # Horizontal triangulated spreader bar near base of mast
        add_tube_to_bm(bm_struts, front_anchor_mid, roof_pt(-56.0, my + sign * 7.5), 0.22, 8)

    finalize_bm("West_Roof_Blue_Steel", bm_steel, MATS["Chelsea_Blue_Steel"], col, smooth=True)
    finalize_bm("West_Roof_White_Struts", bm_struts, MATS["Steel_White"], col, smooth=True)
    finalize_bm("West_Floodlights", bm_lights, MATS["Floodlight_Emissive"], col)

    # --- 7. Glazed North & South Side Wind-Screens on West Roof ---
    for tag, sy in [("West_WindScreen_N", y_roof_max - 0.3), ("West_WindScreen_S", y_roof_min + 0.3)]:
        z_top_f = west_roof_z_front(sy) - 0.3
        z_top_b = z_top_f - 1.8
        z_bot = 21.5
        create_textured_quad(
            tag,
            [(x_front, sy, z_bot), (x_back + 4.0, sy, z_bot), (x_back + 4.0, sy, z_top_b), (x_front, sy, z_top_f)],
            MATS["Roof_Polycarb"],
            col,
        )
        bm_wm = bmesh.new()
        for k in range(7):
            wx = x_front + (x_back + 4.0 - x_front) * (k / 6.0)
            zt = z_top_f + (z_top_b - z_top_f) * (k / 6.0)
            add_tube_to_bm(bm_wm, (wx, sy, z_bot), (wx, sy, zt), 0.14, 6)
        finalize_bm(f"{tag}_Mullions", bm_wm, MATS["Chelsea_Blue_Steel"], col)

    # --- 8. Iconic Curved West Stand Exterior Facade (Millennium Reception — west_exterior.jpg!) ---
    build_west_exterior_facade(col)


def build_west_exterior_facade(col):
    """
    Replicates the iconic curved West Stand street facade seen in west_exterior.jpg:
    - Gently bowed silver-grey metallic panel wings with tall green-tinted glass atrium bays
    - Central projecting curved white-limestone Millennium Reception pavilion with horizontal
      stone bands, tall recessed green glass curtain wall, circular Chelsea crest medallion,
      curved sage-green copper roof cap, flanked by warm cream-buff brick piers
    - Ground-level buff-brick entrance arcade & dark brown gate canopies
    """
    # Curved wings (North & South of central Millennium Reception)
    bm_wing = bmesh.new()
    uv_layer = bm_wing.loops.layers.uv.new("UVMap")
    n_arc = 28
    y_min, y_max = -57.5, 57.5

    def facade_x(y):
        # Gently bows outward to X = -70.2 at Y = 0, receding to X = -66.0 at ends
        u = y / 57.5
        return -70.2 + 4.2 * (u * u)

    # Solid curved silver cladding shell (Z = 5.5 to 28.2) + buff brick plinth (Z = 0 to 5.5)
    bm_brick = bmesh.new()
    for i in range(n_arc):
        y0 = y_min + (y_max - y_min) * (i / n_arc)
        y1 = y_min + (y_max - y_min) * ((i + 1) / n_arc)
        x0, x1 = facade_x(y0), facade_x(y1)
        # Upper metallic wing rising cleanly to roof eaves
        v0 = bm_wing.verts.new((x0, y0, 5.5))
        v1 = bm_wing.verts.new((x1, y1, 5.5))
        v2 = bm_wing.verts.new((x1, y1, 28.2))
        v3 = bm_wing.verts.new((x0, y0, 28.2))
        f = bm_wing.faces.new([v0, v3, v2, v1])
        u0, u1 = (i / n_arc) * 6.0, ((i + 1) / n_arc) * 6.0
        for lp, uv in zip(f.loops, [(u0, 0), (u0, 2), (u1, 2), (u1, 0)]):
            lp[uv_layer].uv = uv

        # Ground brick arcade
        b0 = bm_brick.verts.new((x0 + 0.5, y0, 0.0))
        b1 = bm_brick.verts.new((x1 + 0.5, y1, 0.0))
        b2 = bm_brick.verts.new((x1 + 0.5, y1, 5.5))
        b3 = bm_brick.verts.new((x0 + 0.5, y0, 5.5))
        bm_brick.faces.new([b0, b3, b2, b1])

    bmesh.ops.solidify(bm_wing, geom=list(bm_wing.faces), thickness=1.5)
    bmesh.ops.solidify(bm_brick, geom=list(bm_brick.faces), thickness=2.0)
    finalize_bm("West_Exterior_SilverWings", bm_wing, MATS["West_Cladding"], col)
    finalize_bm("West_Exterior_BrickBase", bm_brick, MATS["Brick_Buff"], col)

    # Solid North & South exterior end return walls closing the West Stand cleanly into the corners
    create_box("West_EndWall_North", (-56.5, 57.6, 13.8), (22.0, 1.8, 27.6), MATS["Concrete_Light"], col)
    create_box("West_EndWall_South", (-56.5, -57.6, 13.8), (22.0, 1.8, 27.6), MATS["Concrete_Light"], col)

    # Tall vertical green-tinted glass atrium windows inset along the curved silver wings
    for wy in [-42.0, -30.0, -19.0, 19.0, 30.0, 42.0]:
        wx = facade_x(wy) - 0.15
        create_box(f"West_Wing_Glass_{int(wy)}", (wx, wy, 16.0), (0.35, 6.2, 16.5), MATS["Glass_Green_Facade"], col)
        # Horizontal & vertical mullions
        create_box(f"West_Wing_MulV_{int(wy)}", (wx - 0.12, wy, 16.0), (0.15, 0.18, 16.5), MATS["Steel_Dark"], col)
        for mz in [10.5, 14.5, 18.5, 22.5]:
            create_box(f"West_Wing_MulH_{int(wy)}_{int(mz)}", (wx - 0.12, wy, mz), (0.15, 6.3, 0.18), MATS["Steel_Dark"], col)

    # Ground-level arcade columns & dark-brown gate canopies
    bm_cols = bmesh.new()
    for i in range(15):
        cy = -52.0 + i * (104.0 / 14.0)
        if abs(cy) < 11.0:
            continue
        cx = facade_x(cy) - 0.2
        add_tube_to_bm(bm_cols, (cx, cy, 0.0), (cx, cy, 5.5), 0.42, 10)
    finalize_bm("West_Arcade_Columns", bm_cols, MATS["Concrete_Light"], col, smooth=True)

    for gy in [-24.0, 24.0]:
        gx = facade_x(gy) - 0.8
        create_box(f"West_Gate_Canopy_{int(gy)}", (gx, gy, 4.4), (2.2, 12.0, 0.8), MATS["Gate_Brown"], col)

    # --- Central Projecting Millennium Reception Pavilion (west_exterior.jpg centerpiece!) ---
    # Flanking buff-brick side piers (Y = -10.5 .. +10.5)
    create_box("West_Millennium_BrickBlock", (-71.2, 0.0, 13.8), (6.5, 21.0, 27.6), MATS["Brick_Buff"], col)
    # Inset square green windows on the flanking buff-brick piers
    for sy in (-7.6, 7.6):
        for wz in [6.5, 11.5, 16.5, 21.5]:
            create_box(f"West_Mill_SideWin_{int(sy)}_{int(wz)}", (-74.45, sy, wz), (0.3, 2.8, 2.4), MATS["Glass_Green_Facade"], col)

    # Projecting curved white-limestone central rotunda tower
    create_box("West_Millennium_LimestoneTower", (-74.6, 0.0, 13.5), (3.2, 11.2, 27.0), MATS["Limestone_White"], col)
    # Horizontal grey stone architectural bands
    for bz in [4.5, 9.0, 13.5, 18.0, 22.5]:
        create_box(f"West_Mill_Band_{int(bz)}", (-76.22, 0.0, bz), (0.14, 11.4, 0.65), MATS["Limestone_Band"], col)
    # Tall recessed central green-tinted glass atrium window
    create_box("West_Millennium_CenterGlass", (-76.1, 0.0, 14.0), (0.45, 4.6, 16.5), MATS["Glass_Green_Facade"], col)
    # Curved sage-green patinated copper roof cap over Millennium Reception
    create_box("West_Millennium_CopperCap", (-72.4, 0.0, 27.9), (9.2, 22.2, 0.9), MATS["Copper_Patina"], col)
    # Entrance glass canopy at street level
    create_box("West_Millennium_EntranceCanopy", (-76.4, 0.0, 4.1), (3.2, 9.0, 0.28), MATS["Steel_Silver"], col)

    # Circular Chelsea FC Crest Medallion mounted high on the limestone tower (facing -X)
    create_textured_quad(
        "West_Millennium_Crest",
        [(-76.35, 1.7, 23.0), (-76.35, -1.7, 23.0), (-76.35, -1.7, 26.4), (-76.35, 1.7, 26.4)],
        MATS["Chelsea_Crest"],
        col,
        uvs=[(0, 0), (1, 0), (1, 1), (0, 1)],
    )


# ---------------------------------------------------------------------------
# 3. East Stand (+X, 1974) — 3 Cantilever Tiers + White Space-Frame Roof
# ---------------------------------------------------------------------------

def build_east_stand():
    col = get_collection("03_East_Stand")
    # Real 1974 East Stand is slightly shifted North (+1m) relative to pitch
    y_min, y_max = -55.0, 57.5
    length_y = y_max - y_min
    cy = 0.5 * (y_min + y_max)

    # --- 1. Lower Tier (Family Stand, tunnel & dugouts centered) ---
    build_stepped_straight_tier(
        "East_Lower_Tier",
        "E",
        y_min,
        y_max,
        dist_front=37.8,
        dist_back=49.5,
        z_front=1.05,
        z_back=6.2,
        n_steps=14,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.05,
    )
    create_box("East_Lower_Wall_S", (37.75, -28.5, 0.55), (0.35, 51.0, 1.1), MATS["Chelsea_Blue"], col)
    create_box("East_Lower_Wall_N", (37.75, 29.8, 0.55), (0.35, 53.5, 1.1), MATS["Chelsea_Blue"], col)

    # --- 2. Middle Tier (Hospitality & Press/Commentary Box) ---
    build_stepped_straight_tier(
        "East_Middle_Tier",
        "E",
        y_min,
        y_max,
        dist_front=44.6,
        dist_back=55.0,
        z_front=7.8,
        z_back=13.4,
        n_steps=12,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.3,
    )
    create_textured_quad(
        "East_Middle_Fascia",
        [(44.45, y_max, 6.7), (44.45, y_min, 6.7), (44.45, y_min, 7.95), (44.45, y_max, 7.95)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.5, 0), (2.5, 1), (0, 1)],
    )
    # Press / Executive Glass Strip behind East Middle
    create_box("East_Press_Glass", (55.2, cy, 14.3), (0.5, length_y - 2.0, 2.2), MATS["Glass_Exec_Box"], col)

    # --- 3. Upper Tier (Iconic 1974 Ultra-Steep Cantilevered Upper Tier) ---
    build_stepped_straight_tier(
        "East_Upper_Tier",
        "E",
        y_min,
        y_max,
        dist_front=46.8,
        dist_back=62.5,
        z_front=15.4,
        z_back=27.2,
        n_steps=18,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.5,
    )
    create_textured_quad(
        "East_Upper_Fascia",
        [(46.65, y_max, 14.1), (46.65, y_min, 14.1), (46.65, y_min, 15.55), (46.65, y_max, 15.55)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.5, 0), (2.5, 1), (0, 1)],
    )

    # --- 4. Brutalist Pale Cream Concrete Rear & Side Walls ---
    create_box("East_Rear_Concourse_Wall", (63.2, cy, 13.8), (1.6, length_y + 2.0, 27.6), MATS["Concrete_Cream"], col)
    # Distinctive solid pale cream/concrete boxed end gables (aerial_2023.jpg!)
    create_box("East_South_EndWall", (53.5, y_min - 0.8, 15.5), (21.0, 1.4, 29.0), MATS["Concrete_Cream"], col)
    create_box("East_North_EndWall", (53.5, y_max + 0.8, 15.5), (21.0, 1.4, 29.0), MATS["Concrete_Cream"], col)
    # Recessed lower exterior glazed concourse boxes & blue matchday entrance canopies (+X back face)
    create_box("East_Back_GlazedBox", (65.4, cy, 10.5), (3.2, 48.0, 5.5), MATS["Glass_Green_Facade"], col)
    for by in [-36.0, -18.0, 0.0, 18.0, 36.0]:
        create_box(f"East_Back_BlueCanopy_{int(by)}", (65.5, by, 3.6), (3.4, 11.5, 1.2), MATS["Chelsea_Blue"], col)

    # --- 5. Iconic Exposed External WHITE Steel Space-Frame Roof (aerial_2023.jpg centerpiece!) ---
    x_rf = 36.4   # Overhanging leading edge
    x_rb = 65.8   # Rear overhang
    z_rf = 30.4   # Front edge height
    z_rb = 28.4   # Gentle slope to rear

    # Main white/translucent ribbed roof deck
    bm_deck = bmesh.new()
    v0 = bm_deck.verts.new((x_rf, y_min - 1.2, z_rf))
    v1 = bm_deck.verts.new((x_rf, y_max + 1.2, z_rf))
    v2 = bm_deck.verts.new((x_rb, y_max + 1.2, z_rb))
    v3 = bm_deck.verts.new((x_rb, y_min - 1.2, z_rb))
    bm_deck.faces.new([v0, v1, v2, v3])
    bmesh.ops.solidify(bm_deck, geom=list(bm_deck.faces), thickness=0.35)
    finalize_bm("East_Roof_Deck", bm_deck, MATS["Roof_White_Deck"], col)

    # Translucent front leading panel strip on interior roof edge
    create_box("East_Roof_FrontFascia", (x_rf - 0.15, cy, z_rf + 0.55), (0.45, length_y + 2.4, 1.7), MATS["Steel_White"], col)

    # MASSIVE 3D WHITE SPACE-FRAME TRUSS SUPERSTRUCTURE ON TOP OF EAST ROOF + EXTERIOR BACK EXOSKELETON!
    bm_truss = bmesh.new()
    bm_blue_acc = bmesh.new()
    bm_lights = bmesh.new()

    n_bays = 8  # 9 main transverse trusses
    truss_ys = [y_min - 0.6 + i * ((length_y + 1.2) / n_bays) for i in range(n_bays + 1)]
    truss_h = 3.8  # Tall dramatic external truss depth above roof!

    def deck_z(x):
        t = (x - x_rf) / (x_rb - x_rf)
        return z_rf + (z_rb - z_rf) * t

    # 9 Transverse Warren Trusses + External Sloping Exoskeleton Legs down East back face!
    n_panels = 6
    xs = [x_rf + k * ((x_rb - x_rf) / n_panels) for k in range(n_panels + 1)]

    for ty in truss_ys:
        # Bottom chord (just above roof deck) & Top chord (3.8m higher, tapering near front/rear)
        bot_pts = [Vector((x, ty, deck_z(x) + 0.35)) for x in xs]
        top_pts = []
        for k, x in enumerate(xs):
            th = truss_h * (0.68 if k in (0, n_panels) else 1.0)
            top_pts.append(Vector((x, ty, deck_z(x) + 0.35 + th)))

        for k in range(n_panels):
            add_tube_to_bm(bm_truss, bot_pts[k], bot_pts[k + 1], 0.24, 8)
            add_tube_to_bm(bm_truss, top_pts[k], top_pts[k + 1], 0.26, 8)
            # Vertical & diagonal Warren web members
            add_tube_to_bm(bm_truss, bot_pts[k], top_pts[k], 0.16, 6)
            if k % 2 == 0:
                add_tube_to_bm(bm_truss, bot_pts[k], top_pts[k + 1], 0.16, 6)
            else:
                add_tube_to_bm(bm_truss, top_pts[k], bot_pts[k + 1], 0.16, 6)
        add_tube_to_bm(bm_truss, bot_pts[-1], top_pts[-1], 0.18, 6)

        # Iconic Front Angled Blue-Accented Cantilever Bracket Fin (interior_panorama.jpg!)
        p_fin_top = top_pts[0] + Vector((-1.4, 0, -0.3))
        p_fin_bot = bot_pts[0] + Vector((-0.6, 0, -1.2))
        add_tube_to_bm(bm_blue_acc, top_pts[0], p_fin_top, 0.22, 8)
        add_tube_to_bm(bm_blue_acc, p_fin_top, p_fin_bot, 0.22, 8)
        add_tube_to_bm(bm_blue_acc, p_fin_bot, bot_pts[0], 0.18, 8)

        # Iconic Sloping Exterior Back-Stay Cantilever Columns down East face (+X, aerial_2023.jpg!)
        p_col_top = top_pts[-1]
        p_col_mid_out = Vector((x_rb + 3.4, ty, 19.5))
        p_col_bot_out = Vector((x_rb + 4.4, ty, 0.0))
        p_col_wall_mid = Vector((63.8, ty, 17.5))
        p_col_wall_low = Vector((63.8, ty, 8.0))

        add_tube_to_bm(bm_truss, p_col_top, p_col_mid_out, 0.34, 8)
        add_tube_to_bm(bm_truss, p_col_mid_out, p_col_bot_out, 0.36, 8)
        # Diagonal brace tying exterior leg back into concrete superstructure
        add_tube_to_bm(bm_truss, bot_pts[-1], p_col_mid_out, 0.22, 6)
        add_tube_to_bm(bm_truss, p_col_mid_out, p_col_wall_mid, 0.22, 6)
        add_tube_to_bm(bm_truss, p_col_mid_out, p_col_wall_low, 0.18, 6)
        add_tube_to_bm(bm_truss, p_col_bot_out, p_col_wall_low, 0.22, 6)

    # Longitudinal Spine Trusses & Roof X-Bracing connecting all 9 transverse trusses
    for k in [0, 1, 2, 3, 4, 5, 6]:
        x = xs[k]
        th = truss_h * (0.68 if k in (0, n_panels) else 1.0)
        z_top = deck_z(x) + 0.35 + th
        z_bot = deck_z(x) + 0.35
        for i in range(n_bays):
            y0, y1 = truss_ys[i], truss_ys[i + 1]
            add_tube_to_bm(bm_truss, (x, y0, z_top), (x, y1, z_top), 0.20, 6)
            if k in (0, 2, 4, 6):
                add_tube_to_bm(bm_truss, (x, y0, z_bot), (x, y1, z_bot), 0.16, 6)
                # Diagonal bracing in roof plane
                if k < 6:
                    x_next = xs[k + 1]
                    th_n = truss_h * (0.68 if (k + 1) in (0, n_panels) else 1.0)
                    z_tn = deck_z(x_next) + 0.35 + th_n
                    add_tube_to_bm(bm_truss, (x, y0, z_top), (x_next, y1, z_tn), 0.12, 6)

    # Longitudinal horizontal girders & X-bracing on the exterior East back exoskeleton
    for i in range(n_bays):
        y0, y1 = truss_ys[i], truss_ys[i + 1]
        add_tube_to_bm(bm_truss, (x_rb + 3.4, y0, 19.5), (x_rb + 3.4, y1, 19.5), 0.24, 6)
        add_tube_to_bm(bm_truss, (x_rb + 3.9, y0, 10.5), (x_rb + 3.9, y1, 10.5), 0.22, 6)
        if i % 2 == 0:
            add_tube_to_bm(bm_truss, (x_rb + 3.4, y0, 19.5), (x_rb + 3.9, y1, 10.5), 0.14, 6)
            add_tube_to_bm(bm_truss, (x_rb + 3.4, y1, 19.5), (x_rb + 3.9, y0, 10.5), 0.14, 6)

    # Floodlights mounted along East Stand leading roof fascia
    for i in range(28):
        fy = y_min + 2.0 + i * ((length_y - 4.0) / 27.0)
        add_box_to_bm(bm_lights, (x_rf - 0.35, fy, z_rf - 0.45), (0.35, 1.4, 0.55), (0.0, -0.35, 0.0))

    finalize_bm("East_SpaceFrame_Trusses", bm_truss, MATS["Steel_White"], col, smooth=True)
    finalize_bm("East_Front_BlueBrackets", bm_blue_acc, MATS["Chelsea_Blue_Steel"], col, smooth=True)
    finalize_bm("East_Floodlights", bm_lights, MATS["Floodlight_Emissive"], col)

    # --- 6. Monumental SE Corner 'CHELSEA FOOTBALL CLUB' Wall + Twin Blue/White Striped Chimneys ---
    # Right in the foreground of aerial_2023.jpg!
    create_box("East_SE_Signage_Block", (62.8, y_min - 5.2, 10.5), (7.5, 9.2, 21.0), MATS["Concrete_Dark"], col)
    # Textured South-East face facing -Y
    create_textured_quad(
        "East_SE_Signage_Face_S",
        [(58.9, y_min - 9.85, 2.5), (66.7, y_min - 9.85, 2.5), (66.7, y_min - 9.85, 19.5), (58.9, y_min - 9.85, 19.5)],
        MATS["East_SE_Signage"],
        col,
        uvs=[(0, 0), (1, 0), (1, 1), (0, 1)],
    )
    # Also on the East-facing side of the block (+X) for aerial SE hero visibility!
    create_textured_quad(
        "East_SE_Signage_Face_E",
        [(66.6, y_min - 9.6, 2.5), (66.6, y_min - 0.8, 2.5), (66.6, y_min - 0.8, 19.5), (66.6, y_min - 9.6, 19.5)],
        MATS["East_SE_Signage"],
        col,
        uvs=[(0, 0), (1, 0), (1, 1), (0, 1)],
    )

    # Twin iconic blue-and-white horizontally striped cylindrical chimneys right at (58.2, -62.5) and (56.2, -64.2)!
    for idx, (cx_c, cy_c, h_top) in enumerate([(58.4, -62.4, 27.5), (56.4, -64.0, 26.2)]):
        n_bands = 10
        band_h = h_top / n_bands
        for b in range(n_bands):
            mat_b = MATS["Chelsea_Blue"] if b % 2 == 0 else MATS["Steel_White"]
            create_tube(
                f"East_Chimney_{idx}_B{b}",
                (cx_c, cy_c, b * band_h),
                (cx_c, cy_c, (b + 1) * band_h),
                0.72,
                mat_b,
                col,
                16,
            )


# ---------------------------------------------------------------------------
# 4. Matthew Harding Stand (+Y, North) + NW & NE Corners + NW Scoreboard
# ---------------------------------------------------------------------------

def build_matthew_harding_stand():
    col = get_collection("04_Matthew_Harding_Stand")
    x_min, x_max = -34.5, 34.5

    # --- Straight North Lower & Upper Tiers ---
    build_stepped_straight_tier(
        "MH_Lower_Tier",
        "N",
        x_min,
        x_max,
        dist_front=55.8,
        dist_back=73.2,
        z_front=1.05,
        z_back=8.8,
        n_steps=18,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.05,
    )
    create_box("MH_Lower_Wall", (0.0, 55.75, 0.55), (69.0, 0.35, 1.1), MATS["Chelsea_Blue"], col)

    build_stepped_straight_tier(
        "MH_Upper_Tier",
        "N",
        x_min,
        x_max,
        dist_front=67.2,
        dist_back=81.8,
        z_front=11.0,
        z_back=21.2,
        n_steps=15,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.4,
    )
    create_textured_quad(
        "MH_Upper_Fascia",
        [(x_min, 67.05, 9.7), (x_max, 67.05, 9.7), (x_max, 67.05, 11.15), (x_min, 67.05, 11.15)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.0, 0), (2.0, 1), (0, 1)],
    )

    # --- Curved NW & NE Corner Seating Bowls ---
    build_curved_corner_tier(
        "NW_Corner_Lower", (-34.5, 52.5), 3.4, 20.5, math.pi * 0.5, math.pi, 1.05, 8.2, 16, 12,
        MATS["Seats_Blue"], MATS["Concrete_Dark"], col, 1.05,
    )
    build_curved_corner_tier(
        "NW_Corner_Upper", (-34.5, 52.5), 14.8, 28.8, math.pi * 0.5, math.pi * 0.94, 11.0, 20.6, 14, 12,
        MATS["Seats_Blue"], MATS["Concrete_Dark"], col, 1.3,
    )

    build_curved_corner_tier(
        "NE_Corner_Lower", (34.5, 52.5), 3.4, 20.5, 0.0, math.pi * 0.5, 1.05, 8.2, 16, 12,
        MATS["Seats_Blue"], MATS["Concrete_Dark"], col, 1.05,
    )
    build_curved_corner_tier(
        "NE_Corner_Upper", (34.5, 52.5), 14.8, 28.8, math.pi * 0.06, math.pi * 0.5, 11.0, 20.6, 14, 12,
        MATS["Seats_Blue"], MATS["Concrete_Dark"], col, 1.3,
    )

    # Tight Rear Wall & Solid Curved Exterior Drums enclosing NW & NE corners completely (zero poke-through!)
    create_box("MH_Rear_Wall", (0.0, 82.8, 11.4), (71.0, 1.8, 22.8), MATS["Concrete_Light"], col)
    build_curved_corner_wall(
        "MH_NW_CurvedDrum", (-34.5, 52.5), 29.2, 31.0, math.pi * 0.48, math.pi * 1.0, 0.0, 22.8, 12,
        MATS["Concrete_Light"], col,
    )
    build_curved_corner_wall(
        "MH_NE_CurvedDrum", (34.5, 52.5), 29.2, 31.0, 0.0, math.pi * 0.52, 0.0, 22.8, 12,
        MATS["Concrete_Light"], col,
    )

    # --- Chamfered 3-Facet Charcoal Hip Roof + Exposed A-Frame Tension Masts (aerial_2023.jpg!) ---
    inner_pts = [
        (-37.2, 54.5, 25.0),
        (-30.0, 54.5, 25.4),
        (30.0, 54.5, 25.4),
        (37.2, 54.5, 25.0),
    ]
    outer_pts = [
        (-65.5, 56.0, 22.8),
        (-44.0, 84.5, 22.8),
        (44.0, 84.5, 22.8),
        (65.5, 56.0, 22.8),
    ]
    bm_roof = bmesh.new()
    iv = [bm_roof.verts.new(Vector(p)) for p in inner_pts]
    ov = [bm_roof.verts.new(Vector(p)) for p in outer_pts]
    for i in range(3):
        bm_roof.faces.new([iv[i], iv[i + 1], ov[i + 1], ov[i]])
    bmesh.ops.solidify(bm_roof, geom=list(bm_roof.faces), thickness=0.55)
    finalize_bm("MH_Roof_Charcoal", bm_roof, MATS["Roof_Charcoal"], col)

    create_box("MH_Roof_FrontTrim", (0.0, 54.3, 25.1), (74.5, 0.7, 0.9), MATS["Chelsea_Blue_Steel"], col)
    bm_rafters = bmesh.new()
    for i in range(15):
        t = i / 14.0
        rx = -34.0 + 68.0 * t
        add_tube_to_bm(bm_rafters, (rx, 54.8, 24.8), (rx * 1.15, 83.2, 22.4), 0.16, 6)
    finalize_bm("MH_Roof_Rafters", bm_rafters, MATS["Steel_Silver"], col)

    # Iconic External Gold/Tan Tubular A-Frame Roof Masts & Tension Stays (aerial_2023.jpg top-right!)
    bm_masts = bmesh.new()
    mast_configs = [
        (Vector((0.0, 85.0, 34.0)), [Vector((-10, 83.5, 22.8)), Vector((10, 83.5, 22.8)), Vector((-12, 57.0, 25.4)), Vector((12, 57.0, 25.4))]),
        (Vector((-45.0, 81.0, 32.5)), [Vector((-54, 70.0, 22.8)), Vector((-34, 83.5, 22.8)), Vector((-33, 57.0, 25.2))]),
        (Vector((45.0, 81.0, 32.5)), [Vector((54, 70.0, 22.8)), Vector((34, 83.5, 22.8)), Vector((33, 57.0, 25.2))]),
    ]
    for apex, anchors in mast_configs:
        for k, anc in enumerate(anchors):
            rad = 0.28 if k < 2 else 0.14
            add_tube_to_bm(bm_masts, apex, anc, rad, 8)
    finalize_bm("MH_External_Masts", bm_masts, MATS["Steel_Gold_Mast"], col, smooth=True)

    # --- Iconic North-West Corner Giant LED Scoreboard aimed directly at pitch center! ---
    build_corner_scoreboard("Scoreboard_NW", center=(-37.2, 54.8, 23.6), target=(0.0, 0.0, 8.0), col=col)

    # --- North-East Chelsea FC Museum & Health Club Annex (aerial_2023.jpg far right!) ---
    create_box("Chelsea_Museum_Main", (52.0, 92.0, 7.5), (30.0, 22.0, 15.0), MATS["Limestone_White"], col, rot_z=math.radians(-12))
    create_box("Chelsea_Museum_RoofTrim", (52.0, 92.0, 15.2), (30.6, 22.6, 0.7), MATS["Roof_Charcoal"], col, rot_z=math.radians(-12))
    create_box("Chelsea_Museum_Glass", (44.0, 82.0, 7.5), (14.0, 0.5, 9.0), MATS["Glass_Green_Facade"], col, rot_z=math.radians(-12))


def build_corner_scoreboard(name: str, center, target, col):
    """Giant corner LED jumbotron screen oriented directly toward the stadium pitch center."""
    c = Vector(center)
    t = Vector(target)
    fwd = (t - c)
    fwd.z = 0.0
    fwd.normalize()
    # Local -Y of the housing faces `fwd`; compute right vector = fwd x +Z (viewer's left-to-right!)
    # Wait: viewer looks along -fwd; viewer's right is (-fwd) x +Z = +Z x fwd!
    # So screen left-to-right (u=0 -> u=1) is along `right_screen = Vector((0, 0, 1)).cross(fwd)`
    right_screen = Vector((0.0, 0.0, 1.0)).cross(fwd).normalized()
    up = Vector((0.0, 0.0, 1.0))

    w, h, d = 11.4, 5.8, 1.0
    # Housing rotation so local -Y aligns with fwd: angle of fwd is atan2(fwd.y, fwd.x); local -Y is -pi/2
    rot_z = math.atan2(fwd.y, fwd.x) + math.pi * 0.5
    create_box(f"{name}_Frame", c, (w, d, h), MATS["Steel_Dark"], col, rot_z=rot_z)

    # LED screen quad proud of front face (+0.56m along fwd) with exact upright left-to-right UVs!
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
# 5. Shed End (-Y, South) + SW & SE Corners + SE Scoreboard + Chelsea Village
# ---------------------------------------------------------------------------

def build_shed_end_and_village():
    col = get_collection("05_Shed_End_And_Village")
    x_min, x_max = -34.5, 34.5

    # --- Compact 2-Tier Shed End Stand (smallest stand at Stamford Bridge) ---
    build_stepped_straight_tier(
        "Shed_Lower_Tier",
        "S",
        x_min,
        x_max,
        dist_front=56.2,
        dist_back=68.5,
        z_front=1.05,
        z_back=6.8,
        n_steps=14,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.05,
    )
    create_box("Shed_Lower_Wall", (0.0, -56.15, 0.55), (69.0, 0.35, 1.1), MATS["Chelsea_Blue"], col)

    build_stepped_straight_tier(
        "Shed_Upper_Tier",
        "S",
        x_min,
        x_max,
        dist_front=64.0,
        dist_back=76.2,
        z_front=9.4,
        z_back=18.8,
        n_steps=13,
        mat_seats=MATS["Seats_Blue"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.3,
    )
    create_textured_quad(
        "Shed_Upper_Fascia",
        [(x_max, -63.85, 8.2), (x_min, -63.85, 8.2), (x_min, -63.85, 9.55), (x_max, -63.85, 9.55)],
        MATS["Fascia_Ribbon"],
        col,
        uvs=[(0, 0), (2.0, 0), (2.0, 1), (0, 1)],
    )

    # --- Curved SW & SE Corner Seating Bowls ---
    build_curved_corner_tier(
        "SW_Corner_Lower", (-34.5, -52.5), 3.6, 16.5, math.pi, math.pi * 1.5, 1.05, 6.8, 14, 12,
        MATS["Seats_Blue"], MATS["Concrete_Dark"], col, 1.05,
    )
    build_curved_corner_tier(
        "SW_Corner_Upper", (-34.5, -52.5), 11.5, 23.8, math.pi * 1.06, math.pi * 1.5, 9.4, 18.5, 13, 12,
        MATS["Seats_Blue"], MATS["Concrete_Dark"], col, 1.3,
    )

    build_curved_corner_tier(
        "SE_Corner_Lower", (34.5, -52.5), 3.6, 16.5, math.pi * 1.5, math.pi * 2.0, 1.05, 6.8, 14, 12,
        MATS["Seats_Blue"], MATS["Concrete_Dark"], col, 1.05,
    )
    build_curved_corner_tier(
        "SE_Corner_Upper", (34.5, -52.5), 11.5, 23.8, math.pi * 1.5, math.pi * 1.94, 9.4, 18.5, 13, 12,
        MATS["Seats_Blue"], MATS["Concrete_Dark"], col, 1.3,
    )

    # Tight Rear Wall & Solid Curved Exterior Corner Drums (SW neutral concrete, SE iconic Chelsea Royal Blue!)
    create_box("Shed_Rear_Wall", (0.0, -77.2, 10.6), (71.0, 1.8, 21.2), MATS["Concrete_Light"], col)
    build_curved_corner_wall(
        "Shed_SW_CurvedDrum", (-34.5, -52.5), 24.2, 26.0, math.pi * 1.0, math.pi * 1.52, 0.0, 21.2, 12,
        MATS["Concrete_Light"], col,
    )
    build_curved_corner_wall(
        "Shed_SE_BlueCurvedDrum", (34.5, -52.5), 24.2, 26.0, math.pi * 1.48, math.pi * 2.0, 0.0, 21.2, 12,
        MATS["Chelsea_Blue"], col,
    )
    build_curved_corner_wall(
        "Shed_SE_SilverCoping", (34.5, -52.5), 24.0, 26.3, math.pi * 1.48, math.pi * 2.0, 20.6, 21.4, 12,
        MATS["Steel_Silver"], col,
    )

    # Illuminated "THE SHED END" entrance portal at SE corner facing SE plaza
    create_box("Shed_SE_Entrance_Box", (44.0, -76.0, 4.6), (11.5, 5.2, 9.2), MATS["Concrete_Light"], col, rot_z=math.radians(32))
    # Proud front signage panel facing SE (-Y/+X outward normal)
    ang_se = math.radians(32)
    rot_se = Matrix.Rotation(ang_se, 4, "Z")
    ec = Vector((44.0, -76.0, 4.8))
    sw_loc = [
        Vector((-4.8, -2.72, -2.2)),
        Vector((4.8, -2.72, -2.2)),
        Vector((4.8, -2.72, 2.2)),
        Vector((-4.8, -2.72, 2.2)),
    ]
    create_textured_quad("Shed_SE_Sign", [ec + (rot_se @ p) for p in sw_loc], MATS["Shed_End_Sign"], col)

    # --- Compact Dark Charcoal Shed Roof + Exposed External Tension Tripod Masts ---
    inner_pts = [
        (-37.2, -55.0, 23.0),
        (-30.0, -55.0, 23.4),
        (30.0, -55.0, 23.4),
        (37.2, -55.0, 23.0),
    ]
    outer_pts = [
        (-61.5, -57.5, 21.2),
        (-42.0, -79.5, 21.2),
        (42.0, -79.5, 21.2),
        (61.5, -57.5, 21.2),
    ]
    bm_roof = bmesh.new()
    iv = [bm_roof.verts.new(Vector(p)) for p in inner_pts]
    ov = [bm_roof.verts.new(Vector(p)) for p in outer_pts]
    for i in range(3):
        bm_roof.faces.new([iv[i], ov[i], ov[i + 1], iv[i + 1]])
    bmesh.ops.solidify(bm_roof, geom=list(bm_roof.faces), thickness=0.5)
    finalize_bm("Shed_Roof_Charcoal", bm_roof, MATS["Roof_Charcoal"], col)

    create_box("Shed_Roof_FrontTrim", (0.0, -54.8, 23.1), (74.5, 0.7, 0.9), MATS["Chelsea_Blue_Steel"], col)

    # Exposed external steel tripod masts above Shed End & SE/SW corners (aerial_2023.jpg!)
    bm_masts = bmesh.new()
    for apex, anchors in [
        (Vector((43.0, -70.0, 30.8)), [Vector((34, -77.5, 21.2)), Vector((54, -64, 21.2)), Vector((33, -57, 23.3)), Vector((48, -59, 21.5))]),
        (Vector((-43.0, -70.0, 30.8)), [Vector((-34, -77.5, 21.2)), Vector((-54, -64, 21.2)), Vector((-33, -57, 23.3))]),
        (Vector((0.0, -78.5, 30.5)), [Vector((-9, -78.0, 21.2)), Vector((9, -78.0, 21.2)), Vector((-10, -57, 23.4)), Vector((10, -57, 23.4))]),
    ]:
        for k, anc in enumerate(anchors):
            add_tube_to_bm(bm_masts, apex, anc, 0.25 if k < 2 else 0.14, 8)
    finalize_bm("Shed_External_Masts", bm_masts, MATS["Steel_Silver"], col, smooth=True)

    # --- South-East Corner Giant LED Scoreboard aimed directly at pitch center! ---
    build_corner_scoreboard("Scoreboard_SE", center=(37.2, -54.8, 20.6), target=(0.0, 0.0, 8.0), col=col)

    # --- Chelsea Village: Millennium & Copthorne Hotels (-Y, aerial_2023.jpg bottom-left!) ---
    hotel_blocks = [
        ("Hotel_Copthorne_EastWing", (24.0, -97.0, 12.5), (22.0, 26.0, 25.0), 0.0, True),
        ("Hotel_Copthorne_WestWing", (-14.0, -96.0, 12.5), (22.0, 28.0, 25.0), 0.0, True),
        ("Hotel_Bridge_Link", (5.0, -91.0, 10.0), (20.0, 14.0, 20.0), 0.0, False),
        ("Hotel_Millennium_SW", (-40.0, -90.0, 11.0), (22.0, 22.0, 22.0), math.radians(18), True),
        ("Hotel_Podium_Base", (4.0, -96.0, 3.0), (74.0, 32.0, 6.0), 0.0, False),
    ]
    for hname, hpos, hsize, hrot, has_vault in hotel_blocks:
        mat_h = MATS["Brick_Terracotta"] if "Podium" in hname else MATS["Hotel_Facade"]
        create_box(hname, hpos, hsize, mat_h, col, rot_z=hrot)
        # Cream stone rooftop parapet + dark flat terrace roof deck
        create_box(
            f"{hname}_Parapet",
            (hpos[0], hpos[1], hpos[2] + hsize[2] * 0.5 + 0.4),
            (hsize[0] + 0.6, hsize[1] + 0.6, 0.8),
            MATS["Limestone_White"],
            col,
            rot_z=hrot,
        )
        create_box(
            f"{hname}_RoofDeck",
            (hpos[0], hpos[1], hpos[2] + hsize[2] * 0.5 + 0.55),
            (hsize[0] - 0.8, hsize[1] - 0.8, 0.3),
            MATS["Concrete_Dark"],
            col,
            rot_z=hrot,
        )
        if has_vault:
            # Refined curved patinated sage-green copper barrel-vault penthouse pavilion (matching aerial_2023.jpg!)
            bm_v = bmesh.new()
            vx, vy, vz = hsize[0] * 0.30, hsize[1] * 0.24, 2.0
            n_v = 10
            ring_f = []
            ring_b = []
            for k in range(n_v + 1):
                ang = math.pi * (k / n_v)
                px = vx * math.cos(ang)
                pz = vz * math.sin(ang)
                ring_f.append(bm_v.verts.new((px, -vy, pz)))
                ring_b.append(bm_v.verts.new((px, vy, pz)))
            for k in range(n_v):
                bm_v.faces.new([ring_f[k], ring_f[k + 1], ring_b[k + 1], ring_b[k]])
            bm_v.faces.new(list(reversed(ring_f)))
            bm_v.faces.new(ring_b)
            obj_v = finalize_bm(f"{hname}_GreenRoof", bm_v, MATS["Copper_Patina"], col, smooth=True)
            obj_v.location = Vector((hpos[0], hpos[1] - hsize[1] * 0.14, hpos[2] + hsize[2] * 0.5 + 0.7))
            obj_v.rotation_euler = Euler((0.0, 0.0, hrot), "XYZ")

    # --- Curved Chelsea FC Megastore Pavilion (South-West corner — aerial_2005.jpg!) ---
    bm_ms = bmesh.new()
    cx_m, cy_m = -44.0, -56.0
    r_in_m, r_out_m = 22.0, 32.0
    n_ms = 12
    for j in range(n_ms):
        a0 = math.pi * (1.02 + 0.42 * j / n_ms)
        a1 = math.pi * (1.02 + 0.42 * (j + 1) / n_ms)
        p00 = Vector((cx_m + r_in_m * math.cos(a0), cy_m + r_in_m * math.sin(a0), 0.0))
        p10 = Vector((cx_m + r_in_m * math.cos(a1), cy_m + r_in_m * math.sin(a1), 0.0))
        p01 = Vector((cx_m + r_out_m * math.cos(a0), cy_m + r_out_m * math.sin(a0), 0.0))
        p11 = Vector((cx_m + r_out_m * math.cos(a1), cy_m + r_out_m * math.sin(a1), 0.0))
        hz = Vector((0, 0, 11.0))
        v = [bm_ms.verts.new(p) for p in [p00, p10, p11, p01, p00 + hz, p10 + hz, p11 + hz, p01 + hz]]
        bm_ms.faces.new([v[4], v[5], v[6], v[7]])
        bm_ms.faces.new([v[1], v[2], v[6], v[5]])
        bm_ms.faces.new([v[2], v[3], v[7], v[6]])
        bm_ms.faces.new([v[3], v[0], v[4], v[7]])
        bm_ms.faces.new([v[0], v[1], v[5], v[4]])
    finalize_bm("Chelsea_Megastore_SW", bm_ms, MATS["West_Cladding"], col)


# ---------------------------------------------------------------------------
# 6. Fulham Site Context: Concourse Plaza & East-Side West London Railway Line
# ---------------------------------------------------------------------------

def build_site_context():
    col = get_collection("06_Site_Context")

    # Wide distant London urban ground plane so aerial cameras never see below-horizon dark void
    bm_hor = bmesh.new()
    bmesh.ops.create_circle(bm_hor, cap_ends=True, radius=1400.0, segments=48, matrix=Matrix.Translation((0, 0, -0.75)))
    finalize_bm("London_Horizon_Ground", bm_hor, MATS["Horizon_Urban"], col)

    # Ground Baseplate (Fulham urban plaza)
    create_box("Ground_Plaza", (4.0, -5.0, -0.35), (240.0, 265.0, 0.5), MATS["Asphalt_Plaza"], col)

    # Warm paved Chelsea Village pedestrian promenade along South & West sides
    create_box("Promenade_West", (-86.0, 0.0, -0.05), (28.0, 150.0, 0.12), MATS["Paving_Warm"], col)
    create_box("Promenade_SE_Ramp", (57.0, -76.0, 0.4), (14.0, 32.0, 0.8), MATS["Paving_Warm"], col, rot_z=math.radians(-10))

    # Historic Shed Wall memorial brick promenade along South approach
    create_box("Historic_Shed_Wall", (-20.0, -118.0, 2.2), (65.0, 0.8, 4.4), MATS["Brick_Terracotta"], col)

    # Iconic West London Railway Line running immediately behind the East Stand (+X = 78..94)!
    create_box("Railway_Retaining_Wall", (75.5, 0.0, 1.4), (0.8, 250.0, 2.8), MATS["Concrete_Light"], col)
    create_box("Railway_Ballast", (84.0, 0.0, -0.04), (16.0, 250.0, 0.14), MATS["Ballast_Gravel"], col)

    bm_rails = bmesh.new()
    for rx in [79.8, 81.25, 85.8, 87.25]:
        add_box_to_bm(bm_rails, (rx, 0.0, 0.14), (0.14, 248.0, 0.18))
    finalize_bm("Railway_Steel_Rails", bm_rails, MATS["Rail_Steel"], col)

    bm_sleepers = bmesh.new()
    for sy in range(-120, 122, 2):
        add_box_to_bm(bm_sleepers, (80.52, sy, 0.04), (2.4, 0.28, 0.12))
        add_box_to_bm(bm_sleepers, (86.52, sy, 0.04), (2.4, 0.28, 0.12))
    finalize_bm("Railway_Sleepers", bm_sleepers, MATS["Concrete_Dark"], col)

    # Green vegetated embankment & stylized London plane trees along the railway (+X = 94..122)
    create_box("Railway_Green_Embankment", (108.0, 0.0, 1.2), (32.0, 255.0, 2.6), MATS["Grass_Embankment"], col)

    bm_trunks = bmesh.new()
    bm_canopy = bmesh.new()
    import random
    rng = random.Random(1905)
    for ty in range(-110, 115, 11):
        for tx_off in [97.0, 108.0, 118.0]:
            tx = tx_off + rng.uniform(-3.0, 3.0)
            ty_j = ty + rng.uniform(-3.0, 3.0)
            h_tr = rng.uniform(5.0, 8.0)
            rad_c = rng.uniform(3.8, 6.2)
            add_tube_to_bm(bm_trunks, (tx, ty_j, 2.0), (tx, ty_j, 2.0 + h_tr), 0.35, 6)
            mat_c = Matrix.Translation((tx, ty_j, 2.0 + h_tr + rad_c * 0.55)) @ Matrix.Diagonal((rad_c, rad_c, rad_c * 0.85, 1.0))
            bmesh.ops.create_icosphere(bm_canopy, subdivisions=2, radius=1.0, matrix=mat_c)
    finalize_bm("Embankment_Tree_Trunks", bm_trunks, MATS["Tree_Trunk"], col)
    finalize_bm("Embankment_Tree_Canopies", bm_canopy, MATS["Tree_Canopy"], col, smooth=True)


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
    col = get_collection("07_Lighting_And_Cameras")
    scene = bpy.context.scene

    world = bpy.data.worlds.new("StamfordBridge_World")
    scene.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")
    if twilight:
        # Deep royal London matchday dusk sky gradient matching west_interior.jpg!
        tex_coord = nt.nodes.new("ShaderNodeTexCoord")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.0
        ramp.color_ramp.elements[0].color = (0.04, 0.09, 0.26, 1.0)
        ramp.color_ramp.elements[1].position = 0.45
        ramp.color_ramp.elements[1].color = (0.008, 0.022, 0.095, 1.0)
        nt.links.new(tex_coord.outputs["Generated"], sep.inputs["Vector"])
        nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])
        nt.links.new(ramp.outputs["Color"], bg.inputs["Color"])
        bg.inputs["Strength"].default_value = 0.75
    else:
        # Calibrated physical Nishita London afternoon sun (no blown highlights!)
        sky = nt.nodes.new("ShaderNodeTexSky")
        sky.sky_type = "NISHITA"
        sky.sun_disc = True
        sky.sun_size = math.radians(1.1)
        sky.sun_intensity = 0.48
        sky.air_density = 1.25
        sky.dust_density = 1.15
        sky.ozone_density = 1.4
        sky.sun_elevation = math.radians(36.0)
        sky.sun_rotation = math.radians(212.0)
        bg.inputs["Strength"].default_value = 0.26
        nt.links.new(sky.outputs["Color"], bg.inputs["Color"])

    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

    # Stadium pitch floodlight area lamps (dramatic under twilight, subtle fill in daylight)
    fl_power = 26000.0 if twilight else 12000.0
    for lx, rot_y in [(-37.0, math.radians(-48)), (36.5, math.radians(48))]:
        for ly in [-30.0, 0.0, 30.0]:
            ld = bpy.data.lights.new(f"FloodLight_{int(lx)}_{int(ly)}", type="AREA")
            ld.energy = fl_power
            ld.size = 18.0
            ld.size_y = 3.0
            ld.shape = "RECTANGLE"
            ld.color = (0.95, 0.97, 1.0)
            lo = bpy.data.objects.new(ld.name, ld)
            lo.location = (lx, ly, 30.0)
            lo.rotation_euler = Euler((0.0, rot_y, 0.0), "XYZ")
            link_obj(lo, col)

    # 5 Signature Reference Cameras:
    cam_hero = add_camera("Cam_Aerial_Hero_SE", loc=(122.0, -142.0, 94.0), target=(0.0, -4.0, 8.0), lens=32.0, col=col)
    add_camera("Cam_Interior_WestStand", loc=(36.5, -26.0, 5.2), target=(-46.0, 7.0, 14.2), lens=19.5, col=col)
    add_camera("Cam_Interior_EastStand", loc=(-38.0, 24.0, 7.2), target=(46.0, -6.0, 14.0), lens=20.0, col=col)
    add_camera("Cam_West_Exterior", loc=(-112.0, -34.0, 7.8), target=(-68.0, 2.0, 14.5), lens=26.0, col=col)
    add_camera("Cam_Aerial_NW", loc=(-134.0, 132.0, 88.0), target=(-2.0, 0.0, 8.0), lens=32.0, col=col)

    scene.camera = cam_hero


def configure_render(samples: int = 48, res_x: int = 1280, res_y: int = 720, exposure: float = -1.15):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.02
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
    build_west_stand()
    build_east_stand()
    build_matthew_harding_stand()
    build_shed_end_and_village()
    build_site_context()
    setup_lighting_and_cameras(twilight=twilight)

    # Pack all generated textures directly inside the .blend file
    bpy.ops.file.pack_all()

    total_verts = sum(len(o.data.vertices) for o in bpy.data.objects if o.type == "MESH")
    total_polys = sum(len(o.data.polygons) for o in bpy.data.objects if o.type == "MESH")
    total_objs = len([o for o in bpy.data.objects if o.type == "MESH"])
    print(f"[Stamford Bridge] Built {total_objs} meshes | {total_verts:,} verts | {total_polys:,} polys")


def run_game_export(out_dir: str):
    """Export pitch-stripped, merged, yaw-normalized fsw.stadium.v1 bundle for the game runtime."""
    tools_root = os.path.dirname(BASE_DIR)
    if tools_root not in sys.path:
        sys.path.insert(0, tools_root)
    from export_game_bundle import SeatCollector, export_game_bundle

    seats = SeatCollector()
    sec = 0
    # West Stand (-X in Blender -> +Z near TV stand after +90 deg CCW)
    sec = seats.add_straight_tier("W", -55.5, 55.5, 37.6, 51.8, 1.05, 7.0, tier=0, section_base=sec, n_sections=4)
    sec = seats.add_straight_tier("W", -55.5, 55.5, 47.2, 56.2, 8.6, 13.4, tier=1, section_base=sec, n_sections=4)
    sec = seats.add_straight_tier("W", -55.5, 55.5, 49.8, 65.2, 16.8, 27.6, tier=2, section_base=sec, n_sections=4)
    # 1974 East Stand (+X in Blender -> -Z hero TV-facing stand)
    sec = seats.add_straight_tier("E", -55.0, 57.5, 37.8, 49.5, 1.05, 6.2, tier=0, section_base=sec, n_sections=4)
    sec = seats.add_straight_tier("E", -55.0, 57.5, 44.6, 55.0, 7.8, 13.4, tier=1, section_base=sec, n_sections=4)
    sec = seats.add_straight_tier("E", -55.0, 57.5, 46.8, 62.5, 15.4, 27.2, tier=2, section_base=sec, n_sections=4)
    # Matthew Harding Stand (+Y in Blender -> -X left end)
    sec = seats.add_straight_tier("N", -34.5, 34.5, 55.8, 73.2, 1.05, 8.8, tier=0, section_base=sec, n_sections=3)
    sec = seats.add_straight_tier("N", -34.5, 34.5, 67.2, 81.8, 11.0, 21.2, tier=2, section_base=sec, n_sections=3)
    sec = seats.add_curved_corner_tier((-34.5, 52.5), 3.4, 20.5, math.pi * 0.5, math.pi, 1.05, 8.2, tier=0, section_id=sec)
    sec = seats.add_curved_corner_tier((-34.5, 52.5), 14.8, 28.8, math.pi * 0.5, math.pi * 0.94, 11.0, 20.6, tier=2, section_id=sec)
    sec = seats.add_curved_corner_tier((34.5, 52.5), 3.4, 20.5, 0.0, math.pi * 0.5, 1.05, 8.2, tier=0, section_id=sec)
    sec = seats.add_curved_corner_tier((34.5, 52.5), 14.8, 28.8, math.pi * 0.06, math.pi * 0.5, 11.0, 20.6, tier=2, section_id=sec)
    # Shed End (-Y in Blender -> +X right end; away fans sit in East half of Shed Lower + SE Corner, cup overflow into Shed Upper!)
    sec = seats.add_straight_tier(
        "S", -34.5, 34.5, 56.2, 68.5, 1.05, 6.8, tier=0, section_base=sec, n_sections=3,
        away_fn=lambda s, r, t: (s >= 0.0, s < 0.0),
    )
    sec = seats.add_straight_tier(
        "S", -34.5, 34.5, 64.0, 76.2, 9.4, 18.8, tier=2, section_base=sec, n_sections=3,
        away_fn=lambda s, r, t: (False, True),
    )
    sec = seats.add_curved_corner_tier((-34.5, -52.5), 3.6, 16.5, math.pi, math.pi * 1.5, 1.05, 6.8, tier=0, section_id=sec)
    sec = seats.add_curved_corner_tier((-34.5, -52.5), 11.5, 23.8, math.pi * 1.06, math.pi * 1.5, 9.4, 18.5, tier=2, section_id=sec)
    sec = seats.add_curved_corner_tier((34.5, -52.5), 3.6, 16.5, math.pi * 1.5, math.pi * 2.0, 1.05, 6.8, tier=0, section_id=sec, away_primary=True)
    sec = seats.add_curved_corner_tier((34.5, -52.5), 11.5, 23.8, math.pi * 1.5, math.pi * 1.94, 9.4, 18.5, tier=2, section_id=sec, away_overflow=True)

    config = {
        "slug": "stamford-bridge",
        "version": "1.0.0",
        "name": "Stamford Bridge",
        "aliases": ["The Bridge", "Stamford Bridge Stadium"],
        "source_ids": {"main_db": "stadium:stamford-bridge"},
        "author": "Football Touchlines",
        "license": "CC-BY-4.0",
        "yaw_deg": 90.0,
        "pitch": {"length": 103.0, "width": 67.5, "clearance_x": 4.5, "clearance_z": 4.0},
        "capacity": 40343,
        "strip_patterns": [
            "Pitch_Surface",
            "*_Goal_*",
            "CornerFlag_*",
            "Dugout_*",
            "London_Horizon_Ground",
        ],
        "ground_slabs_under_pitch": ["Ground_Plaza"],
        "hook_renames": {
            "Scoreboard_NW_LED": "Hook_Scoreboard_NW",
            "Scoreboard_SE_LED": "Hook_Scoreboard_SE",
            "LED_West": "Hook_LED_Near",
            "LED_North": "Hook_LED_Left",
            "LED_South": "Hook_LED_Right",
        },
        "hook_groups": {
            "Hook_LED_Far": ["LED_East_S", "LED_East_N"],
        },
        "bucket_rules": [
            ("West_Roof_*", "Cutaway_Near_Roof"),
            ("West_Floodlights", "Cutaway_Near_Roof"),
            ("West_WindScreen_*", "Cutaway_Near_Roof"),
            ("East_Roof_*", "Cutaway_Far_Roof"),
            ("East_SpaceFrame_Trusses", "Cutaway_Far_Roof"),
            ("East_Front_BlueBrackets", "Cutaway_Far_Roof"),
            ("East_Floodlights", "Cutaway_Far_Roof"),
            ("MH_Roof_*", "Cutaway_Left_Roof"),
            ("MH_External_Masts", "Cutaway_Left_Roof"),
            ("Shed_Roof_*", "Cutaway_Right_Roof"),
            ("Shed_External_Masts", "Cutaway_Right_Roof"),
            ("Ground_Plaza", "Site_Exterior_Context"),
            ("Promenade_*", "Site_Exterior_Context"),
            ("Historic_Shed_Wall", "Site_Exterior_Context"),
            ("Railway_*", "Site_Exterior_Context"),
            ("Embankment_Tree_*", "Site_Exterior_Context"),
            ("Hotel_*", "Site_Exterior_Context"),
            ("Chelsea_Museum_*", "Site_Exterior_Context"),
            ("Chelsea_Megastore_SW", "Site_Exterior_Context"),
        ],
        "lod_low_drop_patterns": [
            "West_Wing_Mul*",
            "West_Exec_Mullions",
            "East_Chimney_*",
            "West_Arcade_Columns",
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
        ],
        "no_shadow_cast": [
            "Roof_Polycarb",
            "Glass_Exec_Box",
            "Glass_Green_Facade",
            "Floodlight_Emissive",
            "Site_Exterior_Context",
        ],
        "floodlights_blender": [
            (-36.5, -36.0, 30.5),
            (-36.5, 36.0, 30.5),
            (36.0, -36.0, 30.0),
            (36.0, 36.0, 30.0),
        ],
        "cameras": {
            "stadium_pan": {
                "orbit_radius": 122.0,
                "height_y": 54.0,
                "target_y": 10.0,
                "start_angle_deg": 42.0,
                "sweep_deg": 34.0,
            },
            "crowd_home": {"pos": [0.0, 2.6, -24.0], "aim": [0.0, 7.0, -45.0]},
            "crowd_away": {"pos": [44.0, 2.6, -10.0], "aim": [62.0, 5.5, -24.0]},
        },
        "preview_source": os.path.join(RENDER_DIR, "01_aerial_hero_se.png"),
    }
    export_game_bundle(config, seats, out_dir)


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    do_render = "--render" in argv
    do_twilight = "--twilight" in argv
    do_game_export = "--game-export" in argv
    samples = 48
    if "--samples" in argv:
        samples = int(argv[argv.index("--samples") + 1])

    build_stadium(twilight=False)

    if do_game_export:
        out_dir = (
            argv[argv.index("--out") + 1]
            if "--out" in argv
            else os.path.abspath(os.path.join(BASE_DIR, "..", "..", "..", "assets", "stadiums", "stamford-bridge"))
        )
        run_game_export(out_dir)
        return

    blend_path = os.path.join(BASE_DIR, "stamford_bridge.blend")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    print(f"[Stamford Bridge] Saved Blender project: {blend_path}")

    glb_path = os.path.join(BASE_DIR, "stamford_bridge.glb")
    bpy.ops.export_scene.gltf(
        filepath=glb_path,
        export_format="GLB",
        export_materials="EXPORT",
        export_texcoords=True,
        export_normals=True,
        export_cameras=True,
        export_lights=False,
    )
    print(f"[Stamford Bridge] Exported glTF 2.0 GLB: {glb_path}")

    if do_render:
        configure_render(samples=samples, res_x=1280, res_y=720, exposure=-1.15)
        cameras = [
            ("Cam_Aerial_Hero_SE", "01_aerial_hero_se.png"),
            ("Cam_Interior_WestStand", "02_interior_west_stand.png"),
            ("Cam_Interior_EastStand", "03_interior_east_stand.png"),
            ("Cam_West_Exterior", "04_west_exterior.png"),
            ("Cam_Aerial_NW", "05_aerial_nw.png"),
        ]
        scene = bpy.context.scene
        for cam_name, fname in cameras:
            scene.camera = bpy.data.objects[cam_name]
            scene.render.filepath = os.path.join(RENDER_DIR, fname)
            print(f"[Render] Rendering {fname} ({samples} samples)...")
            bpy.ops.render.render(write_still=True)

    if do_twilight:
        build_stadium(twilight=True)
        configure_render(samples=samples, res_x=1280, res_y=720, exposure=-0.35)
        bpy.context.scene.camera = bpy.data.objects["Cam_Interior_WestStand"]
        bpy.context.scene.render.filepath = os.path.join(RENDER_DIR, "06_twilight_floodlights.png")
        print(f"[Render] Rendering 06_twilight_floodlights.png ({samples} samples)...")
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
