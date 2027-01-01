import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { hairCut, parseAthlete, PART, type AthleteMeta } from "./athleteModel";
import { skeleton } from "./athlete";
import { fitRig, identity } from "./identity";
import { BOOTS, PLAIN, SOCKS, wearFit } from "./kitChoices";
import { reservedSeat, substituteSeat } from "./dugout";
import { benchPose, holdBoard } from "./touchlinePose";
import { teamOutfits } from "./players";
import type { TeamSheet } from "../../../../types";

const dir = new URL("./maps/athlete/", import.meta.url);
const meta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8")) as AthleteMeta;
const file = readFileSync(new URL("athlete.bin", dir));
const bin = file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength);
const CHOICES = Object.values(SOCKS).flatMap((socks) => Object.values(BOOTS).map((boots) => ({ socks, boots })));

test("the MakeHuman athlete parses into levels that share one vertex buffer", () => {
  const { geometry } = parseAthlete(meta, bin);
  const part = new Uint8Array(bin, meta.part, meta.count);
  let previous = Infinity;
  for (let level = 0; level < meta.levels.length; level++) {
    const bald = geometry(level, -1);
    const styled = geometry(level, 1);
    assert.equal(bald.getAttribute("position"), styled.getAttribute("position"));
    assert.equal(bald.morphAttributes.position.length, 11);
    const index = styled.getIndex()!.array;
    assert.ok(index.length < previous, "each level is lighter");
    for (const feature of [PART.eyes, PART.brows]) {
      const both = new Set<number>();
      for (const i of index) if (part[i] === feature) both.add(Math.sign(styled.attributes.position.getX(i)));
      assert.ok(both.has(-1) && both.has(1), "both eyes and brows survive at level " + level);
    }
    previous = index.length;
    for (const i of index) {
      assert.ok(i < meta.count);
      // A player's geometry holds only the hair style they wear.
      assert.ok(part[i] < PART.hair || part[i] === PART.hair + 1);
    }
    assert.ok(bald.getIndex()!.array.every((i) => part[i] < PART.hair));
  }
  // The full player stays near the old body's budget; the far level is light.
  for (const choice of CHOICES) {
    const close = geometry(0, 1, choice).getIndex()!.count / 3;
    assert.ok(close < 40000, `${close} triangles`);
    assert.ok(geometry(meta.levels.length - 1, 1, choice).getIndex()!.count / 3 < 7000);
  }
});

test("expressions move the face a little, close the eyes, and leave the rest of the body alone", () => {
  const { attributes } = parseAthlete(meta, bin).geometry(0, 1);
  const { names, count, table } = meta.faces;
  const moves = new Int16Array(bin, table, names.length * count * 6); // 0.01 mm, then normals
  const move = (name: string, vertex: number, axis: number) => {
    const row = attributes.face.getX(vertex);
    return row ? moves[(names.indexOf(name) * count + row - 1) * 6 + axis] * 1e-5 : 0;
  };
  // The game sets these by name.
  assert.deepEqual([...names].sort(), ["anger", "blink", "focus", "joy", "pain", "roar", "sad", "shock", "smile", "tired"]);
  const jaw = { upper: 0, lower: 0 };
  let corners = 0,
    lids = 0;
  for (let i = 0; i < meta.count; i++) {
    const [x, y, z] = [attributes.position.getX(i), attributes.position.getY(i), attributes.position.getZ(i)];
    const part = attributes.part.getX(i);
    assert.ok(attributes.face.getX(i) <= count);
    if (y < 0.5 || part >= PART.hair) assert.equal(attributes.face.getX(i), 0, "only the head has a face");
    for (const name of names) assert.ok(Math.hypot(move(name, i, 0), move(name, i, 1), move(name, i, 2)) < 0.035, `${name} at ${y}`);
    if (part === PART.teeth) {
      const row = y > 0.62 ? "upper" : y < 0.605 ? "lower" : undefined;
      if (row) jaw[row] = Math.min(jaw[row], move("roar", i, 1));
    }
    if (part !== PART.skin) continue;
    if (Math.abs(Math.abs(x) - 0.026) < 0.003 && Math.abs(y - 0.6155) < 0.003 && z > 0.13) corners = Math.max(corners, move("smile", i, 1));
    if (Math.abs(y - 0.69) < 0.006 && z > 0.11) lids = Math.min(lids, move("blink", i, 1));
  }
  assert.ok(jaw.upper === 0 && jaw.lower < -0.008, "the lower jaw opens and the upper one stays");
  assert.ok(corners > 0.003, `the corners of a smile go up, here ${corners} m`);
  assert.ok(lids < -0.005, `the eyelids come down, here ${lids} m`);
});

