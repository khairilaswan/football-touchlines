# Match engine rulebook

**Read all of this before you change anything under `crates/fsw-core/src/matchsim/`,
the engine knobs in `crates/fsw-core/src/tuning/`, or the realism gates.**
That applies to every AI assistant and every human. The owner of this
project (Khai) set these rules. Breaking them has already cost days of
work, so they are not suggestions.

The engine is the game's main selling point. Its realism has been built up
one measured step at a time, in 50-odd reviewed pull requests. Each step
was checked against real football numbers. A change that looks harmless in
one clip can wreck a dozen numbers across 576 matches. That has happened
more than once (see section 7).

Engine baseline this file describes: main at `81c6150` (PR #53, 19 Dec 2026),
**23 of 32 realism gates, 2.64 goals and 26.8 shots a match.**

---

## 1. The hard rules

1. **No cheating to hit realistic numbers.** No nerfs, no hidden dampers,
   no global scale factors on outcomes. Do not weaken attackers' finishing,
   attributes or decisions. Do not make players avoid scoring. If a number
   is too high because attackers are too good, make **defenders and
   goalkeepers smarter** (reactions, decisions, positioning, covering,
   marking, blocking, keeper angles). Fixing a real bug is fine too.
   Realistic numbers must come out of natural play.
2. **Removing or weakening an attacking behaviour to bring goals down is
   also a nerf.** Example: the knock-and-run carry stays. Defenders must
   learn to answer it.
3. **Decisions are like-for-like.** Every option in `decide()` (hold, shoot,
   pass, cross, carry, clear) is valued in one currency: the chance the
   move ends in a goal, minus what losing the ball costs. **Never put a
   fixed multiplier on one option's utility** to steer behaviour. Examples
   of what is banned: ×0.36 on shots, ×0.62 on "pinned" passes, ×0.42 on
   return passes, a clamp of 0.84 to 1.12. If players choose wrongly, find
   which odds they misjudge and fix the odds.
4. **No dice for actions.** Never use `self.rng.chance(p)` to decide what a
   player *does* outside `decide()`. A first-time pass, a shot or a dribble
   must be priced as an option in `decide()`. Randomness belongs in
   execution (kick error, touch quality, duel outcome) and in misreads
   (rule 6). This repo still has some old dice (section 6). Do not add more.
5. **No scripting.** No hold-time limits. No "after N seconds, pass".
   Nothing keyed on the score or the minute to keep scores realistic. Do
   not special-case a clip or a seed. If a carrier holds too long, find out
   why holding looked best to him (pricing, reads, support, pressing).
6. **Errors go on the reading, not on the worth.** A player misreads the
   *odds* of an option. The error is added on the log-odds (`misread`,
   `READ_LOGIT`). The misread is kept for a short while during a spell on
   the ball (`READ_STICK`, fades over `READ_FADE`). Do not add random noise
   to utilities.
7. **No balancing yet.** Tactics against player quality, and the quick
   sim's strength curve, are paused until Khai says so.
8. **Attacker-side changes are Khai's call.** Anything that changes how the
   side on the ball chooses, carries, passes or shoots needs his explicit OK
   before you build it. Defending, goalkeeping and genuine bug fixes do not
   need it, but they still need measurements (section 5).
9. **Never push to `main` directly. Never force-push, rebase or re-root
   `main`.** Work on a branch, open a pull request with before-and-after
   gates, and let Khai merge. Two engine commits pushed straight to main
   without measurement (17-18 Dec) had to be reverted (section 7).
10. **Do not move the goalposts.** Never widen a realism band, change how a
    gate is measured, or drop a gate so that it passes. If a measurement is
    genuinely wrong (like the old interception count), fix it in its own
    commit and say so loudly in the PR, with old and new numbers side by
    side.

When Khai says "brainstorm only" or "plan only", change no code.

---

## 2. Banned patterns and what to do instead

| If you are about to... | Do this instead |
|---|---|
| Multiply shot, pass or carry utility by a constant to get fewer of them | Find the misjudged odds: shot chance (`chance_at`), pass success (`pass_success`), carry race, loss cost (`POSS_WORTH`, `own_worth`) |
| Lower finishing, add shot error, or raise `MIN_SHOT_XG` to cut goals | Get defenders goal-side and into the shot lane. Improve keeper set position and reactions. Look upstream: why do attackers reach shooting spots so often? |
| Add `if rng.chance(x) { do_action() }` | Make it an option in `decide()` with honest odds |
| Add a timer that forces a pass or a release | Price holding honestly: recovering defenders, closing men, time (`HOLD_RECOVER`, `HOLD_AHEAD`). Bring team-mates to show for it (`plan_support`) |
| Raise a "worth of the ball" number (`WORTH_FLOOR`, `WORTH_NEAR`, once `KEEP_VALUE`) because it fixes the gates | Use real data. What a side has in the ball follows the rest-of-move xG of 95 real matches (see `worth()`). What a defender fears follows Karun Singh's xT grid (see `threat()`). A constant with no real-data basis is a hidden damper |
| Add a global rate scale (fouls, tackles, cards, interceptions) | Model the cause: who goes in, when, from where, and how well they read it |
| Penalise return or back passes so ping-pong disappears from view | Fix the pressing (cut the return lane, second presser), support movement and switch value. Hiding the symptom hides the bug |
| Tune a test to one clip, or hunt seeds until a test passes | Measure across many matches. If a test's sample was too small, raise the seed count and explain why |
| Rename or delete a knob | Keep the key. Presets, saved tuning sets, the DevStudio and `tests/tuning.rs` refer to keys like `engine.shot_willingness` |
| Run `cargo fmt` on the whole repo | Format only lines you touched. The repo is not rustfmt-clean, and a full format buries the real change |

**Allowed and encouraged:**
- Models taken from real data: stat xG (`xg_stat`, `chance_at`), the xT
  slope in `threat()`, real ball roll times (`ground_time_to`).
- Attribute effects centred on typical tier-1 values, so league averages
  hold (section 3.4).
- Tactical instructions that change choices. They are the manager's
  levers, not dampers.
- Honest physics and contact models (deflections, blocks, reach, touch).
- Smarter defending and goalkeeping.

---

## 3. How the engine works (what you must not break)

### 3.1 Files

| File | What lives there |
|---|---|
| `matchsim/engine.rs` | `Engine` state, `decide()` (all on-ball choices), `threat()`, `chance_at()`, `xg_stat()`, `pass_success()`, `pass_miss()`, shape (`shape_target`, `goal_side`, `def_ref`, `drop_floor`, `line_shift`), marking targets, energy drain, AI managers, subs, live commands, most tests |
| `matchsim/engine/play.rs` | Ball physics and play: restarts, `contacts()`, `touch()`, `deflect()`, headers, keepers (`keeper_contact`, `guard_goal`, `keeper_reacts`), `pass()`, `clear()`, `cross()`, `take_shot()`, `arrival()`, `carrier_step()`, `challenges()`, fouls, offside, movement (`plan_moves`, `plan_support`, `mark_spot`, `read_lane`, `move_players`, `integrate`) |
| `engine/play/control.rs` | Close control: receiving, carry touches, knock-ons |
| `engine/play/impact.rs` | Recording ball impacts for the replay (presentation only) |
| `engine/awareness.rs` | Shoulder checks and scans. Recent observations fade with age and displacement. **Draws no RNG** |
| `engine/intent.rs` | Support responsibilities, press observations, and recognition of space after escaping a press |
| `engine/roles.rs` | Where roles move (regista, mezzala, raumdeuter...) |
| `engine/pds.rs` | Live states of mind (goal, miss, booking) on top of attributes |
| `matchsim/quick.rs` | The quick sim for matches nobody watches. Fitted separately (`BASE_XG`) and shares the work-based fitness drain with the engine |
| `matchsim/realism.rs` | The 32 realism gates and their real-world bands |
| `matchsim/physics.rs` | Ball flight, spin, bounce |
| `lab/` | DevStudio Match lab. Uses only public engine APIs |
| `tuning/` | The knob registry (`knobs!` macro) |

### 3.2 Invariants

- **Real units.** Metres, seconds, a 105 × 68 m pitch. The engine tick is
  `DT` = 0.1 s. The 2D and 3D viewers only play back the replay. **The
  viewer never changes the result,** and recording must not steer play
  (test `recording_does_not_steer_play`).
- **Nothing decides an outcome in advance.** A pass is a kick with an
  error, and whether it arrives depends on who reaches the ball. A shot is
  a kick at a spot, and whether it goes in depends on the flight, the
  blockers and the keeper. Keep it that way.
- **Deterministic.** Every match runs from `cond.seed` through the
  engine's own `Rng`. No wall clock, no thread-dependent order, no global
  RNG, no unordered map iteration in match logic. The live match must equal
  `simulate()` for the same seed (test
  `live_match_without_changes_matches_simulate`). Perception code
  (`awareness.rs`) must not draw from the RNG. Adding an RNG draw anywhere
  shifts every later draw, so expect every number to move a little, and
  measure.
- **Knobs.** Every gameplay number is declared with `crate::knobs!` with a
  doc comment. It becomes a function (`POSS_WORTH()`) and a key
  (`engine.poss_worth`). The default is what the game ships with. A
  changed default is a behaviour change and must be measured. Doc comments
  that start with "Calibration:" mark old numbers that were fitted rather
  than modelled. Don't add new ones. Replace them with modelled behaviour
  when you can.
- **One currency in `decide()`.** `own_worth = worth(here)`: the chance that
  the move ends in a goal if the man there plays on. `threat()` is only for
  the side defending. Losing the ball costs the opponent's `worth` at that
  spot plus `POSS_WORTH × own_worth`. For a pass the second part fades to
  nothing over the middle third (`pass_stake`). A shot is worth its read
  chance (`chance_at`, the same model as the stat xG) times foot, skill and
  mentality colouring, which is 1 for a typical finisher. A pass is worth its read success times the receiver's worth.
  Holding is worth the spot a moment later, times the chance of still
  having it (`closing_ahead`, recovering men). Keep new options in this
  currency.
- **Reads, not perfect knowledge.** The passer reads defenders' *places*
  with `TYPICAL_READ`, not their ratings. Ball travel times are real roll
  times. First-time balls are weighed in `decide()` through `first_look`
  (first-time pass against controlling it).

### 3.3 Mechanisms that fixed real problems (don't undo them)

Each of these came from a measured diagnosis. Removing one brings the old
bug back.

| Mechanism | Where | What it fixed |
|---|---|---|
| Undecided carrier does not speed up: knock-and-run only after `decide()`. One who takes the ball on the run keeps the pace he had and his first touch goes on in his stride for as long as he looks (`SETTLE_STRIDE`). The first touch goes the way that is worth most: what the spot is worth against the chance a man closing on it gets there first, read like `arrival()` | `carrier_step`, `settle_spot` | 1.75× real shots (PR #34); then runners braking from a sprint to look up when clean through; then free receivers stopping dead (69% of those arriving at 2.5 m/s or more) and forward runners taking it backwards |
| A ball in the air is read by who can meet it and when, bounce and run-on included: receiver, defenders, keeper, line (`AIR_*`). If he does not take it cleanly it is a loose second ball, priced for whichever side wins it (`SECOND_*`). `LONG_BALL` and `LOFT_READ` now only read throw-ins | `air_ball`, `pass_success_from`, `decide()` | Every lofted ball read at about the same odds, so the hopeless ones in behind looked good: 38 through balls a match |
| A passer sees whether his man is offside (`OFFSIDE_READ`) | `onside_read`, `decide()` | Balls to offside runners priced as if they counted |
| Carry risk is a race against each defender who can reach the run | `decide()` carry option | Carries into the final third at 3.4× real (PR #28) |
| `arrival()` hurry: look time depends on when the nearest man arrives | `play.rs` | Hard pressure clamp, holds (PR #41) |
| One tackle commit per duel (`engage`, `COMMIT_BAR` and modifiers). Cover and "getting past me" are judged against the goal the carrier attacks, `goal_centre(team)` | `challenges()` | Hovering defenders, foul spam (PR #41); then defenders counting men upfield of the ball as cover and going in on men running away from goal |
| Short of a full tackle he can poke at the ball or put his shoulder in, on his feet (`LIGHT_*`, `POKE_*`, `SHOULDER_*`). He picks whichever of the three has its chance furthest above what he wants to see for it, or none, and wants to see less the more the man could do from there (`threat`) | `challenges()` | Two men within 4 m of a carrier in the box for a second or more, and no challenge in 67% of those spells: he could only wait or commit |
| Players off the ball start pulling up in time for how hard they can really change speed. The man on the ball still plans with `BRAKING` | `integrate_step` | Everyone overrunning his spot: pressers 1.7 s a match off the pitch behind the goal line |
| A run with the ball he chose in `decide()` heads past the spot he judged it to, by the ground he covers before he looks again (`run_on`). The step he takes while he holds, and the shield step, still end at their spot | `decide()`, `run_on` | Carriers slowing down in the middle of a run. Giving the hold step the same treatment brings back the undecided walk at goal of PR #41: shots 27.7, fouls 30, tackles 61 |
| What the side in possession has in the ball comes from real moves (`worth`): expected goals of the rest of the move after each touch, 95 Premier League matches, by distance from goal, for a free man who plays on rather than shooting. A man with an opponent on him has a quarter less (`WORTH_PRESSED`) | `decide()`, `link_value`, `overlap_run`, `settle_spot` | Men keeping the ball on the edge of the box: `threat()` + 0.03 made it worth 0.10 at 22 m, real 0.03, so a pass into the box looked poor. 9 passes into the box a match, real 33 |
| A lost pass costs less the further up the pitch it is lost (`pass_stake`). In real matches the 30 seconds after it bring the other side 0.0024 xG more than the passer's side from its own third, and 0.0037 less from the final third. A lost run gives the other side about twice what a lost forward pass does, everywhere outside the box, so it keeps the full `POSS_WORTH` | `decide()`, `link_value` | Charging a lost pass near goal twice. Cutting `POSS_WORTH` for everything instead: tackles 58, fouls 30 |
| The error on read odds has no lean: small chances are not read as bigger on average | `misread` in `decide()` | Long shots taken on a chance read too high |
| When the defence has dropped into its box, the No. 10, a midfielder and the near winger follow it in (`ARRIVE_AM`, `ARRIVE_CM`, `ARRIVE_WINGER`) | `shape_target` | Two men in the box against six defenders with the ball central, real three |
| A man who keeps the ball with nobody near him works it forward while he looks up, by as many metres as `decide()` counted when it weighed keeping it (`HOLD_DRIFT`, 3 m at most, less with a man ahead) | `decide()` | He was credited with 3 m but walked 1.5 m, so keeping it looked better than it was and attacks stood still |
| Shield sideways, not back; reads fade; support after 2.5 s; pinned carrier is a press trigger | `decide()`, `plan_support` | Walking the ball 50 m back to their own corner, 30 s byline freezes (PR #31) |
| Hold priced with time and recovering defenders; clean-through runs at goal | `decide()` | Strikers stopping when clean through (PR #32) |
| Misread on log-odds, kept per spell | `decide()` | Noise-pick back passes, "pass to nobody" (PR #30, #43) |
| Real roll time in `pass_success` | `ground_time_to` | Passers overrating passes (PR #42) |
| Honest interception count (`Interception` vs `Recovery`) | analysis | A stat that counted headers and deflections as interceptions (PR #42) |
| Reach check at the moment of the touch, chasing your own touch | `control.rs` | 294 loose dribble touches a match (PR #37) |
| Aim ordinary close touches along the current stride and cushion a reachable ball when stationary. Keep deliberate sole drags, rolls, shielding and open-field knock-ons distinct. | `control.rs` | Reversing the ball every time a short look-up waypoint passed behind a braking carrier |
| At a close touch, let the ball rest or coast if its natural roll over the next stride brings it within boot adjustment range. Recheck reach on the next substep. Keep the initial control, genuine stops and changes of direction. | `control.rs` | Repeated kick events over a still ball and unnecessary corrections to an already accurate roll |
| Guard a stationary ball already protected by the body. Touch again when it is exposed on the defender's side, needs stopping or the carrier moves away. | `control.rs` | Stationary shielding and feint contacts repeating each recovery cycle |
| Clear pass cues on a new recovery or change of possession. Within the existing press, let the nearby unit recognise an isolated carrier or a receiver turned back, taking a slow ground ball or using the weaker foot. Screeners project visible runs when choosing and occupying lanes. | `give_ball`, `set_possession`, `plan_moves`, `read_cover_run` | A side triggering its own press with a pass from the previous possession, or screening a runner's old position |
| Trigger a poor-touch press on an observed heavy touch. Hand off an unavailable presser's job. The covering player screens a free forward lane without sacrificing goal-side depth or chasing a lane already assigned to a teammate. | `plan_moves`, `press_cover`, `read_lane` | Pressing a player on reputation and leaving a beaten defender responsible for pressure |
| Use the farther forward of the ball and the second-last opponent for the short support limit. Recheck cached destinations if that limit drops. | `plan_support` | Rejecting an onside cutback once the ball has passed the defence |
| Let one unreserved player take a free channel on a break or pull a marker away from the direct route while teammates offer short passes. Keep cover, width, zone and hold-up assignments. | `channel_run`, `plan_moves` | Calling every option into the same corridor and waiting for a turnover to attack open space |
| Use the ground-roll estimate for leading, interception races, pressure and time left after receiving. Only long backward balls to the keeper stay on the ground unless blocked; other deliveries beyond 28 m are lofted, and direct/risk long-ball preferences do not apply to backward passes. Keep `PASS_PACE` for estimated airborne travel. | `pass_lofted`, `pass_time`, `receive_drift`, `decide` | An extra half-second of apparent space for the receiver on a typical 15 m pass, and attacking-half players aborting moves with 30–40 m ground back-passes |
| The full-back on the ball's side follows an attack 14 m behind it (`FULL_BACK_FOLLOW`) and runs past the man on the ball when being found up there is worth enough more than where he is, with the men behind the ball still outnumbering the opponents there. Once off he sees it through. `OVERLAP_GAIN`, `OVERLAP_TOLD` | `overlap_run`, `shape_target`, `plan_moves` | 1.7 overlaps a match for both sides together; full-backs stood near halfway with the ball in the final third, and the overlap instruction only moved that spot |
| A pass is left to its receiver until an opponent will be on it before him; then a nearer team-mate goes too (`BEATEN_BY`) | `pick_chasers` | 18 lost passes a match with an idle team-mate half a second nearer |
| How far a scuffed ground pass goes wrong depends on its length and the pressure (`SCUFF_EASY`) | `pass()` | A free man's 10 m pass going up to 34 degrees off line |
| Reserve third-man and marked high runs, keep the weak-side outlet wide, and give short support distinct passing lanes within role constraints. | `plan_support`, `support_duties`, `can_show` | Calling the runner short, or letting a single presser screen both short options |
| Weigh up to two observed onward passes against carrying or shooting, including the receiver's technique, time to turn, pressure, offside and the second turnover risk. | `scan_pitch`, `link_value`, `decide` | Missing a useful lay-off because the first receiver has little space to advance |
| A shoulder check remembers an active blind-side marker and two forward options. A beaten opponent cannot displace a live threat. A slow carrier can turn toward the chosen exit at the same rate used to evaluate the next pass. The role directs the second look. Recall fades with time, movement and the observer’s judgement. The cover reads visible runs over a bounded part of the ball flight. | `scan_pitch`, `recalls_marker`, `arrival`, `read_cover_run` | Treating a spotted defender behind the carrier like an unseen one and covering only the runner’s old position |
| Compare the current defence with the one at the last press. An open release past defenders can trigger runs and recovery in the same possession. Clear the picture and runs on turnovers and restarts. | `read_breakout`, `set_possession`, `plan_moves` | Recognising a break only immediately after a regain |
| Passing skill gives real scuffs (`pass_miss`) used in belief and in execution | `pass()` | Passing skill changing choices only (PR #37) |
| Attributes push the right way (positioning, marking, keepers, weak foot) | many | Wrong-way and dead attributes (PR #40) |
| Keepers guard any ball running into goal | `guard_goal` | Clearances rolling past keepers (PR #11) |
| Contact physics for blocks (`deflect`) | `play.rs` | Corners too few (PR #13) |
| On-feet choice in the box instead of `BOX_FOUL` | `challenges()` | Penalty damper (PR #33) |
| IFAB-style DOGSO check | `denied_clear_chance` | Loose last-man reds (PR #33) |
| First-time pass priced in `decide()` (`first_time_look`) | `play.rs`, `decide()` | Dice first-time passes (PR #50) |
| Dropping pivot floor (`drop_floor`) | `engine.rs` | Midfielders standing on their own keeper |
| Presser screens the return lane, and goes round level with the carrier to do it only with a team-mate behind him (`PRESS_CURVE_COVER`), back line slides (`BUILD_SLIDE`), far full-back level with the ball, `POSS_FLOOR`, xT slope in `threat()` | `plan_moves`, `shape_target`, `threat` | CB-FB ping-pong of 13 spells a match, back four on their own goal line (PR #53) |
| Cap short-pass `style` at `1.0`, exclude `GK` from `receive_drift()`, and use `beat.min(0.99)` instead of overwriting `beat = 0.95` when `in_front == 0` | `decide()` | Unpressed own-third CB-FB recycling (`261 → 78` low-progress exchanges) and erased chasing-defender carry odds |

#### Decision review for orders 5–8

- A shoulder check changes the estimated odds of completion before the existing log-odds misread. Pressure for a projected next kick is assessed at the receiving spot. First-time and controlled options both consider an observed continuation. Waiting uses up time before the ball gets there.
- The pass comparison no longer applies the standalone backwards discount, the two build-up direction weights, the square-ball penalty, the third-man bonus or the post-regain pass bonus. Defender reach, turnover cost, the actual run and the receiver's options carry that information. The post-regain carry bonus is also gone. An open carry, a third-man run and an instructed counter remain available.
- Legacy choices still worth reviewing independently include score-dependent risk preference, partnership and player-style weights, and direct preferences for tactical instructions such as cutbacks, switches and shot frequency. Removing all of them together would also change manager controls. No shot, finish, foul or keeper adjustment belongs in this correction.

### 3.4 Attributes

- Every attribute must push results the right way. Check it with
  `examples/attrprobe.rs`: paired matches, the whole squad high against
  low. Use 192 pairs or more and look at the xG difference as well as the
  goal difference. 48 pairs is noise.
- New effects are centred on typical tier-1 starters, so league averages
  hold: outfield positioning about 73, marking 70, crossing 63, passing
  median 70 (p10 59, p90 84); keepers about 80-83 on handling, reflexes,
  command, rushing and throwing, communication 62; strong foot 86, weak
  foot 39.
- `attr()` does not clamp above 100. The Match lab scales attributes to 200%.

---

## 4. How to make an engine change

1. **Ask first if you need to (rule 8).** Attacker behaviour, removing a
   behaviour, measurement or band changes, and balancing all need Khai's OK.
2. **Branch** from the latest `main`. One topic per PR. Keep stats-neutral
   bug fixes in separate commits from behaviour changes.
3. **Baseline**: run the realism gates on the untouched branch first
   (section 5). Don't trust numbers from an older main.
4. **Diagnose before you tune.** Write a temporary probe (a cargo example
   or counters) that measures the behaviour you are fixing. Find the cause
   in the code before you change a number. Most past fixes found a wiring
   bug or a missing read, not a wrong constant.
5. **Change, then measure** with the same command and the same seeds.
6. **Judge the whole table.** A fix that passes its own target but loses
   other gates is not finished. Explain every gate that moved by more than
   noise.
7. **Watch some of it.** Gates can be fooled. In December, 26 of 32 gates
   were partly held up by players frozen on the byline for minutes (section
   7). Look at replays, or measure behaviour directly: long holds,
   walk-backs, ping-pong chains, hoofed clearances by attackers.
8. **Remove temporary probes and counters** before committing. Keep new
   knobs, with doc comments.
9. **Run the engine tests** (section 8).
10. **Open a PR** with the checklist in section 9.

---

## 5. Measuring

### 5.1 Commands

Always build in release. Debug matches are far slower.

```sh
# Realism gates: tier-1 matches, fixed seeds (seed = i * 7919 + 1)
cargo run --release -p fsw-core --example realism -- 576 1

# Try knob values without editing code
KNOBS=engine.poss_worth=0.8,engine.tackle.commit_bar=0.6 \
  cargo run --release -p fsw-core --example realism -- 576 1

# Effort levers (Standard / Push hard / Conserve)
EFFORT=1 cargo run --release -p fsw-core --example realism -- 192 1

# Attribute impact (paired, high vs low)
cargo run --release -p fsw-core --example attrprobe -- 192

# Match lab fixture (ignores the global tuning::set; use Setup.knobs)
cargo run --release -p fsw-core --example lab -- 150 4 7

# Determinism of the whole game (digests must match across runs and FSW_THREADS=1)
cargo run --release -p fsw-core --example perf
```

To inspect behaviour from the same matches, see [Replay audit](REPLAY_AUDIT.md). The optional export leaves all 32 gates unchanged. Live chunks and replays include a sparse shoulder-check track when recorded. The viewer can follow the observed player without changing the engine's decisions.

### 5.2 Sample sizes and noise

- 192 matches: tells you the direction (about 1 minute on 4 cores).
- **576 matches: needed to judge goals to ±0.1** (about 3-4 minutes on 4
  cores after a release build of about 6 minutes). Every PR that touches
  behaviour reports 576.
- 48-match tables are noise. Never draw a conclusion from them.
- Don't run builds while a full test suite runs on the same machine.

### 5.3 The gates

`realism.rs` compares 32 numbers with real top-flight bands (Opta,
Barnes, Bradley, tracking data): goals, shots, on target, goals per shot,
passes, completion by third, long balls, crosses, corners, fouls, cards,
offsides, tackles, high turnovers, possessions, set-piece and headed goal
shares, distance and running bands, late drop in fast running, standing at
restarts, strikers' depth, keeper position, block length and width, and
condition lost. The example also prints interceptions, clearances,
recoveries, throw-ins, goal kicks and ball-in-play minutes.

### 5.4 Behaviour checks beyond the gates

These had real bugs behind them. A change in passing, holding, pressing or
shape should keep them near these values (main, Dec 2026):

| Behaviour | Target |
|---|---|
| Spells of 6+ alternating passes between the same two players | about 0.4 a match (was 13) |
| Holds of 20 s or more, walk-backs of 20 m+, byline freezes | about 0 |
| Clean-through breakaways ending in a shot | about 60% |
| Heavy touches lost | about 30 a match |
| Goals without a shot (balls rolling past keepers) | about 0.02 a match |
| Off-ball direction reversals | not rising (twitchy support movement was a regression) |

---

## 6. Where things stand (main 81c6150, 576 matches, tier 1)

In band: goals 2.64, shots 26.8, on target 33.7%, goals per shot 9.8%,
completion 82.3% (own third 89.0%, middle 82.7%, final 70.3%), long balls
109, corners 8.35, fouls 18.6, yellows 3.36, tackles 37.7, possessions 240
(right at the top of the band), headed goals 15.3%, late running drop,
restarts, strikers, keepers, block shape, condition lost 0.28.

Misses: passes 1198 (band 800-1000), crosses 20.8 (25-45), offsides 5.56
(top 5.5), high turnovers 21.0 (top 20), set-piece goals 15.9% (18-35),
distance 12.0 km (top 11.8), running above 14.4 km/h 3.28 km, above 19.8
km/h 1414 m, sprinting 533 m.

After honest reads for balls in the air and offside runners, and first
touches in stride (22 Dec, 576 matches): 21 of 32 gates (main 7240f4e: 23).
Goals 2.31 and shots 20.6 are now under band, because balls in behind that
rarely came off are no longer played: through balls 38 to 22 a match, lost
forward balls into the final 30% 45 to 23. Offsides 3.11, crosses 25.1 and
set-piece goals 19.3% came into band. Don't buy the goals back by raising
the `AIR_*` or `SECOND_*` reads: they match what happens on the pitch.

After the tackle wrong-end fix, cover behind the curving presser and first
touches into space (24 Dec, 576 matches): 23 of 32 gates (main 185a14e: 22).
Goals 2.45 (was 2.22) and shots 22.3 (20.4), fouls 23.9 (14.7), yellows 4.81
(2.93), tackles 40.2 (29.9). Corners 7.8 and crosses 23.1 are just under
band. Free receivers who arrive at 2.5 m/s or more and stop: 69% to 42%.
Presser within 5 m goal-side in the carrier's own third: 46% to 61%. Spells
of 4+ alternating passes went up from 6.2 to 7.9 a match, 6+ from 0.50 to
0.85: that is the price of not sending the presser round without cover.

After overlapping runs, the nearer man going for a pass its receiver will be
beaten to, and smaller errors on easy passes (25 Dec, 576 matches): 25 of 32
gates (main 8a18b88: 23). Goals 2.45 and shots 22.3 did not move. Crosses
25.7 and high turnovers 19.1 came into band. Pass completion is 86.7% (top
86), and running above 14.4 km/h sits on its limit at 3.10 km. Overlaps and
underlaps 1.7 to 7.4 a match. Spells of 4+ alternating passes 7.9 to 8.7.

After the braking fix, toe pokes and shoulder challenges (31 Dec, 100 matches
only, so goals are good to about ±0.3): 23 of 32 gates (main 4161de6: 24 on the
same 100). Goals 2.08 (was 2.74 on these 100, 2.45 over 576), shots 18.7
(23.0), fouls 23.8, tackles 42.9, pressers off the pitch behind the goal line
1.7 to 0.4 s a match. Two men within 4 m in the box for a second or more with
no challenge: 67% to 39%. The shots went because defenders no longer run past
the man they are closing down. Don't buy them back by weakening that.

After runs with the ball no longer slowed down before the next look (31 Dec,
the same 100 matches): 22 of 32 gates (was 23: crosses, 23.8, and headed
goals, 8.9%, tipped out, goals from set pieces came back in). Shots 18.7 to 19.6, goals 2.08 to 1.91 (noise), fouls
24.6, tackles 43.6. A first trial read 22.7 shots, but it let a man who had
chosen to hold run on at goal, and men ran past their spot and turned back.

After a man who looks up works the ball on as far as he reckoned (31 Dec, the
same 100 matches): 24 of 32 gates (was 22). Goals 1.91 to 2.46, shots 19.6 to
22.3, corners 6.9 to 8.5, fouls 24.6 to 25.8. Tackles 43.6 to 48.8, over the
band of 45. Against 95 Premier League matches (StatsBomb open data, 2015/16)
moves still reach the box too seldom: 25 a match, real 33. Passes into the box
9 a match, real 33.

After the side in possession prices the ball from real moves, a lost pass costs
less up the pitch, and midfielders follow a deep defence into the box (31 Dec,
the same 100 matches): 27 of 32 gates (was 24). Passes into the box 9 to 22 a
match (real 33), completed 5.9 to 11.7 (real 13). Goals 2.46 to 2.67, fouls
25.8 to 21.4, tackles 48.8 to 39.4. Shots 22.3 to 30.9, over the band of 29.
The extra shots are mostly from outside the box: 8 to 15 a match, real 9. Moves
reach the box 22 times a match (was 25, real 33), because players run into it
with the ball less often. The answer to the long shots is defenders who step
out and block them, not a lower price for shooting. Tried and left out:
- The same real worth with `POSS_WORTH` 0.35 for passes and runs at every
  depth: 13 passes into the box, 32 to 34 shots.
- `POSS_WORTH` 0 for passes at every depth: 23 passes into the box, but long
  balls 153 and completion from a side's own third 86%.
- Shot chances refitted to real shots: men rate them higher than this engine's
  keepers let them score, so shots go to 44.
- A true reading of how seldom a man under pressure loses the ball: he stands
  on it, tackles 90 and fouls 49.

Open problems, and the direction agreed for each:

- **Running and sprinting over band.** Next planned topic. Look at why
  players run, such as recovery triggers and support runs. Don't scale
  speeds down.
- **Passes about 1.2× real.** The ball is in play about 70 minutes (real
  about 57): too few throw-ins (33, real about 40) and goal kicks (12, real
  about 17). The fix is in why the ball rarely goes out, not a pass cap.
- **Interceptions about 2.5× real.** Lanes are judged against standing
  defenders, not moving ones. Passer reading defender velocity was tried
  and cut shots below band, so it needs to come with other changes.
- **Crosses and set-piece goal share low.**
- **Shots don't pay for lost possession.** Parked by Khai. Pricing it
  killed long shots and added box carries and penalties. It needs box
  defending in the same change. His call.
- **First-time shot dice.** `contacts()` in `play.rs` still fires
  first-time finishes with `rng.chance` (bar 0.11 and 55%, or 0.05 and 85%
  for the trait). The agreed fix is to price it like the first-time pass.
  Not done yet: it is an attacker-side change, so ask first.
- **Other old dice** (grey, pre-rule): set-piece flavours (Olympic goal
  2.5%, chip, Panenka 9%, under-wall excluder), the mixed goal-kick choice,
  some pass "flavours" in `pass()`. Don't add more. Replace them only with
  Khai's OK.
- **Old global scales still present** (mild, pre-rule): `FOUL_RATE`,
  `TACKLE_RATE`, `CARD_RATE`. Don't add more like them.
- **Some unpressed back-pair passing against low blocks** remains after PR #53.

---

## 7. Lessons: what broke before and why

| When | What happened | Lesson |
|---|---|---|
| 30 Nov, U6 commit `3d661a0` | Knock-and-run speed plus an open-space dribble bonus: goals 3.0 → 4.8, shots 27 → 45, 29 → 24 gates | Unmeasured attacker changes blow up goals. The behaviour stayed (rule 2), and defending and pricing were fixed around it over two weeks |
| Dec, `SHOT_WILLINGNESS` 0.36 | A global shot damper made attackers square 12-18% chances | Removed for like-for-like shot vs pass (rule 3) |
| Dec, `SAFETY`, marked-receiver cut, `TAKE_ON` | Old dampers that double- and triple-counted risk | Removed in PR #39. Goals rose and were brought back down by defending, not by restoring them |
| Dec, `BOX_FOUL` 0.06 | Damper that made penalties nearly impossible | Replaced with defenders choosing to stay on their feet (PR #33) |
| 6 Dec, `KEEP_VALUE` raise | Raising it to 0.06 fixed shots and several gates | Rejected: no real-data basis, so it would be a hidden damper. Real xT went in instead |
| 10 Dec, PR #30 shield step | Fixed one clip but made carriers walk the ball 50 m back and freeze on the byline | **Gates can lie.** The freezes (7 minutes a match of standing still) were holding up 26 of 32 gates. Fixed in PR #31. Always check behaviour too |
| 13 Dec, phase 12 (outside commit) | `try_one_touch_pass`: an `rng.chance` first-time pass outside `decide()`. Passes 1315 → 1538, possessions 204 → 243 | Rule 4. Re-done as a priced option in PR #50 |
| 13 Dec, phases 13-16 (outside commit) | Physical dribbling dropped the ball loose 294 times a match. Goals 3.24 → 3.79, possessions 326 | Fixed at the cause (touch timing) in PR #37 |
| 13 Dec | `main` was re-rooted twice by force pushes; commits were lost from history | Rule 9 |
| 17-18 Dec, Antigravity `3fb42f4` and `966a456` | Pushed straight to main, no PR, no gates. Fixed pass-utility multipliers, unmeasured `threat()` reshape, `NEXT_PASS_LOSS` off in the final third, a midfield floor that stopped midfielders tracking runners into the box, twitchy pocket search every tick. 28 → 25 gates, passes 1306 → 1484, off-ball zigzag +33%, ping-pong hidden rather than fixed | Rules 3, 8, 9. Both reverted in PR #50. The good parts (drop pivot floor, carry yo-yo fix) were re-added one at a time, with gates |

### Tried and rejected (don't retry without a new idea)

- Softer back passes: goals 2.9 → 3.35, forwards intercept them.
- Passing to the feet of any back-running receiver: completion −2 points,
  high turnovers +3.6.
- Shot set-up delay `SHOT_SETUP` 0.3 s: −1.3 shots, other gates lost.
- Defender shading or steering the carrier: opens his lane, goals up.
- Passer projecting defender velocity: interceptions down, but shots below band.
- `POSS_WORTH` 1.0: cuts through balls, but long balls drop below band.
- Whole-pitch early support: play becomes too safe.
- Last passer re-angling after a pass: reopens return passes.
- Presser curving behind the goal-side line: +0.6 km of chasing.
- Removing the hard-pass deflection: +25 possessions.
- Crediting a fresh shoulder check against the look time (30% off): quicker
  first choices, but 6+ passing spells 0.99 to 1.33 a match (cover 18 m).
- Presser never going round level with the carrier: 4+ passing spells 11.4 a
  match, 6+ 2.1.
- Full-back following the ball at 10 m: 4+ passing spells 9.8 a match, he and
  the winger swap it. Judging an overlap as if the pass were played now: he
  is never there yet, so almost no run starts.
- `SCUFF_EASY` 0.25: completion 86.9% and the middle third out of band.
- Raising `HURRY_SETOFF` to reduce hurry: a higher value means **more** hurry.

---

## 8. Tests and build gotchas

- Engine tests: `cargo test --release -p fsw-core --lib matchsim` (42
  tests on main, all passing). Release is much faster.
  `every_tactical_setting_changes_the_match` alone takes about 30 minutes
  in debug.
- Use `CARGO_PROFILE_TEST_DEBUG=0` for the wider test targets. Debug test
  binaries are about 500 MB each and once filled a 54 GB disk.
- Many tests outside the engine already fail on main (agenda and meeting
  talks, training, `tests/tuning.rs` listing the removed
  `engine.shot_willingness`, euro, live match-day determinism, and
  others). Check a failure against untouched main before you blame your
  change, and don't "fix" them inside an engine PR.
- `Engine::tick` doesn't end periods. A test that plays a full match must
  loop with `time_up()` and `end_period()` like `run()` does.
- Engine debug counters (`count(n)`) are global and shared. Slots 24-32
  get polluted by something outside the engine path. Use your own static
  in a probe, and don't commit probe counters.
- Two git worktrees sharing one `CARGO_TARGET_DIR` don't rebuild
  correctly. Use separate target dirs.
- Don't commit incidental `Cargo.lock` churn unless you added a dependency.
- Never run `cargo fmt` on the whole repo (rustfmt.toml: max width 160).

---

## 9. PR checklist (copy into the PR description)

```
- [ ] Khai approved this, if it changes attacker behaviour, removes a behaviour, touches measurement or balancing
- [ ] No new fixed multipliers on decide() utilities, no new global scales, no new rng.chance actions, no timers or score scripts
- [ ] Too many goals or shots answered with defending, keeping or a real bug fix, not by weakening attackers
- [ ] Baseline and after: realism 576 matches tier 1, full 32-gate table for both
- [ ] Every gate that moved by more than noise is explained
- [ ] Behaviour checks (section 5.4) not worse
- [ ] attrprobe 192+ pairs if attribute effects changed
- [ ] cargo test --release -p fsw-core --lib matchsim passes
- [ ] New numbers are knobs with doc comments; no knob keys renamed or removed
- [ ] Temporary probes and counters removed; no whole-repo cargo fmt
- [ ] Opened as a PR from a branch, not pushed to main
```

---

If this file and the code disagree, the code is the truth for *what is*.
This file is the truth for *what is allowed*. When you change a mechanism
listed here, update this file in the same PR.
