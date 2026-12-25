import test from "node:test";
import assert from "node:assert/strict";
import {
  computeDutyBalance,
  getActiveIpDuty,
  getActiveOopDuty,
  getAllowedIpDuties,
  getAllowedOopDuties,
  getDefaultIpDuty,
  getDutyArrows,
  getDutyDescription,
  getDutyDisplay,
  getDutyInstructions,
  resolveAutomaticIpDuty,
} from "./roleDuties";
import { V4_PREVIEW_CATALOGUE } from "./v4TacticsPreviewFixture";
import type { Slot, SlotPlan } from "../../../types";

test("in-possession roles expose curated FM-style duty sets", () => {
  assert.deepEqual(getAllowedIpDuties("full_back"), ["defend", "support", "attack", "automatic"]);
  assert.deepEqual(getAllowedIpDuties("central_midfielder"), ["defend", "support", "attack", "automatic"]);
  assert.deepEqual(getAllowedIpDuties("inside_forward"), ["support", "attack"]);
  assert.deepEqual(getAllowedIpDuties("deep_lying_playmaker"), ["defend", "support"]);
  assert.deepEqual(getAllowedIpDuties("pressing_forward"), ["defend", "support", "attack"]);
  assert.deepEqual(getAllowedIpDuties("poacher"), ["attack"]);
  assert.deepEqual(getAllowedIpDuties("false_nine"), ["support"]);
  assert.deepEqual(getAllowedIpDuties("wide_centre_back"), ["defend", "support", "attack"]);
  assert.deepEqual(getAllowedIpDuties("libero"), ["defend", "support"]);
});

test("out-of-possession duties are targeted strictly to CBs and Sweeper Keeper (Option A)", () => {
  assert.deepEqual(getAllowedOopDuties("centre_back"), ["defend", "stopper", "cover"]);
  assert.deepEqual(getAllowedOopDuties("central_defender"), ["defend", "stopper", "cover"]);
  assert.deepEqual(getAllowedOopDuties("ball_playing_defender"), ["defend", "stopper", "cover"]);
  assert.deepEqual(getAllowedOopDuties("libero"), ["defend", "stopper", "cover"]);
  assert.deepEqual(getAllowedOopDuties("sweeper_keeper"), ["defend", "support", "attack"]);

  // Other OOP roles stay uncluttered
  assert.deepEqual(getAllowedOopDuties("full_back"), []);
  assert.deepEqual(getAllowedOopDuties("wide_worker"), []);
  assert.deepEqual(getAllowedOopDuties("pressing_forward"), []);
  assert.deepEqual(getAllowedOopDuties("anchor"), []);
  assert.deepEqual(getAllowedOopDuties("defensive_midfielder"), []);
});

test("automatic duty resolves cleanly from team mentality", () => {
  assert.equal(resolveAutomaticIpDuty(25), "defend");
  assert.equal(resolveAutomaticIpDuty(50), "support");
  assert.equal(resolveAutomaticIpDuty(78), "attack");

  const autoLow = getDutyDisplay("automatic", 30);
  assert.equal(autoLow.code, "AU");
  assert.equal(autoLow.resolved, "defend");
  assert.match(autoLow.full, /Defend/);

  const autoHigh = getDutyDisplay("automatic", 75);
  assert.equal(autoHigh.resolved, "attack");
  assert.match(autoHigh.full, /Attack/);
});

test("active IP and OOP duties fall back to role defaults when unset or invalid", () => {
  const basePlan = { role: "full_back", oop_role: null, instructions: {} as never } as SlotPlan;
  assert.equal(getActiveIpDuty(basePlan, "full_back", "LB"), getDefaultIpDuty("full_back", "LB"));

  const atkPlan: SlotPlan = { ...basePlan, ip_duty: "attack" };
  assert.equal(getActiveIpDuty(atkPlan, "full_back", "LB"), "attack");

  // Invalid duty for Poacher falls back to Attack
  const invalidPoacher: SlotPlan = { role: "poacher", oop_role: null, ip_duty: "defend", instructions: {} as never };
  assert.equal(getActiveIpDuty(invalidPoacher, "poacher", "ST"), "attack");

  // CB OOP duty supports stopper/cover; non-CB returns null
  const cbPlan: SlotPlan = { role: "central_defender", oop_role: null, oop_duty: "cover", instructions: {} as never };
  assert.equal(getActiveOopDuty(cbPlan, "central_defender"), "cover");
  assert.equal(getActiveOopDuty(atkPlan, "full_back"), null);
});

