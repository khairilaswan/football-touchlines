#!/usr/bin/env python3
"""
Emirates Stadium (Arsenal FC) — Architectural 3D Stadium Generator (Blender 4.0+)
==================================================================================
Builds an architecturally faithful, real-world-scale (1 BU = 1 m) 3D model of
Arsenal FC's Emirates Stadium (Holloway, Islington, London N7), referencing
real aerial, pitch-level interior, and podium-level exterior photography:

  - Official 105.0m x 68.0m GrassMaster pitch (North-South) with 18 mowed stripes,
    regulation FIFA markings, goals & nets, red corner flags, West-side glass dugouts,
    iconic red arched 'Emirates' players' tunnel canopy, and glowing LED perimeter boards.
  - Continuous 360-degree sculptural elliptical bowl (4 levels):
      * Lower Tier in Arsenal red with the iconic giant white Cannon seat mosaic on the
        East Stand Lower Tier.
      * Club Level middle tier wrapped in white 'Emirates FLY BETTER' lower fascia and
        crimson/gold trophy-years upper fascia.
      * Continuous smoked-glass Executive Box hospitality ring.
      * Contoured Upper Tier dipping gracefully at the 4 corners beneath the glazed
        upper sky-drum, with twin hanging corner HD scoreboards (NW & SE).
  - Signature Populous Roof Architecture:
      * Smooth inward-canted champagne-silver metallic elliptical shell with inner
        translucent polycarbonate sunlight ring.
      * 4 massive exposed white tubular steel triangular primary arch trusses
        (2 N-S longitudinal + 2 E-W transverse in Emirates' iconic '#' frame) plus
        28 radial white secondary cantilever trusses.
      * Iconic circular Highbury Clock mounted on the Clock End (-Y) roof truss.
      * 8 pairs of giant white V-shaped tubular tripod columns piercing the roof soffit.
  - Monumental Exterior Drum & Elevated Podium:
      * Continuous green-tinted curved glass concourse walls alternating with 8
        architectural core blocks crowned by dark louvred 'EMIRATES STADIUM' red signage,
        alternating fair-faced concrete Arsenal Crest facades and '1886' heritage murals.
      * Elevated podium plaza with giant 3D sculptural red 'ARSENAL' letters, Thierry Henry
        bronze knee-slide statue, 'The Spirit of Highbury' steel mural wall, historic
        bronze cannons, and twin-arm Emirates podium lamps.
  - North London Site Context:
      * Recessed East Coast Main Line railway cutting with ballast, steel tracks, sleepers,
        and white steel-trussed Ken Friar & Danny Fiszman pedestrian bridges.

Coordinate system (Blender Z-up, 1 unit = 1 meter):
  +Y = North (North Bank)
  -Y = South (Clock End)
  +X = East  (East Stand / White Cannon seats / Railway Bridges)
  -X = West  (West Stand / Main Podium / Players' Tunnel)
  +Z = Up    (Pitch surface at Z = 0.0, Elevated Podium at Z = +1.5, Railway at Z = -4.5)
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
# Superellipse / Oval Math (Emirates Stadium Planform)
# ---------------------------------------------------------------------------

def oval_pt(theta: float, rx: float, ry: float, p: float = 2.6):
    """Returns (x, y) on a smooth superellipse of radii (rx, ry) and exponent p."""
    ct = math.cos(theta)
    st = math.sin(theta)
    exp = 2.0 / p
    x = rx * math.copysign(abs(ct) ** exp, ct)
    y = ry * math.copysign(abs(st) ** exp, st)
    return x, y


def oval_outward_normal(theta: float, rx: float, ry: float, p: float = 2.6):
    """Approximate outward 2D unit normal on superellipse at parameter theta."""
    eps = 1e-3
    x0, y0 = oval_pt(theta - eps, rx, ry, p)
    x1, y1 = oval_pt(theta + eps, rx, ry, p)
    tx, ty = x1 - x0, y1 - y0
    # Rotate CCW tangent (tx, ty) by -90 deg -> outward normal (ty, -tx)
    n = Vector((ty, -tx, 0.0))
    if n.length > 1e-6:
        n.normalize()
    return n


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
        if alpha < 1.0 or tex_file in ("clock_end_clock.png",):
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
    make_pbr("Goal_White", color=(0.93, 0.94, 0.95, 1.0), roughness=0.24, metallic=0.2)
    make_pbr("Goal_Net", color=(0.90, 0.92, 0.94, 1.0), roughness=0.6, alpha=0.28)
    make_pbr("Dugout_Glass", color=(0.20, 0.30, 0.34, 1.0), roughness=0.10, metallic=0.18, alpha=0.46)
    make_pbr("Tunnel_Canopy", roughness=0.45, tex_file="tunnel_canopy_emirates.png")

    # Seating & Interior
    make_pbr("Seats_East_Cannon", roughness=0.46, tex_file="east_lower_cannon_seats.png")
    make_pbr("Seats_Arsenal_Red", roughness=0.46, tex_file="seats_arsenal_red.png")
    make_pbr("Arsenal_Red", color=(0.56, 0.028, 0.036, 1.0), roughness=0.34, metallic=0.18)
    make_pbr("Arsenal_Red_Glow", color=(0.68, 0.03, 0.04, 1.0), roughness=0.28, metallic=0.15, emission=(0.85, 0.04, 0.05, 1.0), emission_strength=0.4)
    make_pbr("Arsenal_Dark", color=(0.06, 0.065, 0.08, 1.0), roughness=0.50)
    make_pbr("Concrete_Arch", roughness=0.78, tex_file="concrete_architectural.png")
    make_pbr("Concrete_Light", color=(0.54, 0.54, 0.52, 1.0), roughness=0.82)
    make_pbr("Concrete_Dark", color=(0.14, 0.14, 0.16, 1.0), roughness=0.86)

    # Interior Ribbons, Glass & Scoreboards
    make_pbr("Club_Fascia_Lower", roughness=0.36, tex_file="club_level_fascia_lower.png")
    make_pbr("Club_Fascia_Upper", roughness=0.38, tex_file="club_level_fascia_upper.png")
    make_pbr(
        "Glass_Exec_Box",
        roughness=0.10,
        metallic=0.38,
        tex_file="exec_boxes_glass.png",
        tex_emission=True,
        emission_strength=0.28,
    )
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
    make_pbr("Clock_End_Dial", roughness=0.32, tex_file="clock_end_clock.png")

    # Roof Shell, Structural Steel & Glazing
    make_pbr("Steel_White", color=(0.82, 0.84, 0.86, 1.0), roughness=0.26, metallic=0.45)
    make_pbr("Roof_Champagne_Metal", color=(0.64, 0.63, 0.60, 1.0), roughness=0.30, metallic=0.72)
    make_pbr("Roof_Underside_Metal", color=(0.46, 0.45, 0.42, 1.0), roughness=0.48, metallic=0.42)
    make_pbr("Steel_Silver", color=(0.54, 0.57, 0.60, 1.0), roughness=0.28, metallic=0.76)
    make_pbr("Steel_Charcoal", color=(0.16, 0.18, 0.20, 1.0), roughness=0.44, metallic=0.48)
    make_pbr("Steel_Dark", color=(0.07, 0.08, 0.10, 1.0), roughness=0.42, metallic=0.65)
    make_pbr(
        "Roof_Polycarb",
        color=(0.74, 0.80, 0.85, 1.0),
        roughness=0.12,
        metallic=0.05,
        alpha=0.34,
    )
    make_pbr(
        "Glass_Green_Concourse",
        color=(0.08, 0.22, 0.20, 1.0),
        roughness=0.07,
        metallic=0.38,
        alpha=0.84,
    )
    make_pbr(
        "Glass_Sky_Drum",
        color=(0.24, 0.34, 0.36, 1.0),
        roughness=0.10,
        metallic=0.25,
        alpha=0.42,
    )
    make_pbr(
        "Floodlight_Emissive",
        color=(1.0, 0.98, 0.94, 1.0),
        roughness=0.1,
        emission=(1.0, 0.97, 0.90, 1.0),
        emission_strength=14.0,
    )

    # Exterior Core Facades & Podium Landmarks
    make_pbr(
        "Core_Header_Emirates",
        roughness=0.36,
        metallic=0.28,
        tex_file="emirates_core_header.png",
        tex_emission=True,
        emission_strength=0.42,
    )
    make_pbr("Core_Concrete_Crest", roughness=0.72, tex_file="arsenal_core_concrete_crest.png")
    make_pbr("Core_Mural_1886", roughness=0.44, tex_file="arsenal_core_mural_1886.png")
    make_pbr("Spirit_Highbury_Wall", roughness=0.34, metallic=0.35, tex_file="spirit_of_highbury.png")
    make_pbr("Granite_Dark", color=(0.07, 0.075, 0.08, 1.0), roughness=0.26, metallic=0.14)
    make_pbr("Statue_Bronze", color=(0.27, 0.20, 0.12, 1.0), roughness=0.32, metallic=0.86)
    make_pbr("Cannon_Iron", color=(0.14, 0.14, 0.15, 1.0), roughness=0.36, metallic=0.82)

    # Site Context (Podium, North London Context, Railway, Bridges, Trees)
    make_pbr("Podium_Paving", color=(0.28, 0.28, 0.29, 1.0), roughness=0.86)
    make_pbr("Asphalt_Street", color=(0.12, 0.125, 0.13, 1.0), roughness=0.92)
    make_pbr("Horizon_London", color=(0.13, 0.145, 0.125, 1.0), roughness=0.96)
    make_pbr("Ballast_Gravel", color=(0.21, 0.19, 0.17, 1.0), roughness=0.95)
    make_pbr("Rail_Steel", color=(0.38, 0.36, 0.34, 1.0), roughness=0.32, metallic=0.88)
    make_pbr("Grass_Embankment", color=(0.10, 0.21, 0.07, 1.0), roughness=0.92)
    make_pbr("Tree_Canopy", color=(0.08, 0.19, 0.05, 1.0), roughness=0.88)
    make_pbr("Tree_Trunk", color=(0.18, 0.12, 0.07, 1.0), roughness=0.92)
    make_pbr("Apartment_Facade", color=(0.56, 0.55, 0.52, 1.0), roughness=0.72)
    make_pbr("Apartment_BlueAccent", color=(0.10, 0.22, 0.42, 1.0), roughness=0.40, metallic=0.30)


# ---------------------------------------------------------------------------
# Procedural Mesh Helpers (bmesh)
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
        for lp in f.loops:
            co = lp.vert.co
            if abs(n.z) > 0.7:
                lp[uv_layer].uv = ((co.x / max(sx, 1e-4)) + 0.5, (co.y / max(sy, 1e-4)) + 0.5)
            elif abs(n.x) > 0.7:
                lp[uv_layer].uv = ((co.y / max(sy, 1e-4)) + 0.5, (co.z / max(sz, 1e-4)) + 0.5)
            else:
                lp[uv_layer].uv = ((co.x / max(sx, 1e-4)) + 0.5, (co.z / max(sz, 1e-4)) + 0.5)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    obj.location = Vector(center)
    obj.rotation_euler = Euler((0.0, 0.0, rot_z), "XYZ")
    obj.data.materials.append(mat)
    return link_obj(obj, col)


def create_tube(name, p0, p1, radius, mat, col, segs=10):
    v0, v1 = Vector(p0), Vector(p1)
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
    for lp, uv in zip(face.loops, uvs):
        lp[uv_layer].uv = uv
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    obj.data.materials.append(mat)
    return link_obj(obj, col)


def add_tube_to_bm(bm, p0, p1, radius, segs=8):
    v0, v1 = Vector(p0), Vector(p1)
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


def finalize_bm(name, bm, mat, col, smooth=False, recalc_normals=True):
    if recalc_normals:
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    if isinstance(mat, list):
        for m in mat:
            obj.data.materials.append(m)
    else:
        obj.data.materials.append(mat)
    set_smooth(obj, smooth)
    return link_obj(obj, col)


def build_oval_ring_band(
    name: str,
    rx_in: float,
    ry_in: float,
    rx_out: float,
    ry_out: float,
    p_in: float,
    p_out: float,
    z_bot_fn,
    z_top_fn,
    n_seg: int,
    mat,
    col,
    u_repeat: float = 1.0,
    face_inward: bool = True,
):
    """
    Builds a smooth 360-degree oval vertical ribbon/wall with clean outward/inward UVs.
    face_inward=True maps UVs cleanly on the INNER face (for interior stadium fascias & LEDs,
    reading left-to-right when viewed from the pitch!).
    face_inward=False maps UVs cleanly on the OUTER face (reading left-to-right from outside!).
    """
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")

    for j in range(n_seg):
        a0 = (j / n_seg) * math.tau
        a1 = ((j + 1) / n_seg) * math.tau
        x0i, y0i = oval_pt(a0, rx_in, ry_in, p_in)
        x1i, y1i = oval_pt(a1, rx_in, ry_in, p_in)
        x0o, y0o = oval_pt(a0, rx_out, ry_out, p_out)
        x1o, y1o = oval_pt(a1, rx_out, ry_out, p_out)

        zb0, zt0 = z_bot_fn(a0), z_top_fn(a0)
        zb1, zt1 = z_bot_fn(a1), z_top_fn(a1)

        v0 = bm.verts.new((x0i, y0i, zb0))
        v1 = bm.verts.new((x1i, y1i, zb1))
        v2 = bm.verts.new((x1o, y1o, zb1))
        v3 = bm.verts.new((x0o, y0o, zb0))
        v4 = bm.verts.new((x0i, y0i, zt0))
        v5 = bm.verts.new((x1i, y1i, zt1))
        v6 = bm.verts.new((x1o, y1o, zt1))
        v7 = bm.verts.new((x0o, y0o, zt0))

        # Outward-consistent winding so recalc_normals is never needed!
        bm.faces.new([v7, v6, v5, v4])  # top (+Z)
        bm.faces.new([v0, v1, v2, v3])  # bot (-Z)
        f_in = bm.faces.new([v1, v0, v4, v5])   # inner (-radial)
        f_out = bm.faces.new([v3, v2, v6, v7])  # outer (+radial)

        u0_out = (j / n_seg) * u_repeat
        u1_out = ((j + 1) / n_seg) * u_repeat
        # Viewed from inside looking out: moving left->right is DECREASING angle (a1 -> a0),
        # so u must increase monotonically as j decreases: u_left(a1) < u_right(a0)!
        u_in_left = (1.0 - (j + 1) / n_seg) * u_repeat
        u_in_right = (1.0 - j / n_seg) * u_repeat

        # f_in = [v1(a1,bot), v0(a0,bot), v4(a0,top), v5(a1,top)]
        for lp, uv in zip(f_in.loops, [(u_in_left, 0), (u_in_right, 0), (u_in_right, 1), (u_in_left, 1)]):
            lp[uv_layer].uv = uv
        # Viewed from outside looking in: a0 is LEFT, a1 is RIGHT -> f_out = [v3(a0,bot), v2(a1,bot), v6(a1,top), v7(a0,top)]
        for lp, uv in zip(f_out.loops, [(u0_out, 0), (u1_out, 0), (u1_out, 1), (u0_out, 1)]):
            lp[uv_layer].uv = uv

    return finalize_bm(name, bm, mat, col, smooth=False, recalc_normals=False)


# ---------------------------------------------------------------------------
# 1. Pitch (105m N-S x 68m E-W), Goals, Dugouts, Emirates Tunnel & LEDs
# ---------------------------------------------------------------------------

def build_pitch_and_field():
    col = get_collection("01_Pitch_And_Field")

    # Official 105m x 68m pitch centered inside 115m x 78m GrassMaster turf apron (North-South)
    create_textured_quad(
        "Pitch_Surface",
        [(-39.0, -57.5, 0.0), (39.0, -57.5, 0.0), (39.0, 57.5, 0.0), (-39.0, 57.5, 0.0)],
        MATS["Pitch_Turf"],
        col,
        uvs=[(0, 0), (1, 0), (1, 1), (0, 1)],
    )

    # Dark perimeter technical track framing the turf cleanly out to the elliptical lower wall
    bm_tr = bmesh.new()
    n_t = 72
    for j in range(n_t):
        a0, a1 = (j / n_t) * math.tau, ((j + 1) / n_t) * math.tau
        xi0, yi0 = oval_pt(a0, 38.0, 56.5, 4.0)
        xi1, yi1 = oval_pt(a1, 38.0, 56.5, 4.0)
        xo0, yo0 = oval_pt(a0, 44.0, 62.5, 3.5)
        xo1, yo1 = oval_pt(a1, 44.0, 62.5, 3.5)
        v0 = bm_tr.verts.new((xi0, yi0, -0.05))
        v1 = bm_tr.verts.new((xi1, yi1, -0.05))
        v2 = bm_tr.verts.new((xo1, yo1, -0.05))
        v3 = bm_tr.verts.new((xo0, yo0, -0.05))
        bm_tr.faces.new([v0, v1, v2, v3])
    finalize_bm("Pitch_Perimeter_Track", bm_tr, MATS["Concrete_Dark"], col)

    # Goals at North Bank (+Y = +52.5) and Clock End (-Y = -52.5)
    for label, sgn in [("NorthBank_Goal", 1), ("ClockEnd_Goal", -1)]:
        gy = sgn * 52.5
        by = gy + sgn * 2.2
        hw, h, rp = 3.66, 2.44, 0.065

        bm_f = bmesh.new()
        add_tube_to_bm(bm_f, (-hw, gy, 0), (-hw, gy, h), rp, 12)
        add_tube_to_bm(bm_f, (hw, gy, 0), (hw, gy, h), rp, 12)
        add_tube_to_bm(bm_f, (-hw, gy, h), (hw, gy, h), rp, 12)
        add_tube_to_bm(bm_f, (-hw, gy, h), (-hw, by, h * 0.88), 0.035, 8)
        add_tube_to_bm(bm_f, (hw, gy, h), (hw, by, h * 0.88), 0.035, 8)
        add_tube_to_bm(bm_f, (-hw, by, h * 0.88), (-hw, by, 0.04), 0.035, 8)
        add_tube_to_bm(bm_f, (hw, by, h * 0.88), (hw, by, 0.04), 0.035, 8)
        add_tube_to_bm(bm_f, (-hw, by, 0.04), (hw, by, 0.04), 0.035, 8)
        add_tube_to_bm(bm_f, (-hw, gy, 0.04), (-hw, by, 0.04), 0.035, 8)
        add_tube_to_bm(bm_f, (hw, gy, 0.04), (hw, by, 0.04), 0.035, 8)
        finalize_bm(f"{label}_Frame", bm_f, MATS["Goal_White"], col, smooth=True)

        bm_n = bmesh.new()
        v_fl_b = bm_n.verts.new((-hw, gy, 0.05))
        v_fr_b = bm_n.verts.new((hw, gy, 0.05))
        v_fl_t = bm_n.verts.new((-hw, gy, h))
        v_fr_t = bm_n.verts.new((hw, gy, h))
        v_bl_b = bm_n.verts.new((-hw, by, 0.05))
        v_br_b = bm_n.verts.new((hw, by, 0.05))
        v_bl_t = bm_n.verts.new((-hw, by, h * 0.88))
        v_br_t = bm_n.verts.new((hw, by, h * 0.88))
        bm_n.faces.new([v_fl_t, v_fr_t, v_br_t, v_bl_t])
        bm_n.faces.new([v_bl_b, v_br_b, v_br_t, v_bl_t])
        bm_n.faces.new([v_fl_b, v_bl_b, v_bl_t, v_fl_t])
        bm_n.faces.new([v_fr_b, v_fr_t, v_br_t, v_br_b])
        finalize_bm(f"{label}_Net", bm_n, MATS["Goal_Net"], col)

    # Corner flags (Arsenal red!)
    for sx in (-1, 1):
        for sy in (-1, 1):
            fx, fy = sx * 34.0, sy * 52.5
            create_tube(f"CornerFlag_Pole_{sx}_{sy}", (fx, fy, 0), (fx, fy, 1.55), 0.025, MATS["Goal_White"], col, 8)
            create_box(f"CornerFlag_Cloth_{sx}_{sy}", (fx - sx * 0.22, fy, 1.38), (0.42, 0.02, 0.28), MATS["Arsenal_Red"], col)

    # Continuous elliptical glowing Arsenal LED perimeter boards around the pitch!
    build_oval_ring_band(
        "LED_Perimeter_Ring",
        rx_in=39.6, ry_in=58.2,
        rx_out=40.0, ry_out=58.6,
        p_in=3.8, p_out=3.8,
        z_bot_fn=lambda a: 0.0,
        z_top_fn=lambda a: 1.05,
        n_seg=72,
        mat=MATS["LED_Perimeter"],
        col=col,
        u_repeat=12.0,
        face_inward=True,
    )

    # West Stand Touchline Home & Away Dugouts + Iconic Red Arched 'Emirates' Players' Tunnel Canopy (pitch_2024.jpg foreground!)
    for tag, dy in [("Dugout_Home", 11.5), ("Dugout_Away", -11.5)]:
        create_box(f"{tag}_Base", (-38.2, dy, 0.45), (2.2, 9.6, 0.9), MATS["Arsenal_Dark"], col)
        create_box(f"{tag}_Seats", (-38.4, dy, 0.95), (1.0, 8.6, 0.8), MATS["Arsenal_Red"], col)
        create_box(f"{tag}_Canopy", (-38.2, dy, 2.05), (2.3, 9.8, 0.14), MATS["Dugout_Glass"], col)

    # Iconic Red Retractable Arched Players' Tunnel Canopy protruding from West Stand centerline (X = -41..-36.5, Y = 0)
    bm_tun = bmesh.new()
    uv_t = bm_tun.loops.layers.uv.new("UVMap")
    n_arch = 12
    x_t0, x_t1 = -42.5, -36.5
    w_tun, h_tun = 2.4, 2.65
    for k in range(n_arch):
        a0 = math.pi * (k / n_arch)
        a1 = math.pi * ((k + 1) / n_arch)
        y0, z0 = w_tun * math.cos(a0), 0.2 + h_tun * math.sin(a0)
        y1, z1 = w_tun * math.cos(a1), 0.2 + h_tun * math.sin(a1)
        v0 = bm_tun.verts.new((x_t0, y0, z0))
        v1 = bm_tun.verts.new((x_t1, y0, z0))
        v2 = bm_tun.verts.new((x_t1, y1, z1))
        v3 = bm_tun.verts.new((x_t0, y1, z1))
        f = bm_tun.faces.new([v0, v1, v2, v3])
        v_uv0, v_uv1 = k / n_arch, (k + 1) / n_arch
        for lp, uv in zip(f.loops, [(0, v_uv0), (1, v_uv0), (1, v_uv1), (0, v_uv1)]):
            lp[uv_t].uv = uv
    bmesh.ops.solidify(bm_tun, geom=list(bm_tun.faces), thickness=0.14)
    finalize_bm("West_Players_Tunnel_Canopy", bm_tun, MATS["Tunnel_Canopy"], col, smooth=True)


# ---------------------------------------------------------------------------
# 2. Continuous 360-Degree Elliptical Bowl (Lower, Club Level, Exec Boxes, Contoured Upper)
# ---------------------------------------------------------------------------

def upper_tier_top_z(theta: float) -> float:
    """Emirates Stadium's signature contoured upper tier: highest along sides/ends, dipping gracefully at the 4 corners!"""
    return 35.6 - 4.4 * (math.sin(2.0 * theta) ** 2)


