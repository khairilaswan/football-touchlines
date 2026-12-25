import test from "node:test";
import assert from "node:assert/strict";
import type { Instructions, Slot, SquadRow } from "../../../types";
import {
  buildV4InstructionControls,
  computeBestLineupAndBench,
  computeV4Duty,
  computeV4ZoneCoverage,
  estimateV4Intensity,
  evaluateSlotSuitability,
  findBestAvailablePlayerForSlot,
  findBestEmptySlotForPlayer,
  resetPhaseInstructions,
} from "./tacticsV4Helpers";

function makeInstructions(overrides: Partial<Instructions> = {}): Instructions {
  return {
    mentality: 50,
    line_height: 50,
    pressing: 50,
    tempo: 50,
    width: 50,
    directness: 50,
    focus: "mixed",
    reception: "balanced",
    dribbling: "standard",
    support_runs: "balanced",
    patience: "standard",
    shots: "standard",
    cross_style: "mixed",
    creative_freedom: 50,
    time_wasting: false,
    build_up: "balanced",
    distribution: "mixed",
    gk_target: "any",
    gk_speed: "balanced",
    on_loss: "balanced",
    on_win: "balanced",
    engagement: 50,
    line_behaviour: "balanced",
    trap: "none",
    tackling: "normal",
    cross_engagement: "balanced",
    prevent_short_gk: false,
    tight_marking: false,
    advanced: {
      switch_play: "standard",
      half_spaces: false,
      third_man_runs: false,
      overload: "none",
      cutbacks: false,
      late_runs: false,
      box_presence: "standard",
      post_focus: "any",
      play_for_set_pieces: false,
      waste_level: "standard",
      keeper_in_build_up: false,
      drop_midfielder: false,
      compactness: 50,
      vertical_compactness: 50,
      defensive_width: 50,
      rest_defence: 0,
      press_zone: "everywhere",
      trigger_back_pass: false,
      trigger_touchline: false,
      trigger_poor_touch: false,
      counter_press_secs: 0,
      marking: "mixed",
      double_wide: false,
      track_runners: false,
      defend_zone: "balanced",
    } as Instructions["advanced"],
    ...overrides,
  };
}

function makePlayer(overrides: Partial<SquadRow> & Pick<SquadRow, "id" | "name" | "position">): SquadRow {
  return {
    number: 10,
    other_positions: [],
    age: 24,
    ability: 80,
    potential_hint: "Prime",
    freshness: "fresh",
    condition: 0.94,
    injury_days: 0,
    suspended: 0,
    yellows: 0,
    apps: 12,
    goals: 2,
    assists: 2,
    average_rating: 7.2,
    wage: 120000,
    contract_expires: "2029-06-30",
    youth: false,
    value: 40_000_000,
    listed: false,
    loan_listed: false,
    loan_from: null,
    loaned_to: null,
    release_clause: null,
    leaving: false,
    ...overrides,
  };
}

test("estimateV4Intensity calibrates Cautious Direct Counter below Gegenpress redline", () => {
  const cautiousCounter = makeInstructions({
    mentality: 35,
    directness: 90,
    tempo: 85,
    pressing: 55,
    engagement: 48,
    line_height: 44,
    on_loss: "regroup",
    on_win: "counter",
  });
  const gegenpress = makeInstructions({
    mentality: 78,
    tempo: 85,
    pressing: 90,
    engagement: 90,
    line_height: 82,
    on_loss: "counter_press",
    on_win: "counter",
    tackling: "get_stuck_in",
    prevent_short_gk: true,
  });

  const counterScore = estimateV4Intensity(cautiousCounter);
  const pressScore = estimateV4Intensity(gegenpress);

  assert.ok(counterScore >= 52 && counterScore <= 74, `Expected moderate intensity for Cautious Direct Counter, got ${counterScore}`);
  assert.ok(pressScore >= 88 && pressScore <= 100, `Expected extreme intensity for Gegenpress, got ${pressScore}`);
  assert.ok(pressScore > counterScore + 20);
});

