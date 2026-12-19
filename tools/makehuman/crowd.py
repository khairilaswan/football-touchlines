# Render the stadium's front-row fans from MakeHuman (see README.md).
#
#   python3 tools/makehuman/crowd.py [--skip-render]
#
# Twelve fans, each rendered in five poses by fans.py, packed into one sheet:
# column = fan, row = pose (watch, clap, chant, cheer, despair). Clothes the
# game recolours to the club are magenta in the sheet.
import json, os, subprocess, sys
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
BPY = os.environ.get("FSW_BPY_PYTHON", "/tmp/bpyenv/bin/python")
WORK = os.environ.get("FSW_FANS_WORK", "/tmp/fsw-fans")
OUT = os.path.join(HERE, "..", "..", "src", "screens", "career", "live", "three", "maps", "fans.webp")
POSES = ["watch", "clap", "chant", "cheer", "despair"]
CELL = (192, 340)
BLACK, DARK_BROWN, BROWN, BLOND, GREY = [0.02, 0.018, 0.016, 1], [0.07, 0.04, 0.025, 1], [0.2, 0.12, 0.06, 1], [0.62, 0.48, 0.28, 1], [0.5, 0.49, 0.47, 1]
NAVY, CHARCOAL, CREAM, OLIVE = [0.03, 0.05, 0.11, 1], [0.08, 0.08, 0.09, 1], [0.78, 0.74, 0.64, 1], [0.16, 0.18, 0.1, 1]
TEE_M, TEE_F, POLO, SWEATER = "elvs_crude_t-shirt_male", "joepal_crude_t-shirt_female", "namuhekam_male_polo_shirt", "toigo_fisherman_sweater"
TUCKED, CARGO, WOOL = "toigo_basic_tucked_t-shirt", "cortu_cargo_pants", "toigo_wool_pants"


def fan(gender, age, race, skin, hair, top, team=True, tint=None, hair_tint=None, weight=0.5, muscle=0.5, look=0, brows="eyebrow001", **extra):
    spec = dict(macro=dict(gender=gender, age=age, weight=weight, muscle=muscle), race=race, skin=skin, hair=hair,
                clothes=[top, CARGO if gender > 0.5 else WOOL], team=[top] if team else [], tint={top: tint} if tint else {},
                hair_tint=hair_tint, look=look, brows=brows)
    spec.update(extra)
    return spec


W, A, S = {"caucasian": 0.85, "african": 0.05, "asian": 0.1}, {"african": 0.85, "caucasian": 0.1, "asian": 0.05}, {"asian": 0.85, "caucasian": 0.1, "african": 0.05}
FANS = [
    fan(1, 0.42, W, "young_caucasian_male", "short02", TEE_M, hair_tint=BROWN),
    fan(1, 0.45, A, "young_african_male", "short04", POLO, hair_tint=BLACK, brows="eyebrow004", look=8),
    fan(0, 0.42, W, "young_caucasian_female", "ponytail01", TEE_F, hair_tint=BLOND, brows="eyebrow010"),
    fan(1, 0.62, W, "middleage_caucasian_male", "short01", "male_casualsuit05", team=False, hair_tint=DARK_BROWN, weight=0.62, look=-6),
    fan(1, 0.85, W, "old_caucasian_male", "short03", SWEATER, team=False, tint=NAVY, hair_tint=GREY, weight=0.58, brows="eyebrow006"),
    fan(0, 0.45, A, "young_african_female", "afro01", TUCKED, hair_tint=BLACK, brows="eyebrow011", look=6),
    fan(1, 0.42, S, "young_asian_male", "short02", SWEATER, hair_tint=BLACK, brows="eyebrow002"),
    fan(1, 0.6, A, "middleage_african_male", None, "male_casualsuit01", team=False, weight=0.6, brows="eyebrow005", look=-8),
    fan(0, 0.6, S, "middleage_asian_female", "bob01", SWEATER, team=False, tint=CREAM, hair_tint=BLACK, brows="eyebrow009"),
    fan(1, 0.5, W, "young_caucasian_male2", "short01", TEE_M, hair_tint=BLOND, weight=0.8, brows="eyebrow003", look=5),
    fan(0, 0.85, W, "old_caucasian_female", "bob02", TEE_F, team=False, tint=CHARCOAL, hair_tint=GREY, weight=0.6, brows="eyebrow012"),
    fan(1, 0.55, S, "middleage_asian_male", "short03", POLO, hair_tint=BLACK, weight=0.55, brows="eyebrow007", look=-4),
]


def bleed(cell):
    """Spread edge colours into transparent pixels so filtering never pulls in black."""
    rgb, alpha = cell.convert("RGB"), cell.getchannel("A")
    mask = alpha.point(lambda a: 255 if a > 8 else 0)
    filled = Image.new("RGB", cell.size)
    filled.paste(rgb, mask=mask)
    grow = mask
    for _ in range(12):
        blur = filled.filter(ImageFilter.BoxBlur(2))
        weight = grow.filter(ImageFilter.BoxBlur(2))
        spread = Image.eval(weight, lambda w: 255 if w > 0 else 0)
        # Normalise the blurred colour by the blurred coverage.
        px, wp, fp, gp = blur.load(), weight.load(), filled.load(), grow.load()
        for y in range(cell.size[1]):
            for x in range(cell.size[0]):
                if gp[x, y] == 0 and wp[x, y] > 0:
                    r, g, b = px[x, y]
                    k = 255 / wp[x, y]
                    fp[x, y] = (min(255, int(r * k)), min(255, int(g * k)), min(255, int(b * k)))
        grow = spread
    out = filled.convert("RGBA")
    out.putalpha(alpha)
    return out


if __name__ == "__main__":
    os.makedirs(WORK, exist_ok=True)
    if "--skip-render" not in sys.argv:
        for i, spec in enumerate(FANS):
            args = dict(spec, out=os.path.join(WORK, f"fan{i:02d}"), size=list(CELL))
            r = subprocess.run([BPY, "-I", os.path.join(HERE, "fans.py"), "--", json.dumps(args)], capture_output=True, text=True)
            if r.returncode or "done" not in r.stdout:
                sys.exit(f"fan {i} failed:\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
            print("rendered fan", i)
    sheet = Image.new("RGBA", (CELL[0] * len(FANS), CELL[1] * len(POSES)))
    for i in range(len(FANS)):
        for j, pose in enumerate(POSES):
            sheet.paste(bleed(Image.open(os.path.join(WORK, f"fan{i:02d}_{pose}.png")).convert("RGBA")), (i * CELL[0], j * CELL[1]))
    sheet.save(OUT, "WEBP", quality=88, alpha_quality=100, method=6)
    print("wrote", os.path.normpath(OUT), sheet.size, os.path.getsize(OUT) // 1024, "KB")