test("skin weights sum to exactly one, so players far from the origin do not tear", () => {
  const weights = new Uint8Array(bin, meta.skinWeight, meta.count * 4);
  const bones = new Uint8Array(bin, meta.skinIndex, meta.count * 4);
  for (let v = 0; v < meta.count; v++) {
    assert.equal(weights[v * 4] + weights[v * 4 + 1] + weights[v * 4 + 2] + weights[v * 4 + 3], 255);
    for (let k = 0; k < 4; k++) assert.ok(bones[v * 4 + k] < meta.config.length);
  }
});

test("the collarbone and the arm share the top of the shoulder, and the sleeve goes with the arm", () => {
  const joint = (k: number): number[] => {
    const [parent, x, y, z] = meta.config[k];
    const up = parent < 0 ? [0, 0, 0] : joint(parent);
    return [x + up[0], y + up[1], z + up[2]];
  };
  const { attributes } = parseAthlete(meta, bin).geometry(0, 1);
  const p = attributes.position.array,
    bones = attributes.skinIndex.array,
    weights = attributes.skinWeight.array;
  for (const [arm, blade] of [[6, 18], [12, 19]]) {
    const [jx, jy, jz] = joint(arm);
    let top = 0,
      sleeve = 0;
    for (let i = 0; i < meta.count; i++) {
      const x = (p[i * 3] - jx) * Math.sign(jx),
        y = p[i * 3 + 1] - jy,
        z = p[i * 3 + 2] - jz;
      const of = (bone: number) => [0, 1, 2, 3].reduce((n, k) => n + (bones[i * 4 + k] === bone ? weights[i * 4 + k] : 0), 0);
      assert.equal([0, 1, 2, 3].reduce((n, k) => n + weights[i * 4 + k], 0), 255);
      if (Math.hypot(x, z) < 0.03 && y > 0.04 && y < 0.12) {
        top++;
        assert.ok(of(arm) < 150, `${of(arm)} of 255 on the arm, right above the joint`);
        assert.ok(of(blade) > 60, `${of(blade)} of 255 on the collarbone, right above the joint`);
      }
      if (Math.abs(x) < 0.08 && y < -0.18 && y > -0.24 && of(arm) + of(arm + 1) > 200) {
        sleeve++;
        assert.ok(of(blade) < 20, "the collarbone pulls the sleeve");
      }
    }
    assert.ok(top > 5 && sleeve > 5, `${top} and ${sleeve} points`);
  }
});

test("the MakeHuman rig keeps the gait's leg lengths and fits every identity", () => {
  const rig = skeleton(meta.config, meta.arms);
  for (const i of [4, 5, 10, 11]) assert.equal(rig.bones[i].position.y, -0.435);
  const { geometry } = parseAthlete(meta, bin);
  const mesh = new T.SkinnedMesh(geometry(0, 0), new T.MeshBasicMaterial());
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  fitRig(mesh, identity(7, undefined, { build: "stocky", jaw: "strong", hair_style: "Quiff" } as never), true, true);
  assert.ok(mesh.morphTargetInfluences!.every(Number.isFinite));
  assert.ok(mesh.morphTargetInfluences![mesh.morphTargetDictionary!.mass] > 0);
  assert.equal(rig.bones[2].scale.x, 1, "a real head needs no shrinking");
});

test("the bench fits all substitutes and keeps both managers' seats free", () => {
  for (const team of [0, 1]) {
    for (let n = 1; n <= 15; n++) {
      const row = Array.from({ length: n }, (_, i) => substituteSeat(team, i, n));
      row.push(team ? -reservedSeat : reservedSeat);
      row.sort((a, b) => a - b);
      assert.ok(row.every((x, i) => Math.abs(x) < 4.65 && (!i || x - row[i - 1] > 0.6)));
    }
  }
});

