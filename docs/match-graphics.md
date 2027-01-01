# Match graphics and movement tests

## Opening view

Live matches and full replays open in **3D · Dynamic TV** for a player who has
never picked a view. Once they pick one, 2D included, every match opens in it.
Until then the game keeps or puts the match in 2D when:

- WebGL is missing or runs without a graphics card.
- The [resource profile](match-resources.md) is Compact and holds 3D to Low.
- 3D fails to start.
- 3D stays below 24 frames a second at its smallest resolution for three
  readings in a row, about 11 seconds at 20 frames a second.

The last three save 2D as the view and say so beside the menu. A player who
picks 3D again keeps it, however slow it runs. Match Lab still opens in 2D.

To see the first run again, open the developer tools, run
`localStorage.removeItem("fsw.match.view")` in the console and open a match.

## Choosing a preset

Select a 3D camera beside the playback controls in a live match or full replay.
The adjacent quality menu changes the renderer while leaving the match clock
and replay position alone. The first run uses Medium on devices reporting one
to four logical CPU cores and High otherwise. The game remembers a saved choice.
[Resource profiles](match-resources.md) can temporarily lower its effective quality.

| Preset | Maximum render pixels | Shadow map | Nearby 3D spectators | Touchline grass tufts | Ambient occlusion samples | Close-up blur samples |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Low | 740,000 | Off | 0 | 0 | 0 | 0 |
| Medium | 1,450,000 | 1,024² | 440 | 0 | 8 | 6 |
| High | 2,600,000 | 2,048² | 1,400 | 24,000 | 12 | 12 |
| Ultra | 4,100,000 | 4,096² | 3,000 | 70,000 | 16 | 22 |

These are ceilings. The renderer also respects screen density and hardware limits.
In motion, a 45-interval window averaging over 38 ms moves the 3D resolution down
one step, from 100% to 86% to 72% on each axis. Three consecutive windows below
21 ms move it up one step. A live match also draws the same moment again about
ten times a second, to refresh the screen around it. That leaves the window
alone. The tactical overlay stays at its own resolution to keep text and click
targets aligned. Low draws directly to the display. High and Ultra request
half-float colour and up to four hardware samples when supported.

## Watching the match

Choose **3D · TV director** beside the playback speed. In a live match the
director opens with a sixteen-second walk-out and team photos before kick-off.
**Kick off** skips the remaining sequence. The intro only poses the render
skeletons. It never advances the match clock. The operating system's reduced
motion setting skips it automatically.

The director leads the ball from recent movement and widens the view on faster
passes. It cuts to the scorer, technical area and supporters during goal
stoppages while the ball is still over the line. Manual angles stay selected.
**3D · Player cam** follows the highlighted player in a tape clip, otherwise
the carrier or nearest visible player. **3D · Goal line** covers the nearer
end with a midfield buffer to prevent repeated switches.

Instant replays use the existing replay triggers, speed and timeline. Longer
clips open wide, change to the touchline, then use the goal line for action
near goal. Offside review switches to an aerial view for the pass and line.
The director also works in saved matches and Coach's Tape. The score, clock,
shots, on-target totals, xG and reactions come from the viewed frame. Jumping
back before a goal removes it from both the TV and stadium scoreboards.

## Effects and memory

Match cameras use deep focus, like an outside broadcast: a sharp crowd reads
as a full-size stadium, a blurred one as a model. Only the celebration
portraits and the dugout shot keep a shallow lens, which leaves out broken
pixels, since a blur spreads one of those into a black disc. Every preset finishes with
the Khronos PBR Neutral tone curve and a light grade per weather and time of
day (warmer highlights in sun, cooler and flatter in rain and cloud).

Medium, High and Ultra add screen-space ambient occlusion. It samples the
depth buffer at half resolution, blurs the result with a depth-aware filter
and darkens creases and the ground where players stand. Lit surfaces keep
more of their light than shaded ones. Every preset draws soft contact shadows
under each boot and body. Low, which has no shadow map, also lays a long
shadow away from the sun in daylight and four faint ones under the lamps.

High and Ultra add motion blur on camera pans and temporal anti-aliasing.
The two history buffers use eight bytes per rendered pixel together, up to
about 20 MiB on High and 31.3 MiB on Ultra. The occlusion targets add two
half-resolution buffers. In daylight a second 1,024² shadow map follows the
ball. Low skips post-processing altogether. Lighting uses a generated sky, one
strong sun and a weak sky fill, and approximates scattering around the
floodlights. Wet reflections use the environment map.

