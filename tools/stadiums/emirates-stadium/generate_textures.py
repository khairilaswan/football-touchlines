#!/usr/bin/env python3
"""
Procedural Texture Generator for Emirates Stadium (Arsenal FC) 3D Blender Model.
Produces 15 crisp, reference-grounded PNG textures under ./textures/.
"""

import math
import os
import random
from PIL import Image, ImageDraw, ImageFont

OUT_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "textures")
os.makedirs(OUT_DIR, exist_ok=True)


def load_font(size: int, bold: bool = True):
    candidates = (
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        ]
        if bold
        else [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ]
    )
    for path in candidates:
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def draw_cannon_silhouette(draw, cx, cy, scale, color, pointing_right=True):
    """Draws a crisp stylized Arsenal cannon silhouette centered at (cx, cy)."""
    s = scale
    d = 1.0 if pointing_right else -1.0

    # Tapered cannon barrel
    barrel = [
        (cx - d * 1.15 * s, cy - 0.16 * s),
        (cx + d * 1.35 * s, cy - 0.09 * s),
        (cx + d * 1.35 * s, cy + 0.09 * s),
        (cx - d * 1.15 * s, cy + 0.18 * s),
    ]
    draw.polygon(barrel, fill=color)
    # Breech knob & muzzle ring
    draw.ellipse([cx - d * 1.28 * s - 0.12 * s, cy - 0.12 * s, cx - d * 1.28 * s + 0.12 * s, cy + 0.12 * s], fill=color)
    draw.rectangle(
        [
            min(cx + d * 1.22 * s, cx + d * 1.40 * s),
            cy - 0.14 * s,
            max(cx + d * 1.22 * s, cx + d * 1.40 * s),
            cy + 0.14 * s,
        ],
        fill=color,
    )
    # Gun carriage trail sloping down-back
    trail = [
        (cx - d * 0.20 * s, cy + 0.08 * s),
        (cx + d * 0.35 * s, cy + 0.08 * s),
        (cx - d * 0.85 * s, cy + 0.62 * s),
        (cx - d * 1.15 * s, cy + 0.62 * s),
    ]
    draw.polygon(trail, fill=color)
    # Spoked gun wheel
    wx, wy = cx + d * 0.12 * s, cy + 0.34 * s
    wr = 0.34 * s
    draw.ellipse([wx - wr, wy - wr, wx + wr, wy + wr], outline=color, width=max(2, int(0.08 * s)))
    draw.ellipse([wx - 0.09 * s, wy - 0.09 * s, wx + 0.09 * s, wy + 0.09 * s], fill=color)
    for k in range(8):
        ang = k * math.pi / 4.0
        draw.line(
            [wx, wy, wx + wr * math.cos(ang), wy + wr * math.sin(ang)],
            fill=color,
            width=max(2, int(0.045 * s)),
        )