test("seated players plant their boots and keep their wrists inside their own seat", () => {
  const { geometry } = parseAthlete(meta, bin);
  for (const [height_cm, leg_length, arm_length] of [[161, 25, 20], [182, 50, 50], [201, 90, 79]]) {
    const profile = identity(37, undefined, { height_cm, leg_length, arm_length } as never, meta);
    const rig = skeleton(meta.config, meta.arms);
    const mesh = new T.SkinnedMesh(geometry(0, 1), new T.MeshBasicMaterial());
    const b = rig.bones;
    mesh.add(b[0]);
    mesh.bind(rig);
    fitRig(mesh, profile, false, true);
    b[0].position.set(43, 0.52 + 0.092 * profile.scale, 72.34);
    b[0].rotation.y = Math.PI;
    b[1].rotation.x = 0.21;
    benchPose(b, profile, 1, 4.2);
    for (const i of [3, 9]) {
      const boot = b[i + 2].localToWorld(new T.Vector3(0, -0.079, 0.06));
      const hand = b[i + 5].getWorldPosition(new T.Vector3());
      assert.ok(b[i + 5].quaternion.angleTo(new T.Quaternion()) < 0.75, "seated wrist folded at the cuff");
      assert.ok(Math.abs(boot.y) < 0.015, "boot at " + boot.y);
      assert.ok(Math.abs(hand.x - 43) < 0.29 && (i === 3 ? hand.x > 43 : hand.x < 43));
      assert.ok(hand.y > 0.5 && hand.y < 0.99 && hand.z < 72.25);
    }
    b[0].position.y = profile.hips * profile.scale;
    b[1].rotation.x = 0.035;
    const board = new T.Group();
    board.position.set(43, 1.48, 71.98);
    holdBoard(b, board);
    for (const i of [8, 14]) {
      const grip = board.localToWorld(new T.Vector3(i === 8 ? 0.29 : -0.29, -0.07, 0.054));
      assert.ok(b[i].getWorldPosition(new T.Vector3()).distanceTo(grip) < 0.045);
    }
  }
});

test("stepping into the technical area keeps the manager's back boot planted", () => {
  const { geometry } = parseAthlete(meta, bin);
  const profile = identity(41, undefined, undefined, meta);
  const rig = skeleton(meta.config, meta.arms);
  const mesh = new T.SkinnedMesh(geometry(0, 1), new T.MeshBasicMaterial());
  const b = rig.bones;
  mesh.add(b[0]);
  mesh.bind(rig);
  fitRig(mesh, profile, false, true);
  b[0].rotation.y = Math.PI;
  const sole = (j: number) => b[j].localToWorld(new T.Vector3(0, -0.079, 0.06));
  let anchor: T.Vector3 | undefined;
  for (const step of [0, 0.25, 0.5, 0.75, 1, 0.5, 0]) {
    const sway = Math.sin(step * 4) * 0.05;
    b[0].position.set(43 + sway, (profile.hips - 0.004) * profile.scale - 0.025 * step, 70.47 - 0.17 * step);
    benchPose(b, profile, 0, 2, step, sway);
    anchor ??= sole(5);
    assert.ok(sole(5).distanceTo(anchor) < 0.012);
    if (step === 0.5) assert.ok(sole(11).y > 0.045);
    if (step === 1) assert.ok(sole(11).z < anchor.z - 0.3 && Math.abs(sole(11).y) < 0.02);
  }
});

test("hair styles map onto the modelled styles", () => {
  const cut = (look: object) => hairCut(meta.hairStyles, identity(3, undefined, look as never));
  const name = (look: object) => meta.hairStyles[cut(look).style];
  assert.equal(cut({ hair_style: "Shaved" }).style, -1);
  assert.equal(cut({ hair_style: "Buzz cut" }).style, -1);
  assert.ok(cut({ hair_style: "Buzz cut" }).scalp > 0.5);
  assert.equal(name({ hair_style: "Afro" }), "afro01");
  assert.equal(name({ hair_style: "Dreadlocks" }), "braid01");
  assert.equal(name({ hair_style: "Ponytail", hair_length: "long" }), "ponytail01");
  assert.equal(name({ hair_style: "Long wavy", hair_length: "long" }), "long01");
  assert.equal(name({ hair_style: "Quiff" }), "short04");
  assert.equal(name({ hair_style: "Short crop" }), "short02");
});

