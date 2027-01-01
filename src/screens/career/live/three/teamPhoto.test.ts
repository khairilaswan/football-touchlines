import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { WALKOUT_PROCESSION_END } from "../walkoutBeats";
import { skeleton } from "./athlete";
import { parseAthlete, PART, type AthleteMeta } from "./athleteModel";
import { parseMotion } from "./capture";
import { fitRig, identity } from "./identity";
import { armOf } from "./limbs";
import { frontRow } from "./teamPhoto";
import { beforeKickOff, photoRows } from "./walkout";

const read = (name: string) => readFileSync(new URL(name, import.meta.url));
const buffer = (name: string) => {
  const f = read(name);
  return f.buffer.slice(f.byteOffset, f.byteOffset + f.byteLength) as ArrayBuffer;
};
const meta = JSON.parse(read("./maps/athlete/athlete.json").toString()) as AthleteMeta;
const bin = buffer("./maps/athlete/athlete.bin");
const motion = parseMotion(buffer("./maps/motion/motion.bin"));
const body = parseAthlete(meta, bin).geometry(meta.levels.length - 1, -1);
const index = body.getIndex()!.array;
const used = [...new Set(index)];

// The bone that moves each vertex most.
const bones = new Uint8Array(bin, meta.skinIndex, meta.count * 4),
  weights = new Uint8Array(bin, meta.skinWeight, meta.count * 4);
const main = Uint8Array.from({ length: meta.count }, (_, v) => {
  let best = 0;
  for (let k = 1; k < 4; k++) if (weights[v * 4 + k] > weights[v * 4 + best]) best = k;
  return bones[v * 4 + best];
});
const LOWER_ARM = [7, 8, 13, 14],
  UPPER_ARM = [6, 12],
  LEGS = [3, 4, 5, 9, 10, 11, 20, 21];
const surface = (without: number[]) => {
  const out: number[] = [];
  for (let k = 0; k < index.length; k += 3) if (![0, 1, 2].some((e) => without.includes(main[index[k + e]]))) out.push(index[k], index[k + 1], index[k + 2]);
  return out;
};
const TRUNK = surface([...LOWER_ARM, ...UPPER_ARM, ...LEGS]),
  OWN = surface([...LOWER_ARM, ...UPPER_ARM]);

/** Both teams on the real body, posed for the picture. */
function picture(clubs: [number, number], set: number, seconds = 1.2) {
  const slots = Array.from({ length: 22 }, (_, i) => 101 + i * 7 + set * 1000);
  const profiles = Array.from({ length: 25 }, (_, i) => {
    const player = { id: slots[i], height_cm: 168 + ((i * 13 + set * 5) % 30), attributes: { strength: (i * 37 + set * 11) % 100 } };
    return identity(slots[i] ?? -i, i < 22 ? (player as never) : undefined, undefined, meta);
  });
  const models = profiles.map((p, i) => {
    const mesh = new T.SkinnedMesh(body, new T.MeshBasicMaterial());
    const rig = skeleton(meta.config, meta.arms);
    mesh.add(rig.bones[0]);
    mesh.bind(rig);
    mesh.boundingSphere = new T.Sphere();
    mesh.morphTargetDictionary = Object.fromEntries(meta.morphs.map((m, k) => [m.name, k]));
    mesh.morphTargetInfluences = meta.morphs.map(() => 0);
    fitRig(mesh, p, i % 11 === 0, true);
    return mesh;
  });
  const draw = beforeKickOff({ models, profiles, grips: [] }, motion, 105, 68, clubs, { arch: 4.9, door: 19.5 });
  for (let t = 0; t <= seconds; t += 0.1) draw("photo", WALKOUT_PROCESSION_END + t, slots, [3, 14]);
  const skins = models.slice(0, 22).map((mesh) => {
    mesh.updateMatrixWorld(true);
    const skin = new Float32Array(meta.count * 3),
      v = new T.Vector3();
    for (const i of used) mesh.getVertexPosition(i, v).toArray(skin, i * 3);
    return skin;
  });
  const rows = [0, 1].map((team) => photoRows(profiles.slice(team * 11, team * 11 + 11).map((p) => p.height)));
  return { models, profiles, skins, rows };
}

const a = new T.Vector3(),
  b = new T.Vector3(),
  c = new T.Vector3(),
  p = new T.Vector3(),
  spare = new T.Vector3(),
  triangle = new T.Triangle();
