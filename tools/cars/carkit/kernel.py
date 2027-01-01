"""Compiles kernel.c once and calls it."""

from __future__ import annotations

import ctypes
import hashlib
import subprocess
import tempfile
from pathlib import Path

import numpy as np

_source = Path(__file__).with_name("kernel.c")
_library = Path(tempfile.gettempdir()) / f"carkit-{hashlib.sha1(_source.read_bytes()).hexdigest()[:12]}.so"
if not _library.exists():
    subprocess.run(["cc", "-O3", "-march=native", "-ffast-math", "-fopenmp", "-shared", "-fPIC", str(_source), "-o", str(_library), "-lm"], check=True)
_c = ctypes.CDLL(str(_library))


def _p(array, kind):
    return array.ctypes.data_as(ctypes.POINTER(kind))


def thin(points, normals, faces, error=2e-4, reach=0.06, bend=0.9, turn=0.0):
    """Fewer triangles for the same surface. Keeps open edges where they are. Returns points, normals and faces.
    With `turn`, no point that was there before may face more than that many radians away from where it did."""
    p = np.ascontiguousarray(points, np.float64)
    n = np.ascontiguousarray(normals, np.float64)
    t = np.array(faces, np.int32, order="C")
    kept = _c.thin(len(p), _p(p, ctypes.c_double), _p(n, ctypes.c_double), len(t), _p(t, ctypes.c_int32), ctypes.c_double(error), ctypes.c_double(reach), ctypes.c_double(bend), ctypes.c_double(turn))
    t = t[:kept]
    used, back = np.unique(t, return_inverse=True)
    return points[used], normals[used], back.reshape(-1, 3)


def plant(corners):
    c = np.ascontiguousarray(corners, np.float32).reshape(-1, 9)
    _c.plant(len(c), _p(c, ctypes.c_float))


def lights(glow):
    """Say which of the planted triangles shine. Needed before `gather`."""
    g = np.ascontiguousarray(glow, np.float32)
    _c.lights(_p(g, ctypes.c_float))


def gather(at, way, rays, tone, glow, clear, light, room, seed=1):
    f = lambda a: np.ascontiguousarray(a, np.float32)
    at, way, tone, glow, clear, light = map(f, (at, way, tone, glow, clear, light))
    out, free = np.zeros((len(at), 3), np.float32), np.zeros(len(at), np.float32)
    c = ctypes.c_float
    _c.gather(len(at), _p(at, c), _p(way, c), rays, _p(tone, c), _p(glow, c), _p(clear, c), _p(light, c), room, _p(out, c), _p(free, c), ctypes.c_uint32(seed))
    return out, free
