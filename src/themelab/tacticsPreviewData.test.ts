import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_INSTRUCTIONS,
  FORMATION_TEMPLATES,
  INITIAL_SQUAD,
  applyFormationChange,
  computeRoleSuitability,
  computeSynergies,
  computeTacticalMetrics,
  computeZoneCoverage,
  createInitialTacticSlots,
  getActiveInstructionsCount,
  getInitialBenchIds,
  quickPickBestXI,
  swapPlayerIntoSlot,
} from "./tacticsPreviewData";

test("all formations define 11 valid slots with IP and OOP coordinates", () => {
  for (const [name, slots] of Object.entries(FORMATION_TEMPLATES)) {
    assert.equal(slots.length, 11, `${name} should have 11 slots`);
    for (const slot of slots) {
      assert.ok(slot.ip.x >= 5 && slot.ip.x <= 95);
      assert.ok(slot.ip.y >= 5 && slot.ip.y <= 95);
      assert.ok(slot.oop.x >= 5 && slot.oop.x <= 95);
      assert.ok(slot.oop.y >= 5 && slot.oop.y <= 95);
    }
  }
});

test("role suitability catches screenshot mismatches and rewards natural fits", () => {
  const palmer = INITIAL_SQUAD.find((p) => p.id === "palmer")!;
  const fofana = INITIAL_SQUAD.find((p) => p.id === "fofana")!;
  const colwill = INITIAL_SQUAD.find((p) => p.id === "colwill")!;

  const palmerTF = computeRoleSuitability(palmer, "ST", "TF");
  const palmerAP = computeRoleSuitability(palmer, "AM", "AP");
  const fofanaBTBM = computeRoleSuitability(fofana, "CM", "BTBM");
  const colwillCB = computeRoleSuitability(colwill, "CB", "CB");

  assert.equal(palmerTF.tier, "mismatch");
  assert.equal(palmerAP.tier, "natural");
  assert.equal(fofanaBTBM.tier, "mismatch");
  assert.equal(colwillCB.tier, "natural");
  assert.ok(colwillCB.score > palmerTF.score);
});

test("active instructions count matches initial 3-5-2 Direct Counter overrides", () => {
  assert.equal(getActiveInstructionsCount(DEFAULT_INSTRUCTIONS, "ip"), 4);
  assert.equal(getActiveInstructionsCount(DEFAULT_INSTRUCTIONS, "oop"), 4);
  assert.equal(getActiveInstructionsCount(DEFAULT_INSTRUCTIONS, "transition"), 4);
});

test("quickPickBestXI eliminates role mismatches and keeps 11 unique starters", () => {
  const [slot1] = createInitialTacticSlots();
  const before = computeTacticalMetrics(slot1, INITIAL_SQUAD);
  assert.ok(before.mismatchCount >= 2, "Initial screenshot XI should flag mismatches");

  const picked = quickPickBestXI(slot1.slots, INITIAL_SQUAD);
  const starterIds = picked.slots.map((s) => s.playerId).filter(Boolean);
  assert.equal(new Set(starterIds).size, 11, "Quick pick must select 11 unique players");

  const after = computeTacticalMetrics({ ...slot1, slots: picked.slots }, INITIAL_SQUAD);
  assert.ok(after.mismatchCount < before.mismatchCount, "Quick pick should reduce mismatches");
  assert.ok(after.avgFit > before.avgFit, "Quick pick should increase average fit");
});

test("swapPlayerIntoSlot swaps starters and bench cleanly without duplicates", () => {
  const [slot1] = createInitialTacticSlots();
  const bench = getInitialBenchIds(slot1.slots);

  // Swap two starters (Welbeck 0 <-> Palmer 1)
  const swappedStarters = swapPlayerIntoSlot(slot1.slots, bench, 0, "palmer");
  assert.equal(swappedStarters.slots[0].playerId, "palmer");
  assert.equal(swappedStarters.slots[1].playerId, "welbeck");

  // Swap bench player (Barco) into LWB slot (4, currently Caicedo)
  const swappedBench = swapPlayerIntoSlot(slot1.slots, bench, 4, "barco");
  assert.equal(swappedBench.slots[4].playerId, "barco");
  assert.ok(swappedBench.benchIds.includes("caicedo"));
  assert.ok(!swappedBench.benchIds.includes("barco"));
});

test("zone coverage and synergies reflect tactical state", () => {
  const [slot1] = createInitialTacticSlots();
  const zonesIP = computeZoneCoverage(slot1, INITIAL_SQUAD, "ip");
  const zonesOOP = computeZoneCoverage(slot1, INITIAL_SQUAD, "oop");
  assert.equal(zonesIP.length, 9);
  assert.equal(zonesOOP.length, 9);

  const links = computeSynergies(slot1.slots, INITIAL_SQUAD);
  assert.ok(links.length >= 2);
  assert.equal(links[0].id, "strike-pair");

  const switched = applyFormationChange(slot1, "4-2-3-1");
  assert.equal(switched.formation, "4-2-3-1");
  assert.equal(switched.slots.length, 11);
});

test("intensity reflects Cautious Direct Counter vs High Gegenpress", () => {
  const [slot1, slot2] = createInitialTacticSlots();
  const m1 = computeTacticalMetrics(slot1, INITIAL_SQUAD);
  const m2 = computeTacticalMetrics(slot2, INITIAL_SQUAD);
  assert.ok(m1.intensity >= 50 && m1.intensity <= 72, `Cautious Direct Counter intensity ${m1.intensity} should be moderate`);
  assert.ok(m2.intensity >= 82, `Gegenpress intensity ${m2.intensity} should be high`);
  assert.ok(m2.intensity > m1.intensity + 15);
});
