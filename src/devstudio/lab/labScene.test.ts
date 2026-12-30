import assert from "node:assert/strict";
import test from "node:test";
import {
  buildLabLiveMatch,
  buildProceduralBowl,
  buildTrackWindow,
  clubVenueFromVisuals,
  computeCrowdCounts,
  defaultLabScene,
  fillPctFromAttendance,
  formatKickoffTime,
  LabTrackStream,
  resolveStadiumSpec,
  sceneRebuildKey,
  shouldAutoFallbackTo2D,
  STADIUM_PRESETS,
  stepFrame,
} from "./labScene";

test("kickoff formatting handles standard times and wrap-around", () => {
  assert.equal(formatKickoffTime(900), "15:00");
  assert.equal(formatKickoffTime(12 * 60 + 30), "12:30");
  assert.equal(formatKickoffTime(20 * 60 + 45), "20:45");
  assert.equal(formatKickoffTime(0), "00:00");
  assert.equal(formatKickoffTime(-30), "23:30");
});

test("crowd calculation clamps fill and away allocation cleanly", () => {
  assert.deepEqual(computeCrowdCounts(50000, 100, 10), {
    attendance: 50000,
    awayAttendance: 5000,
    homeAttendance: 45000,
  });
  assert.deepEqual(computeCrowdCounts(50000, 0, 10), {
    attendance: 0,
    awayAttendance: 0,
    homeAttendance: 0,
  });
  assert.deepEqual(computeCrowdCounts(40000, 50, 50), {
    attendance: 20000,
    awayAttendance: 10000,
    homeAttendance: 10000,
  });
  assert.equal(fillPctFromAttendance(26000, 52000), 50);
  assert.equal(fillPctFromAttendance(999999, 52000), 100);
  assert.equal(fillPctFromAttendance(100, 0), 0);
});

test("procedural stadium bowls scale tiers, screens, and capacity safely", () => {
  const small = buildProceduralBowl(3500, 25, "heritage");
  assert.equal(small.sides.length, 4);
  assert.equal(small.sides[0].tiers, 1);
  assert.equal(small.towers, true);
  assert.equal(small.corners.every((c) => !c), true);

  const mega = buildProceduralBowl(78000, 100, "arena");
  assert.equal(mega.sides[0].tiers, 3);
  assert.equal(mega.corners.every(Boolean), true);
  assert.equal(mega.screens, 2);
});

test("stadium spec resolves presets, pack slugs, and custom venues", () => {
  const scene = defaultLabScene("2026-11-15");
  const preset = resolveStadiumSpec({ ...scene, stadiumKind: "preset", stadiumPresetId: "premier" });
  assert.equal(preset.capacity, 52000);
  assert.equal(preset.coveredPct, 100);
  assert.equal(preset.asset, undefined);

  const pack = resolveStadiumSpec({
    ...scene,
    stadiumKind: "pack",
    stadiumAsset: "old-trafford",
    stadiumName: "Old Trafford",
    capacity: 74310,
  });
  assert.equal(pack.asset, "old-trafford");
  assert.equal(pack.name, "Old Trafford");
  assert.equal(pack.capacity, 74310);

  const custom = resolveStadiumSpec({
    ...scene,
    stadiumKind: "custom",
    stadiumName: "Test Arena",
    capacity: 18500,
    coveredPct: 60,
    bowlStyle: "heritage",
  });
  assert.equal(custom.name, "Test Arena");
  assert.equal(custom.capacity, 18500);
  assert.equal(custom.coveredPct, 60);
  assert.equal(custom.bowl.design.style, "heritage");
});

