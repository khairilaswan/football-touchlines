import assert from "node:assert/strict";
import test from "node:test";
import type { LivePlayer, LiveStart, MatchPlayer, TeamSheet } from "../../../types";
import type { MatchdayOverview } from "../../../pds/types";
import {
  broadcastLineupState,
  buildBroadcastTicker,
  buildSocialRoundup,
  buildStaffReaction,
  compute2DWalkoutFrame,
  dressingRoomSubtitle,
  isPreMatchCinema,
  shouldShowCommentaryTicker,
  shouldShowLiveChrome,
  summarizeLineupChanges,
  summarizeSquadMood,
  WALKOUT_LINEUP_END,
  WALKOUT_PROCESSION_END,
  WALKOUT_TOTAL_DURATION,
  walkoutBeatAt,
} from "./preMatchSequence";

function makePlayer(id: number, name: string, number: number, condition = 0.94): MatchPlayer {
  return {
    id,
    name,
    number,
    natural_position: number === 1 ? "GK" : number <= 5 ? "CB" : number <= 8 ? "CM" : "ST",
    attributes: { finishing: 75, passing: 78 },
    condition,
    injury_proneness: 20,
    height_cm: 182,
  };
}

function makeSheet(clubId: number, name: string, shortName: string, extra?: Partial<TeamSheet>): TeamSheet {
  const starters = Array.from({ length: 11 }, (_, i) => makePlayer(clubId * 100 + i + 1, `${shortName} Player${i + 1}`, i + 1));
  const bench = Array.from({ length: 5 }, (_, i) => makePlayer(clubId * 100 + 20 + i, `${shortName} Sub${i + 1}`, 12 + i));
  return {
    club_id: clubId,
    name,
    short_name: shortName,
    kit_primary: clubId === 1 ? "#dc2626" : "#f8fafc",
    kit_secondary: "#0f172a",
    formation: "4-3-3",
    instructions: {} as TeamSheet["instructions"],
    slots: starters.map((s, i) => ({ position: s.natural_position, x: 0.08 + i * 0.06, y: 0.5 })),
    starters,
    bench,
    plans: [],
    takers: {} as TeamSheet["takers"],
    ...extra,
  };
}

function makeStart(): LiveStart {
  return {
    fixture_id: 42,
    competition_id: 1,
    competition: "Premier Cup",
    league: false,
    home: makeSheet(1, "Liverpool", "LIV", {
      manager_name: "Graham Potter",
      captain_id: 108,
      changes_in: ["Fivos Gavriil", "Nico González", "Benjamin Šeško"],
      changes_out: ["Egoitz Agirre", "Eymen Kaya", "Mladen Vesić"],
    }),
    away: makeSheet(2, "Welling United", "WEL", {
      manager_name: "Khairil Aswan",
      captain_id: 210,
      changes_in: [],
      changes_out: [],
    }),
    side: 1,
    controls: true,
    stadium: "Anfield",
    attendance: 54000,
    weather: "clear",
    fps: 10,
    frame_len: 47,
    pitch_length: 105,
    pitch_width: 68,
    slot_players: [],
    others: [],
    snapshot: {} as LiveStart["snapshot"],
    assistant_name: "Alberto Aquilani",
  };
}

test("broadcastLineupState progresses establishing -> home XI -> wipe -> away XI and honours manual selection", () => {
  assert.deepEqual(broadcastLineupState(0.4, null), { kind: "establishing" });
  const home = broadcastLineupState(2.5, null);
  assert.equal(home.kind, "lineup");
  if (home.kind === "lineup") assert.equal(home.team, 0);

  assert.deepEqual(broadcastLineupState(6.4, null), { kind: "wipe" });

  const away = broadcastLineupState(9.0, null);
  assert.equal(away.kind, "lineup");
  if (away.kind === "lineup") assert.equal(away.team, 1);

  assert.deepEqual(broadcastLineupState(9.0, 0), { kind: "lineup", team: 0, progress: 1 });
});

