import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import type { MatchEvent } from "../../../../types";
import { matchPulse, type CrowdCue } from "./atmosphere";
import { expressions, portraits, spectatorGeometry } from "./crowdGeometry";
import { perEnd, poseIndex, reaction, temperament, unlike } from "./crowdPoses";
import { bone, crowdRig, otherSide } from "./crowdRig";
import { presets } from "./quality";
import { hybridCrowd, pairSeats, seats } from "./supporters";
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

test("a chant never leaves supporters hovering half out of their seats", () => {
  for (const fan of people.slice(0, perEnd)) {
    let between = 0;
    for (let i = 0; i < 24 * 20; i++) {
      const { up } = reaction(fan, i / 20, [], 0);
      between = up > 0.07 && up < 0.93 ? between + 1 : 0;
      assert.ok(between < 22, `seat ${fan.section} suspended for over a second`);
    }
  }
});

test("a goal interrupting a chant doesn't drop the losing end into its seats in one frame", () => {
  const rig = crowdRig(), previous = new Float32Array(2 * perEnd);
  let largest = 0;
  for (let tick = 0; tick <= 90; tick++) {
    const age = tick / 60, p = atGoal(age);
    rig.sample(5640 + age, p.crowd, 0, p.teams);
    for (let i = perEnd; i < 2 * perEnd; i++) {
      const height = joint(rig, i, bone.body).y;
      if (tick) largest = Math.max(largest, Math.abs(height - previous[i]));
      previous[i] = height;
    }
  }
  rig.texture.dispose();
  assert.ok(largest > 0 && largest < 0.049, String(largest));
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

const scored = (minute: number, team = 0): MatchEvent => ({
  frame: minute * 600, minute: Math.min(minute, 90), stoppage: Math.max(0, minute - 90), team,
  kind: { type: "goal", scorer: 8, assist: null, penalty: false, own_goal: false },
});
const winner = [scored(94)];
function atGoal(age: number, goals = winner) {
  const frame = goals[goals.length - 1].frame + age * 10;
  const { crowd, matchday } = matchPulse(goals, frame, 10, []);
  const poses = people.map(f => reaction(f, frame / 10, crowd, 0, matchday.teams));
  return { crowd, teams: matchday.teams, home: poses.slice(0, perEnd), away: poses.slice(perEnd) };
}

test("an eruption has individual jumps, shared chants and distinct reactions at the other end", () => {
  const early = atGoal(1.5, [scored(14)]), late = atGoal(1.5);
  const airborne = (poses: typeof late.home) => poses.filter(p => (p.movement?.flight ?? 0) > 0.025).length;
  assert.ok(airborne(late.home) > airborne(early.home) + perEnd * 0.12);
  assert.ok(airborne(late.home) < perEnd * 0.65);
  assert.equal(airborne(late.away), 0);
  for (const key of ["crown", "cover", "temple"] as const) {
    assert.ok(late.away.some(p => (p.movement?.[key] ?? 0) > 0.8));
    assert.ok(late.home.every(p => !p.movement?.[key]));
  }
  assert.ok(late.away.some(p => Math.abs(p.movement?.shake ?? 0) > 0.1));
  const celebration = atGoal(3.5).home;
  for (const key of ["high", "link", "scarf"] as const) assert.ok(celebration.some(p => p.movement?.[key] === 1));
  const wave = atGoal(5.5).home;
  assert.ok(wave.some(p => (p.movement?.chorus ?? 0) > 0.6) && wave.some(p => !p.movement?.chorus));
  assert.ok(atGoal(7).home.every(p => (p.movement?.chorus ?? 0) > 0.55));
  assert.ok(atGoal(30).home.every(p => !p.movement));
  const loss = [scored(15, 1), scored(23, 1), scored(45, 1), scored(78, 1), scored(94)];
  assert.ok(atGoal(1.5, loss).home.every(p => !p.movement));
  const pursuit = atGoal(2.5, [scored(15, 1), scored(23, 1), scored(68)]);
  assert.ok(pursuit.home.every(p => !p.movement?.paired && !p.movement?.scarf && !p.movement?.flight));
});

test("pairing respects the direction of a row, empty seats, steps, rival supporters and early departures", () => {
  function neighbours(dx: number, dz = 0, dy = 0, team = 0, seed = 0.045) {
    const row = seats();
    row.matrices.push(new T.Matrix4().makeScale(0.6, 1, 1), new T.Matrix4().makeScale(0.6, 1, 1).setPosition(dx, dy, dz));
    const attr = new T.InstancedBufferAttribute(new Float32Array([9, 0, 0.02, 1, 14, team, seed, 1]), 4);
    pairSeats(row, attr);
    return [attr.getX(0), attr.getX(1)];
  }
  assert.deepEqual(neighbours(0.56), [2, 3]);
  assert.deepEqual(neighbours(-0.56), [3, 2]);
  assert.deepEqual(neighbours(-0.56, 0.08), [1, 0]);
  for (const width of [0.7, 0.84]) {
    const [left, right] = neighbours(width);
    assert.equal(people[left].partner, 1);
    assert.equal(people[right].partner, -1);
    assert.ok(people[left].highFive && people[right].highFive);
    assert.equal(people[left].extraReach + 0.56, width);
  }
  for (const pair of [neighbours(1.12), neighbours(0.56, 0, 0.3), neighbours(0.56, 0, 0, 1),
    neighbours(0.56, 0, 0, 0, 0.001), neighbours(0.56, 0.75)]) assert.deepEqual(pair, [9, 14]);
});

test("neighbours meet palms and separate at each reach, and the linked pair rocks together", () => {
  const rig = crowdRig();
  const pairs = people.flatMap((person, i) => person.partner === 1 && person.highFive && !person.team
    ? [{ i, span: 0.56 + person.extraReach, closest: Infinity, touch: 0, separated: false }] : []);
  let linked = 0;
  for (let tick = 60; tick <= 260; tick++) {
    const age = tick / 60, p = atGoal(age);
    rig.sample(5640 + age, p.crowd, 0, p.teams);
    for (const pair of pairs) {
      const { i, span } = pair;
      assert.equal(p.home[i].movement!.five, p.home[i + 1].movement!.five);
      const gap = joint(rig, i, bone.hand + otherSide).distanceTo(joint(rig, i + 1, bone.hand).add(new T.Vector3(span, 0, 0)));
      pair.closest = Math.min(pair.closest, gap);
      if (gap < 0.067) pair.touch++;
      if (pair.touch && gap > 0.28) pair.separated = true;
    }
    if (p.home[0].movement?.link === 1) {
      assert.equal(p.home[1].movement?.link, 1);
      assert.ok(Math.abs(joint(rig, 0, bone.body).y - joint(rig, 1, bone.body).y) < 0.001);
      linked++;
    }
  }
  assert.ok(linked > 45 && pairs.length === 8);
  for (const pair of pairs) assert.ok(pair.closest > 0.04 && pair.touch > 2 && pair.separated, JSON.stringify(pair));
  rig.texture.dispose();
});

test("jumpers gather, leave the ground with both feet, land and recover without limb pops or seek history", () => {
  const rig = crowdRig();
  const { data, width } = rig.texture.image;
  const last = data.slice();
  let top = 0, largest = 0, landings = 0;
  for (let tick = 0; tick < 270; tick++) {
    const age = tick / 60, p = atGoal(age);
    rig.sample(5640 + age, p.crowd, 0, p.teams);
    for (let i = 0; i < perEnd; i++) {
      const left = joint(rig, i, bone.boot), right = joint(rig, i, bone.boot + otherSide);
      const rise = (p.home[i].movement?.flight ?? 0);
      top = Math.max(top, rise);
      assert.ok(Math.min(left.y, right.y) >= -0.35001 + rise);
      if ((p.home[i].movement?.compression ?? 0) > 0.06 && age > 1.4) landings++;
      for (const offset of [0, otherSide]) {
        const at = (jointIndex: number) => joint(rig, i, jointIndex + offset);
        assert.ok(Math.abs(at(bone.shin).distanceTo(at(bone.boot)) - 0.411) < 1e-5);
        assert.ok(Math.abs(at(bone.lower).distanceTo(at(bone.hand)) - 0.261) < 1e-5);
        const j = i * width * 4 + (bone.lower + offset) * 12;
        if (tick) largest = Math.max(largest, Math.hypot(data[j + 3] - last[j + 3], data[j + 7] - last[j + 7], data[j + 11] - last[j + 11]));
      }
    }
    last.set(data);
  }
  assert.ok(top > 0.13 && top < 0.21 && landings > 0);
  assert.ok(largest < 0.11, String(largest));
  const sample = () => {
    const p = atGoal(6.125);
    assert.ok(rig.sample(5646.125, p.crowd, 0, p.teams));
    return data.slice();
  };
  const saved = sample();
  assert.equal(rig.sample(19.1, [], 0), false);
  assert.deepEqual(saved, sample());
  rig.texture.dispose();
});
