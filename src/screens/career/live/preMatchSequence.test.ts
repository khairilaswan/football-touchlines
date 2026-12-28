import assert from "node:assert/strict";
import test from "node:test";
import type { LiveStart, MatchPlayer, TeamSheet } from "../../../types";
import {
  broadcastLineupState,
  buildBroadcastTicker,
  buildSocialRoundup,
  buildStaffReaction,
  compute2DWalkoutFrame,
  isPreMatchCinema,
  shouldShowCommentaryTicker,
  shouldShowLiveChrome,
  summarizeLineupChanges,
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

