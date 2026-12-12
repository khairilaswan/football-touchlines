import type { DailyBlocks, DayPlan, Session, TeamIntensity, TrainingRules } from "../types";
import type { Attendance, Cadence, Preset, Routine, RoutineCard, RoutineCategory } from "./types";
import { clockOf } from "./types";

export const DEFAULT_DAILY_BLOCKS: DailyBlocks = {
  morning_start: 9 * 60,
  morning_end: 12 * 60,
  break_start: 12 * 60,
  break_end: 14 * 60,
  afternoon_start: 14 * 60,
  afternoon_end: 17 * 60,
  extra_start: 18 * 60,
  extra_end: 20 * 60,
  extra_enabled: false,
};

export const DEFAULT_TRAINING_RULES: Required<TrainingRules> = {
  recover_after_match: true,
  ease_before_match: true,
  rest_below: 70,
  microcycle_auto: true,
  non_starter_topup: true,
  auto_rest_day: true,
  auto_trim_congested: true,
};

export const CADENCE_OPTIONS: Record<Cadence["every"], { label: string; tip: string; hasWeekday?: boolean }> = {
  weekly: { label: "Every week", tip: "On the same day each week", hasWeekday: true },
  weekly_if_quiet: { label: "Weekly if quiet", tip: "Only runs if no squad meeting has happened in the last 7 days", hasWeekday: true },
  fortnightly: { label: "Every 2 weeks", tip: "On the same day every other week", hasWeekday: true },
  twice_monthly: { label: "Twice a month", tip: "Runs around the 1st and 15th of each month" },
  monthly: { label: "Monthly", tip: "First free weekday of each month" },
  pre_match: { label: "-1MD (Pre-match)", tip: "The day before each fixture; switches to the away ground on overnight trips" },
  match_prep: { label: "-2/-1MD (Game plan)", tip: "Two days before each match, sliding to -1MD in tight turnarounds" },
  post_match: { label: "+1MD (Post-match)", tip: "The morning after each match" },
  post_match_review: { label: "+1MD (Video review)", tip: "Day after each match; merges into prep during congested weeks" },
  match_day: { label: "Match day", tip: "Short broadcast interview on matchdays" },
  milestones: { label: "Milestones", tip: "Season launch, new appointment, marquee signings, deadline day, season finale" },
};

export const ATTENDANCE_OPTIONS: [Attendance, string, string][] = [
  ["always", "Always attend", "You handle every media duty yourself"],
  ["big_games", "Big games & crises", "You take derbies, cups, TV clashes & milestones; your assistant handles routine games"],
  ["delegate", "Delegate to assistant", "Your assistant handles media by default (high-stakes milestones still notify you)"],
];

export interface RoutineSectionInfo {
  id: RoutineCategory;
  title: string;
  subtitle: string;
  note?: string;
}

export const ROUTINE_SECTIONS: RoutineSectionInfo[] = [
  {
    id: "press",
    title: "Press Conferences & Media",
    subtitle: "Season milestones, -1MD pre-match pressers (moving to away ground on overnight trips), matchday tunnel hits, and post-match media.",
    note: "Post-match press conferences follow your Pre-match Press attendance policy automatically after every full-time whistle.",
  },
  {
    id: "staff",
    title: "Staff Meetings",
    subtitle: "Weekly check-ins, -1MD selection & medical briefing, +1MD debrief, recruitment (monthly/twice-monthly, auto-weekly in windows), and academy pathway.",
  },
  {
    id: "squad",
    title: "Squad Meetings",
    subtitle: "Weekly fallback (if quiet for 7 days), -2/-1MD opponent scouting & game plan, +1MD video review, and senior leadership check-in.",
    note: "Matchday dressing-room talks (pre-match, half-time, and post-match) are anchored directly into the live matchday flow.",
  },
  {
    id: "board",
    title: "Boardroom",
    subtitle: "Monthly review covering league progress, finances, facilities, and upcoming transfer window strategy.",
  },
  {
    id: "training",
    title: "Training Ground Visits",
    subtitle: "Pitch-side presence across the club's daily blocks (09:00–12:00 Morning, 12:00–14:00 Free & easy, 14:00–17:00 Afternoon, optional 18:00–20:00 Extra).",
  },
];

