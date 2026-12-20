# Old Trafford (Manchester United FC) — 3D Stadium Model

Headless Blender 4.0+ procedural build of Manchester United FC's **Old Trafford ("The Theatre of Dreams")** in Trafford, Greater Manchester M16, modelled at real-world metric scale (`1 BU = 1 m`) from aerial, pitch-level interior, and exterior reference photography.

## Rebuild & Render

```sh
python3 tools/stadiums/old-trafford/generate_textures.py
blender --background --python tools/stadiums/old-trafford/build_old_trafford.py -- --render --twilight --samples 36
```

- `generate_textures.py` generates all 16 procedural textures in `textures/` (GrassMaster pitch stripes & FIFA markings, Sir Alex Ferguson Stand `"MANCHESTER / UNITED"` white-on-red seats with black outlines & `"MANUTD.COM"` vomitory headers, East Stand `"UNITED"` seats, standard red seats, fascia ribbons, `"SIR ALEX FERGUSON STAND"` and `"SIR BOBBY CHARLTON STAND"` roof signs, perimeter LED boards, `"WELCOME TO OLD TRAFFORD"` & `"THE THEATRE OF DREAMS"` quadrant banners, East curved glass `"MANCHESTER UNITED"` header, circular MUFC crest medallion, smoked-glass executive box mullions, **Munich Memorial Clock** frozen at `3:04` / `FEB 6th 1958`, corner scoreboards, and Manchester red brick).
- `build_old_trafford.py` constructs all 188 meshes across 8 collections, packs all 16 textures into `old_trafford.blend`, exports `old_trafford.glb` (glTF 2.0 binary), and optionally renders Cycles views into `renders/`.

## Included Assets

| File | Description |
| :--- | :--- |
| `old_trafford.blend` | Native Blender 4.0 project with all 16 textures packed (`188` meshes, `36,940` verts, `29,256` polys) |
| `old_trafford.glb` | Self-contained PBR glTF 2.0 binary (`5.15 MB`, 45 materials, 16 embedded images, 5 cameras) |
| `renders/` | 6 Cycles showcase renders (NW aerial hero, interior Sir Alex Ferguson Stand, interior Sir Bobby Charlton Stand & East Stand, East Stand curved glass exterior & United Trinity monument, SE aerial overview, and matchday twilight under floodlights) |

## Coordinate System & Collections

Pitch centre sits at `(0, 0, 0)` with Z-up (`1 unit = 1 m`), oriented East–West:

- **`01_Pitch_And_Field`** — `105.0 m × 68.0 m` GrassMaster turf with 18 mowed stripes and sloped `-0.45 m` perimeter apron drop, tubular goals with translucent nets, red corner flags, South-touchline glass dugouts, historic SW corner players' tunnel, and glowing red LED perimeter boards.
- **`02_Sir_Alex_Ferguson_Stand`** (`+Y`, North) — 3 towering tiers (`Z_roof = 37.8 m`), iconic `"MANCHESTER / UNITED"` white-on-red seat mosaic, glazed executive suites, translucent front skylight + massive exposed white tubular space-frame cantilever roof trusses, bold `"SIR ALEX FERGUSON STAND"` leading sign, and red/charcoal exterior with 4 projecting stair towers.
- **`03_Sir_Bobby_Charlton_Stand`** (`-Y`, South) — Signature lower single-tier main stand (`Z_roof = 21.8 m`), glazed Directors' Box strip, hanging broadcast TV gantry, `"SIR BOBBY CHARLTON STAND"` leading fascia, exposed white cantilever truss rails, and historic red-brick rear wall facing the railway.
- **`04_Stretford_End`** (`-X`, West) — 2 steep tiers, towering white tubular space-frame cantilever roof (`Z_roof = 35.0 m`) with overhanging rear truss beak, glazed South wind-screen stepping down to the Sir Bobby Charlton Stand, and brick/crimson exterior with projecting stair towers.
- **`05_East_Stand_And_Plaza`** (`+X`, East) — 2 steep tiers with `"UNITED"` seat mosaic, matching white space-frame cantilever roof, bowed green-tinted glass curtain wall with steel mullions, illuminated red `"MANCHESTER UNITED"` header, circular MUFC crest medallion, flanking red-brick stair towers, **Munich Memorial Clock** (`3:04`, `FEB 6th 1958`), and **The United Trinity** bronze monument (Best, Law, Charlton) on the East Forecourt plaza.
- **`06_Quadrants_And_Corners`** — Sweeping 3-tier curved NW & NE quadrants with radial white tubular roof trusses, `"WELCOME TO OLD TRAFFORD"` & `"THE THEATRE OF DREAMS"` crimson exterior bands, sculptural twin-fin brushed aluminium corner towers, lower brick SW/SE corner drums & flank infill walls, and NW/SE electronic scoreboards.
- **`07_Site_Context`** — Concourse baseplate, paved East Forecourt plaza (Sir Matt Busby Way approach), Bridgewater Canal with red-railed pedestrian footbridge (`+Y`), and dual-track Manchester–Liverpool railway line with steel rails, sleepers & leafy green embankment (`-Y`).
- **`08_Lighting_And_Cameras`** — Nishita sky / matchday twilight setup, 8 calibrated floodlight area rigs, and 5 pre-framed cameras.
