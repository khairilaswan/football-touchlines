#!/usr/bin/env python3
"""
Procedural high-resolution textures for Old Trafford (Manchester United FC).
Generates GrassMaster 105m x 68m pitch markings, iconic Sir Alex Ferguson Stand
'MANCHESTER / UNITED' white-on-red seat mosaic, standard red seating with white
concrete stair aisles, fascia ribbons, roof-edge stand titles, perimeter LED
boards, exterior curved-glass banners, red Manchester brick, and crest medallion.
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
    3072 x 2048 texture for Old Trafford's East-West pitch + sloped green perimeter apron.
    X (length, East-West): 116.0m total (-58.0 to +58.0); playing length = 105.0m (-52.5 to +52.5)
    Y (width, North-South): 78.0m total (-39.0 to +39.0); playing width = 68.0m (-34.0 to +34.0)
    UV: u=0 -> X=-58 (West / Stretford), u=1 -> X=+58 (East)
        v=0 -> Y=-39 (South / Sir Bobby Charlton), v=1 -> Y=+39 (North / Sir Alex Ferguson)
    PIL y=0 is TOP (v=1, Y=+39 North); PIL y=H is BOTTOM (v=0, Y=-39 South).
    """
    W_PX, H_PX = 3072, 2048
    TOTAL_X, TOTAL_Y = 116.0, 78.0
    PITCH_L, PITCH_W = 105.0, 68.0

    def wx(xm):
        return (xm + TOTAL_X / 2.0) / TOTAL_X * W_PX

    def wy(ym):
        return (TOTAL_Y / 2.0 - ym) / TOTAL_Y * H_PX

    img = Image.new("RGB", (W_PX, H_PX), (34, 92, 28))
    draw = ImageDraw.Draw(img)

    # Outer dark emerald sloped perimeter turf collar
    draw.rectangle([0, 0, W_PX, H_PX], fill=(32, 86, 28))

    # Playing grass collar
    collar = 1.8
    draw.rectangle(
        [wx(-PITCH_L / 2 - collar), wy(PITCH_W / 2 + collar), wx(PITCH_L / 2 + collar), wy(-PITCH_W / 2 - collar)],
        fill=(56, 124, 34),
    )

    # 18 alternating mowed vertical grass stripes across pitch length (East-West, matching saf_stand.jpg!)
    n_stripes = 18
    stripe_m = PITCH_L / n_stripes
    c_light = (84, 152, 42)
    c_dark = (58, 122, 32)
    for i in range(n_stripes):
        xm0 = -PITCH_L / 2 + i * stripe_m
        xm1 = xm0 + stripe_m
        col = c_light if i % 2 == 0 else c_dark
        draw.rectangle(
            [wx(xm0), wy(PITCH_W / 2 + 1.4), wx(xm1), wy(-PITCH_W / 2 - 1.4)],
            fill=col,
        )

    # Subtle horizontal cross-mow sheen bands
    overlay = Image.new("RGBA", (W_PX, H_PX), (0, 0, 0, 0))
    od = ImageDraw.Draw(overlay)
    n_h = 10
    hw = PITCH_W / n_h
    for i in range(n_h):
        if i % 2 == 0:
            ym_top = PITCH_W / 2 - i * hw
            ym_bot = ym_top - hw
            od.rectangle([wx(-PITCH_L / 2), wy(ym_top), wx(PITCH_L / 2), wy(ym_bot)], fill=(255, 255, 255, 8))
    img = Image.alpha_composite(img.convert("RGBA"), overlay).convert("RGB")

    # Organic turf grain noise
    rng = random.Random(1910)
    noise = Image.new("RGB", (W_PX // 2, H_PX // 2))
    npx = noise.load()
    for py in range(H_PX // 2):
        for px in range(W_PX // 2):
            v = rng.randint(114, 142)
            npx[px, py] = (v, v, v)
    noise = noise.resize((W_PX, H_PX), Image.BILINEAR)
    img = Image.blend(img, noise, 0.07)

    draw = ImageDraw.Draw(img)
    line_col = (244, 246, 244)
    lw = max(4, int(0.14 / TOTAL_X * W_PX))

    # Outer touchlines & goal lines
    draw.rectangle(
        [wx(-PITCH_L / 2), wy(PITCH_W / 2), wx(PITCH_L / 2), wy(-PITCH_W / 2)],
        outline=line_col,
        width=lw,
    )

    # Halfway line (vertical in texture, along X=0)
    draw.line([wx(0), wy(PITCH_W / 2), wx(0), wy(-PITCH_W / 2)], fill=line_col, width=lw)

    # Center circle (R=9.15m) & center spot
    rc = 9.15
    draw.ellipse([wx(-rc), wy(rc), wx(rc), wy(-rc)], outline=line_col, width=lw)
    sr = 0.35
    draw.ellipse([wx(-sr), wy(sr), wx(sr), wy(-sr)], fill=line_col)

    # Penalty areas (16.5m x 40.32m), 6-yard boxes (5.5m x 18.32m), spots (11m), D-arcs, corner arcs
    for sign in (-1, 1):
        gl = sign * PITCH_L / 2.0
        pa_inner = gl - sign * 16.5
        ga_inner = gl - sign * 5.5
        spot_x = gl - sign * 11.0

        x0, x1 = min(wx(gl), wx(pa_inner)), max(wx(gl), wx(pa_inner))
        draw.rectangle([x0, wy(20.16), x1, wy(-20.16)], outline=line_col, width=lw)

        x0_6, x1_6 = min(wx(gl), wx(ga_inner)), max(wx(gl), wx(ga_inner))
        draw.rectangle([x0_6, wy(9.16), x1_6, wy(-9.16)], outline=line_col, width=lw)

        draw.ellipse([wx(spot_x - sr), wy(sr), wx(spot_x + sr), wy(-sr)], fill=line_col)

        ang = math.degrees(math.acos(5.5 / 9.15))
        bbox = [wx(spot_x - 9.15), wy(9.15), wx(spot_x + 9.15), wy(-9.15)]
        if sign == -1:  # West goal: arc opens East (0 deg in PIL)
            draw.arc(bbox, start=360 - ang, end=ang, fill=line_col, width=lw)
        else:  # East goal: arc opens West (180 deg in PIL)
            draw.arc(bbox, start=180 - ang, end=180 + ang, fill=line_col, width=lw)

        # Corner arcs (R=1.0m)
        cr = 1.0
        for sy in (-1, 1):
            cx_m = gl
            cy_m = sy * PITCH_W / 2.0
            cbbox = [wx(cx_m - cr), wy(cy_m + cr), wx(cx_m + cr), wy(cy_m - cr)]
            if sign == -1 and sy == 1:
                draw.arc(cbbox, start=0, end=90, fill=line_col, width=lw)
            elif sign == 1 and sy == 1:
                draw.arc(cbbox, start=90, end=180, fill=line_col, width=lw)
            elif sign == 1 and sy == -1:
                draw.arc(cbbox, start=180, end=270, fill=line_col, width=lw)
            else:
                draw.arc(cbbox, start=270, end=360, fill=line_col, width=lw)

    # Technical area markings along South touchline (Sir Bobby Charlton Stand, Y=-34)
    for tx in (-10.0, 10.0):
        draw.rectangle(
            [wx(tx - 4.5), wy(-PITCH_W / 2 - 1.0), wx(tx + 4.5), wy(-PITCH_W / 2 - 3.0)],
            outline=(225, 228, 225),
            width=max(2, lw // 2),
        )

    out = os.path.join(OUT_DIR, "pitch_turf.png")
    img.save(out, "PNG")
    print("Saved", out)


def draw_red_seating_base(w: int, h: int, n_rows: int, aisles_u, base_red=(168, 20, 24)):
    """Realistic stepped Manchester United crimson-red seats with crisp light-grey/white concrete stair aisles."""
    img = Image.new("RGB", (w, h), (78, 12, 16))
    draw = ImageDraw.Draw(img)
    rng = random.Random(1910)

    row_h = h / n_rows
    seat_w = max(5, w // 200)

    for r in range(n_rows):
        y0 = int(r * row_h)
        y1 = int((r + 1) * row_h)
        # Concrete riser shadow
        draw.rectangle([0, y0, w, y0 + max(2, int(row_h * 0.24))], fill=(36, 26, 28))
        sy0 = y0 + max(2, int(row_h * 0.24))
        sy1 = y1 - 1
        for x in range(0, w, seat_w):
            dv = rng.randint(-9, 9)
            c = (
                max(0, min(255, base_red[0] + dv)),
                max(0, min(255, base_red[1] + dv // 2)),
                max(0, min(255, base_red[2] + dv // 2)),
            )
            draw.rectangle([x + 1, sy0, x + seat_w - 1, sy1], fill=c)
            hl = (min(255, c[0] + 28), min(255, c[1] + 18), min(255, c[2] + 18))
            draw.line([x + 1, sy0, x + seat_w - 1, sy0], fill=hl, width=1)

    # Iconic Old Trafford light-grey/white concrete stairways
    aisle_col = (210, 212, 214)
    aisle_step = (158, 160, 164)
    aisle_w = max(10, int(w * 0.010))
    for u in aisles_u:
        ax = int(u * w)
        draw.rectangle([ax - aisle_w // 2, 0, ax + aisle_w // 2, h], fill=aisle_col)
        for r in range(n_rows):
            ry = int(r * row_h)
            draw.line([ax - aisle_w // 2, ry, ax + aisle_w // 2, ry], fill=aisle_step, width=2)

    return img


GLYPHS_7X5 = {
    "M": ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
    "A": ["01110", "11011", "11011", "11111", "11011", "11011", "11011"],
    "N": ["11001", "11101", "10111", "10011", "10001", "10001", "10001"],
    "C": ["01110", "11001", "11000", "11000", "11000", "11001", "01110"],
    "H": ["11011", "11011", "11011", "11111", "11011", "11011", "11011"],
    "E": ["11111", "11000", "11000", "11110", "11000", "11000", "11111"],
    "S": ["01111", "11000", "11000", "01110", "00011", "00011", "11110"],
    "T": ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
    "R": ["11110", "11011", "11011", "11110", "11010", "11011", "11011"],
    "U": ["11011", "11011", "11011", "11011", "11011", "11011", "01110"],
    "I": ["11111", "00100", "00100", "00100", "00100", "00100", "11111"],
    "D": ["11110", "11011", "11011", "11011", "11011", "11011", "11110"],
}


def paint_seat_word(img, word: str, n_rows: int, start_row: int, u_start: float, u_end: float, col_span: int = 2, outline_black: bool = True):
    W, H = img.size
    px = img.load()
    row_h = H / n_rows
    seat_w = max(5, W // 200)
    n_ch = len(word)
    step_u = (u_end - u_start) / n_ch

    # Build a boolean grid of seat cells (r, col_idx)
    n_cols = W // seat_w
    white_cells = set()

    for idx, ch in enumerate(word):
        if ch not in GLYPHS_7X5:
            continue
        g = GLYPHS_7X5[ch]
        uc = u_start + (idx + 0.5) * step_u
        c_center = int(uc * n_cols)
        c_start = c_center - (5 * col_span) // 2
        for gr in range(7):
            r = start_row + gr
            if r < 0 or r >= n_rows:
                continue
            for gc in range(5):
                if g[gr][gc] == "1":
                    for sub in range(col_span):
                        cc = c_start + gc * col_span + sub
                        if 0 <= cc < n_cols:
                            white_cells.add((r, cc))

    # Optional crisp 1-seat black shadow/outline (just like saf_stand.jpg!)
    black_cells = set()
    if outline_black:
        for (r, cc) in white_cells:
            for dr, dc in [(1, 0), (0, 1), (1, 1)]:
                nb = (r + dr, cc + dc)
                if nb not in white_cells and 0 <= nb[0] < n_rows and 0 <= nb[1] < n_cols:
                    black_cells.add(nb)

    for (r, cc) in black_cells:
        y0 = int(r * row_h)
        y1 = int((r + 1) * row_h)
        sy0 = y0 + max(2, int(row_h * 0.24))
        sy1 = y1 - 1
        x = cc * seat_w
        for yy in range(sy0, sy1):
            for xx in range(x + 1, min(W, x + seat_w - 1)):
                px[xx, yy] = (24, 24, 28)

    for (r, cc) in white_cells:
        y0 = int(r * row_h)
        y1 = int((r + 1) * row_h)
        sy0 = y0 + max(2, int(row_h * 0.24))
        sy1 = y1 - 1
        x = cc * seat_w
        for yy in range(sy0, sy1):
            for xx in range(x + 1, min(W, x + seat_w - 1)):
                px[xx, yy] = (238, 240, 244) if yy > sy0 else (252, 252, 255)


def generate_saf_lower_seats():
    """
    Iconic Sir Alex Ferguson Stand Lower Tier (saf_stand.jpg & inside_2006.jpg!):
    Bold white 'MANCHESTER' across upper half and 'UNITED' across lower half
    with crisp black seat outlines, red vomitory header bar, and white stair aisles.
    """
    W, H = 2048, 512
    n_rows = 22
    aisles = [0.06, 0.17, 0.28, 0.39, 0.50, 0.61, 0.72, 0.83, 0.94]
    img = draw_red_seating_base(W, H, n_rows, aisles, base_red=(174, 22, 26))

    # Paint 'MANCHESTER' on upper rows (rows 2..8) and 'UNITED' on lower rows (rows 13..19)
    paint_seat_word(img, "MANCHESTER", n_rows, start_row=2, u_start=0.04, u_end=0.96, col_span=2, outline_black=True)
    paint_seat_word(img, "UNITED", n_rows, start_row=13, u_start=0.19, u_end=0.81, col_span=3, outline_black=True)

    # Red horizontal concourse walkway / vomitory header stripe between MANCHESTER and UNITED
    draw = ImageDraw.Draw(img)
    y_bar0 = int(10.5 * (H / n_rows))
    y_bar1 = int(11.7 * (H / n_rows))
    draw.rectangle([0, y_bar0, W, y_bar1], fill=(186, 18, 22))
    f_sm = load_font(18, bold=True)
    for u in [0.115, 0.225, 0.335, 0.445, 0.555, 0.665, 0.775, 0.885]:
        cx = int(u * W)
        bb = draw.textbbox((0, 0), "MANUTD.COM", font=f_sm)
        tw = bb[2] - bb[0]
        draw.text((cx - tw // 2, y_bar0 + 4), "MANUTD.COM", fill=(248, 248, 250), font=f_sm)

    out = os.path.join(OUT_DIR, "saf_lower_seats.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_east_lower_seats():
    """East Stand Lower Tier with iconic white seat-mosaic 'UNITED' (matching east_stand_inside.jpg mood)."""
    W, H = 1536, 512
    n_rows = 20
    aisles = [0.08, 0.25, 0.42, 0.58, 0.75, 0.92]
    img = draw_red_seating_base(W, H, n_rows, aisles, base_red=(172, 22, 26))
    paint_seat_word(img, "UNITED", n_rows, start_row=5, u_start=0.10, u_end=0.90, col_span=4, outline_black=True)
    out = os.path.join(OUT_DIR, "east_lower_seats.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_standard_red_seats():
    W, H = 1024, 512
    aisles = [0.10, 0.26, 0.42, 0.58, 0.74, 0.90]
    img = draw_red_seating_base(W, H, 18, aisles, base_red=(168, 20, 24))
    out = os.path.join(OUT_DIR, "seats_red_standard.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_fascia_ribbon():
    """Old Trafford iconic red/black/white tier banner ('THE THEATRE OF DREAMS • MANUTD.COM')."""
    W, H = 2048, 128
    img = Image.new("RGB", (W, H), (146, 16, 20))
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 10], fill=(22, 22, 26))
    draw.rectangle([0, H - 10, W, H], fill=(22, 22, 26))
    draw.rectangle([0, 10, W, 15], fill=(238, 240, 244))

    # Central dark banner strip matching saf_exterior.jpg
    draw.rectangle([520, 15, 1528, H - 10], fill=(26, 26, 30))

    font = load_font(44, bold=True)
    font_sm = load_font(30, bold=True)
    items = [
        ("MANUTD.COM", font_sm, 260),
        ("THE THEATRE OF DREAMS", font, 1024),
        ("OLD TRAFFORD  •  EST. 1878", font_sm, 1788),
    ]
    for txt, fnt, cx in items:
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw, th = bb[2] - bb[0], bb[3] - bb[1]
        draw.text((cx - tw // 2, (H - th) // 2 - bb[1]), txt, fill=(246, 248, 252), font=fnt)

    out = os.path.join(OUT_DIR, "fascia_ribbon.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_roof_sign(filename: str, text: str):
    """Crisp white roof-edge fascia with bold crimson-red stand title (saf_stand.jpg & sbc_stand.jpg!)."""
    W, H = 2048, 160
    img = Image.new("RGB", (W, H), (234, 236, 240))
    draw = ImageDraw.Draw(img)
    # Subtle corrugated vertical fascia lines
    for x in range(0, W, 16):
        draw.line([x, 0, x, H], fill=(216, 220, 226), width=2)
    draw.rectangle([0, 0, W, 10], fill=(182, 186, 194))
    draw.rectangle([0, H - 10, W, H], fill=(150, 154, 162))

    font = load_font(86, bold=True)
    bb = draw.textbbox((0, 0), text, font=font)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    # Crisp shadow + bold Manchester United red lettering
    draw.text(((W - tw) // 2 + 3, (H - th) // 2 - bb[1] + 3), text, fill=(130, 134, 140), font=font)
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), text, fill=(192, 18, 24), font=font)

    out = os.path.join(OUT_DIR, filename)
    img.save(out, "PNG")
    print("Saved", out)


def generate_led_perimeter():
    W, H = 2048, 128
    img = Image.new("RGB", (W, H), (168, 12, 18))
    draw = ImageDraw.Draw(img)
    for x in range(W):
        t = 0.5 + 0.5 * math.sin(x / W * math.pi * 8)
        col = (int(148 + 52 * t), int(12 + 16 * t), int(16 + 18 * t))
        draw.line([x, 0, x, H], fill=col)
    draw.rectangle([0, 0, W, 8], fill=(246, 246, 248))
    draw.rectangle([0, H - 8, W, H], fill=(246, 246, 248))

    font = load_font(38, bold=True)
    text = "MANCHESTER UNITED    •    OLD TRAFFORD    •    THEATRE OF DREAMS    •    MANUTD.COM"
    bb = draw.textbbox((0, 0), text, font=font)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), text, fill=(252, 254, 255), font=font)

    out = os.path.join(OUT_DIR, "led_perimeter.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_exterior_banner(filename: str, text: str, bg_col=(176, 18, 24)):
    W, H = 1536, 160
    img = Image.new("RGB", (W, H), bg_col)
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 10], fill=(240, 242, 246))
    draw.rectangle([0, H - 10, W, H], fill=(240, 242, 246))
    font = load_font(74, bold=True)
    bb = draw.textbbox((0, 0), text, font=font)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), text, fill=(250, 252, 255), font=font)
    out = os.path.join(OUT_DIR, filename)
    img.save(out, "PNG")
    print("Saved", out)


def generate_east_glass_sign():
    """Iconic East Stand curved glass exterior giant red 'MANCHESTER UNITED' sign."""
    W, H = 2048, 256
    img = Image.new("RGBA", (W, H), (16, 48, 44, 225))
    draw = ImageDraw.Draw(img)
    # Curtain wall glass mullions behind lettering
    for x in range(0, W, 128):
        draw.line([x, 0, x, H], fill=(28, 34, 38, 255), width=6)
    for y in [0, 128, 252]:
        draw.line([0, y, W, y], fill=(28, 34, 38, 255), width=6)

    font = load_font(126, bold=True)
    txt = "MANCHESTER UNITED"
    bb = draw.textbbox((0, 0), txt, font=font)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    # Crisp white backing halo + bold illuminated red letters
    draw.text(((W - tw) // 2 + 4, (H - th) // 2 - bb[1] + 4), txt, fill=(10, 10, 12, 255), font=font)
    draw.text(((W - tw) // 2, (H - th) // 2 - bb[1]), txt, fill=(218, 22, 28, 255), font=font)

    out = os.path.join(OUT_DIR, "east_glass_sign.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_manutd_crest():
    """Stylized circular Manchester United red/gold/black crest medallion for East & North facades."""
    S = 512
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    cx, cy = S // 2, S // 2
    draw.ellipse([10, 10, S - 10, S - 10], fill=(224, 178, 36))
    draw.ellipse([26, 26, S - 26, S - 26], fill=(184, 18, 24))
    draw.ellipse([98, 98, S - 98, S - 98], fill=(224, 178, 36))
    draw.ellipse([114, 114, S - 114, S - 114], fill=(196, 22, 28))

    # Central bold MUFC gold monogram
    f_mono = load_font(96, bold=True)
    bb = draw.textbbox((0, 0), "MUFC", font=f_mono)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    draw.text((cx - tw // 2, cy - th // 2 - bb[1] - 4), "MUFC", fill=(248, 226, 120), font=f_mono)

    f_ring = load_font(26, bold=True)
    for txt, pos in [("MANCHESTER", (cx, 66)), ("UNITED", (cx, S - 64))]:
        bb = draw.textbbox((0, 0), txt, font=f_ring)
        tw, th = bb[2] - bb[0], bb[3] - bb[1]
        draw.text((pos[0] - tw // 2, pos[1] - th // 2 - bb[1]), txt, fill=(250, 232, 148), font=f_ring)

    out = os.path.join(OUT_DIR, "manutd_crest.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_exec_boxes_glass():
    """Dark reflective hospitality/executive box glazing with steel mullions and warm recessed interior lights."""
    W, H = 2048, 256
    img = Image.new("RGB", (W, H), (20, 24, 28))
    draw = ImageDraw.Draw(img)

    # Top and bottom dark charcoal steel framing
    draw.rectangle([0, 0, W, 24], fill=(30, 32, 36))
    draw.rectangle([0, H - 24, W, H], fill=(30, 32, 36))

    n_boxes = 16
    bw = W // n_boxes
    for i in range(n_boxes):
        x0 = i * bw
        x1 = (i + 1) * bw
        # Smoked glass interior gradient (warm interior ceiling strip + darker lower seating deck)
        for y in range(24, H - 24):
            t = (y - 24) / (H - 48)
            if t < 0.28:
                # Warm glowing ceiling strip inside hospitality suite
                g = 1.0 - abs(t - 0.14) / 0.14
                r = int(52 + 128 * g)
                gr = int(42 + 86 * g)
                b = int(30 + 34 * g)
            else:
                r = int(28 + 18 * (1.0 - t))
                gr = int(30 + 18 * (1.0 - t))
                b = int(34 + 14 * (1.0 - t))
            draw.line([x0 + 6, y, x1 - 6, y], fill=(r, gr, b))

        # Subtle vertical glass subdivision & bold suite divider mullion
        mid = (x0 + x1) // 2
        draw.rectangle([mid - 2, 24, mid + 2, H - 24], fill=(24, 26, 30))
        draw.rectangle([x0, 0, x0 + 6, H], fill=(16, 18, 20))
        draw.rectangle([x1 - 6, 0, x1, H], fill=(16, 18, 20))
        # Subtle white glass reflection diagonal highlight
        draw.line([x0 + 16, H - 30, x0 + 68, 30], fill=(78, 86, 94), width=3)

    out = os.path.join(OUT_DIR, "exec_boxes_glass.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_munich_clock():
    """Historic Old Trafford Munich Memorial Clock frozen at 3:04 (Feb 6th 1958)."""
    S = 512
    img = Image.new("RGB", (S, S), (28, 30, 34))
    draw = ImageDraw.Draw(img)
    cx, cy = S // 2, S // 2
    # Crisp dark metal bezel & warm cream clock dial
    draw.rectangle([16, 16, S - 16, S - 16], fill=(240, 236, 224), outline=(20, 20, 24), width=10)
    draw.ellipse([54, 54, S - 54, S - 54], fill=(246, 242, 232), outline=(36, 36, 40), width=6)

    # 12 hour markers
    for h in range(12):
        ang = math.radians(h * 30 - 90)
        r0 = 152 if h % 3 == 0 else 168
        r1 = 192
        w = 10 if h % 3 == 0 else 5
        draw.line(
            [cx + r0 * math.cos(ang), cy + r0 * math.sin(ang), cx + r1 * math.cos(ang), cy + r1 * math.sin(ang)],
            fill=(24, 24, 28),
            width=w,
        )

    # Hands permanently set to 3:04 (Munich Air Disaster time!)
    # Hour hand (~3.07 -> 2 deg)
    ang_h = math.radians(3.07 * 30 - 90)
    draw.line([cx, cy, cx + 108 * math.cos(ang_h), cy + 108 * math.sin(ang_h)], fill=(20, 20, 24), width=14)
    # Minute hand (4 min -> 24 deg from 12 = -66 deg)
    ang_m = math.radians(4 * 6 - 90)
    draw.line([cx, cy, cx + 152 * math.cos(ang_m), cy + 152 * math.sin(ang_m)], fill=(20, 20, 24), width=9)
    draw.ellipse([cx - 14, cy - 14, cx + 14, cy + 14], fill=(20, 20, 24))

    f_lbl = load_font(28, bold=True)
    for txt, y in [("FEB 6th 1958", 122), ("MUNICH", 358)]:
        bb = draw.textbbox((0, 0), txt, font=f_lbl)
        tw = bb[2] - bb[0]
        draw.text((cx - tw // 2, y - bb[1]), txt, fill=(148, 22, 26), font=f_lbl)

    out = os.path.join(OUT_DIR, "munich_clock.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_scoreboard():
    """Old Trafford compact corner/roof electronic scoreboard."""
    W, H = 1024, 512
    img = Image.new("RGB", (W, H), (14, 14, 18))
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, W, 92], fill=(176, 18, 24))
    draw.rectangle([0, 92, W, 100], fill=(226, 184, 48))
    draw.rectangle([0, H - 64, W, H], fill=(132, 14, 18))

    f_hdr = load_font(42, bold=True)
    f_team = load_font(86, bold=True)
    f_score = load_font(104, bold=True)
    f_sub = load_font(32, bold=True)

    def center_text(y, txt, fnt, col=(250, 252, 255)):
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw = bb[2] - bb[0]
        draw.text(((W - tw) // 2, y - bb[1]), txt, fill=col, font=fnt)

    center_text(20, "OLD TRAFFORD  •  THEATRE OF DREAMS", f_hdr)
    draw.rounded_rectangle([42, 148, 326, 372], radius=18, fill=(182, 18, 24))
    draw.rounded_rectangle([698, 148, 982, 372], radius=18, fill=(22, 84, 168))
    draw.rounded_rectangle([352, 138, 672, 382], radius=18, fill=(22, 22, 28), outline=(182, 24, 30), width=4)

    for txt, cx, y, fnt, col in [
        ("MUN", 184, 218, f_team, (255, 255, 255)),
        ("MCI", 840, 218, f_team, (255, 255, 255)),
        ("2 - 1", 512, 206, f_score, (255, 226, 92)),
    ]:
        bb = draw.textbbox((0, 0), txt, font=fnt)
        tw = bb[2] - bb[0]
        draw.text((cx - tw // 2, y - bb[1]), txt, fill=col, font=fnt)

    center_text(460, "88:14   •   ATTENDANCE 74,310   •   M16", f_sub, (242, 236, 228))

    out = os.path.join(OUT_DIR, "scoreboard_screen.png")
    img.save(out, "PNG")
    print("Saved", out)


def generate_red_brick():
    """Classic Manchester red architectural brick facade texture for East & South exteriors."""
    W, H = 1024, 1024
    img = Image.new("RGB", (W, H), (126, 46, 34))
    draw = ImageDraw.Draw(img)
    rng = random.Random(1910)
    bh, bw = 24, 64
    for row, y in enumerate(range(0, H, bh)):
        offset = (bw // 2) if (row % 2 == 1) else 0
        for x in range(-bw, W + bw, bw):
            dv = rng.randint(-12, 12)
            col = (
                max(0, min(255, 132 + dv)),
                max(0, min(255, 48 + dv // 2)),
                max(0, min(255, 34 + dv // 2)),
            )
            draw.rectangle([x + offset + 2, y + 2, x + offset + bw - 2, y + bh - 2], fill=col)
    out = os.path.join(OUT_DIR, "manchester_brick.png")
    img.save(out, "PNG")
    print("Saved", out)


if __name__ == "__main__":
    generate_pitch_turf()
    generate_saf_lower_seats()
    generate_east_lower_seats()
    generate_standard_red_seats()
    generate_fascia_ribbon()
    generate_roof_sign("roof_sign_saf.png", "SIR ALEX FERGUSON STAND")
    generate_roof_sign("roof_sign_sbc.png", "SIR BOBBY CHARLTON STAND")
    generate_led_perimeter()
    generate_exterior_banner("banner_welcome_ot.png", "WELCOME TO OLD TRAFFORD")
    generate_exterior_banner("banner_theatre_dreams.png", "THE THEATRE OF DREAMS")
    generate_east_glass_sign()
    generate_manutd_crest()
    generate_exec_boxes_glass()
    generate_munich_clock()
    generate_scoreboard()
    generate_red_brick()
    print("All Old Trafford textures generated successfully!")
