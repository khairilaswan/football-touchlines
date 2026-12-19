# MakeHuman match athlete

The 3D match players are a MakeHuman body, fitted to the match rig and
dressed by script. Everything here runs headless; nothing is hand-edited.

```
python3 tools/makehuman/install.py   # once: bpy 5.3.1, MPFB 2.0.18, CC0 asset packs
python3 tools/makehuman/make.py      # ~40 s: writes src/screens/career/live/three/maps/athlete/
python3 tools/makehuman/crowd.py     # ~2 min: writes src/screens/career/live/three/maps/fans.webp
```

`make.py --skip-build` reruns only the fit (keeps the Blender builds in
`/tmp/fsw-makehuman`).

## Steps

- `build.py` (inside Blender's Python) makes one body: a lean footballer
  (muscle 0.6, weight 0.4, narrower shoulders, flatter chest), poses it into
  the match rig's bind pose (limbs straight down, fingers relaxed), applies
  the pose as rest, then adds eyes, eyebrows and the hair styles. It exports
  positions, triangles, UVs, bone weights and joint positions.
- `make.py` builds the base body with its assets and one body per morph
  (mass, muscle, shoulders, cheeks, jaw, nose, features, ears, lips: the
  same names as `identity.ts` morphs), then runs `fit.py`.
- `fit.py` maps the MakeHuman bones onto our 23-bone rig (legs keep the
  0.435 m thigh and shin the gait is tuned for), and builds:
  - the kit: shirt and shorts are smoothed shells of the body that hang
    from the widest point (`hang`), with a turned-in lip at each opening;
    socks are the lower leg pushed out 4 mm; boots are lofted from slices of
    the foot outline, with a flat sole;
  - per-vertex `part` (skin, shirt, shorts, socks, boots, eyes, brows,
    hair style k) and `detail` (trim distance, sleeve/hand, beard, scalp);
  - morph targets (int16, 0.01 mm steps), four detail levels (meshoptimizer
    via `lod.mjs`, one index list per level into one vertex buffer);
  - textures: six skin textures (light to dark) and a features atlas (eyes,
    brows, eight hair styles).

- `finish.py` runs inside Blender on the fresh fit. It shapes the neck,
  waist, shorts, swept hair and sole. It re-computes normals across UV
  seams and converts bevelled curves into laces. The laces and studs add
  912 shared vertices and 1,184 triangles to the nearest level only. Their
  `detail.y` bytes are 200 and 100 respectively. They use the existing
  foot and toe bones. To redo just this step, run `make.py --skip-build`
  with the cached builds so that `fit.py` first restores the original fit.

The game draws it with `athleteModel.ts` (loading, per-player hair style)
and `athleteSurface.ts` (one material per player: kit pattern, trim, name,
number and crest, skin tint, beard, mud, rain, keeper gloves). If the files
fail to load, the code-built body in `athlete.ts` is used.

## Front-row fans

`crowd.py` renders twelve fans with `fans.py` (Cycles, CPU) and packs them
into `maps/fans.webp`: one column per fan, one row per pose (watch, clap,
chant, cheer, despair), 192 x 340 px each. Every pose uses the same
orthographic frame around the hips (0.633 x 1.12 m), so the game swaps
poses on one card. Seated poses for watching and singing, standing ones for
celebrating and despair; face expression units open the mouth and lift the
brows. Clothes listed as `team` are rendered magenta, which the game
recolours to the fan's club (`supporters.ts`, `frontRow`). The rows behind
keep the photo cards in `crowd.webp`.

## Licences

Only CC0 MakeHuman assets go into the game: the base mesh and targets,
`makehuman_system_assets` (eyes, eyebrows, hair, clothes), `skins01`, and
for the fans `shirts01` and `pants01`. Blender and
MPFB are GPL tools; their output is not covered by the GPL.