Under the lamps High and Ultra replace the sun with four banks, one at each
corner. Each has its own shadow map, 1,536² on High and 2,048² on Ultra, that
covers the part of the pitch the camera shows. High and Ultra also let the
lamps glow, with the bloom of the estate's viewer. In a software renderer a
floodlit picture takes 25 to 45% longer than before on those two presets, and
as long as before on Low and Medium. Measure it on a real graphics card.

These figures cover the extra history buffers only. Check the full game,
graphics driver, model and context cache together on target hardware before
setting a minimum GPU or system memory requirement.

## What changes in the scene

- Wetness changes turf roughness and reflected light. The ball, goal posts and
  pitch share the same environment on supported presets. Daylight shadows follow
  the match clock. Snow hides the grass tufts.
- `daylight.ts` works out where the sun and the moon stand from the date, the
  place (`visuals.date` and `visuals.place`) and the clock at the ground, with
  summer time. The lamps are on for a whole match if the sun is within three
  degrees of the horizon by its end, or seven under cloud. A three o'clock
  match in December so ends in the dark, and an evening match in May starts in
  the sun. Saved matches without a place use the middle of western Europe.
  Without a date, a match from six in the evening on is a night match.
- `sky.ts` draws what is behind a floodlit match: dusk, stars, the moon in its
  phase, clouds and the street lights of the town. `eveningOf` says how far the
  light has faded for each height of the sun, and `lights` mixes the colours of
  day and night by it. Everything follows the clock, so a seek finds the same
  sky. The number of lights stays the same through a match, because another
  number makes the renderer compile every material again. A match that needs no
  lamps keeps the daylight sky and lights that it had before.
- `lighting.ts` lights a day match with one strong sun and little else: a dim blue
  sky, green-brown light from the grass and the sky picture, which the stands cut off
  near the horizon. High and Ultra draw the sun's shadows from two maps, one of the
  whole ground with its roofs and a fine one near the camera. `sunShadow.ts` blurs
  each shadow by how far away the thing that throws it is, so it is sharp at the boots
  and soft at the edge of a roof. It extends three.js's own shader once; a test fails
  if an update of three.js moves the lines it needs. Low has neither the sky picture
  nor the film curve of `lens.ts`, so its sun is softer.
- `daySky` in `sky.ts` draws the sky of a day match. Fans are flat pictures, so
  `supporters.ts` looks up in the sun's map whether light reaches their seat and shades
  them as if they were round. It also gives each fan clothes, hair and a complexion that
  differ a little from the next one with the same picture.
- `lawnShader` in `pitch.ts` draws a match's grass. Near the camera on High and Ultra
  it looks down between the blades in 10 or 16 steps, with the brightness of the grass
  picture as the height of the blades. Stripes come from the way the blades lean, so
  they swap as the camera goes round. The training ground keeps the simpler turf.
- `skinning.ts` turns skin and cloth round the joint between two bones instead of mixing
  two positions, so a raised shoulder keeps its shape. The armpit still mixes plainly.
- `raise.ts` adds what no mix of turns can do: the muscle that bunches up over a raised
  arm, and folds that hang the way gravity pulls them. `tools/makehuman/raise.ts` lets the
  cloth fall over four poses of the arm, for the match shirt and for the clothes of the press
  room. An arm that hangs costs nothing. The roll of the arm grows from none at the shoulder
  to all of it at the elbow (`RAISE_ROLL`), or a sleeve is wrung when the forearm turns up.
- Arms have the length of real ones: `arms` in `athlete.json`, which `skeleton()` stretches the
  bones to. Collarbones turn at the breastbone.
  Shadows use the same code (`shadowMaterial`).
- `hairFur.ts` draws short hair near the camera as strands: 9 to 26 thin layers over the
  scalp, on High and Ultra. `furCut` gives each hairstyle its lengths. Long, tied and
  braided hair, and players further away, keep the modelled hair.
- A free camera within about 7 m of a player focuses on them and softly blurs what is
  behind. Every other match view stays sharp.
- Stadium capacity drives the number of rows and tiers. Bay geometry batches
  the seat banks, tunnel entrances, roof, steelwork and lamps. The scoreboard
  uses the goals and period reached by the viewer, including after a rewind.
- `stands.ts` builds the stands for matches and for the club estate. An upper
  deck starts behind the lower one where the stadium plot has room, and hangs
  over its back rows where it does not. Its parapet carries the name of the
  stand. A low open terrace, except the main stand, backs onto a grass bank.