test("evaluateSlotSuitability flags out-of-position players as explicit mismatch", () => {
  const fofana = makePlayer({ id: 3, name: "Wesley Fofana", position: "CB", other_positions: ["RB"], ability: 82 });
  const cmSlot: Slot = { position: "CM", x: 0.52, y: 0.68 };
  const cbSlot: Slot = { position: "CB", x: 0.24, y: 0.5 };

  const cmEval = evaluateSlotSuitability(fofana, cmSlot, "box_to_box", { 3: { box_to_box: 62 } });
  const cbEval = evaluateSlotSuitability(fofana, cbSlot, "central_defender", { 3: { central_defender: 84 } });

  assert.equal(cmEval.tier, "mismatch");
  assert.equal(cmEval.label, "Out of role");
  assert.ok(cmEval.score <= 66);

  assert.equal(cbEval.tier, "natural");
  assert.ok(cbEval.score >= 85);
});

test("computeV4Duty produces high-contrast AT, SU, DE, AU, ST, CO classifications and minimalist OOP badges", () => {
  assert.equal(computeV4Duty("advanced_forward", "ST").code, "AT");
  assert.equal(computeV4Duty("central_defender", "CB").code, "DE");
  assert.equal(computeV4Duty("full_back", "LB").code, "SU");

  const attackingFb = computeV4Duty("full_back", "LB", {
    plan: { role: "full_back", oop_role: null, ip_duty: "attack", instructions: {} as never },
    phase: "ip",
  });
  assert.equal(attackingFb.code, "AT");
  assert.equal(attackingFb.showBadge, true);

  const autoFb = computeV4Duty("full_back", "LB", {
    plan: { role: "full_back", oop_role: null, ip_duty: "automatic", instructions: {} as never },
    phase: "ip",
    mentality: 78,
  });
  assert.equal(autoFb.code, "AU");
  assert.equal(autoFb.full, "Automatic (Attack)");
  assert.equal(autoFb.showBadge, true);

  const stopperCb = computeV4Duty("central_defender", "CB", {
    plan: { role: "central_defender", oop_role: null, oop_duty: "stopper", instructions: {} as never },
    phase: "oop",
  });
  assert.equal(stopperCb.code, "ST");
  assert.equal(stopperCb.tone, "st");
  assert.equal(stopperCb.showBadge, true);

  const coverCb = computeV4Duty("ball_playing_defender", "CB", {
    plan: { role: "ball_playing_defender", oop_role: null, oop_duty: "cover", instructions: {} as never },
    phase: "oop",
  });
  assert.equal(coverCb.code, "CO");
  assert.equal(coverCb.showBadge, true);

  const attackingSk = computeV4Duty("sweeper_keeper", "GK", {
    plan: { role: "sweeper_keeper", oop_role: null, oop_duty: "attack", instructions: {} as never },
    phase: "oop",
  });
  assert.equal(attackingSk.code, "AT");
  assert.equal(attackingSk.showBadge, true);

  // Non-CB / non-SK OOP roles stay uncluttered under Option A
  const oopFb = computeV4Duty("full_back", "LB", {
    plan: { role: "full_back", oop_role: null, instructions: {} as never },
    phase: "oop",
  });
  assert.equal(oopFb.showBadge, false);
});

test("buildV4InstructionControls reflects active overrides and applies inline edits", () => {
  const base = makeInstructions({ directness: 90, tempo: 90, build_up: "bypass", reception: "space" });
  const controls = buildV4InstructionControls(base, "ip");
  const activeIds = controls.filter((c) => c.active).map((c) => c.id);

  assert.deepEqual(activeIds.sort(), ["build_up", "directness", "reception", "tempo"]);

  const tempoCtrl = controls.find((c) => c.id === "tempo");
  assert.equal(tempoCtrl?.kind, "step");
  if (tempoCtrl?.kind === "step") {
    const updated = tempoCtrl.applyStep(1, base);
    assert.equal(updated.tempo, 30);
  }

  const reset = resetPhaseInstructions(base, "ip");
  const afterReset = buildV4InstructionControls(reset, "ip").filter((c) => c.active);
  assert.equal(afterReset.length, 0);
});

