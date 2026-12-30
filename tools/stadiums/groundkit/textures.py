"""Pictures for the grounds, drawn from numbers. No photos go in, so nothing here is anyone else's.

Most are grey, and the material's own colour tints them.
"""

from __future__ import annotations

import math

import numpy as np
from PIL import Image, ImageDraw, ImageFilter


def noise(size: tuple[int, int], cells: int, seed: int) -> np.ndarray:
    """Soft noise from 0 to 1 that repeats at the edges. size is (height, width)."""
    rng = np.random.default_rng(seed)
    h, w = size
    out = np.zeros(size)
    total = 0.0
    for octave in range(4):
        n = cells * 2**octave
        lattice = rng.random((n, n))
        y = np.arange(h) / h * n
        x = np.arange(w) / w * n
        yi, xi = y.astype(int), x.astype(int)
        fy, fx = (y - yi)[:, None], (x - xi)[None]
        fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
        a = lattice[yi % n][:, xi % n]
        b = lattice[yi % n][:, (xi + 1) % n]
        c = lattice[(yi + 1) % n][:, xi % n]
        d = lattice[(yi + 1) % n][:, (xi + 1) % n]
        weight = 0.5**octave
        out += weight * ((a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy)
        total += weight
    return out / total


def grey(values: np.ndarray) -> Image.Image:
    return Image.fromarray(np.clip(np.rint(values * 255), 0, 255).astype("u1"), "L").convert("RGB")


def seat_card() -> Image.Image:
    """Eight seats side by side, from the tread (bottom) to the top of the backs."""
    big = Image.new("L", (1024, 192), 26)
    d = ImageDraw.Draw(big)
    for i in range(8):
        x = i * 128
        # The back, the fold of the cushion under it, and its shadow.
        d.rounded_rectangle((x + 9, 10, x + 119, 128), 20, fill=222)
        d.rounded_rectangle((x + 18, 18, x + 110, 60), 14, fill=242)
        d.line((x + 24, 84, x + 104, 84), fill=196, width=5)
        d.rounded_rectangle((x + 9, 112, x + 119, 158), 12, fill=176)
        d.rectangle((x + 14, 140, x + 114, 158), fill=112)
        d.rectangle((x + 54, 158, x + 74, 192), fill=62)
    big = big.filter(ImageFilter.GaussianBlur(1.6)).resize((512, 96), Image.LANCZOS)
    return big.convert("RGB")


def seat_mix(share: float, seed: int, other=(0.16, 0.16, 0.18), seats=32) -> Image.Image:
    """A longer run of seats where `share` of them have another colour. The material needs `"seats": 32`."""
    card = np.asarray(seat_card().resize((256, 48), Image.LANCZOS), float)
    card = np.tile(card, (1, seats // 8, 1))
    swap = np.zeros(seats, bool)
    swap[np.random.default_rng(seed).permutation(seats)[: round(share * seats)]] = True
    tint = np.where(swap[:, None], np.asarray(other), 1.0).repeat(256 // 8, 0)
    return Image.fromarray(np.clip(card * tint[None], 0, 255).astype("u1"))


def aisle_steps() -> Image.Image:
    """Two steps with a painted nosing each, seen from above and in front."""
    n = noise((128, 128), 8, 5)
    v = 0.62 + n * 0.16
    rgb = np.stack([v * 1.0, v * 0.985, v * 0.94], -1)
    paint = np.array([0.93, 0.80, 0.42])
    for top in (0, 64):
        rgb[top + 40 : top + 64] *= 0.52
        rgb[top + 30 : top + 40] = paint * (0.86 + n[top + 30 : top + 40, :, None] * 0.2)
    rgb[:, :7] = paint * 0.9
    rgb[:, -7:] = paint * 0.9
    return Image.fromarray(np.clip(rgb * 255, 0, 255).astype("u1"))


def concrete() -> Image.Image:
    n = noise((256, 256), 6, 11)
    v = 0.80 + (n - 0.5) * 0.24
    v += (np.random.default_rng(3).random((256, 256)) - 0.5) * 0.05
    # Panel joints, and rain marks under them.
    for at in (0, 128):
        v[at : at + 2] *= 0.72
        v[:, at : at + 2] *= 0.78
        v[at + 2 : at + 40] *= np.linspace(0.93, 1, 38)[:, None]
    return grey(v)


def ribbed(count=8, depth=0.2, size=128, seed=21) -> Image.Image:
    """Upright ribs of profiled metal sheet."""
    x = np.arange(size) / size * count
    f = x - np.floor(x)
    v = np.where(f < 0.16, 1.0, np.where(f < 0.24, 1.0 - depth * 1.5, 0.93 - depth * 0.4 * np.sin(f * math.pi)))
    v = np.repeat(v[None], size, 0) * (0.94 + noise((size, size), 4, seed) * 0.12)
    v[:2] *= 0.8
    return grey(v)


def louvres(count=8) -> Image.Image:
    """Level slats with a shadow under each."""
    size = 128
    y = np.arange(size) / size * count
    f = y - np.floor(y)
    v = np.where(f < 0.62, 1.0 - f * 0.25, 0.42 + (f - 0.62) * 0.3)
    v = np.repeat(v[:, None], size, 1) * (0.95 + noise((size, size), 4, 8) * 0.1)
    v[:, :3] *= 0.72
    return grey(v)


def bricks(seed=2) -> Image.Image:
    """Stretcher bond, 12 bricks by 36 courses."""
    rng = np.random.default_rng(seed)
    size = 512
    out = np.full((size, size), 0.74)
    bw, bh = size / 12, size / 36
    for row in range(36):
        for col in range(-1, 13):
            x0 = (col + (0.5 if row % 2 else 0)) * bw
            tone = 0.80 + rng.normal(0, 0.075)
            if col in (-1, 12):
                tone = 0.80
            y0, y1 = int(row * bh) + 1, int((row + 1) * bh) - 1
            a, b = int(max(0, x0 + 1.5)), int(min(size, x0 + bw - 1))
            if b > a:
                out[y0 : y1 + 1, a:b] = tone
    out *= 0.93 + noise((size, size), 4, 4) * 0.14
    return grey(out)


def curtain_wall(cols=4, rows=3, lit=False, seed=9) -> Image.Image:
    """Panes in thin frames. `lit` gives the same panes with the lights on, for the night."""
    rng = np.random.default_rng(seed)
    w, h = 256, 192
    im = Image.new("RGB", (w, h), (12, 12, 13) if lit else (150, 156, 162))
    d = ImageDraw.Draw(im)
    for r in range(rows):
        for c in range(cols):
            x0, y0 = c * w // cols + 4, r * h // rows + 4
            x1, y1 = (c + 1) * w // cols - 4, (r + 1) * h // rows - 4
            t = rng.uniform(0.35, 1.0)
            if lit:
                on = rng.random() < 0.72
                col = (int(255 * t), int(226 * t), int(176 * t)) if on else (26, 30, 36)
                d.rectangle((x0, y0, x1, y1), fill=col)
            else:
                for y in range(y0, y1 + 1):
                    k = (y - y0) / max(1, y1 - y0)
                    s = 0.55 + 0.35 * (1 - k) + 0.12 * t
                    d.line((x0, y, x1, y), fill=(int(86 * s), int(108 * s), int(126 * s)))
    return im.filter(ImageFilter.GaussianBlur(0.6))


def windows(cols: int, rows: int, wall=(200, 200, 200), pane=(52, 62, 74), size=(256, 256), frame=(236, 236, 236), door=False, seed=4) -> Image.Image:
    """A house or office front: panes in a plain wall."""
    rng = np.random.default_rng(seed)
    im = Image.new("RGB", (size[0] * 2, size[1] * 2), wall)
    d = ImageDraw.Draw(im)
    cw, ch = im.width / cols, im.height / rows
    for r in range(rows):
        for c in range(cols):
            x0, y0 = c * cw + cw * 0.24, r * ch + ch * 0.2
            x1, y1 = (c + 1) * cw - cw * 0.24, (r + 1) * ch - ch * 0.24
            if door and r == rows - 1 and c == cols - 1:
                d.rectangle((x0, y0 - ch * 0.04, x1, (r + 1) * ch), fill=(238, 238, 236))
                d.rectangle((x0 + 7, y0 + 4, x1 - 7, (r + 1) * ch), fill=(96, 28, 30))
                continue
            d.rectangle((x0, y0, x1, y1), fill=frame)
            k = rng.uniform(0.75, 1.3)
            d.rectangle((x0 + 5, y0 + 5, x1 - 5, y1 - 5), fill=tuple(int(min(255, p * k)) for p in pane))
            d.line(((x0 + x1) / 2, y0, (x0 + x1) / 2, y1), fill=frame, width=4)
    return im.resize(size, Image.LANCZOS)


def floors(rows=4, cols=16, stone=(186, 172, 142), glass=(62, 82, 78)) -> Image.Image:
    """Storeys of glass behind thin upright fins, with a band of stone between them."""
    rng = np.random.default_rng(14)
    im = Image.new("RGB", (256, 256), stone)
    d = ImageDraw.Draw(im)
    h, w = 256 / rows, 256 / cols
    for r in range(rows):
        d.rectangle((0, r * h + h * 0.24, 256, (r + 1) * h - 3), fill=(38, 46, 46))
        for c in range(cols):
            k = rng.uniform(0.7, 1.35)
            d.rectangle((c * w + 2, r * h + h * 0.28, (c + 1) * w - 2, (r + 1) * h - 6), fill=tuple(int(min(255, g * k)) for g in glass))
            d.line((c * w, r * h + h * 0.24, c * w, (r + 1) * h - 3), fill=tuple(int(v * 0.9) for v in stone), width=2)
    return im


def slates() -> Image.Image:
    size = 128
    v = np.zeros((size, size))
    rng = np.random.default_rng(12)
    for row in range(16):
        for col in range(9):
            x0 = int((col - (0.5 if row % 2 else 0)) * size / 8)
            v[row * 8 : row * 8 + 8, max(0, x0) : max(0, x0 + 16)] = 0.72 + rng.uniform(-0.09, 0.09)
        v[row * 8 + 7] *= 0.7
    return grey(v)


def paving(seed=17) -> Image.Image:
    size = 256
    rng = np.random.default_rng(seed)
    v = np.repeat(np.repeat(rng.uniform(0.78, 0.94, (16, 8)), 16, 0), 32, 1)
    v[::16] *= 0.84
    v[:, ::32] *= 0.86
    return grey(v * (0.9 + noise((size, size), 5, 18) * 0.2))


def rough(seed=31, low=0.7, high=1.0, cells=8) -> Image.Image:
    """Tarmac, grass and anything else that only needs grain."""
    n = noise((256, 256), cells, seed)
    g = np.random.default_rng(seed).random((256, 256))
    return grey(low + (high - low) * (n * 0.75 + g * 0.25))


def solar() -> Image.Image:
    im = Image.new("RGB", (128, 128), (150, 156, 164))
    d = ImageDraw.Draw(im)
    for r in range(2):
        for c in range(4):
            d.rectangle((c * 32 + 2, r * 64 + 2, c * 32 + 29, r * 64 + 61), fill=(24, 30, 48))
            for k in (1, 2, 3):
                d.line((c * 32 + 2, r * 64 + k * 16, c * 32 + 29, r * 64 + k * 16), fill=(44, 52, 74))
    return im


def framed_panels(cols=4) -> Image.Image:
    """See-through roof sheets between thin bars."""
    size = 128
    v = np.full((size, size), 0.92) * (0.92 + noise((size, size), 3, 41) * 0.16)
    for c in range(cols):
        x = c * size // cols
        v[:, x : x + 4] = 0.45
    v[:4] = 0.55
    return grey(v)


def box_fronts() -> Image.Image:
    """Hospitality boxes seen from the pitch: glass doors and a dim room behind."""
    im = Image.new("RGB", (256, 96), (30, 32, 36))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(6)
    for c in range(4):
        x = c * 64
        t = rng.uniform(0.8, 1.2)
        for y in range(8, 90):
            k = 1 - (y - 8) / 100
            d.line((x + 3, y, x + 60, y), fill=(int(84 * t * k), int(92 * t * k), int(100 * t * k)))
        d.rectangle((x + 3, 60, x + 60, 90), fill=(30, 30, 33))
        d.line((x + 32, 8, x + 32, 90), fill=(170, 174, 178), width=2)
        d.rectangle((x, 0, x + 2, 96), fill=(196, 198, 200))
    d.rectangle((0, 0, 256, 7), fill=(150, 152, 156))
    return im


def box_lights() -> Image.Image:
    im = Image.new("RGB", (256, 96), (0, 0, 0))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(6)
    for c in range(4):
        x = c * 64
        t = rng.uniform(0.7, 1.1)
        for y in range(10, 74):
            k = 1 - abs(y - 24) / 80
            d.line((x + 4, y, x + 59, y), fill=(int(250 * t * k) % 256, int(212 * t * k), int(158 * t * k)))
    return im


def board() -> Image.Image:
    """A dark placeholder. The game paints its own sponsors and scores over it."""
    im = Image.new("RGB", (64, 16), (10, 18, 34))
    ImageDraw.Draw(im).line((0, 14, 64, 14), fill=(40, 62, 96), width=2)
    return im


def standard() -> dict[str, Image.Image]:
    return {
        "seat_card": seat_card(),
        "aisle_steps": aisle_steps(),
        "concrete": concrete(),
        "ribbed": ribbed(),
        "louvres": louvres(),
        "bricks": bricks(),
        "curtain_wall": curtain_wall(),
        "curtain_wall_lit": curtain_wall(lit=True),
        "slates": slates(),
        "paving": paving(),
        "tarmac": rough(31, 0.72, 1.0),
        "grass": rough(37, 0.6, 1.05, 12),
        "solar": solar(),
        "framed_panels": framed_panels(),
        "box_fronts": box_fronts(),
        "box_lights": box_lights(),
        "board": board(),
    }