export function inferCategory(card: RoutineCard): RoutineCategory {
  if (card.category) return card.category;
  const k = card.routine.kind;
  if (k === "press_conference" || k === "media_spot") return "press";
  if (k === "club_meeting") return "staff";
  if (k === "team_meeting") return "squad";
  if (k === "board_meeting") return "board";
  return "training";
}

export function groupRoutineCards(cards: RoutineCard[]): { section: RoutineSectionInfo; cards: RoutineCard[] }[] {
  return ROUTINE_SECTIONS.map((section) => ({
    section,
    cards: cards.filter((c) => inferCategory(c) === section.id),
  })).filter((g) => g.cards.length > 0);
}

export function formatBlockRange(start: number, end: number): string {
  return `${clockOf(start)}–${clockOf(end)}`;
}

export function validateDailyBlocks(b: DailyBlocks): string | null {
  if (b.morning_start < 6 * 60 || b.extra_end > 22 * 60) {
    return "Training hours must fall between 06:00 and 22:00.";
  }
  if (b.morning_start >= b.morning_end) return "Morning end must be after morning start.";
  if (b.morning_end > b.break_start || b.break_start >= b.break_end) return "Midday free & easy block must sit between morning and afternoon.";
  if (b.break_end > b.afternoon_start || b.afternoon_start >= b.afternoon_end) return "Afternoon session must start after midday break.";
  if (b.afternoon_end > b.extra_start || b.extra_start >= b.extra_end) return "Extra evening block must follow the afternoon session.";
  return null;
}

export function cadenceSummaryText(c: Cadence, autoTrim?: boolean, windowBoost?: boolean, windowOpen?: boolean): string {
  const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
  let base: string;
  switch (c.every) {
    case "weekly":
      base = `Every ${DAYS[c.weekday] ?? "Mon"}`;
      break;
    case "weekly_if_quiet":
      base = `${DAYS[c.weekday] ?? "Thu"} if quiet for 7 days`;
      break;
    case "fortnightly":
      base = `Every 2nd ${DAYS[c.weekday] ?? "Tue"}`;
      break;
    case "twice_monthly":
      base = "Twice a month (1st & 15th)";
      break;
    case "monthly":
      base = "Monthly";
      break;
    case "pre_match":
      base = "-1MD (day before each match)";
      break;
    case "match_prep":
      base = "-2/-1MD (before each match)";
      break;
    case "post_match":
      base = "+1MD (morning after match)";
      break;
    case "post_match_review":
      base = "+1MD (post-match review)";
      break;
    case "match_day":
      base = "On match days";
      break;
    case "milestones":
      base = "Season & signing milestones";
      break;
  }
  const notes: string[] = [];
  if (windowBoost && windowOpen) notes.push("Boosted to weekly (window open)");
  else if (windowBoost) notes.push("Auto-weekly in transfer windows");
  if (autoTrim) notes.push("Auto-trimmed in 2+ match weeks");
  return notes.length > 0 ? `${base} · ${notes.join(" · ")}` : base;
}

function addDaysIso(iso: string, delta: number): string {
  const [y, m, d] = iso.split("-").map(Number);
  const dt = new Date(Date.UTC(y, m - 1, d + delta));
  return `${dt.getUTCFullYear()}-${String(dt.getUTCMonth() + 1).padStart(2, "0")}-${String(dt.getUTCDate()).padStart(2, "0")}`;
}

function mondayFirstWeekday(iso: string): number {
  const [y, m, d] = iso.split("-").map(Number);
  const utcDay = new Date(Date.UTC(y, m - 1, d)).getUTCDay(); // 0=Sun..6=Sat
  return (utcDay + 6) % 7; // 0=Mon..6=Sun
}

const INTENSITY_MULT: Record<TeamIntensity, number> = {
  light: 0.75,
  normal: 1.0,
  hard: 1.2,
};