def build_oval_stepped_tier(
    name: str,
    rx_in: float,
    ry_in: float,
    rx_out: float,
    ry_out: float,
    p_in: float,
    p_out: float,
    z_front: float,
    z_back_fn,
    n_steps: int,
    n_arc: int,
    mat_default,
    mat_concrete,
    col,
    soffit_drop: float = 1.4,
    east_cannon_mat=None,
):
    """
    Builds a smooth continuous 360-degree stepped oval seating tier.
    If east_cannon_mat is provided, assigns material_index=2 across the East Stand straight section
    (theta in [-26 deg, +26 deg]) with clean 0..1 UVs so the giant white Arsenal Cannon displays crisply!
    """
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")

    rings = []
    for j in range(n_arc):
        th = (j / n_arc) * math.tau
        zb_top = z_back_fn(th)
        xi, yi = oval_pt(th, rx_in, ry_in, p_in)
        xo, yo = oval_pt(th, rx_out, ry_out, p_out)

        ring = [
            bm.verts.new((xi, yi, z_front - soffit_drop)),
            bm.verts.new((xi, yi, z_front)),
        ]
        for i in range(n_steps):
            t1 = (i + 1) / n_steps
            z_a = z_front + (i / n_steps) * (zb_top - z_front)
            z_b = z_front + t1 * (zb_top - z_front)
            rx_k = rx_in + t1 * (rx_out - rx_in)
            ry_k = ry_in + t1 * (ry_out - ry_in)
            p_k = p_in + t1 * (p_out - p_in)
            xk, yk = oval_pt(th, rx_k, ry_k, p_k)
            ring.append(bm.verts.new((xk, yk, z_a)))
            ring.append(bm.verts.new((xk, yk, z_b)))
        ring.append(bm.verts.new((xo, yo, zb_top - soffit_drop * 1.4)))
        rings.append(ring)

    n_prof = len(rings[0])
    # East Stand Cannon angular span: theta in [-0.46 rad, +0.46 rad] (~+/- 26 deg around +X)
    cannon_half = 0.46

    def wrap_angle(a):
        return (a + math.pi) % math.tau - math.pi

    for j in range(n_arc):
        jn = (j + 1) % n_arc
        th0 = (j / n_arc) * math.tau
        th1 = ((j + 1) / n_arc) * math.tau
        th_mid = wrap_angle(0.5 * (th0 + th1))

        is_cannon = (east_cannon_mat is not None) and (abs(th_mid) < cannon_half)
        if is_cannon:
            # Looking from West Stand (-X) toward East Stand (+X):
            # Left is +Y (+cannon_half -> u=0), Right is -Y (-cannon_half -> u=1)!
            a0_w = wrap_angle(th0)
            a1_w = wrap_angle(th1)
            u0 = (cannon_half - a0_w) / (2.0 * cannon_half)
            u1 = (cannon_half - a1_w) / (2.0 * cannon_half)
            # Clamp cleanly to [0, 1] at boundaries
            u0 = max(0.0, min(1.0, u0))
            u1 = max(0.0, min(1.0, u1))
        else:
            u0 = (j / n_arc) * 14.0
            u1 = ((j + 1) / n_arc) * 14.0

        rA, rB = rings[j], rings[jn]
        for k in range(n_prof):
            kn = (k + 1) % n_prof
            f = bm.faces.new([rA[k], rB[k], rB[kn], rA[kn]])
            if 1 <= k < n_prof - 2:
                f.material_index = 2 if is_cannon else 0
                v0 = (k - 1) / (n_prof - 3)
                v1 = k / (n_prof - 3)
                for lp, uv in zip(f.loops, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]):
                    lp[uv_layer].uv = uv
            else:
                f.material_index = 1

    mats = [mat_default, mat_concrete]
    if east_cannon_mat is not None:
        mats.append(east_cannon_mat)
    return finalize_bm(name, bm, mats, col, smooth=False, recalc_normals=True)