test("buildLabLiveMatch produces valid LiveStart with venue, crowd, time, and kit overrides", () => {
  const scene = {
    ...defaultLabScene("2026-12-19"),
    kickoff: 20 * 60,
    placeId: "madrid",
    floodlights: "on" as const,
    stadiumKind: "preset" as const,
    stadiumPresetId: "mega-arena",
    crowdFillPct: 75,
    awaySharePct: 12,
    atmosphere: "cauldron" as const,
    derby: true,
    surface: "artificial" as const,
    weatherOverride: "rain" as const,
    kitOverrideHome: "#00aa55",
  };
  const slots = Array.from({ length: 22 }, (_, i) => i + 1);
  const roster = slots.map((id, idx) => ({
    id,
    team: idx < 11 ? 0 : 1,
    number: (idx % 11) + 1,
    name: `Player ${id}`,
    short: `P${id}`,
    position: (idx % 11 === 0 ? "GK" : "CM") as "GK" | "CM",
  }));

  const live = buildLabLiveMatch({
    names: ["Chelsea", "Arsenal"],
    kits: [
      ["#034694", "#ffffff"],
      ["#ef0107", "#ffffff"],
    ],
    pitch: [105, 68],
    fps: 10,
    frameLen: 47,
    slots,
    roster,
    conditions: { weather: "clear", pitch: 82, temperature: 11, home_advantage: true },
    scene,
  });

  assert.equal(live.stadium, "Mega Arena");
  assert.equal(live.visuals?.capacity, 78000);
  assert.equal(live.attendance, 58500);
  assert.equal(live.away_attendance, 7020);
  assert.equal(live.visuals?.kickoff, 1200);
  assert.equal(live.visuals?.date, "2026-12-19");
  assert.equal(live.visuals?.place?.nation, "ESP");
  assert.equal(live.visuals?.floodlights, "on");
  assert.equal(live.visuals?.surface, "artificial");
  assert.equal(live.visuals?.derby, true);
  assert.equal(live.atmosphere, "cauldron");
  assert.equal(live.weather, "rain");
  assert.equal(live.home.kit_primary, "#00aa55");
  assert.equal(live.away.kit_primary, "#ef0107");
  assert.equal(live.home.starters.length, 11);
  assert.equal(live.away.starters.length, 11);
});

test("buildTrackWindow extracts contiguous Int16Array across sparse frames", () => {
  const fl = 47;
  const make = (bx: number) => {
    const arr = new Array(fl).fill(0);
    arr[0] = bx;
    arr[1] = 340;
    return arr;
  };
  const buf = new Map<number, number[]>([
    [0, make(500)],
    [5, make(550)],
    [10, make(600)],
  ]);
  const win = buildTrackWindow(buf, [0, 5, 10], 7, fl, 4);
  assert.ok(win);
  assert.equal(win.offset, 3);
  assert.equal(win.localFrame, 4);
  // Frame 3 & 4 carry forward frame 0 (500); frames 5..9 carry frame 5 (550); frame 10 is 600.
  assert.equal(win.data[0 * fl], 500);
  assert.equal(win.data[2 * fl], 550);
  assert.equal(win.data[7 * fl], 600);
});

test("frame stepping, high-speed fallback, and rebuild keys work as expected", () => {
  assert.equal(stepFrame(10, 1, 100), 11);
  assert.equal(stepFrame(0, -1, 100), 0);
  assert.equal(stepFrame(98, 10, 100), 100);

  assert.equal(shouldAutoFallbackTo2D(4, true), false);
  assert.equal(shouldAutoFallbackTo2D(8, true), false);
  assert.equal(shouldAutoFallbackTo2D(16, true), true);
  assert.equal(shouldAutoFallbackTo2D("fastest", true), true);
  assert.equal(shouldAutoFallbackTo2D(64, false), false);

  const a = defaultLabScene("2026-10-18");
  const b = { ...a, kickoff: 19 * 60 + 45 };
  assert.notEqual(sceneRebuildKey(a, "clear", 105, 68), sceneRebuildKey(b, "clear", 105, 68));
  assert.ok(STADIUM_PRESETS.length >= 6);
});