/**
 * Pure TypeScript mirror of `fsw_core::career::training::day_plan` across a 14-day window.
 * Used for deterministic unit testing and interactive browser preview.
 */
export function computeMicrocycleDays(params: {
  startDate: string;
  daysCount?: number;
  matches: Record<string, string>; // iso date -> opponent short name
  schedule: Session[][];
  intensity: TeamIntensity;
  rules: TrainingRules;
  dailyBlocks: DailyBlocks;
  sessionLoads: Record<Session, number>;
}): DayPlan[] {
  const { startDate, daysCount = 14, matches, schedule, intensity, rules, dailyBlocks, sessionLoads } = params;
  const r: Required<TrainingRules> = { ...DEFAULT_TRAINING_RULES, ...rules };
  const mult = INTENSITY_MULT[intensity];
  const loadOf = (s: Session) => sessionLoads[s] ?? 0;

  const out: DayPlan[] = [];
  for (let offset = 0; offset < daysCount; offset++) {
    const date = addDaysIso(startDate, offset);
    const wd = mondayFirstWeekday(date);
    const base = schedule[wd] ?? ["rest", "rest", "rest"];
    const sessions: Session[] = [base[0] ?? "rest", base[1] ?? "rest", base[2] ?? "rest"];
    const changed: [number, string][] = [];

    const oppToday = matches[date] ?? null;
    const tomorrow = Boolean(matches[addDaysIso(date, 1)]);
    const inTwo = Boolean(matches[addDaysIso(date, 2)]);
    const after = Boolean(matches[addDaysIso(date, -1)]);
    const twoAfter = Boolean(matches[addDaysIso(date, -2)]);
    const nextWithin3 = [1, 2, 3].some((d) => Boolean(matches[addDaysIso(date, d)]));
    const matches7d = [-3, -2, -1, 0, 1, 2, 3].filter((d) => Boolean(matches[addDaysIso(date, d)])).length;
    const congested = matches7d >= 2;

    const mdTag = oppToday
      ? "MD"
      : tomorrow
        ? "-1MD"
        : after
          ? "+1MD"
          : inTwo
            ? "-2MD"
            : twoAfter && !nextWithin3
              ? "+2MD"
              : null;

    if (!dailyBlocks.extra_enabled && sessions[2] !== "rest") {
      sessions[2] = "rest";
      changed.push([2, "Optional extra block off"]);
    }

    let restDay = false;
    let nonStarterTopup = false;

    if (oppToday) {
      for (let i = 0; i < 3; i++) {
        if (loadOf(sessions[i]) > 1.0) {
          sessions[i] = "rest";
          changed.push([i, "Match day"]);
        }
      }
    } else if (r.microcycle_auto && twoAfter && !nextWithin3 && !after && r.auto_rest_day) {
      restDay = true;
      for (let i = 0; i < 3; i++) {
        if (sessions[i] !== "rest") {
          sessions[i] = "rest";
          changed.push([i, "Squad rest day (+2MD)"]);
        }
      }
    } else {
      if (after) {
        nonStarterTopup = r.microcycle_auto && r.non_starter_topup;
        if (r.microcycle_auto && r.recover_after_match) {
          if (sessions[0] !== "recovery" && sessions[0] !== "rest") {
            sessions[0] = "recovery";
            changed.push([0, "Starters recover (+1MD)"]);
          }
          if (loadOf(sessions[1]) > 1.6) {
            sessions[1] = "game_reading";
            changed.push([1, "Post-match video & light work (+1MD)"]);
          }
        }
      }
      if (tomorrow && r.ease_before_match) {
        for (let i = 0; i < 3; i++) {
          if (loadOf(sessions[i]) > 2.0) {
            sessions[i] = "shape";
            changed.push([i, "Matchday -1 sharpness"]);
          }
        }
        if (r.microcycle_auto && loadOf(sessions[1]) > 1.5) {
          sessions[1] = "set_pieces";
          changed.push([1, "Pre-match set pieces (-1MD)"]);
        }
      } else if (r.microcycle_auto && inTwo && !after) {
        if (!sessions.includes("opponent_review") && sessions[1] !== "rest") {
          sessions[1] = "opponent_review";
          changed.push([1, "Opponent scouting & prep (-2MD)"]);
        }
      }
      if (r.microcycle_auto && congested && r.auto_trim_congested && !tomorrow && !after && loadOf(sessions[1]) >= 2.2) {
        sessions[1] = "recovery";
        changed.push([1, "Auto-trimmed (congested week)"]);
      }
    }

    const load = Number((sessions.reduce((acc, s) => acc + loadOf(s), 0) * mult).toFixed(2));
    out.push({
      date,
      sessions,
      changed,
      match_today: oppToday,
      after_match: after && r.recover_after_match,
      load,
      md_tag: mdTag,
      non_starter_topup: nonStarterTopup,
      rest_day: restDay,
      congested,
    });
  }
  return out;
}

