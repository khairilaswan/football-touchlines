# MakeHuman match athlete

The 3D match players are a MakeHuman body, fitted to the match rig and
dressed by script. Everything here runs headless; nothing is hand-edited.

```
python3 tools/makehuman/install.py   # once: bpy 5.3.1, MPFB 2.0.18, CC0 asset packs
python3 tools/makehuman/make.py      # ~75 s: writes src/screens/career/live/three/maps/athlete/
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
  - a first kit, which `kit.py` takes weights and morphs from: shirt and
    shorts are smoothed shells of the body that hang
    from the widest point (`hang`), with a turned-in lip at each opening;
    socks are the lower leg pushed out 4 mm; boots are lofted from slices of
    the foot outline, with a flat sole;
  - per-vertex `part` (skin, shirt, shorts, socks, boots, eyes, brows,
    hair style k) and `detail` (trim distance, sleeve/hand, beard, scalp);
  - morph targets (int16, 0.01 mm steps), four detail levels (meshoptimizer
    via `lod.mjs`, one index list per level into one vertex buffer);
  - textures: six skin textures (light to dark) and a features atlas (eyes,
    brows, eight hair styles).

- MakeHuman's upper arm is 3 cm short for a man of this height, so `arms` in
  `athlete.json` holds the lengths of de Leva (1996), and `skeleton()` stretches
  the two bones to them. `tools/motion/fit.py` holds the same lengths: bake the
  clips again when they change.
- `finish.py` runs inside Blender on the fresh fit. It shapes the neck,
  waist, shorts and swept hair, and re-computes normals across UV seams.
  To redo just this step, run `make.py --skip-build` with the cached builds
  so that `fit.py` first restores the original fit.
- `kit.py` (numpy, scipy and Pillow, no Blender) then swaps the fitted kit
  for one that is cut and sewn, like real clothes:
  - every garment is a few rectangular patches: front, back, shoulders and
    sleeves for the shirt; hips and legs for the shorts; one wrap per sock;
    an upper, sole plate, tongue, laces and studs for each boot. A detail
    level is every second or fourth row and column of the same vertices;
  - patches lie on smooth distance shapes (`shirt_shape`, `shorts_shape`,
    `last_shape`), are relaxed until the cells are even, and borrow bone
    weights and body morphs from the fitted shells (`wear`). The shirt is
    cut with the arms a little out, then taken back to the bind pose;
  - skin under the kit is drawn in or left out (`tuck`), so none shows
    through on heavy bodies or in the simpler levels;
  - creases, seams, padding and eyelets are worked out in 3D and drawn into
    one shared picture, `kit.webp`: slope in red and green, depth in blue,
    1.52 m across. The fine knit is added by the shader;
  - `detail` on the kit: x is the distance from the hem, cuff or top of the
    sock over 5 cm (on boots: the dark inside), y the sleeve (on boots: 13
    tongue, 30 plate, 100 studs, 160 the band of a boot without laces, 200
    laces, 0 upper; on socks: 255 a boot's collar), z on boots the distance
    from the opening over 4 cm, w a soft shadow in tight corners.
- Players don't all wear the kit alike, and `kit.py` makes what they choose from:
  - the shirt and shorts are cut a second time with `LOOSE` at 1. The way
    from the usual cut to that one is a morph (`shirt`, `shorts`), which the
    game also uses a little below 0 for a tight fit;
  - three socks (`SOCK`): up to the knee, over it, and pushed down the calf.
    The body has no skin inside its socks, so `cut_calf` adds bare calves;
  - three boots: laces, a stretchy band instead (`cut_band`), and laces with
    a knitted collar (`cut_collar`);
  - `worn` in `athlete.json` lists the triangles of each, per detail level.
    A player's geometry holds only what they wear.

- `faces.py` (numpy, scipy and Pillow; one short Blender build that it keeps) runs
  last and gives the athlete a face that moves. To redo just this step, pass
  the output of `kit.py` with `--from <dir>`:
  - `FACES` mixes MakeHuman's small movements of the face ("expression units")
    into the ten expressions of the game, such as a laugh or a roar. Each moves
    the cheeks, lids, brows, nose, lips and jaw together. `--units` writes the
    single movements instead, to look at them one by one;
  - every vertex of the head finds its own point on the MakeHuman body. Only
    about 2,500 vertices move, so `faces` in `athlete.json` has a small table
    (place and normal, int16) and a row number for each vertex. All players
    share one picture made from it;
  - it adds teeth, a tongue and upper lashes. The teeth are two bent strips
    with a drawn picture, because MakeHuman's 7,000 triangles get ragged when
    simplified. The walls of the mouth are dark (`detail.x` of the skin is 0).

- `limbs.py` is called by `kit.py` before it cuts the kit. It shapes what the
  kit leaves bare: arms, hands, thighs, knees and neck.
  - Each limb is laid flat, by angle round it and height up it. Muscles,
    bones, tendons, veins and creases are strands and dots on that map
    (`ARM_MUSCLES`, `LEG_BONES` and so on), in metres;
  - the broad shape goes into the body, on a mesh twice as fine in the
    closest level. It also goes into the `muscle` and `mass` morphs, so
    strong players show more of it and heavy ones less;
  - what the mesh can't carry goes into free corners of `kit.webp`: slope in
    red and green, changes of tone in blue. `charts` in `athlete.json` says
    where, and `limbAt` in the shader reads it by the same angle and height.

  `kit.py` takes the output of `finish.py`. To run it alone on the files of an
  earlier commit, put those in a folder and pass `--from <folder>`.

The game draws it with `athleteModel.ts` (loading, per-player hair style)
and `athleteSurface.ts` (one material per player: kit pattern, trim, name,
number and crest, boot design, skin tint, joints, arm and leg hair, beard,
mud, rain, keeper gloves). `kitChoices.ts` settles who wears what, from the
player's id, position and flair. If the files fail to load, the code-built
body in `athlete.ts` is used.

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

## Shoulders of a raised arm

Skinning mixes the turns of two bones. No such mix makes a muscle bunch up, so
on a raised arm the sleeve caves in and its seam crumples in the armpit. And the
folds were draped with the arms down: turned with the arm they defy gravity.

```
bun tools/makehuman/raise.ts            # the shirt of the athlete and the clothes of the press room, ~1 min
bun tools/makehuman/raise.ts clothes    # only the clothes
```

`raise.ts` irons the old folds out and lets the cloth fall anew. The arm goes up
from the side in small steps, to four poses: out to the side, raised like a hand
in class, straight up, and out in front. Gravity pulls, threads do not stretch,
and a simple body holds the cloth up (ribs, collarbone, the muscle over the
joint, the two folds of the armpit, the elbow). Neck, waist and cuffs stay where
they are. A short sleeve cannot slide up the arm, because there is no skin under
it. `raise.bin` holds the difference to plain skinning: for each vertex its
number, then for each pose its way, the turn of its normal and the change of the
light that is painted on the press clothes. `three/raise.ts` mixes the poses by
where the arm points. Run it last, after every change to the shirt, the clothes
or the joints.

## Clothes of the press room

`wardrobe/` dresses the same body in everyday clothes, for him and for her:
shirt, jumper, zip top, hoodie, jacket and trousers.

```
python3 tools/makehuman/wardrobe/make.py <folder>   # ~8 min: writes src/talk/press3d/maps/
```

`<folder>` is one where you ran `npm install meshoptimizer`. With `--skip-drape`
it only sews and packs again, in a minute.

- `make.py` builds the bodies with `build.py`: a man and a woman who sit at a
  desk, both of them heavier, and the athlete. `rig.py` puts them on our 23 bones.
- `drape.py` cuts a loose shell round the body with the arms out. Then the body
  sits down inside it in Blender's cloth simulation, so that the folds at the
  elbows, hips and waist are those of real cloth. The result goes back to the
  bind pose through its weights. Whoever sits like this in the game wears
  exactly those folds. The simulation runs on several threads, so a new fall
  can move a fold by some millimetres.
- `tailor.py` sews on what makes it a shirt or a jacket: collars, plackets,
  lapels, hoods, ribbed bands and pockets. It keeps the cloth off the skin,
  turns in the edges and works out how much light reaches each fold.
- `woman.py` moves every point of the match athlete from his body to hers. That
  is a morph target, so she shares his textures, face and expressions.
- `pack.py` makes three simpler levels of each garment and writes
  `wardrobe.bin` and `wardrobe.json`.

`wardrobe.ts` loads them, `cloth.ts` draws the weave, stripes and checks, and
`person.ts` puts skin, hair and clothes together. The clothes hold for somebody
who sits. Nobody in them should stand or walk before they get a second fall of
the cloth.

## Licences

Only CC0 MakeHuman assets go into the game: the base mesh and targets,
`makehuman_system_assets` (eyes, eyebrows, hair, clothes), `skins01`, and
for the fans `shirts01` and `pants01`. Blender and
MPFB are GPL tools; their output is not covered by the GPL.