test("each side wears its whole kit, and a clash switch drops the pattern", () => {
  const sheet = (primary: string, secondary: string, pattern: "stripes" | "hoops") =>
    ({
      kit_primary: primary,
      kit_secondary: secondary,
      kit: { pattern, shorts: "#000000", socks: "#00ff00", keeper_primary: "#123456", keeper_secondary: "#abcdef", crest: 9 },
    }) as TeamSheet;
  const [home, away] = teamOutfits(sheet("#c8102e", "#ffffff", "stripes"), sheet("#1b3d8f", "#ffffff", "hoops"));
  assert.deepEqual([home.outfield.pattern, home.outfield.shorts, home.outfield.socks], ["stripes", "#000000", "#00ff00"]);
  assert.equal(away.outfield.pattern, "hoops");
  assert.equal(home.keeper.shirt, "#123456");
  // Same shirt colours: the away side changes shirts, so its pattern no longer applies.
  const [, clash] = teamOutfits(sheet("#c8102e", "#ffffff", "stripes"), sheet("#c8102e", "#1b3d8f", "hoops"));
  assert.equal(clash.outfield.pattern, "plain");
  // Older sheets without kit details: plain shirts, trim-coloured shorts, gold keeper.
  const [old] = teamOutfits({ kit_primary: "#c8102e", kit_secondary: "#ffffff" } as TeamSheet, sheet("#1b3d8f", "#fff", "hoops"));
  assert.deepEqual([old.outfield.pattern, old.outfield.shorts, old.keeper.shirt], ["plain", "#ffffff", "#dda119"]);
});

test("the standing MakeHuman rig reaches the listed height for different leg and torso lengths", () => {
  const geo = parseAthlete(meta, bin).geometry(0, -1);
  const parts = geo.getAttribute("part");
  const positions = geo.getAttribute("position");
  let crown = 0;
  for (let i = 0; i < parts.count; i++) {
    if (parts.getX(i) === PART.skin && positions.getY(i) > positions.getY(crown)) crown = i;
  }
  for (const [height_cm, leg_length, torso_length] of [
    [161, 25, 80],
    [184, 50, 50],
    [201, 90, 20],
  ]) {
    const profile = identity(7, undefined, { height_cm, leg_length, torso_length } as never, meta);
    const rig = skeleton(meta.config, meta.arms);
    const mesh = new T.SkinnedMesh(geo, new T.MeshBasicMaterial());
    mesh.add(rig.bones[0]);
    mesh.bind(rig);
    fitRig(mesh, profile, false, true);
    rig.bones[0].position.y = profile.hips * profile.scale;
    mesh.updateMatrixWorld(true);
    const actual = mesh.getVertexPosition(crown, new T.Vector3()).y;
    assert.ok(Math.abs(actual - height_cm / 100) < 0.003, height_cm + " cm, got " + actual * 100);
  }
});

test("raised laces and studs follow both feet and only appear at the closest level", () => {
  const { geometry } = parseAthlete(meta, bin);
  for (let level = 0; level < meta.levels.length; level++) {
    const g = geometry(level, -1);
    const detail = g.getAttribute("detail");
    const bones = g.getAttribute("skinIndex");
    const pieces = new Set<string>();
    for (const i of g.getIndex()!.array) {
      if (g.getAttribute("part").getX(i) !== PART.boots || detail.getY(i) < 0.2) continue;
      const left = g.getAttribute("position").getX(i) > 0;
      assert.equal(bones.getX(i), left ? 11 : 5);
      assert.equal(bones.getY(i), left ? 21 : 20);
      pieces.add([left, detail.getY(i) > 0.6].join("/"));
    }
    assert.equal(pieces.size, level === 0 ? 4 : 0);
  }
});