test("walkoutBeatAt and compute2DWalkoutFrame place 22 starters + 3 officials through procession, line-up, and huddles", () => {
  assert.equal(walkoutBeatAt(1.5), "procession");
  assert.equal(walkoutBeatAt(WALKOUT_PROCESSION_END + 1), "lineup");
  assert.equal(walkoutBeatAt(WALKOUT_LINEUP_END + 1), "huddle");
  assert.equal(walkoutBeatAt(WALKOUT_TOTAL_DURATION), "done");

  const lineFrame = compute2DWalkoutFrame(105, 68, WALKOUT_PROCESSION_END + 1);
  assert.equal(lineFrame.players.length, 22);
  assert.equal(lineFrame.officials.length, 3);
  // Home side lines up to the left of halfway, away side to the right
  assert.ok(lineFrame.players.slice(0, 11).every((p) => p.xm < 52.5));
  assert.ok(lineFrame.players.slice(11, 22).every((p) => p.xm > 52.5));

  const huddleFrame = compute2DWalkoutFrame(105, 68, WALKOUT_LINEUP_END + 2.2);
  // Home huddles around L*0.34 (~35.7), away huddles around L*0.66 (~69.3)
  const homeAvgX = huddleFrame.players.slice(0, 11).reduce((s, p) => s + p.xm, 0) / 11;
  const awayAvgX = huddleFrame.players.slice(11, 22).reduce((s, p) => s + p.xm, 0) / 11;
  assert.ok(Math.abs(homeAvgX - 105 * 0.34) < 1.5);
  assert.ok(Math.abs(awayAvgX - 105 * 0.66) < 1.5);
});

test("team news staff reaction, social roundup, and broadcast ticker use enriched TeamSheet metadata", () => {
  const start = makeStart();
  const staff = buildStaffReaction(start, null, null);
  assert.equal(staff.advisorName, "Alberto Aquilani");
  assert.equal(staff.changesIn.length, 3);
  assert.equal(staff.changesOut.length, 3);
  assert.match(staff.summary, /three changes/i);

  const unchanged = summarizeLineupChanges("Welling", start.away);
  assert.match(unchanged, /unchanged/i);

  const social = buildSocialRoundup(start, null, null);
  assert.ok(social.length >= 2 && social.length <= 3);

  const ticker = buildBroadcastTicker(start, null);
  assert.ok(ticker[0].includes("Anfield"));
  assert.ok(ticker.some((t) => t.includes("three changes")));
});

test("pre-match cinema hides live match chrome and commentary ticker until actual kick-off", () => {
  for (const stage of ["team_news", "dressing_room", "broadcast_lineups", "walkout"] as const) {
    assert.equal(isPreMatchCinema(stage, false), true, `${stage} should be full-screen cinema`);
    assert.equal(shouldShowLiveChrome(stage, false), false, `${stage} should hide live chrome`);
    assert.equal(shouldShowCommentaryTicker(stage, false), false, `${stage} should hide commentary ticker`);
  }
  assert.equal(isPreMatchCinema("live", false), false);
  assert.equal(shouldShowLiveChrome("live", false), true);
  assert.equal(shouldShowCommentaryTicker("live", false), true);

  // Ended match always restores live chrome even if stage wasn't updated.
  assert.equal(isPreMatchCinema("team_news", true), false);
  assert.equal(shouldShowLiveChrome("team_news", true), true);
});