- `tunnel.ts` opens the middle of the main stand for the teams. `tunnelMouth`
  works out how many rows have to make way, and `carve` takes the opening out of
  every wall, row, seat bank and board that crosses it, so nothing is drawn where
  people walk. `coveredTunnel` stands in front of it with the home club's arch, on
  every ground of 8,000 seats and more, or as the stadium design says. An uploaded
  stadium is one closed shell: `modelTunnel` measures where its wall stands and
  leaves the pixels inside the tunnel out in the model's own shader. The model
  files stay as they are. `tunnel.test.ts` walks both teams out of grounds of
  every size and fails if anything solid is in their way.
- `walkout.ts` moves the players until kick-off, on the recorded walk that matches
  use. Behind the officials and the captain, each player has two of thirteen
  habits, picked by their own number so that they keep them all season: waving,
  clapping, praying, jumping, stretching and so on. The moments of the walk-out are
  in `walkoutBeats.ts`, for the 3D view, the 2D view and the captions alike.
- `teamPhoto.ts` poses the team photo after real ones. The tall players stand at
  the back, with one arm over the shoulders of the smaller team-mate beside them
  and that team-mate's arm low across their back. The front row squats and kneels,
  or bends forward, by club. `limbs.ts` places hands and boots and lets knees and
  elbows bend only as hinges, and squatting players lean forward until their elbows
  rest on their thighs. `teamPhoto.test.ts` poses teams of all sizes on the real
  body and fails if an arm goes through somebody, a joint bends too far or a boot
  leaves the grass.
- `flags.ts` waves club flags in the stands as the teams come out and after goals,
  in one draw call. The crowd stands and claps the teams in.
- `standSurfaces.ts` lists the surface behind each colour of the stands: brick,
  concrete, cladding, glass, steel, timber or grass. A new colour that is not
  painted or plastic belongs in that list. Matches read these surfaces from the
  estate's shader with seven maps of 256² on Medium (about 5 MB) and 512² on
  High and Ultra (about 20 MB). Low keeps flat colours and loads no maps.
- The stands write their depth before the crowd and their surfaces after it, so
  that hidden steps and walls cost no shading.
- Shirts, boards and the scoreboard show each club's crest, kit maker and
  sponsors. The simulation sends the names with the match (`MatchBrand`), so a
  replay keeps the sponsors of its day. Matches saved without them have plain
  shirts and the old boards. `brandArt.ts` asks the image studio for the
  pictures through `studio_logo`, which cuts out their background, and waits
  four seconds at most. A club without a studio crest
  gets its drawn one, and a company without a logo its name in letters. A
  replay shows the pictures the studio has today.
- `brand.ts` paints one picture for each kit and shares it between the players:
  1024² on High and Ultra, 512² on Medium and 256² on Low. It holds the chest
  and the sleeve badge. Each player keeps a small picture of their own for the
  name and numbers. The number on the front is on the shorts. Logos that would
  melt into the shirt get an outline, and lettering on stripes and hoops a
  plain panel. Keepers wear the same marks, and substitutes and staff the
  training sponsor.
- The boards round the pitch show the home club and its sponsors, or both
  clubs' sponsors on neutral ground. Uploaded stadiums show up to four of them
  on their LED boards. A club with fewer than two sponsors keeps the old boards.
- An uploaded stadium can leave patches of seats and plates on its walls for the
  game to letter. `surfaces.lettering` in its `meta.json` names the node and which
  of the game's own names to spell: the club, its three-letter code, the last word
  of its name, or the stadium. `stadiumModel.ts` paints them when the ground loads,
  so a renamed club or stadium still reads right and no real wordmark is in a file.
- A stadium with `surfaces.nameless` in its `meta.json` shows no club's name or crest round the
  pitch. Its boards carry only the sponsors, its big screens read HOME and AWAY, and its tunnel,
  dugouts and flags wear the club's colours. The Club Estate goes by it too. The Nou Camp,
  the Santiago Bernabéu, the Allianz Stadium, San Siro, the Allianz Arena, Signal Iduna Park,
  the Parc des Princes, the Metropolitano, the Tottenham Hotspur Stadium, St James' Park, Elland Road
  and the Hill Dickinson Stadium use it.
- Two real grounds can share a name. An uploaded stadium that lists `towns` in its `meta.json`
  answers to its names only for a ground in one of them, so the one in Turin leaves Sydney's
  alone. A ground whose town isn't known, as in an older replay, still gets it, and so does one
  that is set to it by hand (`asset`).
- An uploaded stadium shows the ground as it was. Once a club finishes work that
  changes its stands (`Bowl::reshapes` in `ground.rs`: capacity, tiers, roof,
  hospitality, corners or style), the venue is `rebuilt` for good. Matches and the
  Club Estate then draw the ground from its stand plan. New names, seat colours and
  screens don't count, and neither do edits in the World editor. The estate's own
  notes on these models are in `estate/authored.ts` and `estate/spread.ts`.
