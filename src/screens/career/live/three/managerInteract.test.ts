import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import type { Id, TeamSheet } from "../../../../types";
import {
  assistantPosition,
  buildMatchInteractables,
  findFocusedInteractable,
  fourthOfficialPosition,
  type TouchlineNpcSnapshot,
  type WorldInteractable,
} from "./managerInteract";

function makeTeam(name: string, shortName: string, managerName: string): TeamSheet {
  return {
    id: name,
    name,
    short_name: shortName,
    manager_name: managerName,
    kit: { primary: "#cc1122", secondary: "#ffffff", trim: "#111111" },
    away_kit: { primary: "#1144aa", secondary: "#eeeeee", trim: "#ffcc00" },
    formation: "4-3-3",
    starters: [],
    bench: [],
  } as unknown as TeamSheet;
}

function makeFixture(L = 105, W = 68) {
  const slots: Id[] = [];
  const coords: { xm: number; ym: number }[] = [];
  const people = new Map<Id, { name: string; number: number; natural_position: string }>();

  for (let i = 0; i < 22; i++) {
    const id = `p-${i}` as Id;
    slots.push(id);
    coords.push({
      xm: i < 11 ? 30 + (i % 5) * 8 : 65 + ((i - 11) % 5) * 6,
      ym: 20 + Math.floor((i % 11) / 3) * 14,
    });
    people.set(id, {
      name: `Player ${i + 1}`,
      number: (i % 11) + 1,
      natural_position: i % 11 === 0 ? "GK" : "CM",
    });
  }

  const f = {
    L,
    W,
    slots,
    coords,
    viewFrame: 120,
    fps: 20,
  };

  const actors = {
    officials: {
      refX: 52.5,
      refY: 36,
      ar1X: 52.5,
      ar2X: 55.0,
    },
  };

  const teams: [TeamSheet, TeamSheet] = [
    makeTeam("Northgate United", "NOR", "A. Vance"),
    makeTeam("Westport Athletic", "WES", "M. Silva"),
  ];

  const touchlineNpcs: TouchlineNpcSnapshot = {
    fourthOfficial: { ...fourthOfficialPosition(L, W), y: 1.55 },
    assistants: [
      { team: 0, ...assistantPosition(L, W, 0), y: 1.55 },
      { team: 1, ...assistantPosition(L, W, 1), y: 1.55 },
    ],
    subs: [
      {
        team: 0,
        playerId: "sub-h1" as Id,
        name: "K. Okafor",
        number: 18,
        position: "RW",
        x: L * 0.5 - 10,
        y: 1.15,
        z: W + 4.35,
        warming: false,
      },
      {
        team: 0,
        playerId: "sub-h2" as Id,
        name: "T. Lindqvist",
        number: 22,
        position: "ST",
        x: L * 0.5 - 16,
        y: 1.5,
        z: W + 2.35,
        warming: true,
      },
      {
        team: 1,
        playerId: "sub-a1" as Id,
        name: "R. Mendes",
        number: 19,
        position: "CM",
        x: L * 0.5 + 10,
        y: 1.15,
        z: W + 4.35,
        warming: false,
      },
    ],
    ballBoys: [
      { x: L * 0.24, y: 1.15, z: W + 4.25 },
      { x: L * 0.76, y: 1.15, z: W + 4.25 },
    ],
  };

  return { f, actors, teams, people, touchlineNpcs };
}

test("fourthOfficialPosition and assistantPosition sit clear of the pitch touchline", () => {
  const L = 105;
  const W = 68;
  const fo = fourthOfficialPosition(L, W);
  assert.equal(fo.x, L * 0.5);
  assert.ok(fo.z > W + 2.5 && fo.z < W + 4.5, "fourth official sits on the touchline apron");

  const homeAsst = assistantPosition(L, W, 0);
  const awayAsst = assistantPosition(L, W, 1);
  assert.ok(homeAsst.x < fo.x - 10, "home assistant stands on the home dugout flank");
  assert.ok(awayAsst.x > fo.x + 10, "away assistant stands on the away dugout flank");
  assert.ok(homeAsst.z > W + 2.5 && awayAsst.z > W + 2.5);
});

