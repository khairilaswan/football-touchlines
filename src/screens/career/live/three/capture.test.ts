import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import type { MatchMove, TeamSheet } from "../../../../types";
import { broughtDown, sampleMatch, stageMatch } from "../matchFrame";
import { createOfficialsState } from "../pitchDraw";
import { Actions } from "./actions";
import { skeleton } from "./athlete";
import { parseAthlete, type AthleteMeta } from "./athleteModel";
import { JOINTS, parseMotion, Pose, SOLE, TOE } from "./capture";
import { buildPlayers } from "./players";
import { celebrationFor } from "./celebrations";
import { crossing, keeperTouch, precedingDive } from "./keeper";
import { interception } from "./motion";

const read = (path: string) => {
  const file = readFileSync(new URL(path, import.meta.url));
  return file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength);
};
const bin = read("./maps/motion/motion.bin");
const motion = parseMotion(bin);
const FRAME = JOINTS.length * 4 + 5;

test("the recordings are small, whole and made of real turns", () => {
  assert.ok(bin.byteLength < 700_000, `${bin.byteLength} bytes`);
  let total = 0;
  for (const [name, clip] of Object.entries(motion)) {
    assert.equal(clip.data.length, clip.frames * FRAME, name);
    total += clip.data.length;
    for (let i = 0; i < clip.data.length; i += FRAME)
      for (let j = 0; j < JOINTS.length; j++) {
        const size = Math.hypot(...clip.data.subarray(i + j * 4, i + j * 4 + 4)) / 32767;
        assert.ok(Math.abs(size - 1) < 0.001, `${name}: joint ${JOINTS[j]} ${size}`);
      }
  }
  assert.equal(total * 2, bin.byteLength);
});

test("no joint of a take jumps between frames, and cycles close", () => {
  const angle = (a: Pose, b: Pose, j: number) => {
    let dot = 0;
    for (let k = 0; k < 4; k++) dot += a.turns[j * 4 + k] * b.turns[j * 4 + k];
    return 2 * Math.acos(Math.min(1, Math.abs(dot)));
  };
  const a = new Pose(),
    b = new Pose();
  for (const [name, clip] of Object.entries(motion)) {
    // A cycle reads from 0 to 1, an action in seconds.
    const steps = clip.frames * 2;
    const at = (k: number) => (clip.loop ? k / steps : ((k / steps) * (clip.frames - 1)) / clip.fps);
    for (let k = 0; k < steps; k++) {
      a.read(clip, at(k));
      b.read(clip, at(k + 1));
      for (let j = 0; j < JOINTS.length; j++) assert.ok(angle(a, b, j) < 0.5, `${name} at ${at(k).toFixed(2)}: joint ${JOINTS[j]} turns ${angle(a, b, j).toFixed(2)}`);
      assert.ok(Math.hypot(a.hips[0] - b.hips[0], a.hips[1] - b.hips[1], a.hips[2] - b.hips[2]) < 0.09, `${name} hips`);
    }
  }
});

test("a mirrored pose swaps sides, and swaps back", () => {
  const pose = new Pose().read(motion.sprint, 0.2);
  const other = new Pose().copy(pose).mirror();
  assert.equal(other.feet[0], pose.feet[1]);
  assert.equal(other.hips[0], -pose.hips[0]);
  assert.notDeepEqual([...other.turns], [...pose.turns]);
  assert.deepEqual([...other.mirror().turns], [...pose.turns]);
});

const pitch = { frame_len: 47, fps: 10, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, i) => 101 + i) };

/** One player on a path of their own, with the ball on another, and the moves the engine would record. */
function play(
  slot: number, path: (t: number) => [number, number], ball: (t: number) => [number, number, number],
  moves: Partial<MatchMove>[], secs = 6, held: boolean | number = false,
  marker?: { slot: number; path: (t: number) => [number, number] },
) {
  const n = secs * 10;
  const data = new Int16Array(47 * n).fill(-1),
    fine = new Int16Array(141 * n).fill(-1),
    speeds = new Uint8Array(66 * n);
  const k = 3 + slot * 2;
  for (let i = 0; i < n * 3; i++) {
    const t = (i - 2) / 30;
    const [x, z] = path(t),
      b = ball(t);
    fine.set([...b, ...[]].map((v) => Math.round(v * 100)), i * 47);
    fine.set([Math.round(x * 100), Math.round(z * 100)], i * 47 + k);
    if (marker) {
      const [mx, mz] = marker.path(t);
      const j = 3 + 2 * marker.slot;
      fine.set([Math.round(mx * 100), Math.round(mz * 100)], i * 47 + j);
      if (i % 3 === 2) {
        const tick = (i - 2) / 3;
        data.set([Math.round(mx * 10), Math.round(mz * 10)], tick * 47 + j);
        const [px, pz] = marker.path(t - 0.1);
        speeds.set([128, Math.round((mx - px) * 100), Math.round((mz - pz) * 100)], tick * 66 + marker.slot * 3);
      }
    }
    if (i % 3 !== 2) continue;
    const tick = (i - 2) / 3;
    data.set(b.map((v) => Math.round(v * 10)), tick * 47);
    data.set([Math.round(x * 10), Math.round(z * 10)], tick * 47 + k);
    const [xa, za] = path(t - 0.05),
      [xb, zb] = path(t + 0.05);
    const vx = (xb - xa) * 10,
      vz = (zb - za) * 10;
    const turn = Math.round((Math.atan2(vz, vx) / Math.PI) * 128) & 255;
    speeds.set([turn, Math.round(vx * 10), Math.round(vz * 10)], tick * 66 + slot * 3);
  }
  const team = slot < 11 ? 0 : 4;
  const states = new Uint8Array(n).fill(team | 1);
  if (held !== false) states.fill(team | ((slot + 1) << 3), held === true ? 0 : held * pitch.fps);
  const track = { motion: speeds, fine, ball_state: states, moves: moves.map((m) => ({ slot, ...m })) as MatchMove[] };
  return (frame: number) => sampleMatch(pitch, data, [], [], frame, track)!;
}

