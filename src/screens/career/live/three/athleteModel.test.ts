import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { hairCut, parseAthlete, PART, type AthleteMeta } from "./athleteModel";
import { skeleton } from "./athlete";
import { fitRig, identity } from "./identity";
import { teamOutfits } from "./players";
import type { TeamSheet } from "../../../../types";

const dir = new URL("./maps/athlete/", import.meta.url);
const meta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8")) as AthleteMeta;
const file = readFileSync(new URL("athlete.bin", dir));
const bin = file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength);

test("the MakeHuman athlete parses into levels that share one vertex buffer", () => {
  const { geometry } = parseAthlete(meta, bin);
  const part = new Uint8Array(bin, meta.part, meta.count);
  let previous = Infinity;
  for (let level = 0; level < meta.levels.length; level++) {
    const bald = geometry(level, -1);
    const styled = geometry(level, 1);
    assert.equal(bald.getAttribute("position"), styled.getAttribute("position"));
    assert.equal(bald.morphAttributes.position.length, 9);
    const index = styled.getIndex()!.array;
    assert.ok(index.length < previous, "each level is lighter");
    previous = index.length;
    for (const i of index) {
      assert.ok(i < meta.count);
      // A player's geometry holds only the hair style they wear.
      assert.ok(part[i] < PART.hair || part[i] === PART.hair + 1);
    }
    assert.ok(bald.getIndex()!.array.every((i) => part[i] < PART.hair));
  }
  // The full player stays near the old body's budget; the far level is light.
  assert.ok(geometry(0, 1).getIndex()!.count / 3 < 40000);
  assert.ok(geometry(meta.levels.length - 1, 1).getIndex()!.count / 3 < 7000);
});

test("skin weights sum to exactly one, so players far from the origin do not tear", () => {
  const weights = new Uint8Array(bin, meta.skinWeight, meta.count * 4);
  const bones = new Uint8Array(bin, meta.skinIndex, meta.count * 4);
  for (let v = 0; v < meta.count; v++) {
    assert.equal(weights[v * 4] + weights[v * 4 + 1] + weights[v * 4 + 2] + weights[v * 4 + 3], 255);
    for (let k = 0; k < 4; k++) assert.ok(bones[v * 4 + k] < meta.config.length);
  }
});

test("the MakeHuman rig keeps the gait's leg lengths and fits every identity", () => {
  const rig = skeleton(meta.config);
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
    const rig = skeleton(meta.config);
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
