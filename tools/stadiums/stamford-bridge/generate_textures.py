#!/usr/bin/env python3
"""
Procedural high-resolution textures for Stamford Bridge (Chelsea FC).
Generates crisp pitch markings, West Lower 'CHELSEA' seats, standard seating,
fascia ribbons, LED boards, corner scoreboards, exterior signage, crest, and facades.
"""
import math
import os
import random
from PIL import Image, ImageDraw, ImageFont, ImageFilter

OUT_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "textures")
os.makedirs(OUT_DIR, exist_ok=True)


def load_font(size: int, bold: bool = True):
    candidates = (
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            "/usr/share/fonts/truetype/freefont/FreeSansBold.ttf",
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


def generate_pitch_turf():
    """
    2048 x 3072 texture covering the pitch + run-off apron.
    X (width):  76.0m total (-38.0 to +38.0); playing width = 67.5m (-33.75 to +33.75)
    Y (length): 112.0m total (-56.0 to +56.0); playing length = 103.0m (-51.5 to +51.5)
    UV mapping: u=0 -> X=-38.0, u=1 -> X=+38.0; v=0 -> Y=-56.0 (bottom), v=1 -> Y=+56.0 (top)
    Note: PIL y=0 is TOP (v=1, Y=+56.0 North), y=H is BOTTOM (v=0, Y=-56.0 South).
    """
    W_PX, H_PX = 2048, 3072
    TOTAL_X, TOTAL_Y = 76.0, 112.0
    PITCH_W, PITCH_L = 67.5, 103.0

    def wx(xm):
        return (xm + TOTAL_X / 2.0) / TOTAL_X * W_PX

    def wy(ym):
        # ym = +56 -> 0, ym = -56 -> H_PX
        return (TOTAL_Y / 2.0 - ym) / TOTAL_Y * H_PX

    img = Image.new("RGB", (W_PX, H_PX), (36, 98, 30))
    draw = ImageDraw.Draw(img)

    # Subtle outer synthetic apron (slightly darker emerald blue-green around track)
    apron_col = (30, 82, 34)
    draw.rectangle([0, 0, W_PX, H_PX], fill=apron_col)

    # Playing surface + 1.5m natural grass collar
    collar = 1.6
    x0, y0 = wx(-PITCH_W / 2 - collar), wy(PITCH_L / 2 + collar)
    x1, y1 = wx(PITCH_W / 2 + collar), wy(-PITCH_L / 2 - collar)
    draw.rectangle([x0, y0, x1, y1], fill=(56, 126, 36))

    # 18 alternating mowed horizontal grass stripes across pitch length (North-South)
    n_stripes = 18
    stripe_m = PITCH_L / n_stripes
    c_light = (84, 152, 44)
    c_dark = (58, 122, 34)
    for i in range(n_stripes):
        ym_top = PITCH_L / 2 - i * stripe_m
        ym_bot = PITCH_L / 2 - (i + 1) * stripe_m
        col = c_light if i % 2 == 0 else c_dark
        draw.rectangle(
            [wx(-PITCH_W / 2 - 1.2), wy(ym_top), wx(PITCH_W / 2 + 1.2), wy(ym_bot)],
            fill=col,
        )

    # Subtle vertical cross-mow sheen bands (faint)
    overlay = Image.new("RGBA", (W_PX, H_PX), (0, 0, 0, 0))
    od = ImageDraw.Draw(overlay)
    n_v = 12
    vw = PITCH_W / n_v
    for i in range(n_v):
        if i % 2 == 0:
            xm0 = -PITCH_W / 2 + i * vw
            xm1 = xm0 + vw
            od.rectangle([wx(xm0), wy(PITCH_L / 2), wx(xm1), wy(-PITCH_L / 2)], fill=(255, 255, 255, 9))
    img = Image.alpha_composite(img.convert("RGBA"), overlay).convert("RGB")

    # Add realistic organic turf grain noise
    rng = random.Random(1905)
    noise = Image.new("RGB", (W_PX // 2, H_PX // 2))
    npx = noise.load()
    for py in range(H_PX // 2):
        for px in range(W_PX // 2):
            v = rng.randint(114, 142)
            npx[px, py] = (v, v, v)
    noise = noise.resize((W_PX, H_PX), Image.BILINEAR)
    # Softly blend grain
    img = Image.blend(img, noise, 0.075)

    draw = ImageDraw.Draw(img)
    line_col = (242, 245, 242)
    lw = max(4, int(0.14 / TOTAL_X * W_PX))  # ~14cm white lines (crisp at aerial distance)

    # Outer touchlines and goal lines
    draw.rectangle(
        [wx(-PITCH_W / 2), wy(PITCH_L / 2), wx(PITCH_W / 2), wy(-PITCH_L / 2)],
        outline=line_col,
        width=lw,
    )

    # Halfway line
    draw.line([wx(-PITCH_W / 2), wy(0), wx(PITCH_W / 2), wy(0)], fill=line_col, width=lw)

    # Center circle (R = 9.15m) & center spot
    rc = 9.15
    draw.ellipse([wx(-rc), wy(rc), wx(rc), wy(-rc)], outline=line_col, width=lw)
    sr = 0.35
    draw.ellipse([wx(-sr), wy(sr), wx(sr), wy(-sr)], fill=line_col)

    # Penalty areas (40.32m wide x 16.5m deep), 6-yard boxes (18.32m x 5.5m), penalty spots (11m), D-arcs
    for sign in (1, -1):
        gl = sign * PITCH_L / 2.0
        pa_inner = gl - sign * 16.5
        ga_inner = gl - sign * 5.5
        spot_y = gl - sign * 11.0

        # Penalty box
        y_top, y_bot = min(wy(gl), wy(pa_inner)), max(wy(gl), wy(pa_inner))
        draw.rectangle([wx(-20.16), y_top, wx(20.16), y_bot], outline=line_col, width=lw)

        # 6-yard box
        y_top6, y_bot6 = min(wy(gl), wy(ga_inner)), max(wy(gl), wy(ga_inner))
        draw.rectangle([wx(-9.16), y_top6, wx(9.16), y_bot6], outline=line_col, width=lw)

        # Penalty spot
        draw.ellipse([wx(-sr), wy(spot_y + sr), wx(sr), wy(spot_y - sr)], fill=line_col)

        # Penalty arc (only outside the penalty box)
        # Angle from spot (11m from gl) to box edge (16.5m from gl): delta = 5.5m, R = 9.15m
        ang = math.degrees(math.acos(5.5 / 9.15))  # ~53.05 deg
        bbox = [wx(-9.15), wy(spot_y + 9.15), wx(9.15), wy(spot_y - 9.15)]
        if sign == 1:  # North end: arc opens southward (down in PIL = 90 deg)
            draw.arc(bbox, start=90 - ang, end=90 + ang, fill=line_col, width=lw)
        else:  # South end: arc opens northward (up in PIL = 270 deg)
            draw.arc(bbox, start=270 - ang, end=270 + ang, fill=line_col, width=lw)

        # Corner arcs (R = 1.0m)
        cr = 1.0
        for sx in (-1, 1):
            cx_m = sx * PITCH_W / 2.0
            cy_m = gl
            cbbox = [wx(cx_m - cr), wy(cy_m + cr), wx(cx_m + cr), wy(cy_m - cr)]
            if sign == 1 and sx == -1:
                draw.arc(cbbox, start=0, end=90, fill=line_col, width=lw)
            elif sign == 1 and sx == 1:
                draw.arc(cbbox, start=90, end=180, fill=line_col, width=lw)
            elif sign == -1 and sx == -1:
                draw.arc(cbbox, start=270, end=360, fill=line_col, width=lw)
            else:
                draw.arc(cbbox, start=180, end=270, fill=line_col, width=lw)

    # Technical area markings along East touchline (+X side)
    for ty in (-11.0, 11.0):
        draw.rectangle(
            [wx(PITCH_W / 2 + 1.0), wy(ty + 4.5), wx(PITCH_W / 2 + 3.2), wy(ty - 4.5)],
            outline=(225, 228, 225),
            width=max(2, lw // 2),
        )

    out = os.path.join(OUT_DIR, "pitch_turf.png")
    img.save(out, "PNG")
    print("Saved", out)


def draw_seating_base(w: int, h: int, n_rows: int, aisles_u, base_blue=(16, 56, 138)):
    """Draws realistic stepped rows of royal-blue individual stadium seats + yellow concrete aisles."""
    img = Image.new("RGB", (w, h), (12, 34, 82))
    draw = ImageDraw.Draw(img)
    rng = random.Random(42)

    row_h = h / n_rows
    seat_w = max(5, w // 180)

    for r in range(n_rows):
        y0 = int(r * row_h)
        y1 = int((r + 1) * row_h)
        # Concrete step shadow strip at top of each row
        draw.rectangle([0, y0, w, y0 + max(2, int(row_h * 0.24))], fill=(26, 32, 44))
        # Seat back band
        sy0 = y0 + max(2, int(row_h * 0.24))
        sy1 = y1 - 1
        for x in range(0, w, seat_w):
            dv = rng.randint(-8, 9)
            c = (
                max(0, min(255, base_blue[0] + dv)),
                max(0, min(255, base_blue[1] + dv)),
                max(0, min(255, base_blue[2] + dv)),
            )
            draw.rectangle([x + 1, sy0, x + seat_w - 1, sy1], fill=c)
            # Subtle highlight on top rim of seat back
            hl = (min(255, c[0] + 22), min(255, c[1] + 28), min(255, c[2] + 34))
            draw.line([x + 1, sy0, x + seat_w - 1, sy0], fill=hl, width=1)

    # Iconic Stamford Bridge yellow/ochre concrete stairway aisles
    aisle_col = (196, 154, 42)
    aisle_step = (145, 110, 24)
    aisle_w = max(10, int(w * 0.011))
    for u in aisles_u:
        ax = int(u * w)
        draw.rectangle([ax - aisle_w // 2, 0, ax + aisle_w // 2, h], fill=aisle_col)
        for r in range(n_rows):
            ry = int(r * row_h)
            draw.line([ax - aisle_w // 2, ry, ax + aisle_w // 2, ry], fill=aisle_step, width=2)

    return img


def generate_west_lower_seats():
    """
    Iconic West Stand Lower Tier: double-row white 'CHELSEA' lettering on royal blue seats
    divided by 7 yellow stair aisles (matching aerial_2023.jpg & interior_clear_skies.jpg).
    """
    W, H = 2048, 512
    n_rows = 20
    aisles = [0.06, 0.19, 0.315, 0.44, 0.56, 0.685, 0.81, 0.94]
    img = draw_seating_base(W, H, n_rows, aisles, base_blue=(18, 60, 146))

    # Crisp 7-row x 5-col pixel bitmaps so every letter reads unmistakably like real stadium seats
    GLYPHS = {
        "C": [
            "01110",
            "11001",
            "11000",
            "11000",
            "11000",
            "11001",
            "01110",
        ],
        "H": [
            "11011",
            "11011",
            "11011",
            "11111",
            "11011",
            "11011",
            "11011",
        ],
        "E": [
            "11111",
            "11000",
            "11000",
            "11110",
            "11000",
            "11000",
            "11111",
        ],
        "L": [
            "11000",
            "11000",
            "11000",
            "11000",
            "11000",
            "11000",
            "11111",
        ],
        "S": [
            "01111",
            "11000",
            "11000",
            "01110",
            "00011",
            "00011",
            "11110",
        ],
        "A": [
            "01110",
            "11011",
            "11011",
            "11111",
            "11011",
            "11011",
            "11011",
        ],
    }

    px = img.load()
    row_h = H / n_rows
    seat_w = max(5, W // 180)
    letters = list("CHELSEA")

    def paint_word_band(start_row: int, col_span_seats: int):
        for idx, ch in enumerate(letters):
            g = GLYPHS[ch]
            u_center = (aisles[idx] + aisles[idx + 1]) * 0.5
            x_center = int(u_center * W)
            total_w_px = 5 * col_span_seats * seat_w
            x_start = ((x_center - total_w_px // 2) // seat_w) * seat_w
            for gr in range(7):
                r = start_row + gr
                if r < 0 or r >= n_rows:
                    continue
                y0 = int(r * row_h)
                y1 = int((r + 1) * row_h)
                sy0 = y0 + max(2, int(row_h * 0.24))
                sy1 = y1 - 1
                for gc in range(5):
                    if g[gr][gc] != "1":
                        continue
                    for sub in range(col_span_seats):
                        x = x_start + (gc * col_span_seats + sub) * seat_w
                        for yy in range(sy0, sy1):
                            for xx in range(max(0, x + 1), min(W, x + seat_w - 1)):
                                px[xx, yy] = (234, 238, 244) if yy > sy0 else (250, 252, 255)

    # Upper row (rows 2..8) and Lower bold row (rows 11..17)
    paint_word_band(start_row=2, col_span_seats=2)
    paint_word_band(start_row=11, col_span_seats=3)

    out = os.path.join(OUT_DIR, "west_lower_seats.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_standard_seats():
    W, H = 1024, 512
    aisles = [0.10, 0.26, 0.42, 0.58, 0.74, 0.90]
    img = draw_seating_base(W, H, 18, aisles, base_blue=(16, 58, 148))
    out = os.path.join(OUT_DIR, "seats_blue_standard.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_fascia_ribbon():
    W, H = 2048, 128
    img = Image.new("RGB", (W, H), (8, 26, 74))
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 10], fill=(14, 72, 186))
    draw.rectangle([0, H - 10, W, H], fill=(14, 72, 186))
    draw.rectangle([0, 10, W, 14], fill=(220, 228, 242))

    font = load_font(44, bold=True)
    font_sm = load_font(30, bold=True)
    items = [
        ("chelseafc.com", font_sm, 210),
        ("CHELSEA FOOTBALL CLUB", font, 680),
        ("STAMFORD BRIDGE  •  EST. 1905", font_sm, 1340),
        ("chelseafc.com", font_sm, 1820),
    ]
    for txt, fnt, cx in items:
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw, th = bb[2] - bb[0], bb[3] - bb[1]
        draw.text((cx - tw // 2, (H - th) // 2 - bb[1]), txt, fill=(242, 246, 252), font=fnt)

    out = os.path.join(OUT_DIR, "fascia_ribbon.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_led_perimeter():
    W, H = 2048, 128
    img = Image.new("RGB", (W, H), (3, 42, 136))
    draw = ImageDraw.Draw(img)
    for x in range(W):
        t = 0.5 + 0.5 * math.sin(x / W * math.pi * 8)
        col = (int(4 + 14 * t), int(58 + 56 * t), int(165 + 75 * t))
        draw.line([x, 0, x, H], fill=col)
    draw.rectangle([0, 0, W, 8], fill=(240, 246, 255))
    draw.rectangle([0, H - 8, W, H], fill=(240, 246, 255))

    font = load_font(38, bold=True)
    text = "CHELSEA FC    •    STAMFORD BRIDGE    •    THE PRIDE OF LONDON    •    SW6"
    bb = draw.textbbox((0, 0), text, font=font)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), text, fill=(252, 254, 255), font=font)

    out = os.path.join(OUT_DIR, "led_perimeter.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_scoreboard():
    W, H = 1024, 512
    img = Image.new("RGB", (W, H), (6, 22, 68))
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 96], fill=(12, 68, 178))
    draw.rectangle([0, 96, W, 104], fill=(212, 175, 55))
    draw.rectangle([0, H - 64, W, H], fill=(10, 44, 124))

    f_hdr = load_font(44, bold=True)
    f_team = load_font(86, bold=True)
    f_score = load_font(104, bold=True)
    f_sub = load_font(34, bold=True)

    def center_text(y, txt, fnt, col=(250, 252, 255)):
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw, th = bb[2] - bb[0], bb[3] - bb[1]
        draw.text(((W - tw) // 2, y - bb[1]), txt, fill=col, font=fnt)

    center_text(22, "STAMFORD BRIDGE  •  MATCHDAY", f_hdr)
    draw.rounded_rectangle([42, 148, 326, 372], radius=18, fill=(14, 72, 190))
    draw.rounded_rectangle([698, 148, 982, 372], radius=18, fill=(140, 24, 34))
    draw.rounded_rectangle([352, 138, 672, 382], radius=18, fill=(12, 18, 34), outline=(56, 86, 152), width=4)

    for txt, cx, y, fnt, col in [
        ("CHE", 184, 218, f_team, (255, 255, 255)),
        ("ARS", 840, 218, f_team, (255, 255, 255)),
        ("2 - 0", 512, 206, f_score, (255, 226, 92)),
    ]:
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw = bb[2] - bb[0]
        draw.text((cx - tw // 2, y - bb[1]), txt, fill=col, font=fnt)

    center_text(458, "74:12   •   ATTENDANCE 40,341   •   SW6", f_sub, (215, 232, 255))

    out = os.path.join(OUT_DIR, "scoreboard_screen.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_east_se_signage():
    """Iconic large dark grey wall on South-East corner of East Stand: 'CHELSEA FOOTBALL CLUB'."""
    W, H = 1024, 768
    img = Image.new("RGB", (W, H), (88, 92, 98))
    draw = ImageDraw.Draw(img)
    for x in range(0, W, 128):
        draw.line([x, 0, x, H], fill=(74, 78, 84), width=3)
    draw.rectangle([0, 0, W, 24], fill=(64, 68, 74))

    f1 = load_font(128, bold=True)
    f2 = load_font(104, bold=True)
    lines = [
        ("CHELSEA", f1, 140),
        ("FOOTBALL", f2, 310),
        ("CLUB", f1, 460),
    ]
    for txt, fnt, y in lines:
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw = bb[2] - bb[0]
        draw.text(((W - tw) // 2, y - bb[1]), txt, fill=(242, 245, 248), font=fnt)

    out = os.path.join(OUT_DIR, "east_se_signage.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_shed_end_sign():
    W, H = 1024, 512
    img = Image.new("RGB", (W, H), (16, 62, 158))
    draw = ImageDraw.Draw(img)
    draw.rectangle([16, 16, W - 16, H - 16], outline=(235, 240, 248), width=8)
    f1 = load_font(96, bold=True)
    f2 = load_font(44, bold=True)
    for txt, fnt, y in [("THE SHED END", f1, 165), ("STAMFORD BRIDGE  •  EST. 1905", f2, 315)]:
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw = bb[2] - bb[0]
        draw.text(((W - tw) // 2, y - bb[1]), txt, fill=(248, 250, 255), font=fnt)
    out = os.path.join(OUT_DIR, "shed_end_sign.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_chelsea_crest():
    """Clean heraldic circular Chelsea royal blue/white/gold crest medallion for West Stand facade."""
    S = 512
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    cx, cy = S // 2, S // 2
    draw.ellipse([10, 10, S - 10, S - 10], fill=(218, 178, 56))
    draw.ellipse([24, 24, S - 24, S - 24], fill=(10, 56, 154))
    draw.ellipse([98, 98, S - 98, S - 98], fill=(244, 246, 250))
    draw.ellipse([112, 112, S - 112, S - 112], fill=(12, 62, 166))
    draw.ellipse([122, 122, S - 122, S - 122], outline=(218, 178, 56), width=5)

    # Bold royal monogram CFC inside center shield
    f_mono = load_font(112, bold=True)
    bb = draw.textbbox((0, 0), "CFC", font=f_mono)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text((cx - tw // 2, cy - th // 2 - bb[1] - 4), "CFC", fill=(248, 250, 255), font=f_mono)

    # Gold accent dots at 3 o'clock & 9 o'clock
    for dx in (-194, 194):
        draw.ellipse([cx + dx - 14, cy - 14, cx + dx + 14, cy + 14], fill=(218, 178, 56))

    f_ring = load_font(38, bold=True)
    for txt, pos in [("CHELSEA", (cx, 58)), ("1905", (cx, S - 62))]:
        bb = draw.textbbox((0, 0), txt, font=f_ring)
        tw, th = bb[2] - bb[0], bb[3] - bb[1]
        draw.text((pos[0] - tw // 2, pos[1] - th // 2 - bb[1]), txt, fill=(248, 250, 255), font=f_ring)

    out = os.path.join(OUT_DIR, "chelsea_crest.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_hotel_facade():
    """Terracotta brick + warm cream stone + punched window grid for Millennium & Copthorne Hotels."""
    W, H = 1024, 1024
    img = Image.new("RGB", (W, H), (194, 174, 136))
    draw = ImageDraw.Draw(img)

    # Lower 35% red terracotta brick, upper 65% warm buff brick with horizontal stone bands
    draw.rectangle([0, int(H * 0.52), W, H], fill=(142, 68, 52))
    draw.rectangle([0, 0, W, int(H * 0.52)], fill=(208, 190, 150))

    # Subtle brick courses
    for y in range(0, H, 12):
        c = (128, 58, 44) if y > H * 0.52 else (192, 174, 136)
        draw.line([0, y, W, y], fill=c, width=1)

    # 6 stories of hotel windows + stone stringcourses
    floors = 6
    cols = 8
    fh = H // floors
    cw = W // cols
    for fl in range(floors):
        y0 = fl * fh
        # Cream stone floor cornice band
        draw.rectangle([0, y0, W, y0 + 16], fill=(224, 214, 192))
        for c in range(cols):
            x0 = c * cw + 22
            x1 = (c + 1) * cw - 22
            wy0 = y0 + 34
            wy1 = y0 + fh - 26
            # Dark frame
            draw.rectangle([x0 - 4, wy0 - 4, x1 + 4, wy1 + 4], fill=(64, 68, 72))
            # Green-blue reflective hotel glass
            draw.rectangle([x0, wy0, x1, wy1], fill=(56, 86, 94))
            # Mullion cross
            mx = (x0 + x1) // 2
            my = (wy0 + wy1) // 2
            draw.line([mx, wy0, mx, wy1], fill=(215, 218, 220), width=4)
            draw.line([x0, my, x1, my], fill=(215, 218, 220), width=3)
            # Subtle sky reflection diagonal
            draw.polygon([(x0 + 2, wy0 + 2), (mx - 2, wy0 + 2), (x0 + 2, my - 2)], fill=(86, 124, 134))

    out = os.path.join(OUT_DIR, "hotel_facade_brick.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_west_panel():
    """Brushed silver-grey metallic architectural cladding panel grid for West Stand exterior."""
    W, H = 1024, 1024
    img = Image.new("RGB", (W, H), (192, 198, 206))
    draw = ImageDraw.Draw(img)
    # Horizontal & vertical panel seams
    for y in range(0, H, 128):
        draw.rectangle([0, y, W, y + 4], fill=(142, 148, 156))
    for x in range(0, W, 256):
        draw.rectangle([x, 0, x + 4, H], fill=(150, 156, 164))
    out = os.path.join(OUT_DIR, "west_facade_panel.png")
    img.save(out, "PNG")
    print("Saved", out)


if __name__ == "__main__":
    generate_pitch_turf()
    generate_west_lower_seats()
    generate_standard_seats()
    generate_fascia_ribbon()
    generate_led_perimeter()
    generate_scoreboard()
    generate_east_se_signage()
    generate_shed_end_sign()
    generate_chelsea_crest()
    generate_hotel_facade()
    generate_west_panel()
    print("All Stamford Bridge textures generated successfully!")