- `supporters.ts` groups distant spectators by location so the camera can
  skip entire blocks. The closest visible lower sections get rounded bodies,
  hands and scarves up to the preset limit. Distant sleeves and legs use
  strips between the same joints. Both meshes share a seat, portrait, shirt,
  sunlight and animation, including in grounds loaded from `seats.bin`.
- `atmosphere.ts` keeps short, overlapping crowd cues from events the viewer
  has seen. `crowdPoses.ts` blends them with chants, pauses and individual
  reactions. `crowdRig.ts` solves 24 variations in each of eight chant phases
  per team, with planted feet and two-segment arms. It samples match time
  directly so the same replay frame gives the same pose after a seek.
- `crowdGeometry.ts` holds the portrait rectangles for `crowd.webp` and the
  optional `fans.webp`. When the latter loads, some fans also change expression
  using two pictures from the same column. `crowdMaterial.ts` uses the jacket
  and jersey fabric from the photo sheet. Update the rectangles and fabric
  coordinates together if either sheet is repacked.
- `celebrations.ts` decides what the scoring side does after a goal. Each
  player has a favourite of eight celebrations: a knee slide, a leap, a roar,
  pointing to whoever set it up, looking to the sky, a hand to the ear, tapping
  the badge or arms out like wings. Flair, aggression, teamwork, leadership and
  similar attributes tip the choice, and so do the assist, the ground, a derby
  and a late goal. A second and third goal bring out the next ones. A goal
  against a former club is kept quiet (`visuals.returning`), and a side still
  behind hurries back. Team-mates run over and join in, and the first one there
  gets the hug.
- The match engine still decides where everyone runs and for how long.
  `celebrationSeconds` repeats its rule from `celebration_for` in `play.rs`, so
  change both together. `party` reads only the recorded track up to the frame
  on show, so a pause, a seek and a live match draw the same celebration. It
  hands `players.ts` weights for the arms, knees, lean and facing, and may draw
  a team-mate up to 0.9 m nearer the scorer. The 2D pitch keeps its simpler
  poses. The TV camera stays on the scorer for about five seconds, then cuts to
  the dugout and the crowd (`selectAngle` in `director.ts`).
- `coldWear.ts` picks long sleeves and winter gloves. Keepers always wear long
  sleeves. Outfield players start to below 13 degrees, most do at freezing, and
  one in eight never does. It also passes the captain's armband to the best
  leader on the pitch when the captain goes off.
- Fans chant in sections, respond to match events and begin leaving late in a
  heavy defeat. Departures are visual only. Warm-ups use live bench orders.
  Saved matches show substitutions from the recording without inferring
  unrecorded warm-up decisions.
- A small traffic map accumulates wear every three seconds of match time.
  Seeking backwards rebuilds it from the recorded positions. Planted boots
  flatten nearby tufts, and running kicks up spray, snow or soil.
- Players share five indexed meshes with the same rig and morph order. The
  renderer packs positions, colours and morph deltas into half precision, UVs
  into normalized 16-bit integers, and normals, joint indices and weights into
  8-bit attributes. Screen height controls detail, with separate thresholds for
  entering and leaving each level. The economical mesh is reserved for
  small figures and secondary actors. High and Ultra unlock the closest
  mesh. Face and kit shaders follow exertion, expressions, contact and rain.
- The MakeHuman players have ten expressions, made by `tools/makehuman/faces.py`.
  `feel` in `athleteSurface.ts` mixes them from joy, disappointment, effort and
  tiredness. A player's own temper decides whether he laughs or roars after a goal,
  and whether a miss makes him sad or angry.
- The body is generated in code, proportioned against stock athlete models:
  about 7.6 heads tall, a thick neck, a shirt that tapers from the shoulders
  to a loose hem with a flat crew neck, and sleeves whose seam climbs the
  trapezius so shoulder and sleeve read as one piece. Shorts sit wider than
  the shirt at the hips, with legs cut narrower on the inseam. Legs have
  kneecaps, an inner-thigh teardrop and two calf heads; boots are low cut.
  Close meshes get open hands with four fingers and a thumb; small figures
  keep a mitten. Shirt prints carry a fine knit. Medium and above bump-map
  drape folds into shirts and shorts and ring folds into sleeves, fading them
  out before they would shimmer at a distance. Ears, neck and limbs take half
  their tone from the painted cheeks so the face matches the head.

## Offline textures

The original WebP files remain available if the KTX2 decoder fails or times out.
The build includes the Basis worker code and WebAssembly supplied by Three.js.
To regenerate the compressed maps from the repository root, use ImageMagick
and the Basis Universal encoder (tested with encoder v1.15).

