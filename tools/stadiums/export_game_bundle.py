"""
Shared game-bundle exporter for Football Touchlines 3D stadiums (`fsw.stadium.v1`).

Converts any authored Blender stadium scene (Stamford Bridge, Old Trafford,
Emirates Stadium, or future built-in / community packs) into a lean, validated
runtime bundle:

    <out_dir>/
    ├── meta.json        # fsw.stadium.v1 manifest
    ├── model.glb        # Pitch-stripped, yaw-normalized, merged, WebP glTF 2.0
    ├── lod_low.glb      # Simplified shell for `low` preset / compact VRAM
    ├── seats.bin        # FSWS v1 12-byte packed binary seat table for hybridCrowd()
    └── preview.webp     # 512x288 card thumbnail

Canonical Bundle Coordinate Space (glTF 2.0 Y-up meters):
    - Origin (0, 0, 0) = pitch centre on turf plane (Y = 0)
    - Pitch length along X in [-L/2, +L/2]; goals at -L/2 (left) and +L/2 (right)
    - Pitch width along Z in [-W/2, +W/2]; +Z = near TV camera & dugouts, -Z = hero far stand
    - Runtime translates the entire bundle by (+L/2, 0, +W/2).
"""

from __future__ import annotations

import fnmatch
import json
import math
import os
import struct
from typing import Callable, Iterable, Sequence

import bmesh
import bpy
from mathutils import Matrix, Vector


# ---------------------------------------------------------------------------
# Coordinate helpers (Blender Z-up -> yaw_deg -> canonical glTF Y-up)
# ---------------------------------------------------------------------------

def blender_to_canonical(x_b: float, y_b: float, z_b: float, yaw_deg: float) -> tuple[float, float, float]:
    """Apply Blender Z-rotation `yaw_deg` (CCW) then glTF Y-up mapping (x, y, z) -> (x, z, -y)."""
    rad = math.radians(yaw_deg)
    c, s = math.cos(rad), math.sin(rad)
    x1 = x_b * c - y_b * s
    y1 = x_b * s + y_b * c
    return (x1, z_b, -y1)


def blender_dir_to_canonical_yaw(dx_b: float, dy_b: float, yaw_deg: float) -> float:
    """
    Transform a horizontal Blender facing vector (dx_b, dy_b) into canonical Three.js
    Y-rotation `yaw_rad` where local +Z points along (sin(yaw), 0, cos(yaw)).
    """
    rad = math.radians(yaw_deg)
    c, s = math.cos(rad), math.sin(rad)
    dx1 = dx_b * c - dy_b * s
    dy1 = dx_b * s + dy_b * c
    dx_g = dx1
    dz_g = -dy1
    return math.atan2(dx_g, dz_g)


# ---------------------------------------------------------------------------
# SeatCollector -> FSWS v1 binary seat table (`seats.bin`)
# ---------------------------------------------------------------------------

FLAG_AWAY_PRIMARY = 0x10
FLAG_AWAY_OVERFLOW = 0x20
FLAG_STANDING = 0x40


