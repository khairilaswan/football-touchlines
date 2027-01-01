# Cars

The cars that somebody can look at in the showroom of the dealer are made here. There is no drawing program behind
them: each one is a Python program that describes its surfaces as functions, so a line can be changed and the car built
again.

```
python -m venv .venv && .venv/bin/pip install numpy scipy scikit-image shapely
.venv/bin/python tools/cars/merrow-dart/build.py --draft    # about 3 minutes on 4 cores, grainy light
.venv/bin/python tools/cars/merrow-dart/build.py            # about 5 minutes, what the game ships
.venv/bin/python tools/cars/calder-tourer/build.py          # the other three are made the same way
.venv/bin/python tools/cars/halden-regent/build.py
.venv/bin/python tools/cars/vantello-gt/build.py
```

It needs a C compiler (`cc`) for `carkit/kernel.c` and `carkit/fit.c`. The result goes to `src/cars/models/`: one file for
each car. The Dart also writes `showroom.glb`, the hall that all cars share.

All cars, makers and badges are made up. Nothing here may copy a real car, its badge or its name.

## How a car is made

1. **Body.** `body.py` is one closed skin: a function that is below zero inside the car. It gives the lines of the
   bonnet, the roof, the waist and the corners.
2. **Panels.** `shell.py` cuts that skin along lines into doors, wings, bonnet, tailgate, lamps and glass, and gives every
   edge its gap and its rolled lip.
3. **Everything else.** `exterior.py`, `wheel.py`, `badge.py` and `cabin.py` add what is bolted on, and all of the inside.
4. **Light.** `carkit/bake.py` stands the car in the hall and follows light through it. For each point it keeps how bright
   white paper would be there and how much of the hall it can see. The game does the rest while somebody looks.

## Clean reflections

Paint and glass are mirrors, so a lamp in them shows every fault of the surface below.

- Draw the long lines of a body with `curve(..., give=0.003)`. Such a line passes near its points, not through them, and
  bends evenly.
- Switch something on or off along the car with `step`, never with `np.clip` or `np.maximum`: each of those leaves a
  corner, and the reflection breaks there. Use `smax` and `smin` where two faces meet.
- Thin a panel with `shell.light(sheet, turn=exterior.SHINE)`. No point of it then faces more than that many radians away
  from the skin.
- End a panel before the skin turns up into another one, as the bonnet does before the windscreen.
- Keep the cabin below the skin with `cabin.within`. What is drawn on the skin, like a window, has to be looked up on the
  skin too: see `out` in `cabin.upper_lining`.
- Lay a seam on a cushion as a line of piping. A groove a few millimetres wide is too fine for the points and the light.

## Groups and names

`Car.add(group, material, sheet)` says where a part goes. The car drives towards +z and its left side is at +x, and the
driver is modelled on the left. In a country where people drive on the left, the game moves the driver over.

| group | what it holds | in the game |
| --- | --- | --- |
| `body` | the left half of the outside | and its mirror image |
| `single` | parts of the outside that exist once | as it is |
| `driver` | the lock on the driver's door | goes to the driver's side |
| `plates` | number plates, with a picture | as it is |
| `wheel` | one wheel around its own middle | four times |
| `trim` | the left half of the cabin | and its mirror image |
| `cab` | dashboard, steering wheel, levers | turned over for a wheel on the right |
| `cab_text` | words, screens and the badge | moved over, never mirrored |
| `pedals` | the three pedals around x = 0 | in front of the driver |
| `off` | the passenger's side | opposite the driver |

The material is only a name. `src/cars/finishes.ts` says what it looks like, and a test fails when a name is missing there.
What only one car has, like its wood, its hide and what its screens show, is in `src/cars/looks/`, and goes first.

## Another car

The Dart came first and cuts its own panels. The Tourer, the Regent and the GT share more of the work, so start from one
of them:

- `carkit/form.py` has lines and faces that bend evenly (`flow`, `across`, `smax`, `smin`, `step`).
- `carkit/fit.py` puts an even net over a skin, and takes triangles away where nobody can see it.
- `carkit/panels.py` cuts a net along lines, and gives the pieces their edges and frames.
- `carkit/parts.py` has tyres, brakes, rims, lamps, mirrors, wipers, plates and letters.
- `carkit/cabin.py` has the lining, seats, doors, screens, vents, knobs, belts and the steering wheel.
- `carkit/bring.py` builds the steps side by side, lights them and writes the file.

Copy `calder-tourer/`, give it its own skin, lines and cabin, and change the names in `build.py`. The hall, the lamps, the
viewer and the page stay as they are. Then add its look to `src/cars/looks/` and an entry to `carModels` in
`src/cars/cars.ts`, and the dealer shows a View button for it.

Most of a car is its lines, so give each one its own: the front, the lamps, the sides, the wheels and the dashboard must not
be those of a real car, nor those of another car here.
