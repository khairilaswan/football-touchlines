# KIV — TAC1: Tactics — Roles & Fit Redesign, Player Instructions Modal, Instruction Conflicts & Hit Early Crosses

> **Status:** Implemented
> **Scope:** Tactics Core & Roles (`crates/fsw-core/src/tactics.rs`, `crates/fsw-core/src/tactics/roles.rs`, `crates/fsw-core/src/tactics/chemistry.rs`, `crates/fsw-core/src/career/tactics_lab.rs`, `crates/fsw-core/src/career/view.rs`, `crates/fsw-core/src/matchsim/engine.rs`), Tactics UI (`src/screens/career/TacticsPanel.tsx`, `src/screens/career/tactics/RolesTab.tsx`, `src/screens/career/tactics/TacticsV3Screen.tsx`, `src/screens/career/tactics/TacticsV3Instructions.tsx`, `src/screens/career/tactics/TacticsV3Drawers.tsx`, `src/screens/career/tactics/TacticsV3Popovers.tsx`, `src/screens/career/tactics/controls.tsx`, `src/types.ts`).

---

## Locked User Decisions

1. **Conflicting instruction behavior:** **Auto-replace** — clicking a red conflicting instruction automatically enables it and clears the conflicting instruction(s), with a hover tooltip previewing what will be replaced and a subtle visual flash on the cleared control.
2. **Personalized instructions scope:** **Like FM (`Position + Player`)** — personalized role and player instructions follow a specific player whenever they play that position (e.g., `ST`), even across formation changes or substitutions into that spot, rather than being locked to a single formation slot index.
3. **Edit modal scope:** **Include Football Touchlines' advanced player instructions** (`Attack Space`, `Third-Man Runs`, `Wait on Far Side`, `Cutbacks`, `Drop Deeper`, `Stay Back`, `Stay Forward`, `Shadow Playmaker`, `Cover Full-Back`, `Protect Teammate`, `Press Specific Player`, `Stay In Zone`, `Energy Effort`) inside the Player Instructions Edit modal alongside the core FM-style controls.

---

# Part 1 — Roles & Fit Tab Redesign (FM Player Instructions Layout)

## Current State & Friction
- `RolesTab.tsx` currently shows a flat `Squad fit` table and a `Role guide` accordion. Clicking a slot navigates back to the `Shape and roles` tab instead of letting you inspect and tune that spot/player in place.
- `RolePopoverV3` (`TacticsV3Popovers.tsx`) displays `Position` and `Personalized` pills, but they are cosmetic — `Tactic.plans` only stores slot-level plans (`Vec<SlotPlan>`).
- Full player attributes, traits, preferred foot, and role-level match statistics are not visible when editing roles/instructions.

## Proposed Layout (`Roles & Fit` Tab)
Preserve the existing tools as secondary sub-tabs (`Player Roles` | `Squad Fit` | `Role Guide`), with **`Player Roles`** as the default primary view:

### 1. Left Rail
- **Tactic switcher dropdown** (switch between saved/active tactics).
- **Interactive miniature formation pitch** showing all 11 numbered tokens; clicking any spot selects it (with an `In Possession` / `Out of Possession` shape toggle).
- **`INSTRUCTIONS FOR:` list**:
  - `Position` (default instructions for the selected slot/position).
  - List of squad players who have personalized overrides for this position, each with a `−` remove button.
  - `+ Add Player(s)` button to add a personalized override for any squad member.

### 2. Top Header Bar
- Player portrait (`Face.tsx`), position badge + position title, and player name (or `"Position — <Spot>"` when editing the generic position plan).
- Selection status indicator (e.g., *"Currently picked in the starting eleven for this position"*, *"On the substitutes bench"*, or *"Not selected"*).

### 3. Center Column
- **`Position` | `Personalized` segmented toggle** with explanatory caption (e.g., *"[Player] will use personalized instructions when playing as [Position]."*).
- **Role selector(s)**:
  - Star rating (`StarMeter`) + numeric fit score + position code.
  - Because Football Touchlines uses **dual-phase roles** instead of FM's Duty (`crates/fsw-core/src/tactics/roles.rs`), show **In-Possession Role** and **Out-of-Possession Role** selectors (for outfield positions), with ♥ likes / ✕ dislikes badges and role familiarity bar (`view.role_familiarity`).
