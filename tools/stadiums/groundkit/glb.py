"""Writes a Mesh as a binary glTF: one node per name, one draw per material in it."""

from __future__ import annotations

import io
import json
import struct

import numpy as np
from PIL import Image

from .mesh import Mesh


def linear(colour: str) -> list[float]:
    """An sRGB hex colour as the linear numbers glTF wants."""
    c = np.array([int(colour[i : i + 2], 16) for i in (1, 3, 5)]) / 255
    return [round(float(v), 4) for v in np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)]


def webp(image: Image.Image, quality: int) -> bytes:
    out = io.BytesIO()
    image.save(out, "WEBP", quality=quality, method=6)
    return out.getvalue()


def write(mesh: Mesh, path, textures: dict[str, Image.Image], quality=82) -> int:
    """Returns the file's size in bytes. `textures` maps the names that materials use to pictures."""
    chunks: list[bytes] = []
    size = 0
    views, accessors = [], []

    def view(data: bytes, target: int | None = None) -> int:
        nonlocal size
        pad = -len(data) % 4
        views.append({"buffer": 0, "byteOffset": size, "byteLength": len(data), **({"target": target} if target else {})})
        chunks.append(data + b"\0" * pad)
        size += len(data) + pad
        return len(views) - 1

    def accessor(array: np.ndarray, kind: str, component: int, target: int, normalized=False, limits=False) -> int:
        entry = {"bufferView": view(array.tobytes(), target), "componentType": component, "count": len(array), "type": kind}
        if normalized:
            entry["normalized"] = True
        if limits:
            entry["min"] = [float(v) for v in array.min(0)]
            entry["max"] = [float(v) for v in array.max(0)]
        accessors.append(entry)
        return len(accessors) - 1

    used = []
    for _, material in mesh.parts:
        if material not in used:
            used.append(material)
    images, sources = [], {}
    materials = []
    for name in used:
        spec = mesh.materials[name]
        pbr = {
            "baseColorFactor": [*linear(spec.get("colour", "#ffffff")), spec.get("alpha", 1.0)],
            "roughnessFactor": spec.get("rough", 0.8),
            "metallicFactor": spec.get("metal", 0.0),
        }
        picture = spec.get("map")
        entry = {"name": name, "pbrMetallicRoughness": pbr, "doubleSided": True}

        def image(key):
            if key not in sources:
                images.append({"name": key, "mimeType": "image/webp", "bufferView": view(webp(textures[key], quality))})
                sources[key] = len(images) - 1
            return {"index": sources[key]}

        if picture:
            pbr["baseColorTexture"] = image(picture)
        if spec.get("glow"):
            entry["emissiveFactor"] = linear(spec["glow"])
            if spec.get("glow_map"):
                entry["emissiveTexture"] = image(spec["glow_map"])
        if spec.get("alpha", 1.0) < 1:
            entry["alphaMode"] = "BLEND"
        materials.append(entry)

    nodes, meshes = [], []
    for node in dict.fromkeys(n for n, _ in mesh.parts):
        primitives = []
        for (owner, material), parts in mesh.parts.items():
            if owner != node:
                continue
            base = np.cumsum([0] + [len(p[0]) for p in parts[:-1]])
            points = np.concatenate([p[0] for p in parts]).astype("<f4")
            normals = np.clip(np.rint(np.concatenate([p[1] for p in parts]) * 127), -127, 127).astype("i1")
            assert np.abs(normals).any(axis=1).all(), f"{node} {material}: a triangle without a normal"
            shades = np.clip(np.rint(np.concatenate([p[3] for p in parts]) * 255), 0, 255).astype("u1")
            faces = np.concatenate([p[4] + b for p, b in zip(parts, base)])
            attributes = {
                "POSITION": accessor(points, "VEC3", 5126, 34962, limits=True),
                "NORMAL": accessor(np.pad(normals, ((0, 0), (0, 1))), "VEC3", 5120, 34962, normalized=True),
            }
            views[accessors[attributes["NORMAL"]]["bufferView"]]["byteStride"] = 4
            if shades.min() < 255:
                attributes["COLOR_0"] = accessor(np.stack([shades] * 3 + [np.full_like(shades, 255)], 1), "VEC4", 5121, 34962, normalized=True)
            if mesh.materials[material].get("map") or mesh.materials[material].get("uv"):
                attributes["TEXCOORD_0"] = accessor(np.concatenate([p[2] for p in parts]).astype("<f4"), "VEC2", 5126, 34962)
            wide = len(points) > 65535
            primitives.append(
                {
                    "attributes": attributes,
                    "indices": accessor(faces.ravel().astype("<u4" if wide else "<u2"), "SCALAR", 5125 if wide else 5123, 34963),
                    "material": used.index(material),
                }
            )
        meshes.append({"name": node, "primitives": primitives})
        nodes.append({"name": node, "mesh": len(meshes) - 1})

    document = {
        "asset": {"version": "2.0", "generator": "Football Touchlines groundkit"},
        "extensionsUsed": ["KHR_mesh_quantization"] + (["EXT_texture_webp"] if images else []),
        "extensionsRequired": ["KHR_mesh_quantization"] + (["EXT_texture_webp"] if images else []),
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": size}],
    }
    if images:
        document["images"] = images
        document["samplers"] = [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]
        document["textures"] = [{"sampler": 0, "extensions": {"EXT_texture_webp": {"source": i}}} for i in range(len(images))]
    head = json.dumps(document, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    body = b"".join(chunks)
    data = struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(head) + 8 + len(body)) + struct.pack("<I4s", len(head), b"JSON") + head + struct.pack("<I4s", len(body), b"BIN\0") + body
    with open(path, "wb") as f:
        f.write(data)
    return len(data)