test("buildMatchInteractables includes all Phase 1 NPC categories for userSide 0 and 1", () => {
  const { f, actors, teams, people, touchlineNpcs } = makeFixture();

  const homeList = buildMatchInteractables(f, actors, teams, 0, people, touchlineNpcs);
  const homeKinds = new Set(homeList.map((item) => item.kind));
  for (const kind of [
    "fourth_official",
    "staff",
    "sub",
    "their_manager",
    "their_bench",
    "linesman",
    "referee",
    "ball_boys",
    "our_fans",
    "their_fans",
    "pitch_player",
  ] as const) {
    assert.ok(homeKinds.has(kind), `expected kind ${kind} for home manager`);
  }

  // Only home subs (2) and home starters (11) should be exposed as friendly subs/players
  const homeSubs = homeList.filter((i) => i.kind === "sub");
  assert.equal(homeSubs.length, 2);
  assert.equal(homeSubs.find((s) => s.playerId === "sub-h2")?.warming, true);
  assert.equal(homeSubs.find((s) => s.playerId === "sub-h1")?.warming, false);

  const homePitch = homeList.filter((i) => i.kind === "pitch_player");
  assert.equal(homePitch.length, 11);
  assert.equal(homeList.find((i) => i.kind === "their_manager")?.label, "M. Silva");

  // Away manager perspective flips friendly subs, staff, opponent manager, and pitch players
  const awayList = buildMatchInteractables(f, actors, teams, 1, people, touchlineNpcs);
  const awaySubs = awayList.filter((i) => i.kind === "sub");
  assert.equal(awaySubs.length, 1);
  assert.equal(awaySubs[0].playerId, "sub-a1");
  assert.equal(awayList.find((i) => i.kind === "their_manager")?.label, "A. Vance");
  const awayPitch = awayList.filter((i) => i.kind === "pitch_player");
  assert.equal(awayPitch.length, 11);
  assert.equal(awayPitch[0].playerId, "p-11");
});

test("findFocusedInteractable selects aligned NPC, rejects behind/out-of-range, and prioritizes NPCs over stands", () => {
  const cam = new T.PerspectiveCamera(62, 16 / 9, 0.2, 300);
  cam.position.set(43, 1.72, 70.6);
  cam.lookAt(52.5, 1.55, 71.15);
  cam.updateMatrixWorld(true);
  cam.updateProjectionMatrix();

  const targets: WorldInteractable[] = [
    {
      id: "confront:fourth_official",
      kind: "fourth_official",
      label: "Fourth Official",
      role: "Match Official",
      x: 52.5,
      y: 1.55,
      z: 71.15,
      maxDist: 28,
      maxAngle: 0.24,
      confrontTarget: "fourth_official",
    },
    {
      id: "behind",
      kind: "staff",
      label: "Behind Manager",
      role: "Bench Staff",
      x: 35,
      y: 1.55,
      z: 71.15,
      maxDist: 25,
      maxAngle: 0.26,
    },
    {
      id: "too-far",
      kind: "sub",
      label: "Far Sub",
      role: "Sub",
      x: 88,
      y: 1.55,
      z: 73.2,
      maxDist: 24,
      maxAngle: 0.25,
    },
    {
      id: "confront:our_fans",
      kind: "our_fans",
      label: "Home Fans",
      role: "Home Support",
      x: 54,
      y: 1.6,
      z: 71.25,
      maxDist: 32,
      maxAngle: 0.34,
      confrontTarget: "our_fans",
    },
  ];

  const hit = findFocusedInteractable(cam, targets);
  assert.ok(hit, "should lock onto Fourth Official directly ahead");
  assert.equal(hit.target.id, "confront:fourth_official");
  assert.ok(hit.distance > 9 && hit.distance < 10.5);
  assert.ok(hit.screenX > 0.45 && hit.screenX < 0.55, "centered horizontally");
  assert.ok(hit.screenY > 0.45 && hit.screenY < 0.55, "centered vertically");

  // Looking straight up into the sky should focus nothing
  cam.lookAt(43, 40, 70.6);
  cam.updateMatrixWorld(true);
  assert.equal(findFocusedInteractable(cam, targets), null);

  // Out-of-range alone should return null
  cam.lookAt(88, 1.55, 73.2);
  cam.updateMatrixWorld(true);
  assert.equal(
    findFocusedInteractable(cam, [targets[2]]),
    null,
    "rejects targets beyond maxDist",
  );
});
