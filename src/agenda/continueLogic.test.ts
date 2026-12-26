import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_CONTINUE_PREFS,
  computeContinuePlan,
  computeWaitOptions,
  isPriorityEntry,
} from "./continueLogic";
import type { AgendaView, EntryView } from "./types";
import type { CareerHeader } from "../types";

function makeEntry(overrides: Partial<EntryView>): EntryView {
  return {
    id: 1,
    date: "2026-07-02",
    slot: "morning",
    kind: "training",
    invitees: [],
    urgent: false,
    routine: true,
    auto: false,
    status: "planned",
    outcome: null,
    alerted: false,
    club: null,
    fixture: null,
    reached: false,
    minute: 600,
    at: "training_ground",
    announced: false,
    conv: null,
    warned: false,
    report: null,
    title: "Morning training",
    place: "training_ground",
    invitee_names: [],
    topics: [],
    ...overrides,
  };
}

function makeView(overrides: Partial<AgendaView> = {}): AgendaView {
  return {
    active: true,
    now: {
      date: "2026-07-02",
      slot: "morning",
      place: "training_ground",
      day_over: false,
      minute: 8 * 60,
      away: null,
    },
    places: [
      {
        place: "training_ground",
        title: "Training ground",
        blurb: "Pitches",
        people: 2,
        minutes: 0,
        here_town: true,
        situational: false,
        active_event: null,
        status_hint: null,
      },
      {
        place: "office",
        title: "Club office",
        blurb: "Offices",
        people: 0,
        minutes: 20,
        here_town: true,
        situational: false,
        active_event: null,
        status_hint: "Opens at 08:30",
      },
    ],
    here: [],
    today: [],
    upcoming: [],
    recent: [],
    week: [],
    routines: [],
    kinds: [],
    visit_factor: 1,
    visits_fortnight: 0,
    visit_warning: null,
    crisis: null,
    words: [],
    clock: "08:00",
    town: "London",
    home_town: "London",
    coming_up: null,
    tonight: null,
    in_person: [],
    trip_home: null,
    ongoing: null,
    routine_cards: [],
    presets: [],
    start_place: null,
    start_default: "training_ground",
    start_places: [],
    scout_match_here: null,
    scouted_today: false,
    match_today: null,
    ...overrides,
  };
}

const baseHeader: Pick<CareerHeader, "date" | "match_today" | "out_of_work" | "next_fixture" | "seat"> = {
  date: "2026-07-02",
  match_today: false,
  out_of_work: false,
  next_fixture: {
    id: 1,
    date: "2026-07-04",
    home: 1,
    away: 2,
    home_name: "Chelsea",
    away_name: "Burnley",
    competition: "Friendly",
    knockout: false,
    round: 1,
    result: null,
  } as unknown as CareerHeader["next_fixture"],
  seat: { manager: true, director: false, owner: false, person: false } as unknown as CareerHeader["seat"],
};

test("Option A: isPriorityEntry separates routine auto-flow from personal hard stops", () => {
  const routineTraining = makeEntry({ kind: "training", routine: true, auto: false });
  const delegatedRoutineMeeting = makeEntry({ kind: "club_meeting", routine: true, auto: true });
  const personalPress = makeEntry({ kind: "press_conference", routine: true, auto: false });
  const manualBooking = makeEntry({ kind: "training", routine: false, auto: false });
  const urgentMeeting = makeEntry({ kind: "team_meeting", routine: true, auto: true, urgent: true });

  assert.equal(isPriorityEntry(routineTraining), false);
  assert.equal(isPriorityEntry(delegatedRoutineMeeting), false);
  assert.equal(isPriorityEntry(personalPress), true);
  assert.equal(isPriorityEntry(manualBooking), true);
  assert.equal(isPriorityEntry(urgentMeeting), true);
});