- **`INSTRUCTIONS` panel + prominent `Edit` button**:
  - Color-coded list of active instructions:
    - **Selected** (bright green): custom overrides on `PlayerInstructions`.
    - **Part of Role** (olive green): built-in tendencies from `Role::instruction_defaults()`.
  - Each custom instruction has a quick reset/remove `−` icon.
  - Inline warning badge when an active instruction triggers a **Player Objection** (`view.objections` — player refuses to follow due to personality/traits).
  - Compact legend (`Selected`, `Part of Role`, `Objected`) at the bottom of the list.
- **Role Links / Chemistry snippet**:
  - Compact list of active green synergies and red clashes involving this slot (`view.chemistry` & `partnerships`).
- **Assistant's Advice box**:
  - Recommends the best role pairing for the selected player based on `view.role_ratings[player.id]`, avoiding `view.dislikes` and chemistry clashes.

### 4. Right Column
- **`IMPORTANT ATTRIBUTES`** (3-column Technical / Mental / Physical grid):
  - Highlights `RoleInfo.key` attributes for the selected role(s) — top 2 primary key attributes in green, secondary key attributes in blue.
  - **Preferred Foot** readout underneath Physical attributes.
  - *(Data note: `SquadRow` does not currently include full attributes/traits/foot; fetch player detail on selection or supply a lightweight tactical-player payload.)*
- **`PLAYER TRAITS`** card listing active `PlayerTrait`s.
- **`STATISTICS — [POSITION] — LAST 20 MATCHES`**:
  - Breakdown table by Role (`ROLE | APPS | GLS | ASTS | AV RAT`).
  - *(Data note: requires either starting from current season/position stats or adding a lightweight rolling per-match `(position, role, goals, assists, rating)` history entry.)*

---

# Part 2 — Player Instructions Edit Modal (Clicking `Edit`)

Clicking **`Edit`** in the `Roles & Fit` center column (or from the pitch role popover) opens the full **PLAYER INSTRUCTIONS** modal with draft state (changes only commit on `Ok`).

