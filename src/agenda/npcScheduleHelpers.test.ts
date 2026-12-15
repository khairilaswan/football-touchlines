import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  buildNpcDaySchedule,
  computeManagerTravelConflicts,
  detectNpcTrainingClashes,
  localTravelMinutes,
  resolveNpcClash,
  type NpcPersonalCommitment,
} from "./npcScheduleHelpers";
import type { DayCell, EntryView } from "./types";
import type { Session } from "../types";

function makeHourly(overrides: Record<number, Session> = {}): Session[] {
  const row: Session[] = Array(13).fill("rest");
  row[3] = "free_easy";
  row[4] = "free_easy";
  for (const [idx, sess] of Object.entries(overrides)) {
    row[Number(idx)] = sess;
  }
  return row;
}

describe("localTravelMinutes", () => {
  it("matches Rust agenda::local_minutes across venues", () => {
    assert.equal(localTravelMinutes("training_ground", "training_ground"), 0);
    assert.equal(localTravelMinutes("office", "boardroom"), 5);
    assert.equal(localTravelMinutes("training_ground", "academy"), 5);
    assert.equal(localTravelMinutes("training_ground", "town"), 15);
    assert.equal(localTravelMinutes("training_ground", "boardroom"), 20);
    assert.equal(localTravelMinutes("training_ground", "press_room"), 20);
    assert.equal(localTravelMinutes("town", "home"), 20);
    assert.equal(localTravelMinutes("training_ground", "home"), 30);
  });
});

describe("NPC hourly schedule & both-ways travel lateness", () => {
  it("flags 15m late when 17:00-18:00 training is back-to-back with 18:00 town charity (2h)", () => {
    // idx 8 is 17:00-18:00
    const hourly = makeHourly({ 0: "shape", 8: "set_pieces" });
    const comm: NpcPersonalCommitment = {
      playerId: 7,
      playerName: "Bukayo Vance",
      date: "2026-08-18",
      activity: "charity",
      label: "Charity hospital visit",
      startMin: 18 * 60,
      durationHours: 2,
      placeKey: "town",
      important: true,
      clashStatus: "none",
    };

    const blocks = buildNpcDaySchedule(hourly, comm);
    const transit = blocks.find((b) => b.kind === "travel");
    const personal = blocks.find((b) => b.kind === "personal");

    assert.ok(transit, "expected a transit block between training ground and town");
    assert.equal(transit.start_min, 18 * 60);
    assert.equal(transit.end_min, 18 * 60 + 15);
    assert.equal(transit.travel_minutes, 15);
    assert.equal(transit.late_minutes, 15);

    assert.ok(personal);
    assert.equal(personal.duration_hours, 2);
    assert.equal(personal.end_min - personal.start_min, 120);
    assert.equal(personal.late_minutes, 15);
  });

  it("clears lateness when the player uses Option B :30 buffer (18:30 start for a 3h podcast)", () => {
    const hourly = makeHourly({ 8: "set_pieces" }); // 17:00-18:00
    const comm: NpcPersonalCommitment = {
      playerId: 7,
      playerName: "Bukayo Vance",
      date: "2026-08-18",
      activity: "media",
      label: "Podcast recording",
      startMin: 18 * 60 + 30,
      durationHours: 3,
      placeKey: "town",
      important: true,
      clashStatus: "none",
    };

    const blocks = buildNpcDaySchedule(hourly, comm);
    const personal = blocks.find((b) => b.kind === "personal");
    assert.ok(personal);
    assert.equal(personal.start_min, 18 * 60 + 30);
    assert.equal(personal.end_min, 21 * 60 + 30);
    assert.equal(personal.duration_hours, 3);
    assert.equal(personal.late_minutes, 0);
  });

  it("applies both-ways lateness when a midday town errand ends right before 14:00 training", () => {
    // idx 5 is 14:00-15:00 training
    const hourly = makeHourly({ 0: "shape", 5: "defending" });
    const comm: NpcPersonalCommitment = {
      playerId: 10,
      playerName: "Cole Palmer",
      date: "2026-08-18",
      activity: "agent",
      label: "Agent meeting",
      startMin: 13 * 60,
      durationHours: 1,
      placeKey: "town",
      important: false,
      clashStatus: "none",
    };

    const blocks = buildNpcDaySchedule(hourly, comm);
    const afternoonTraining = blocks.find((b) => b.kind === "training" && b.start_min === 14 * 60);
    assert.ok(afternoonTraining, "expected 14:00 training block");
    assert.equal(afternoonTraining.late_minutes, 15, "arriving from town at 14:00 is 15m late to training");
  });
});

