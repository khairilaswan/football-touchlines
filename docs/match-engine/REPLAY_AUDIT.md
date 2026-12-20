# Replay audit

The audit reads the recorded match once. It does not start a simulation or change the realism bands. Use the same seed count, teams, build settings and measurement code for each comparison. Keep each batch in its own empty directory outside the checkout. Allow about 1.6 GB per 100 full replays.

For a single owner-approved 100-match tier-1 run, with `EFFORT`, `NOVAR` and `KNOBS` unset, run these commands from the repository root.

```sh
FSW_REPLAY_DIR=../replays-new cargo run --release -p fsw-core --example realism -- 100 1
bun tools/match-audit.ts ../replays-new 100
bun test tools/match-audit.test.ts
```

With a saved baseline, run only the second command against that directory. The audit checks the JSON count, reads the expected seed names (`1 + 7919 * i`) and requires 10 Hz recordings with fine positions, motion and possession. It reports aggregate counts. Divide counts by the indicated denominators before comparing samples of different sizes.

## Interpreting the results

- **Orientation.** Once per second during outfield possession, count nearby outfield players other than the carrier within 1–15 m travelling at most 3 m/s. `facingAway / slowNearby` measures the fraction whose 3D body target points over 90° from the ball. This includes legitimate runs and shoulder checks. It excludes head tracking, yaw damping and final rendered poses.
- **Reception.** `preparing / groundControls` measures the 3D preparation cue 200 ms before a recorded low outfield control after a free ball. The contact must be at most 1.4 m high. A very short flight may give the receiver too little time.
- **Control.** `stillContacts / carryEvents` checks identical XY centimetres across the three 30 Hz samples around a touch. Soft contacts can qualify. `longHolds` counts 20-second spells by the same slot including `keeperHolds`. `frozen` requires 20 seconds of identical ball XY decimetres during one outfield hold. `retreats` counts spells going at least 20 m backwards from their starting point. `lostAfterHeavy / heavy` checks opposition possession inside two seconds before the player kicks or play stops.
- **Support.** Every half-second in outfield possession, count onside outfield options 4–25 m away with 3 m room and a 1.5 m clear passing corridor. Divide `openOptions` or `openForward` by `outfieldSamples`. Forward options gain at least 5 m. `backwardWithForwardOption / backwardPasses` checks the last held frame before a backward kick. A geometric lane does not establish whether a player could see, execute or benefit from the pass.
- **Combinations.** `alternatingSix` counts uninterrupted runs of at least six alternating pass events between two players once per spell. `littleProgress` counts under 5 m net gain by the sixth kick. Restarts, possession changes and intervening contacts interrupt the sequence. These are kick events, not completion statistics.
- **Defending.** `pressed` counts outfield possession samples with a defender within 3 m. `covered / pressed` requires a second defender 3–10 m goal-side and within 6 m laterally. Positions do not prove tactical assignments.
- **Movement.** `reversals / runningWindows` uses two consecutive half-second movements by an attacking teammate, each over 1 m and at most 5.5 m, during one uninterrupted hold. A reversal exceeds 120°.
- **Escapes.** Count the first point during each 5 m or longer forward carry where a nearby opponent went from ahead to behind and the nearest outfield defender is at least 3.5 m away. Each bypassed defender (`beaten`) must be within 6 m laterally at both ends. `supported` counts escapes followed within two seconds by a teammate advancing 3 m within 25 m of the opening before the side loses possession. `quickProgress` counts another 4 m gain, a forward pass, cross or shot by the original carrier within those two seconds. Divide `progressSeconds` by `quickProgress` for mean delay among those successes.
- **Breakaways.** `throughWithShot / through` checks whether the same carrier shoots after entering the last 30 m within 16.5 m of the centre line of attack with no outfield defender ahead in a 10 m corridor on either side. This is a positional proxy and includes players already in the box.

The replay does not contain each private decision or the official goal ledger. Review individual cases and the engine's recorded shot analysis before inferring a missed opportunity, an unintended goal or a movement defect. The replay audit does not replace paired attribute testing.
