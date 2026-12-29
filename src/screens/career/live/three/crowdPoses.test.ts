import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import type { MatchEvent } from "../../../../types";
import { matchPulse, type CrowdCue } from "./atmosphere";
import { expressions, portraits, spectatorGeometry } from "./crowdGeometry";
import { perEnd, poseIndex, reaction, temperament, unlike } from "./crowdPoses";
import { bone, crowdRig, otherSide } from "./crowdRig";
import { presets } from "./quality";
import { hybridCrowd, seats } from "./supporters";
import { randomStream } from "./surfaces";

const goal: CrowdCue = { type: "goal", team: 0, age: 2, release: 1 };
const people = Array.from({ length: perEnd * 2 }, (_, i) => temperament(i));

test("every portrait stays inside its atlas and adjacent seats never get identical faces", () => {
  assert.equal(portraits.length, 24);
  for (const [x, y, w, h] of portraits) {
    assert.ok(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= 1536 && y + h <= 1024);
  }
  for (const [i, [column, top, width, height]] of expressions) {
    assert.ok(i < portraits.length && column >= 0 && column < 12 && width < 192);
    assert.ok(top > 0 && top + height < 340);
  }
  const noise = randomStream(7);
  const seen = new Set<number>();
  let previous = -1;
  for (let i = 0; i < 4000; i++) {
    const fan = unlike(Math.floor(noise() * 24), previous, noise);
    assert.notEqual(fan, previous);
    seen.add((previous = fan));
  }
  assert.equal(seen.size, portraits.length);
});

test("neighbours share a chant phase, with independent reaction times, styles and tempos", () => {
  const a = poseIndex(-11, -8, 0, 0.125), b = poseIndex(-10.5, -8, 0, 0.71);
  assert.equal(people[a].section, people[b].section);
  assert.notEqual(people[a].delay, people[b].delay);
  assert.notEqual(people[a].tempo, people[b].tempo);
  assert.equal(poseIndex(-11, -8, 1, 0.125), a + perEnd);
  const home = people.slice(0, perEnd);
  const first = home.map((p) => reaction(p, 0, [{ ...goal, age: 0.43 }], 0));
  assert.ok(first.some((r) => r.roar === 0) && first.some((r) => r.roar > 0.2));
  const party = home.map((p) => reaction(p, 2, [goal], 0));
  assert.ok(party.every((r) => r.up === 1 && r.slump === 0));
  assert.ok(party.some((r) => r.clap === 1) && party.some((r) => r.roar === 1));
  const away = people.slice(perEnd).map((p) => reaction(p, 2, [goal], 0));
  assert.ok(away.every((r) => r.slump === 1 && r.roar === 0 && r.clap === 0));
  assert.ok(away.some((r) => r.up === 0) && away.some((r) => r.up === 1));
});

test("a save overlaps the shot and a restart winds the stand down without previewing later events", () => {
  const event = (frame: number, team: number, kind: MatchEvent["kind"]): MatchEvent => ({ frame, team, kind, minute: 20, stoppage: 0 });
  const events = [
    event(10, 0, { type: "shot", player: 4, xg: 0.1, on_target: true }),
    event(15, 1, { type: "save", keeper: 9 }),
    event(44, 0, { type: "goal", scorer: 4, assist: null, penalty: false, own_goal: false }),
    event(82, 2, { type: "kickoff" }),
  ];
  const at = (frame: number) => matchPulse(events, frame, 10, 20).crowd;
  assert.deepEqual(at(9), []);
  assert.deepEqual(at(12).map((c) => c.type), ["shot"]);
  assert.deepEqual(at(15).map((c) => c.type), ["shot", "save"]);
  for (const p of people) {
    assert.deepEqual(reaction(p, 1.5, at(15), 0), reaction(p, 1.5, at(15).slice(0, 1), 0));
    assert.deepEqual(reaction(p, 8.2, at(82), 0), reaction(p, 8.2, [{ ...goal, age: 3.8 }], 0));
    assert.deepEqual(reaction(p, 9.7, at(97), 0), reaction(p, 9.7, [], 0));
  }
  assert.deepEqual(at(260), []);
});

test("bookings draw protests from the penalised side, substitutions draw applause", () => {
  const protest = { ...goal, type: "red" as const };
  const sub = { ...goal, type: "substitution" as const };
  assert.ok(people.slice(0, perEnd).every((p) => reaction(p, 3, [protest], 0).appeal === 0));
  assert.ok(people.slice(perEnd).some((p) => reaction(p, 3, [protest], 0).appeal > 0.5));
  assert.ok(people.slice(0, perEnd).some((p) => reaction(p, 3, [sub], 0).clap > 0.6));
});