test("Option B: dynamic Continue label stops at personal Press Conf and counts auto-flow items", () => {
  const view = makeView({
    today: [
      makeEntry({ id: 1, kind: "training", routine: true, minute: 9 * 60, title: "Morning training" }),
      makeEntry({ id: 2, kind: "press_conference", routine: true, auto: false, minute: 10 * 60, title: "Press conference" }),
    ],
  });
  const plan = computeContinuePlan(view, baseHeader, DEFAULT_CONTINUE_PREFS);
  assert.equal(plan.label, "Press Conf");
  assert.equal(plan.badge, "10:00");
  assert.equal(plan.autoFlowCount, 1);
  assert.match(plan.tooltip, /Auto-handles 1 routine item/);
});

test("Option B: quiet afternoon pauses at Evening 18:00 when pauseAtEvening is enabled, else Next Day", () => {
  const view = makeView({
    now: { date: "2026-07-02", slot: "afternoon", place: "training_ground", day_over: false, minute: 14 * 60, away: null },
    today: [makeEntry({ id: 3, kind: "office", routine: true, minute: 15 * 60, title: "Office work" })],
  });

  const evePlan = computeContinuePlan(view, baseHeader, { autoFlowRoutines: true, pauseAtEvening: true });
  assert.equal(evePlan.label, "Evening");
  assert.equal(evePlan.badge, "18:00");
  assert.equal(evePlan.autoFlowCount, 1);

  const rollPlan = computeContinuePlan(view, baseHeader, { autoFlowRoutines: true, pauseAtEvening: false });
  assert.equal(rollPlan.label, "Next Day");
  assert.equal(rollPlan.badge, "Fri");
});

test("Option B: once Evening (18:00) is reached, primary CTA clearly shows Next Day", () => {
  const view = makeView({
    now: { date: "2026-07-02", slot: "evening", place: "training_ground", day_over: false, minute: 18 * 60, away: null },
  });
  const plan = computeContinuePlan(view, baseHeader, DEFAULT_CONTINUE_PREFS);
  assert.equal(plan.label, "Next Day");
  assert.equal(plan.badge, "Fri");
});

test("computeWaitOptions restores +10m, +30m, +1h, Until next, and venue-opening hint", () => {
  const view = makeView({
    today: [makeEntry({ id: 10, kind: "press_conference", routine: false, minute: 10 * 60, title: "Press conference" })],
  });
  const ctx = computeWaitOptions(view);
  assert.deepEqual(
    ctx.options.map((o) => o.label),
    ["+10m", "+30m", "+1h", "Until 10:00"],
  );
  assert.equal(ctx.options[3].minutes, null);
  assert.equal(ctx.hint, "Club office: Opens at 08:30");

  const overView = makeView({
    now: { date: "2026-07-02", slot: "evening", place: "home", day_over: true, minute: 23 * 60, away: null },
  });
  const overCtx = computeWaitOptions(overView);
  assert.equal(overCtx.options.every((o) => o.disabled), true);
  assert.equal(overCtx.options.length, 3);
});

test("Option A CTA kicker clearly separates forward targets from live meetings", () => {
  const eveView = makeView({
    now: { date: "2026-07-02", slot: "morning", place: "press_room", day_over: false, minute: 10 * 60 + 45, away: null },
  });
  const evePlan = computeContinuePlan(eveView, baseHeader, DEFAULT_CONTINUE_PREFS);
  assert.equal(evePlan.kicker, "Continue to");
  assert.equal(evePlan.label, "Evening");
  assert.equal(evePlan.badge, "18:00");

  const liveView = makeView({
    ongoing: {
      entry: 7,
      title: "Team meeting",
      place: "office",
      started: "14:00",
      ends: "14:45",
      conv: 12,
      press: false,
      people: ["Squad"],
      chair: "Assistant",
      auto: false,
    },
  });
  const livePlan = computeContinuePlan(liveView, baseHeader, DEFAULT_CONTINUE_PREFS);
  assert.equal(livePlan.kicker, "Live now");
  assert.equal(livePlan.label, "Rejoin Meeting");
});
