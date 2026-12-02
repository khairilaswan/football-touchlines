# KIV — C2: Cleaner End-to-End Meeting Flow Design

> **Status:** KIV (Brainstorm — related to `docs/KIV-C1.md`)
> **Scope:** Meetings & Diary (`crates/fsw-core/src/career/agenda.rs`, `src/agenda/BookDialog.tsx`, `src/agenda/UpcomingDialog.tsx`, `src/agenda/InProgressDialog.tsx`, `src/agenda/MeetingReport.tsx`), Meeting Room & Chat (`crates/fsw-core/src/talk/chat.rs`, `crates/fsw-core/src/talk/room.rs`, `crates/fsw-core/src/talk/early.rs`, `src/screens/career/ChatDialog.tsx`, `src/comms/CommsPanel.tsx`).

> **Reminder Before Building:** Revisit the **Open Trade-off & Scope Questions** section at the bottom of this document (agenda pacing, Classic/AI-off parity, and incremental rollout order) before implementing C2.

---

## Current Friction Points

1. **Booking lacks intent; rooms open blank:**
   - `BookDialog.tsx` lets you pick *When* and *Who*, but not *What you're meeting about*.
   - Opening a meeting drops into a generic greeting (`"Boss. What do you need?"` / `"The room settles."`) with no specialist briefing and no visibility into who has something on their mind until you attempt to close (`early::unheard`).
2. **Rigid, mechanical 1-item agenda:**
   - `agenda::raise` (`crates/fsw-core/src/career/agenda.rs`) only permits one agenda topic per meeting (`room.raised.is_some()`), runs deterministic `run_meeting`, and places a third-person narrator summary (`"The players leave fired up for the game."`) inside the lead's speech bubble.
3. **Meetings behave like a 1-on-1 chat with an extra sidebar:**
   - Sidebar `Actions` are disabled whenever `conv.room.is_some()` (`crates/fsw-core/src/talk/chat.rs`), so Club Meetings can't execute operational decisions (scouting, shortlisting, resting fatigued players) in place.
   - Calling a team meeting from `CommsPanel.tsx` starts a 1-on-1 `Kind::Team` chat (`room: None`) with only the captain instead of a full `Room`.
4. **Inconsistent wrap-up reports:**
   - Delegated meetings receive a structured `MeetingReport.tsx` card (*Chaired by · Present · On the agenda · What was gone through · Outcome · Effects · Follow-up*), while attended meetings close with a generic 1-line string (`"On 20 Nov manager held a club meeting with ...; nothing changed."`).

---

## Proposed 4-Phase Meeting Lifecycle

### Phase 1 — Calling / Booking the Meeting (Unified Entry + Purpose First)

- **Single unified entry point:** Calling a Team Meeting from `CommsPanel` or Portal V2 opens the exact same `Room` meeting as the Diary (pre-set to `"Now, with the people here"`).
- **Pre-selected 1–3 Item Agenda in `BookDialog`:**
  - Automatically propose context-aware agenda items based on current club state, toggleable before booking:
    - **Club Meeting:** e.g. `☑ Medical & Fitness (2 injured)` · `☑ Next Match Prep` · `☑ Recruitment (1 report ready)`
    - **Board Meeting:** e.g. `☑ Season Progress` · `☐ Facility Plans (1 waiting)` · `☐ Budget / Transfers`
    - **Team Meeting:** e.g. `☑ Rally for Derby` or `☑ Clear the Air (4 unhappy players)`
- **Smart Invite Presets:**
  - One-click attendee presets (`Core Staff`, `Medical & Fitness`, `Recruitment Team`, `Leadership Group`, `Full Squad`) instead of manually toggling 25 checkboxes.
  - Mark people who currently have open requests or grievances with a `!` indicator in the invite picker.

---

### Phase 2 — Opening the Door (Zero Dead Turn 1)

- **Room Snapshot Strip (Header):**
  - Displays **Room Atmosphere** (*Focused*, *Tense*, *Restless*), compact **Time / Patience** bar, and **Active Agenda Step** (`Item 1 of 3: Medical & Fitness`).