describe("Last-minute training clash asks & resolution", () => {
  it("triggers a player permission request when manager adds 18:00 extra training over a 18:00 charity event", () => {
    const hourly = makeHourly({ 0: "shape", 9: "team_bonding" }); // idx 9 = 18:00-19:00
    const comm: NpcPersonalCommitment = {
      playerId: 7,
      playerName: "Bukayo Vance",
      date: "2026-08-18",
      activity: "charity",
      label: "Charity hospital visit",
      startMin: 18 * 60,
      durationHours: 2,
      placeKey: "town",
      important: true,
      clashStatus: "none",
    };

    const { updated, newlyRequested } = detectNpcTrainingClashes(hourly, [comm]);
    assert.equal(newlyRequested.length, 1);
    assert.equal(updated[0].clashStatus, "requested");

    // Manager excuses player -> 18:00 training block is marked excused and player attends charity on time
    const excusedList = resolveNpcClash(updated, 7, true);
    assert.equal(excusedList[0].clashStatus, "excused");
    const excusedBlocks = buildNpcDaySchedule(hourly, excusedList[0]);
    const excusedTraining = excusedBlocks.find((b) => b.kind === "training" && b.start_min === 18 * 60);
    assert.ok(excusedTraining);
    assert.equal(excusedTraining.clash_status, "excused");
    assert.match(excusedTraining.label, /Excused/);

    // Manager requires training -> personal event is marked cancelled
    const cancelledList = resolveNpcClash(updated, 7, false);
    assert.equal(cancelledList[0].clashStatus, "cancelled");
  });
});

describe("Manager Personal Diary travel warnings (Option B :30 buffer)", () => {
  const day: DayCell = {
    date: "2026-08-18",
    label: "Tue 18 Aug",
    matchday: false,
    planned: true,
    squad_hours: [
      { minute: 14 * 60, title: "Ball mastery", kind: "training" },
      { minute: 15 * 60, title: "Build-up play", kind: "training" },
    ],
    entries: [],
  };

  function makeEntry(id: number, minute: number, kind: EntryView["kind"], place: string): EntryView {
    return {
      id,
      date: "2026-08-18",
      slot: "afternoon",
      minute,
      clock: `${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`,
      kind,
      title: kind === "press_conference" ? "Press conference" : "Board meeting",
      status: "planned",
      urgent: false,
      forced: false,
      auto: false,
      place,
      invitees: [],
      outcome: null,
      meeting_id: null,
      club: null,
    };
  }

  it("flags 20m travel warning when Press Conference is booked at 16:00 right after 15:00-16:00 training", () => {
    const pressAt16 = makeEntry(101, 16 * 60, "press_conference", "Press room");
    const warnings = computeManagerTravelConflicts(day, [pressAt16]);
    const w = warnings.get("entry:101");
    assert.ok(w, "expected travel warning on 16:00 press conference");
    assert.equal(w.travelMinutes, 20);
    assert.equal(w.arriveMin, 16 * 60 + 20);
    assert.equal(w.lateMinutes, 20);
    assert.equal(w.suggestedStartMin, 16 * 60 + 30);
  });

  it("clears the travel warning when moved to 16:30 (:30 buffer)", () => {
    const pressAt1630 = makeEntry(101, 16 * 60 + 30, "press_conference", "Press room");
    const warnings = computeManagerTravelConflicts(day, [pressAt1630]);
    assert.equal(warnings.size, 0);
  });
});
