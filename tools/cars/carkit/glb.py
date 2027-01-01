"""Writes a car as a binary glTF: one node per group, one draw per material in it."""

from __future__ import annotations

import json
import struct

import numpy as np

# Light is kept as a cube root, which spends the 256 steps where the eye sees them. This is the brightest value.
LIGHT_TOP = 2.5


def write(path, parts, light, extra=None, facts=None, note="Football Universe carkit") -> int:
    """`parts` maps (group, material) to sheets, `light` to four numbers per point. `extra` are named raw bytes, `facts` are
    numbers that the game needs to put the car together."""
    chunks, views, accessors = [], [], []
    size = 0

    def view(data: bytes, target=None, stride=None):
        nonlocal size
        entry = {"buffer": 0, "byteOffset": size, "byteLength": len(data)}
        if target:
            entry["target"] = target
        if stride:
            entry["byteStride"] = stride
        views.append(entry)
        pad = -len(data) % 4
        chunks.append(data + b"\0" * pad)
        size += len(data) + pad
        return len(views) - 1

    def accessor(array, kind, component, target, stride=None, normalized=False, limits=None):
        entry = {"bufferView": view(array.tobytes(), target, stride), "componentType": component, "count": len(array), "type": kind}
        if normalized:
            entry["normalized"] = True
        if limits is not None:
            entry["min"], entry["max"] = limits
        accessors.append(entry)
        return len(accessors) - 1

    materials = list(dict.fromkeys(m for _, m in parts))
    nodes, meshes = [], []
    for group in dict.fromkeys(g for g, _ in parts):
        own = {m: s for (g, m), s in parts.items() if g == group}
        # The middle stays exactly 0, so that two halves meet
        scale = max(float(np.abs(s.p).max()) for s in own.values()) * 1.0001
        primitives = []
        for material, s in own.items():
            p = np.rint(s.p / scale * 32767).astype("<i2")
            t = s.t
            # Triangles that became a line are of no use
            a, b, c = (p[t[:, k]].astype(np.int64) for k in range(3))
            t = t[np.any(np.cross(b - a, c - a) != 0, 1)]
            used, back = np.unique(t, return_inverse=True)
            t, p = back.reshape(-1, 3), p[used]
            n = np.rint(np.clip(s.n[used], -1, 1) * 32767).astype("<i2")
            four = lambda q: np.pad(q, ((0, 0), (0, 1)))
            attributes = {
                "POSITION": accessor(four(p), "VEC3", 5122, 34962, 8, True, [(p.min(0)).tolist(), (p.max(0)).tolist()]),
                "NORMAL": accessor(four(n), "VEC3", 5122, 34962, 8, True),
            }
            if light is not None:
                v = light[(group, material)][used]
                shade = np.column_stack([np.cbrt(np.clip(v[:, :3] / LIGHT_TOP, 0, 1)), np.clip(v[:, 3], 0, 1)])
                attributes["_LIGHT"] = accessor(np.rint(shade * 255).astype("u1"), "VEC4", 5121, 34962, None, True)
            if s.uv is not None:
                attributes["TEXCOORD_0"] = accessor(s.uv[used].astype("<f4"), "VEC2", 5126, 34962)
            wide = len(p) > 65535
            primitives.append({"attributes": attributes, "indices": accessor(t.ravel().astype("<u4" if wide else "<u2"), "SCALAR", 5125 if wide else 5123, 34963), "material": materials.index(material)})
        meshes.append({"name": group, "primitives": primitives})
        nodes.append({"name": group, "mesh": len(meshes) - 1, "scale": [scale] * 3})
    bytes_ = {name: {"view": view(data), **about} for name, (data, about) in (extra or {}).items()}
    document = {
        "asset": {"version": "2.0", "generator": note},
        "extensionsUsed": ["KHR_mesh_quantization"],
        "extensionsRequired": ["KHR_mesh_quantization"],
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes))), "extras": {"lightTop": LIGHT_TOP, **bytes_, **(facts or {})}}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{"name": m} for m in materials],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": size}],
    }
    head = json.dumps(document, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    body = b"".join(chunks)
    data = struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(head) + 8 + len(body)) + struct.pack("<I4s", len(head), b"JSON") + head + struct.pack("<I4s", len(body), b"BIN\0") + body
    with open(path, "wb") as f:
        f.write(data)
    return len(data)
