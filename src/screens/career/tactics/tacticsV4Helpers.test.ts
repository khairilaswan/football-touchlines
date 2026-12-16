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

test("computeV4Duty produces high-contrast AT, SU, DE classifications", () => {
  assert.equal(computeV4Duty("advanced_forward", "ST").code, "AT");
  assert.equal(computeV4Duty("central_defender", "CB").code, "DE");
  assert.equal(computeV4Duty("full_back", "LB").code, "SU");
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