def build_seating_bowl():
    col = get_collection("02_Seating_Bowl")
    n_arc = 72

    # --- Tier 1: Lower Tier (with giant white Arsenal Cannon mosaic on East Stand!) ---
    build_oval_stepped_tier(
        "Bowl_Tier1_Lower",
        rx_in=41.8, ry_in=60.5,
        rx_out=63.2, ry_out=81.8,
        p_in=3.5, p_out=3.0,
        z_front=1.15,
        z_back_fn=lambda a: 10.6,
        n_steps=18,
        n_arc=n_arc,
        mat_default=MATS["Seats_Arsenal_Red"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.4,
        east_cannon_mat=MATS["Seats_East_Cannon"],
    )
    # Crisp red pitch-side retaining wall behind LED ring
    build_oval_ring_band(
        "Bowl_PitchWall",
        rx_in=41.5, ry_in=60.2, rx_out=42.0, ry_out=60.7,
        p_in=3.5, p_out=3.5,
        z_bot_fn=lambda a: 0.0, z_top_fn=lambda a: 1.25,
        n_seg=n_arc, mat=MATS["Arsenal_Red"], col=col,
    )

    # --- Tier 2: Iconic Club Level Middle Tier + White/Red Ribbons + Smoked Exec Boxes ---
    build_oval_stepped_tier(
        "Bowl_Tier2_ClubLevel",
        rx_in=60.4, ry_in=79.0,
        rx_out=71.8, ry_out=90.2,
        p_in=2.9, p_out=2.65,
        z_front=12.6,
        z_back_fn=lambda a: 17.8,
        n_steps=9,
        n_arc=n_arc,
        mat_default=MATS["Seats_Arsenal_Red"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.4,
    )
    # Crisp white "Emirates FLY BETTER • Arsenal.com" Club Level front fascia (pitch_2024.jpg!)
    build_oval_ring_band(
        "ClubLevel_LowerFascia",
        rx_in=60.15, ry_in=78.75, rx_out=60.55, ry_out=79.15,
        p_in=2.9, p_out=2.9,
        z_bot_fn=lambda a: 11.2, z_top_fn=lambda a: 12.75,
        n_seg=n_arc, mat=MATS["Club_Fascia_Lower"], col=col,
        u_repeat=10.0, face_inward=True,
    )
    # Continuous Smoked-Glass Executive Box Hospitality Ring between Club Level & Upper Tier!
    build_oval_ring_band(
        "Bowl_Executive_Boxes",
        rx_in=71.8, ry_in=90.2, rx_out=72.4, ry_out=90.8,
        p_in=2.65, p_out=2.65,
        z_bot_fn=lambda a: 17.8, z_top_fn=lambda a: 20.9,
        n_seg=n_arc, mat=MATS["Glass_Exec_Box"], col=col,
        u_repeat=12.0, face_inward=True,
    )

    # --- Tier 3: Towering Contoured Upper Tier (dips gracefully in the 4 corners!) ---
    build_oval_stepped_tier(
        "Bowl_Tier3_Upper",
        rx_in=66.5, ry_in=85.0,
        rx_out=89.6, ry_out=108.0,
        p_in=2.7, p_out=2.25,
        z_front=22.0,
        z_back_fn=upper_tier_top_z,
        n_steps=18,
        n_arc=n_arc,
        mat_default=MATS["Seats_Arsenal_Red"],
        mat_concrete=MATS["Concrete_Dark"],
        col=col,
        soffit_drop=1.4,
    )
    # Iconic Red & Gold Trophy-Years Heritage Fascia under Upper Tier (pitch_2024.jpg!)
    build_oval_ring_band(
        "UpperTier_HeritageFascia",
        rx_in=66.25, ry_in=84.75, rx_out=66.65, ry_out=85.15,
        p_in=2.7, p_out=2.7,
        z_bot_fn=lambda a: 20.55, z_top_fn=lambda a: 22.15,
        n_seg=n_arc, mat=MATS["Club_Fascia_Upper"], col=col,
        u_repeat=9.0, face_inward=True,
    )


# ---------------------------------------------------------------------------
# 3. Signature Populous Elliptical Roof, 4 Primary '#' Arch Trusses & Clock End Clock
# ---------------------------------------------------------------------------

def build_roof_and_trusses():
    col = get_collection("03_Roof_And_Trusses")
    n_arc = 72

    # --- 3A. Smooth Inward-Canted Metallic Elliptical Roof Shell + Polycarbonate Sunlight Ring ---
    bm_poly = bmesh.new()
    bm_deck_top = bmesh.new()
    bm_deck_bot = bmesh.new()
    bm_rim = bmesh.new()

    # Radial stations from inner drip edge -> polycarbonate split -> crown -> rounded outer metallic overhang
    stations = [
        # (rx, ry, p, z_top, z_bot)
        (43.0, 62.0, 3.40, 36.2, 36.05),   # 0: Inner leading edge (lowest — canted inward!)
        (54.5, 73.5, 3.00, 37.5, 37.35),   # 1: Polycarbonate / Metal seam
        (72.0, 91.0, 2.55, 39.2, 38.55),   # 2: Mid metallic deck
        (91.0, 109.5, 2.22, 40.3, 39.25),  # 3: Outer structural crown above core columns
        (100.8, 119.2, 2.15, 39.7, 39.15), # 4: Sweeping overhanging outer eaves (roof_detail.jpg!)
    ]

    ring_top = [[] for _ in stations]
    ring_bot = [[] for _ in stations]
    for j in range(n_arc):
        th = (j / n_arc) * math.tau
        for si, (rx, ry, p, zt, zb) in enumerate(stations):
            x, y = oval_pt(th, rx, ry, p)
            if si == 0:
                ring_top[si].append(bm_poly.verts.new((x, y, zt)))
                ring_bot[si].append(bm_poly.verts.new((x, y, zb)))
            elif si == 1:
                ring_top[si].append(bm_poly.verts.new((x, y, zt)))
                ring_bot[si].append(bm_poly.verts.new((x, y, zb)))
            # Create vertices in metal meshes for stations 1..4
        # Build metal station verts separately
    # Clean separate ring builders for polycarbonate (0->1) and metallic shell (1->4)
    poly_t, poly_b = [[], []], [[], []]
    bm_poly.clear()
    for j in range(n_arc):
        th = (j / n_arc) * math.tau
        for k in range(2):
            rx, ry, p, zt, zb = stations[k]
            x, y = oval_pt(th, rx, ry, p)
            poly_t[k].append(bm_poly.verts.new((x, y, zt)))
            poly_b[k].append(bm_poly.verts.new((x, y, zb)))
    for j in range(n_arc):
        jn = (j + 1) % n_arc
        bm_poly.faces.new([poly_t[0][j], poly_t[1][j], poly_t[1][jn], poly_t[0][jn]])
        bm_poly.faces.new([poly_b[0][jn], poly_b[1][jn], poly_b[1][j], poly_b[0][j]])
        bm_poly.faces.new([poly_b[0][j], poly_t[0][j], poly_t[0][jn], poly_b[0][jn]])
    finalize_bm("Roof_Inner_Polycarbonate", bm_poly, MATS["Roof_Polycarb"], col, smooth=True)

    # Upper champagne-silver roof surface & smooth metallic underside soffit (roof_detail.jpg!)
    mt_rings = [[] for _ in range(4)]
    mb_rings = [[] for _ in range(4)]
    for j in range(n_arc):
        th = (j / n_arc) * math.tau
        for k in range(4):
            rx, ry, p, zt, zb = stations[k + 1]
            x, y = oval_pt(th, rx, ry, p)
            mt_rings[k].append(bm_deck_top.verts.new((x, y, zt)))
            mb_rings[k].append(bm_deck_bot.verts.new((x, y, zb)))
    for j in range(n_arc):
        jn = (j + 1) % n_arc
        for k in range(3):
            bm_deck_top.faces.new([mt_rings[k][j], mt_rings[k + 1][j], mt_rings[k + 1][jn], mt_rings[k][jn]])
            bm_deck_bot.faces.new([mb_rings[k][jn], mb_rings[k + 1][jn], mb_rings[k + 1][j], mb_rings[k][j]])
        # Crisp curved silver fascia rim connecting top & bottom at outer eaves (station 4)
        rx, ry, p, zt, zb = stations[4]
        x0, y0 = oval_pt((j / n_arc) * math.tau, rx, ry, p)
        x1, y1 = oval_pt(((j + 1) / n_arc) * math.tau, rx, ry, p)
        add_tube_to_bm(bm_rim, (x0, y0, 0.5 * (zt + zb)), (x1, y1, 0.5 * (zt + zb)), 0.42, 8)
        # Inner white leading-edge gutter ring
        rx0, ry0, p0, zt0, zb0 = stations[0]
        ix0, iy0 = oval_pt((j / n_arc) * math.tau, rx0, ry0, p0)
        ix1, iy1 = oval_pt(((j + 1) / n_arc) * math.tau, rx0, ry0, p0)
        add_tube_to_bm(bm_rim, (ix0, iy0, zb0 - 0.15), (ix1, iy1, zb0 - 0.15), 0.34, 8)

    finalize_bm("Roof_Metallic_TopDeck", bm_deck_top, MATS["Roof_Champagne_Metal"], col, smooth=True)
    finalize_bm("Roof_Metallic_Soffit", bm_deck_bot, MATS["Roof_Underside_Metal"], col, smooth=True)
    finalize_bm("Roof_Elliptical_EdgeTrim", bm_rim, MATS["Steel_White"], col, smooth=True)

    # --- 3B. THE 4 MASSIVE WHITE TUBULAR PRIMARY ARCH TRUSSES ('#' FRAME — aerial_drone.jpg & pitch_2024.jpg!) ---
    bm_truss = bmesh.new()

    # 2 Giant North-South Longitudinal Primary Arch Trusses at X = +/- 46.0m (spanning Y = -102..+102m!)
    for sgn_x in (-1.0, 1.0):
        xc = sgn_x * 46.0
        n_bays = 16
        y_min, y_max = -102.0, 102.0
        half_w = 2.4

        def ns_top_z(y):
            u = y / 102.0
            return 48.8 - 7.8 * (u * u)

        def ns_bot_z(y):
            u = y / 102.0
            return 37.8 + 2.2 * (u * u)

        pts_top, pts_bl, pts_br = [], [], []
        for i in range(n_bays + 1):
            y = y_min + (y_max - y_min) * (i / n_bays)
            pts_top.append(Vector((xc, y, ns_top_z(y))))
            pts_bl.append(Vector((xc - half_w, y, ns_bot_z(y))))
            pts_br.append(Vector((xc + half_w, y, ns_bot_z(y))))

        for i in range(n_bays):
            # Massive white primary tubular chords!
            add_tube_to_bm(bm_truss, pts_top[i], pts_top[i + 1], 0.56, 10)
            add_tube_to_bm(bm_truss, pts_bl[i], pts_bl[i + 1], 0.42, 8)
            add_tube_to_bm(bm_truss, pts_br[i], pts_br[i + 1], 0.42, 8)
            # Bottom cross-ties
            add_tube_to_bm(bm_truss, pts_bl[i], pts_br[i], 0.24, 6)
            # Bold Warren triangular V-webbing (pitch_2024.jpg!)
            if i % 2 == 0:
                add_tube_to_bm(bm_truss, pts_bl[i], pts_top[i + 1], 0.28, 8)
                add_tube_to_bm(bm_truss, pts_br[i], pts_top[i + 1], 0.28, 8)
            else:
                add_tube_to_bm(bm_truss, pts_top[i], pts_bl[i + 1], 0.28, 8)
                add_tube_to_bm(bm_truss, pts_top[i], pts_br[i + 1], 0.28, 8)
        add_tube_to_bm(bm_truss, pts_bl[-1], pts_br[-1], 0.24, 6)

    # 2 Giant East-West Transverse Primary Arch Trusses at Y = +/- 65.0m (spanning X = -86..+86m!)
    for sgn_y in (-1.0, 1.0):
        yc = sgn_y * 65.0
        n_bays = 12
        x_min, x_max = -86.0, 86.0
        half_w = 2.2

        def ew_top_z(x):
            u = x / 86.0
            return 47.4 - 6.6 * (u * u)

        def ew_bot_z(x):
            u = x / 86.0
            return 37.6 + 2.2 * (u * u)

        pts_top, pts_bl, pts_br = [], [], []
        for i in range(n_bays + 1):
            x = x_min + (x_max - x_min) * (i / n_bays)
            pts_top.append(Vector((x, yc, ew_top_z(x))))
            pts_bl.append(Vector((x, yc - half_w, ew_bot_z(x))))
            pts_br.append(Vector((x, yc + half_w, ew_bot_z(x))))

        for i in range(n_bays):
            add_tube_to_bm(bm_truss, pts_top[i], pts_top[i + 1], 0.52, 10)
            add_tube_to_bm(bm_truss, pts_bl[i], pts_bl[i + 1], 0.38, 8)
            add_tube_to_bm(bm_truss, pts_br[i], pts_br[i + 1], 0.38, 8)
            add_tube_to_bm(bm_truss, pts_bl[i], pts_br[i], 0.22, 6)
            if i % 2 == 0:
                add_tube_to_bm(bm_truss, pts_bl[i], pts_top[i + 1], 0.26, 8)
                add_tube_to_bm(bm_truss, pts_br[i], pts_top[i + 1], 0.26, 8)
            else:
                add_tube_to_bm(bm_truss, pts_top[i], pts_bl[i + 1], 0.26, 8)
                add_tube_to_bm(bm_truss, pts_top[i], pts_br[i + 1], 0.26, 8)
        add_tube_to_bm(bm_truss, pts_bl[-1], pts_br[-1], 0.22, 6)

    # --- 3C. 28 Radial White Secondary Cantilever Trusses fanning out over the metallic shell (aerial_2020.jpg!) ---
    n_rad = 28
    for r_idx in range(n_rad):
        th = (r_idx / n_rad) * math.tau
        p_in_v = Vector((*oval_pt(th, 45.0, 64.0, 3.3), 37.2))
        p_mid_v = Vector((*oval_pt(th, 73.0, 92.0, 2.5), 40.0))
        p_out_v = Vector((*oval_pt(th, 99.5, 118.0, 2.15), 40.0))
        # Tapered upper chord + lower chord + web struts
        t0 = p_in_v + Vector((0, 0, 2.2))
        t1 = p_mid_v + Vector((0, 0, 3.2))
        t2 = p_out_v + Vector((0, 0, 0.7))
        add_tube_to_bm(bm_truss, p_in_v, p_mid_v, 0.22, 6)
        add_tube_to_bm(bm_truss, p_mid_v, p_out_v, 0.22, 6)
        add_tube_to_bm(bm_truss, t0, t1, 0.24, 6)
        add_tube_to_bm(bm_truss, t1, t2, 0.22, 6)
        add_tube_to_bm(bm_truss, p_in_v, t0, 0.14, 6)
        add_tube_to_bm(bm_truss, p_mid_v, t1, 0.16, 6)
        add_tube_to_bm(bm_truss, p_in_v, t1, 0.14, 6)
        add_tube_to_bm(bm_truss, p_out_v, t1, 0.14, 6)

    # Concentric exterior white tubular roof ring connecting secondary trusses (aerial_drone.jpg!)
    for j in range(n_arc):
        a0, a1 = (j / n_arc) * math.tau, ((j + 1) / n_arc) * math.tau
        for rx, ry, p, zz in [(73.0, 92.0, 2.5, 42.8), (93.0, 111.5, 2.2, 41.2)]:
            add_tube_to_bm(bm_truss, (*oval_pt(a0, rx, ry, p), zz), (*oval_pt(a1, rx, ry, p), zz), 0.18, 6)

    finalize_bm("Roof_White_SpaceTrusses", bm_truss, MATS["Steel_White"], col, smooth=True)

    # --- 3D. Continuous Emissive Floodlight Ring tucked along inner roof lip (clock_end.jpg!) ---
    bm_fl = bmesh.new()
    for j in range(56):
        th = (j / 56.0) * math.tau
        x, y = oval_pt(th, 43.8, 62.8, 3.35)
        rot_z = math.atan2(-y, -x)
        add_box_to_bm(bm_fl, (x, y, 35.55), (0.45, 2.2, 0.55), (0.0, 0.35, rot_z))
    finalize_bm("Roof_Floodlight_Ring", bm_fl, MATS["Floodlight_Emissive"], col)

    # --- 3E. Iconic Circular Arsenal Clock mounted on the Clock End (-Y) roof truss (clock_end.jpg & pitch_2024.jpg!) ---
    # Positioned at (0, -61.8, 38.4), facing +Y into the bowl!
    create_box("ClockEnd_Clock_Mount", (0.0, -62.5, 38.6), (1.0, 1.4, 1.2), MATS["Steel_Charcoal"], col)
    r_clk = 2.6
    create_textured_quad(
        "ClockEnd_Arsenal_Clock",
        [
            (r_clk, -61.65, 38.6 - r_clk),
            (-r_clk, -61.65, 38.6 - r_clk),
            (-r_clk, -61.65, 38.6 + r_clk),
            (r_clk, -61.65, 38.6 + r_clk),
        ],
        MATS["Clock_End_Dial"],
        col,
    )

    # --- 3F. Giant Hanging HD Corner Scoreboards (NW & SE corners beneath dipped roof corners — pitch_2024.jpg!) ---
    build_corner_scoreboard("Scoreboard_SE", center=(52.0, -68.0, 32.8), target=(0.0, 0.0, 10.0), col=col)
    build_corner_scoreboard("Scoreboard_NW", center=(-52.0, 68.0, 32.8), target=(0.0, 0.0, 10.0), col=col)


def build_corner_scoreboard(name: str, center, target, col):
    c, t = Vector(center), Vector(target)
    fwd = t - c
    fwd.z = 0.0
    fwd.normalize()
    right_screen = Vector((0.0, 0.0, 1.0)).cross(fwd).normalized()
    up = Vector((0.0, 0.0, 1.0))

    w, h, d = 14.5, 6.8, 1.0
    rot_z = math.atan2(fwd.y, fwd.x) + math.pi * 0.5
    create_box(f"{name}_Housing", c, (w, d, h), MATS["Steel_Dark"], col, rot_z=rot_z)
    # Hanger struts up to roof
    for sgn in (-1, 1):
        hp = c + right_screen * (sgn * w * 0.35)
        create_tube(f"{name}_Hanger_{sgn}", (hp.x, hp.y, c.z + h * 0.5), (hp.x, hp.y, 38.2), 0.16, MATS["Steel_Dark"], col, 6)

    p_face = c + fwd * (d * 0.56)
    hw, hh = w * 0.47, h * 0.46
    corners = [
        p_face - right_screen * hw - up * hh,
        p_face + right_screen * hw - up * hh,
        p_face + right_screen * hw + up * hh,
        p_face - right_screen * hw + up * hh,
    ]
    create_textured_quad(f"{name}_LED", corners, MATS["Scoreboard_Screen"], col, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])


# ---------------------------------------------------------------------------
# 4. Monumental Exterior Drum: Curved Green Glass + 8 Core Blocks + Tripod Piers
# ---------------------------------------------------------------------------

def build_exterior_drum_and_cores():
    col = get_collection("04_Exterior_Drum_And_Cores")
    n_arc = 72

    # --- 4A. Continuous Curved Green-Tinted Glass Concourse Drum (Z = 1.5 .. 27.5m) ---
    build_oval_ring_band(
        "Exterior_Green_GlassDrum",
        rx_in=90.5, ry_in=109.0, rx_out=91.3, ry_out=109.8,
        p_in=2.22, p_out=2.22,
        z_bot_fn=lambda a: 1.5, z_top_fn=lambda a: 27.5,
        n_seg=n_arc, mat=MATS["Glass_Green_Concourse"], col=col,
    )
    # Crisp horizontal architectural white/silver floor slab bands & vertical mullions wrapping the glass drum (exterior_front.jpg!)
    bm_mull = bmesh.new()
    for j in range(n_arc):
        a0, a1 = (j / n_arc) * math.tau, ((j + 1) / n_arc) * math.tau
        x0, y0 = oval_pt(a0, 91.6, 110.1, 2.22)
        x1, y1 = oval_pt(a1, 91.6, 110.1, 2.22)
        # Vertical dark mullions
        add_tube_to_bm(bm_mull, (x0, y0, 1.5), (x0, y0, 39.2), 0.14, 6)
        # Prominent pale horizontal concourse slab ribbons (Z = 8.0, 14.5, 21.0, 27.5)
        for hz, rad in [(8.0, 0.34), (14.5, 0.34), (21.0, 0.36), (27.5, 0.40)]:
            add_tube_to_bm(bm_mull, (x0, y0, hz), (x1, y1, hz), rad, 6)
    finalize_bm("Exterior_Glass_MullionsAndSlabs", bm_mull, MATS["Steel_Silver"], col)

    # --- 4B. Shimmering Glazed Upper Sky-Drum (Z = 27.5 .. 39.2m — clock_end.jpg & exterior_front.jpg!) ---
    build_oval_ring_band(
        "Exterior_Upper_SkyDrum",
        rx_in=89.8, ry_in=108.3, rx_out=90.4, ry_out=108.9,
        p_in=2.22, p_out=2.22,
        z_bot_fn=lambda a: 27.5, z_top_fn=lambda a: 39.2,
        n_seg=n_arc, mat=MATS["Glass_Sky_Drum"], col=col,
    )

    # --- 4C. 8 Monumental Exterior Architectural Core Blocks + Red 'EMIRATES STADIUM' Headers + Giant White Tripod Piers! ---
    # Symmetrically placed around the oval (matching aerial_drone.jpg & exterior_front.jpg!)
    core_angles_deg = [22, 68, 112, 158, 202, 248, 292, 338]
    bm_tripods = bmesh.new()

    for idx, deg in enumerate(core_angles_deg):
        th = math.radians(deg)
        cx, cy = oval_pt(th, 92.6, 111.1, 2.22)
        n_out = oval_outward_normal(th, 92.6, 111.1, 2.22)
        # Tangent vector pointing to viewer's RIGHT when standing outside looking at the core:
        # Viewer looks along -n_out; Up is +Z -> Viewer's Right = (-n_out) x (+Z) = (-n_out.y, n_out.x, 0)!
        right_out = Vector((-n_out.y, n_out.x, 0.0)).normalized()
        up = Vector((0.0, 0.0, 1.0))

        core_w = 27.0
        core_d = 5.4
        rot_z = math.atan2(n_out.y, n_out.x) - math.pi * 0.5
        c_pos = Vector((cx, cy, 0.0)) + n_out * (core_d * 0.35)

        # Solid concrete architectural core drum body (Z = 1.5 .. 24.4m)
        create_box(f"Core_{idx+1}_Body", (c_pos.x, c_pos.y, 12.95), (core_w, core_d, 22.9), MATS["Concrete_Arch"], col, rot_z=rot_z)
        # Dark charcoal architectural horizontal-louvre header block (Z = 24.4 .. 28.6m — roof_detail.jpg!)
        create_box(f"Core_{idx+1}_HeaderBox", (c_pos.x, c_pos.y, 26.5), (core_w + 0.8, core_d + 0.6, 4.2), MATS["Steel_Charcoal"], col, rot_z=rot_z)

        # Outer facade quad carrying either the classic Concrete + Arsenal Crest Shield (exterior_front.jpg)
        # or the modern '1886' Heritage Mural (from_bridge_2024.jpg & henry_podium.jpg!)
        f_front = c_pos + n_out * (core_d * 0.52)
        hw = core_w * 0.49
        facade_mat = MATS["Core_Concrete_Crest"] if (idx % 2 == 0) else MATS["Core_Mural_1886"]
        create_textured_quad(
            f"Core_{idx+1}_FacadeArt",
            [
                f_front - right_out * hw + up * 2.0,
                f_front + right_out * hw + up * 2.0,
                f_front + right_out * hw + up * 24.2,
                f_front - right_out * hw + up * 24.2,
            ],
            facade_mat,
            col,
        )

        # Outer header sign quad carrying bold illuminated red 'EMIRATES STADIUM' block letters!
        h_front = c_pos + n_out * (core_d * 0.52 + 0.35)
        create_textured_quad(
            f"Core_{idx+1}_EmiratesSign",
            [
                h_front - right_out * (hw * 0.98) + up * 24.6,
                h_front + right_out * (hw * 0.98) + up * 24.6,
                h_front + right_out * (hw * 0.98) + up * 28.4,
                h_front - right_out * (hw * 0.98) + up * 28.4,
            ],
            MATS["Core_Header_Emirates"],
            col,
        )

        # Iconic Giant White V-Shaped Tubular Tripod Roof Support Pier rising out of core top into metallic roof (roof_detail.jpg!)
        p_apex = Vector((*oval_pt(th, 94.0, 112.5, 2.20), 39.8))
        p_leg1 = c_pos - right_out * 3.8 + n_out * 0.8 + up * 27.5
        p_leg2 = c_pos + right_out * 3.8 + n_out * 0.8 + up * 27.5
        p_leg3 = c_pos - n_out * 3.6 + up * 27.5
        add_tube_to_bm(bm_tripods, p_leg1, p_apex, 0.72, 12)
        add_tube_to_bm(bm_tripods, p_leg2, p_apex, 0.72, 12)
        add_tube_to_bm(bm_tripods, p_leg3, p_apex, 0.64, 10)

    finalize_bm("Exterior_White_TripodPiers", bm_tripods, MATS["Steel_White"], col, smooth=True)


# ---------------------------------------------------------------------------
# 5. Elevated Podium Plaza, Giant 3D 'ARSENAL' Letters, Henry Statue & Cannons
# ---------------------------------------------------------------------------

def build_3d_arsenal_letters(col):
    """
    Iconic giant sculptural 3D red concrete/steel 'ARSENAL' letters standing on the
    South-West / West podium plaza approach (famous Emirates Stadium fan photo spot!).
    """
    # Minimalist crisp 5x7 block-stroke definitions for A R S E N A L
    STROKES = {
        "A": [((0, 0), (0.45, 1)), ((1, 0), (0.55, 1)), ((0.2, 0.38), (0.8, 0.38))],
        "R": [((0, 0), (0, 1)), ((0, 1), (0.85, 1)), ((0.85, 1), (0.85, 0.52)), ((0, 0.52), (0.85, 0.52)), ((0.4, 0.52), (0.95, 0))],
        "S": [((0.95, 1), (0.05, 1)), ((0.05, 1), (0.05, 0.52)), ((0.05, 0.52), (0.95, 0.52)), ((0.95, 0.52), (0.95, 0)), ((0.95, 0), (0.05, 0))],
        "E": [((0, 0), (0, 1)), ((0, 1), (0.95, 1)), ((0, 0.52), (0.80, 0.52)), ((0, 0), (0.95, 0))],
        "N": [((0, 0), (0, 1)), ((0, 1), (0.95, 0)), ((0.95, 0), (0.95, 1))],
        "L": [((0, 1), (0, 0)), ((0, 0), (0.95, 0))],
    }

    # Place along South-West podium promenade facing SW (-X, -Y), right in front of Cam_Exterior_Hero!
    origin = Vector((-82.0, -98.0, 1.5))
    dir_right = Vector((0.74, -0.67, 0.0)).normalized()
    dir_fwd = Vector((-0.67, -0.74, 0.0)).normalized()
    rot_z = math.atan2(dir_right.y, dir_right.x)

    # Sleek pale concrete plinth slab beneath the giant red letters
    plinth_center = origin + dir_right * 10.5 + Vector((0, 0, 0.35))
    create_box("Arsenal_Letters_Plinth", plinth_center, (23.5, 2.2, 0.7), MATS["Concrete_Light"], col, rot_z=rot_z)

    bm_let = bmesh.new()
    letter_w, letter_h, step = 2.2, 2.75, 3.05
    for idx, ch in enumerate("ARSENAL"):
        base = origin + dir_right * (idx * step + 0.5) + Vector((0, 0, 0.72))
        for (u0, v0), (u1, v1) in STROKES[ch]:
            p0 = base + dir_right * (u0 * letter_w) + Vector((0, 0, v0 * letter_h))
            p1 = base + dir_right * (u1 * letter_w) + Vector((0, 0, v1 * letter_h))
            # Chunky sculptural rectangular stroke beam
            mid = (p0 + p1) * 0.5
            seg = p1 - p0
            L = seg.length + 0.32
            ang_in_plane = math.atan2(v1 * letter_h - v0 * letter_h, u1 * letter_w - u0 * letter_w)
            # Build oriented box along dir_right / Z plane
            ex = (dir_right * math.cos(ang_in_plane) + Vector((0, 0, math.sin(ang_in_plane)))).normalized()
            ez = dir_fwd.cross(ex).normalized()
            mat = Matrix((
                (ex.x * L, dir_fwd.x * 0.65, ez.x * 0.52, mid.x),
                (ex.y * L, dir_fwd.y * 0.65, ez.y * 0.52, mid.y),
                (ex.z * L, dir_fwd.z * 0.65, ez.z * 0.52, mid.z),
                (0.0, 0.0, 0.0, 1.0),
            ))
            bmesh.ops.create_cube(bm_let, size=1.0, matrix=mat)
    finalize_bm("Arsenal_3D_Sculptural_Letters", bm_let, MATS["Arsenal_Red_Glow"], col)


def build_bronze_cannon(name: str, pos, yaw_rad: float, col):
    """Sculpted cast-iron/bronze Arsenal podium cannon landmark."""
    bm = bmesh.new()
    p = Vector(pos)
    fwd = Vector((math.cos(yaw_rad), math.sin(yaw_rad), 0.0))
    right = Vector((-math.sin(yaw_rad), math.cos(yaw_rad), 0.0))
    up = Vector((0.0, 0.0, 1.0))

    # Barrel angled gently upward at 8 degrees
    b_start = p - fwd * 1.4 + up * 0.95
    b_end = p + fwd * 2.1 + up * 1.38
    add_tube_to_bm(bm, b_start, b_end, 0.24, 12)
    bmesh.ops.create_icosphere(bm, subdivisions=2, radius=0.22, matrix=Matrix.Translation(b_start - fwd * 0.18))
    # Twin carriage wheels
    for sgn in (-1.0, 1.0):
        wc = p + right * (sgn * 0.56) + up * 0.62
        add_tube_to_bm(bm, wc - right * 0.08, wc + right * 0.08, 0.58, 16)
    # Trail carriage resting on plinth
    add_tube_to_bm(bm, p + up * 0.85, p - fwd * 1.65 + up * 0.16, 0.14, 8)
    finalize_bm(name, bm, MATS["Cannon_Iron"], col, smooth=True)


def build_podium_and_landmarks():
    col = get_collection("05_Podium_And_Landmarks")

    # Sweeping Elevated Emirates Stadium Annular Oval Podium Deck (Z = 1.5m OUTSIDE stadium drum; leaves pitch at Z = 0.0m 100% open!)
    n_p = 64
    bm_pod = bmesh.new()
    in_top, out_top, out_bot = [], [], []
    for j in range(n_p):
        th = (j / n_p) * math.tau
        xi, yi = oval_pt(th, 88.5, 107.0, 2.22)
        xo, yo = oval_pt(th, 122.0, 144.0, 2.3)
        in_top.append(bm_pod.verts.new((xi, yi, 1.5)))
        out_top.append(bm_pod.verts.new((xo, yo, 1.5)))
        out_bot.append(bm_pod.verts.new((xo, yo, -4.5)))
    for j in range(n_p):
        jn = (j + 1) % n_p
        # Annular podium top deck & outer retaining wall down to street/railway level (-4.5m)
        bm_pod.faces.new([in_top[j], out_top[j], out_top[jn], in_top[jn]])
        bm_pod.faces.new([out_bot[j], out_bot[jn], out_top[jn], out_top[j]])
    finalize_bm("Emirates_Elevated_Podium", bm_pod, MATS["Podium_Paving"], col)

    # Podium perimeter safety parapet wall
    build_oval_ring_band(
        "Podium_Parapet_Rail",
        rx_in=121.4, ry_in=143.4, rx_out=122.0, ry_out=144.0,
        p_in=2.3, p_out=2.3,
        z_bot_fn=lambda a: 1.5, z_top_fn=lambda a: 2.6,
        n_seg=n_p, mat=MATS["Concrete_Light"], col=col,
    )

    # Iconic Giant 3D Red 'ARSENAL' Letters on SW Podium Promenade
    build_3d_arsenal_letters(col)

    # Iconic Thierry Henry Bronze Knee-Slide Statue + 'The Spirit of Highbury' Mural Wall (henry_podium.jpg!)
    hx, hy = -58.0, -118.0
    create_tube("Henry_Plinth", (hx, hy, 1.5), (hx, hy, 2.25), 1.8, MATS["Granite_Dark"], col, 20)
    bm_h = bmesh.new()
    add_tube_to_bm(bm_h, (hx - 0.3, hy - 0.15, 2.40), (hx + 0.1, hy - 0.15, 3.05), 0.14, 8)
    add_tube_to_bm(bm_h, (hx - 0.3, hy + 0.15, 2.40), (hx + 0.1, hy + 0.15, 3.05), 0.14, 8)
    add_tube_to_bm(bm_h, (hx + 0.1, hy, 3.00), (hx + 0.35, hy, 4.05), 0.26, 10)
    bmesh.ops.create_icosphere(bm_h, subdivisions=2, radius=0.22, matrix=Matrix.Translation((hx + 0.42, hy, 4.38)))
    add_tube_to_bm(bm_h, (hx + 0.30, hy - 0.28, 3.85), (hx + 0.05, hy - 0.62, 3.45), 0.10, 8)
    add_tube_to_bm(bm_h, (hx + 0.30, hy + 0.28, 3.85), (hx + 0.05, hy + 0.62, 3.45), 0.10, 8)
    finalize_bm("Statue_Thierry_Henry", bm_h, MATS["Statue_Bronze"], col, smooth=True)

    # 'The Spirit of Highbury' Brushed-Steel Tribute Wall angled cleanly toward SW promenade!
    sw_ang = math.radians(-38)
    sw_c = Vector((-44.0, -124.0, 3.8))
    create_box("Spirit_Of_Highbury_WallBox", sw_c, (20.0, 1.2, 4.6), MATS["Steel_Silver"], col, rot_z=sw_ang)
    sw_r = Vector((math.cos(sw_ang), math.sin(sw_ang), 0.0))
    sw_n = Vector((math.sin(sw_ang), -math.cos(sw_ang), 0.0))
    sw_p = sw_c + sw_n * 0.66
    create_textured_quad(
        "Spirit_Of_Highbury_Artwork",
        [
            sw_p - sw_r * 9.6 - Vector((0, 0, 2.1)),
            sw_p + sw_r * 9.6 - Vector((0, 0, 2.1)),
            sw_p + sw_r * 9.6 + Vector((0, 0, 2.1)),
            sw_p - sw_r * 9.6 + Vector((0, 0, 2.1)),
        ],
        MATS["Spirit_Highbury_Wall"],
        col,
    )

    # Historic Cast-Iron Cannons flanking the West/SW podium approach
    build_bronze_cannon("Podium_Cannon_SW", (-102.0, -76.0, 1.5), math.radians(-145), col)
    build_bronze_cannon("Podium_Cannon_NW", (-102.0, 76.0, 1.5), math.radians(145), col)

    # Iconic Emirates Twin-Arm Podium Lamp Posts (skipping spots directly blocking ARSENAL letters / Henry statue!)
    bm_lp = bmesh.new()
    for j in range(24):
        th = (j / 24.0) * math.tau
        lx, ly = oval_pt(th, 115.5, 137.0, 2.28)
        # Keep SW landmark sightlines clean
        if (-92.0 < lx < -42.0) and (-136.0 < ly < -92.0):
            continue
        add_tube_to_bm(bm_lp, (lx, ly, 1.5), (lx, ly, 7.6), 0.14, 6)
        n_o = oval_outward_normal(th, 115.5, 137.0, 2.28)
        t_v = Vector((-n_o.y, n_o.x, 0.0))
        add_tube_to_bm(bm_lp, (lx - t_v.x * 1.1, ly - t_v.y * 1.1, 7.4), (lx + t_v.x * 1.1, ly + t_v.y * 1.1, 7.4), 0.08, 6)
        add_box_to_bm(bm_lp, (lx - t_v.x * 1.1, ly - t_v.y * 1.1, 7.65), (0.65, 1.2, 0.14), (0, 0, th))
        add_box_to_bm(bm_lp, (lx + t_v.x * 1.1, ly + t_v.y * 1.1, 7.65), (0.65, 1.2, 0.14), (0, 0, th))
    finalize_bm("Podium_LampPosts", bm_lp, MATS["Steel_Silver"], col)


# ---------------------------------------------------------------------------
# 6. North London Site Context: Railway Cutting, Ken Friar & Danny Fiszman Bridges
# ---------------------------------------------------------------------------

def build_site_context():
    col = get_collection("06_Site_Context")

    # Wide distant Greater London horizon ground disc at street/rail level (Z = -4.6m)
    bm_hor = bmesh.new()
    bmesh.ops.create_circle(bm_hor, cap_ends=True, radius=1600.0, segments=48, matrix=Matrix.Translation((0, 0, -4.7)))
    finalize_bm("London_Horizon_Ground", bm_hor, MATS["Horizon_London"], col)

    # Surrounding Islington street apron
    create_box("Islington_Street_Base", (0.0, 0.0, -4.55), (420.0, 440.0, 0.2), MATS["Asphalt_Street"], col)

    # --- East Coast Main Line Railway Cutting running along East (+X = +128..+156m) side (aerial_drone.jpg!) ---
    create_box("Railway_Ballast", (142.0, 0.0, -4.40), (28.0, 420.0, 0.25), MATS["Ballast_Gravel"], col)
    bm_rails = bmesh.new()
    for rx in [134.0, 135.45, 139.5, 140.95, 145.0, 146.45, 150.5, 151.95]:
        add_box_to_bm(bm_rails, (rx, 0.0, -4.20), (0.14, 410.0, 0.18))
    finalize_bm("Railway_Steel_Rails", bm_rails, MATS["Rail_Steel"], col)

    bm_slp = bmesh.new()
    for sy in range(-200, 202, 2):
        for rcx in [134.72, 140.22, 145.72, 151.22]:
            add_box_to_bm(bm_slp, (rcx, sy, -4.30), (2.4, 0.28, 0.12))
    finalize_bm("Railway_Sleepers", bm_slp, MATS["Concrete_Dark"], col)

    # --- Iconic White Steel-Trussed Pedestrian Footbridges crossing the Railway (Ken Friar & Danny Fiszman Bridges — aerial_drone.jpg!) ---
    for bname, by_pos in [("Ken_Friar_Bridge_N", 62.0), ("Danny_Fiszman_Bridge_S", -62.0)]:
        bx0, bx1 = 114.0, 168.0
        bm_br = bmesh.new()
        create_box(f"{bname}_Deck", (0.5 * (bx0 + bx1), by_pos, 1.25), (bx1 - bx0, 10.5, 0.6), MATS["Concrete_Light"], col)
        # Signature white triangular pedestrian bridge side trusses!
        n_b = 8
        for sgn_y in (-1.0, 1.0):
            yy = by_pos + sgn_y * 5.2
            for k in range(n_b):
                x0 = bx0 + (bx1 - bx0) * (k / n_b)
                x1 = bx0 + (bx1 - bx0) * ((k + 1) / n_b)
                xm = 0.5 * (x0 + x1)
                add_tube_to_bm(bm_br, (x0, yy, 1.55), (x1, yy, 1.55), 0.20, 6)
                add_tube_to_bm(bm_br, (x0, yy, 4.4), (x1, yy, 4.4), 0.22, 6)
                add_tube_to_bm(bm_br, (x0, yy, 1.55), (xm, yy, 4.4), 0.14, 6)
                add_tube_to_bm(bm_br, (xm, yy, 4.4), (x1, yy, 1.55), 0.14, 6)
        finalize_bm(f"{bname}_WhiteTruss", bm_br, MATS["Steel_White"], col, smooth=True)

    # --- Signature Curved North London Apartment Drum Towers on South-West Edge (Queensland Road — aerial_drone.jpg left!) ---
    for idx, (ax, ay, ah) in enumerate([(-115.0, -158.0, 26.0), (-82.0, -168.0, 29.0), (-48.0, -174.0, 26.0)]):
        create_tube(f"Queensland_Tower_{idx+1}", (ax, ay, -4.5), (ax, ay, -4.5 + ah), 12.2, MATS["Apartment_Facade"], col, 20)
        # Architectural dark glass floor window rings wrapping each curved residential tower
        for flz in range(0, int(ah) - 2, 4):
            create_tube(f"Queensland_TowerWin_{idx+1}_{flz}", (ax, ay, -4.5 + flz + 1.4), (ax, ay, -4.5 + flz + 3.0), 12.45, MATS["Glass_Green_Concourse"], col, 20)
        create_tube(f"Queensland_TowerCrown_{idx+1}", (ax, ay, -4.5 + ah - 0.5), (ax, ay, -4.5 + ah + 1.8), 11.4, MATS["Apartment_BlueAccent"], col, 20)

    # --- Green Railway Embankment & Leafy North London Trees ---
    create_box("East_Green_Embankment", (174.0, 0.0, -3.4), (26.0, 410.0, 2.2), MATS["Grass_Embankment"], col)
    bm_trunks = bmesh.new()
    bm_canopy = bmesh.new()
    rng = random.Random(2006)
    tree_spots = []
    for ty in range(-185, 190, 14):
        tree_spots.append((168.0 + rng.uniform(-3.0, 5.0), ty + rng.uniform(-3.0, 3.0), -2.4))
        if abs(ty) > 135:
            tree_spots.append((-138.0 + rng.uniform(-8.0, 8.0), ty + rng.uniform(-4.0, 4.0), -4.5))
    for tx in range(-130, 130, 18):
        tree_spots.append((tx + rng.uniform(-4.0, 4.0), 165.0 + rng.uniform(-4.0, 6.0), -4.5))
    for tx, ty, z0 in tree_spots:
        h_tr = rng.uniform(5.0, 8.2)
        rad = rng.uniform(3.8, 6.0)
        add_tube_to_bm(bm_trunks, (tx, ty, z0), (tx, ty, z0 + h_tr), 0.34, 6)
        mat_c = Matrix.Translation((tx, ty, z0 + h_tr + rad * 0.55)) @ Matrix.Diagonal((rad, rad, rad * 0.85, 1.0))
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
    col = get_collection("07_Lighting_And_Cameras")
    scene = bpy.context.scene

    world = bpy.data.worlds.new("Emirates_World")
    scene.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")
    if twilight:
        # Deep North London Champions League / Premier League night sky (clock_end.jpg!)
        tex_coord = nt.nodes.new("ShaderNodeTexCoord")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.0
        ramp.color_ramp.elements[0].color = (0.048, 0.062, 0.145, 1.0)
        ramp.color_ramp.elements[1].position = 0.45
        ramp.color_ramp.elements[1].color = (0.008, 0.014, 0.042, 1.0)
        nt.links.new(tex_coord.outputs["Generated"], sep.inputs["Vector"])
        nt.links.new(sep.outputs["Z"], ramp.inputs["Fac"])
        nt.links.new(ramp.outputs["Color"], bg.inputs["Color"])
        bg.inputs["Strength"].default_value = 0.72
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
        sky.sun_rotation = math.radians(215.0)  # Crisp SW afternoon London sun illuminating East Cannon stand, SW 'ARSENAL' exterior & roof!
        bg.inputs["Strength"].default_value = 0.26
        nt.links.new(sky.outputs["Color"], bg.inputs["Color"])

    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

    # Stadium floodlight area rigs around the oval roof lip
    fl_power = 21000.0 if twilight else 13000.0
    for lx, rot_y in [(44.0, math.radians(48)), (-44.0, math.radians(-48))]:
        for ly in [-34.0, 0.0, 34.0]:
            ld = bpy.data.lights.new(f"FloodLight_{int(lx)}_{int(ly)}", type="AREA")
            ld.energy = fl_power
            ld.size = 3.0
            ld.size_y = 20.0
            ld.shape = "RECTANGLE"
            ld.color = (0.97, 0.98, 1.0)
            lo = bpy.data.objects.new(ld.name, ld)
            lo.location = (lx, ly, 34.5)
            lo.rotation_euler = Euler((0.0, rot_y, 0.0), "XYZ")
            link_obj(lo, col)

    for ly, rot_x in [(61.0, math.radians(-50)), (-61.0, math.radians(50))]:
        ld = bpy.data.lights.new(f"FloodLight_End_{int(ly)}", type="AREA")
        ld.energy = fl_power * 0.65
        ld.size = 24.0
        ld.size_y = 3.0
        ld.shape = "RECTANGLE"
        ld.color = (0.97, 0.98, 1.0)
        lo = bpy.data.objects.new(ld.name, ld)
        lo.location = (0.0, ly, 34.5)
        lo.rotation_euler = Euler((rot_x, 0.0, 0.0), "XYZ")
        link_obj(lo, col)

    # 5 Signature Reference Cameras:
    # 1. Aerial SE Hero (matches aerial_drone.jpg! Shows elliptical metallic roof, '#' white trusses, East cores, railway & bridges, and Queensland towers!)
    cam_hero = add_camera("Cam_Aerial_Hero_SE", loc=(202.0, -162.0, 124.0), target=(8.0, -4.0, 10.0), lens=27.0, col=col)
    # 2. Interior looking across pitch at East Stand White Cannon + Clock End Clock + soaring primary arch truss (matches pitch_2024.jpg!)
    add_camera("Cam_Interior_East_Cannon", loc=(-46.0, 14.0, 10.5), target=(46.0, -14.0, 14.0), lens=18.5, col=col)
    # 3. Interior looking straight at Clock End (-Y) showing the circular Highbury Clock, dipped corner sky-drum & SE scoreboard (matches clock_end.jpg!)
    add_camera("Cam_Interior_ClockEnd", loc=(-24.0, 48.0, 14.0), target=(6.0, -64.0, 18.0), lens=20.0, col=col)
    # 4. Exterior SW Podium Plaza Hero (standing ON the podium deck! Matches exterior_front.jpg & henry_podium.jpg!)
    add_camera("Cam_Exterior_Podium", loc=(-106.0, -132.0, 5.2), target=(-58.0, -82.0, 16.5), lens=22.0, col=col)
    # 5. Opposite Aerial NW showing North Bank, West Stand, sweeping metallic roof trusses & Ken Friar Bridge!
    add_camera("Cam_Aerial_NW", loc=(-180.0, 165.0, 118.0), target=(4.0, 0.0, 10.0), lens=28.0, col=col)

    scene.camera = cam_hero


def configure_render(samples: int = 36, res_x: int = 1280, res_y: int = 720, exposure: float = -1.15):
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
    build_seating_bowl()
    build_roof_and_trusses()
    build_exterior_drum_and_cores()
    build_podium_and_landmarks()
    build_site_context()
    setup_lighting_and_cameras(twilight=twilight)

    bpy.ops.file.pack_all()

    total_verts = sum(len(o.data.vertices) for o in bpy.data.objects if o.type == "MESH")
    total_polys = sum(len(o.data.polygons) for o in bpy.data.objects if o.type == "MESH")
    total_objs = len([o for o in bpy.data.objects if o.type == "MESH"])
    print(f"[Emirates Stadium] Built {total_objs} meshes | {total_verts:,} verts | {total_polys:,} polys")


def run_game_export(out_dir: str):
    """Export pitch-stripped, merged, yaw-normalized fsw.stadium.v1 bundle for the game runtime."""
    tools_root = os.path.dirname(BASE_DIR)
    if tools_root not in sys.path:
        sys.path.insert(0, tools_root)
    from export_game_bundle import SeatCollector, export_game_bundle

    seats = SeatCollector()
    # Emirates away fans sit in SE lower quadrant (Clock End -Y to East +X: theta in [275 deg, 345 deg]), cup overflow in Clock End Upper
    def away_se_lower(th: float, r: int, tier: int):
        deg = math.degrees(th) % 360.0
        return (275.0 <= deg <= 345.0, 250.0 <= deg < 275.0)

    def away_se_upper(th: float, r: int, tier: int):
        deg = math.degrees(th) % 360.0
        return (False, 255.0 <= deg <= 350.0)

    sec = 0
    sec = seats.add_oval_tier(
        rx_in=41.8, ry_in=60.5, rx_out=63.2, ry_out=81.8, p_in=3.5, p_out=3.0,
        z_front=1.15, z_back_fn=lambda a: 10.6, tier=0, n_sections=16, section_base=sec,
        oval_pt_fn=oval_pt, oval_normal_fn=oval_outward_normal,
        row_pitch=0.98, seat_pitch=0.74, away_fn=away_se_lower,
    )
    sec = seats.add_oval_tier(
        rx_in=60.4, ry_in=79.0, rx_out=71.8, ry_out=90.2, p_in=2.9, p_out=2.65,
        z_front=12.6, z_back_fn=lambda a: 17.8, tier=1, n_sections=16, section_base=sec,
        oval_pt_fn=oval_pt, oval_normal_fn=oval_outward_normal,
        row_pitch=1.02, seat_pitch=0.78,
    )
    sec = seats.add_oval_tier(
        rx_in=66.5, ry_in=85.0, rx_out=89.6, ry_out=108.0, p_in=2.7, p_out=2.25,
        z_front=22.0, z_back_fn=upper_tier_top_z, tier=2, n_sections=16, section_base=sec,
        oval_pt_fn=oval_pt, oval_normal_fn=oval_outward_normal,
        row_pitch=1.05, seat_pitch=0.80, away_fn=away_se_upper,
    )

    # Replace rounded showcase LED ring with corner-flag-safe superellipse perimeter ring for game mode
    old_led = bpy.data.objects.get("LED_Perimeter_Ring")
    if old_led:
        led_col = old_led.users_collection[0] if old_led.users_collection else bpy.context.scene.collection
        bpy.data.objects.remove(old_led, do_unlink=True)
        build_oval_ring_band(
            "LED_Perimeter_Ring",
            rx_in=38.8, ry_in=56.2,
            rx_out=39.2, ry_out=56.6,
            p_in=7.5, p_out=7.5,
            z_bot_fn=lambda a: 0.0,
            z_top_fn=lambda a: 1.05,
            n_seg=72,
            mat=MATS["LED_Perimeter"],
            col=led_col,
            u_repeat=12.0,
            face_inward=True,
        )

    config = {
        "slug": "emirates-stadium",
        "version": "1.0.0",
        "name": "Emirates Stadium",
        "aliases": ["Ashburton Grove", "Arsenal Stadium"],
        "source_ids": {"main_db": "stadium:emirates-stadium"},
        "author": "Football Touchlines",
        "license": "CC-BY-4.0",
        "yaw_deg": 90.0,
        "xy_scale": 1.07,
        "pitch": {"length": 105.0, "width": 68.0, "clearance_x": 6.5, "clearance_z": 6.0},
        "capacity": 60704,
        "strip_patterns": [
            "Pitch_Surface",
            "Pitch_Perimeter_Track",
            "*_Goal_*",
            "CornerFlag_*",
            "Dugout_*",
            "London_Horizon_Ground",
        ],
        "ground_slabs_under_pitch": [],
        "split_roof_meshes": [
            "Roof_Inner_Polycarbonate",
            "Roof_Metallic_TopDeck",
            "Roof_Metallic_Soffit",
            "Roof_Elliptical_EdgeTrim",
            "Roof_White_SpaceTrusses",
            "Roof_Floodlight_Ring",
        ],
        "split_roof_aspect": (62.0, 44.0),
        "hook_renames": {
            "Scoreboard_NW_LED": "Hook_Scoreboard_NW",
            "Scoreboard_SE_LED": "Hook_Scoreboard_SE",
            "LED_Perimeter_Ring": "Hook_LED_Ring",
        },
        "bucket_rules": [
            ("ClockEnd_Arsenal_Clock", "Cutaway_Right_Roof"),
            ("ClockEnd_Clock_Mount", "Cutaway_Right_Roof"),
            ("Islington_Street_Base", "Site_Exterior_Context"),
            ("Railway_*", "Site_Exterior_Context"),
            ("Ken_Friar_Bridge_*", "Site_Exterior_Context"),
            ("Danny_Fiszman_Bridge_*", "Site_Exterior_Context"),
            ("Queensland_Tower*", "Site_Exterior_Context"),
            ("East_Green_Embankment", "Site_Exterior_Context"),
            ("Site_Tree_*", "Site_Exterior_Context"),
            ("Podium_LampPosts", "Site_Exterior_Context"),
            ("Podium_Cannon_*", "Site_Exterior_Context"),
            ("Henry_Plinth", "Site_Exterior_Context"),
            ("Statue_Thierry_Henry", "Site_Exterior_Context"),
            ("Spirit_Of_Highbury_*", "Site_Exterior_Context"),
        ],
        "lod_low_drop_patterns": [
            "Exterior_Glass_MullionsAndSlabs",
            "Exterior_White_TripodPiers",
            "Emirates_Elevated_Podium",
            "Podium_Parapet_Rail",
            "Arsenal_*",
        ],
        "scoreboards_meta": [
            {"node": "Hook_Scoreboard_NW", "aspect": 2.0},
            {"node": "Hook_Scoreboard_SE", "aspect": 2.0},
        ],
        # The Club Estate has a street of its own, level with the podium. The stands cover the opening in it.
        "estate": {"street": 2.0, "well": [74.5, 56.0], "hide": ["Site_Exterior_Context", "Podium_Paving", "Concrete_Light"]},
        "led_boards_meta": [
            {"node": "Hook_LED_Ring", "repeat_x": 12.0},
        ],
        "emissive_night": [
            {"material": "Floodlight_Emissive", "day": 0.12, "night": 4.5},
            {"material": "Glass_Exec_Box", "day": 0.10, "night": 0.9},
            {"material": "Club_Fascia_Lower", "day": 0.25, "night": 0.85},
            {"material": "Club_Fascia_Upper", "day": 0.25, "night": 0.85},
            {"material": "Arsenal_Red_Glow", "day": 0.20, "night": 1.4},
        ],
        "no_shadow_cast": [
            "Roof_Polycarb",
            "Glass_Exec_Box",
            "Glass_Green_Concourse",
            "Glass_Sky_Drum",
            "Floodlight_Emissive",
            "Site_Exterior_Context",
        ],
        "floodlights_blender": [
            (-42.0, -36.0, 35.5),
            (-42.0, 36.0, 35.5),
            (42.0, -36.0, 35.5),
            (42.0, 36.0, 35.5),
        ],
        "cameras": {
            "stadium_pan": {
                "orbit_radius": 152.0,
                "height_y": 68.0,
                "target_y": 14.0,
                "start_angle_deg": 40.0,
                "sweep_deg": 34.0,
            },
            "crowd_home": {"pos": [0.0, 2.8, -24.0], "aim": [0.0, 7.5, -52.0]},
            "crowd_away": {"pos": [44.0, 2.8, -16.0], "aim": [64.0, 6.0, -36.0]},
        },
        "preview_source": os.path.join(RENDER_DIR, "01_aerial_hero_se.png"),
    }
    export_game_bundle(config, seats, out_dir)


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    do_render = "--render" in argv
    do_twilight = "--twilight" in argv
    do_game_export = "--game-export" in argv
    samples = 36
    if "--samples" in argv:
        samples = int(argv[argv.index("--samples") + 1])

    build_stadium(twilight=False)

    if do_game_export:
        out_dir = (
            argv[argv.index("--out") + 1]
            if "--out" in argv
            else os.path.abspath(os.path.join(BASE_DIR, "..", "..", "..", "assets", "stadiums", "emirates-stadium"))
        )
        run_game_export(out_dir)
        return

    blend_path = os.path.join(BASE_DIR, "emirates_stadium.blend")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    print(f"[Emirates Stadium] Saved Blender project: {blend_path}")

    glb_path = os.path.join(BASE_DIR, "emirates_stadium.glb")
    bpy.ops.export_scene.gltf(
        filepath=glb_path,
        export_format="GLB",
        export_materials="EXPORT",
        export_texcoords=True,
        export_normals=True,
        export_cameras=True,
        export_lights=False,
    )
    print(f"[Emirates Stadium] Exported glTF 2.0 GLB: {glb_path}")

    if do_render:
        configure_render(samples=samples, res_x=1280, res_y=720, exposure=-1.15)
        cameras = [
            ("Cam_Aerial_Hero_SE", "01_aerial_hero_se.png"),
            ("Cam_Interior_East_Cannon", "02_interior_east_cannon.png"),
            ("Cam_Interior_ClockEnd", "03_interior_clock_end.png"),
            ("Cam_Exterior_Podium", "04_exterior_podium.png"),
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
        configure_render(samples=samples, res_x=1280, res_y=720, exposure=-0.50)
        bpy.context.scene.camera = bpy.data.objects["Cam_Interior_East_Cannon"]
        bpy.context.scene.render.filepath = os.path.join(RENDER_DIR, "06_twilight_floodlights.png")
        print(f"[Render] Rendering 06_twilight_floodlights.png ({samples} samples)...")
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
