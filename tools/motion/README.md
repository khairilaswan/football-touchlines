# Match movement

The 3D match players move on recordings of real people, with the football
moves nobody has recorded for free (slides, dives, kicks) keyed by hand in
the same format. These scripts bake 60 clips into one 655,218-byte file.

```
python3 -m pip install numpy scipy h5py
python3 tools/motion/make.py   # writes src/screens/career/live/three/maps/motion/
```

The first run downloads the recordings (about 460 MB) to `/tmp/fsw-motion`.
Set `MOTION_LIBRARY` to use a copy from somewhere else.

## Where the recordings come from

- Walking, running, side steps, standing, jumping, rolling, falling and
  getting up come from the Carnegie Mellon University Graphics Lab motion
  capture database, mocap.cs.cmu.edu, created with funding from NSF
  EIA-0196217. Its FAQ says: "The motion capture data may be copied,
  modified, or redistributed without permission." Its home page says: "You
  may include this data in commercially-sold products, but you may not
  resell this data directly, even in converted form." So the game may ship
  and sell with it, but `motion.bin` must not be sold on its own.
- A thank-you in the game's credits would be fair. The lab's own wording:
  "The data used in this project was obtained from mocap.cs.cmu.edu. The
  database was created with funding from NSF EIA-0196217."
- The download is Google DeepMind's cleaned-up export of that library,
  named in the Apache-2.0 `dm-control` package.
- Everything else (the legs of a fast run, slide, toe poke, block, dives,
  scoop, spread, kicks, chest, thigh and boot control, the diving header's
  flight, putting the ball down) is ours.

`maps/motion/` holds only our own bake for our own rig. No recording of a
known player, and no data from another game, is in it.

## Files

- `fit.py` reads a recording and turns its skeleton into the match rig's 21
  moving joints.
- `gaits.py` finds one clean step in each recording, joins it to its mirror
  image, and closes the cycle. The additional 13 cycles cover relaxed walks,
  walking, jogging, running, the push towards a sprint, walking backwards and
  stepping sideways. The retreat cycles come from recordings of people
  walking backwards. Side steps use a full cycle to keep the timing of the
  trailing foot.
- `runs.py` builds the two fast runs and the two sprints. The library's quick
  takes are of people who run crouched, so the trunk comes from a recorded run
  and the legs and arms are worked out: the boot lands just ahead of the hips,
  the hips stay high, and the leg behind folds up and comes through.
- `keys.py` builds whole poses from directions ("the shin points here") and
  weaves them with recorded moments. Ankles stay within what an ankle can do.
- `headers.py`, `tackles.py`, `keepers.py`, `kicks.py` and `setpieces.py`
  (putting the ball down with both hands, or with one) hold the moves.
  Each names its contact: when it happens, and where the ball is.
- `make.py` packs them.

Everybody rests on the grass. `SKIN` in `fit.py` holds the points of the body
that can touch it. The boots there match the match mesh: 79 mm from the ankle
to the studs, less the 12 mm that the turf swallows. `SOLE` must stay the
same as in `capture.ts`. `settle_down` lays a fallen player on the ground,
since the recorded people fell on mats and have other builds.

The match reads the takes in `capture.ts`. For locomotion, `gaitBlend.ts`
uses the two boot loads in each frame to line up landings across takes.
Each cycle used here needs a single landing per foot. The left lands at
phase zero and the right half a cycle later. Mirroring advances the clock
by half a cycle to keep the same supporting foot. Shoulders and legs follow
changes of pace at different rates while sharing this clock.

`mover.ts` blends directions, plants boots and hands over to the actions
from `actions.ts`. The track still supplies position, speed and ball timing.
