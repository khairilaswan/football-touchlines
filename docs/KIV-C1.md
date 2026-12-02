# KIV — C1: Conversation, Chat, Meeting & Press Room Improvements

> **Status:** Implemented
> **Scope:** Talking World (`crates/fsw-core/src/talk/`), Meetings & Diary (`crates/fsw-core/src/career/agenda.rs`), AI Gateway Bridge (`src-tauri/src/ai.rs`, `src-tauri/src/comms.rs`), Chat & Comms UI (`src/screens/career/ChatDialog.tsx`, `src/comms/`, `src/talk/`).

---

# Part 1 — Concrete Bugs & Exploits to Fix

## 1. `[Tone: ...]` Prefix Leaks into Press Conferences & Breaks Meeting Room Addressing

- **Current behaviour:**
  - `ChatDialog.tsx` prepends `[Tone: ${toneToUse}] ` to every typed message (`say()`).
  - **Press conference leak:** `chat::apply_led` (`crates/fsw-core/src/talk/chat.rs`) routes pressers directly to `press::apply` (`crates/fsw-core/src/talk/press.rs`) *before* `parse_user_tone()` runs, and `press.rs` never strips the prefix — so `[Tone: calm] ...` leaks into press transcripts, saved quotes (`Book::said`), callback quotes, and next-day headlines.
  - **Meeting room addressing broken:** `room::address` (`crates/fsw-core/src/talk/room.rs`) runs on the raw prefixed text. Because the string starts with `[tone: calm]`, `room::vocative()` fails its `at_start` check (`"Dave, pull your socks up."` is treated as third-person reference instead of addressing Dave), and `FOLLOW_UPS` (`"why?"`, `"go on"`, `"really?"`) never match `starts_with`.
- **Proposed approach:**
  - Pass `user_tone: Option<String>` as a structured argument on `talk_say` (and `prepare_led` / `apply_led` / `press::apply`) instead of embedding `[Tone: ...]` inside `text`.
  - Keep `parse_user_tone` only as a backwards-compatible fallback if needed.

---

## 2. Multi-Person Meeting Routing & Asides Silently Disabled in AI-Led Mode

- **Current behaviour:**
  - In `prepare_ai_led` and `apply_led` (`crates/fsw-core/src/talk/chat.rs`), free-text messages always set `a = Approach::Other`.
  - `room::address` (step 4: routing scouting/tactics/budget questions to the matching specialist), `room::voice` (hot-heads speaking up on `Demand | Criticise`), and `room::aside` (`aside_push`, `aside_back`, `aside_rally`, `aside_support`) all branch on `Approach`, so most multi-person room dynamics do not fire when typing freely with AI on.
- **Proposed approach:**
  - Compute a lightweight topic/intent hint (e.g., `classify(base_kind(conv), clean_text)`) purely for room routing (`room::address`, `room::voice`, `room::aside`) even in AI-led mode, while still letting the LLM verdict decide the actual gameplay state changes.

---

## 3. Team Meetings Tell Every Speaker They Are the Captain & Block Individual Reactions

- **Current behaviour:**
  - `kind_for(Kind::Team, who)` (`crates/fsw-core/src/talk/chat.rs`) always returns `Kind::Team` even when addressing or pinning an individual player in a Team Meeting.
  - `prompt::scene` (`crates/fsw-core/src/talk/prompt.rs`) therefore tells non-captain speakers *"You are the captain and answer for the dressing room."*
  - `verdict::allowed(Kind::Team)` (`crates/fsw-core/src/talk/verdict.rs`) only permits `SquadMorale`, so addressing an individual player in a team meeting cannot change their individual morale, relationship, or respect.
- **Proposed approach:**
  - Only include `"You are the captain and answer for the dressing room"` in `prompt::scene` when `conv.with == room.lead` (or the actual captain).
  - Allow individual `Morale`, `Relationship`, and `Respect` changes alongside `SquadMorale` in `Kind::Team` verdicts when a specific player is speaking/addressed.

---

## 4. Natural-Language Directives Conflict with AI Verdicts, Unit Bug & Heal Exploit

