"""Compiles fit.c once and calls it."""

from __future__ import annotations

import ctypes
import hashlib
import subprocess
import tempfile
from pathlib import Path

import numpy as np

_source = Path(__file__).with_name("fit.c")
_library = Path(tempfile.gettempdir()) / f"carkit-fit-{hashlib.sha1(_source.read_bytes()).hexdigest()[:12]}.so"
if not _library.exists():
    subprocess.run(["cc", "-O3", "-march=native", "-fopenmp", "-shared", "-fPIC", str(_source), "-o", str(_library), "-lm"], check=True)
_c = ctypes.CDLL(str(_library))


def one_thread():
    """From here on, the C code of this process does not start others."""
    _c.omp_set_num_threads(1)


def slim(p, n, t, name=None, light=None, error=3e-4, facing=0.012, shade=0.014, reach=0.12):
    """Fewer triangles for the same picture. Returns points, normals, triangles, names and light.

    `error` is in metres, `facing` in radians and `shade` in steps of light from 0 to 1. `name` is a number for the surface of
    each triangle, and `reach` the longest edge, or one for each name."""
    name = np.zeros(len(t), np.int32) if name is None else np.array(name, np.int32)
    count = int(name.max(initial=0)) + 1
    far = np.broadcast_to(np.asarray(reach, float), (count,)).copy()
    x = np.zeros((len(p), 10))
    x[:, :3] = p
    x[:, 3:6] = n * (error / facing)
    if light is not None:
        x[:, 6:] = light * (error / shade)
    tri = np.array(t, np.int32, order="C")
    d = ctypes.POINTER(ctypes.c_double)
    i = ctypes.POINTER(ctypes.c_int32)
    kept = _c.slim(len(x), x.ctypes.data_as(d), len(tri), tri.ctypes.data_as(i), name.ctypes.data_as(i), ctypes.c_double(error), far.ctypes.data_as(d))
    tri, name = tri[:kept], name[:kept]
    used, back = np.unique(tri, return_inverse=True)
    return p[used], n[used], back.reshape(-1, 3), name, None if light is None else light[used]


def within(points, ring):
    """Signed distance in a plane to a closed outline: below zero inside."""
    at = np.ascontiguousarray(points, np.float64)
    ring = np.ascontiguousarray(ring, np.float64)
    out = np.empty(len(at))
    d = ctypes.POINTER(ctypes.c_double)
    _c.outline(len(at), at.ctypes.data_as(d), len(ring), ring.ctypes.data_as(d), out.ctypes.data_as(d))
    return out