function onPitch(check: (players: ReturnType<typeof buildPlayers>) => void) {
  const meta: AthleteMeta = JSON.parse(readFileSync(new URL("./maps/athlete/athlete.json", import.meta.url), "utf8"));
  const art = {
    meta,
    ...parseAthlete(meta, read("./maps/athlete/athlete.bin")),
    motion,
    features: new T.Texture(),
    kit: new T.Texture(),
    skins: meta.skins.map(() => new T.Texture()),
  };
  const team = (kit_primary: string) => ({ starters: [], bench: [], kit_primary, kit_secondary: "#ffffff" }) as unknown as TeamSheet;
  const original = Object.getOwnPropertyDescriptor(globalThis, "document");
  Object.assign(globalThis, { document: { createElement: () => ({ getContext: () => ({ clearRect() {} }) }) } });
  try {
    check(buildPlayers(new T.Scene(), team("#001199"), team("#bb0000"), {} as HTMLImageElement, undefined, undefined, false, art));
  } finally {
    if (original) Object.defineProperty(globalThis, "document", original);
    else Reflect.deleteProperty(globalThis, "document");
  }
}

/** Steps a passage through the game's own player code, with the bones in pitch space at each step. */
function follow(players: ReturnType<typeof buildPlayers>, at: ReturnType<typeof play>, slot: number, from: number, to: number, each: (t: number, bone: (id: number) => T.Vector3, turn: (id: number) => T.Quaternion) => void) {
  const officials = createOfficialsState(105, 68);
  const mesh = players.models[slot];
  for (let k = 0; from + k / 60 <= to + 1e-6; k++) {
    const t = from + k / 60;
    const f = at(t * 10);
    players.step(f, stageMatch(f, [], [], officials), [], k ? 1 / 60 : -1);
    mesh.updateMatrixWorld(true);
    each(t, (id) => new T.Vector3().setFromMatrixPosition(mesh.skeleton.bones[id].matrixWorld), (id) => mesh.skeleton.bones[id].quaternion);
  }
}

test("a solo scorer releases the badge smoothly and drops both arms when nobody joins", () => {
  const slot = 4;
  const at = play(slot, () => [52.5, 64], () => [106, 34, 0], [], 9);
  const officials = createOfficialsState(105, 68);
  const context = { lead: 1, minute: 20, away: false, derby: false, oldClub: false, assisted: false, nth: 1 };
  onPitch(players => {
    for (const style of ["bow", "boxing", "applause", "wings"]) {
      const scorer = Array.from({ length: 500 }, (_, i) => i + 1)
        .find(id => celebrationFor({ id, attributes: {} }, context) === style)!;
      const event = { frame: 8, team: 0, minute: 20, stoppage: 0, kind: { type: "goal", scorer, assist: null, own_goal: false, penalty: false } } as const;
      const mesh = players.models[slot];
      let previous: T.Vector3[] = [];
      for (let k = 0; k < 420; k++) {
        const f = at(k / 6);
        f.slots[slot] = scorer;
        f.coords[slot]!.angle = Math.PI / 2;
        players.step(f, stageMatch(f, [event], [], officials), [event], k ? 1 / 60 : -1);
        mesh.updateMatrixWorld(true);
        const b = mesh.skeleton.bones;
        const palms = [8, 14].map(j => new T.Vector3(0, -0.085, 0).applyMatrix4(b[j].matrixWorld));
        for (const [i, palm] of palms.entries()) {
          if (k) assert.ok(palm.distanceTo(previous[i]) < 0.2, `${style} arm ${i} snapped at ${k}`);
          if (k >= 380) {
            assert.equal(players.celebration()?.style, style);
            const shoulder = b[i ? 12 : 6].getWorldPosition(new T.Vector3());
            assert.ok(shoulder.y - palm.y > 0.35, `${style} left arm ${i} hanging in the air`);
          }
        }
        previous = palms;
      }
    }
  });
});

test("a tracked player brings both palms to the head, then releases them without snapping", () => {
  const slot = 4;
  const at = play(slot, () => [30, 35], () => [0, 33, 1], []);
  const officials = createOfficialsState(105, 68);
  const note = { minute: 10, stoppage: 0, team: 0, frame: 8, kind: { type: "woodwork", player: 105, bar: true } } as const;
  onPitch(players => {
    const mesh = players.models[slot];
    const bones = mesh.skeleton.bones;
    let previous: T.Vector3[] = [];
    for (let k = 0; k <= 240; k++) {
      const f = at(k / 6);
      players.step(f, stageMatch(f, [], [note], officials), [], k ? 1 / 60 : -1);
      mesh.updateMatrixWorld(true);
      const palms = [8, 14].map(j => new T.Vector3(0, -0.085, 0).applyMatrix4(bones[j].matrixWorld));
      for (const [i, palm] of palms.entries()) {
        if (k) assert.ok(palm.distanceTo(previous[i]) < 0.15, `palm ${i} at frame ${k}`);
        const local = bones[2].worldToLocal(palm.clone());
        if (k >= 108 && k <= 168) {
          assert.ok(local.y > 0.12 && local.y < 0.2);
          assert.ok(local.x * (i ? 1 : -1) > 0.05 && Math.abs(local.x) < 0.11);
        }
        if (k === 240) assert.ok(local.y < -0.4);
      }
      previous = palms;
    }
  });
});