## Header
- **IN-POSSESSION ROLE** dropdown (with fit stars / likes / dislikes).
- **OUT-OF-POSSESSION ROLE** dropdown (in place of FM's `DUTY` dropdown; hidden for GK unless OOP keeper role differs).
- **MENTALITY** readout (effective team mentality name, e.g. `Very Attacking`).
- **INSTRUCTIONS FOR** target (`Position` or player name).
- Full **Role Description** + **`On the pitch` movement text** (`RoleInfo.description` & `RoleInfo.movement`).

## Three Phase Columns

### Column 1 — `WHEN OPPOSITION HAS THE BALL…`
- **Trigger Press** stepped bar (`Less Often` / `Role Default` / `More Often`).
- **Mark Tighter** toggle (`mark_tightly`).
- **Tackling** opposing buttons (`Tackle Harder` / `Ease Off Tackles`).
- **Mark Specific Player** dropdown (next opponent's players, `mark_player`).
- **Mark Specific Position** dropdown (`mark_position`).
- **Touchlines Advanced Defensive Controls**:
  - `Press Specific Player` (`press_player`)
  - `Protect Teammate` (`protect`)
  - `Shadow Playmaker` (`shadow_playmaker`)
  - `Cover Full-Back` (`cover_full_back`)
  - `Stay Forward` (`stay_forward`)

### Column 2 — `WHEN TEAM HAS THE BALL…`
- **Interactive Mini Tactical Pitch Diagram** highlighting active movement/width/channel zones:
  - `Move Into Channels` (`channels`)
  - Width positioning (`Stay Wider` / `Sit Narrower`)
  - `Get Further Forward` / `Fewer Forward Runs` (`forward_runs`)
- **Freedom of Movement**: `Hold Position` vs `Roam From Position`.
- **Touchlines Advanced Off-Ball & Shape Controls**:
  - `Attack the Space` (`Role Default` / `Half-space` / `Wide` / `The Box`)
  - `Stay Back` (`stay_back`)
  - `Drop Deeper` (`drop_deeper`)
  - `Third-Man Runs` (`third_man`)
  - `Wait on Far Side` (`weak_side`)
  - `Stay In Zone` (`zone` — Anywhere / Left Flank / Half-Spaces / Centre / Final Third / etc.)
  - `Energy Effort` (`Conserve` / `Auto` / `Push Hard`)

### Column 3 — `WHEN PLAYER HAS THE BALL…`
- **Interactive Mini Tactical Pitch Diagram** showing on-ball actions:
  - `Hold Up Ball` (`hold_up`)
  - `Cut Inside With Ball` / `Run Wide With Ball` (`dribble_direction`)
  - `Hit Early Crosses` (`cross_from = deep`) / `Cross From Byline` (`cross_from = byline`)
  - `Look for Cutbacks` (`cutbacks`)
- **Passing Directness / Risks**:
  - Stepped bar or opposing toggles: `Take More Risks` / `Take Fewer Risks` (`passing`), plus `More / Fewer Through Balls` (`through_balls`).
- **Dribbling**: `Dribble More` / `Dribble Less`.
- **Shooting**: `Shoot More Often` / `Shoot Less Often`.
- **Crossing**: `Cross More Often` / `Cross Less Often` + `Aim Crosses At` (`Anywhere` / `Near Post` / `Centre` / `Far Post` / `Target Man`).

## Visual States & Footer
- **4-state legend**:
  - **Selected** (bright green) — explicitly set by manager.
  - **Part of Role** (olive green) — built-in tendency from `Role::instruction_defaults()`.
  - **Conflicting** (red outline/fill) — conflicts with another currently active instruction; clicking **auto-replaces** the conflicting option(s).
  - **Unavailable** (dimmed red/coral) — not in `Role::allows()` for the chosen role(s); visibly shown as unavailable with hover tooltip explaining *why* instead of being hidden.
- **Effective Stacking Hint**: Tooltip/tag when a player instruction amplifies or overrides a Team Instruction (e.g., *"Overrides team's Shorter Passing for this player"*).
- **Footer actions**: `Ok`, `Cancel`, `Undo`, `Revert`, `Clear`, `Presets…` (built-in quick presets + user-saved presets + `Copy from another slot`).

---

# Part 3 — Personalized Per-Player Position Overrides (FM Style)

## Data Model (`crates/fsw-core/src/tactics.rs`)
- Keep `Tactic.plans: Vec<SlotPlan>` as the **Position / Slot default**.
- Add an optional personalized override list/map on `Tactic` (serialized with `#[serde(default, skip_serializing_if = "Vec::is_empty")]` for full backwards save compatibility):
  ```rust
  pub struct PersonalizedPlan {
      pub player: Id,
      pub position: Position,
      pub plan: SlotPlan,
  }
  ```
- **Resolution order** (used in match engine, pre-match, tactics lab, and live substitutions):
  1. Look up `PersonalizedPlan` matching `(player_id, slot.position)`.
  2. If present, validate via `.valid_for(slot.position)` (and OOP position) and apply it.
  3. Otherwise fall back to `Tactic.plans[slot_index]`.
- When a substitute comes onto the pitch into a slot of position `P`, if the substitute has a personalized plan for `(sub_id, P)`, it automatically activates (just like FM); otherwise they inherit the slot's Position plan.

---

# Part 4 — Instruction Conflict Matrix & Auto-Replace System

## Root Cause of Current Bugs
- In `crates/fsw-core/src/tactics.rs`, `patience` (`Standard | EarlyCrosses | WorkIntoBox`) and `shots` (`Standard | Less | More`) are independent fields.
- In `crates/fsw-core/src/matchsim/engine.rs` (`lines 2131–2158`), enabling both `WorkIntoBox` and `ShootOnSight` causes them to fight each other (`min_xg * 0.7` and `u * 1.35` from `shots == More`, immediately multiplied by `0.6` for `d_goal > 18.0` from `WorkIntoBox`).
- In `TacticsV3Instructions.tsx`, `PATIENCE` and `SHOTS FROM DISTANCE` have zero mutual-exclusion checks.
- In `TacticsV3Drawers.tsx`, `Shoot On Sight` gets an `is-conflict` CSS class when `Work Ball Into Box` is active, but clicking it neither blocks nor clears `Work Ball Into Box`.

## Shared Single Source of Truth
Create a shared conflict specification (enforced in both UI auto-replace helpers and Rust `Instructions::sanitize()` / `SlotPlan::valid_for()` / `tactics_lab.rs` review).

### Hard Conflicts (Auto-Replace on Click)

#### Team Instructions
| Instruction A | Conflicts With (Auto-Cleared on Select) | Reason |
|---|---|---|
| `Work Ball Into Box` | `Shoot on Sight`, `Hit Early Crosses` | Patient box-entry play contradicts long-range shooting and early deep crossing |
| `Shoot on Sight` | `Work Ball Into Box`, `Fewer Shots` | Directly opposite shot-selection rules |
| `Hit Early Crosses` | `Work Ball Into Box`, `Look for Cutbacks` | Crossing from deep prevents reaching the byline for cutbacks or working into the box |
| `Look for Cutbacks` | `Hit Early Crosses` | Cutbacks require reaching the byline |
| `Play Through Press` (`build_up = play_through`) | `Bypass Press`, `Clear It` (`own_box = clear`) | Can't instruct short build-up while telling defenders to clear/bypass |
| `Keeper Joins Build-Up` | `Clear It` (`own_box = clear`), `Take Long Kicks` | Keeping GK involved in short build-up contradicts hoofing it long |
| `Regroup` (`on_loss = regroup`) | `Counter-Press`, `Counter-Press Duration > 0` | Counter-press timer is meaningless when regrouping |
| `Waste Time` | `Distribute Quickly` (`gk_speed = quickly`) | Slowing restarts contradicts rushing GK restarts |
| `Low Block` / `Very Low Block` (`engagement < 42`) | `Prevent Short GK Distribution` | Deep engagement block cannot press opposition CBs/GK on goal kicks |
| `Much Deeper` line (`line_height < 20`) | `Step Up More` (`line_behaviour = step_up`) | Offside-trap stepping contradicts sitting on the edge of the penalty box |

*(Note: `Hit Early Crosses` + `Shoot on Sight` is **allowed** — coherent for direct/route-one tactics.)*

#### Player Instructions
| Instruction A | Conflicts With (Auto-Cleared on Select) |
|---|---|
| `Hold Position` | `Roam From Position` |
| `Stay Back` | `Get Further Forward` (`forward_runs > 0`), `Stay Forward`, `Attack Space: Box` |
| `Stay Forward` | `Stay Back`, `Drop Deeper`, `Cover Full-Back`, `Shadow Playmaker` |
| `Hit Early Crosses` (`cross_from = deep`) | `Cross From Byline` (`cross_from = byline`), `Look for Cutbacks` |
| `Look for Cutbacks` | `Hit Early Crosses` (`cross_from = deep`) |
| `Shoot More Often` | `Shoot Less Often` (opposing lean) |
| `Dribble More` | `Dribble Less` (opposing lean) |
| `Take More Risks` | `Take Fewer Risks` (opposing lean) |
| `Tackle Harder` | `Ease Off Tackles` (opposing lean) |
| `Cut Inside` | `Run Wide` (same enum) |

### Soft Tactical Warnings (Amber Caution Tooltip — Not Auto-Cleared)
Keep valid niche setups allowed, but surface an amber caution badge with explanation:
- `Low Crosses` + `Target Forward` in the XI
- `Counter-Press` + `Pressing: Rarely / Less Often` or `Very Low Block`
- `Very Narrow` attacking width + `Progress Through: Both Flanks`
- `Marking: Zonal` + `Mark Tightly`
- `Much Shorter Passing` + `Much Higher Tempo` with low squad passing/first-touch average

---

# Part 5 — Surfacing & Standardizing "Hit Early Crosses"

## Current State
- Already implemented in Rust (`Patience::EarlyCrosses` in `crates/fsw-core/src/tactics.rs` and `engine.rs:2167–2171`) and at player level (`CrossFrom::Deep` in `roles.rs:1451–1455`).
- Buried in V3 Visual Tiles under a tile named **`PATIENCE`** (`TacticsV3Instructions.tsx`), named **`Cross early`** in Detailed Controls (`controls.tsx`), placed in the unmounted `TacticsV3Drawers.tsx`, and omitted from `summarisePlayerInstructions()` (`TacticsV3Popovers.tsx`).

## Proposed Changes
- **Team Instructions (Final Third)**: Make **`Hit Early Crosses`** a first-class, always-visible option right beside **`Work Ball Into Box`** and **`Shoot on Sight`** (instead of hiding it inside a `PATIENCE` dropdown).
- **Consistent naming everywhere**: Use **`Hit Early Crosses`** across Visual Tiles, Detailed Controls, Drawers, Overview rail summary, and Player Instructions (`CrossFrom::Deep` → `"Hit Early Crosses"` / `"Cross From Deep"`).
- **Player Instruction Summary**: Include `"Hit Early Crosses"` (and `"Cross From Byline"`) in `summarisePlayerInstructions()` and the new Roles & Fit instructions list.
- **Engine decoupling (optional polish)**: Consider splitting `patience` cleanly (or keeping `work_into_box: bool` + `early_crosses: bool` / cross-timing enum with conflict rules) so `Hit Early Crosses` pairs naturally with `CrossStyle` (`Floated`, `Whipped`, `Low`) and `Shoot on Sight` without overloading a single `"Patience"` concept.

---

# Part 6 — Additional Polish & Architecture Suggestions

1. **Unify the 3 Team Instruction UIs** (`controls.tsx`, `TacticsV3Instructions.tsx`, `TacticsV3Drawers.tsx`):
   - Drive all views from a single typed instruction registry + conflict resolver so labels, icons, tooltips, and conflict states never drift again.
2. **Live Tactical Alerts Pill in `TacticsV3Screen`**:
   - Next to the Intensity bar, show a clickable summary badge (e.g., `2 warnings · 4 synergies`) that highlights the relevant tile or slot without requiring a trip to the Analysis tab.
3. **Player Instruction Presets & Copy**:
   - In the Pic 2 modal footer, provide `Presets…` (built-in archetypes + custom saved presets) and `Copy from slot…` (e.g., mirror LB → RB or LW → RW).

---

# Part 7 — Suggested Implementation Order (When Ready to Build)

1. **Phase 1 — Conflict Engine & "Hit Early Crosses" Visibility (Team + Engine)**
   - Add shared conflict matrix + auto-replace helper; enforce `WorkIntoBox` ↔ `ShootOnSight` and all hard conflicts in Team Instructions UI + Rust `tactics_lab.rs` / `Instructions` validation; promote `Hit Early Crosses` in Final Third UI and unify labels.
2. **Phase 2 — Backend Support for Personalized Plans & Player Tactical Payload**
   - Add `Tactic.personalized: Vec<PersonalizedPlan>` keyed by `(player_id, position)` + engine/sub resolution.
   - Expose full player attributes, traits, preferred foot, and (optionally) recent role stats for the Roles & Fit view.
3. **Phase 3 — New Roles & Fit Tab (Pic 1)**
   - Build the 3-column FM-style `Player Roles` workspace (mini pitch + Instructions For rail, Role/Instructions/Advice center column, Important Attributes/Traits/Stats right column) while keeping `Squad Fit` and `Role Guide` as sub-tabs.
4. **Phase 4 — Player Instructions Edit Modal (Pic 2)**
   - Build the 3-column modal (`When Opposition Has the Ball` / `When Team Has the Ball` / `When Player Has the Ball`) with interactive mini pitch diagrams, 4-state styling (`Selected`, `Part of Role`, `Conflicting` with auto-replace, `Unavailable`), Touchlines advanced options, draft state, `Undo`/`Revert`/`Clear`, and `Presets…`.
