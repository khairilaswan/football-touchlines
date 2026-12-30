"""Writes the folder that the game loads: model.glb, lod_low.glb, seats.bin, meta.json."""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

from . import glb

ROOT = Path(__file__).resolve().parents[3]

ROOFS = ("Near", "Far", "Left", "Right")
SITE = "Site_Exterior_Context"
# Parts of the building that stand outside its walls: they hide with the site in matches, but come along to the Club Estate.
OUTWORKS = "Exterior_Outworks"
EVERY = ["near_roof", "far_roof", "left_roof", "right_roof"]


def rules() -> dict:
    """Which roofs step aside for which camera, as at the other grounds."""
    hidden = {
        "broadcast": ["near_roof"],
        "coOp": ["near_roof"],
        "reverseBroadcast": ["far_roof"],
        "aerial": EVERY,
        "blimp": EVERY,
        "end": ["left_roof"],
    }
    whole = (
        "behindKeeper touchline goalLine follow managerPov dugoutSeat playerPov ballCam refCam fanPov spidercam helicopter "
        "cornerJib goalNet freeDrone stadium_pan procession photo huddle dugout crowd portrait"
    )
    return {**hidden, **{angle: [] for angle in whole.split()}}


def write(build, textures: dict, *, slug: str, half: tuple[float, float], meta: dict, played=(), out: Path | None = None) -> Path:
    """`build(low)` returns a Mesh and a Crowd. Prints what the ground costs to load and draw."""
    out = out or ROOT / "assets" / "stadiums" / slug
    out.mkdir(parents=True, exist_ok=True)
    full, crowd = build(False)
    low, _ = build(True)
    size = glb.write(full, out / "model.glb", textures)
    small = {k: v.resize((max(4, v.width // 2), max(4, v.height // 2))) for k, v in textures.items()}
    size_low = glb.write(low, out / "lod_low.glb", small, 76)
    seats = crowd.write(out / "seats.bin", *half, played)
    points = np.concatenate([p[0] for ps in full.parts.values() for p in ps])
    roofs = np.concatenate([p[0] for (n, _), ps in full.parts.items() if n.startswith("Cutaway") for p in ps])
    document = {
        "schema": "fsw.stadium.v1",
        "slug": slug,
        "version": "1.0.0",
        "name": meta["name"],
        "aliases": meta.get("aliases", []),
        **({"towns": meta["towns"]} if meta.get("towns") else {}),
        "source_ids": {"main_db": f"stadium:{slug}"},
        "author": "Football Touchlines",
        "license": meta.get("license", "CC-BY-4.0"),
        "assets": {"model": "model.glb", "lod_low": "lod_low.glb", "seats": "seats.bin", "preview": "preview.webp"},
        "pitch": {"length": 105.0, "width": 68.0, **meta["clearance"]},
        "bounds": {"radius": round(float(np.linalg.norm(points[:, [0, 2]], axis=1).max()), 1), "roof_max_y": round(float(roofs[:, 1].max()), 1)},
        "touchline": {"side": "+z", "dugout_x": [-9.5, 9.5], "dugout_z": 38.4, "hide_procedural_dugouts": False},
        "cutaways": {
            "groups": {
                **{f"{r.lower()}_roof": [f"Cutaway_{r}_Roof", *meta.get("under_roof", {}).get(r, [])] for r in ROOFS},
                "exterior_site": [SITE, *([OUTWORKS] if any(n == OUTWORKS for n, _ in full.parts) else [])],
            },
            "rules": rules(),
        },
        "cameras": meta["cameras"],
        "surfaces": {
            "scoreboards": [{"node": f"Hook_Scoreboard_{n}", "aspect": 2.0} for n in ("NW", "SE")],
            "led_boards": meta["led_boards"],
            "emissive_night": meta["emissive_night"],
            "shadow_casters": ["Bowl_Structure", *(f"Cutaway_{r}_Roof" for r in ROOFS)],
            "no_shadow_cast": meta["no_shadow_cast"],
            "team_recolour": [],
            **({"lettering": meta["lettering"]} if meta.get("lettering") else {}),
            **({"nameless": True} if meta.get("nameless") else {}),
        },
        "lighting": {"floodlights": meta["floodlights"], "roof_cast_shadow": True},
        "seats": {"capacity": meta["capacity"], **seats},
        **({"estate": meta["estate"]} if meta.get("estate") else {}),
    }
    (out / "meta.json").write_text(json.dumps(document, indent=2) + "\n")
    print(f"{slug}: {full.triangles():,} triangles in {len(full.parts)} draws, {size / 1e6:.2f} MB; low {low.triangles():,}, {size_low / 1e6:.2f} MB; {seats['count']:,} seats in {seats['sections']} sections")
    for node in dict.fromkeys(n for n, _ in full.parts):
        print(f"  {node:24} {full.triangles(node):7,}  low {low.triangles(node):7,}")
    return out