class SeatCollector:
    """Collects individual seats in Blender coordinates and packs canonical `seats.bin`."""

    def __init__(self) -> None:
        # (x_b, y_b, z_cushion_b, dx_b, dy_b, section_id, row, tier_flags, ao_byte)
        self._raw: list[tuple[float, float, float, float, float, int, int, int, int]] = []

    def add_seat(
        self,
        x_b: float,
        y_b: float,
        z_tread_b: float,
        dx_b: float,
        dy_b: float,
        section_id: int,
        row: int,
        tier: int,
        away_primary: bool = False,
        away_overflow: bool = False,
        standing: bool = False,
        ao: float = 0.85,
    ) -> None:
        flags = (tier & 0x0F)
        if away_primary:
            flags |= FLAG_AWAY_PRIMARY
        if away_overflow:
            flags |= FLAG_AWAY_OVERFLOW
        if standing:
            flags |= FLAG_STANDING
        ao_byte = max(0, min(255, int(round(max(0.0, min(1.0, ao)) * 255.0))))
        self._raw.append((x_b, y_b, z_tread_b + 0.35, dx_b, dy_b, section_id, row, flags, ao_byte))

    def add_straight_tier(
        self,
        side: str,
        span_min: float,
        span_max: float,
        dist_front: float,
        dist_back: float,
        z_front: float,
        z_back: float,
        tier: int,
        section_base: int,
        n_sections: int = 4,
        row_pitch: float = 0.90,
        seat_pitch: float = 0.66,
        aisle_width: float = 1.15,
        away_fn: Callable[[float, int, int], tuple[bool, bool]] | None = None,
        roof_cover: float = 0.95,
    ) -> int:
        """
        Populate seats across a straight terraced tier matching `build_stepped_straight_tier`.
        Returns the next available section_id (`section_base + n_sections`).
        """
        depth = max(0.5, dist_back - dist_front)
        n_rows = max(2, int(round(depth / row_pitch)))
        total_span = span_max - span_min
        bay_span = total_span / max(1, n_sections)

        inward = {
            "W": (1.0, 0.0),
            "E": (-1.0, 0.0),
            "N": (0.0, -1.0),
            "S": (0.0, 1.0),
        }[side]

        for r in range(n_rows):
            t_r = (r + 0.35) / n_rows
            d = dist_front + t_r * depth
            z_tread = z_front + t_r * (z_back - z_front)
            # Deeper rows under a cantilevered roof receive stronger ambient occlusion
            ao = 1.0 - roof_cover * (0.08 + 0.44 * (r / max(1, n_rows - 1)))
            if tier == 0:
                ao *= 0.94

            for sec_i in range(n_sections):
                b0 = span_min + sec_i * bay_span + aisle_width * 0.5
                b1 = span_min + (sec_i + 1) * bay_span - aisle_width * 0.5
                usable = b1 - b0
                if usable < seat_pitch:
                    continue
                n_seats = max(1, int(usable / seat_pitch))
                step = usable / n_seats
                sec_id = section_base + sec_i
                for k in range(n_seats):
                    s = b0 + (k + 0.5) * step
                    if side == "W":
                        xb, yb = -d, s
                    elif side == "E":
                        xb, yb = d, s
                    elif side == "N":
                        xb, yb = s, d
                    else:
                        xb, yb = s, -d
                    ap, ao_ov = away_fn(s, r, tier) if away_fn else (False, False)
                    self.add_seat(xb, yb, z_tread, inward[0], inward[1], sec_id, r, tier, ap, ao_ov, False, ao)

        return section_base + n_sections

    def add_curved_corner_tier(
        self,
        corner_center: tuple[float, float],
        r_inner: float,
        r_outer: float,
        ang_start: float,
        ang_end: float,
        z_front: float,
        z_back: float,
        tier: int,
        section_id: int,
        row_pitch: float = 0.92,
        seat_pitch: float = 0.68,
        away_primary: bool = False,
        away_overflow: bool = False,
        roof_cover: float = 0.95,
    ) -> int:
        """Populate seats across a curved corner tier matching `build_curved_corner_tier`."""
        cx, cy = corner_center
        depth = max(0.5, r_outer - r_inner)
        n_rows = max(2, int(round(depth / row_pitch)))
        ang_span = ang_end - ang_start
        arc_dir = 1.0 if ang_span >= 0 else -1.0
        abs_span = abs(ang_span)

        for r in range(n_rows):
            t_r = (r + 0.35) / n_rows
            rad = r_inner + t_r * depth
            z_tread = z_front + t_r * (z_back - z_front)
            ao = 1.0 - roof_cover * (0.08 + 0.44 * (r / max(1, n_rows - 1)))
            arc_len = rad * abs_span - 1.2
            if arc_len < seat_pitch:
                continue
            n_seats = max(1, int(arc_len / seat_pitch))
            margin = 0.6 / max(1.0, rad)
            a0 = ang_start + arc_dir * margin
            a1 = ang_end - arc_dir * margin
            for k in range(n_seats):
                u = (k + 0.5) / n_seats
                ang = a0 + (a1 - a0) * u
                ca, sa = math.cos(ang), math.sin(ang)
                xb = cx + rad * ca
                yb = cy + rad * sa
                self.add_seat(
                    xb,
                    yb,
                    z_tread,
                    -ca,
                    -sa,
                    section_id,
                    r,
                    tier,
                    away_primary,
                    away_overflow,
                    False,
                    ao,
                )
        return section_id + 1

    def add_oval_tier(
        self,
        rx_in: float,
        ry_in: float,
        rx_out: float,
        ry_out: float,
        p_in: float,
        p_out: float,
        z_front: float,
        z_back_fn: Callable[[float], float],
        tier: int,
        n_sections: int,
        section_base: int,
        oval_pt_fn: Callable[[float, float, float, float], tuple[float, float]],
        oval_normal_fn: Callable[[float, float, float, float], tuple[float, float]],
        row_pitch: float = 0.94,
        seat_pitch: float = 0.70,
        aisle_rad: float = 0.018,
        away_fn: Callable[[float, int, int], tuple[bool, bool]] | None = None,
        roof_cover: float = 0.96,
    ) -> int:
        """Populate seats around a continuous 360-degree superellipse bowl tier (e.g. Emirates)."""
        avg_depth = 0.5 * ((rx_out - rx_in) + (ry_out - ry_in))
        n_rows = max(2, int(round(avg_depth / row_pitch)))
        sec_span = math.tau / max(1, n_sections)

        for r in range(n_rows):
            t_r = (r + 0.35) / n_rows
            rx = rx_in + t_r * (rx_out - rx_in)
            ry = ry_in + t_r * (ry_out - ry_in)
            p = p_in + t_r * (p_out - p_in)
            ao = 1.0 - roof_cover * (0.08 + 0.45 * (r / max(1, n_rows - 1)))

            for sec_i in range(n_sections):
                th0 = sec_i * sec_span + aisle_rad * 0.5
                th1 = (sec_i + 1) * sec_span - aisle_rad * 0.5
                # Measure true arc length across this sector on this row
                samples = 6
                arc_len = 0.0
                px, py = oval_pt_fn(th0, rx, ry, p)
                for s_i in range(1, samples + 1):
                    th = th0 + (th1 - th0) * (s_i / samples)
                    nx, ny = oval_pt_fn(th, rx, ry, p)
                    arc_len += math.hypot(nx - px, ny - py)
                    px, py = nx, ny
                if arc_len < seat_pitch:
                    continue
                n_seats = max(1, int(arc_len / seat_pitch))
                sec_id = section_base + sec_i
                for k in range(n_seats):
                    th = th0 + (th1 - th0) * ((k + 0.5) / n_seats)
                    xb, yb = oval_pt_fn(th, rx, ry, p)
                    out_n = oval_normal_fn(th, rx, ry, p)
                    out_nx, out_ny = float(out_n[0]), float(out_n[1])
                    z_back = z_back_fn(th)
                    z_tread = z_front + t_r * (z_back - z_front)
                    ap, ao_ov = away_fn(th, r, tier) if away_fn else (False, False)
                    self.add_seat(
                        xb,
                        yb,
                        z_tread,
                        -out_nx,
                        -out_ny,
                        sec_id,
                        r,
                        tier,
                        ap,
                        ao_ov,
                        False,
                        ao,
                    )
        return section_base + n_sections

    def export_bin(
        self,
        out_path: str,
        yaw_deg: float,
        pitch_length: float,
        pitch_width: float,
        xy_scale: float = 1.0,
    ) -> dict:
        """Transform seats to canonical space, filter pitch/dugout overlaps, and write FSWS v1."""
        half_l = pitch_length * 0.5
        half_w = pitch_width * 0.5

        packed: list[tuple[int, int, int, int, int, int, int, int]] = []
        used_sections: dict[int, int] = {}
        away_sections_set: set[int] = set()
        away_primary_count = 0
        away_overflow_count = 0
        dropped_pitch = 0
        dropped_dugout = 0

        for x_b, y_b, z_c_b, dx_b, dy_b, raw_sec, row, flags, ao_byte in self._raw:
            x_g, y_g, z_g = blender_to_canonical(x_b * xy_scale, y_b * xy_scale, z_c_b, yaw_deg)

            # Never let a seat sit inside the pitch perimeter
            if abs(x_g) < half_l + 2.2 and abs(z_g) < half_w + 2.2:
                dropped_pitch += 1
                continue

            # Keep interactive +Z dugouts completely clear of spectators
            if 4.0 <= abs(x_g) <= 15.2 and (half_w + 3.0) <= z_g <= (half_w + 5.7) and y_g < 2.45:
                dropped_dugout += 1
                continue

            # Compact section IDs to 0..255
            sec_id = used_sections.get(raw_sec)
            if sec_id is None:
                sec_id = len(used_sections)
                if sec_id > 255:
                    sec_id = raw_sec % 256
                used_sections[raw_sec] = sec_id

            yaw_g = blender_dir_to_canonical_yaw(dx_b, dy_b, yaw_deg)
            yaw_deg_norm = math.degrees(yaw_g)
            while yaw_deg_norm > 180.0:
                yaw_deg_norm -= 360.0
            while yaw_deg_norm < -180.0:
                yaw_deg_norm += 360.0

            x_cm = max(-32767, min(32767, int(round(x_g * 100.0))))
            y_cm = max(-32767, min(32767, int(round(y_g * 100.0))))
            z_cm = max(-32767, min(32767, int(round(z_g * 100.0))))
            yaw_cdeg = max(-18000, min(18000, int(round(yaw_deg_norm * 100.0))))
            row_b = max(0, min(255, int(row)))

            if flags & FLAG_AWAY_PRIMARY:
                away_primary_count += 1
                away_sections_set.add(sec_id)
            elif flags & FLAG_AWAY_OVERFLOW:
                away_overflow_count += 1

            packed.append((x_cm, y_cm, z_cm, yaw_cdeg, sec_id, row_b, flags & 0xFF, ao_byte & 0xFF))

        section_count = min(256, len(used_sections))
        with open(out_path, "wb") as f:
            f.write(struct.pack("<4sHHIHH", b"FSWS", 1, 0, len(packed), section_count, 12))
            for rec in packed:
                f.write(struct.pack("<hhhhBBBB", *rec))

        return {
            "count": len(packed),
            "sections": section_count,
            "away_sections": sorted(away_sections_set),
            "away_primary_seats": away_primary_count,
            "away_overflow_seats": away_overflow_count,
            "dropped_pitch": dropped_pitch,
            "dropped_dugout": dropped_dugout,
            "bytes": 16 + len(packed) * 12,
        }


