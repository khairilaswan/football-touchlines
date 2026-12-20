# Emirates Stadium (Arsenal FC) — 3D Stadium Model

Headless Blender 4.0+ procedural build of Arsenal FC's **Emirates Stadium** (Holloway, Islington, London N7), modelled at real-world metric scale (`1 BU = 1 m`) from aerial, pitch-level interior, and podium-level exterior reference photography.

## Rebuild & Render

```sh
python3 tools/stadiums/emirates-stadium/generate_textures.py
blender --background --python tools/stadiums/emirates-stadium/build_emirates_stadium.py -- --render --twilight --samples 36
```

- `generate_textures.py` generates all 15 procedural textures in `textures/` (GrassMaster pitch stripes & FIFA markings, East Stand lower-tier giant white Arsenal Cannon seat mosaic, standard Arsenal red seats, Club Level `"Emirates FLY BETTER • Arsenal.com"` white lower fascia, crimson/gold trophy-years upper heritage fascia, perimeter LED boards, smoked-glass executive box mullions, dark louvred `"EMIRATES STADIUM"` red core headers, fair-faced concrete Arsenal Crest core facades, `"1886 • ARSENAL • VICTORIA CONCORDIA CRESCIT"` heritage core murals, circular **Clock End Arsenal Clock**, corner HD scoreboards, red arched `"Emirates"` players' tunnel canopy, `"THE SPIRIT OF HIGHBURY 1913–2006"` tribute wall, and architectural fair-faced concrete panels).
- `build_emirates_stadium.py` constructs all 129 meshes across 7 collections, packs all 15 textures into `emirates_stadium.blend`, exports `emirates_stadium.glb` (glTF 2.0 binary), and optionally renders Cycles views into `renders/`.

## Included Assets

| File | Description |
| :--- | :--- |
| `emirates_stadium.blend` | Native Blender 4.0 project with all 15 textures packed (`129` meshes, `44,754` verts, `34,220` polys) |
| `emirates_stadium.glb` | Self-contained PBR glTF 2.0 binary (`3.73 MB`, 46 materials, 15 embedded images, 5 cameras) |
| `renders/` | 6 Cycles showcase renders (SE aerial hero, interior East Stand white cannon, interior Clock End & Highbury Clock, SW podium promenade exterior with 3D `ARSENAL` letters & Thierry Henry statue, NW aerial overview, and matchday twilight under floodlights) |

## Coordinate System & Collections

Pitch centre sits at `(0, 0, 0)` with Z-up (`1 unit = 1 m`), oriented North–South (`+Y` North Bank, `-Y` Clock End, `+X` East Stand, `-X` West Stand; elevated podium at `Z = +1.5 m`, recessed East Coast Main Line railway at `Z = -4.5 m`):

- **`01_Pitch_And_Field`** — `105.0 m × 68.0 m` GrassMaster turf (`115 × 78 m` total grass) with 18 mowed stripes, tubular goals with translucent nets, red corner flags, West-touchline glass dugouts, red arched `"Emirates"` players' tunnel canopy, and 360° glowing Arsenal LED perimeter ring.
- **`02_Seating_Bowl`** — Continuous 360° sculptural elliptical 4-level bowl: Arsenal red Lower Tier with the giant white **Arsenal Cannon** seat mosaic on East Lower, Club Level middle tier with white `"Emirates FLY BETTER"` fascia, continuous smoked-glass Executive Box ring, and contoured Upper Tier dipping at the 4 corners beneath the glazed sky-drum with crimson/gold trophy-years heritage fascia.
- **`03_Roof_And_Trusses`** — Smooth inward-canted champagne-silver metallic elliptical shell with inner translucent polycarbonate sunlight ring, 4 massive exposed white tubular triangular primary arch trusses (2 N–S + 2 E–W in Emirates' iconic `#` frame) + 28 radial secondary cantilever trusses, circular **Clock End Arsenal Clock** mounted on the South roof truss, NW/SE hanging HD scoreboards, and inner floodlight ring.
- **`04_Exterior_Drum_And_Cores`** — Continuous curved green-tinted glass concourse walls with horizontal silver floor slabs & mullions, glazed upper sky-drum, 8 monumental architectural core blocks crowned with dark louvred glowing red `"EMIRATES STADIUM"` headers (alternating concrete Arsenal Crest facades and `"1886"` heritage murals), and 8 giant white V-shaped tubular tripod roof columns.
- **`05_Podium_And_Landmarks`** — Annular elevated podium concourse & parapet, giant sculptural 3D red **`ARSENAL`** letters, **Thierry Henry** bronze knee-slide statue, **`The Spirit of Highbury`** brushed-steel tribute wall, cast-iron podium cannons, and twin-arm Emirates podium lamps.
- **`06_Site_Context`** — Islington street apron, recessed 4-track East Coast Main Line railway cutting with ballast, steel rails & sleepers, white steel-trussed **Ken Friar** & **Danny Fiszman** pedestrian bridges, glazed Queensland Road residential drum towers, and green embankment trees.
- **`07_Lighting_And_Cameras`** — Nishita sky / North London night-match setup, 8 calibrated floodlight area rigs, and 5 pre-framed cameras.