- **Current behaviour:**
  - `apply_natural_directives` (`crates/fsw-core/src/talk/chat.rs`) executes unconditionally alongside `apply_verdict`, so `"stay late for extra training"` can double-trigger — or force compliance even when the AI refuses in character (`extra_training: null`).
  - **Jadedness unit bug:** `apply_natural_directives` adds `+ 4.0` (clamped to `100.0`) to `tp.jaded` on extra training and subtracts `- 18.0` on vacation, whereas the rest of the codebase (`actions.rs`, `prompt.rs`, `apply_verdict`) stores `jaded` on a `0.0..=1.0` scale.
  - **Infinite heal exploit:** Typing `"take a vacation"` immediately grants `+0.16` condition, resets `jaded` to `0`, and adds `+6` mood / `+4` trust / `+2` respect **without** inserting the player into `career.talk.comms.leave`, allowing the player to play matches immediately and be healed repeatedly.
  - **Tone-chip exploit:** `user_tone` (`crates/fsw-core/src/talk/chat.rs`) unconditionally adds `+1 mood / +1 trust` (`encouraging`/`warm`) or `+1 respect` (`assertive`) regardless of message content, and `cautious` clamps `o.trust = o.trust.max(-1)`, shielding against trust drops.
- **Proposed approach:**
  - In AI-led mode, let the structured `Verdict` handle directives (add a `grant_leave` verdict field if desired, properly inserting into `career.talk.comms.leave`) and run `apply_natural_directives` only as a classic/non-AI fallback.
  - Fix `tp.jaded` math to use the `0.0..=1.0` scale everywhere, and ensure vacation directives register real leave in `career.talk.comms.leave` with cooldown/duplicate guards.
  - In AI-led mode, pass `user_tone` into the prompt as delivery context for the LLM to judge rather than applying flat unconditional stat bonuses/shields.

---

## 5. Two Different "Team Meeting" Experiences (Contacts vs. Diary)

- **Current behaviour:**
  - Clicking **Call a team meeting** in `CommsPanel.tsx` starts a 1-on-1 `Kind::Team` conversation (`room: None`) with only the captain, no attendee list, no asides, and no agenda items.
  - Opening a scheduled `TeamMeeting` from the Diary (`agenda::open_meeting`) creates a full multi-person `Room` with squad members, per-member patience, and agenda items.
- **Proposed approach:**
  - Unify both entry points so calling an ad-hoc team meeting from Contacts also creates a proper multi-person `Room` (populated with the senior squad at the training ground/stadium).

---

## 6. Per-Chat Verdict Caps Shared Across All Attendees in a Meeting

- **Current behaviour:**
  - `conv.ai_moved` and `conv.mood_moved` (`crates/fsw-core/src/talk/chat.rs`) are tracked per conversation rather than per attendee.
  - In a multi-person Club or Board Meeting, building relationship/respect with one person exhausts the cap for everyone else in the room.
- **Proposed approach:**
  - Key `ai_moved` (or track a `moved` map on `Member`) per `Who` inside meetings so each attendee has their own per-meeting relationship/respect/morale allowance.

---

# Part 2 — Making Meetings Feel Alive

## 7. Multi-Item, AI-Voiced Meeting Agendas

- **Current behaviour:**
  - `agenda::raise` (`crates/fsw-core/src/career/agenda.rs`) only permits one agenda item per meeting (`room.raised.is_some()`), runs deterministic `run_meeting`, and inserts a dry third-person narrator summary (`"The players leave fired up for the game."`) into the lead's speech bubble.
- **Proposed approach:**
  - Allow 2–3 agenda items per meeting (e.g., *Medical update → Training load → Recruitment* in a Club Meeting), each opening with an in-character briefing from the relevant specialist (physio, coach, scout, analyst) so the manager can ask follow-up questions and approve actions naturally.
  - Render narrator outcomes as stage-direction turns (`tone: "room"`) rather than attributed speech, or let the LLM voice the specialist's actual response.

---

## 8. Attendee-to-Attendee Room Dynamics

- **Current behaviour:**
  - Every turn is strictly `User → 1 Speaker (+ optional 1-line aside)`. Attendees don't meaningfully debate or respond to each other.
- **Proposed approach:**
  - Allow triggered 2-way exchanges when natural friction exists (e.g., a squad clique backing a teammate, a scout disagreeing with the DoF on a target, or a senior pro telling a hot-head to listen to the manager), putting the manager in the role of mediating the room.

---

## 9. Contextual Actions Inside Meetings

- **Current behaviour:**
  - `chat::view` (`crates/fsw-core/src/talk/chat.rs`) sets `actions = vec![]` whenever `conv.room.is_some()`.