```sh
maps=src/screens/career/live/three/maps
tmp=$(mktemp -d)
magick "$maps/turf.webp" "PNG32:$tmp/turf.png"
magick "$maps/crowd.webp" "PNG32:$tmp/crowd.png"
basisu -ktx2 -mipmap -y_flip -q 200 -no_multithreading -linear -resample 1024 1024 -file "$tmp/turf.png" -output_file "$maps/turf.ktx2"
basisu -ktx2 -mipmap -y_flip -q 200 -no_multithreading -file "$tmp/crowd.png" -output_file "$maps/crowd.ktx2"
```

To check a desktop build, play the same recorded passage in each preset. Use
a full stadium, a rainy evening and a daylight match. Check a close camera and
an aerial camera, seek across a goal, pause, switch quality, then return to 2D.
The 3D canvas exposes `data-quality` and `data-texture` for diagnostics. The
renderer reports draw calls, triangle and texture counts, nearby spectators
and resolution scale in `metrics`. Measure frame times on the target GPU after
warm-up, including a sustained session to check for memory growth.

## Club Estate and Club tour

The Club Estate, the Club tour, the Masterplan and the Stadium designer use one
3D viewer. It follows the quality preset that the match saves. To change the
preset, open a match and use the quality menu there.

The viewer draws only when something changes. After a change it draws some more
frames to smooth the picture, then it stops. Wind in leaves and grass runs only
while you walk or look around, and the reduced motion setting turns it off.

"Watch training" puts the real squad on the training pitch, and then the viewer
draws all the time until you press Pause. Rust says who does what in each hour of
the plan (`career/training_ground.rs`). `estate/drills.ts` turns that into a
recording like that of a match, `estate/squad.ts` plays it with the bodies of the
match view, and `estate/stretches.ts` bends them for the stretches. The practice
match is a real recording of the match engine. It has no effect on the career.
The U21s and the U18s have the same view, with their own plan and players. A
visit to one of them can go in the diary, and the view opens on arrival.

| Part of the picture | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: |
| Surface maps, 16 in one array | Plain colours | 512² | 1,024² | 1,024² |
| Sun shadow maps, 2,048² each | 0 | 1 | 3 | 4 |
| Samples per shadow | 0 | 8 | 10 | 16, soft edges |
| Reflections of the surroundings | Off | 256² | 512² | 1,024² |
| Furnished rooms behind windows | Off | Off | On | On |
| Trees with all their leaves | 0 | 12 | 40 | 90 |
| Picture of one spray of leaves | 128² | 256² | 512² | 512² |
| Small parts, cars and people in full, up to | Off | 40 m | 55 m | 90 m |
| Tufts of grass near the feet | 0 | 0 | 15,000 | 38,000 |
| Wind, and glow around lamps | Off | Off | On | On |
| Width of the cloud map | 1,536 | 1,536 | 3,072 | 3,072 |
| Extra frames for a still picture | 0 | 8 | 12 | 16 |

The render pixels, the ambient occlusion and the lower resolution of a slow
view come from the match presets above.

### Surfaces and memory

Code paints every surface of the estate, such as brick, paving, timber, cloth
and leaves. The estate needs no download and no picture files of its own. On
Medium and above the pitches also read the turf map of the match. Workers paint
the surfaces on the first visit after the game starts. Until they are ready, the
view shows plain colours and small leaves. The painted pixels stay in main
memory, so the next visit only uploads them. They take 32 MiB on Medium and
128 MiB on High and Ultra. If no worker can start, the plain colours stay.

| Texture memory at 1280 × 720 | Low | Medium | High | Ultra |
| --- | ---: | ---: | ---: | ---: |
| Walk, in front of the stadium | 42 MB | 178 MB | 376 MB | 480 MB |
| Orbit, the whole estate | 44 MB | 178 MB | 336 MB | 416 MB |

These numbers add up the textures and render targets of a top-tier club. They
leave out geometry, the multisampled buffers and what the driver adds. The turf
map counts uncompressed here. A compressed map takes less. A larger window needs
more memory for the picture itself. The dressing room adds 3 MB on Low, 18 MB on
Medium, 23 MB on High and 32 MB on Ultra.

On High the two arrays of surface maps take 171 MB. Each shadow map takes 16 MB
for depth and 4 MB for colour. A shadow map that would cover the whole estate
shares the last map, so High draws one map in the overview and Ultra draws two.

### If the estate is slow

1. Choose the next lower preset. Medium needs about half of the texture memory of
   High, and one shadow map instead of three.
2. Make the window smaller. The cost of the lens and the lighting grows with the
   number of pixels.
3. To find the cause, choose **Render stats** in the Club tour. It shows draw
   calls, geometries and textures.