/** How deep a point lies inside a body, by the angle that its skin fills around the point. */
function depth(skin: Float32Array, faces: number[]) {
  let angle = 0;
  for (let k = 0; k < faces.length; k += 3) {
    a.fromArray(skin, faces[k] * 3).sub(p);
    b.fromArray(skin, faces[k + 1] * 3).sub(p);
    c.fromArray(skin, faces[k + 2] * 3).sub(p);
    const [x, y, z] = [a.length(), b.length(), c.length()];
    angle += 2 * Math.atan2(a.dot(spare.crossVectors(b, c)), x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y);
  }
  if (Math.abs(angle) < 2 * Math.PI) return 0;
  let least = Infinity;
  for (let k = 0; k < faces.length; k += 3) {
    triangle.a.fromArray(skin, faces[k] * 3);
    triangle.b.fromArray(skin, faces[k + 1] * 3);
    triangle.c.fromArray(skin, faces[k + 2] * 3);
    least = Math.min(least, triangle.closestPointToPoint(p, spare).distanceTo(p));
  }
  return least;
}
/** The deepest that any of these parts of one player goes into another, in metres. */
function deepest(skin: Float32Array, parts: number[], other: Float32Array, faces: number[]) {
  const box = new T.Box3();
  for (const v of faces) box.expandByPoint(p.fromArray(other, v * 3));
  let most = 0;
  for (const v of used) {
    if (!parts.includes(main[v]) || !box.containsPoint(p.fromArray(skin, v * 3))) continue;
    most = Math.max(most, depth(other, faces));
  }
  return most;
}

// Clubs 3 and 6 bend forward, 1 and 5 have one player on a knee, 2 and 4 have two.
const PICTURES = [[1, 3, 0], [2, 6, 1], [5, 4, 2]] as const;

test("no arm goes through a team-mate or a player's own legs in the team photo", () => {
  for (const [home, away, set] of PICTURES) {
    const { skins, rows } = picture([home, away], set);
    rows.forEach(({ back, front }, team) => {
      for (const row of [back, front])
        row.forEach((n, k) => {
          const i = team * 11 + n,
            who = `clubs ${home} and ${away}, slot ${i}`;
          for (const next of [row[k - 1], row[k + 1]]) {
            if (next === undefined) continue;
            const other = skins[team * 11 + next];
            // A hand presses a shirt by a centimetre or two. An arm across somebody's waist is a mistake.
            const arm = deepest(skins[i], [...LOWER_ARM, ...UPPER_ARM], other, TRUNK);
            assert.ok(arm < 0.048, `${who} has an arm ${(arm * 100).toFixed(1)} cm inside ${team * 11 + next}`);
          }
          const own = deepest(skins[i], LOWER_ARM, skins[i], OWN);
          assert.ok(own < 0.04, `${who} has a hand ${(own * 100).toFixed(1)} cm inside their own body`);
        });
    });
  }
});

test("everybody in the photo bends their joints the way people do, with both boots on the grass", () => {
  const swing = (q: T.Quaternion) => 2 * Math.acos(Math.min(1, Math.hypot(q.w, q.y))),
    twist = (q: T.Quaternion) => 2 * Math.atan2(Math.abs(q.y), Math.abs(q.w)),
    at = (bone: T.Bone) => new T.Vector3().setFromMatrixPosition(bone.matrixWorld);
  for (const [home, away, set] of PICTURES) {
    const { models, profiles, skins, rows } = picture([home, away], set);
    rows.forEach(({ back, front }, team) => {
      for (const n of [...back, ...front]) {
        const i = team * 11 + n,
          who = `clubs ${home} and ${away}, slot ${i}`,
          rig = models[i].skeleton.bones,
          low = front.includes(n);
        for (const side of [6, 12]) {
          assert.ok(swing(rig[side + 2].quaternion) < 1.35, `${who}: wrist ${swing(rig[side + 2].quaternion)}`);
          assert.ok(twist(rig[side + 1].quaternion) < 1.6, `${who}: forearm turned ${twist(rig[side + 1].quaternion)}`);
        }
        // The lowest point of each boot is on the ground, and none is under it.
        for (const foot of [[5, 20], [11, 21]]) {
          let lowest = Infinity;
          for (const v of used) if (foot.includes(main[v])) lowest = Math.min(lowest, skins[i][v * 3 + 1]);
          assert.ok(lowest > 0 && lowest < 0.03, `${who}: a boot at ${lowest}`);
        }
        if (!low) continue;
        const S = profiles[i].scale,
          hips = rig[0].position.y / S,
          knees = at(rig[4]).distanceTo(at(rig[10])) / S;
        for (const shin of [rig[4], rig[10]]) assert.ok(shin.rotation.x > 0.3 && shin.rotation.x < 2.6, `${who}: knee ${shin.rotation.x}`);
        // On the haunches the knees are as wide as the shoulders. Bent forward, the hips are up.
        if (hips < 0.42 && Math.abs(at(rig[5]).y - at(rig[11]).y) < 0.09) assert.ok(knees > 0.42 && knees < 0.68, `${who}: knees ${knees} apart`);
        assert.ok(hips < 0.52 || hips > 0.8, `${who}: hips at ${hips}, neither down nor up`);
        // They look at the camera, not at the grass.
        const gaze = new T.Vector3(0, 0, 1).transformDirection(rig[2].matrixWorld);
        assert.ok(gaze.z > 0.85 && Math.abs(gaze.y) < 0.2, `${who}: looks ${gaze.toArray()}`);
      }
      // Everybody at the back can be seen over the front row.
      const heads = (row: number[]) => row.map((n) => at(models[team * 11 + n].skeleton.bones[2]).y);
      assert.ok(Math.max(...heads(front)) < Math.min(...heads(back)) - 0.08);
    });
  }
});