# ---------------------------------------------------------------------------
# Mesh transformation, splitting, merging, texture downscaling
# ---------------------------------------------------------------------------

def _matches_any(name: str, patterns: Sequence[str]) -> bool:
    return any(fnmatch.fnmatchcase(name, pat) for pat in patterns)


def _strip_objects(strip_patterns: Sequence[str]) -> int:
    """Remove cameras, lights, empties, and non-game meshes matching `strip_patterns`."""
    to_remove = []
    for obj in list(bpy.data.objects):
        if obj.type != "MESH" or _matches_any(obj.name, strip_patterns):
            to_remove.append(obj)
    for obj in to_remove:
        bpy.data.objects.remove(obj, do_unlink=True)
    return len(to_remove)


def _lower_ground_slabs(names: Sequence[str], target_top_z: float = -0.22) -> None:
    """Push exterior ground slabs beneath the pitch plane so `buildPitch` never z-fights."""
    for name in names:
        obj = bpy.data.objects.get(name)
        if not obj or obj.type != "MESH":
            continue
        world_zs = [(obj.matrix_world @ Vector(v)).z for v in obj.bound_box]
        max_z = max(world_zs)
        if max_z > target_top_z:
            dz = target_top_z - max_z
            obj.location.z += dz


def _bake_yaw_into_meshes(yaw_deg: float, xy_scale: float = 1.0) -> None:
    """Apply world matrix + optional horizontal scale + Z-rotation `yaw_deg` directly into mesh geometry."""
    scale_m = Matrix.Diagonal((xy_scale, xy_scale, 1.0, 1.0))
    rot = Matrix.Rotation(math.radians(yaw_deg), 4, "Z") @ scale_m
    bpy.context.view_layer.update()
    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        # Ensure mesh data isn't shared across objects before mutating vertices
        if obj.data.users > 1:
            obj.data = obj.data.copy()
        xf = rot @ obj.matrix_world
        obj.data.transform(xf)
        obj.matrix_world = Matrix.Identity(4)
        obj.data.update()


