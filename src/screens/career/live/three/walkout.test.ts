import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { WALKOUT_LINEUP_END, WALKOUT_PROCESSION_END, WALKOUT_TOTAL_DURATION } from "../walkoutBeats";
import { skeleton } from "./athlete";
import { parseMotion } from "./capture";
import { fitRig, identity } from "./identity";
import { beforeKickOff, fileOrder, habits, HABITS, PACE, photoRows, placeOut } from "./walkout";

const file = readFileSync(new URL("./maps/motion/motion.bin", import.meta.url));
const motion = parseMotion(file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer);
const { config } = JSON.parse(readFileSync(new URL("./maps/athlete/athlete.json", import.meta.url), "utf8"));
const L = 105,
  W = 68,
  exit = { arch: 4.9, door: 19.5 };
const slots = Array.from({ length: 22 }, (_, i) => 101 + i * 7);

/** Both teams and the officials on the match rig, without their skins. */
function squad(modelled = true) {
  const profiles = Array.from({ length: 25 }, (_, i) => identity(slots[i] ?? -i, i < 22 ? ({ id: slots[i], height_cm: 170 + ((i * 13) % 27), attributes: {} } as never) : undefined));
  const models = profiles.map((p) => {
    const mesh = new T.SkinnedMesh(new T.BufferGeometry(), new T.MeshBasicMaterial());
    const rig = skeleton(modelled ? config : undefined);
    mesh.add(rig.bones[0]);
    mesh.bind(rig);
    mesh.boundingSphere = new T.Sphere();
    mesh.morphTargetDictionary = {};
    mesh.morphTargetInfluences = [];
    fitRig(mesh, p, false, modelled);
    return mesh;
  });
  return { models, profiles, grips: profiles.map(() => new T.Vector2()) };
}
const at = (mesh: T.SkinnedMesh, bone: number, x = 0, y = 0, z = 0) => new T.Vector3(x, y, z).applyMatrix4(mesh.skeleton.bones[bone].matrixWorld);

test("the two files walk straight out of the tunnel, side by side, and part on the grass", () => {
  const mouth = W + exit.arch;
  for (const side of [-1, 1]) {
    let before = placeOut(-14, side, L, mouth);
    for (let s = -14; s < 20; s += 0.05) {
      const now = placeOut(s, side, L, mouth);
      const step = Math.hypot(now.x - before.x, now.z - before.z);
      assert.ok(step < 0.056, `a jump of ${step} at ${s}`);
      assert.ok(now.z <= before.z);
      // Shoulder to shoulder through the arch, without touching its sides or each other.
      if (s < 0.6) assert.ok(Math.abs(now.x - L / 2) > 0.7 && Math.abs(now.x - L / 2) < 1.2);
      before = now;
    }
    assert.ok(side * (before.x - L / 2) > 3, "each team bends away to its own half");
  }
});

test("a team does many different things on the way out, and always the same ones", () => {
  const all = new Map<string, number>();
  for (let team = 0; team < 40; team++) {
    const ids = Array.from({ length: 11 }, (_, n) => 1 + team * 97 + n * 13);
    const list = habits(ids);
    assert.deepEqual(habits(ids), list);
    list.forEach(([a, b], n) => {
      assert.notEqual(a, b);
      if (n) assert.ok(!list[n - 1].includes(a), "nobody copies the player in front");
      for (const h of [a, b]) all.set(h, (all.get(h) ?? 0) + 1);
    });
    assert.ok(new Set(list.flat()).size >= 8, `${new Set(list.flat()).size} kinds`);
  }
  for (const h of HABITS) assert.ok((all.get(h) ?? 0) > 20, `${h}: ${all.get(h)}`);
});