function joint(rig: ReturnType<typeof crowdRig>, i: number, joint: number) {
  const { data, width } = rig.texture.image;
  const offset = i * width * 4 + joint * 12;
  return new T.Vector3(data[offset + 3], data[offset + 7], data[offset + 11]);
}

test("fans rise with planted feet, constant limb lengths and continuous elbows, including fractional replay frames", () => {
  const rig = crowdRig();
  const previous = new Map<number, T.Vector3>();
  let biggest = 0;
  for (let tick = 0; tick <= 100; tick++) {
    const age = tick / 60;
    rig.sample(18 + age, [{ ...goal, type: "shot", age: age + 0.25 }, { ...goal, age }], 0);
    for (let i = 0; i < perEnd * 2; i++) {
      for (const side of [0, otherSide]) {
        const at = (name: number) => joint(rig, i, name + side);
        const elbow = at(bone.lower), wrist = at(bone.hand), knee = at(bone.shin), foot = at(bone.boot);
        assert.ok(Math.abs(foot.y + 0.35) < 1e-5);
        assert.ok(Math.abs(elbow.distanceTo(at(bone.upper)) - 0.298) < 1e-5);
        assert.ok(Math.abs(elbow.distanceTo(wrist) - 0.261) < 1e-5);
        assert.ok(Math.abs(knee.distanceTo(at(bone.thigh)) - 0.413) < 1e-5);
        assert.ok(Math.abs(knee.distanceTo(foot) - 0.411) < 1e-5);
        const key = 2 * i + Number(side > 0);
        const last = previous.get(key);
        if (last) biggest = Math.max(biggest, last.distanceTo(elbow));
        previous.set(key, elbow);
      }
    }
  }
  assert.ok(biggest > 0.005 && biggest < 0.11, String(biggest));
  const original = rig.texture.image.data.slice();
  rig.sample(6, [], 1);
  rig.sample(18 + 100 / 60, [{ ...goal, type: "shot", age: 100 / 60 + 0.25 }, { ...goal, age: 100 / 60 }], 0);
  assert.deepEqual(rig.texture.image.data, original);
  rig.texture.dispose();
});

test("palms approach one another and separate repeatedly in an applause cycle", () => {
  const rig = crowdRig();
  const i = people.findIndex((p) => p.team === 0 && p.style < 0.19);
  let contacts = 0, apart = true;
  for (let tick = 0; tick < 90; tick++) {
    rig.sample(2 + tick / 60, [goal], 0);
    const separation = joint(rig, i, bone.hand).distanceTo(joint(rig, i, bone.hand + otherSide));
    if (apart && separation < 0.09) {
      contacts++;
      apart = false;
    } else if (separation > 0.29) apart = true;
  }
  assert.ok(contacts >= 2);
  rig.texture.dispose();
});

test("both detail levels share seats, appearance and pose data within the preset limit", () => {
  const camera = new T.PerspectiveCamera(38, 1.7, 0.1, 800);
  const scene = new T.Scene(), group = seats();
  for (let i = 0; i < 100; i++) {
    group.matrices.push(new T.Matrix4().makeTranslation(i % 10, 0, -15));
    group.data.push(i % 24, i % 2, i / 100, 0.9);
  }
  const update = hybridCrowd(scene, seats(), [group], new T.Texture(), "blue", "red", presets.high, new T.Texture());
  const [flat, model] = scene.children as T.InstancedMesh[];
  assert.equal(flat.material, model.material);
  assert.equal(flat.instanceMatrix, model.instanceMatrix);
  for (const key of ["seat", "portrait", "skin"]) {
    assert.equal(flat.geometry.attributes[key], model.geometry.attributes[key]);
  }
  const draw = () => {
    camera.updateMatrixWorld();
    return update(1.2, 0, 1, camera, 720);
  };
  assert.equal(draw(), 100);
  camera.position.z = 140;
  assert.equal(draw(), 0);
  assert.ok(flat.visible && !model.visible);
  const simple = spectatorGeometry(false);
  assert.ok(simple.attributes.position.count <= 75);
  assert.ok(simple.attributes.normal.array.every(Number.isFinite));
  assert.ok(simple.index!.array.every((i) => i < simple.attributes.position.count));
});