test("boots stay where they land at every pace, and stay out of the ground", () => {
  // Where a flat boot has the joint of its toes.
  const flat = SOLE + TOE[0];
  onPitch((players) => {
    for (const pace of [1.2, 3, 5.5, 8]) {
      const at = play(3, (t) => [15 + pace * t, 30], () => [90, 10, 0], []);
      const last = [new T.Vector3(), new T.Vector3()];
      let skids = 0,
        planted = 0;
      follow(players, at, 3, 0.2, 5, (t, bone) => {
        [20, 21].forEach((id, k) => {
          const toe = bone(id);
          assert.ok(toe.y > flat - 0.005, `${pace} m/s: toe at ${toe.y}`);
          if (t > 1 && toe.y < flat + 0.02 && last[k].y < flat + 0.02) {
            planted++;
            skids += Number(Math.hypot(toe.x - last[k].x, toe.z - last[k].z) * 60 > 0.8);
          }
          last[k].copy(toe);
        });
      });
      assert.ok(planted > 30, `${pace} m/s: ${planted} steps on the grass`);
      assert.ok(skids / planted < 0.05, `${pace} m/s: ${skids} of ${planted} slide`);
    }
  });
});

test("a sprint is run tall: hips high, the chest up, and the back heel coming through under the body", () => {
  onPitch((players) => {
    const at = play(3, (t) => [15 + 8 * t, 30], () => [90, 10, 0], []);
    let low = Infinity,
      lean = 0,
      split = 0,
      heel = 0;
    follow(players, at, 3, 2, 5, (_, bone) => {
      const hips = bone(0),
        chest = bone(16),
        feet = [bone(5), bone(11)];
      low = Math.min(low, hips.y);
      lean = Math.max(lean, Math.atan2(chest.x - hips.x, chest.y - hips.y));
      split = Math.max(split, Math.abs(feet[0].x - feet[1].x));
      heel = Math.max(heel, feet[0].y, feet[1].y);
    });
    assert.ok(lean < 0.42, `bent forward by ${((lean * 180) / Math.PI).toFixed(0)} degrees`);
    assert.ok(split < 1.2, `boots ${split.toFixed(2)} m apart`);
    assert.ok(heel > 0.5, `heel only ${heel.toFixed(2)} m up`);
    assert.ok(low > 0.88, `hips down to ${low.toFixed(2)} m`);
  });
});

test("a carrier runs through each touch, recovers both heels and plants between touches", () => {
  onPitch((players) => {
    // One boot pushes ahead every full stride in space. In close control
    // the two boots alternate. Both use the engine's 30 Hz substeps.
    for (const [control, pace, ticks, firstLeft] of [
      ["sprint", 7.6, 13, true],
      ["sprint", 6, 13, false],
      ["close", 5, 8, true],
    ] as const) {
      const sprint = control === "sprint";
      const left = (i: number) => (sprint || i % 2 === 0 ? firstLeft : !firstLeft);
      const x = (t: number) => 15 + pace * t;
      const ball = (t: number): [number, number, number] => [
        x(t) + (sprint ? 0.94 : 0.49),
        30 + (firstLeft ? -0.12 : 0.12) * (sprint ? 1 : Math.cos((Math.PI * (t - 1) * 30) / ticks)),
        0,
      ];
      const moves = Array.from({ length: 1 + Math.floor(120 / ticks) }, (_, i): Partial<MatchMove> => {
        const t = 1 + (i * ticks) / 30;
        const frame = Math.ceil(t * 10);
        const [bx, bz] = ball(t);
        return {
          kind: "carry", control, left: left(i), surface: sprint ? "instep" : "inside",
          frame, early_ms: Math.round(100 * frame - 1000 * t), speed: Math.round(pace),
          contact: [Math.round(100 * bx), Math.round(100 * bz), 0],
        };
      });
      const at = play(3, (t) => [x(t), 30], ball, moves, 6, true);
      const last = [new T.Vector3(), new T.Vector3()];
      const high = [0, 0], planted = [0, 0];
      let contacts = 0;
      follow(players, at, 3, 0, 4.8, (t, bone) => {
        const step = ((t - 1) * 30) / ticks;
        const i = Math.round(step);
        for (const side of [0, 1]) {
          const toe = bone(20 + side);
          const speed = toe.distanceTo(last[side]) * 60;
          if (t > 1.3) {
            high[side] = Math.max(high[side], bone(side ? 11 : 5).y);
            if (toe.y < 0.015 && last[side].y < 0.015 && speed < 0.8) planted[side]++;
            if (Math.abs(step - i) < 1e-6 && side === Number(left(i))) {
              const f = at(t * 10);
              const gap = toe.distanceTo(new T.Vector3(f.bm, f.bz + 0.119, f.bym));
              assert.ok(gap < 0.23, `${control} missed by ${gap} m at ${t}`);
              assert.ok((toe.x - last[side].x) * 60 > 0.8 * pace, `${control} stalled at ${t}`);
              contacts++;
            }
          }
          last[side].copy(toe);
        }
      });
      assert.ok(contacts >= 7);
      assert.ok(Math.min(...high) > 0.48, `${control} heel heights: ${high}`);
      assert.ok(Math.min(...planted) > 20, `${control} planted frames: ${planted}`);
    }
  });
});

test("checking a slow dribble keeps the head over the stride through repeated starts and stops", () => {
  onPitch((players) => {
    for (const [slot, period, pace] of [[3, 1.1, 1.65], [4, 1.45, 2.3]]) {
      const walk = period * 0.72;
      const x = (t: number) => {
        const cycle = Math.floor(t / period);
        const u = Math.min(1, (t - cycle * period) / walk);
        return 15 + (walk * pace / 1.5) * (cycle + u * u * (3 - 2 * u));
      };
      const ball = (t: number): [number, number, number] => [x(t) + 0.38 + 0.05 * Math.sin(10 * t), 30 + 0.055 * Math.cos(8 * t), 0];
      const moves = Array.from({ length: 14 }, (_, i): Partial<MatchMove> => {
        const t = (i + 1) * 0.4;
        const [bx, bz] = ball(t);
        return {
          kind: "carry", control: "close", surface: "inside", left: i % 2 === 0,
          frame: 4 * (i + 1), speed: Math.round(10 * (x(t + 0.05) - x(t - 0.05))),
          contact: [Math.round(bx * 100), Math.round(bz * 100), 0],
        };
      });
      const at = play(slot, (t) => [x(t), 30], ball, moves, 6, true);
      const pitch: number[] = [], reach: number[] = [];
      let planted = 0;
      follow(players, at, slot, 0, 5.8, (t, bone) => {
        if (t < 1) return;
        const chest = bone(16).sub(bone(0));
        pitch.push(Math.atan2(chest.x, chest.y));
        reach.push(bone(2).x - x(t));
        if (Math.min(bone(20).y, bone(21).y) < 0.025) planted++;
      });
      const range = (samples: number[]) => Math.max(...samples) - Math.min(...samples);
      assert.ok(range(pitch) < 0.22, `chest swings ${range(pitch)} radians`);
      assert.ok(range(reach) < 0.2, `head rocks ${range(reach)} m along the track`);
      assert.ok(planted > pitch.length / 2, "the feet still take the weight");
    }
  });
});

