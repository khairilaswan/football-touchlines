# groundkit

Builds stadium bundles with plain Python. No Blender: `numpy` and `Pillow` are all it needs.
Anfield and the Etihad Stadium are made with it. Stamford Bridge, Old Trafford and the Emirates
are Blender scenes, exported by `../export_game_bundle.py`. Both roads end in the same
`fsw.stadium.v1` folder, and the game can't tell them apart.

| File | What it does |
| :--- | :--- |
| `mesh.py` | Collects triangles by node and material: sheets, walls, boxes, beams, tubes, trees |
| `stands.py` | Rows, seats, aisles, ways in, side walls, trusses, boards and screens, on straight or curved fronts |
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
- Roofs go in the four `Cutaway_*_Roof` nodes, so cameras can look past them, and everything
  outside the walls goes in `Site_Exterior_Context`.
- The Club Estate shows the ground too, at its real size and on streets of its own. It leaves
  `Site_Exterior_Context` out, so masts, ramps and other parts of the building that stand outside
  the walls go in `Exterior_Outworks` (`bundle.OUTWORKS`). Matches hide both.
- `estate` in `META` says how the ground meets the street there, if it isn't level with the pitch:
  `street` is the height of the street above the pitch, `well` half the length and width of the
  opening that the stands cover, and `hide` the nodes and materials to leave out. The game measures
  the walls itself and gives the club a bigger plot when they need one.
- Letters and names are never drawn into a file. Leave a patch with `lettering()` or a plate, and
  list it under `lettering` in `META`. The game paints its own club and stadium names there.
