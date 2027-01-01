# groundkit

Builds stadium bundles with plain Python. No Blender: `numpy` and `Pillow` are all it needs.
Anfield, the Etihad Stadium, the Nou Camp, the Santiago Bernabéu, the Allianz Stadium, San Siro,
the Allianz Arena, Signal Iduna Park, the Parc des Princes, the Metropolitano, the Tottenham Hotspur
Stadium, St James' Park, Elland Road and the Hill Dickinson Stadium are made with it.
Stamford Bridge, Old Trafford and the Emirates are Blender scenes, exported by `../export_game_bundle.py`. Both roads end in the same `fsw.stadium.v1` folder, and the game can't
tell them apart.

| File | What it does |
| :--- | :--- |
| `mesh.py` | Collects triangles by node and material: sheets, walls, boxes, beams, tubes, trees |
| `stands.py` | Rows, seats, aisles, ways in, side walls, trusses, boards and screens, on straight or curved fronts |
| `oval.py` | A closed front line that bends all the way round, smooth outer shells, and the streets and flats outside |
| `textures.py` | Draws every picture from numbers. No photo goes in |
| `materials.py` | Colours and finishes that all grounds share |
| `glb.py` | Writes the binary glTF, with WebP pictures and one draw per material in a node |
| `bundle.py` | Writes `model.glb`, `lod_low.glb`, `seats.bin` and `meta.json`, and prints what they cost |

A ground's `build.py` has a `build(low)` function that returns the mesh and the seats, and a
`META` table with its name, cameras, boards and lights. Metres throughout, Y up, the pitch centre
at the origin, X along the pitch and +Z towards the dugouts.

Rules that keep a ground working in matches:

- Keep the near wall at z = 40 or further out, or the dugouts stand inside it. The game cuts its
  own tunnel through the middle of that wall.
- The game's turf ends 8 m past the lines. `verge()` lays green carpet from there to the wall, so no
  sky shows at its foot. `underlay()` does the same between the rows of the light model.
- Roofs go in the four `Cutaway_*_Roof` nodes, so cameras can look past them, and everything
  outside the walls goes in `Site_Exterior_Context`.
- The Club Estate shows the ground too, at its real size and on streets of its own. It leaves
  `Site_Exterior_Context` out, so masts, ramps and other parts of the building that stand outside
  the walls go in `Exterior_Outworks` (`bundle.OUTWORKS`). Matches show both.
- `estate` in `META` says how the ground meets the street there, if it isn't level with the pitch:
  `street` is the height of the street above the pitch (below zero if the pitch lies higher), `well` half the length and width of the
  opening that the stands cover, and `hide` the nodes and materials to leave out. The game measures
  the walls itself and gives the club a bigger plot when they need one.
- Letters and names are never drawn into a file. Leave a patch with `lettering()` or a plate, and
  list it under `lettering` in `META`. The game paints its own club and stadium names there.
- `"nameless": True` in `META` keeps club names and crests off everything round the pitch: boards,
  big screens, tunnel, dugouts and flags, in matches and in the Club Estate. Sponsors, colours and
  the score stay.
- `towns` in `META` is for a name that another real ground has too. The bundle then answers to its
  names only for a ground in one of those towns.
- Parts that hang under a roof and have a node of their own, like a ring of screens, go in
  `under_roof` in `META`, by side, so that they are cut away with it.
- Big outer shells go in `no_shadow_cast`, with a plain lining inside that casts instead. A sheet
  that is seen from both sides and casts shadows stripes itself.
- Faces given to `Mesh.add()` by hand wind the way their normals point. The game turns a normal round
  on the back of a face, so one that winds the other way is lit from the wrong side.