def _split_oval_roof_meshes(mesh_names: Sequence[str], rx: float = 62.0, rz: float = 44.0) -> dict[str, str]:
    """
    Partition continuous 360-degree oval roof meshes into 4 cutaway buckets by
    canonical (x_g, z_g) = (x_b', -y_b') quadrant after yaw baking.
    Returns `{new_obj_name: bucket_name}`.
    """
    bucket_map: dict[str, str] = {}
    sectors = ("Cutaway_Near_Roof", "Cutaway_Far_Roof", "Cutaway_Left_Roof", "Cutaway_Right_Roof")

    for name in mesh_names:
        src = bpy.data.objects.get(name)
        if not src or src.type != "MESH":
            continue

        # Classify each polygon by centroid in canonical glTF XZ: x_g = c.x, z_g = -c.y
        bm_src = bmesh.new()
        bm_src.from_mesh(src.data)
        bm_src.faces.ensure_lookup_table()
        uv_layer = bm_src.loops.layers.uv.active

        sector_faces: dict[str, list] = {s: [] for s in sectors}
        for face in bm_src.faces:
            c = face.calc_center_median()
            xn = c.x / rx
            zn = (-c.y) / rz
            if zn > abs(xn):
                sec = "Cutaway_Near_Roof"
            elif -zn > abs(xn):
                sec = "Cutaway_Far_Roof"
            elif -xn >= abs(zn):
                sec = "Cutaway_Left_Roof"
            else:
                sec = "Cutaway_Right_Roof"
            sector_faces[sec].append(face)

        src_mats = list(src.data.materials)
        src_col = src.users_collection[0] if src.users_collection else bpy.context.scene.collection

        for sec, faces in sector_faces.items():
            if not faces:
                continue
            bm_new = bmesh.new()
            uv_new = bm_new.loops.layers.uv.new(uv_layer.name) if uv_layer else None
            vert_map: dict[int, bmesh.types.BMVert] = {}
            for face in faces:
                new_verts = []
                for v in face.verts:
                    nv = vert_map.get(v.index)
                    if nv is None:
                        nv = bm_new.verts.new(v.co)
                        vert_map[v.index] = nv
                    new_verts.append(nv)
                try:
                    nf = bm_new.faces.new(new_verts)
                except ValueError:
                    continue
                nf.material_index = face.material_index
                nf.smooth = face.smooth
                if uv_layer and uv_new:
                    for old_loop, new_loop in zip(face.loops, nf.loops):
                        new_loop[uv_new].uv = old_loop[uv_layer].uv.copy()

            new_name = f"{name}__{sec}"
            me = bpy.data.meshes.new(new_name)
            bm_new.to_mesh(me)
            bm_new.free()
            for mat in src_mats:
                me.materials.append(mat)
            me.update()
            obj_new = bpy.data.objects.new(new_name, me)
            src_col.objects.link(obj_new)
            bucket_map[new_name] = sec

        bm_src.free()
        bpy.data.objects.remove(src, do_unlink=True)

    return bucket_map


