import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { skeleton } from "../three/athlete";
import type { AthleteMeta } from "../three/athleteModel";
import type { AthleteSurface } from "../three/athleteSurface";
import { fitRig, identity } from "../three/identity";
import { attendant, business } from "./equipment";
import { Attention, type Activity } from "./roomLife";
import { Sitter } from "./sitting";

const meta = JSON.parse(readFileSync(new URL("../three/maps/athlete/athlete.json", import.meta.url), "utf8")) as AthleteMeta;

function actor(activity: Activity, standing = false, seed = 0.3) {
  const mesh = new T.SkinnedMesh();
  const rig = skeleton(meta.config);
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  mesh.morphTargetDictionary = {};
  const profile = identity(14, undefined, undefined, meta);
  fitRig(mesh, profile, false, true);
  const surface = { animate() {}, attend() {}, grip: new T.Vector2() } as unknown as AthleteSurface;
  const sitter = new Sitter({ place: 3, x: 0, z: -3.9, yaw: 0, id: 14 }, rig.bones, profile, surface, { played: 2700 },
    { standing, seed, activity, leading: false, turn: 0, strain: 0.5 });
  const room = { seat: 0.505, manager: new T.Vector3(0, 1.66, 3), time: 0, attention: new Attention() };
  const kit = new T.Group();
  const man = { sitter, mesh, surface, profile };
  const pose = business(kit, man, undefined, "#992611");
  function advance(time: number, quiet = false, still = false) {
    const dt = time - room.time;
    room.time = time;
    room.attention.update(time, quiet);
    sitter.step(dt, room, still);
    pose(still ? 0 : time);
  }
  return { ...man, b: rig.bones, kit, advance };
}

test("a drink meets the lips then drops below the chest during the talk", () => {
  const { b, kit, advance } = actor("drink");
  const bottle = kit.children[0];
  advance(0);
  const tip = new T.Vector3(0, 0.143, 0);
  const lip = new T.Vector3(0, 0.014, 0.145);
  assert.ok(bottle.localToWorld(tip).distanceTo(b[2].localToWorld(lip)) < 0.025);
  let last = bottle.position.clone();
  for (let n = 1; n <= 40; n++) {
    advance(n / 30, true);
    assert.ok(bottle.position.distanceTo(last) < 0.085);
    last = bottle.position.clone();
  }
  assert.ok(bottle.position.y < b[16].getWorldPosition(new T.Vector3()).y + 0.06);
});

test("a standing celebration keeps fists on their own sides and feet near the floor", () => {
  const { b, advance } = actor("roar", true);
  for (let frame = 0; frame < 80; frame++) {
    advance(frame / 30);
    const left = b[8].getWorldPosition(new T.Vector3()), right = b[14].getWorldPosition(new T.Vector3());
    assert.ok(right.x > left.x);
    for (const i of [5, 11]) {
      const y = b[i].getWorldPosition(new T.Vector3()).y;
      assert.ok(y > 0 && y < 0.15);
    }
  }
});

test("a cold pack follows the patient's shin throughout a team talk", () => {
  const patient = actor("ice"), staff = actor("rest");
  const group = new T.Group();
  const treat = attendant(group, staff, patient);
  const pack = group.children[0];
  for (let i = 0; i < 100; i++) {
    patient.advance(i / 30, i > 15);
    treat(i / 30);
    const local = patient.b[10].worldToLocal(pack.position.clone());
    assert.ok(local.distanceTo(new T.Vector3(0, -0.09, 0.092)) < 0.001);
    assert.ok(staff.b.every((bone) => bone.matrixWorld.elements.every(Number.isFinite)));
  }
});

test("reduced motion keeps idle gestures fixed while still showing different poses", () => {
  const poses: number[] = [];
  for (const action of ["wipe", "stretch", "chat", "pads", "boots", "applaud", "roar", "angry", "disbelief"] as const) {
    const { b, advance } = actor(action, ["stretch", "roar", "angry"].includes(action));
    advance(0, false, true);
    const wrist = b[14].getWorldPosition(new T.Vector3());
    poses.push(wrist.y);
    advance(1, false, true);
    assert.ok(b[14].getWorldPosition(new T.Vector3()).distanceTo(wrist) < 0.0001, action);
  }
  assert.ok(Math.max(...poses) - Math.min(...poses) > 1);
});