test("the kit is whole at every level and moves only with the limbs it covers", () => {
  const { geometry } = parseAthlete(meta, bin);
  const kit = [PART.shirt, PART.shorts, PART.socks, PART.boots];
  // Forearms and hands hang beside the shorts, and must never pull at them.
  const bones: Record<number, number[]> = {
    [PART.shirt]: [0, 1, 2, 3, 6, 9, 12, 16, 17, 18, 19],
    [PART.shorts]: [0, 1, 2, 3, 4, 9, 10],
    [PART.socks]: [4, 5, 10, 11, 20, 21],
    [PART.boots]: [5, 11, 20, 21],
  };
  for (const [level, choice] of meta.levels.flatMap((_, l) => CHOICES.map((c) => [l, c] as const))) {
    const g = geometry(level, -1, choice);
    const part = g.getAttribute("part");
    // Socks over the knee bend with the thigh as well.
    bones[PART.socks] = choice.socks === SOCKS.high ? [3, 4, 5, 9, 10, 11, 20, 21] : [4, 5, 10, 11, 20, 21];
    const sides = new Set<string>();
    for (const i of new Set(g.getIndex()!.array)) {
      const p = part.getX(i);
      if (!kit.includes(p)) continue;
      const u = g.getAttribute("uv").getX(i);
      const v = g.getAttribute("uv").getY(i);
      assert.ok(u >= 0 && u <= 1 && v >= 0 && v <= 1, "the shared picture covers the kit");
      for (let k = 0; k < 4; k++) {
        if (g.getAttribute("skinWeight").getComponent(i, k) > 0) {
          assert.ok(bones[p].includes(g.getAttribute("skinIndex").getComponent(i, k)), `part ${p} follows its own limbs`);
        }
      }
      sides.add(p + (g.getAttribute("position").getX(i) > 0 ? " left" : " right"));
    }
    assert.equal(sides.size, 8, "both halves of all four garments at level " + level);
  }
});

test("skin stays inside the sleeves, the shorts and the socks, whatever the build", () => {
  const names = meta.morphs.map((m) => m.name);
  // Left limb: where its middle runs in the bind pose, and the heights the cloth covers.
  const limbs = [
    { kit: PART.shirt, x: 0.2, z: 0.012, from: 0.285, to: 0.33, bones: [12], socks: SOCKS.regular, spare: 0 },
    { kit: PART.shorts, x: 0.11, z: 0, from: -0.3, to: -0.24, bones: [9], socks: SOCKS.regular, spare: 0 },
    { kit: PART.socks, x: 0.12, z: -0.012, from: -0.53, to: -0.48, bones: [10], socks: SOCKS.regular, spare: 0 },
    // The shader draws the knee in by 6 mm under these.
    { kit: PART.socks, x: 0.11, z: 0.005, from: -0.4, to: -0.378, bones: [9], socks: SOCKS.high, spare: 0.006 },
    { kit: PART.socks, x: 0.12, z: -0.02, from: -0.69, to: -0.662, bones: [10], socks: SOCKS.low, spare: 0 },
  ];
  const { geometry } = parseAthlete(meta, bin);
  for (const morph of [-1, names.indexOf("mass"), names.indexOf("muscle"), names.indexOf("shoulders")]) {
    for (const limb of limbs) {
      const g = geometry(0, -1, { socks: limb.socks, boots: BOOTS.laced });
      const part = g.getAttribute("part");
      const index = [...g.getIndex()!.array];
      const at = (i: number) => {
        const p = new T.Vector3().fromBufferAttribute(g.getAttribute("position"), i);
        return morph < 0 ? p : p.add(new T.Vector3().fromBufferAttribute(g.morphAttributes.position[morph], i));
      };
      const cloth: T.Triangle[] = [];
      for (let t = 0; t < index.length; t += 3) {
        if (part.getX(index[t]) !== limb.kit) continue;
        const [a, b, c] = [at(index[t]), at(index[t + 1]), at(index[t + 2])];
        if (Math.max(a.y, b.y, c.y) > limb.from && Math.min(a.y, b.y, c.y) < limb.to && a.x > 0.02) cloth.push(new T.Triangle(a, b, c));
      }
      let checked = 0;
      for (const i of new Set(index)) {
        if (part.getX(i) !== PART.skin || !limb.bones.includes(g.getAttribute("skinIndex").getX(i))) continue;
        const p = at(i);
        if (p.x < 0 || p.y < limb.from || p.y > limb.to) continue;
        const middle = new T.Vector3(limb.x, p.y, limb.z);
        const ray = new T.Ray(middle, p.clone().sub(middle).normalize());
        const hits = cloth.map((t) => ray.intersectTriangle(t.a, t.b, t.c, false, new T.Vector3())).filter((h) => h !== null);
        if (!hits.length) continue;
        const outside = middle.distanceTo(p) - Math.max(...hits.map((h) => middle.distanceTo(h)));
        assert.ok(outside < 0.001 + limb.spare, `part ${limb.kit}, morph ${morph}: skin ${(outside * 1000).toFixed(1)} mm outside`);
        checked++;
      }
      assert.ok(checked > 8, `part ${limb.kit}: only ${checked} places checked`);
    }
  }
});

