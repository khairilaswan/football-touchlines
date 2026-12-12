# Match graphics and movement tests

## Choosing a preset

Select a 3D camera beside the playback controls in a live match or full replay.
The adjacent quality menu changes the renderer while leaving the match clock
and replay position alone. The first run uses Medium on devices reporting one
to four logical CPU cores and High otherwise. A saved choice takes priority.

| Preset | Maximum render pixels | Shadow map | Nearby 3D spectators | Touchline grass tufts | Depth blur samples |
| --- | ---: | ---: | ---: | ---: | ---: |
| Low | 740,000 | Off | 0 | 0 | 0 |
| Medium | 1,450,000 | 1,024² | 440 | 0 | 6 |
| High | 2,600,000 | 2,048² | 1,400 | 15,000 | 12 |
| Ultra | 4,100,000 | 4,096² | 3,000 | 38,000 | 22 |

These are ceilings. The renderer also respects screen density and hardware limits.
In motion, a 45-interval window averaging over 38 ms moves the 3D resolution down
one step, from 100% to 86% to 72% on each axis. Three consecutive windows below
21 ms move it up one step. The tactical overlay stays at its own resolution to
keep text and click targets aligned. Low draws directly to the display. High and
Ultra request half-float colour and up to four hardware samples when supported.

## What changes in the scene

- Wetness changes turf roughness and reflected light. The ball, goal posts and
  pitch share the same environment on supported presets. Daylight shadows follow
  the match clock. Night matches use floodlights. Snow hides the grass tufts.
- Stadium capacity drives the number of rows and tiers. Bay geometry batches
  the seat banks, tunnel entrances, roof, steelwork and lamps. The scoreboard
  uses the goals and period reached by the viewer, including after a rewind.
- Occupied seats use an animated texture atlas in the distance. Visible lower
  sections switch to animated bodies as they fill more of the screen. The
  closest eligible sections get priority. Both representations use the same
  seat positions, team affiliation and reaction timing.
- Players share three indexed meshes with the same rig and morph order. The
  renderer packs positions, colours and morph deltas into half precision, UVs
  into normalized 16-bit integers, and normals, joint indices and weights into
  8-bit attributes. Screen height controls detail, with separate thresholds for
  entering and leaving each level.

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

## Movement frequency decision

Keep the game at 10 Hz with adaptive ball substeps. The test-only experiment
changes how often players move inside each simulation tick. Decisions, ball
updates and replay sampling keep their existing cadence. The benchmark checks
that all replay tracks stay aligned. Graphics settings do not enter the engine.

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

The finer steps reduced numerical error and cost more time. The four paired
fixtures show sensitivity to the rate. They are too few to establish a gameplay
improvement. Before changing the default, repeat release timings on target
hardware and compare a larger fixture set for goal distribution, possession,
fouls, stamina, keeper contacts, and live versus recorded match consistency.
