import assert from "node:assert/strict";
import test from "node:test";
import {
  didDateAdvance,
  placeNavLabel,
  shouldShowProcessingOverlay,
  willStepRollDay,
} from "./continueFlow";
import { DEFAULT_CONTINUE_PREFS } from "../../agenda/continueLogic";
import type { AgendaView, EntryView } from "../../agenda/types";
import type { CareerHeader } from "../../types";

function makeEntry(overrides: Partial<EntryView> = {}): EntryView {
  return {
    id: 1,
    date: "2026-07-21",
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
    minute: 9 * 60,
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

function makeAgenda(overrides: Partial<AgendaView> = {}): AgendaView {
  return {
    active: true,
    now: {
      date: "2026-07-21",
      slot: "morning",
      place: "training_ground",
      day_over: false,
      minute: 8 * 60,
      away: null,
    },
    places: [],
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
  date: "2026-07-21",
  match_today: false,
  out_of_work: false,
  next_fixture: {
    id: 1,
    date: "2026-07-25",
    home: 1,
    away: 2,
    home_name: "Atletico Mineiro",
    away_name: "Chelsea",
    competition: "Friendly",
    knockout: false,
    round: 1,
    result: null,
  } as unknown as CareerHeader["next_fixture"],
  seat: { manager: true, director: false, owner: false, person: false } as unknown as CareerHeader["seat"],
};

test("intra-day smart continue (Morning -> Evening 18:00 or Press Conf) does NOT roll day", () => {
  const morningQuiet = makeAgenda({
    today: [makeEntry({ id: 1, kind: "club_meeting", routine: true, auto: true, minute: 9 * 60 })],
  });
  assert.equal(
    willStepRollDay({ mode: "smart", header: baseHeader, agendaView: morningQuiet, prefs: DEFAULT_CONTINUE_PREFS }),
    false,
  );

  const morningWithPresser = makeAgenda({
    today: [makeEntry({ id: 2, kind: "press_conference", routine: true, auto: false, minute: 10 * 60 })],
  });
  assert.equal(
    willStepRollDay({ mode: "smart", header: baseHeader, agendaView: morningWithPresser, prefs: DEFAULT_CONTINUE_PREFS }),
    false,
  );

  assert.equal(
    willStepRollDay({ mode: "evening", header: baseHeader, agendaView: morningQuiet, prefs: DEFAULT_CONTINUE_PREFS }),
    false,
  );
});

test("evening or explicit next_day/matchday roll DOES roll day", () => {
  const eveningAgenda = makeAgenda({
    now: { date: "2026-07-21", slot: "evening", place: "training_ground", day_over: false, minute: 18 * 60, away: null },
  });
  assert.equal(
    willStepRollDay({ mode: "smart", header: baseHeader, agendaView: eveningAgenda, prefs: DEFAULT_CONTINUE_PREFS }),
    true,
  );

  // pauseAtEvening disabled skips straight to next day even in the morning
  const morningQuiet = makeAgenda();
  assert.equal(
    willStepRollDay({
      mode: "smart",
      header: baseHeader,
      agendaView: morningQuiet,
      prefs: { autoFlowRoutines: true, pauseAtEvening: false },
    }),
    true,
  );

  // Explicit next_day / matchday modes roll when today is not matchday
  assert.equal(
    willStepRollDay({ mode: "next_day", header: baseHeader, agendaView: morningQuiet, prefs: DEFAULT_CONTINUE_PREFS }),
    true,
  );
  assert.equal(
    willStepRollDay({ mode: "matchday", header: baseHeader, agendaView: morningQuiet, prefs: DEFAULT_CONTINUE_PREFS }),
    true,
  );

  // Tomorrow is matchday -> evening smart continue rolls to tomorrow's matchday
  const matchTomorrowHeader = {
    ...baseHeader,
    next_fixture: { ...baseHeader.next_fixture!, date: "2026-07-22" } as CareerHeader["next_fixture"],
  };
  assert.equal(
    willStepRollDay({ mode: "smart", header: matchTomorrowHeader, agendaView: eveningAgenda, prefs: DEFAULT_CONTINUE_PREFS }),
    true,
  );
});

test("matchday today or ongoing meeting or trip home stays intra-day", () => {
  const matchTodayHeader = { ...baseHeader, match_today: true };
  assert.equal(
    willStepRollDay({ mode: "smart", header: matchTodayHeader, agendaView: makeAgenda(), prefs: DEFAULT_CONTINUE_PREFS }),
    false,
  );
  assert.equal(
    willStepRollDay({ mode: "matchday", header: matchTodayHeader, agendaView: makeAgenda(), prefs: DEFAULT_CONTINUE_PREFS }),
    false,
  );

  const ongoingAgenda = makeAgenda({
    ongoing: {
      entry: 7,
      title: "Team meeting",
      place: "office",
      started: "10:00",
      ends: "11:00",
      conv: 1,
      press: false,
      people: [],
      chair: null,
      auto: false,
    },
  });
  assert.equal(
    willStepRollDay({ mode: "smart", header: baseHeader, agendaView: ongoingAgenda, prefs: DEFAULT_CONTINUE_PREFS }),
    false,
  );

  const tripHomeAgenda = makeAgenda({
    now: { date: "2026-07-21", slot: "evening", place: "hotel", day_over: false, minute: 19 * 60, away: { town: "Manchester", club: 5 } },
    trip_home: { leave: "19:00", minutes: 90, from: "Manchester" },
  });
  assert.equal(
    willStepRollDay({ mode: "smart", header: baseHeader, agendaView: tripHomeAgenda, prefs: DEFAULT_CONTINUE_PREFS }),
    false,
  );
});

test("shouldShowProcessingOverlay only mounts for day-rolling advances", () => {
  assert.equal(shouldShowProcessingOverlay({ isAdvancing: true, fastMatchday: false, rollsDay: true }), true);
  assert.equal(shouldShowProcessingOverlay({ isAdvancing: true, fastMatchday: false, rollsDay: false }), false);
  assert.equal(shouldShowProcessingOverlay({ isAdvancing: true, fastMatchday: true, rollsDay: true }), false);
  assert.equal(shouldShowProcessingOverlay({ isAdvancing: false, fastMatchday: false, rollsDay: true }), false);
});

test("didDateAdvance and placeNavLabel helpers behave accurately", () => {
  assert.equal(didDateAdvance("2026-07-21", "2026-07-21"), false);
  assert.equal(didDateAdvance("2026-07-21", "2026-07-22"), true);
  assert.equal(placeNavLabel("training_ground"), "Training Ground");
  assert.equal(placeNavLabel("press_room"), "Press Room");
  assert.equal(placeNavLabel(null), "Club Office");
});