4. In the code, change one number in `budget.ts` and compare. Start with
   `cascades`, then `maps`, then `trees` and `near`. On Low, try `antialias` in
   `viewer.ts` first.

### Where the code lives

All files are in `src/facilities/estate`.

| File | What it does |
| --- | --- |
| `viewer.ts` | Opens the view, draws frames, moves the camera and takes edits |
| `budget.ts` | What each preset spends |
| `parts.ts` | Keeps the groups of the site that an edit does not change |
| `plan.ts`, `layout.ts` | Where everything stands, without any 3D code |
| `architecture.ts` | `Structure`, which collects boxes, pipes and shapes into few draws |
| `buildings.ts`, `houses.ts`, `grounds.ts`, `training.ts`, `works.ts` | Buildings, pitches and building sites |
| `landscape.ts`, `streets.ts`, `trees.ts`, `treeShapes.ts`, `grass.ts` | Land, roads and plants |
| `vehicles.ts`, `people.ts`, `props.ts` | Cars, people and small things |
| `layers.ts`, `generator.ts`, `leaves.ts`, `generator.worker.ts` | Table of the surfaces, and the code that paints them |
| `materials.ts` | The shared materials that read those maps |
| `lighting.ts`, `cascades.ts`, `atmosphere.ts` | Sun, shadows, reflections, sky and clouds |
| `dressingRoom.ts`, `locker.ts`, `kit.ts`, `roomLight.ts` | The dressing room and its light |

Keep these rules when you change the code:

- **Edits.** `update(plan)` keeps the canvas and the camera. A plan with the same
  content changes nothing. A plot keeps its group while the plot and
  `clubOf(plan)` stay the same. If a builder needs more from the plan, add it to
  `Club` in `plan.ts`. Then it becomes part of the key.
- **Freeing.** Each viewer owns its geometry, textures and materials. Never share
  them between two viewers. A viewer may keep painted pixels and plain templates
  in a module, and must clone a template before it draws it. Materials with
  `userData.shared` live as long as the viewer.
- **Replaced groups.** The viewer frees them after the next frame, so that new
  materials can take over the compiled shaders.
- **Surfaces.** Give every new mesh its surface and colour with `Structure` or
  `coat`. The order in `layers.ts` is the order of the layers in the texture
  arrays.
- **Low.** Low has no shadow map, no reflections and no lens. Look at each change
  there too.
- **Match files.** The estate uses the lens, the turf, the stands and the bodies
  of the match. The match view must look the same after any change to them.

## Press conference room

A press conference opens in a 3D room. The player sits at the top table and
looks out at the press. **Press seats** shows the table from the other side, and
**Text** shows the old screen. The choice is kept. Without a graphics card, or
with too little memory beside the AI, the text opens by itself.

The reporters are those of the game. Strangers fill the room: five on Low, nine
on Medium and up to fourteen on High and Ultra, fewer at a small club. The room
draws 30 pictures a second, and 22 while the AI writes. Camera flashes come at
most every 0.45 seconds, and never when the system asks for less motion. Keep
that limit, because faster flashes are not safe for everybody.

Who asks next is a rule of the game, in `crates/fsw-core/src/talk/press.rs`, so
the room and the text follow the same one. Hands stay down while a reporter asks
and the manager answers. After the answer the same reporter may follow up.
Otherwise everybody who still has a question raises a hand, and the manager
calls on one of them (`call_on`). Without a choice the press officer picks after
eight seconds, television first. The clock waits while the room takes the answer
in, and while the player looks at a name. Nobody can swap a reporter who has the
floor.

Before it starts the manager may bring one person from the club along, any
player or member of staff (`PressSeat.tsx`, rules in
`crates/fsw-core/src/talk/press_guest.rs`). The game suggests up to three who
fit the day. Whoever has fallen out with the manager says no. At an unveiling
the new signing is there without being asked, and the top cup of the continent
asks for a player. The reporters have two questions for the guest. The manager
can also pass on a question, ask for a view first, or answer in the guest's
place. Passing on what only the manager can answer is a dodge. How a guest
answers comes from personality, mood, trust and the question. A model only words
it. The papers print the best line under the guest's name.

With a guest the table has three places: the manager, the guest, and the press
officer at the end. The room is set up again for that, so `PressRoom3D` gets a
new `key`. From your own seat the view turns to the side while the guest speaks.

Until the room is there, `PressLoading.tsx` covers it. All other files are in
`src/talk/press3d`, except the choice between two questions: `PressHands.tsx`
and `usePressFloor.ts` in `src/talk`.