- **Specialist Auto-Briefing Opener:**
  - Skip the empty Turn 1 greeting; the relevant attendee opens Agenda Item 1 immediately with real save data:
    - *Club Meeting (Medical):* Head Physio reports current injuries & workload spikes (`"Davies is 9 days away, and Kelly's workload is spiking — I'd put him on light load tomorrow."`).
    - *Team Meeting (Clear the Air):* Captain opens honestly with the actual dressing-room mood and key grievances.
    - *Board Meeting (Progress):* Owner opens with league standing vs. target and financial status.
- **Visible Raised Hands (`✋`) from Turn 1:**
  - Any attendee flagged by `early::unheard` (open request, grievance, or disagreement) shows a **`✋ Wants a word`** badge in the attendee list right away. Clicking them gives them the floor immediately.

---

### Phase 3 — Running the Meeting (Agenda-Driven Floor + In-Room Decisions)

#### Target Layout Concept

```text
┌─────────────────────────────────────────────────────────────────────────┐
│ CLUB MEETING · Training Ground · 10:00–11:00   [Focused]  [Patience ▓▓░]│
│ Agenda: [✓ 1. Medical]  [● 2. Recruitment]  [○ 3. Tactics]  [○ AOB]     │
├──────────────────────────────────────────────┬──────────────────────────┤
│                                              │ IN THE ROOM (6)          │
│  [Chief Scout]                               │ ● Sam Reid  Chief Scout  │
│  "We watched K. Mensah twice — pace to burn  │   Ana Cole  Head Physio  │
│   and available on a free in June. Want me   │ ✋ J. Patel  Assistant    │
│   to get a deeper report or shortlist him?"  │   M. Doyle  Fitness      │
│                                              │   T. Brooks Analyst      │
│   ┌────────────────────────────────────────┐ │                          │
│   │ Quick Decisions from this point:       │ │ ──────────────────────── │
│   │ [+ Shortlist K. Mensah] [Send Scout]   │ │ DECISIONS SO FAR         │
│   │ [Pass — focus on CBs instead]          │ │ ✓ Kelly → Light training │
│   └────────────────────────────────────────┘ │ ✓ Rest day tomorrow      │
│                                              │                          │
│  [You] (to @Ana Cole)                        │ ──────────────────────── │
│  "Ana, if we rest Kelly, is he 100% for Sat?"│ [Next agenda item →]     │
│                                              │ [Wrap up meeting]        │
├──────────────────────────────────────────────┴──────────────────────────┤
│ Speaking to: [Whole room ▾]  [Tone: Calm ▾]  [Type or @mention... ] [➤] │
└─────────────────────────────────────────────────────────────────────────┘
```

#### Core Mechanics

