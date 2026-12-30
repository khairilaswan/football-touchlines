# Allianz Arena

```sh
python3 tools/stadiums/allianz-arena/build.py
```

Writes `assets/stadiums/allianz-arena` apart from `preview.webp`, in a few seconds. See `../groundkit`.

The ground in Munich. Its size, its three tiers and the shape of its skin come from the plans and
the section that its architects published. The number of cushions and the colours were checked
against photos, which were only looked at. The main stand with the dugouts is on the near side.

- 2,880 cushions, each a shape of its own, in 48 leaning rows that run on from the wall to the roof.
  On match nights the wall glows red, and the roof stays white, as on the real one.
- Three tiers all the way round, in grey and red, with the boxes between the second and the third.
- A dark ceiling with white girders and rows of lamps, and two screens that hang from it.
- The promenade, the long esplanade beyond the right end, the coach park and the meadows.

Different from the real ground on purpose: no name on the wall, no crest, words or pictures in the
seats. `nameless` in `META` keeps the game from painting a club's name or crest on the boards,
screens, tunnel, dugouts and flags.

The street lies 9.3 m above the pitch, so the Club Estate sinks the pitch (`estate` in `META`).
Turin's ground has nearly the same name, and answers only to its own.
