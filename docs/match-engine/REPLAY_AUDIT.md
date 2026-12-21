# Replay audit

The audit reads the recorded match once. It does not start a simulation or change the realism bands. Use the same seed count, teams, build settings and measurement code for each comparison. Keep each batch in its own empty directory outside the checkout. Allow at least 2 GB per 100 full replays, including the optional scan track.

For a single owner-approved 100-match tier-1 run, with `EFFORT`, `NOVAR` and `KNOBS` unset, run these commands from the repository root.

```sh
FSW_REPLAY_DIR=../replays-new cargo run --release -p fsw-core --example realism -- 100 1
bun tools/match-audit.ts ../replays-new 100
bun tools/pose-audit.ts ../replays-new 100
bun test tools/match-audit.test.ts
```

With a saved baseline, run only the second command against that directory. The audit checks the JSON count, reads the expected seed names (`1 + 7919 * i`) and requires 10 Hz recordings with fine positions, motion and possession. It reports aggregate counts. Divide counts by the indicated denominators before comparing samples of different sizes.

## Interpreting the results

- **Orientation.** Once per second during outfield possession, count nearby outfield players other than the carrier within 1–15 m travelling at most 3 m/s. `facingAway / slowNearby` measures the fraction whose 3D body target points over 90° from the ball. This includes legitimate runs and shoulder checks. It excludes head tracking, yaw damping and final rendered poses.
- **Reception.** `preparing / groundControls` measures the 3D preparation cue 200 ms before a recorded low outfield control after a free ball. The contact must be at most 1.4 m high. A very short flight may give the receiver too little time.
- **Fast receptions and first-time kicks.** `fastFacingAway / fastControls` checks the same low controls above 3 m/s and uses the target hip angle 200 ms before contact. The threshold is 90°. `preparingFirstTime / firstTimeStrikes` checks passes, crosses, clearances and shots preceded by a free ball. The preceding frame is a proxy for a first-time kick. `observedLooks` counts recorded engine observations with a marker or outlet, including those overridden by a contact pose.
- **Control.** `stillContacts / carryEvents` checks identical XY centimetres across the three 30 Hz samples around a touch. Soft contacts can qualify. The subsets `stillShields` and `stillFeints` help distinguish repeated gestures from a genuine stop. `longHolds` counts 20-second spells by the same slot including `keeperHolds`. `frozen` requires 20 seconds of identical ball XY decimetres during one outfield hold. `retreats` counts spells going at least 20 m backwards from their starting point. `lostAfterHeavy / heavy` checks opposition possession inside two seconds before the player kicks, a teammate controls or strikes the ball, or play stops.
- **Support.** Every half-second in outfield possession, count onside outfield options 4–25 m away with 3 m room and a 1.5 m clear passing corridor. Divide `openOptions` or `openForward` by `outfieldSamples`. Forward options gain at least 5 m. `backwardWithForwardOption / backwardPasses` checks the last held frame before a backward kick. A geometric lane does not establish whether a player could see, execute or benefit from the pass.
- **Combinations.** `alternatingSix` counts uninterrupted runs of at least six alternating pass events between two players once per spell. `littleProgress` counts under 5 m net gain by the sixth kick. A new pair keeps its opening kick even if the receiver controls it first. Restarts, possession changes and intervening contacts interrupt the sequence. These are kick events, not completion statistics.
- **Defending.** `pressed` counts outfield possession samples with a defender within 3 m. `covered / pressed` requires a second defender 3–10 m goal-side and within 6 m laterally. Positions do not prove tactical assignments.
- **Movement.** `reversals / runningWindows` uses two consecutive half-second movements by an attacking teammate, each over 1 m and at most 5.5 m, during one uninterrupted hold. A reversal exceeds 120°.
- **Escapes.** Count the first point during each 5 m or longer forward carry where a nearby opponent went from ahead to behind and the nearest outfield defender is at least 3.5 m away. Each bypassed defender (`beaten`) must be within 6 m laterally at both ends. `supported` counts escapes followed within two seconds by a teammate advancing 3 m within 25 m of the opening before the side loses possession. `quickProgress` counts another 4 m gain, a forward pass, cross or shot by the original carrier within those two seconds. Divide `progressSeconds` by `quickProgress` for mean delay among those successes.
- **Breakaways.** `throughWithShot / through` checks whether the same carrier shoots after entering the last 30 m within 16.5 m of the centre line of attack with no outfield defender ahead in a 10 m corridor on either side. This is a positional proxy and includes players already in the box.

The replay does not contain each private decision or the official goal ledger. Review individual cases and the engine's recorded shot analysis before inferring a missed opportunity, an unintended goal or a movement defect. The replay audit does not replace paired attribute testing.

## Animating the same plays

Run `pose-audit.ts` in a standalone Bun process. It loads the MakeHuman rig and boots with default identities derived from recorded player IDs. The realism export lacks career team sheets and portraits. A stub canvas skips decal drawing. No graphics device or new match simulation is required.

For each match the tool selects up to eight evenly spaced examples from each of three groups. Slow and fast controls are split at 3 m/s. The third group is first-time strikes as defined above. All three require a free ball 200 ms before contact and a contact height of 40 cm or less. Each sequence runs the viewer at 30 Hz from 600 ms before the recorded contact. At 200 ms before contact the tool checks the final world directions of the pelvis and head against the horizontal ball direction. An angle over 90° counts as facing away. This is head orientation, not eye tracking. Running onto a pass can legitimately leave the hips pointed downfield.

At contact the tool measures the distance from the recorded ball centre to the closest skinned vertex of either boot, less the viewer's ball radius, floored at zero. Divide `gapMetres` by `contacts` for the mean positive separation including zeros. `gapOver10cm` flags large separations for review. Vertex sampling approximates the surface and does not detect penetration. The check exercises blended skeletal poses, without textures, camera, full-match animation history or a live GPU render.