test("people of every size stand and walk on the grass, not above it", () => {
  onPitch((players) => {
    for (const slot of [1, 4, 8, 14, 19])
      for (const pace of [0, 1.3]) {
        const at = play(slot, (t) => [15 + pace * t, 30], () => [90, 10, 0], []);
        const mesh = players.models[slot];
        follow(players, at, slot, 0.2, 3, (t) => {
          if (t < 1) return;
          // The heel, the ball of the foot and the toes, less what the turf swallows.
          const low = Math.min(
            ...[5, 11].flatMap((id) => [-0.05, 0.115].map((z) => mesh.skeleton.bones[id].localToWorld(new T.Vector3(0, -SOLE, z)).y)),
            ...[20, 21].map((id) => mesh.skeleton.bones[id].localToWorld(new T.Vector3(0, -SOLE - TOE[0], 0.045)).y),
          );
          assert.ok(low > -0.008 && low < 0.012, `slot ${slot} at ${pace} m/s: boots at ${(low * 100).toFixed(1)} cm`);
        });
      }
  });
});

test("whoever goes down lies on the grass, not over it", () => {
  const meta: AthleteMeta = JSON.parse(readFileSync(new URL("./maps/athlete/athlete.json", import.meta.url), "utf8"));
  const mesh = new T.SkinnedMesh(parseAthlete(meta, read("./maps/athlete/athlete.bin")).geometry(meta.levels.length - 1, -1), new T.MeshBasicMaterial());
  const rig = skeleton(meta.config, meta.arms);
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  const skin = [...new Set(mesh.geometry.getIndex()!.array)];
  const pose = new Pose(),
    v = new T.Vector3();
  for (const name of ["plunge", "slide", "trip", "knock", "tumble", "dive0", "dive1", "dive2"]) {
    const clip = motion[name];
    const { hit, down = hit, up } = clip.marks;
    for (let t = Math.max(hit, down) + 0.25; t < up; t += 0.12) {
      pose.read(clip, t);
      JOINTS.forEach((bone, j) => rig.bones[bone].quaternion.fromArray(pose.turns, j * 4));
      rig.bones[0].position.set(0, pose.hips[1], 0);
      mesh.updateMatrixWorld(true);
      const low = Math.min(...skin.map((i) => mesh.getVertexPosition(i, v).y));
      assert.ok(low < 0.045 && low > -0.08, `${name} at ${t.toFixed(2)}: ${(low * 100).toFixed(1)} cm`);
    }
  }
});

test("a header meets the ball with the forehead, off the ground, and lands again", () => {
  const high = (t: number): [number, number, number] => [36 - 9 * (t - 3) * Math.sign(t - 3), 30 + 0.2, Math.max(0, 2.4 - 1.3 * (t - 3) - 4.9 * (t - 3) ** 2)];
  onPitch((players) => {
    const at = play(4, (t) => [35.7 + 3 * Math.min(0, t - 3), 30], high, [{ kind: "header", frame: 30, contact: [3600, 3020, 240], jump: 40 }]);
    let near = Infinity,
      top = 0,
      low = Infinity;
    follow(players, at, 4, 1.4, 4.6, (t, bone) => {
      const head = bone(2);
      const ball = at(t * 10);
      if (Math.abs(t - 3) < 0.009) near = head.distanceTo(new T.Vector3(ball.bm, ball.bz + 0.119, ball.bym));
      const boots = Math.min(bone(20).y, bone(21).y);
      if (Math.abs(t - 3) < 0.05) top = Math.max(top, boots);
      if (t > 3.9) low = Math.min(low, boots);
    });
    assert.ok(near < 0.36, `the ball is ${near.toFixed(2)} m from the skull`);
    assert.ok(top > 0.3, `${top.toFixed(2)} m off the grass`);
    assert.ok(low < 0.06, `back down to ${low.toFixed(2)}`);
  });
});

test("a marker under a cross leaves the recorded header intact, including a paused redraw", () => {
  const path = (t: number): [number, number] => [35.7 + 3 * Math.min(0, t - 3), 30];
  const ball = (t: number): [number, number, number] => [36 - 9 * Math.abs(t - 3), 30.2, Math.max(0, 2.4 - 1.3 * (t - 3) - 4.9 * (t - 3) ** 2)];
  const marker = { slot: 16, path: (t: number): [number, number] => [path(t)[0], 30.42] };
  const moves: Partial<MatchMove>[] = [{ kind: "header", frame: 30, contact: [3600, 3020, 240], jump: 40 }];
  const at = play(4, path, ball, moves, 6, false, marker);
  onPitch(players => {
    const officials = createOfficialsState(105, 68);
    const step = (time: number, dt: number) => {
      const f = at(time * 10);
      players.step(f, stageMatch(f, [], [], officials), [], dt);
      players.models[4].updateMatrixWorld(true);
      return players.models[4].skeleton.bones[2].getWorldPosition(new T.Vector3());
    };
    for (const fps of [30, 60, 120]) {
      for (let k = 0; k < fps; k++) step(2 + k / fps, k ? 1 / fps : -1);
      const head = step(3, 1 / fps);
      const f = at(30);
      const target = new T.Vector3(f.bm, f.bz + 0.119, f.bym);
      assert.ok(head.distanceTo(target) < 0.36, `${fps} fps head ${head.toArray()} ball ${target.toArray()}`);
      const before = players.models[16].skeleton.bones.map(b => b.quaternion.toArray());
      assert.deepEqual(step(3, 0), head);
      players.models[16].skeleton.bones.forEach((b, i) => assert.deepEqual(b.quaternion.toArray(), before[i]));
    }
  });
});