- **Proposed approach:**
  - Expose relevant sidebar actions inside meetings based on the pinned/last speaker and `@mentions` (e.g., `Scout @Player`, `Shortlist @Player`, `Adjust tomorrow's training`, `Grant time off` to a discussed player) so Club Meetings are operationally useful.

---

## 10. Surface "Wants to Speak" Indicator in Room List

- **Current behaviour:**
  - `early::unheard` (`crates/fsw-core/src/talk/early.rs`) tracks attendees with something on their mind and penalizes ending the meeting early, but the UI only reveals them *after* clicking "End the meeting."
- **Proposed approach:**
  - Show a subtle `"✋ Wants to speak"` badge beside unheard attendees in the **In the room** sidebar so the manager can naturally call on them before closing the meeting.

---

# Part 3 — AI Quality, Memory & Speed

## 11. Resilient Partial Parsing in `verdict::read`

- **Current behaviour:**
  - `verdict::read` (`crates/fsw-core/src/talk/verdict.rs`) uses `?` on every field; a single unexpected value from a local model (e.g., `"view_of_you": "friendly"` or `"close": "none"`) aborts the entire verdict and discards all valid changes for that turn.
- **Proposed approach:**
  - Parse each key independently: drop or log unrecognized/malformed individual fields while preserving all valid numeric/promise/action fields in the verdict.

---

## 12. AI-Distilled Post-Chat Memory Summaries

- **Current behaviour:**
  - Closing a conversation (`chat::close` / `remember_talk` in `crates/fsw-core/src/talk/chat.rs`) only records a generic template like `"a good talk about his situation"`. Specific free-text discussions (tactical role agreements, transfer preferences, personal advice) are forgotten by the next conversation.
- **Proposed approach:**
  - Run a lightweight background LLM call on `talk_finish` (mirroring the existing `press::headline_prompt` background task in `src-tauri/src/ai.rs`) to distill 1–2 concrete memory lines into `memory::remember` and `Topic::Conversation`.

---

## 13. Context-Aware Openings for Requests & Walk-Ins

- **Current behaviour:**
  - Even when an NPC requested the talk or knocked on the door (`conv.request.is_some()`), `chat::begin` opens with a generic template (`"Thanks for seeing me, boss. There's something I need to get off my chest."`), forcing Turn 1 to be spent asking why they came.
- **Proposed approach:**
  - Open directly with their actual issue (seeded from `request.reason` and/or worded by the LLM) so Turn 1 jumps straight into the substance of the conversation.

---

## 14. Local LLM Speed: KV-Cache-Friendly Prompt Layout & Reply Streaming

- **Current behaviour:**
  - `prompt::build_with` (`crates/fsw-core/src/talk/prompt.rs`) inserts dynamic per-turn text (`said_before`, `extra`) ahead of static `rules` and appends the transcript to `system`, invalidating local `llama.cpp` KV-cache prefixes every turn.
  - `talk_say` waits for the full JSON response (plus up to 2 grounding/freshness retries) before updating the UI.
- **Proposed approach:**
  - Order the prompt from **most static → most dynamic** (persona + club facts + rules first; per-turn state + conversation transcript last) to maximize KV-cache reuse across turns.
  - Stream the `"reply"` field tokens to the chat bubble as they arrive (stripping/hiding the `"changes"` JSON tail) to eliminate long `"…"` waits.

---

## 15. Cache `grounding::Known` & Reduce False-Positive Retries

- **Current behaviour:**
  - `grounded()` (`src-tauri/src/ai.rs`) rebuilds `grounding::Known` (`HashSet` of every player, staff, club, stadium, city in `World`) on every single turn and retry.
  - `grounding::COMMON` (`crates/fsw-core/src/talk/grounding.rs`) misses common football/English capitalized words (`Skipper`, `Derby`, `Play-offs`, `Europa`, `ACL`, `MRI`, `Matchday`, `Boxing`, etc.), triggering unnecessary full LLM retries or stripping valid sentences.
- **Proposed approach:**
  - Cache the base world vocabulary `HashSet` (invalidated only when the save changes or new entities are generated) and layer per-prompt `context` words on top.
  - Expand `COMMON` with standard football, medical, and calendar terms.

---

# Part 4 — UI, UX & Surface Unification

## 16. Declutter the `ChatDialog` Composer & Edit-Before-Send Suggestions

