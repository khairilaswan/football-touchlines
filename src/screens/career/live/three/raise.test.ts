import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as T from "three";
import { skeleton } from "./athlete";
import { parseAthlete, type AthleteMeta } from "./athleteModel";
import { groundElbow, shrug } from "./ik";
import { RAISED, RAISE_FROM, RAISE_ROW, lifting, raiseTable, raising } from "./raise";
import wardrobe from "../../../../talk/press3d/maps/wardrobe.json";

const read = (path: string) => {
  const file = readFileSync(new URL(path, import.meta.url));
  return file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer;
};
const meta: AthleteMeta = JSON.parse(readFileSync(new URL("./maps/athlete/athlete.json", import.meta.url), "utf8"));
const at = (b: T.Bone) => new T.Vector3().setFromMatrixPosition(b.matrixWorld);

test("arms are as long as those of real people, his and hers", () => {
  // De Leva (1996): shares of the height, from the shoulder to the elbow and on to the wrist.
  for (const [config, arms, height, upper, fore] of [
    [meta.config, meta.arms, 1.763, 0.1618, 0.1545],
    [wardrobe.woman.config as AthleteMeta["config"], wardrobe.woman.arms, 1.755, 0.1586, 0.1523],
  ] as const) {
    const { bones } = skeleton(config, arms);
    bones[0].updateMatrixWorld(true);
    for (const k of [6, 12]) {
      assert.ok(Math.abs(at(bones[k]).distanceTo(at(bones[k + 1])) / height - upper) < 0.003);
      assert.ok(Math.abs(at(bones[k + 1]).distanceTo(at(bones[k + 2])) / height - fore) < 0.003);
    }
  }
});

test("a longer arm stretches the skin along the bone and leaves the rest of the body alone", () => {
  const { geometry } = parseAthlete(meta, read("./maps/athlete/athlete.bin"));
  const mesh = new T.SkinnedMesh(geometry(0, -1), new T.MeshBasicMaterial()),
    rig = skeleton(meta.config, meta.arms);
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  mesh.updateMatrixWorld(true);
  const from = mesh.geometry.getAttribute("position"),
    bones = mesh.geometry.getAttribute("skinIndex"),
    weights = mesh.geometry.getAttribute("skinWeight"),
    v = new T.Vector3();
  const moved = (i: number) => mesh.getVertexPosition(i, v).sub(new T.Vector3().fromBufferAttribute(from, i));
  for (let i = 0; i < from.count; i += 7) {
    const on = [0, 1, 2, 3].filter((k) => weights.getComponent(i, k) > 0).map((k) => bones.getComponent(i, k));
    if (on.every((b) => ![6, 7, 8, 12, 13, 14].includes(b))) assert.ok(moved(i).length() < 1e-4, `vertex ${i}`);
    // The hand keeps its size and moves down as a whole.
    if (on.every((b) => b === 8 || b === 14)) assert.ok(Math.abs(moved(i).y + 0.0366) < 2e-4, `hand ${v.y}`);
  }
});

test("an arm is in the pose that it points to, and one that hangs is in none", () => {
  const { bones } = skeleton(meta.config, meta.arms),
    arms = lifting(meta.config),
    to = arms.raised;
  const share = (pitch: number, out: number) => {
    for (const side of [-1, 1]) {
      const collar = bones[side === 1 ? 19 : 18], arm = bones[side === 1 ? 12 : 6];
      collar.rotation.set(0, 0, 0);
      arm.rotation.set(pitch, 0, side * out, "ZXY");
      shrug(collar, arm, side);
    }
    raising(bones, arms);
    assert.ok(to[0].clone().sub(to[1]).length() < 1e-6, "both sides alike");
    return to[1].toArray();
  };
  assert.ok(share(0, 0.08).every((v) => v < 0.001));
  for (const [k, pose] of ([[0, 1.5], [-0.35, 2.1], [-0.2, 2.6], [-1.5, 0.05]] as const).entries()) {
    const shares = share(...pose);
    assert.ok(shares[k] > 0.9, `${RAISED[k]}: ${shares}`);
  }
  // No pose counts for more than it was made for, and nothing jumps on the way up.
  let last = share(0, 0);
  for (let out = 0; out < 3; out += 0.05) {
    const now = share(-0.2, out);
    assert.ok(now.reduce((a, b) => a + b) < 1.001);
    assert.ok(now.every((v, k) => Math.abs(v - last[k]) < 0.12), `at ${out.toFixed(2)}`);
    last = now;
  }
});