test("computeV4ZoneCoverage returns 9 zones and flags exposed flanks when empty", () => {
  const slots: Slot[] = [
    { position: "GK", x: 0.08, y: 0.5 },
    { position: "CB", x: 0.22, y: 0.36 },
    { position: "CB", x: 0.22, y: 0.5 },
    { position: "CB", x: 0.22, y: 0.64 },
    { position: "CM", x: 0.5, y: 0.5 },
    { position: "ST", x: 0.82, y: 0.5 },
  ];
  const players = slots.map((s, idx) => makePlayer({ id: idx + 1, name: `P${idx + 1}`, position: s.position, ability: 82 }));
  const byId = new Map(players.map((p) => [p.id, p]));
  const instr = makeInstructions();
  const zones = computeV4ZoneCoverage(
    slots,
    players.map((p) => p.id),
    byId,
    { role_ratings: {}, tactic: { plans: slots.map(() => ({ role: "central_defender", oop_role: null, instructions: {} as never })) } as never },
    instr,
    "ip",
  );

  assert.equal(zones.length, 9);
  const centralDef = zones.find((z) => z.row === 2 && z.col === 1)!;
  const leftAttack = zones.find((z) => z.row === 0 && z.col === 0)!;
  assert.ok(centralDef.score > leftAttack.score, `Expected central defence (${centralDef.score}) > empty left attack (${leftAttack.score})`);
});

test("computeBestLineupAndBench places players into natural positions and populates bench", () => {
  const slots: Slot[] = [
    { position: "GK", x: 0.08, y: 0.5 },
    { position: "CB", x: 0.22, y: 0.5 },
    { position: "CM", x: 0.5, y: 0.5 },
    { position: "ST", x: 0.82, y: 0.5 },
  ];
  const squad: SquadRow[] = [
    makePlayer({ id: 1, name: "Keeper A", position: "GK", ability: 84 }),
    makePlayer({ id: 2, name: "Keeper B", position: "GK", ability: 74 }),
    makePlayer({ id: 3, name: "Defender", position: "CB", ability: 83 }),
    makePlayer({ id: 4, name: "Midfielder", position: "CM", ability: 85 }),
    makePlayer({ id: 5, name: "Striker", position: "ST", ability: 86 }),
    makePlayer({ id: 6, name: "Winger", position: "LW", ability: 81 }),
  ];
  const res = computeBestLineupAndBench(
    slots,
    [{ role: "goalkeeper" }, { role: "central_defender" }, { role: "box_to_box" }, { role: "advanced_forward" }],
    squad,
    {},
    2,
  );
  assert.deepEqual(res.lineup, [1, 3, 4, 5]);
  assert.deepEqual(res.bench, [2, 6]);
});

test("evaluateSlotSuitability keeps 68-rated natural full-back as Natural instead of Makeshift", () => {
  const gusto = makePlayer({ id: 27, name: "Malo Gusto", position: "RB", other_positions: ["LB"], ability: 70 });
  const rbSlot: Slot = { position: "RB", x: 0.35, y: 0.9 };
  const fitEntry = {
    slot: 6,
    position: "RB" as const,
    role: "full_back" as const,
    current: { id: 27, name: "Malo Gusto", fit: 68, likes: true, dislikes: false },
    best: [],
  };

  const res = evaluateSlotSuitability(gusto, rbSlot, "full_back", { 27: { full_back: 68 } }, fitEntry);
  assert.equal(res.tier, "natural");
  assert.ok(res.score >= 85, `Expected natural RB score >= 85, got ${res.score}`);
});

test("computeBestLineupAndBench uses global Hungarian assignment so natural DM beats 100%-fit CB", () => {
  const slots: Slot[] = [
    { position: "GK", x: 0.04, y: 0.5 },
    { position: "CB", x: 0.2, y: 0.5 },
    { position: "DM", x: 0.33, y: 0.5 },
    { position: "CM", x: 0.43, y: 0.5 },
  ];
  const squad: SquadRow[] = [
    makePlayer({ id: 1, name: "Keeper", position: "GK", ability: 82, condition: 0.92 }),
    makePlayer({ id: 2, name: "Natural CB", position: "CB", ability: 84, condition: 1.0 }),
    makePlayer({ id: 3, name: "Natural DM", position: "DM", other_positions: ["CM"], ability: 81, condition: 0.85 }),
    makePlayer({ id: 4, name: "Natural CM", position: "CM", ability: 82, condition: 0.88 }),
    makePlayer({ id: 5, name: "Spare CB", position: "CB", ability: 83, condition: 1.0 }),
  ];
  const ratings = {
    2: { central_defender: 84, defensive_midfielder: 74, box_to_box: 72 },
    3: { defensive_midfielder: 82, box_to_box: 78, central_defender: 68 },
    4: { box_to_box: 83, defensive_midfielder: 72, central_defender: 60 },
    5: { central_defender: 83, defensive_midfielder: 75, box_to_box: 70 },
  };
  const res = computeBestLineupAndBench(
    slots,
    [
      { role: "goalkeeper" },
      { role: "central_defender" },
      { role: "defensive_midfielder" },
      { role: "box_to_box" },
    ],
    squad,
    ratings,
    2,
  );
  // Natural DM (#3) must win the DM slot over 100%-fit spare CB (#5)
  assert.equal(res.lineup[0], 1);
  assert.equal(res.lineup[1], 2);
  assert.equal(res.lineup[2], 3);
  assert.equal(res.lineup[3], 4);
});

