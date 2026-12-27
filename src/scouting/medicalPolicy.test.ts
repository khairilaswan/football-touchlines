import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { describeMedicalAction } from "./medicalPolicy";

const fmt = (n: number) => `£${n.toLocaleString("en-GB")}`;

function baseReport(overrides?: {
  club_id?: number | null;
  club?: string;
  trial?: string | null;
  can_physical_medical?: boolean;
}) {
  return {
    player: {
      club_id: overrides?.club_id === undefined ? 42 : overrides.club_id,
      club: overrides?.club ?? "GKS Katowice",
    } as any,
    trial: overrides?.trial ?? null,
    medical: {
      checked: false,
      can_physical_medical: overrides?.can_physical_medical,
      risk: "Unknown",
      summary: "Ask the medical team to review his injury records.",
      history: [] as [string, string, number][],
      injured_days: 0,
    },
    costs: { trial: 5000, medical: 8000, references: 4000, trip: 3000, budget_left: 50000 },
  };
}

describe("describeMedicalAction", () => {
  it("disallows physical medical on contracted external player and offers injury-record review", () => {
    const d = describeMedicalAction(baseReport({ club_id: 42, club: "GKS Katowice", can_physical_medical: false }), fmt);
    assert.equal(d.canPhysicalMedical, false);
    assert.equal(d.buttonLabel, "Review injury records (£8,000)");
    assert.match(d.explanation, /Contracted to GKS Katowice/);
    assert.match(d.explanation, /agreed fee, a trial, or free-agent status/);
  });

  it("allows physical medical for a free agent", () => {
    const d = describeMedicalAction(baseReport({ club_id: null, club: "", can_physical_medical: true }), fmt);
    assert.equal(d.canPhysicalMedical, true);
    assert.equal(d.buttonLabel, "Run physical medical (£8,000)");
    assert.match(d.explanation, /free agent/i);
  });

  it("allows physical medical when player is on trial", () => {
    const d = describeMedicalAction(baseReport({ club_id: 42, club: "Aston Villa", trial: "On trial until 5 Aug", can_physical_medical: true }), fmt);
    assert.equal(d.canPhysicalMedical, true);
    assert.equal(d.buttonLabel, "Run physical medical (£8,000)");
    assert.match(d.explanation, /on trial/i);
  });

  it("allows physical medical when backend flags agreed transfer terms", () => {
    const d = describeMedicalAction(baseReport({ club_id: 42, club: "Aston Villa", trial: null, can_physical_medical: true }), fmt);
    assert.equal(d.canPhysicalMedical, true);
    assert.equal(d.buttonLabel, "Run physical medical (£8,000)");
    assert.match(d.explanation, /transfer terms agreed/i);
  });
});