| File | What it does |
| --- | --- |
| `plan.ts` | Who comes, where they sit, what they wear and how they react, without any 3D code |
| `room.ts` | Opens the view, draws frames, moves the two cameras and passes on the mood |
| `stage.ts`, `board.ts`, `props.ts` | Walls, table and lights, the board with crest and sponsors, laptops and microphones |
| `guest.ts` | Moves one person: types, writes, raises a hand, laughs |
| `person.ts`, `cloth.ts`, `wardrobe.ts` | The match body in everyday clothes, see `tools/makehuman/README.md` |
| `PressRoom3D.tsx`, `usePressView.ts` | The view inside the chat window, and when it opens |

## Simulation and replay timing

Both views use one match simulation. Physics rates stay the same across
graphics presets and [AI profiles](match-resources.md).

| System | Rate | Purpose |
| --- | --- | --- |
| Match clock | 10 Hz | Tactical decisions, fatigue, commentary and event indexing |
| Player movement | 30 Hz | Three steps per tick for acceleration, turning and stopping |
| Ball in flight | 60–240 Hz | Six to 24 steps per tick, at least 12 on shots |
| Playback | Display refresh | Interpolate recorded positions in both 2D and 3D |

Flight steps align with the player samples. The engine aims for about 25 cm
of travel per step up to the limit. For outfield contacts it checks the
nearest point of the ball's path relative to the moving player between
successive steps. Recorded contacts can occur between samples. Their
positions and millisecond offsets from the end of the tick drive playback,
including the ball path, player actions and sound.

New live chunks and saved replays keep the original 10 Hz frames and add
an optional R1 position track called `fine`. Each tick ends with three
samples at centimetre precision. Each sample stores the ball's three
coordinates and 22 pairs of player coordinates. At 60,000 ticks this adds
about 16.1 MiB per decoded copy (60,000 × 3 × 47 × 2 bytes). Actual disk
size varies with compression. Unrecorded matches skip this track. Replays
without it keep their original 10 Hz interpolation. The decoder rejects
misaligned tracks.

## Ball control, movement and saves in phases 13–16

Start a new match to see the new interactions. The same match drives 2D,
each 3D camera, and saved replays. Changing cameras, graphics quality or
the conversation model leaves the simulation running at the rates above.

| Phase | What to look for | What the engine or viewer uses |
| --- | --- | --- |
| 13 | A sprint pushes the ball further ahead. A defender can reach a heavy touch. | First touch, dribbling, pressure, direction and pace determine the next contact. Between touches, the ball rolls at the movement rate. |
| 14 | A defender can move sideways or backwards while watching the ball. A runner plants a foot before a cut. | The viewer matches current velocity and up to two future frames to 32 combinations of pace and direction. It adjusts the stride, layers authored poses and places the boots and gloves using inverse kinematics. |
| 15 | A keeper can take a step, spread, dive, claim, catch, punch, tip or parry. | The keeper reads the predicted crossing point. Obstructed vision, momentum and time spent recovering affect when the keeper can reach the next shot. |
| 16 | Shots dip or curl, rebounds vary by contact, and the net moves first at the strike point. | Rotation affects the simulated flight. Surface normals and grip determine rebounds. Playback adds brief compression, frame vibration and a wave through the net. |

Match bodies move on real recordings and hand-keyed takes, packed in
`maps/motion/` (see `tools/motion/README.md`). `mover.ts` blends walking,
running, side steps and standing by pace and direction, and holds each
planted boot on its spot. `actions.ts` picks a take for every header, tackle,
fall, save, kick and high ball, and times it so its own contact falls on the
recorded instant. Boots stand 12 mm deep in the turf (`PRESS` in
`capture.ts`), so the studs do not hold a player above the grass, and a boot
that bears weight always touches it. The body may stray up to a metre from the 2D position for
that, then drifts back. A controlled high ball now drops from the body to the
boot; the recording puts it straight on the grass. If the file fails to load,
or a body has no recordings, the older formulas take over. The ball and net
response use a simplified impact model. The net wave is visual and cannot
change a goal decision.

### The ball between touches, and at a dead ball

The recording stops the ball for a tenth of a second before each pass, plays
some touches from spots no boot could reach, and moves a dead ball straight
from where it went out to where it is played. `ballPath.ts` draws it as a ball
moves instead: rolling from boot to boot, in one curve from a kick to the next
touch, at most about 60 cm from the recorded spot at the touch itself. In 3D
and in 2D the player, the ball and the sound agree on that spot.

`deadBall.ts` fills in what happens between the whistle and the restart. The
ball runs on to the boards. A ball boy throws or rolls another one on. The
taker catches it, picks it up or walks to it, and puts it down with both
hands, with one, or under the sole. Then they step back, look round, and run
up. A goalkeeper may wave the team up the pitch. An arm goes up before a
corner or a crossed free kick. After a goal the goalkeeper fetches the ball
from the net and kicks it back to the middle.

