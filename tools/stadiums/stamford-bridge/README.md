# Stamford Bridge (Chelsea FC) — 3D Stadium Model

Headless Blender 4.0+ procedural build of Chelsea FC's **Stamford Bridge** (Fulham, London SW6), modelled at real-world metric scale (`1 BU = 1 m`) from aerial, pitch-level interior, and street-level exterior photography.

## Rebuild & Render

```sh
python3 tools/stadiums/stamford-bridge/generate_textures.py
blender --background --python tools/stadiums/stamford-bridge/build_stamford_bridge.py -- --render --twilight --samples 40
```

- `generate_textures.py` generates the 11 textures in `textures/` (GrassMaster pitch stripes & FIFA markings, West Lower double-row white `"CHELSEA"` seats, standard blue seats with yellow stair aisles, fascia ribbons, perimeter LED boards, corner scoreboards, East SE `"CHELSEA FOOTBALL CLUB"` signage, Shed End sign, Chelsea crest medallion, hotel brick facade, and silver cladding panels).
- `build_stamford_bridge.py` constructs all 224 meshes across 7 collections, packs all textures into `stamford_bridge.blend`, exports `stamford_bridge.glb` (glTF 2.0 binary), and optionally renders Cycles views into `renders/`.

## Included Assets

| File | Description |
| :--- | :--- |
| `stamford_bridge.blend` | Native Blender 4.0 project with all 11 textures packed (`224` meshes, `26,684` verts, `21,676` polys) |
| `stamford_bridge.glb` | Self-contained PBR glTF 2.0 binary (`4.3 MB`, 45 materials, 5 cameras) |
| `renders/` | 6 Cycles showcase renders (SE aerial hero, interior West Stand, interior 1974 East Stand, West Stand Millennium Reception exterior, NW aerial overview, and matchday twilight under floodlights) |

## Coordinate System & Collections

Pitch centre sits at `(0, 0, 0)` with Z-up (`1 unit = 1 m`):

- **`01_Pitch_And_Field`** — `103.0 m × 67.5 m` GrassMaster turf, tubular goals with translucent nets, corner flags, East-touchline Home/Away glass dugouts, central players' tunnel, and glowing Chelsea LED perimeter boards.
- **`02_West_Stand`** (`-X`, 2001) — 3 tiers + continuous glazed Millennium Suites executive boxes, double-row white `"CHELSEA"` lower-tier seats, parabolically arched polycarbonate + silver roof, blue space-truss ribs, glazed wind-screens, twin blue A-frame masts & white tension struts, and curved silver/limestone Millennium Reception exterior facade.
- **`03_East_Stand`** (`+X`, 1974) — 3 steep cantilevered tiers, iconic exposed white tubular steel space-frame exoskeleton roof, 9 sloping external rear cantilever legs, blue-accented front brackets, dark-grey `"CHELSEA FOOTBALL CLUB"` SE signage block, and twin blue-and-white striped chimneys.
- **`04_Matthew_Harding_Stand`** (`+Y`, 1996) — 2-tier North end + curved NW/NE corners and exterior drums, 3-facet charcoal roof with gold A-frame tension masts, NW corner LED scoreboard, and NE Chelsea Museum annex.
- **`05_Shed_End_And_Village`** (`-Y`, 1997) — Compact 2-tier South stand + curved SW/SE corners, SE corner LED scoreboard, Chelsea Royal Blue SE exterior drum with `"THE SHED END"` entrance, Millennium & Copthorne Hotels with curved sage-green copper roof pavilions, and SW curved Megastore.
- **`06_Site_Context`** — Fulham concourse plaza, historic Shed Wall, and East-side twin-track West London Railway embankment.
- **`07_Lighting_And_Cameras`** — Nishita London sky / twilight dusk setup, 6 floodlight area rigs, and 5 pre-framed cameras.
