# Allianz Stadium

```sh
python3 tools/stadiums/allianz-stadium/build.py
```

Writes `assets/stadiums/allianz-stadium` apart from `preview.webp`, in a few seconds. See
`../groundkit`.

The ground in Turin. The stands, the roof and the masts follow a section that the roof's engineers
published, and photos were only looked at.

- Three tiers close to the pitch. The seats fade from white at the front to black at the top.
- A thin white roof that dips between its ribs, over four trusses, with its corners tied back.
- Two leaning masts behind each goal in white, red and green, with ropes down to the roof.
- A skin of pale panels with a band of red, white and green, on a podium with lawns and car parks.

Different from the real ground on purpose: no name sign, club name, crest, stars or player pictures,
on the seats, the screens or the skin. `nameless` in `META` keeps the game from painting a club's
name or crest on the boards, screens, tunnel, dugouts and flags.

Sydney has a ground of the same name. `towns` in `META` keeps this one to Turin.