def draw_arsenal_shield(draw, cx, cy, s, outline_gold=(214, 174, 62)):
    """Draws a crisp Arsenal-inspired red/navy/gold crest shield centered at (cx, cy)."""
    def shield_poly(sc):
        return [
            (cx - 0.82 * sc, cy - 0.96 * sc),
            (cx + 0.82 * sc, cy - 0.96 * sc),
            (cx + 0.82 * sc, cy + 0.05 * sc),
            (cx + 0.56 * sc, cy + 0.62 * sc),
            (cx, cy + 1.04 * sc),
            (cx - 0.56 * sc, cy + 0.62 * sc),
            (cx - 0.82 * sc, cy + 0.05 * sc),
        ]

    # Outer gold border, dark navy band, crisp white inner border, Arsenal crimson fill
    draw.polygon(shield_poly(s * 1.04), fill=outline_gold)
    draw.polygon(shield_poly(s * 0.96), fill=(18, 42, 102))
    draw.polygon(shield_poly(s * 0.88), fill=(248, 248, 250))
    draw.polygon(shield_poly(s * 0.82), fill=(208, 16, 26))
    # Subtle darker right half (classic Arsenal crest split!)
    right_half = [
        (cx, cy - 0.96 * s * 0.82),
        (cx + 0.82 * s * 0.82, cy - 0.96 * s * 0.82),
        (cx + 0.82 * s * 0.82, cy + 0.05 * s * 0.82),
        (cx + 0.56 * s * 0.82, cy + 0.62 * s * 0.82),
        (cx, cy + 1.04 * s * 0.82),
    ]
    draw.polygon(right_half, fill=(176, 12, 22))

    # "Arsenal" wordmark at top of shield
    fnt = load_font(max(16, int(s * 0.28)), bold=True)
    bb = draw.textbbox((0, 0), "Arsenal", font=fnt)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text((cx - tw // 2, int(cy - 0.64 * s) - bb[1]), "Arsenal", fill=(252, 252, 255), font=fnt)

    # Gold cannon centered in shield
    draw_cannon_silhouette(draw, cx + 0.02 * s, cy + 0.08 * s, s * 0.42, (238, 206, 106), pointing_right=True)


def generate_pitch_turf():
    """
    Emirates Stadium GrassMaster pitch (105m N-S x 68m E-W inside 115m x 78m grass apron).
    UV mapping: u -> X (-39..+39, East-West 78m), v -> Y (-57.5..+57.5, North-South 115m).
    """
    W, H = 1536, 2048
    img = Image.new("RGB", (W, H), (30, 88, 30))
    draw = ImageDraw.Draw(img)

    total_x, total_y = 78.0, 115.0
    pitch_x, pitch_y = 68.0, 105.0

    def wx(x):
        return int(((x + total_x * 0.5) / total_x) * W)

    def wy(y):
        # PIL y=0 is top (v=1 -> +Y North), y=H is bottom (v=0 -> -Y South)
        return int(((total_y * 0.5 - y) / total_y) * H)

    # 18 crisp horizontal mowed stripes across North-South length (just like Emirates pitch_2024.jpg!)
    n_stripes = 18
    stripe_m = pitch_y / n_stripes
    for i in range(n_stripes):
        y0 = -pitch_y * 0.5 + i * stripe_m
        y1 = y0 + stripe_m
        col = (44, 118, 38) if i % 2 == 0 else (34, 102, 32)
        draw.rectangle([wx(-37.0), wy(y1), wx(37.0), wy(y0)], fill=col)

    # Subtle grass grain
    rng = random.Random(2006)
    px = img.load()
    for _ in range(90000):
        rx = rng.randint(0, W - 1)
        ry = rng.randint(0, H - 1)
        r, g, b = px[rx, ry]
        d = rng.randint(-8, 8)
        px[rx, ry] = (max(0, min(255, r + d)), max(0, min(255, g + d)), max(0, min(255, b + d)))

    # Crisp regulation FIFA white pitch markings (North-South)
    lw = 5
    white = (244, 246, 244)
    hx, hy = pitch_x * 0.5, pitch_y * 0.5

    # Outer touchlines & goal lines
    draw.rectangle([wx(-hx), wy(hy), wx(hx), wy(-hy)], outline=white, width=lw)
    # Halfway line
    draw.line([wx(-hx), wy(0), wx(hx), wy(0)], fill=white, width=lw)

    # Center circle (R = 9.15m) & center spot
    rx_c = int((9.15 / total_x) * W)
    ry_c = int((9.15 / total_y) * H)
    cx, cy = wx(0), wy(0)
    draw.ellipse([cx - rx_c, cy - ry_c, cx + rx_c, cy + ry_c], outline=white, width=lw)
    draw.ellipse([cx - 6, cy - 6, cx + 6, cy + 6], fill=white)

    # Penalty areas, 6-yard boxes, penalty spots, penalty arcs (North +Y & South -Y)
    for sgn in (1, -1):
        gy = sgn * hy
        py_box = sgn * (hy - 16.5)
        py_6 = sgn * (hy - 5.5)
        y_top, y_bot = min(wy(gy), wy(py_box)), max(wy(gy), wy(py_box))
        draw.rectangle([wx(-20.16), y_top, wx(20.16), y_bot], outline=white, width=lw)

        y6_top, y6_bot = min(wy(gy), wy(py_6)), max(wy(gy), wy(py_6))
        draw.rectangle([wx(-9.16), y6_top, wx(9.16), y6_bot], outline=white, width=lw)

        ps_y = wy(sgn * (hy - 11.0))
        draw.ellipse([cx - 5, ps_y - 5, cx + 5, ps_y + 5], fill=white)
        bbox = [cx - rx_c, ps_y - ry_c, cx + rx_c, ps_y + ry_c]
        if sgn == 1:
            # North penalty arc opens downward (+Y -> toward 0)
            draw.arc(bbox, start=37, end=143, fill=white, width=lw)
        else:
            # South penalty arc opens upward (-Y -> toward 0)
            draw.arc(bbox, start=217, end=323, fill=white, width=lw)

    # Corner arcs (R = 1.0m)
    rcx = int((1.5 / total_x) * W)
    rcy = int((1.5 / total_y) * H)
    for sx, sy, a0, a1 in [
        (-1, 1, 0, 90),
        (1, 1, 90, 180),
        (1, -1, 180, 270),
        (-1, -1, 270, 360),
    ]:
        ccx, ccy = wx(sx * hx), wy(sy * hy)
        draw.arc([ccx - rcx, ccy - rcy, ccx + rcx, ccy + rcy], start=a0, end=a1, fill=white, width=lw)

    out = os.path.join(OUT_DIR, "pitch_turf.png")
    img.save(out, "PNG")
    print("Saved", out)


def draw_arsenal_seats_base(W, H, n_rows, aisles, base_red=(192, 26, 30)):
    """Draws realistic Arsenal Emirates red plastic seats with subtle darker row steps & light grey stairs."""
    img = Image.new("RGB", (W, H), (26, 26, 30))
    draw = ImageDraw.Draw(img)
    rng = random.Random(1886)

    row_h = H / n_rows
    seat_w = max(6, W // 180)
    for r in range(n_rows):
        y0 = int(r * row_h)
        y1 = int((r + 1) * row_h)
        # Concrete step shadow strip
        draw.rectangle([0, y0, W, y0 + max(2, int(row_h * 0.22))], fill=(32, 32, 36))
        sy0 = y0 + max(2, int(row_h * 0.22))
        sy1 = y1 - 1
        for x in range(0, W, seat_w):
            dv = rng.randint(-12, 12)
            col = (
                max(0, min(255, base_red[0] + dv)),
                max(0, min(255, base_red[1] + dv // 2)),
                max(0, min(255, base_red[2] + dv // 2)),
            )
            draw.rectangle([x + 1, sy0, min(W - 1, x + seat_w - 2), sy1], fill=col)

    # Crisp pale-grey vertical stair aisles
    aw = max(8, W // 72)
    for u in aisles:
        ax = int(u * W)
        draw.rectangle([ax - aw // 2, 0, ax + aw // 2, H], fill=(178, 180, 184))
        for r in range(n_rows):
            yy = int(r * row_h)
            draw.line([ax - aw // 2, yy, ax + aw // 2, yy], fill=(120, 124, 130), width=2)

    return img


def generate_east_lower_cannon_seats():
    """
    Emirates Stadium East Stand Lower Tier (pitch_2024.jpg!):
    Vibrant Arsenal red seats featuring the iconic giant WHITE ARSENAL CANNON mosaic!
    """
    W, H = 2048, 512
    n_rows = 22
    aisles = [0.06, 0.18, 0.30, 0.42, 0.58, 0.70, 0.82, 0.94]
    img = draw_arsenal_seats_base(W, H, n_rows, aisles, base_red=(196, 26, 30))

    # Render giant cannon mask and quantize onto individual white seats!
    mask = Image.new("L", (W, H), 0)
    mdraw = ImageDraw.Draw(mask)
    # Huge white cannon spanning u = 0.28..0.72 across rows 4..18 (pointing left like pitch_2024.jpg!)
    draw_cannon_silhouette(mdraw, W * 0.50, H * 0.44, H * 0.46, 255, pointing_right=False)

    px = img.load()
    mpx = mask.load()
    row_h = H / n_rows
    seat_w = max(6, W // 180)
    for r in range(n_rows):
        y0 = int(r * row_h)
        y1 = int((r + 1) * row_h)
        sy0 = y0 + max(2, int(row_h * 0.22))
        sy1 = y1 - 1
        yc = (sy0 + sy1) // 2
        for x in range(0, W, seat_w):
            xc = min(W - 1, x + seat_w // 2)
            if mpx[xc, yc] > 128:
                for yy in range(sy0, sy1):
                    for xx in range(x + 1, min(W - 1, x + seat_w - 1)):
                        px[xx, yy] = (242, 244, 248)

    out = os.path.join(OUT_DIR, "east_lower_cannon_seats.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_standard_arsenal_seats():
    W, H = 1024, 512
    aisles = [0.09, 0.25, 0.42, 0.58, 0.75, 0.91]
    img = draw_arsenal_seats_base(W, H, 18, aisles, base_red=(188, 24, 28))
    out = os.path.join(OUT_DIR, "seats_arsenal_red.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_club_level_fascia_lower():
    """Sleek crisp white/red Emirates Club Level lower tier fascia (pitch_2024.jpg!)."""
    W, H = 2048, 128
    img = Image.new("RGB", (W, H), (242, 244, 246))
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 10], fill=(198, 18, 26))
    draw.rectangle([0, H - 12, W, H], fill=(28, 30, 34))

    fnt = load_font(44, bold=True)
    fnt_sm = load_font(34, bold=True)
    items = [
        ("Emirates  FLY BETTER", fnt, 380, (198, 18, 26)),
        ("Arsenal.com", fnt_sm, 1024, (24, 26, 30)),
        ("Emirates  FLY BETTER", fnt, 1668, (198, 18, 26)),
    ]
    for txt, f, cx, col in items:
        bb = draw.textbbox((0, 0), txt, font=f)
        tw, th = bb[2] - bb[0], bb[3] - bb[1]
        draw.text((cx - tw // 2, (H - th) // 2 - bb[1]), txt, fill=col, font=f)

    out = os.path.join(OUT_DIR, "club_level_fascia_lower.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_club_level_fascia_upper():
    """Iconic Emirates Stadium red/gold upper tier heritage & trophy honours fascia (pitch_2024.jpg!)."""
    W, H = 2048, 128
    img = Image.new("RGB", (W, H), (176, 16, 22))
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 10], fill=(224, 184, 62))
    draw.rectangle([0, H - 10, W, H], fill=(24, 24, 28))

    fnt = load_font(36, bold=True)
    text = "1931  •  1971  •  1989  •  1998  •  2002  •  2004  THE INVINCIBLES  •  VICTORIA CONCORDIA CRESCIT"
    bb = draw.textbbox((0, 0), text, font=fnt)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), text, fill=(250, 248, 242), font=fnt)

    out = os.path.join(OUT_DIR, "club_level_fascia_upper.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_led_perimeter():
    W, H = 2048, 128
    img = Image.new("RGB", (W, H), (186, 14, 22))
    draw = ImageDraw.Draw(img)
    for x in range(W):
        t = 0.5 + 0.5 * math.sin(x / W * math.pi * 6)
        col = (int(164 + 46 * t), int(12 + 12 * t), int(18 + 14 * t))
        draw.line([x, 0, x, H], fill=col)
    draw.rectangle([0, 0, W, 8], fill=(250, 250, 252))
    draw.rectangle([0, H - 8, W, H], fill=(250, 250, 252))

    fnt = load_font(40, bold=True)
    txt = "EMIRATES FLY BETTER   •   ARSENAL   •   VISIT RWANDA   •   VICTORIA CONCORDIA CRESCIT"
    bb = draw.textbbox((0, 0), txt, font=fnt)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), txt, fill=(255, 255, 255), font=fnt)

    out = os.path.join(OUT_DIR, "led_perimeter.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_exec_boxes_glass():
    """Continuous Emirates Stadium Club Level / Executive Box smoked glass with mullions & warm lights."""
    W, H = 2048, 256
    img = Image.new("RGB", (W, H), (18, 22, 26))
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 22], fill=(28, 30, 34))
    draw.rectangle([0, H - 22, W, H], fill=(28, 30, 34))

    n_boxes = 18
    bw = W // n_boxes
    for i in range(n_boxes):
        x0, x1 = i * bw, (i + 1) * bw
        for y in range(22, H - 22):
            t = (y - 22) / (H - 44)
            if t < 0.26:
                g = 1.0 - abs(t - 0.13) / 0.13
                col = (int(46 + 132 * g), int(38 + 90 * g), int(28 + 38 * g))
            else:
                col = (int(24 + 16 * (1.0 - t)), int(28 + 16 * (1.0 - t)), int(32 + 14 * (1.0 - t)))
            draw.line([x0 + 5, y, x1 - 5, y], fill=col)
        draw.rectangle([x0, 0, x0 + 5, H], fill=(14, 16, 20))
        draw.rectangle([x1 - 5, 0, x1, H], fill=(14, 16, 20))
        mid = (x0 + x1) // 2
        draw.rectangle([mid - 2, 22, mid + 2, H - 22], fill=(22, 24, 28))

    out = os.path.join(OUT_DIR, "exec_boxes_glass.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_emirates_core_header():
    """
    Iconic Emirates Stadium dark charcoal horizontal-louvre core header carrying
    bold illuminated red 'EMIRATES STADIUM' block letters (roof_detail.jpg & exterior_front.jpg!).
    """
    W, H = 2048, 256
    img = Image.new("RGB", (W, H), (26, 28, 32))
    draw = ImageDraw.Draw(img)
    # Crisp horizontal dark architectural louvre slats!
    for y in range(0, H, 10):
        draw.rectangle([0, y, W, y + 4], fill=(40, 42, 46))
        draw.rectangle([0, y + 4, W, y + 8], fill=(18, 20, 24))

    fnt = load_font(124, bold=True)
    txt = "E M I R A T E S   S T A D I U M"
    bb = draw.textbbox((0, 0), txt, font=fnt)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    # Crisp dark depth shadow + glowing Arsenal red lettering!
    draw.text(((W - tw) // 2 + 5, (H - th) // 2 - bb[1] + 5), txt, fill=(10, 10, 12), font=fnt)
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), txt, fill=(236, 24, 30), font=fnt)

    out = os.path.join(OUT_DIR, "emirates_core_header.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_concrete_panel_base(W, H):
    """Architectural fair-faced pale concrete panel grid matching Populous Emirates cores."""
    img = Image.new("RGB", (W, H), (168, 166, 160))
    draw = ImageDraw.Draw(img)
    rng = random.Random(2006)
    pw, ph = 128, 128
    for y in range(0, H, ph):
        for x in range(0, W, pw):
            dv = rng.randint(-8, 8)
            col = (168 + dv, 166 + dv, 160 + dv)
            draw.rectangle([x + 2, y + 2, x + pw - 2, y + ph - 2], fill=col)
            # Subtle architectural form-tie dimples
            for tx, ty in [(x + 24, y + 32), (x + pw - 24, y + 32), (x + 24, y + ph - 32), (x + pw - 24, y + ph - 32)]:
                draw.ellipse([tx - 3, ty - 3, tx + 3, ty + 3], fill=(134, 132, 128))
    return img


def generate_core_concrete_crest():
    """
    Signature Emirates Stadium Exterior Concrete Core Facade (exterior_front.jpg!):
    Pale fair-faced concrete panel with recessed vertical staircase glazing slots and
    huge centered red-white-gold Arsenal Crest Shield!
    """
    W, H = 1024, 1024
    img = generate_concrete_panel_base(W, H)
    draw = ImageDraw.Draw(img)

    # Left glazed stairwell slot showing red diagonal stair flight (just like exterior_front.jpg!)
    draw.rectangle([104, 156, 248, 868], fill=(82, 74, 72), outline=(92, 90, 86), width=6)
    for sy in range(220, 840, 140):
        draw.line([110, sy, 242, sy + 95], fill=(186, 28, 34), width=10)
        draw.line([110, sy + 18, 242, sy + 113], fill=(210, 210, 214), width=4)

    # Right pair of narrow architectural stairwell slots
    for sx0 in [784, 864]:
        draw.rectangle([sx0, 156, sx0 + 44, 868], fill=(74, 70, 68), outline=(92, 90, 86), width=4)
        for sy in range(240, 820, 160):
            draw.line([sx0 + 4, sy, sx0 + 40, sy + 64], fill=(182, 26, 32), width=6)

    # Massive iconic Arsenal Crest Shield centered on concrete core!
    draw_arsenal_shield(draw, 512, 512, 255)

    out = os.path.join(OUT_DIR, "arsenal_core_concrete_crest.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_core_mural_1886():
    """
    Modern Emirates Stadium exterior heritage artwork core wrap (from_bridge_2024.jpg & henry_podium.jpg!):
    Bold Arsenal red & cream architectural mural ('1886' + giant Arsenal shield + 'VICTORIA CONCORDIA CRESCIT').
    """
    W, H = 1024, 1024
    img = Image.new("RGB", (W, H), (192, 20, 28))
    draw = ImageDraw.Draw(img)

    # Diagonal dynamic heritage stripes in deep crimson & warm cream
    for i in range(-4, 14):
        x = i * 96
        draw.polygon([(x, 0), (x + 42, 0), (x - 160, H), (x - 202, H)], fill=(162, 14, 22))

    # Top & bottom crisp cream/gold framing bands
    draw.rectangle([0, 0, W, 68], fill=(242, 236, 222))
    draw.rectangle([0, H - 84, W, H], fill=(242, 236, 222))
    draw.rectangle([0, 68, W, 80], fill=(214, 174, 62))
    draw.rectangle([0, H - 96, W, H - 84], fill=(214, 174, 62))

    f_top = load_font(44, bold=True)
    f_huge = load_font(220, bold=True)
    f_bot = load_font(38, bold=True)

    for txt, y, fnt, col in [
        ("ARSENAL FOOTBALL CLUB", 12, f_top, (186, 18, 24)),
        ("1886", 120, f_huge, (246, 242, 234)),
        ("VICTORIA CONCORDIA CRESCIT", H - 64, f_bot, (22, 26, 36)),
    ]:
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw = bb[2] - bb[0]
        draw.text(((W - tw) // 2, y - bb[1]), txt, fill=col, font=fnt)

    # Centered Arsenal crest shield overlapping lower half
    draw_arsenal_shield(draw, 512, 650, 215)

    out = os.path.join(OUT_DIR, "arsenal_core_mural_1886.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_clock_end_clock():
    """Iconic circular Arsenal Clock End Clock mounted on the South roof truss (clock_end.jpg!)."""
    S = 512
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    cx, cy = S // 2, S // 2

    # Metallic silver outer rim, bold white clock face, crimson inner ring
    draw.ellipse([10, 10, S - 10, S - 10], fill=(168, 174, 182, 255))
    draw.ellipse([26, 26, S - 26, S - 26], fill=(246, 246, 248, 255), outline=(28, 30, 34, 255), width=6)
    draw.ellipse([122, 122, S - 122, S - 122], outline=(196, 20, 26, 255), width=5)

    f_num = load_font(40, bold=True)
    for h in range(1, 13):
        ang = math.radians(h * 30 - 90)
        nx = cx + 178 * math.cos(ang)
        ny = cy + 178 * math.sin(ang)
        txt = str(h)
        bb = draw.textbbox((0, 0), txt, font=f_num)
        tw, th = bb[2] - bb[0], bb[3] - bb[1]
        draw.text((nx - tw / 2, ny - th / 2 - bb[1]), txt, fill=(22, 24, 28, 255), font=f_num)

    # Classic "ARSENAL" label + small red cannon inside dial
    f_lbl = load_font(24, bold=True)
    bb = draw.textbbox((0, 0), "ARSENAL", font=f_lbl)
    tw = bb[2] - bb[0]
    draw.text((cx - tw // 2, 152 - bb[1]), "ARSENAL", fill=(192, 18, 24, 255), font=f_lbl)
    draw_cannon_silhouette(draw, cx, 326, 44, (192, 18, 24, 255), pointing_right=True)

    # Classic matchday clock hands (approx 3:40 / 4:40 like clock_end.jpg!)
    ang_h = math.radians(3.67 * 30 - 90)
    ang_m = math.radians(40 * 6 - 90)
    draw.line([cx, cy, cx + 104 * math.cos(ang_h), cy + 104 * math.sin(ang_h)], fill=(20, 22, 26, 255), width=16)
    draw.line([cx, cy, cx + 148 * math.cos(ang_m), cy + 148 * math.sin(ang_m)], fill=(20, 22, 26, 255), width=11)
    draw.ellipse([cx - 16, cy - 16, cx + 16, cy + 16], fill=(20, 22, 26, 255))

    out = os.path.join(OUT_DIR, "clock_end_clock.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_scoreboard():
    """Emirates Stadium giant corner HD LED scoreboard."""
    W, H = 1024, 512
    img = Image.new("RGB", (W, H), (14, 16, 22))
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 92], fill=(196, 18, 26))
    draw.rectangle([0, 92, W, 100], fill=(226, 188, 64))
    draw.rectangle([0, H - 64, W, H], fill=(146, 14, 20))

    f_hdr = load_font(42, bold=True)
    f_team = load_font(86, bold=True)
    f_score = load_font(104, bold=True)
    f_sub = load_font(32, bold=True)

    def center_text(y, txt, fnt, col=(250, 252, 255)):
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw = bb[2] - bb[0]
        draw.text(((W - tw) // 2, y - bb[1]), txt, fill=col, font=fnt)

    center_text(20, "EMIRATES STADIUM  •  NORTH LONDON", f_hdr)
    draw.rounded_rectangle([42, 148, 326, 372], radius=18, fill=(202, 18, 26))
    draw.rounded_rectangle([698, 148, 982, 372], radius=18, fill=(24, 34, 72))
    draw.rounded_rectangle([352, 138, 672, 382], radius=18, fill=(22, 24, 30), outline=(226, 188, 64), width=4)

    for txt, cx, y, fnt, col in [
        ("ARS", 184, 218, f_team, (255, 255, 255)),
        ("TOT", 840, 218, f_team, (255, 255, 255)),
        ("3 - 1", 512, 206, f_score, (255, 228, 96)),
    ]:
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw = bb[2] - bb[0]
        draw.text((cx - tw // 2, y - bb[1]), txt, fill=col, font=fnt)

    center_text(460, "78:42   •   ATTENDANCE 60,704   •   N7", f_sub, (246, 242, 236))

    out = os.path.join(OUT_DIR, "scoreboard_screen.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_tunnel_canopy():
    """Red arched players' tunnel canopy with crisp white 'Emirates' branding (pitch_2024.jpg foreground!)."""
    W, H = 1024, 512
    img = Image.new("RGB", (W, H), (186, 18, 24))
    draw = ImageDraw.Draw(img)
    for x in range(0, W, 64):
        draw.line([x, 0, x, H], fill=(148, 12, 18), width=4)
    fnt = load_font(92, bold=True)
    txt = "Emirates"
    bb = draw.textbbox((0, 0), txt, font=fnt)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), txt, fill=(250, 250, 252), font=fnt)

    out = os.path.join(OUT_DIR, "tunnel_canopy_emirates.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_spirit_of_highbury():
    """Iconic 'The Spirit of Highbury 1913-2006' brushed steel & monochrome tribute wall (henry_podium.jpg!)."""
    W, H = 2048, 512
    img = Image.new("RGB", (W, H), (146, 150, 156))
    draw = ImageDraw.Draw(img)
    # Top & bottom brushed steel fascia frame
    draw.rectangle([0, 0, W, 72], fill=(166, 170, 176))
    draw.rectangle([0, H - 96, W, H], fill=(154, 158, 164))
    # Photographic mosaic band transitioning from black-and-white archive to Arsenal red modern era!
    rng = random.Random(1913)
    draw.rectangle([0, 72, W, H - 96], fill=(28, 30, 34))
    for i in range(64):
        x0 = i * (W // 64)
        t = i / 63.0
        for row in range(3):
            y0 = 96 + row * 102
            if t < 0.62:
                v = rng.randint(55, 195)
                col = (v, v, v)
            else:
                col = (rng.randint(155, 215), rng.randint(24, 58), rng.randint(28, 56))
            draw.rectangle([x0 + 4, y0, x0 + (W // 64) - 4, y0 + 88], fill=col)

    f_hdr = load_font(34, bold=True)
    txt = "THE SPIRIT OF HIGHBURY   1913 – 2006   •   ARSENAL FOOTBALL CLUB"
    bb = draw.textbbox((0, 0), txt, font=f_hdr)
    tw = bb[2] - bb[0]
    draw.text(((W - tw) // 2, 18 - bb[1]), txt, fill=(36, 38, 42), font=f_hdr)

    out = os.path.join(OUT_DIR, "spirit_of_highbury.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_concrete_architectural():
    img = generate_concrete_panel_base(1024, 1024)
    out = os.path.join(OUT_DIR, "concrete_architectural.png")
    img.save(out, "PNG")
    print("Saved", out)


if __name__ == "__main__":
    generate_pitch_turf()
    generate_east_lower_cannon_seats()
    generate_standard_arsenal_seats()
    generate_club_level_fascia_lower()
    generate_club_level_fascia_upper()
    generate_led_perimeter()
    generate_exec_boxes_glass()
    generate_emirates_core_header()
    generate_core_concrete_crest()
    generate_core_mural_1886()
    generate_clock_end_clock()
    generate_scoreboard()
    generate_tunnel_canopy()
    generate_spirit_of_highbury()
    generate_concrete_architectural()
    print("All 15 Emirates Stadium textures generated successfully!")
