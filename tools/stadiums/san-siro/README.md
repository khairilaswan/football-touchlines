# San Siro

```sh
python3 tools/stadiums/san-siro/build.py
```

Writes `assets/stadiums/san-siro` apart from `preview.webp`, in a few seconds. See `../groundkit`.

The ground in Milan as it stands in 2026, before a new one goes up beside it. The stands and the
towers follow a section and a plan from the Politecnico di Milano. The heights of the roof, and how
far the first rows stand from the pitch, are read off photos, which were only looked at.

- Three rings of seats in red, orange, green and blue. The third ring leaves out the far side of the
  TV picture, where a low row of arches covers the second.
- A broad deck in front, where the first rows used to be, with dark openings under it behind the goals.
- Eleven round towers wrapped in ramps. The four at the corners carry the roof.
- Red girders that stick out past the corner towers, with white barrel sheets between them.
- Ramps climbing round the outer wall, car parks, stables and blocks of flats.

Different from the real ground on purpose: no crest, club name, stadium name or fans' banner. `nameless`
in `META` keeps the game from painting a club's name or crest on the boards, screens, tunnel, dugouts
and flags.

Two clubs play here. The game's database gives each a ground of its own under the same name, and both
find this one. Away fans sit in the third ring on the left for either of them.