1. **Inline Decision Cards:**
   - Concrete proposals raised during an agenda item (rest tired players, shortlist/scout a target, approve a facility upgrade, switch tomorrow's training) render a compact **Decision Card** beneath the message with 1-click approve/decline buttons — while also accepting natural-language approval (`"Yes, put Kelly on light load"`).
   - Approved decisions immediately update game state and appear in a **Decisions So Far** checklist in the sidebar.
2. **Smooth Agenda Progression (`Next item →` + `AOB`):**
   - Each agenda item runs 1–3 natural exchanges (follow-ups, pushback, decisions).
   - Clicking **`Next agenda item →`** (or saying `"Let's move on to recruitment"`) inserts a clean stage divider (`── Agenda 2: Recruitment ──`) and triggers the next specialist's briefing.
   - A final optional **`Any Other Business (AOB)`** step automatically prompts anyone with a raised hand (`✋`) before closing, preventing accidental "unheard" penalties.
3. **Compact Floor Control:**
   - Single composer bar: `[Speaking to: Whole room ▾] [Tone: Calm ▾] [MentionInput] [Send]`.
   - Clicking an attendee in the room list pins `[Speaking to: @Name ×]`; typing `"Name, ..."` or `"Skipper, ..."` routes cleanly once `[Tone:]` is passed as a structured field.
   - **Attendee cross-talk:** Allow a second attendee to react directly to the first speaker on tense topics (squad cliques, scout vs. DoF disagreement, senior pro backing the manager), with per-member verdict caps so each attendee's morale/trust/respect updates independently.
4. **Agenda-Aware Patience:**
   - Progressing through agenda items paces the room naturally; patience drains primarily when dragging out a single item, repeating yourself, ignoring raised hands, or antagonizing attendees.

---

### Phase 4 — Closing & Unified Meeting Minutes

- **In-character closing beat:** Lead/chair delivers a brief wrap-up reflecting the meeting's actual tone and outcome.
- **Unified Meeting Minutes Card** (reusing the `MeetingReport.tsx` structure for *both* attended and delegated meetings):
  - **Agenda Covered:** Completed vs. skipped items.
  - **Decisions & Actions Taken:** Concrete game-state changes executed in the room.
  - **Promises Logged:** Any commitments made with due dates.
  - **Room Mood / Standing:** Net morale, trust, respect, and board confidence deltas, plus standout notes (*"Davies felt unheard"*, *"Captain backed your message"*).
  - **1-line AI-distilled Memory:** Saved to attendees' memories (`memory::remember`) and `Diary > Past Meetings` so attendees recall concrete decisions in future talks.

---

## Distinct Identity per Meeting Type

| Meeting Type | Default Attendees | Agenda Items | Signature Feel |
| :--- | :--- | :--- | :--- |
| **Club / Staff Meeting** | Assistant, Coaches, Physio, Chief Scout, Analyst | Medical & Fatigue · Training Plan · Scouting & Targets · Next Opponent | **Operational hub** — specialist briefings with 1-click inline decisions that directly mutate training, scouting, and medical loads. |
| **Team Meeting** | Captain + Squad (or Leadership Group) | Rally / Praise / Demand · Clear the Air · Targets | **Dressing-room management** — visible squad mood & cliques, raised hands for unhappy players, players reacting to each other. |
| **Board Meeting** | Owner + Directors / DoF | Season Progress · Finances & Budget · Facilities · Expectations | **High-stakes pitch** — owner reacts to league table vs. target; negotiate budget, facilities, and patience with board confidence at stake. |
| **1-on-1 / Mediation** *(future)* | 1 person (or 2 players) | Single focused reason (auto-opened from request/issue) | **Personal drama** — direct and intimate without agenda overhead; optional 2-player mediation for mentoring or resolving dressing-room rifts. |

---

## Open Trade-off & Scope Questions to Confirm Before Building

> **Note:** Explicitly revisit and confirm these 3 decisions with the user before starting implementation of C2.

1. **Agenda Pacing (Manual vs. Auto-Advance):**
   - Should completing an agenda item automatically trigger the next specialist's briefing, or wait for the player to click **`Next agenda item →`** so they always have room to ask follow-up questions first? *(Current leaning: wait for `Next agenda item →` with a subtle highlight so interesting briefings don't feel rushed.)*
2. **Classic (AI Off) Parity:**
   - Confirm that every specialist briefing and inline Decision Card works deterministically with AI switched off (backed by `staff_report`, fatigue/injury lists, scouting opinions, facility plans, and board confidence), with AI only voicing the dialogue and handling free-text follow-ups.
3. **Incremental Rollout Order:**
   - Confirm whether to ship in 3 clean phases or all together:
     - **Step A (Foundations / Bug Fixes from C1):** Structured `user_tone` field, restore `room::address` & `aside` in AI-led mode, fix captain prompt & `Kind::Team` individual reactions, per-member caps, unify `TeamMeeting` entry points.
     - **Step B (Meeting Room UX):** `✋ Wants to speak` badges, multi-item agenda strip & `BookDialog` agenda picker, specialist auto-openers, and inline Decision Cards.
     - **Step C (Wrap-Up & Memory):** Unified post-meeting **Meeting Minutes** card (shared with `MeetingReport.tsx`) + background AI memory distillation.
