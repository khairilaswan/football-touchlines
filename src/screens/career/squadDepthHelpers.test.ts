import { describe, it } from "node:test";
import assert from "node:assert/strict";
import type { Position, SquadRow } from "../../types";
import {
  abilityToStars,
  buildPositionDepthMap,
  computeDepthHealth,
  expiryTone,
} from "./squadDepthHelpers";

function makePlayer(patch: Partial<SquadRow> & { id: number; name: string; position: Position }): SquadRow {
  return {
    id: patch.id,
    name: patch.name,
    number: patch.number ?? patch.id,
    position: patch.position,
    other_positions: patch.other_positions ?? [],
    age: patch.age ?? 24,
    ability: patch.ability ?? 75,
    potential_hint: patch.potential_hint ?? "Good",
    condition: patch.condition ?? 0.95,
    freshness: patch.freshness ?? "fresh",
    injury_days: patch.injury_days ?? 0,
    suspended: patch.suspended ?? 0,
    wage: patch.wage ?? 80_000,
    contract_expires: patch.contract_expires ?? "2029-06-30",
    youth: patch.youth ?? false,
    apps: 0,
    goals: 0,
    assists: 0,
    yellows: 0,
    average_rating: null,
    value: 25_000_000,
    loan_from: patch.loan_from ?? null,
    loaned_to: patch.loaned_to ?? null,
    listed: false,
    loan_listed: false,
    leaving: false,
    release_clause: null,
  };
}

describe("squadDepthHelpers", () => {
  it("excludes injured players from fit natural depth so thin status stays consistent with health rail", () => {
    const active = new Map<Position, number>([
      ["DM", 1],
      ["GK", 1],
    ]);
    const rows = [
      makePlayer({ id: 1, name: "Moisés Caicedo", position: "DM", ability: 84 }),
      makePlayer({ id: 2, name: "Roméo Lavia", position: "DM", ability: 70, injury_days: 14 }),
      makePlayer({ id: 3, name: "Emiliano Martínez", position: "GK", ability: 78 }),
      makePlayer({ id: 4, name: "Mike Penders", position: "GK", ability: 68 }),
    ];

    const byPos = buildPositionDepthMap(rows, active);
    assert.equal(byPos.get("DM")?.fitNaturalCount, 1);
    assert.equal(byPos.get("DM")?.status, "thin");
    assert.equal(byPos.get("GK")?.status, "strong");

    const health = computeDepthHealth(byPos, rows, active, "2026-07-03");
    assert.deepEqual(
      health.thinPositions.map((p) => p.pos),
      ["DM"],
    );
    assert.equal(health.injuredSeniors, 1);
  });

  it("recognizes secondary cover to elevate 1-natural positions to ok status", () => {
    const active = new Map<Position, number>([["LB", 1]]);
    const rows = [
      makePlayer({ id: 1, name: "Pep Chavarría", position: "LB", ability: 74 }),
      makePlayer({ id: 2, name: "Jorrel Hato", position: "CB", other_positions: ["LB"], ability: 72 }),
    ];

    const byPos = buildPositionDepthMap(rows, active);
    assert.equal(byPos.get("LB")?.secondaryCover.length, 1);
    assert.equal(byPos.get("LB")?.status, "ok");
  });

  it("flags contracts expiring within one year and maps ability to 0.5-star increments", () => {
    assert.equal(expiryTone("2026-06-30", "2026-07-03"), "negative");
    assert.equal(expiryTone("2027-06-30", "2026-07-03"), "warn");
    assert.equal(expiryTone("2030-06-30", "2026-07-03"), "muted");

    assert.equal(abilityToStars(86), 5);
    assert.equal(abilityToStars(60), 3);
    assert.equal(abilityToStars(30), 1);
  });
});