test("both ends of a bent row keep the elbow low and rest the palm on the near shoulder", () => {
  const shirt = used.filter((v) => body.attributes.part.getX(v) === PART.shirt),
    fullBody = Array.from(index);
  const at = (bone: T.Bone) => new T.Vector3().setFromMatrixPosition(bone.matrixWorld);
  for (const set of [0, 1, 2]) {
    const { models, profiles, skins, rows } = picture([3, 6], set);
    rows.forEach(({ front }, team) => {
      for (const side of [1, -1]) {
        const end = side === 1 ? 0 : front.length - 1,
          i = team * 11 + front[end],
          mate = team * 11 + front[end + side];
        const [shoulder, elbow, wrist] = armOf(models[i].skeleton.bones, side),
          [near] = armOf(models[mate].skeleton.bones, -side);
        const arm = at(elbow).sub(at(shoulder)).divideScalar(profiles[i].scale);
        assert.ok(arm.y < 0.05 && arm.z < -0.1, `slot ${i}: elbow too high or too far forward ${arm.toArray()}`);
        const palm = new T.Vector3(0, -0.08, 0).applyMatrix4(wrist.matrixWorld);
        assert.ok(palm.distanceTo(at(near)) < 0.14 * profiles[mate].scale, `slot ${i}: missed the near shoulder`);
        let gap = Infinity;
        for (const v of shirt) gap = Math.min(gap, palm.distanceTo(p.fromArray(skins[mate], v * 3)));
        assert.ok(gap < 0.045, `slot ${i}: palm ${gap} m off the shirt`);
        // Include the sleeve as well as the trunk so a finger cannot disappear into the shoulder.
        const hand = models[i].skeleton.bones.indexOf(wrist);
        const inside = deepest(skins[i], [hand], skins[mate], fullBody);
        assert.ok(inside < 0.015, `slot ${i}: fingers ${inside} m inside the shoulder`);
      }
    });
  }
});

test("they hold still for the picture, and only breathe", () => {
  const slots = Array.from({ length: 22 }, (_, i) => 101 + i * 7);
  const { models, profiles } = picture([2, 3], 0, 0);
  const draw = beforeKickOff({ models, profiles, grips: [] }, motion, 105, 68, [2, 3], { arch: 4.9, door: 19.5 });
  const before = new Map<number, T.Vector3>();
  for (let t = 0; t < 3; t += 1 / 30) {
    draw("photo", WALKOUT_PROCESSION_END + t, slots, [3, 14]);
    for (let i = 0; i < 22; i++) {
      models[i].skeleton.bones[0].updateMatrixWorld(true);
      for (const bone of [2, 5, 7, 8, 11, 13, 14]) {
        const now = new T.Vector3().setFromMatrixPosition(models[i].skeleton.bones[bone].matrixWorld);
        const moved = before.get(i * 32 + bone)?.distanceTo(now) ?? 0;
        if (t > 0.1) assert.ok(moved < 0.012, `slot ${i}, bone ${bone} moves ${(moved * 100).toFixed(1)} cm in a frame at ${t.toFixed(2)}`);
        before.set(i * 32 + bone, now);
      }
    }
  }
});

test("a front row is a mix of poses that a club keeps, and neighbours do not copy each other", () => {
  const kinds = new Set<string>();
  for (let club = 1; club < 60; club++)
    for (const count of [5, 3, 1]) {
      const row = frontRow(count, club);
      assert.deepEqual(frontRow(count, club), row);
      assert.equal(row.length, count);
      assert.ok(Math.abs(row.reduce((sum, s) => sum + s.x, 0)) < 0.5, "in the middle of the picture");
      row.forEach((seat, k) => {
        kinds.add(`${seat.posture} ${seat.rest}`);
        if (!k) return;
        assert.ok(seat.x - row[k - 1].x > 0.5);
        if (seat.posture !== "bend") assert.notEqual(seat.rest, row[k - 1].rest);
      });
    }
  for (const kind of ["squat folded", "squat hanging", "squat knee", "kneel mate", "bend thighs", "bend mate"]) assert.ok(kinds.has(kind), kind);
});