def _resize_packed_images(max_hero: int = 1024, max_tile: int = 512, hero_keywords: Sequence[str] = ()) -> list[tuple[str, tuple[int, int]]]:
    """
    Prune unused images and resize remaining images in-place so GPU texture memory
    stays within the game budget (`<= 12 MB` total) before WebP GLB export.
    """
    # Collect images referenced by remaining meshes' materials
    used_imgs: set[bpy.types.Image] = set()
    used_mats: set[bpy.types.Material] = set()
    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        for mat in obj.data.materials:
            if mat:
                used_mats.add(mat)
    for mat in used_mats:
        if mat.use_nodes and mat.node_tree:
            for node in mat.node_tree.nodes:
                if node.type == "TEX_IMAGE" and node.image:
                    used_imgs.add(node.image)

    # Remove unused images so they never bloat the GLB
    for img in list(bpy.data.images):
        if img not in used_imgs:
            bpy.data.images.remove(img, do_unlink=True)

    # Remove unused materials
    for mat in list(bpy.data.materials):
        if mat not in used_mats:
            bpy.data.materials.remove(mat, do_unlink=True)

    default_hero = (
        "seat", "sign", "banner", "fascia", "facade", "hotel", "spirit",
        "mural", "crest", "core_", "exec", "tunnel", "cladding",
    )
    kws = tuple(hero_keywords) + default_hero

    resized: list[tuple[str, tuple[int, int]]] = []
    for img in list(bpy.data.images):
        w, h = img.size[0], img.size[1]
        if w <= 0 or h <= 0:
            continue
        lname = img.name.lower()
        # Live-replaced placeholders (scoreboard & perimeter LED) only need tiny preview texture
        if "scoreboard" in lname:
            cap = 256
        elif "led_perimeter" in lname:
            cap = 512
        elif any(k in lname for k in kws):
            cap = max_hero
        else:
            cap = max_tile

        longest = max(w, h)
        if longest > cap:
            scale = cap / float(longest)
            nw = max(4, int(round(w * scale)))
            nh = max(4, int(round(h * scale)))
            # Keep dimensions multiples of 4 for cleaner GPU mip chains
            nw = max(4, (nw + 2) // 4 * 4)
            nh = max(4, (nh + 2) // 4 * 4)
            img.scale(nw, nh)
            img.pack()
        resized.append((img.name, (img.size[0], img.size[1])))
    return resized


def _join_bucket(objs: list[bpy.types.Object], target_name: str, col: bpy.types.Collection) -> bpy.types.Object | None:
    """Join a list of Blender mesh objects into a single named object preserving UVs & materials."""
    valid = [o for o in objs if o and o.type == "MESH" and len(o.data.polygons) > 0]
    if not valid:
        return None
    if len(valid) == 1:
        obj = valid[0]
        obj.name = target_name
        obj.data.name = target_name
        return obj

    bpy.ops.object.select_all(action="DESELECT")
    for o in valid:
        o.select_set(True)
    bpy.context.view_layer.objects.active = valid[0]
    bpy.ops.object.join()
    joined = bpy.context.view_layer.objects.active
    joined.name = target_name
    joined.data.name = target_name
    # Ensure linked to target collection only
    for c in list(joined.users_collection):
        c.objects.unlink(joined)
    col.objects.link(joined)
    return joined


def _mat_uses_texture(mat: bpy.types.Material | None) -> bool:
    if not mat or not mat.use_nodes or not mat.node_tree:
        return False
    return any(n.type == "TEX_IMAGE" and n.image is not None for n in mat.node_tree.nodes)


def _strip_unused_uvs(objs: Sequence[bpy.types.Object]) -> None:
    """Drop UV maps on meshes whose materials use no image textures (saves ~25% vertex bytes on trusses)."""
    for obj in objs:
        if not obj or obj.type != "MESH":
            continue
        if not obj.data.uv_layers:
            continue
        if any(_mat_uses_texture(m) for m in obj.data.materials):
            continue
        while obj.data.uv_layers:
            obj.data.uv_layers.remove(obj.data.uv_layers[0])


def _merge_by_distance(obj: bpy.types.Object, dist: float = 0.002) -> None:
    """Weld coincident vertices within each object to shrink vertex buffers cleanly."""
    if not obj or obj.type != "MESH" or len(obj.data.vertices) < 100:
        return
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=dist)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def _export_selected_glb(filepath: str, objs: Sequence[bpy.types.Object], image_quality: int = 78) -> None:
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        if o:
            o.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=filepath,
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_materials="EXPORT",
        export_texcoords=True,
        export_normals=True,
        export_cameras=False,
        export_lights=False,
        export_image_format="WEBP",
        export_image_quality=image_quality,
        export_image_webp_fallback=False,
    )


def _create_preview_webp(source_png: str | None, out_webp: str) -> bool:
    """Generate a 512x288 WebP card thumbnail from the hero showcase render."""
    if not source_png or not os.path.exists(source_png):
        return False
    try:
        from PIL import Image  # type: ignore

        with Image.open(source_png) as im:
            im = im.convert("RGB").resize((512, 288), Image.Resampling.LANCZOS)
            im.save(out_webp, "WEBP", quality=84, method=6)
        return True
    except Exception:
        # Fallback to Blender's built-in image encoder if Pillow isn't in Blender's Python
        try:
            img = bpy.data.images.load(source_png)
            img.scale(512, 288)
            scene = bpy.context.scene
            prev_fmt = scene.render.image_settings.file_format
            prev_q = scene.render.image_settings.quality
            scene.render.image_settings.file_format = "WEBP"
            scene.render.image_settings.quality = 84
            img.save_render(out_webp, scene=scene)
            scene.render.image_settings.file_format = prev_fmt
            scene.render.image_settings.quality = prev_q
            bpy.data.images.remove(img, do_unlink=True)
            return True
        except Exception as exc:
            print(f"[export_game_bundle] Warning: preview.webp generation failed: {exc}")
            return False


# ---------------------------------------------------------------------------
# GLB Binary Inspection & Self-Validation
# ---------------------------------------------------------------------------

def _inspect_glb(glb_path: str) -> dict:
    """Read glTF 2.0 JSON chunk from a .glb file to verify nodes, materials, and budgets."""
    with open(glb_path, "rb") as f:
        data = f.read()
    magic, version, length = struct.unpack("<4sII", data[:12])
    if magic != b"glTF" or version != 2:
        raise ValueError(f"{glb_path}: invalid GLB header")
    chunk_len, chunk_type = struct.unpack("<II", data[12:20])
    if chunk_type != 0x4E4F534A:
        raise ValueError(f"{glb_path}: first chunk is not JSON")
    gltf = json.loads(data[20 : 20 + chunk_len].decode("utf-8"))

    nodes = {n.get("name", "") for n in gltf.get("nodes", [])}
    materials = {m.get("name", "") for m in gltf.get("materials", [])}
    primitives = 0
    triangles = 0
    accessors = gltf.get("accessors", [])
    for mesh in gltf.get("meshes", []):
        for prim in mesh.get("primitives", []):
            primitives += 1
            if "indices" in prim:
                triangles += accessors[prim["indices"]]["count"] // 3
            elif "POSITION" in prim.get("attributes", {}):
                triangles += accessors[prim["attributes"]["POSITION"]]["count"] // 3

    return {
        "bytes": len(data),
        "nodes": nodes,
        "materials": materials,
        "primitives": primitives,
        "triangles": triangles,
        "images": len(gltf.get("images", [])),
    }