- The spot, the taker and the moment of the kick stay as recorded. Neither
  file writes to the recording, so results, statistics and saved replays do
  not change.
- **Full Match** shows all of it. The highlight modes cut long stoppages to
  their last 2.5 seconds, so they show the run-up and the raised arm.
- A live match is planned from what it has recorded so far, about ten seconds
  ahead. A step already shown is never changed.
- A penalty has the same moves. None came up in the four simulated matches
  used for the checks, so only a made-up one has been tested.

To check it, open a new match in **Full Match** at 1×, and follow a goal kick,
a corner, a throw-in and a free kick from the whistle on.

### Checking a replay

Use the touchline camera at 1× to check a dribble under pressure, then
pause near a pass. Change to 2D and back. The player touching the ball and
the instant of release should agree. Use the end camera to check a shot,
the keeper's first movement, and the direction of any rebound. Seek across
half-time to check the net switches ends.

New move records can include `control`, `surface`, `save` and `spin`. The last
field gives angular velocity about pitch length, width and height in radians
per second. The fields are optional for older recordings. A `carry` can
specify a foot without counting as a pass or producing a kick sound.

To export a deterministic full match for inspection, set `FSW_REPLAY_OUT`
to an unused file path and run the following command. The file contains a
serialized match outcome, including its replay. It is a test fixture.

```sh
cargo test -p fsw-core --lib export_contact_replay -- --ignored
```

## Paired match comparison

The paired test uses the same squads, weather and seed in each pair, and
alternates execution order. The baseline uses one movement step per tick,
the previous adaptive flight solver and endpoint contacts. The new run uses
all three changes together. Both use the current decision logic, including
first-time passes, with replay capture disabled. The default is 1,000 pairs.
Set `FSW_PAIRS` to adjust the sample size.

```sh
cargo test --release -p fsw-core --lib paired_match_rates -- --ignored --nocapture
```

### Phase 12 results

The Linux test build ran 1,000 pairs (2,000 simulations) with optimization
level 1, debug information disabled and seven Rayon workers. Values are
means per full match. Other build and test jobs shared the machine.

| Solver | Home goals | Away goals | Shots | Passes | xG | Fouls | Elapsed per simulation |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous movement and flight | 1.483 | 1.334 | 32.843 | 1,302.376 | 2.794 | 20.882 | 2.552 s |
| 30 Hz movement and new flight | 1.441 | 1.334 | 31.709 | 1,290.575 | 2.805 | 20.803 | 2.965 s |

Mean total goals moved from 2.817 to 2.775 and shots fell by 1.134 per
match. Expected goals increased by 0.011. Final scores changed in 922
pairs. Re-simulating an old seed can produce a different result. Existing
recordings still play their saved events and positions.

The full simulation took about 16% longer on average under this load.
This comparison measures the combined physics changes for one matchup.
It does not establish a realism improvement or predict frame rate, peak
memory or live AI latency on a target PC.

## Earlier movement experiment

These results predate the flight and recording changes above. The four-rate
test still exists for comparing movement rates with today's solver.

Run the experiment on a target desktop with the following command.

```sh
cargo test --release -p fsw-core --lib benchmark_movement_frequency -- --ignored --nocapture --test-threads=1
```

The initial Linux run used the test profile with optimization level 1 and debug
information disabled. After one warm-up, four seeds (3, 11, 19 and 37) each ran
at all four rates in rotated order. Time is the median elapsed duration of
running and finishing one recorded match. Error is the mean position difference
from a 120 Hz numerical reference in a separate 12-second sprint, cut, reversal
and stop drill. Shots, passes, expected goals and fouls are totals across four
matches per rate.

| Movement | Median time | Drill error | Scores changed vs 10 Hz | Shots | Passes | xG | Fouls |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 Hz | 1,432.1 ms | 22.60 cm | 0/4 | 125 | 5,125 | 10.45 | 78 |
| 20 Hz | 1,522.2 ms | 10.29 cm | 4/4 | 119 | 5,100 | 9.90 | 82 |
| 30 Hz | 1,664.2 ms | 6.18 cm | 3/4 | 129 | 5,127 | 11.00 | 71 |
| 60 Hz | 2,057.5 ms | 2.07 cm | 2/4 | 107 | 5,107 | 8.06 | 96 |

Finer movement reduced numerical error and took more time in this drill.
The four fixtures alone cannot establish a gameplay improvement. Measure
recording time, match playback and inference on each target PC separately.