test("a running header carries momentum across the contact tick and lands on the other foot", () => {
  onPitch((players) => {
    // The recorded runner stops at the cross. The body can only brake on landing.
    const at = play(4, (t) => [35.7 + 3.9 * Math.min(0, t - 3), 30], (t) => [
      36 + (t < 3 ? -4 : 9) * (t - 3), 30.2 + Math.max(0, 3 - t) * 5,
      Math.max(0, 2.4 - 1.3 * (t - 3) - 4.9 * (t - 3) ** 2),
    ], [{ kind: "header", frame: 30, contact: [3600, 3020, 240], jump: 60 }]);
    const hips: T.Vector3[] = [];
    const plants = [new Set<number>(), new Set<number>()];
    let last: T.Vector3[] = [];
    follow(players, at, 4, 2, 4, (t, bone) => {
      const toes = [bone(20), bone(21)];
      if (Math.abs(t - 3) < 0.201) {
        hips.push(bone(0));
        assert.ok(Math.min(...toes.map((p) => p.y)) > 0.25);
      }
      if (Math.abs(t - 3) < 0.001) {
        const f = at(t * 10);
        assert.ok(bone(2).distanceTo(new T.Vector3(f.bm, f.bz + 0.119, f.bym)) < 0.31);
        assert.ok(Math.abs(toes[0].x - toes[1].x) > 0.35, "the takeoff leg trails");
      }
      const phase = t < 3 ? 0 : 1;
      if (Math.abs(t - 3) < 0.45) toes.forEach((toe, i) => {
        if (toe.y < 0.02 && toe.distanceTo(last[i]) < 0.006) plants[phase].add(i);
      });
      last = toes;
    });
    const [before, hit, after] = [hips[0], hips[12], hips[24]];
    assert.ok(hit.x - before.x > 0.25 && after.x - hit.x > 0.25, "stopped in mid-air");
    for (const p of [before, after]) assert.ok(Math.abs(hit.y - p.y - 0.5 * 9.81 * 0.2 ** 2) < 0.012);
    assert.ok([...plants[0]].some((i) => plants[1].has(1 - i)), "push off one foot and land on the other");
  });
});

test("a low cross needs just a short hop, even between recorded ticks", () => {
  onPitch((players) => {
    const at = play(4, () => [35.7, 30], (t) => [36 + 6 * Math.abs(t - 2.95), 30, 1.8], [
      { kind: "header", frame: 30, early_ms: 50, contact: [3600, 3000, 180], jump: 0 },
    ]);
    let highest = 0;
    follow(players, at, 4, 2, 3.8, (t, bone) => {
      highest = Math.max(highest, bone(20).y, bone(21).y);
      if (Math.abs(t - 2.95) < 0.001) {
        const f = at(t * 10);
        assert.ok(bone(2).distanceTo(new T.Vector3(f.bm, f.bz + 0.119, f.bym)) < 0.31);
      }
      if (t > 3.3) assert.ok(Math.min(bone(20).y, bone(21).y) < 0.03);
    });
    assert.ok(highest > 0.05 && highest < 0.2, `boot rose ${highest} m`);
  });
});

test("the keeper saves the drive for the last step, with one load and an exact contact on a seek", () => {
  for (const [save, height] of [["collapse", 12], ["extension", 115], ["high", 193]] as const) {
    const at = play(0, () => [1.25, 34], t => [1.65 + 16 * Math.abs(3 - t), 36, height / 100], [
      { kind: "dive", frame: 18, save, direction: 64 },
      { kind: "keeper_touch", frame: 30, save: "parry", contact: [165, 3600, height] },
    ]);
    const plan = new Actions(motion, { scale: 1, leg: 1, preferred: -1, seed: 3 });
    const sample = (age: number) => plan.update(at(30 + age * 10), 0).acts[0];
    assert.equal(sample(-0.47), undefined);
    const hit = sample(0);
    assert.equal(hit.at, hit.clip.marks.hit);
    assert.equal(hit.weight, 1);
    assert.ok(sample(-0.13).dive!.stretch > 0);
    let last = Infinity, rising = false;
    for (let i = -28; i < 0; i++) {
      const y = sample(i / 60)?.dive?.height;
      if (y === undefined) continue;
      if (y > last) rising = true;
      if (rising) assert.ok(y >= last && save !== "collapse");
      last = y;
    }
    assert.equal(rising, save !== "collapse");
    assert.ok(!sample(2.4)?.weight, "ready again after a deflection");
    assert.deepEqual(sample(0), hit);
  }
});

test("a keeper gets up from a smother without floating when both hands hold the ball", () => {
  const at = play(0, () => [1.25, 34], t => t <= 3 ? [1.65 + 16 * (3 - t), 35.61, 0.03] : [1.7, 35.3, 0.98], [
    { kind: "dive", frame: 23, save: "collapse", direction: 64 },
    { kind: "keeper_touch", frame: 30, save: "smother", contact: [165, 3561, 3] },
  ], 7, 3);
  onPitch(players => follow(players, at, 0, 2, 5.7, (t, bone) => {
    if (t < 3.4) return;
    if (t < 4.5) {
      const support = Math.min(bone(0).y - 0.18, bone(4).y - 0.06, bone(10).y - 0.06, bone(20).y, bone(21).y);
      assert.ok(support < 0.09, `lost ground contact at ${t}`);
      assert.ok(players.handBall && players.handBall.y >= 0.119);
    }
    if (t > 5.55) assert.ok(bone(0).y > 0.8);
  }));
});