test("the roll of an arm is measured about its own length, wherever it points", () => {
  const { bones } = skeleton(meta.config, meta.arms),
    arms = lifting(meta.config),
    down = new T.Vector3(0, -1, 0);
  for (const to of [[0, -1, 0], [1, 0.1, 0.2], [0.8, 0.5, 0.3], [0.2, 0, 1]])
    for (const roll of [-1.2, 0, 0.7, 2]) {
      bones[12].quaternion.setFromUnitVectors(down, new T.Vector3(...to).normalize()).multiply(new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 1, 0), roll));
      raising(bones, arms);
      assert.ok(Math.abs(arms.rolled[1].w - roll) < 1e-6, `${to}: ${arms.rolled[1].w} for ${roll}`);
    }
  // The joints that the shader turns a sleeve back about
  const rest = skeleton(meta.config).bones;
  rest[0].updateMatrixWorld(true);
  assert.ok(new T.Vector3(...arms.rolled[0].toArray().slice(0, 3)).distanceTo(at(rest[6])) < 1e-6);
  assert.ok(new T.Vector3(...arms.rolled[1].toArray().slice(0, 3)).distanceTo(at(rest[12])) < 1e-6);
});

test("every row of the tables belongs to a vertex near a shoulder", () => {
  const { position, count } = meta,
    places = new Float32Array(read("./maps/athlete/athlete.bin"), position, count * 3),
    file = read("./maps/athlete/raise.bin"),
    face = new T.BufferAttribute(new Uint16Array(count), 1),
    table = raiseTable(file, face);
  const rows = file.byteLength / RAISE_ROW;
  assert.equal(rows, Math.floor(rows));
  let used = 0;
  for (let i = 0; i < count; i++) {
    if (face.getX(i) < RAISE_FROM) continue;
    used++;
    assert.ok(Math.hypot(Math.abs(places[i * 3]) - 0.1995, places[i * 3 + 1] - 0.439) < 0.42, `vertex ${i}`);
  }
  assert.equal(used, rows);
  assert.ok((table.image.data as Uint16Array).length >= rows * 8 * RAISED.length);
  const clothes = readFileSync(new URL("../../../../talk/press3d/maps/raise.bin", import.meta.url));
  let end = 0;
  for (const [name, g] of Object.entries(wardrobe.garments) as [string, { raise?: { offset: number; size: number } }][]) {
    assert.equal(!!g.raise, !name.endsWith("trousers"), name);
    if (g.raise) {
      assert.equal(g.raise.offset, end, name);
      end += g.raise.size;
    }
  }
  assert.equal(end, clothes.length);
});

test("an elbow that passes underneath a fallen keeper does not jump to the other side", () => {
  const { bones } = skeleton(meta.config, meta.arms),
    [arm, elbow, wrist] = [bones[12], bones[13], bones[14]];
  let last: T.Quaternion | undefined;
  for (let roll = -0.5; roll <= 0.5; roll += 0.002) {
    // The shoulder low over the grass, and the elbow swinging past below it
    for (const b of bones) b.quaternion.identity();
    arm.quaternion.setFromEuler(new T.Euler(0.75, 0, roll, "ZXY"));
    elbow.rotation.x = -1.5;
    bones[0].position.set(0, 0, 0);
    bones[0].updateMatrixWorld(true);
    bones[0].position.y = 0.24 - at(arm).y;
    bones[0].updateMatrixWorld(true);
    const lift = groundElbow(arm, elbow, wrist);
    assert.ok(lift <= 0 && lift > -0.05, `gives way by ${lift}`);
    assert.ok(at(elbow).y - lift > 0.05, "elbow on the grass");
    if (last) assert.ok(arm.quaternion.angleTo(last) < 0.1, `at ${roll.toFixed(2)}`);
    last = arm.quaternion.clone();
  }
});