test("LabTrackStream maintains monotonic global indexing past frame 40 with dense MatchTrack channels", () => {
  const fl = 47;
  const stream = new LabTrackStream(fl);
  const makeChunk = (start: number, count: number) => {
    const frames: number[] = [];
    const frame_numbers: number[] = [];
    const fine: number[] = [];
    const ball_state: number[] = [];
    const motion: number[] = [];
    for (let i = 0; i < count; i++) {
      const f = start + i;
      frame_numbers.push(f);
      ball_state.push(f % 2);
      for (let k = 0; k < fl; k++) frames.push(k === 0 ? 300 + f * 3 : k === 1 ? 340 : 0);
      for (let s = 0; s < 3; s++) {
        for (let k = 0; k < 47; k++) fine.push(k === 0 ? 3000 + f * 30 + s * 10 : k === 1 ? 3400 : 0);
      }
      for (let m = 0; m < 66; m++) motion.push(12);
    }
    return {
      frames,
      frame_numbers,
      first_frame: start,
      frame_count: count,
      fine,
      ball_state,
      motion,
      moves: [{ frame: start + 1, slot: 9, kind: "pass" as const }],
      scans: [[start + 2, 7, 9] as [number, number, number]],
    };
  };

  stream.pushStep(makeChunk(0, 30));
  stream.pushStep(makeChunk(30, 50));

  assert.equal(stream.length, 80);
  assert.equal(stream.maxFrame, 79);
  assert.equal(stream.isDense, true);
  assert.equal(stream.view.length, 80 * fl);
  // Frame 55 lives directly at global index 55 (offset 0), never clamped at 40.
  assert.equal(stream.view[55 * fl], 300 + 55 * 3);

  const track = stream.toTrack();
  assert.ok(track);
  assert.equal(track.fine?.length, 80 * 141);
  assert.equal(track.ball_state?.length, 80);
  assert.equal(track.motion?.length, 80 * 66);
  assert.equal(track.moves?.length, 2);
  assert.equal(track.scans?.length, 2);

  // Switching to thinned frames preserves monotonic global indexing and fills gaps without throwing.
  const thinFrame = new Array(fl).fill(0);
  thinFrame[0] = 900;
  thinFrame[1] = 340;
  stream.pushStep({
    frames: thinFrame,
    frame_numbers: [90],
    first_frame: 80,
    frame_count: 11,
  });
  assert.equal(stream.length, 91);
  assert.equal(stream.maxFrame, 90);
  assert.equal(stream.isDense, false);
  assert.equal(stream.toTrack(), undefined);
  // Gap frame 85 carries forward frame 79's position rather than zeros.
  assert.equal(stream.view[85 * fl], 300 + 79 * 3);
  assert.equal(stream.view[90 * fl], 900);
});

test("home club venue and real MatchVisuals merge cleanly into buildLabLiveMatch", () => {
  const clubBowl = { design: buildProceduralBowl(40341, 95, "contemporary"), closed: [false, false, false, false] as [boolean, boolean, boolean, boolean] };
  const baseVisuals = {
    capacity: 40341,
    covered_pct: 95,
    surface: "hybrid" as const,
    kickoff: 900,
    bowl: clubBowl,
    stadium_id: 77,
    stadium_asset: "stamford-bridge",
    stadium_town: "London",
    supporter_nations: ["ENG", "ENG"] as [string, string],
    looks: {
      1: { skin_tone: 3, hair_style: "short", hair_colour: "#221100", build: "athletic", height_cm: 188 },
    },
    brands: [
      { code: "CHE", primary: "#034694", secondary: "#ffffff" },
      { code: "ARS", primary: "#ef0107", secondary: "#ffffff" },
    ] as [{ code: string; primary: string; secondary: string }, { code: string; primary: string; secondary: string }],
  };
  const clubVenue = clubVenueFromVisuals("Stamford Bridge", baseVisuals);
  assert.ok(clubVenue);
  assert.equal(clubVenue.name, "Stamford Bridge");
  assert.equal(clubVenue.capacity, 40341);

  const scene = { ...defaultLabScene("2026-10-18"), stadiumKind: "club" as const, crowdFillPct: 100 };
  const resolved = resolveStadiumSpec(scene, clubVenue);
  assert.equal(resolved.name, "Stamford Bridge");
  assert.equal(resolved.capacity, 40341);
  assert.equal(resolved.asset, "stamford-bridge");
  assert.equal(resolved.stadiumId, 77);

  const slots = Array.from({ length: 22 }, (_, i) => i + 1);
  const roster = slots.map((id, idx) => ({
    id,
    team: idx < 11 ? 0 : 1,
    number: (idx % 11) + 1,
    name: `Player ${id}`,
    short: `P${id}`,
    position: (idx % 11 === 0 ? "GK" : "CM") as "GK" | "CM",
  }));
  const live = buildLabLiveMatch({
    names: ["Chelsea", "Arsenal"],
    kits: [
      ["#034694", "#ffffff"],
      ["#ef0107", "#ffffff"],
    ],
    pitch: [105, 68],
    fps: 10,
    frameLen: 47,
    slots,
    roster,
    scene,
    baseStadium: "Stamford Bridge",
    baseVisuals,
  });

  assert.equal(live.stadium, "Stamford Bridge");
  assert.equal(live.attendance, 40341);
  assert.equal(live.visuals?.stadium_asset, "stamford-bridge");
  assert.equal(live.visuals?.stadium_town, "London");
  assert.equal(live.visuals?.looks[1]?.hair_style, "short");
  assert.equal(live.visuals?.brands?.[0].code, "CHE");
  assert.equal(live.home.starters[0].height_cm, 188);
});