test("a dive takes both gloves to the ball and the body to the grass", () => {
  onPitch((players) => {
    const at = play(0, () => [1.2, 34], (t) => [t < 3 ? 1.6 + 20 * (3 - t) : 1.6 + 6 * (t - 3), 36.1, 0.8], [
      { kind: "dive", frame: 25, save: "extension", direction: 64 },
      { kind: "keeper_touch", frame: 30, save: "parry", contact: [160, 3610, 80], speed: 6 },
    ]);
    let gloves = Infinity,
      lowest = Infinity,
      up = 0;
    follow(players, at, 0, 1.2, 5.9, (t, bone) => {
      if (Math.abs(t - 3) < 0.009) gloves = Math.max(...[8, 14].map((id) => bone(id).distanceTo(new T.Vector3(1.6, 0.92, 36.1))));
      if (t > 3 && t < 3.8) lowest = Math.min(lowest, bone(0).y);
      up = bone(0).y;
    });
    assert.ok(gloves < 0.4, `gloves ${gloves.toFixed(2)} m from the ball`);
    assert.ok(lowest < 0.32, `hips ${lowest.toFixed(2)} m up after landing`);
    assert.ok(up > 0.75, `back on the feet, hips at ${up.toFixed(2)} m`);
  });
});

test("a long free kick leaves time for a split step and shuffle before full extension at either end", () => {
  onPitch((players) => {
    for (const slot of [0, 11]) {
      const x = (u: number) => slot === 0 ? u : 105 - u;
      const at = play(slot, t => [x(1.25), 34 + 2.2 * Math.min(1, Math.max(0, (t - 1.6) / 0.6))],
        t => [x(Math.max(-1, 1.65 + 17 * (3 - t))), 36.7, 1.35], [
          { kind: "keeper_set", frame: 14, save: "extension" },
          { kind: "dive", frame: 16, save: "extension", direction: 64 },
        ]);
      const f = at(25);
      const dive = f.moves.find(m => m.kind === "dive")!;
      assert.ok(Math.abs(crossing(f, dive, x(1.25), new T.Vector3())! - 3) < 0.002);
      assert.equal(interception(f, [], slot)?.weight, 0);
      assert.ok(interception(at(30), [], slot)!.weight > 0.99);
      let rise = 0, last: T.Quaternion | undefined;
      follow(players, at, slot, 0.8, 5.7, (t, bone, turn) => {
        if (Math.abs(t - 1.4) < 0.001) rise = bone(0).y;
        if (Math.abs(t - 1.5) < 0.001) assert.ok(rise - bone(0).y > 0.04, "knees absorb the split step");
        if (t > 1.7 && t < 2.5) assert.ok(bone(2).y > 1.2, "still on the feet as the ball travels");
        if (Math.abs(t - 3) < 0.001) {
          const hand = Math.max(bone(8).z, bone(14).z);
          assert.ok(hand > 36.15 && hand < 36.6, `miss should fall just short, wrist at ${hand}`);
          assert.ok(bone(0).y > 0.85 && bone(2).y > 1.1);
          assert.equal(players.handBall, undefined);
        }
        if (t > 3.25 && t < 3.7) assert.ok(bone(0).y < 0.36);
        const shoulder = turn(slot === 0 ? 6 : 12);
        if (last) assert.ok(shoulder.angleTo(last) < 0.7, "the bracing arm must not flip");
        last = shoulder.clone();
        assert.ok(Math.min(bone(7).y, bone(13).y) > 0.045, "elbow above the turf");
        if (t > 5.5) assert.ok(bone(0).y > 0.72, "back on the feet");
      });
    }
  });
});

test("a late tip belongs to one dive, and a second shot starts a new attempt", () => {
  const at = play(0, () => [1.25, 34], t => [1.65 + 15 * Math.abs(t - 2.95), 31.8, 2.1], [
    { kind: "dive", frame: 15, save: "high", direction: 192 },
    { kind: "keeper_touch", frame: 30, early_ms: 50, contact: [165, 3180, 210], save: "tip" },
    { kind: "dive", frame: 34, save: "extension", direction: 64 },
    { kind: "keeper_set", frame: 37, save: "step" },
    { kind: "keeper_touch", frame: 39, save: "catch", contact: [160, 3410, 94] },
  ]);
  const f = at(27);
  const [first, tip, second, , caught] = f.movesFrom(10, 40);
  assert.equal(keeperTouch(f, first), tip);
  assert.equal(precedingDive(f, tip), first);
  assert.equal(keeperTouch(f, second), undefined);
  assert.equal(precedingDive(f, caught), undefined);
  onPitch(players => follow(players, at, 0, 1, 2.95, (t, bone) => {
    if (Math.abs(t - 2.95) > 0.001) return;
    const ball = new T.Vector3(1.65, 2.219, 31.8);
    assert.ok(bone(8).distanceTo(ball) < 0.27, "top hand reaches the high shot");
    assert.ok(bone(14).distanceTo(ball) > 0.5, "lower hand trails the tip");
    assert.ok(bone(0).y > 1.05);
    assert.equal(players.handBall, undefined);
  }));
});

test("a punched clearance drives one fist through and opens the other arm for balance", () => {
  const at = play(0, () => [1.25, 34], t => [1.65 + 15 * Math.abs(t - 3), 34.46, 2.34], [
    { kind: "keeper_touch", frame: 30, save: "punch", contact: [165, 3446, 234] },
  ]);
  onPitch(players => follow(players, at, 0, 1.7, 3, (t, bone) => {
    if (t < 3) return;
    const ball = new T.Vector3(1.65, 2.459, 34.46);
    assert.ok(bone(8).distanceTo(ball) < 0.26);
    assert.ok(bone(14).distanceTo(ball) > 0.65);
    assert.equal(players.handBall, undefined);
  }));
});