test("raised arms leave the crest, the kit maker and the name in shape", () => {
  const g = parseAthlete(meta, bin).geometry(0, -1);
  const position = g.getAttribute("position");
  const rig = skeleton(meta.config, meta.arms);
  const mesh = new T.SkinnedMesh(g, new T.MeshBasicMaterial());
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  mesh.updateMatrixWorld(true);
  const shirt = [...new Set(g.getIndex()!.array)].filter((i) => g.getAttribute("part").getX(i) === PART.shirt && g.getAttribute("detail").getY(i) < 0.5);
  const near = (x: number, y: number, front: boolean) =>
    shirt.filter((i) => Math.hypot(position.getX(i) - x, position.getY(i) - y) < 0.034 && position.getZ(i) > 0.02 === front);
  const prints = [near(0.085, 0.365, true), near(-0.085, 0.365, true), near(0.08, 0.405, false), near(-0.08, 0.405, false)];
  const place = (i: number) => mesh.getVertexPosition(i, new T.Vector3());
  const rest = new Map(prints.flat().map((i) => [i, place(i)]));
  for (const arm of [0.7, 1.5, 2.5]) {
    rig.bones[6].rotation.z = -arm;
    rig.bones[12].rotation.z = arm;
    mesh.updateMatrixWorld(true);
    for (const print of prints) {
      assert.ok(print.length > 6);
      for (const a of print) {
        for (const b of print) {
          const apart = rest.get(a)!.distanceTo(rest.get(b)!);
          if (apart > 0.03) assert.ok(Math.abs(place(a).distanceTo(place(b)) / apart - 1) < 0.12, `arms at ${arm}`);
        }
      }
    }
  }
});

test("bare arms and legs are finely modelled close up, and the same on both sides", () => {
  const { geometry } = parseAthlete(meta, bin);
  const g = geometry(0, -1);
  const position = g.getAttribute("position");
  const detail = g.getAttribute("detail");
  const index = g.getIndex()!.array;
  const edges: Record<string, number[]> = { arm: [], leg: [] };
  const radius = { arm: [new Map<number, number>(), new Map<number, number>()], leg: [new Map<number, number>(), new Map<number, number>()] };
  for (let t = 0; t < index.length; t += 3) {
    if (g.getAttribute("part").getX(index[t]) !== PART.skin) continue;
    const [a, b] = [0, 1].map((k) => new T.Vector3().fromBufferAttribute(position, index[t + k]));
    // Between cuff and wrist, and between shorts and socks.
    const where = Math.abs(a.x) > 0.13 && a.y > -0.05 && a.y < 0.27 && detail.getY(index[t]) < 0.5 ? "arm" : a.y < -0.29 && a.y > -0.47 ? "leg" : undefined;
    if (!where) continue;
    edges[where].push(a.distanceTo(b));
    const [x, z] = where === "arm" ? [0.197, 0.024] : [0.108, 0.008];
    const side = radius[where][a.x > 0 ? 0 : 1];
    const y = Math.round(a.y * 50);
    side.set(y, Math.max(side.get(y) ?? 0, Math.hypot(Math.abs(a.x) - x, a.z - z)));
  }
  for (const where of ["arm", "leg"] as const) {
    const mean = edges[where].reduce((sum, e) => sum + e, 0) / edges[where].length;
    assert.ok(mean < 0.016, `${where} edges of ${mean} m can't carry muscle`);
    const [left, right] = radius[where];
    assert.ok(left.size > 8);
    for (const [y, r] of left) assert.ok(Math.abs(r - right.get(y)!) < 0.004, `${where} at ${y / 50}: ${r} and ${right.get(y)}`);
  }
});