def _measure_bounds_and_check_pitch(
    objs: Sequence[bpy.types.Object],
    pitch_length: float,
    pitch_width: float,
) -> tuple[float, float, int]:
    """
    Compute canonical horizontal bounding radius, maximum roof Y, and verify zero
    stray vertices sit inside the pitch plane (`Y in [-0.04, 0.04]` inside turf).
    """
    max_r = 0.0
    max_y = 0.0
    pitch_intrusions = 0
    hl = pitch_length * 0.5 - 0.5
    hw = pitch_width * 0.5 - 0.5

    for obj in objs:
        if not obj or obj.type != "MESH":
            continue
        for v in obj.data.vertices:
            # Already yaw-baked in Blender space: canonical x_g = v.x, y_g = v.z, z_g = -v.y
            x_g, y_g, z_g = v.co.x, v.co.z, -v.co.y
            r = math.hypot(x_g, z_g)
            if r > max_r:
                max_r = r
            if y_g > max_y:
                max_y = y_g
            if abs(x_g) < hl and abs(z_g) < hw and -0.04 <= y_g <= 0.04:
                pitch_intrusions += 1

    return (round(max_r, 1), round(max_y, 1), pitch_intrusions)


# ---------------------------------------------------------------------------
# Main Public Pipeline Entrypoint
# ---------------------------------------------------------------------------