test("a low smother keeps the ball between the gloves on landing", () => {
  const at = play(0, () => [1.25, 34], t => t <= 3 ? [1.65 + 17 * (3 - t), 35.61, 0.03] : [1.7, 35.3, 0.98], [
    { kind: "dive", frame: 25, save: "collapse", direction: 64 },
    { kind: "keeper_touch", frame: 30, save: "smother", contact: [165, 3561, 3] },
  ], 6, 3);
  onPitch(players => follow(players, at, 0, 2, 3.9, (t, bone) => {
    if (t < 3) return;
    const held = players.handBall!;
    assert.ok(held.y >= 0.119 && held.y < 0.62);
    for (const hand of [8, 14]) assert.ok(bone(hand).distanceTo(held) < 0.31);
    assert.ok(bone(7).y > 0.045);
  }));
});

test("a close-range block keeps the other arm wide and the bent knee down", () => {
  const at = play(0, () => [1.25, 34], t => [1.65 + 16 * Math.abs(3 - t), 33.34, 0.33], [
    { kind: "keeper_set", frame: 26, save: "spread" },
    { kind: "dive", frame: 28, save: "spread", direction: 192 },
    { kind: "keeper_touch", frame: 30, save: "parry", contact: [165, 3334, 33] },
  ]);
  onPitch(players => follow(players, at, 0, 2, 3, (t, bone) => {
    if (t < 3) return;
    assert.ok(bone(4).y < 0.14);
    assert.ok(bone(14).distanceTo(new T.Vector3(1.65, 0.449, 33.34)) < 0.26);
    assert.ok(bone(8).distanceTo(bone(14)) > 1);
  }));
});

test("a pass is struck with the right boot, after a backswing", () => {
  onPitch((players) => {
    const at = play(6, (t) => [30 + 2.4 * t, 30], (t) => (t < 3 ? [37.65, 29.85, 0] : [37.65 + 14 * (t - 3), 29.85, 0]), [
      { kind: "pass", frame: 30, left: false, contact: [3765, 2985, 0], speed: 14, direction: 0, surface: "inside" },
    ]);
    let hit = Infinity,
      behind = 0;
    follow(players, at, 6, 1.4, 3.6, (t, bone) => {
      const boot = bone(20);
      if (Math.abs(t - 3) < 0.009) hit = Math.hypot(boot.x - 37.65, boot.z - 29.85);
      if (t > 2.7 && t < 3) behind = Math.max(behind, bone(0).x - boot.x);
    });
    assert.ok(hit < 0.27, `${hit.toFixed(2)} m from the toes to the ball`);
    assert.ok(behind > 0.3, `${behind.toFixed(2)} m of backswing`);
  });
});

test("seven challenges reach a rolling ball on either side and release without snapping", () => {
  // Forward and lateral ball offsets, approach and exit speeds in m/s.
  const cases = [
    ["jab", 0.43, 0.11, 1.5, 0.75], ["block", 0.61, 0.17, 2, 0.4],
    ["hook", 0.49, 0.56, 2.8, 1.4], ["poke", 0.8, 0.15, 3, 2],
    ["lunge", 0.94, 0.21, 5, 4], ["slide", 1.1, 0.12, 5.5, 0.1],
    ["sweep", 0.88, 0.6, 5.2, 0.1],
  ] as const;
  onPitch((players) => {
    for (const [kind, forward, width, pace, exit] of cases) for (const direction of [-1, 1]) {
      const path = (t: number): [number, number] => {
        const u = t - 3;
        return [35 + (u < 0 ? pace * u : exit * u + (pace - exit) * (1 - Math.exp(-6 * u)) / 6), 30];
      };
      const target = new T.Vector3(35 + forward, 0.119, 30 + direction * width);
      const at = play(5, path, t => [target.x + (t < 3 ? -1.7 : 3) * (t - 3), target.z, 0], [{ kind: "tackle", frame: 30 }]);
      const previous = Array.from({ length: 22 }, () => new T.Quaternion());
      follow(players, at, 5, 2, 4.6, (t, bone, turn) => {
        for (let i = 1; i < previous.length; i++) {
          if (t > 2) assert.ok(previous[i].angleTo(turn(i)) < 0.75, `${kind} snapped at ${t}, bone ${i}`);
          previous[i].copy(turn(i));
        }
        if (t !== 3) return;
        const impact = new Actions(motion, players.profiles[5]).update(at(30), 5).acts.at(-1)!;
        assert.equal(impact.tackle?.kind, kind);
        assert.equal(impact.mirror, direction < 0);
        const toe = bone(direction < 0 ? 21 : 20);
        assert.ok(toe.distanceTo(target) < 0.2 && toe.y < 0.055 && toe.y >= -0.015, `${kind}: toe ${toe.toArray()}`);
        if (kind === "poke" || kind === "lunge") assert.ok(bone(direction < 0 ? 20 : 21).y < 0.05);
      });
    }
  });
});

test("a quick follow-up stays upright and frees the boot for the next touch", () => {
  const at = play(5, t => [Math.min(35, 20 + 5 * t), 30], () => [36, 30.22, 0], [
    { kind: "tackle", frame: 30, early_ms: 50, left: true },
    { kind: "carry", frame: 32, contact: [3550, 3000, 0], left: true, surface: "inside" },
  ]);
  const actions = new Actions(motion, { scale: 1, leg: 1, preferred: -1, seed: 3 });
  const impact = actions.update(at(29.5), 5).acts[0];
  assert.equal(impact.mirror, true);
  assert.equal(impact.tackle?.down, false);
  assert.equal(impact.tackle?.weight, 1);
  assert.equal(actions.update(at(32), 5).acts[0].weight, 0);
});