test("every limb has its own corner of the shared picture", () => {
  const charts = Object.values(meta.charts);
  assert.equal(charts.length, 4);
  charts.forEach(([x, y, w, h], i) => {
    assert.ok(x > 0 && y > 0 && x + w < 1 && y + h < 1);
    for (const [u, v, l, m] of charts.slice(i + 1)) assert.ok(x + w < u || u + l < x || y + h < v || v + m < y);
  });
  // Nothing on the kit may point into them.
  const { geometry } = parseAthlete(meta, bin);
  const uv = geometry(0, -1).getAttribute("uv");
  const g = geometry(0, -1);
  for (const i of new Set(CHOICES.flatMap((choice) => [...geometry(0, -1, choice).getIndex()!.array]))) {
    const part = g.getAttribute("part").getX(i);
    if (part < PART.shirt || part > PART.boots) continue;
    for (const [x, y, w, h] of charts) assert.ok(uv.getX(i) < x || uv.getX(i) > x + w || uv.getY(i) < y || uv.getY(i) > y + h, `part ${part} reaches a limb's chart`);
  }
});

test("bare calves join the leg without a gap at every level", () => {
  const { geometry } = parseAthlete(meta, bin);
  const position = geometry(0, -1).getAttribute("position");
  const place = (i: number) => [position.getX(i), position.getY(i), position.getZ(i)].map((v) => Math.round(v * 1e5)).join();
  for (let level = 0; level < meta.levels.length; level++) {
    const g = geometry(level, -1, { socks: SOCKS.low, boots: BOOTS.laced });
    const index = g.getIndex()!.array;
    const edges = new Map<string, number>();
    let lowest = 0;
    for (let t = 0; t < index.length; t += 3) {
      const corner = [index[t], index[t + 1], index[t + 2]];
      if (g.getAttribute("part").getX(corner[0]) !== PART.skin) continue;
      const y = corner.map((i) => position.getY(i));
      if (Math.max(...y) > -0.3) continue;
      lowest = Math.min(lowest, ...y);
      for (let k = 0; k < 3; k++) {
        const e = [place(corner[k]), place(corner[(k + 1) % 3])].sort().join("/");
        edges.set(e, (edges.get(e) ?? 0) + 1);
      }
    }
    assert.ok(lowest < -0.68, "the calf goes on into the sock");
    // Only the edge deep inside the sock belongs to one triangle.
    const open = [...edges].filter(([e, n]) => {
      const heights = e.split("/").map((p) => +p.split(",")[1] / 1e5);
      return n === 1 && heights.every((y) => y < -0.45 && y > -0.68);
    });
    assert.equal(open.length, 0, `${open.length} open edges at level ${level}: ${open[0]?.[0]}`);
  }
});

