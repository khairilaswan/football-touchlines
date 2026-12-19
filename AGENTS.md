# Rules for AI assistants working in this repo

These rules apply to every AI coding assistant (Claude, Gemini/Antigravity,
Codex, Cursor, Copilot and others) and to humans.

## Git

- Never push to `main` directly. Never force-push, rebase or re-root `main`.
- Work on a branch and open a pull request. The owner (Khai) merges.

## Match engine: read the rulebook first

Before you change anything under `crates/fsw-core/src/matchsim/`, the engine
knobs in `crates/fsw-core/src/tuning/`, or the realism gates, read
**[docs/match-engine/RULES.md](docs/match-engine/RULES.md)** in full.

The short version:

1. No cheating to hit realistic numbers: no nerfs, no hidden dampers, no
   global scale factors on outcomes. Too many goals means defenders and
   keepers must get smarter, or a real bug must be fixed.
2. Weakening or removing an attacking behaviour to cut goals is a nerf too.
3. `decide()` values every option in one currency. Never put a fixed
   multiplier on one option's utility.
4. No `rng.chance` dice deciding what a player does outside `decide()`.
5. No scripting: no hold-time limits, no score or minute scripts, no
   clip- or seed-specific code.
6. Errors go on the *reading* of odds (log-odds misread), not on utilities.
7. No balancing (tactics vs quality, quick sim strength) until Khai says so.
8. Attacker-side behaviour changes need Khai's OK before you build them.
9. Measure every behaviour change: `cargo run --release -p fsw-core
   --example realism -- 576 1`, before and after, full gate table in the PR.
10. Never widen a realism band or change a measurement to make a gate pass.

If Khai says "brainstorm only" or "plan only", change no code.