test("the captain leads, and the picture has everybody once", () => {
  assert.deepEqual(fileOrder(4).slice(0, 3), [4, 0, 1]);
  assert.deepEqual(fileOrder(-1), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
  const heights = [1.9, 1.71, 1.95, 1.8, 1.84, 1.77, 1.79, 1.7, 1.88, 1.69, 1.83];
  const { back, front } = photoRows(heights);
  assert.equal(back.length, 6);
  assert.equal(front.length, 5);
  assert.deepEqual([...back, ...front].sort((a, b) => a - b), fileOrder(-1));
  assert.ok(back.includes(0), "the goalkeeper stands at the back");
  assert.ok(Math.min(...back.slice(1).map((n) => heights[n])) >= Math.min(...front.map((n) => heights[n])));
});

test("everybody keeps their boots on the ground and moves without a jerk", () => {
  for (const modelled of [true, false]) {
    const team = squad(modelled);
    const draw = beforeKickOff(team, modelled ? motion : undefined, L, W, [1, 2], exit);
    const last = team.models.map(() => new T.Vector3());
    let highest = 0,
      busiest = 0;
    for (let t = 0; t < WALKOUT_PROCESSION_END; t += 1 / 30) {
      draw("procession", t, slots, [3, 14]);
      let up = 0;
      team.models.forEach((mesh, i) => {
        const [root] = mesh.skeleton.bones;
        root.updateMatrixWorld(true);
        assert.ok(mesh.skeleton.bones.every((b) => Number.isFinite(b.quaternion.x + b.quaternion.w + b.position.y)), `slot ${i} at ${t}`);
        const moved = root.position.distanceTo(last[i]);
        if (t > 0 && mesh.visible) assert.ok(moved < 0.14, `slot ${i} moves ${moved} at ${t.toFixed(2)}`);
        last[i].copy(root.position);
        if (!mesh.visible) return;
        const soles = [5, 11].map((b) => at(mesh, b, 0, -0.079, 0).y);
        assert.ok(Math.min(...soles) > -0.06, `slot ${i}: ${soles}`);
        highest = Math.max(highest, Math.min(...soles));
        if ([8, 14].some((b) => at(mesh, b).y > at(mesh, 2).y - 0.12)) up++;
      });
      busiest = Math.max(busiest, up);
    }
    // Somebody leaves the ground, and several people have a hand up at once.
    if (modelled) assert.ok(highest > 0.12, `highest ${highest}`);
    assert.ok(busiest >= 3, `${busiest} hands up`);
  }
});

test("the front row is down low with the hands on the knees, and arms go round shoulders behind", () => {
  // One team that crouches and kneels, and one that bends forward.
  const team = squad();
  const draw = beforeKickOff(team, motion, L, W, [1, 3], exit);
  for (let t = WALKOUT_PROCESSION_END; t < WALKOUT_LINEUP_END; t += 1 / 20) draw("photo", t, slots, [3, 14]);
  for (const mesh of team.models) mesh.skeleton.bones[0].updateMatrixWorld(true);
  for (const side of [0, 1]) {
    const { back, front } = photoRows(team.profiles.slice(side * 11, side * 11 + 11).map((p) => p.height));
    const heads = (row: number[]) => row.map((n) => at(team.models[side * 11 + n], 2).y);
    assert.ok(Math.max(...heads(front)) < Math.min(...heads(back)) - 0.1, "the back row can be seen over the front row");
    for (const n of front) {
      const mesh = team.models[side * 11 + n],
        p = team.profiles[side * 11 + n];
      const hips = mesh.skeleton.bones[0].position.y / p.scale;
      if (side === 0) assert.ok(hips < 0.56, `hips at ${hips}`);
      else assert.ok(hips > 0.8, `hips at ${hips}`);
      const knees = [4, 10].map((b) => at(mesh, b));
      const hands = [8, 14].map((b) => Math.min(...knees.map((k) => k.distanceTo(at(mesh, b)))));
      // At least one hand rests on a knee. The other may be on a team-mate's shoulder.
      assert.ok(Math.min(...hands) < 0.3, `hands ${hands}`);
      for (const b of [5, 11]) assert.ok(at(mesh, b).y > 0.04 && at(mesh, b).y < 0.32, "boots on the grass");
    }
    for (let k = 0; k + 1 < back.length; k++) {
      const [a, b] = [team.models[side * 11 + back[k]], team.models[side * 11 + back[k + 1]]];
      const gap = Math.min(at(a, 14).distanceTo(at(b, 16, 0, 0.2, 0)), at(b, 8).distanceTo(at(a, 16, 0, 0.2, 0)));
      assert.ok(gap < 0.36, `an arm round ${k}: ${gap}`);
    }
  }
});

test("the photo also works on the plain body, without the recordings", () => {
  const team = squad(false);
  const draw = beforeKickOff(team, undefined, L, W, [2, 3], exit);
  for (let t = WALKOUT_PROCESSION_END; t < WALKOUT_PROCESSION_END + 1; t += 0.1) draw("photo", t, slots, [3, 14]);
  team.models.slice(0, 22).forEach((mesh, i) => {
    mesh.skeleton.bones[0].updateMatrixWorld(true);
    assert.ok(mesh.skeleton.bones.every((b) => Number.isFinite(b.quaternion.x + b.quaternion.w + b.position.y)), `slot ${i}`);
    for (const b of [5, 11]) assert.ok(at(mesh, b).y > 0.04 && at(mesh, b).y < 0.25, `slot ${i}: a boot at ${at(mesh, b).y}`);
  });
});

test("the walk-out lasts long enough to see most of both teams, and can be skipped to any moment", () => {
  assert.ok(WALKOUT_PROCESSION_END * PACE > 11);
  assert.ok(WALKOUT_TOTAL_DURATION < 18);
  const one = squad(),
    two = squad();
  const a = beforeKickOff(one, motion, L, W, [1, 2], exit),
    b = beforeKickOff(two, motion, L, W, [1, 2], exit);
  a("procession", 6, slots, [3, 14]);
  b("photo", 9.5, slots, [3, 14]);
  b("procession", 6, slots, [3, 14]);
  one.models.forEach((mesh, i) => assert.ok(mesh.skeleton.bones[0].position.distanceTo(two.models[i].skeleton.bones[0].position) < 1e-6));
});