test("the tracked carrier rides a challenge without a fall or a change to the ball path", () => {
  const path = (t: number): [number, number] => [20 + 4 * t, 30];
  const ball = (t: number): [number, number, number] => [20.48 + 4 * t, 30, 0];
  const marker = { slot: 15, path: (t: number): [number, number] => [32.5 - 2 * (t - 3), 30.62] };
  const normal = play(5, path, ball, [], 6, true, marker);
  const challenged = play(5, path, ball, [{ kind: "tackle", slot: 15, opponent: 5, frame: 30 }], 6, true, marker);
  onPitch(players => {
    const heights = [normal, challenged].map(at => {
      const samples: number[] = [];
      follow(players, at, 5, 2.4, 3.6, (t, bone) => {
        const f = at(t * 10);
        assert.equal(f.carrierIdx, 5);
        assert.equal(f.bm, normal(t * 10).bm);
        assert.ok(bone(0).y > 0.7);
        samples.push(Math.max(bone(11).y, bone(5).y));
      });
      return samples;
    });
    assert.ok(heights[1].some((y, i) => y > heights[0][i] + 0.09));
  });
});

test("a close marker makes room and jockeys without moving the carrier or manufacturing a tackle", () => {
  const marker = { slot: 15, path: (): [number, number] => [34.36, 30] };
  const at = play(5, () => [34, 30], () => [34, 30.38, 0], [], 6, true, marker);
  onPitch(players => {
    const lift: number[] = [];
    follow(players, at, 15, 2, 3.5, (t, bone) => {
      const carrier = players.models[5].skeleton.bones[0].position;
      assert.ok(bone(0).distanceTo(carrier) > 0.45);
      assert.ok(Math.abs(carrier.x - 34) < 0.11);
      lift.push(bone(5).y - bone(11).y);
      assert.equal(at(10 * t).moves.length, 0);
    });
    assert.ok(Math.max(...lift) - Math.min(...lift) > 0.045);
  });
});

test("two off-ball runners brace through repeated shoulder contact and release without a pop", () => {
  const path = (t: number): [number, number] => [50 - 3.25 * t, 30];
  const marker = { slot: 15, path: (t: number): [number, number] => [50 - 3.25 * t, 30.78 + 0.44 * Math.cos(4 * t)] };
  const at = play(5, path, t => [46 - 3.25 * t, 30, 0], [], 6, false, marker);
  onPitch(players => {
    let close = 0;
    const previous = new Map<T.Bone, T.Quaternion>();
    follow(players, at, 5, 1, 5, (t, bone) => {
      const rival = players.models[15];
      rival.updateMatrixWorld(true);
      const other = (id: number) => new T.Vector3().setFromMatrixPosition(rival.skeleton.bones[id].matrixWorld);
      const a = bone(16), b = other(16);
      const gap = (p: T.Vector3, q: T.Vector3) => Math.hypot(p.x - q.x, p.z - q.z);
      assert.ok(gap(a, b) > 0.43, `chests overlap at ${t}`);
      if (marker.path(t)[1] - 30 < 0.41) {
        close++;
        assert.ok(gap(a, b) < 0.79, `runners bounced apart at ${t}`);
        for (const j of [7, 8, 13, 14]) {
          assert.ok(gap(bone(j), b) > 0.16 && gap(other(j), a) > 0.16, `arm ${j} in the other shirt at ${t}`);
        }
      }
      for (const slot of [5, 15]) {
        for (const j of [1, 16, 6, 7, 8, 12, 13, 14]) {
          const joint = players.models[slot].skeleton.bones[j];
          const last = previous.get(joint);
          if (last) assert.ok(last.angleTo(joint.quaternion) < 0.42, `slot ${slot} joint ${j} at ${t}`);
          previous.set(joint, joint.quaternion.clone());
        }
      }
    });
    assert.ok(close > 10);
  });
});

test("no joint snaps in a tackle, a fall or a slide", () => {
  onPitch((players) => {
    for (const [slot, moves] of [
      [5, [{ kind: "tackle", frame: 30 }]],
      [7, [{ kind: "contact", frame: 30, opponent: 15 }]],
    ] as const) {
      const at = play(slot, (t) => [20 + (t < 3 ? 5 * t : 15 + 1.2 * (t - 3) + (3.8 / 3) * (1 - Math.exp(-3 * (t - 3)))), 30], (t) => [20 + 5 * Math.min(t, 3) + 0.9, 30.2, 0], moves as unknown as Partial<MatchMove>[]);
      const last = Array.from({ length: 23 }, () => new T.Quaternion());
      follow(players, at, slot, 1.4, 5.9, (t, _, turn) => {
        for (let id = 1; id < 22; id++) {
          const rate = last[id].angleTo(turn(id)) * 60;
          if (t > 1.5) assert.ok(rate < 45, `${moves[0].kind}: bone ${id} turns ${rate.toFixed(0)} rad/s at ${(t - 3).toFixed(2)}`);
          last[id].copy(turn(id));
        }
      });
    }
  });
});

test("a ball taken on the chest drops to the boot instead of jumping to the grass", () => {
  const moves = [
    { kind: "control", frame: 100, slot: 4, contact: [3000, 3000, 122] },
    { kind: "carry", frame: 103, slot: 4, contact: [3040, 3000, 0] },
  ] as unknown as MatchMove[];
  let last = 1.22;
  for (let k = 0; k <= 20; k++) {
    const height = broughtDown(moves, 100 + (3 * k) / 20, 10);
    assert.ok(height <= last + 1e-9 && last - height < 0.12, `${height} after ${last}`);
    last = height;
  }
  assert.ok(last < 0.02);
  assert.equal(broughtDown(moves, 104, 10), 0);
  // Nothing to do for a ball that was on the ground all along.
  assert.equal(broughtDown([{ ...moves[0], contact: [3000, 3000, 0] }] as MatchMove[], 101, 10), 0);
});