test("findBestEmptySlotForPlayer picks best empty slot and enforces GK, injury, and full-XI guardrails", () => {
  const slots: Slot[] = [
    { position: "GK", x: 0.04, y: 0.5 },
    { position: "LB", x: 0.35, y: 0.1 },
    { position: "CM", x: 0.43, y: 0.5 },
    { position: "ST", x: 0.69, y: 0.5 },
  ];
  const plans = [
    { role: "goalkeeper" as const },
    { role: "full_back" as const },
    { role: "box_to_box" as const },
    { role: "advanced_forward" as const },
  ];
  const barco = makePlayer({ id: 4, name: "Valentín Barco", position: "LB", other_positions: ["CM"], ability: 79 });
  const keeper = makePlayer({ id: 39, name: "Mike Penders", position: "GK", ability: 76 });
  const injured = makePlayer({ id: 99, name: "Injured LB", position: "LB", ability: 85, injury_days: 10 });

  // Both LB (slot 1) and CM (slot 2) empty -> Barco picks natural LB (slot 1)
  const hit = findBestEmptySlotForPlayer(barco, slots, [1, null, null, 18], plans, {});
  assert.equal(hit?.slotIndex, 1);

  // Only GK slot empty -> outfield player rejected
  assert.equal(findBestEmptySlotForPlayer(barco, slots, [null, 2, 3, 18], plans, {}), null);

  // Only outfield slots empty -> GK rejected
  assert.equal(findBestEmptySlotForPlayer(keeper, slots, [1, null, 3, 18], plans, {}), null);

  // Injured player rejected
  assert.equal(findBestEmptySlotForPlayer(injured, slots, [1, null, 3, 18], plans, {}), null);

  // Full XI -> returns null
  assert.equal(findBestEmptySlotForPlayer(barco, slots, [1, 2, 3, 18], plans, {}), null);
});

test("findBestAvailablePlayerForSlot fills empty pitch slot with best available sub/reserve and enforces GK guardrail", () => {
  const slots: Slot[] = [
    { position: "GK", x: 0.04, y: 0.5 },
    { position: "LB", x: 0.35, y: 0.1 },
    { position: "CM", x: 0.43, y: 0.5 },
  ];
  const plans = [
    { role: "goalkeeper" as const },
    { role: "full_back" as const },
    { role: "box_to_box" as const },
  ];
  const squad: SquadRow[] = [
    makePlayer({ id: 1, name: "Keeper 1", position: "GK", ability: 86 }),
    makePlayer({ id: 2, name: "Keeper 2", position: "GK", ability: 76 }),
    makePlayer({ id: 3, name: "Midfielder", position: "CM", ability: 85 }),
    makePlayer({ id: 4, name: "Left Back", position: "LB", ability: 80 }),
    makePlayer({ id: 5, name: "Reserve CB", position: "CB", ability: 84 }),
  ];

  // Empty LB slot -> picks natural LB (#4) over higher-ability CB (#5) and GK (#2)
  const lbPick = findBestAvailablePlayerForSlot(1, slots, [1, null, 3], plans, squad, {});
  assert.equal(lbPick?.player.id, 4);

  // Empty GK slot -> picks healthy Keeper 1 (#1)
  const gkPick = findBestAvailablePlayerForSlot(0, slots, [null, 4, 3], plans, squad, {});
  assert.equal(gkPick?.player.id, 1);

  // If Keeper 1 is injured, falls back to Keeper 2 (#2)
  const injuredSquad = squad.map((p) => (p.id === 1 ? { ...p, injury_days: 7 } : p));
  const gkFallback = findBestAvailablePlayerForSlot(0, slots, [null, 4, 3], plans, injuredSquad, {});
  assert.equal(gkFallback?.player.id, 2);
});