def export_game_bundle(config: dict, seats: SeatCollector, out_dir: str) -> dict:
    """
    Run the full `fsw.stadium.v1` game-export pipeline on the currently built
    Blender stadium scene and write `meta.json`, `model.glb`, `lod_low.glb`,
    `seats.bin`, and `preview.webp` into `out_dir`.
    """
    os.makedirs(out_dir, exist_ok=True)
    slug = config["slug"]
    yaw_deg = float(config.get("yaw_deg", 0.0))
    xy_scale = float(config.get("xy_scale", 1.0))
    pitch_cfg = config["pitch"]
    pitch_l = float(pitch_cfg["length"])
    pitch_w = float(pitch_cfg["width"])

    print(f"[{slug}] Starting fsw.stadium.v1 game-export -> {out_dir}")

    # 1. Strip non-game objects (pitch, goals, flags, static dugouts, horizon disc, lights, cameras)
    stripped = _strip_objects(config.get("strip_patterns", []))
    print(f"[{slug}] Stripped {stripped} non-game objects")

    # 2. Lower any ground plaza slab passing underneath the pitch plane
    _lower_ground_slabs(config.get("ground_slabs_under_pitch", []), target_top_z=-0.22)

    # 3. Bake canonical Z-rotation (+ optional horizontal clearance scale) directly into mesh geometry
    _bake_yaw_into_meshes(yaw_deg, xy_scale=xy_scale)

    # 4. Split continuous 360-degree oval roofs (e.g. Emirates) into 4 cutaway buckets
    split_bucket_map: dict[str, str] = {}
    if config.get("split_roof_meshes"):
        split_aspect = config.get("split_roof_aspect", (62.0, 44.0))
        split_bucket_map = _split_oval_roof_meshes(
            config["split_roof_meshes"], rx=split_aspect[0], rz=split_aspect[1]
        )

    # 5. Rename dynamic display hooks so they survive merging as dedicated nodes
    hook_renames: dict[str, str] = config.get("hook_renames", {})
    hook_objs: dict[str, bpy.types.Object] = {}
    for old_name, new_name in hook_renames.items():
        obj = bpy.data.objects.get(old_name)
        if obj and obj.type == "MESH":
            obj.name = new_name
            obj.data.name = new_name
            hook_objs[new_name] = obj

    # Optional hook merges (e.g. combining East_LED_S + East_LED_N into Hook_LED_Far)
    hook_groups: dict[str, list[str]] = config.get("hook_groups", {})
    export_col = bpy.data.collections.new("FSW_Game_Export")
    bpy.context.scene.collection.children.link(export_col)
    for target_hook, src_names in hook_groups.items():
        members = [bpy.data.objects.get(n) for n in src_names]
        members = [m for m in members if m and m.type == "MESH"]
        if members:
            joined = _join_bucket(members, target_hook, export_col)
            if joined:
                hook_objs[target_hook] = joined

    hook_set = set(hook_objs.values())

    # 6. Resize & prune textures and drop unused UVs on purely untextured meshes
    resized_imgs = _resize_packed_images(
        max_hero=int(config.get("max_hero_tex", 1024)),
        max_tile=int(config.get("max_tile_tex", 512)),
    )
    _strip_unused_uvs([o for o in bpy.data.objects if o.type == "MESH" and o not in hook_set])
    print(f"[{slug}] Packed {len(resized_imgs)} optimized textures")

    # 7. Classify every non-hook mesh into its cutaway/static bucket
    bucket_rules: list[tuple[str, str]] = config.get("bucket_rules", [])
    lod_low_drop: list[str] = list(config.get("lod_low_drop_patterns", [])) + [
        "*SpaceFrame*",
        "*SpaceTrusses*",
        "*Roof_Trusses*",
        "*Roof_Blue_Steel*",
        "*Roof_Rafters*",
        "*Elliptical_EdgeTrim*",
    ]
    buckets: dict[str, list[bpy.types.Object]] = {
        "Bowl_Structure": [],
        "Cutaway_Near_Roof": [],
        "Cutaway_Far_Roof": [],
        "Cutaway_Left_Roof": [],
        "Cutaway_Right_Roof": [],
        "Site_Exterior_Context": [],
    }
    lod_drop_set: set[bpy.types.Object] = set()

    for obj in list(bpy.data.objects):
        if obj.type != "MESH" or obj in hook_set:
            continue
        if obj.name in split_bucket_map:
            bucket = split_bucket_map[obj.name]
        else:
            bucket = "Bowl_Structure"
            for pat, bname in bucket_rules:
                if fnmatch.fnmatchcase(obj.name, pat):
                    bucket = bname
                    break
        buckets.setdefault(bucket, []).append(obj)
        if bucket == "Site_Exterior_Context" or _matches_any(obj.name, lod_low_drop):
            lod_drop_set.add(obj)

    # 8. Export `lod_low.glb` first using temporary duplicates so full-detail objects stay intact.
    # Temporarily rename originals so `lod_low.glb` receives exact canonical hook node names.
    lod_col = bpy.data.collections.new("FSW_LOD_Low_Tmp")
    bpy.context.scene.collection.children.link(lod_col)
    lod_export_objs: list[bpy.types.Object] = []
    for h_name, h_obj in hook_objs.items():
        h_obj.name = f"__fsw_orig_{h_name}"
        dup = h_obj.copy()
        dup.data = h_obj.data.copy()
        dup.name = h_name
        dup.data.name = h_name
        lod_col.objects.link(dup)
        lod_export_objs.append(dup)

    for bname, objs in buckets.items():
        if bname == "Site_Exterior_Context":
            continue
        kept = [o for o in objs if o not in lod_drop_set]
        if not kept:
            continue
        dups = []
        for o in kept:
            d = o.copy()
            d.data = o.data.copy()
            lod_col.objects.link(d)
            dups.append(d)
        joined = _join_bucket(dups, bname, lod_col)
        if joined:
            _merge_by_distance(joined)
            lod_export_objs.append(joined)

    lod_low_path = os.path.join(out_dir, "lod_low.glb")
    _export_selected_glb(lod_low_path, lod_export_objs, image_quality=72)

    # Clean up temporary LOD duplicates
    for o in list(lod_col.objects):
        mesh_data = o.data
        bpy.data.objects.remove(o, do_unlink=True)
        if mesh_data and mesh_data.users == 0:
            bpy.data.meshes.remove(mesh_data)
    bpy.data.collections.remove(lod_col)

    # Restore exact canonical hook names on originals
    for h_name, h_obj in hook_objs.items():
        h_obj.name = h_name
        h_obj.data.name = h_name

    # 9. Join full-detail buckets and export `model.glb`
    full_export_objs: list[bpy.types.Object] = list(hook_objs.values())
    active_buckets: dict[str, list[str]] = {}
    for bname, objs in buckets.items():
        if not objs:
            continue
        joined = _join_bucket(objs, bname, export_col)
        if joined:
            _merge_by_distance(joined)
            full_export_objs.append(joined)
            active_buckets[bname] = [bname]

    model_path = os.path.join(out_dir, "model.glb")
    _export_selected_glb(model_path, full_export_objs, image_quality=78)

    # 10. Measure canonical bounds & pitch clearance
    radius, roof_max_y, pitch_intrusions = _measure_bounds_and_check_pitch(
        full_export_objs, pitch_l, pitch_w
    )
    if pitch_intrusions > 0:
        raise RuntimeError(
            f"[{slug}] Pitch clearance violation: {pitch_intrusions} vertices found inside pitch plane!"
        )

    # 11. Export `seats.bin`
    seats_path = os.path.join(out_dir, "seats.bin")
    seat_stats = seats.export_bin(
        seats_path, yaw_deg=yaw_deg, pitch_length=pitch_l, pitch_width=pitch_w, xy_scale=xy_scale
    )

    # 12. Generate `preview.webp`
    preview_path = os.path.join(out_dir, "preview.webp")
    has_preview = _create_preview_webp(config.get("preview_source"), preview_path)

    # 13. Build canonical `meta.json` (`fsw.stadium.v1`)
    floodlights_canon = [
        [round(c, 2) for c in blender_to_canonical(fx * xy_scale, fy * xy_scale, fz, yaw_deg)]
        for (fx, fy, fz) in config.get("floodlights_blender", [])
    ]

    cutaway_groups: dict[str, list[str]] = {}
    for key, node_name in [
        ("near_roof", "Cutaway_Near_Roof"),
        ("far_roof", "Cutaway_Far_Roof"),
        ("left_roof", "Cutaway_Left_Roof"),
        ("right_roof", "Cutaway_Right_Roof"),
        ("exterior_site", "Site_Exterior_Context"),
    ]:
        if node_name in active_buckets:
            cutaway_groups[key] = [node_name]

    cutaway_rules = {
        "broadcast": ["near_roof"] if "near_roof" in cutaway_groups else [],
        "coOp": ["near_roof"] if "near_roof" in cutaway_groups else [],
        "reverseBroadcast": ["far_roof"] if "far_roof" in cutaway_groups else [],
        "aerial": [g for g in ("near_roof", "far_roof", "left_roof", "right_roof") if g in cutaway_groups],
        "blimp": [g for g in ("near_roof", "far_roof", "left_roof", "right_roof") if g in cutaway_groups],
        "end": ["left_roof"] if "left_roof" in cutaway_groups else [],
        "behindKeeper": [],
        "touchline": [],
        "goalLine": [],
        "follow": [],
        "managerPov": [],
        "dugoutSeat": [],
        "playerPov": [],
        "ballCam": [],
        "refCam": [],
        "fanPov": [],
        "spidercam": [],
        "helicopter": [],
        "cornerJib": [],
        "goalNet": [],
        "freeDrone": [],
        "stadium_pan": [],
        "procession": [],
        "photo": [],
        "huddle": [],
        "dugout": [],
        "crowd": [],
        "portrait": [],
    }

    assets_manifest: dict[str, str] = {
        "model": "model.glb",
        "lod_low": "lod_low.glb",
        "seats": "seats.bin",
    }
    if has_preview:
        assets_manifest["preview"] = "preview.webp"

    meta = {
        "schema": "fsw.stadium.v1",
        "slug": slug,
        "version": config.get("version", "1.0.0"),
        "name": config["name"],
        "aliases": config.get("aliases", []),
        "source_ids": config.get("source_ids", {}),
        "author": config.get("author", "Football Touchlines"),
        "license": config.get("license", "CC-BY-4.0"),
        "assets": assets_manifest,
        "pitch": {
            "length": pitch_l,
            "width": pitch_w,
            "clearance_x": float(pitch_cfg.get("clearance_x", 5.0)),
            "clearance_z": float(pitch_cfg.get("clearance_z", 4.5)),
        },
        "bounds": {
            "radius": radius,
            "roof_max_y": roof_max_y,
        },
        "touchline": {
            "side": "+z",
            "dugout_x": [-9.5, 9.5],
            "dugout_z": round(pitch_w * 0.5 + 4.4, 2),
            "hide_procedural_dugouts": False,
        },
        "cutaways": {
            "groups": cutaway_groups,
            "rules": cutaway_rules,
        },
        "cameras": config.get("cameras", {}),
        "surfaces": {
            "scoreboards": config.get("scoreboards_meta", []),
            "led_boards": config.get("led_boards_meta", []),
            "emissive_night": config.get("emissive_night", []),
            "shadow_casters": [
                n for n in ("Bowl_Structure", "Cutaway_Near_Roof", "Cutaway_Far_Roof", "Cutaway_Left_Roof", "Cutaway_Right_Roof")
                if n in active_buckets
            ],
            "no_shadow_cast": config.get("no_shadow_cast", ["Roof_Polycarb", "Site_Exterior_Context"]),
            "team_recolour": config.get("team_recolour", []),
        },
        "lighting": {
            "floodlights": floodlights_canon,
            "roof_cast_shadow": True,
        },
        "seats": {
            "capacity": int(config.get("capacity", seat_stats["count"])),
            "count": seat_stats["count"],
            "sections": seat_stats["sections"],
            "away_sections": seat_stats["away_sections"],
        },
        **({"estate": config["estate"]} if config.get("estate") else {}),
    }

    # 14. Validate exported GLBs against `meta.json`
    model_info = _inspect_glb(model_path)
    lod_info = _inspect_glb(lod_low_path)

    missing_nodes = []
    for nodes in cutaway_groups.values():
        for n in nodes:
            if n not in model_info["nodes"]:
                missing_nodes.append(n)
    for sb in meta["surfaces"]["scoreboards"]:
        if sb["node"] not in model_info["nodes"]:
            missing_nodes.append(sb["node"])
    for lb in meta["surfaces"]["led_boards"]:
        if lb["node"] not in model_info["nodes"]:
            missing_nodes.append(lb["node"])
    if missing_nodes:
        raise RuntimeError(f"[{slug}] meta.json references missing model.glb nodes: {missing_nodes}")

    missing_lod_nodes = []
    for key, nodes in cutaway_groups.items():
        if key == "exterior_site":
            continue
        for n in nodes:
            if n not in lod_info["nodes"]:
                missing_lod_nodes.append(n)
    for sb in meta["surfaces"]["scoreboards"]:
        if sb["node"] not in lod_info["nodes"]:
            missing_lod_nodes.append(sb["node"])
    for lb in meta["surfaces"]["led_boards"]:
        if lb["node"] not in lod_info["nodes"]:
            missing_lod_nodes.append(lb["node"])
    if missing_lod_nodes:
        raise RuntimeError(f"[{slug}] lod_low.glb missing required hook/cutaway nodes: {missing_lod_nodes}")

    missing_mats = [
        em["material"]
        for em in meta["surfaces"]["emissive_night"]
        if em["material"] not in model_info["materials"]
    ]
    if missing_mats:
        raise RuntimeError(f"[{slug}] meta.json references missing GLB materials: {missing_mats}")

    meta_path = os.path.join(out_dir, "meta.json")
    with open(meta_path, "w", encoding="utf-8") as f:
        json.dump(meta, f, indent=2)
        f.write("\n")

    print(
        f"[{slug}] VALIDATED bundle -> {out_dir}\n"
        f"  model.glb   : {model_info['bytes']/1024/1024:.2f} MB | {model_info['primitives']} primitives | {model_info['triangles']:,} tris | {model_info['images']} imgs\n"
        f"  lod_low.glb : {lod_info['bytes']/1024/1024:.2f} MB | {lod_info['primitives']} primitives | {lod_info['triangles']:,} tris\n"
        f"  seats.bin   : {seat_stats['bytes']/1024:.1f} KB | {seat_stats['count']:,} seats ({seat_stats['sections']} sections, {seat_stats['away_primary_seats']:,} away primary, {seat_stats['away_overflow_seats']:,} overflow)\n"
        f"  bounds      : radius={radius}m, roof_max_y={roof_max_y}m, pitch_intrusions={pitch_intrusions}, preview={'yes' if has_preview else 'no'}"
    )
    return {
        "meta": meta,
        "model": model_info,
        "lod_low": lod_info,
        "seats": seat_stats,
    }