export const SESSION_LOAD_MAP: Record<Session, number> = {
  rest: 0.0,
  recovery: 0.2,
  endurance: 3.0,
  power: 2.5,
  speed: 2.8,
  ball_mastery: 2.0,
  finishing: 2.0,
  defending: 2.0,
  attacking_play: 2.0,
  shape: 1.4,
  game_reading: 0.6,
  set_pieces: 1.0,
  match_practice: 3.0,
  opponent_review: 0.4,
  team_bonding: 0.5,
  attacking_shape: 1.6,
  defensive_shape: 1.4,
  pressing_drills: 2.4,
  build_up_play: 1.5,
  transitions: 2.2,
};

/** Default manager routine cards for browser preview & deterministic unit testing. */
export function buildManagerRoutineCards(windowOpen = true, congested = false): RoutineCard[] {
  const cards: RoutineCard[] = [
    {
      category: "press",
      routine: { key: "press_milestones", kind: "press_conference", cadence: { every: "milestones" }, slot: "afternoon", on: true, auto: false, topic: "face_press", attendance: "always", auto_trim: false, window_boost: false },
      title: "Season & milestone press conferences",
      place: "press_room",
      meeting: true,
      blurb: "Start of season, new appointment, marquee signing unveilings, deadline day, and end-of-season media.",
      topics: [["face_press", "Face the press", "Set the club narrative with reporters"]],
      chair: "Assistant manager",
      next: ["Mon 16 Mar, 14:00 (Transfer deadline preview)"],
      summary: "Scheduled automatically around key season & signing milestones.",
      allowed_cadences: ["milestones"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "press",
      routine: { key: "press_prematch", kind: "press_conference", cadence: { every: "pre_match" }, slot: "afternoon", on: true, auto: true, topic: "face_press", attendance: "always", auto_trim: false, window_boost: false },
      title: "Pre-match press conference (-1MD)",
      place: "press_room",
      meeting: true,
      blurb: "The day before each fixture; moves to the away ground automatically for overnight trips. Also sets your post-match press attendance policy.",
      topics: [["face_press", "Face the press", "Preview the fixture and team news"]],
      chair: "Assistant manager",
      next: ["Sat 14 Mar, 14:00", "Tue 17 Mar, 14:00 (Away stadium)"],
      summary: "The day before each match (-1MD), afternoon. You attend every presser.",
      allowed_cadences: ["pre_match"],
      supports_attendance: true,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "press",
      routine: { key: "press_tunnel", kind: "media_spot", cadence: { every: "match_day" }, slot: "afternoon", on: true, auto: true, topic: "tunnel_word", attendance: "big_games", auto_trim: false, window_boost: false },
      title: "Matchday tunnel interview",
      place: "stadium",
      meeting: true,
      blurb: "Quick 1–2 question pitchside broadcast hit before kick-off on TV, derby, and knockout fixtures.",
      topics: [["tunnel_word", "Tunnel interview", "Short broadcast word before kick-off"]],
      chair: "Assistant manager",
      next: ["Sun 15 Mar, 15:45 (vs Merseyside Reds)"],
      summary: "On match days. You take big games & TV clashes; assistant takes routine ties.",
      allowed_cadences: ["match_day"],
      supports_attendance: true,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "staff",
      routine: { key: "staff_weekly", kind: "club_meeting", cadence: { every: "weekly", weekday: 0 }, slot: "morning", on: true, auto: true, topic: "training_review", attendance: "always", auto_trim: true, window_boost: false },
      title: "Weekly staff meeting",
      place: "office",
      meeting: true,
      blurb: "Monday check-in with coaches, analysts, and medical leads on workload, injuries, and weekly objectives.",
      topics: [
        ["training_review", "Training & workload", "Review training plans and fatigue"],
        ["medical", "Medical room update", "Check knocks, rehabs and jadedness"],
        ["recruitment", "Scouting check-in", "Touch base on targets"],
      ],
      chair: "Assistant manager",
      next: ["Mon 16 Mar, 10:00", "Mon 23 Mar, 10:00"],
      summary: "Every Monday morning. Auto-trimmed in 2+ match weeks.",
      allowed_cadences: ["weekly", "fortnightly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
      trimmed_note: congested ? "Auto-trimmed this week (2+ fixtures)" : null,
    },
    {
      category: "staff",
      routine: { key: "staff_prematch", kind: "club_meeting", cadence: { every: "pre_match" }, slot: "morning", on: true, auto: true, topic: "match_prep_brief", attendance: "always", auto_trim: false, window_boost: false },
      title: "Pre-match staff briefing (-1MD)",
      place: "office",
      meeting: true,
      blurb: "Selection, late fitness checks, jadedness flags, and set-piece routines the morning before matchday.",
      topics: [
        ["match_prep_brief", "Pre-match briefing", "Final XI, fitness & set-piece check"],
        ["medical", "Fitness check", "Late injury & condition calls"],
      ],
      chair: "Assistant manager",
      next: ["Sat 14 Mar, 09:30", "Tue 17 Mar, 09:30"],
      summary: "Morning of -1MD before every fixture.",
      allowed_cadences: ["pre_match"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "staff",
      routine: { key: "staff_postmatch", kind: "club_meeting", cadence: { every: "post_match" }, slot: "morning", on: true, auto: true, topic: "match_debrief", attendance: "always", auto_trim: false, window_boost: false },
      title: "Post-match staff debrief (+1MD)",
      place: "office",
      meeting: true,
      blurb: "Morning-after medical knocks, starter recovery plans, and non-starter sharpness top-up groups.",
      topics: [
        ["match_debrief", "Post-match debrief", "Recovery & non-starter top-up split"],
        ["medical", "Injury assessment", "Assess knocks from yesterday"],
      ],
      chair: "Assistant manager",
      next: ["Mon 16 Mar, 09:30", "Thu 19 Mar, 09:30"],
      summary: "Morning of +1MD after every fixture.",
      allowed_cadences: ["post_match"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "staff",
      routine: { key: "staff_recruitment", kind: "club_meeting", cadence: { every: "twice_monthly" }, slot: "afternoon", on: true, auto: true, topic: "recruitment", attendance: "always", auto_trim: true, window_boost: true },
      title: "Recruitment & scouting meeting",
      place: "office",
      meeting: true,
      blurb: "Shortlists, scout reports, and contract expiries. Set monthly or twice a month; auto-boosts to weekly while a transfer window is open.",
      topics: [["recruitment", "Recruitment review", "Targets, bids & contract renewals"]],
      chair: "Director of Football",
      next: windowOpen ? ["Tue 17 Mar, 14:00 (Window boost)", "Tue 24 Mar, 14:00"] : ["Wed 01 Apr, 14:00", "Wed 15 Apr, 14:00"],
      summary: windowOpen ? "Twice a month (boosted to weekly while transfer window is open)." : "Twice a month, afternoon.",
      allowed_cadences: ["monthly", "twice_monthly", "weekly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: true,
      window_boost_active: windowOpen,
    },
    {
      category: "staff",
      routine: { key: "staff_youth", kind: "club_meeting", cadence: { every: "monthly" }, slot: "afternoon", on: true, auto: true, topic: "youth_pathway", attendance: "always", auto_trim: true, window_boost: false },
      title: "Academy & youth pathway review",
      place: "academy",
      meeting: true,
      blurb: "Monthly review with the Head of Youth Development on U21/U18 standouts, call-ups, and loan plans.",
      topics: [["youth_pathway", "Youth pathway", "Promotions, loans & academy standouts"]],
      chair: "Head of Youth Development",
      next: ["Wed 01 Apr, 14:00"],
      summary: "Monthly, afternoon at the Youth Academy.",
      allowed_cadences: ["monthly", "twice_monthly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
    },
    {
      category: "squad",
      routine: { key: "squad_weekly", kind: "team_meeting", cadence: { every: "weekly_if_quiet", weekday: 3 }, slot: "morning", on: true, auto: true, topic: "rally", attendance: "always", auto_trim: true, window_boost: false },
      title: "Weekly squad check-in",
      place: "training_ground",
      meeting: true,
      blurb: "Fallback dressing-room check-in that only books if no squad meeting has happened in the last 7 days (e.g., international breaks).",
      topics: [
        ["rally", "Rally the squad", "Keep spirits and focus sharp"],
        ["praise_effort", "Praise training effort", "Reward high standards"],
        ["demand_more", "Demand higher standards", "Push intensity up"],
        ["clear_the_air", "Clear the air", "Address squad concerns"],
      ],
      chair: "Assistant manager",
      next: ["Skipped this week (game plan & review already scheduled)"],
      summary: "Thursday morning only if no squad meeting occurred in 7 days. Auto-trimmed in busy weeks.",
      allowed_cadences: ["weekly_if_quiet", "weekly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
    },
    {
      category: "squad",
      routine: { key: "squad_gameplan", kind: "team_meeting", cadence: { every: "match_prep" }, slot: "afternoon", on: true, auto: true, topic: "game_plan", attendance: "always", auto_trim: false, window_boost: false },
      title: "Opponent scouting & game plan (-2/-1MD)",
      place: "training_ground",
      meeting: true,
      blurb: "Walks the squad through the opponent's threats, pressing triggers, and tactical plan two days before matchday (slides to -1MD if tight).",
      topics: [["game_plan", "Opponent game plan", "Tactical walkthrough & set-piece duties"]],
      chair: "Assistant manager",
      next: ["Fri 13 Mar, 14:00", "Tue 17 Mar, 14:00 (-1MD)"],
      summary: "Two days before each match (-2MD), sliding to -1MD in tight turnarounds.",
      allowed_cadences: ["match_prep", "pre_match"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "squad",
      routine: { key: "squad_review", kind: "team_meeting", cadence: { every: "post_match_review" }, slot: "afternoon", on: true, auto: true, topic: "match_review", attendance: "always", auto_trim: true, window_boost: false },
      title: "Post-match video review (+1MD)",
      place: "training_ground",
      meeting: true,
      blurb: "Clip review the day after a match; automatically merges into the next game-plan meeting during congested 2-match weeks.",
      topics: [["match_review", "Post-match review", "Analyse clips and lock in lessons"]],
      chair: "Assistant manager",
      next: ["Mon 16 Mar, 14:00"],
      summary: "Afternoon of +1MD. Auto-merges into prep during congested weeks.",
      allowed_cadences: ["post_match_review"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
      trimmed_note: congested ? "Merged into next opponent prep (congested week)" : null,
    },
    {
      category: "squad",
      routine: { key: "squad_leadership", kind: "team_meeting", cadence: { every: "fortnightly", weekday: 2 }, slot: "afternoon", on: true, auto: false, topic: "leadership_check", attendance: "always", auto_trim: true, window_boost: false },
      title: "Leadership group check-in",
      place: "office",
      meeting: true,
      blurb: "Low-risk pulse check with the club captain and senior dressing-room leaders on squad mood and emerging issues.",
      topics: [["leadership_check", "Leadership pulse check", "Private huddle with senior leaders"]],
      chair: "Club captain",
      next: ["Wed 18 Mar, 15:00", "Wed 01 Apr, 15:00"],
      summary: "Every second Wednesday afternoon. Auto-trimmed in congested weeks.",
      allowed_cadences: ["fortnightly", "monthly", "weekly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
    },
    {
      category: "board",
      routine: { key: "board_monthly", kind: "board_meeting", cadence: { every: "monthly" }, slot: "afternoon", on: true, auto: false, topic: "progress", attendance: "always", auto_trim: false, window_boost: false },
      title: "Monthly board meeting",
      place: "boardroom",
      meeting: true,
      blurb: "Monthly review with the chairman and directors on table progress, finances, facilities, and transfer window strategy.",
      topics: [
        ["progress", "Progress & table review", "Assess form against board targets"],
        ["window_strategy", "Transfer window strategy", "Align budgets & priority positions"],
        ["ask_funds", "Budget & wage review", "Discuss extra backing"],
        ["facilities", "Facilities & training ground", "Long-term infrastructure upgrades"],
      ],
      chair: "Board",
      next: ["Wed 01 Apr, 14:00"],
      summary: "First free weekday of each month, afternoon.",
      allowed_cadences: ["monthly"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "training",
      routine: { key: "training_watch", kind: "training", cadence: { every: "weekly", weekday: 1 }, slot: "morning", on: true, auto: false, topic: null, attendance: "always", auto_trim: true, window_boost: false },
      title: "Morning training ground presence",
      place: "training_ground",
      meeting: false,
      blurb: "Lead training pitch-side during the morning block (09:00–12:00); lifts sharpness and lets you catch players face-to-face.",
      topics: [],
      chair: null,
      next: ["Tue 17 Mar, 09:00", "Tue 24 Mar, 09:00"],
      summary: "Every Tuesday morning at the Training Ground.",
      allowed_cadences: ["weekly", "fortnightly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
    },
  ];
  return cards;
}

export function applyPresetToCards(cards: RoutineCard[], preset: Preset, windowOpen = true): RoutineCard[] {
  return cards.map((card) => {
    const r = { ...card.routine };
    const key = r.key ?? r.kind;
    if (preset === "off") {
      r.on = false;
    } else if (preset === "recommended") {
      r.on = true;
      r.auto = key !== "board_monthly" && key !== "press_milestones" && key !== "squad_leadership" && key !== "training_watch";
      r.attendance = key === "press_tunnel" ? "big_games" : "always";
      r.auto_trim = card.supports_auto_trim ?? false;
      r.window_boost = card.supports_window_boost ?? false;
    } else if (preset === "hands_on") {
      r.on = true;
      r.auto = false;
      r.attendance = "always";
      r.auto_trim = false;
      r.window_boost = card.supports_window_boost ?? false;
    } else if (preset === "light") {
      const essential = ["press_milestones", "press_prematch", "staff_prematch", "staff_recruitment", "squad_gameplan", "board_monthly"];
      r.on = essential.includes(key);
      r.auto = true;
      r.attendance = key === "press_prematch" ? "big_games" : "delegate";
      r.auto_trim = card.supports_auto_trim ?? false;
      r.window_boost = card.supports_window_boost ?? false;
    }
    return rebuildCardSummary({ ...card, routine: r }, windowOpen);
  });
}

export function rebuildCardSummary(card: RoutineCard, windowOpen = true): RoutineCard {
  const r = card.routine;
  const base = cadenceSummaryText(r.cadence, r.auto_trim, r.window_boost, windowOpen);
  let att = "";
  if (card.supports_attendance && r.attendance) {
    if (r.attendance === "always") att = " · You attend all";
    else if (r.attendance === "big_games") att = " · You take big games; assistant handles routine";
    else att = " · Delegated to assistant";
  }
  return {
    ...card,
    window_boost_active: Boolean(r.window_boost && windowOpen),
    summary: r.on ? `${base}${att}.` : "Off — future sessions removed from your diary.",
  };
}

export function patchRoutineCard(cards: RoutineCard[], updated: Routine, windowOpen = true): RoutineCard[] {
  return cards.map((c) => {
    const matches = updated.key ? c.routine.key === updated.key : c.routine.kind === updated.kind;
    if (!matches) return c;
    return rebuildCardSummary({ ...c, routine: { ...c.routine, ...updated } }, windowOpen);
  });
}