test("socks reach over the knee, up to it or half way down, and only some boots have laces or a collar", () => {
  const { geometry, geometries } = parseAthlete(meta, bin);
  const measure = (choice: (typeof CHOICES)[number], level = 0) => {
    const g = geometry(level, -1, choice);
    let top = -1,
      laces = 0,
      collar = 0;
    for (const i of new Set(g.getIndex()!.array)) {
      const part = g.getAttribute("part").getX(i);
      const piece = g.getAttribute("detail").getY(i);
      if (part === PART.socks && piece < 0.5) top = Math.max(top, g.getAttribute("position").getY(i));
      if (part === PART.socks && piece > 0.5) collar++;
      if (part === PART.boots && piece > 0.74) laces++;
    }
    return { top, laces: laces > 0, collar: collar > 0 };
  };
  const { laced } = BOOTS;
  assert.ok(measure({ socks: SOCKS.high, boots: laced }).top > -0.38);
  assert.ok(Math.abs(measure({ socks: SOCKS.regular, boots: laced }).top + 0.4745) < 0.001);
  assert.ok(measure({ socks: SOCKS.low, boots: laced }).top < -0.64);
  assert.deepEqual(
    Object.values(BOOTS).map((boots) => {
      const { laces, collar } = measure({ socks: SOCKS.regular, boots });
      return [laces, collar];
    }),
    [
      [true, false],
      [false, false],
      [true, true],
    ],
  );
  // With no choice given a player gets the usual kit, and distant boots without laces are not made twice.
  assert.equal(geometry(0, -1), geometry(0, -1, PLAIN));
  const far = meta.levels.length - 1;
  assert.equal(geometry(far, -1, { socks: 0, boots: BOOTS.laceless }), geometry(far, -1));
  const made = geometries.size;
  geometry(0, -1, PLAIN);
  assert.equal(geometries.size, made);
});

test("a loose fit is wider and longer, and leaves the collar and the crest alone", () => {
  const g = parseAthlete(meta, bin).geometry(0, -1);
  const mesh = new T.SkinnedMesh(g, new T.MeshBasicMaterial());
  const names = meta.morphs.map((m) => m.name);
  const position = g.getAttribute("position");
  const box = (part: number, fit: number) => {
    const move = g.morphAttributes.position[names.indexOf(part === PART.shirt ? "shirt" : "shorts")];
    const b = new T.Box3();
    for (const i of new Set(g.getIndex()!.array)) {
      if (g.getAttribute("part").getX(i) !== part) continue;
      const p = new T.Vector3().fromBufferAttribute(position, i);
      if (part === PART.shirt && g.getAttribute("detail").getY(i) > 0.5) continue;
      if (part === PART.shorts && p.y > -0.2) continue;
      b.expandByPoint(p.addScaledVector(new T.Vector3().fromBufferAttribute(move, i), fit));
    }
    return b;
  };
  for (const part of [PART.shirt, PART.shorts]) {
    const [tight, usual, loose] = [-0.4, 0, 1].map((fit) => box(part, fit));
    assert.ok(loose.min.y < usual.min.y - 0.015 && tight.min.y > usual.min.y + 0.005, "the hem moves");
    assert.ok(loose.max.z - loose.min.z > usual.max.z - usual.min.z + 0.01, "there is more room");
  }
  for (const i of new Set(g.getIndex()!.array)) {
    const part = g.getAttribute("part").getX(i);
    const moved = (name: string) => new T.Vector3().fromBufferAttribute(g.morphAttributes.position[names.indexOf(name)], i).length();
    if (part !== PART.shirt) assert.equal(moved("shirt"), 0);
    else if (position.getY(i) > 0.5 && Math.abs(position.getX(i)) < 0.09) assert.ok(moved("shirt") < 0.006, `the collar moves ${moved("shirt")}`);
    if (part !== PART.shorts) assert.equal(moved("shorts"), 0);
  }
  wearFit(mesh, { ...PLAIN, shirt: 0.7, shorts: -0.5 });
  assert.equal(mesh.morphTargetInfluences![mesh.morphTargetDictionary!.shirt], 0.7);
  assert.equal(mesh.morphTargetInfluences![mesh.morphTargetDictionary!.shorts], -0.5);
  // The code-built body has no such cuts.
  assert.doesNotThrow(() => wearFit(new T.SkinnedMesh(new T.BoxGeometry(), new T.MeshBasicMaterial()), PLAIN));
});

test("creases come from one shared picture that keeps every value", () => {
  const picture = readFileSync(new URL("kit.webp", dir));
  assert.equal(picture.toString("latin1", 12, 16), "VP8L", "lossless: slopes are numbers, not colours");
  const size = picture.readUInt32LE(21);
  assert.deepEqual([(size & 0x3fff) + 1, ((size >> 14) & 0x3fff) + 1], [1536, 1536]);
  assert.ok(meta.kit > 1 && meta.kit < 2, "metres across");
});
