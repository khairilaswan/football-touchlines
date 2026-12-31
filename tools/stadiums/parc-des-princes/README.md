# Parc des Princes

```sh
python3 tools/stadiums/parc-des-princes/build.py
```

Writes `assets/stadiums/parc-des-princes` apart from `preview.webp`, in a few seconds. See `../groundkit`.

The ground in Paris. Every concrete blade stands where the national survey's air photo shows it, and
the heights of the blades, the roof and the shells come from the survey's laser scan. The stands were
measured in photos, which were only looked at. The main stand with the dugouts is on the near side.

- Fifty concrete blades that lean out over the street, climb over the roof and carry it without a
  pillar. The tallest are at the sides and ends, the lowest in the corners.
- Pale rounded shells between them, and dark galleries, windows and doors underneath.
- Two tiers all the way round in red, white, blue and navy, with a walk across each of them.
- A gap in the first rows under a flat deck, where the game puts its covered tunnel for the players.
- The lamps sit in the edge of the roof, under a blue band. A blue floor runs behind the goals.
- The white pavilion behind the main stand, the ring road that dives under the square, blocks of
  flats and the rugby ground next door.

Different from the real ground on purpose: no crest, club name, motto or words in the seats, on the
blue band or on the shells. Plain stripes and plain blue sheets hang where the real ones have words.
`nameless` in `META` keeps the game from painting a club's name or crest on the boards, screens,
tunnel, dugouts and flags.

The first row lies 13.5 m behind the touchline and 27 m behind the goals, as on the real one. The
street lies 3.4 m above the pitch, so the Club Estate sinks the pitch (`estate` in `META`).
