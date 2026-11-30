# KIV — U6: Match Engine, Live Match & Career UX Improvements

> **Status:** Implemented
> **Scope:** Match Engine (`crates/fsw-core/src/matchsim/`), Live Match UI (`src/screens/career/LiveMatchScreen.tsx`, `src/screens/career/live/`), Audio & Dev Studio (`src/voice/`, `src/devstudio/`), Career Portal & Tactics UI (`src/screens/career/`, `src/layout/`, `src/agenda/`).

---

## 1. Spacebar to Pause / Play

- **Current behaviour:** `LiveMatchScreen.tsx` only toggles `playing` via the Play/Pause button click; no `keydown` listener exists on the match screen (`src/shortcuts/useCareerKeys.ts` binds `Space` globally to Continue).
- **Proposed approach:**
  - Add a `Space` key handler in `LiveMatchScreen.tsx` (and optionally Match Lab's watch panel) that calls `e.preventDefault()` and toggles `playing`.
  - Guard against firing when focus is in an `<input>` / `<textarea>`, when any modal/dialog is open (Team Talk, Touchline, Order, Confront), or when `ended || atBreak`.
- **Open decision:** During an instant replay, should `Space` pause the replay or skip it?

---

## 2. Too Many Missed Through-Passes / Passes to Space Going Out for Throw-Ins

- **Root causes in current engine:**
  - `lead_point` (`crates/fsw-core/src/matchsim/engine/play.rs`) clamps the projected pass target `y` to `[1.0, width - 1.0]` — only 1 m from the touchline.
  - `pass()` (`crates/fsw-core/src/matchsim/engine/play.rs`) applies symmetric Gaussian angular scatter (`sigma`, multiplied by `1.1x` for `Reception::Space` and `1.2x` for long passes) and high ground arrival speeds (`arrive = 6.5 + 3.5 * tempo + 1.5`, up to 11.5 m/s). Small outward errors on wide diagonal/through passes routinely roll out of play.
  - `pick_chasers()` (`crates/fsw-core/src/matchsim/engine/play.rs`) evaluates interception at standard `max_speed` without a dedicated burst to save an overhit pass near the touchline.
- **Proposed approach:**
  - **Touchline-aware margin:** Increase default inward buffer (e.g., `2.5–3.5 m` from touchlines when leading a wide runner) unless the receiver is stationary on the line.
  - **Inward-biased error near flanks:** Bias angular aim/scatter slightly *inside* when targeting near a touchline so imperfect passes stay in play rather than drifting straight out for a throw-in.
  - **Boundary-aware pass weight:** Soften ground `arrive` speed slightly when the pass trajectory heads toward a touchline/byline.
  - **Receiver burst energy to save passes:** When `kick.to == Some(i)` and the ball is heading out (`going_out`) or slightly ahead of stride, allow the receiver to spend a small amount of `burst` energy for a short sprint/lunge boost (scaled by `pace`, `anticipation`, `work_rate`, and available `burst`) to keep the ball in play.

---

## 3. Toggle Show Offside Line

- **Current behaviour:** `drawOffsideLine` (`src/screens/career/live/offside.ts`) only renders during offside replays, even though `LiveMatchScreen.tsx` already computes `leftOffsideLineX` and `rightOffsideLineX` every frame for the Assistant Referees.
- **Proposed approach:**
  - Add a persistent pitch toolbar toggle: **Off / Attacking half / Both**.
  - Compute live offside lines per FIFA Law 11 (`max(2nd-last defender, ball, halfway line)` for the attacking side).
  - Optional: subtly highlight/ring any attacker currently standing beyond the live offside line.

---

## 4. Customisable Commentary Location

- **Current behaviour:** The commentary *window* can be placed `"left" | "right" | "off"` (`src/screens/career/live/windows.ts`), while the live commentary **ticker** is hardcoded below the pitch (`LiveMatchScreen.tsx`).
- **Proposed approach:**
  - Add a persistent **Commentary Ticker Position** setting:
    - `Below pitch` (default)
    - Pitch overlays: `Bottom-Center`, `Bottom-Left`, `Bottom-Right`, `Top-Center`, `Top-Left`, `Top-Right`
    - `Hidden` (rely on sidebar commentary feed only)
  - Render overlay modes inside `.canvas-wrap` with `pointer-events: none` (so player clicks still work) and automatic avoidance of VAR/shout/event banners.

---

## 5. Rich Contextual / Dead-Ball Commentary (Stats, Team, Player, Staff Info)

- **Current behaviour:** `summary()` (`src/screens/career/live/commentary.ts`) only comments on basic in-match stats (possession, shots, xG, fouls, top rating, fatigue, yellow cards) during quiet open-play intervals.
- **Proposed approach:**
  - **Dead-ball triggers:** Emit broadcast-style colour/stat nuggets during goal kicks, throw-ins, injury stoppages, substitutions, and free-kick/corner setups (with cooldowns).
  - **Match Fact Bank (deduplicated per match):**
    - *Player:* season goals/assists, clean sheets, milestone appearances, form streaks, live pass accuracy / distance covered / key passes / tackles.
    - *Team & Table:* recent W-D-L form, unbeaten/winless runs, head-to-head record, live table impact of the current score.
    - *Manager / Staff / Referee:* tenure/win rate, tactical tendencies, touchline record, referee card/foul averages.
  - **Context matching:** e.g., GK clean-sheet record on a goal kick, aerial/tackle stats on a corner, striker drought/streak after a miss, late-game record after 70'.
  - Reuse the same Fact Bank to ground optional AI colour commentary.

---

## 6. Energy Cap vs. Match Fitness (e.g., 79% Fitness → 90% Energy?)

- **Current behaviour:** `engine.energy.CAP_HEADROOM` defaults to `0.0` (`crates/fsw-core/src/matchsim/engine.rs`), so `energy_cap(fitness) = (fitness + CAP_HEADROOM).clamp(MIN_ENERGY, 1.0)` hard-caps burst energy at current match fitness (79% fitness = max 79% energy).
- **Proposed options to decide:**
  1. Raise default `CAP_HEADROOM` (e.g., `0.12–0.15`) so a 79% fitness player can still muster a 90%+ short-burst sprint while recovering slower and paying more fitness drain.
  2. Scale headroom per player using `natural_fitness` / `determination`.
  3. Keep `CAP_HEADROOM = 0.0` as the default (already editable in Dev Studio) since `energy_power()` already curves output so 79% energy gives ~93% peak burst power.

---

## 7. Match Engine Sound Studio in Dev Studio

- **Current behaviour:** `src/voice/crowd.ts` hardcodes 6 crowd stems (`public/audio/crowd/*.ogg`) and procedurally synthesizes micro-SFX (`kick`, `post`, `net`, whistle). `DevStudio.tsx` has a `Voice` tab (`VoiceLab`), but no match engine sound editor.
- **Proposed approach:**
  - Add a **Match Sound** tab in `DevStudio.tsx`.
  - **Per-occasion sound slots:** Cover all `CrowdMoment` events (`goal_home`, `goal_away`, `chance_home`, `chance_away`, `save`, `woodwork`, `card`, `red`, `var_check`, `var_roar`, `var_boo`, `penalty_home`, `penalty_away`, `kickoff`, `half_time`, `full_time`, `sub`, `injury`, `steal_home`, `decision_against_home`, `set_piece_home`) and `PitchSfx` (`kick`, `post`, `net`, whistles).
  - For each slot: choose **Default**, **Upload custom audio** (`.ogg`/`.mp3`/`.wav`), or **Mute**, with **Test Play**, per-slot **volume**, **cooldown**, and **pitch variation**.
  - **Global mix settings:** Master match volume, Ambient bed level, SFX level, Crowd ducking, Reactivity/tension curve, Fast-forward cutoff speed, and Export/Import Sound Pack.

---

## 8. Attacking Players Reluctant to Run Faster with the Ball in Open Space

- **Root cause in current engine (not tactics):**
  - `carrier_step` (`crates/fsw-core/src/matchsim/engine/play.rs`) computes carry speed as `max_speed(c) * (CARRY_SPEED + 0.25 * dribbling)` with `CARRY_SPEED = 0.48`.
  - Even an elite dribbler (`dribbling = 0.90`) caps out at **70.5%** of `max_speed`; an average attacker (`0.65`) runs at **64%** even with 30 m of open space ahead, while chasing defenders run at **84–97%**.
  - Tactics/roles (`dribbling: More`, `RunsWithBall`, etc.) only affect *how often* players choose to dribble in `decide()`, not how fast they run with the ball in space.
- **Proposed approach:**
  - **Open-space "knock & run" speed scaling:** Measure clearance to the nearest defender in a forward cone (e.g., 10–15 m ahead). When clear, smoothly scale carry speed up to **82–92% of `max_speed`** (scaling with `pace`, `dribbling`, and open runway), dropping back to close-control carry speed once a defender closes within ~6–8 m.
  - **Open-runway dribble utility boost:** In `decide()`, boost carry/dribble utility when `in_front == 0` and there is significant open space ahead (especially during counter-attacks/transitions).

---

## 9. Natural Real-Life Referee Positioning

- **Root causes of unnatural movement in current renderer:**
  - `stepOfficials` (`src/screens/career/live/pitchDraw.ts`) applies a hard **8.5 m → 9.5 m repulsion ring** around the ball, causing the referee to dart/orbit erratically whenever a pass travels nearby.
  - Tracks raw instantaneous ball coordinates on a rigid diagonal at up to `7.6 m/s`, causing constant back-and-forth jitter on quick passes.
  - No awareness of set-piece positioning.
- **Proposed approach (FIFA Diagonal System of Control):**
  - **Smoothed centre-of-play tracking + deadzone:** Follow a low-pass-filtered / anticipated ball position and hold/walk calmly when already in a good viewing pocket (~10–20 m from play with clear sightline).
  - **Lane side-step instead of repulsion ring:** Only sidestep ~2–3 m out of an incoming passing lane instead of fleeing to 9.5 m away.
  - **Realistic gait speeds:** Walk (~1.8 m/s) in quiet build-up, jog (~3.5–4.5 m/s) during normal circulation, sprint only on sudden transitions/breaks.
  - **Box & set-piece positioning:** Hold near the diagonal corner/edge of the penalty area during box play, and take standard FIFA spots for kick-offs, corners, free kicks, goal kicks, and penalties.

---

# Part 2 — UI, Portal & Career UX

## 10. Unify Press Conference Entry Points (Home vs. Diary & Schedule)

- **Current behaviour:** Both Home → *Needs your attention* (`Face press` in `src/screens/career/HomePanel.tsx`, driven by `header.press_due`) and Diary & Schedule → *Today* (`Hold the press conference` / `Hand over` / `Call off` in `src/agenda/SchedulePanel.tsx` & `crates/fsw-core/src/career/agenda.rs`) start the same `talk::chat::Kind::Press { fixture: career.talk.press_due }` conversation, but Home bypasses the Diary slot (no travel to Press Room, no clock advance, no `Hand over` / `Call off`).
- **Proposed approach:**
  - Unify both into one consistent flow: when a press conference is scheduled on today's Diary, the Home *Needs your attention* row should display the Diary slot details (e.g. *Afternoon · Press room*) and wire `Face press`, `Hand over`, and `Call off` to the same Diary actions so both views stay in sync.

---

## 11. Action Buttons on Office-Door Knock / Step Notifications

- **Current behaviour:** Office-door knock messages originate in `crates/fsw-core/src/talk/initiative.rs` (*"X knocks on your office door…"*), and `src/screens/career/CareerScreen.tsx` stores `stepNote` as a plain `string | null`, so the bottom-right toast only renders text and an `×` dismiss button.
- **Proposed approach:**
  - Extend `stepNote` (and `Step::Event`) with optional structured action metadata (e.g. `kind: "office_knock"`, `personId`, `name`).
  - Render inline action buttons directly on the toast:
    - **`Talk face to face`** — opens the conversation window with that person immediately.
    - **`Turn away`** — executes the turn-away action directly.
    - **`Contacts`** — optional secondary button to open Contacts/People & Talk.
  - Design the toast action structure generically so other step notifications (Inbox decisions, Diary meetings, etc.) can also attach quick action buttons.

---

## 12. Highlight Role Default in Player Instructions

- **Current behaviour:** `src/screens/career/tactics/controls.tsx` shows `"Role default"` in each Player Instruction segmented control, and `RoleInfo` (`crates/fsw-core/src/tactics/roles.rs`) only sends `allows` — not the role's actual default tendency. Users cannot see at a glance what a role naturally does by default.
- **Proposed approach:**
  - Expose a `defaults` map on `RoleInfo` derived from each role's `Behaviour` profile in `crates/fsw-core/src/tactics/roles.rs` (combining in-possession and out-of-possession roles).
  - Visually highlight whichever option is the role's default using a clear outline (and optional subtle indicator/tooltip):
    - *Option A:* Keep `"Role default"` in the middle and draw an accent outline on the implied tendency (`More`, `Stay wider`, `Cut inside`, etc.).
    - *Option B:* Label the neutral slot `"Standard"` / `"Balanced"` and put the outline directly on whichever of the 3 buttons matches the role's built-in default.

---

## 13. Sidebar "Location" Label vs. Dynamic Topbar Current Location

- **Current behaviour:** `src/screens/career/CareerScreen.tsx` (`homePlaceLabel`) renames **both** the sidebar menu item and the topbar title to the same string, only refreshes on `[refresh, header.date]` (not when moving between rooms inside `PortalV2`), and maps `academy` to `"Academy"` instead of `"Youth Academy"`.
- **Proposed approach:**
  - **Sidebar menu (`key === "home"`):** Keep the label fixed as **`Location`** so sidebar navigation stays consistent.
  - **Topbar page title (when `tab === "home"`):** Dynamically show the user's current location (e.g., `Club Office`, `Youth Academy`, `Training Ground`, `Boardroom`, `Press Room`, `Stadium`, `Home`, `Away`), synced immediately whenever the user changes location in `PortalV2` or via the Diary/Location bar.

---

## 14. "Who's Here" in Portal V2 — Open Conversation Window Directly

- **Current behaviour:** In `src/screens/career/PortalV2.tsx` (lines 589–630), clicking a person's name chip in the bottom-left **WHO'S HERE** panel opens the Quick Talk Modal (*"Have a quick word right here, or open full People & Talk"* with `Encourage` / `Praise` / `Ask how they're doing` / `Challenge`).
- **Proposed approach:**
  - Remove/bypass the Quick Talk Modal when clicking a person in **WHO'S HERE**.
  - Clicking any name chip should directly open the full **Conversation Window (`ChatDialog`)** with that person (starting/resuming a face-to-face conversation with `p.who`).