test("duty instructions, descriptions, and arrows differ meaningfully per duty", () => {
  const fbDef = getDutyInstructions("full_back", "ip", "defend");
  const fbAtk = getDutyInstructions("full_back", "ip", "attack");
  assert.ok(fbDef.includes("Hold Position"));
  assert.ok(fbAtk.includes("Get Further Forward"));
  assert.notDeepEqual(fbDef, fbAtk);

  const cbStop = getDutyInstructions("central_defender", "oop", "stopper");
  const cbCov = getDutyInstructions("central_defender", "oop", "cover");
  assert.ok(cbStop.some((s) => s.includes("Step Out")));
  assert.ok(cbCov.some((s) => s.includes("Drop Deeper")));

  assert.match(getDutyDescription("central_defender", "oop", "cover"), /Cover duty/i);
  assert.match(getDutyDescription("sweeper_keeper", "oop", "attack"), /Attack duty/i);

  const fbRole = V4_PREVIEW_CATALOGUE.roles.find((r) => r.role === "full_back");
  const arrDef = getDutyArrows(fbRole, "ip", "defend");
  const arrAtk = getDutyArrows(fbRole, "ip", "attack");
  assert.ok(arrAtk[0][0] > arrDef[0][0], "Attack arrow extends further forward than Defend arrow");
});

test("computeDutyBalance counts outfield IP duties and flags exposed rest-defence", () => {
  const slots: Slot[] = [
    { position: "GK", x: 0.08, y: 0.5 },
    { position: "LB", x: 0.28, y: 0.15 },
    { position: "CB", x: 0.24, y: 0.38 },
    { position: "CB", x: 0.24, y: 0.62 },
    { position: "RB", x: 0.28, y: 0.85 },
    { position: "DM", x: 0.42, y: 0.5 },
    { position: "CM", x: 0.56, y: 0.34 },
    { position: "CM", x: 0.56, y: 0.66 },
    { position: "LW", x: 0.75, y: 0.18 },
    { position: "RW", x: 0.75, y: 0.82 },
    { position: "ST", x: 0.84, y: 0.5 },
  ];
  const make = (role: string, ip_duty: SlotPlan["ip_duty"]): SlotPlan => ({
    role,
    oop_role: null,
    ip_duty,
    instructions: {} as never,
  });
  const balanced = computeDutyBalance(
    [
      make("goalkeeper", "defend"),
      make("full_back", "support"),
      make("central_defender", "defend"),
      make("ball_playing_defender", "defend"),
      make("full_back", "defend"),
      make("defensive_midfielder", "defend"),
      make("box_to_box", "support"),
      make("mezzala", "attack"),
      make("inside_forward", "attack"),
      make("winger", "support"),
      make("advanced_forward", "attack"),
    ],
    slots,
    V4_PREVIEW_CATALOGUE,
    50,
  );
  assert.equal(balanced.defend, 4);
  assert.equal(balanced.support, 3);
  assert.equal(balanced.attack, 3);
  assert.equal(balanced.tone, "good");

  const reckless = computeDutyBalance(
    [
      make("goalkeeper", "defend"),
      make("wing_back", "attack"),
      make("wide_centre_back", "attack"),
      make("central_defender", "defend"),
      make("wing_back", "attack"),
      make("defensive_midfielder", "support"),
      make("mezzala", "attack"),
      make("mezzala", "attack"),
      make("inside_forward", "attack"),
      make("winger", "attack"),
      make("advanced_forward", "attack"),
    ],
    slots,
    V4_PREVIEW_CATALOGUE,
    75,
  );
  assert.equal(reckless.tone, "warn");
});