test("summarizeSquadMood reflects live talk mood/focus/fire, per-player lifts, and pre-match PDS states", () => {
  const players: LivePlayer[] = Array.from({ length: 11 }, (_, i) => ({
    id: i + 1,
    team: 1,
    number: i + 1,
    slot: i,
    position: i === 0 ? "GK" : "CM",
    role: "box_to_box",
    oop_role: "box_to_box",
    instructions: {} as LivePlayer["instructions"],
    ip_slot: { position: "CM", x: 0.5, y: 0.5 },
    oop_slot: { position: "CM", x: 0.5, y: 0.5 },
    on_pitch: true,
    fitness: 1,
    energy: 1,
    energy_cap: 1,
    rating: 6.8,
    goals: 0,
    assists: 0,
    yellow: 0,
    red: false,
    injured: false,
    minutes: 0,
    states: [],
    mood: 0,
  }));

  // Before Turn 1 with no PDS states: all 11 composed.
  assert.deepEqual(summarizeSquadMood(players), { inspired: 0, focused: 0, motivated: 0, composed: 11, tense: 0 });

  // After a "Focused · It hits home" talk + @Palmer individual lift.
  const afterTalk = players.map((p) => (p.id === 10 ? { ...p, mood: 0.35 } : p));
  assert.deepEqual(summarizeSquadMood(afterTalk, { teamMood: 0.2, teamFocus: 0.35 }), {
    inspired: 1,
    focused: 10,
    motivated: 0,
    composed: 0,
    tense: 0,
  });

  // Deflated live state shows as Tense rather than Composed.
  const deflated = players.map((p, idx) => (idx < 3 ? { ...p, states: ["deflated"] } : p));
  assert.equal(summarizeSquadMood(deflated).tense, 3);

  // Pre-match PDS states seed pills before Turn 1.
  const pds = {
    players: [
      { id: 2, name: "P2", position: "CB", states: [{ kind: "big_game_nerves", name: "Big-game nerves" }], impact: { technical: 0, mental: 0, physical: 0, keeping: 0 }, net: -1 },
      { id: 3, name: "P3", position: "CM", states: [{ kind: "buzzing", name: "Buzzing" }], impact: { technical: 0, mental: 0, physical: 0, keeping: 0 }, net: 1 },
    ],
  } as unknown as MatchdayOverview;
  assert.deepEqual(summarizeSquadMood(players, { pds }), { inspired: 0, focused: 0, motivated: 1, composed: 9, tense: 1 });
});

test("dressingRoomSubtitle adapts home-support atmosphere notes for the away dressing room", () => {
  const awayStart = makeStart();
  awayStart.side = 1;
  awayStart.stadium = "MKM Stadium";
  awayStart.atmosphere_note = "Packed house — lively Hull support";
  assert.equal(dressingRoomSubtitle(awayStart), "Packed MKM Stadium — loud home crowd to silence");

  // Neutral big-occasion notes stay intact for away sides.
  awayStart.atmosphere_note = "Fierce derby rivalry — the stadium is a cauldron";
  assert.equal(dressingRoomSubtitle(awayStart), "Fierce derby rivalry — the stadium is a cauldron");

  // Home team keeps its home-support note.
  const homeStart = makeStart();
  homeStart.side = 0;
  homeStart.atmosphere_note = "Packed house — lively home support";
  assert.equal(dressingRoomSubtitle(homeStart), "Packed house — lively home support");
});

test("buildSocialRoundup uses GK-appropriate copy and ignores bench-only flying players", () => {
  const start = makeStart();
  start.side = 1;
  // Make the goalkeeper (id 201, number 1) the away captain and recalled starter.
  start.away.captain_id = 201;
  start.away.starters[0].name = "Emiliano Martínez";
  start.away.changes_in = ["Emiliano Martínez"];

  // Bench player (id 220) is flying — must NOT trigger "Martínez has been flying all week".
  const pds = {
    players: [{ id: 220, name: "Bench Sub", position: "ST", states: [], impact: { technical: 0, mental: 0, physical: 0, keeping: 0 }, net: 2 }],
  } as unknown as MatchdayOverview;

  const posts = buildSocialRoundup(start, null, pds);
  const keyPost = posts.find((p) => p.id === "key-starter");
  assert.ok(keyPost);
  assert.doesNotMatch(keyPost.text, /Everything runs through him/i);
  assert.doesNotMatch(keyPost.text, /flying all week/i);
  assert.match(keyPost.text, /between the sticks/i);

  const recallPost = posts.find((p) => p.id === "fresh-recall");
  assert.ok(recallPost);
  assert.match(recallPost.text, /between the sticks/i);
});