- **Current behaviour:**
  - `ChatDialog.tsx` stacks up to 6 control rows under the transcript (Approaches, Tone chips, AI Suggestions, Talking-to bar, `MentionInput`, End button), squeezing transcript height on laptop screens.
  - Clicking a suggestion chip immediately sends it instead of letting the user edit or insert `@mentions`.
  - Clicking `"Ask for a report"` / `"Ask them to scout someone"` sends an empty message with no `@mention`, wasting a turn and patience.
  - The `Your tone` bar still shows during press conferences despite not being wired into `press::apply`.
- **Proposed approach:**
  - Collapse the Tone selector into a compact dropdown/cycling pill inside the input bar (`Tone: Calm ▾`) and hide it (or wire it cleanly) in Press Conferences.
  - Merge Approaches & Suggestions into a compact, collapsible strip; clicking a suggestion pre-fills `MentionInput` (with a quick-send icon beside it for one-click send).
  - Make `"Ask for a report"` / `"Scout someone"` pre-fill `"Can you give me a report on @"` and open the `@` autocomplete picker instead of firing an empty turn.

---

## 17. Persist Parked/Open Chats Across Reloads & Add Past Talks History

- **Current behaviour:**
  - `src/talk/openChats.ts` holds parked chats only in in-memory JS state — reloading a save drops the `OpenChatsPill` reminder even though `open: true` conversations remain in `career.talk.conversations`.
  - `talk_list` exists in `src-tauri/src/ai.rs`, but `CommsPanel.tsx` has no **Past talks** tab to review transcripts.
- **Proposed approach:**
  - Hydrate `openChats` from `talk_list` (`open === true`) on career load/switch.
  - Add a **Past talks** tab in `CommsPanel.tsx` showing recent closed conversations, summaries, and logged promises.

---

## 18. Resolve "Coming Soon" Comms Methods vs. KickFeed Overlap

- **Current behaviour:**
  - `StartTalkDialog.tsx` disables `Intermediary`, `SocialMedia`, and `Media` as `"Coming soon"`, even though `comms::send` (`crates/fsw-core/src/talk/comms.rs`) already implements them and `CommsPanel.tsx` displays a `Public posts` tab alongside the separate KickFeed system.
- **Proposed approach:**
  - Enable **Intermediary** (especially valuable when a player refuses direct talks).
  - Unify public manager posts directly with KickFeed so there aren't two separate public-post feeds, or hide unused tabs until finalized.

---

## 19. Explain *Why* a Reaction Happened

- **Current behaviour:**
  - Turn delta pills (`Morale +2`, `Respect +1`) show *what* changed, but not always *why* (e.g., personality reaction vs. setting fit).
- **Proposed approach:**
  - Pair surprising reactions with brief contextual notes (e.g., *"Model professional — respected the tough feedback"*, *"Phone call reduced impact — try talking at the training ground"*).

---

# Part 5 — Gameplay Stretch Ideas

## 20. Live In-Chat Contract Negotiation Banter

- Replace dry echoed lines (`"Our offer: £12k/wk..."`) from `NegotiationDialog.tsx` with in-character agent reactions inside the chat, and allow non-financial promises made in chat (e.g., vice-captaincy, guaranteed starter, tactical role) to visibly soften the agent's demand meter live.

## 21. Richer Press Conference Dynamics

- **Highlighted Callback Card:** When a reporter triggers `Angle::Callback`, render a styled quote-callout card showing the exact date, outlet, and old quote being read back.
- **Pick Who Speaks Next:** Let the manager choose which raised hand to call on (dodging a hostile tabloid reporter to pick a friendly local heats up the room if done repeatedly).
- **Journalist Cross-Talk:** Let another reporter react to a slip of the tongue or bold claim (murmurs, follow-up pile-on).

## 22. Pre-Meeting Assistant Briefs

- Before high-stakes meetings (Board Meeting, Crisis Team Meeting, key Contract Talk), surface a 1–2 line sidebar whisper from the Assistant Manager summarizing hidden landmines (*"4 players are unhappy about minutes; the Chairman is watching the wage bill"*).

## 23. Player-to-Player Mediation Meetings

- Reuse the existing `Room` engine to invite **two players** into the office together — e.g., pairing a senior mentor with a struggling academy graduate, or mediating a dressing-room rift / positional rivalry.
