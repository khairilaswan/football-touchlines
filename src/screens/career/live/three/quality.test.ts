import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { athleteGeometry, skeleton } from "./athlete";
import { fitRig, identity } from "./identity";
import { skyMap } from "./lighting";
import { pixelRatio, PlayClock, playerLevel, presets, ResolutionGovernor, savedQuality } from "./quality";
import { hybridCrowd, seats, spectatorGeometry } from "./supporters";

test("a saved preset takes priority over the first-run hardware hint", () => {
  assert.equal(savedQuality(null, 4), "medium");
  assert.equal(savedQuality("toString", 8), "high");
  assert.equal(savedQuality("ultra", 2), "ultra");
  assert.equal(savedQuality("low", 16), "low");
  for (const q of Object.values(presets)) {
    for (const [w, h] of [
      [256, 240],
      [3840, 2160],
      [5560, 360],
    ]) {
      const scale = pixelRatio(q, w, h, 3, 2048);
      assert.ok(scale <= q.dpr && scale > 0);
      assert.ok(Math.max(w, h) * scale <= 2048);
      assert.ok(w * h * scale * scale <= q.pixels + 1);
    }
  }
});

test("resolution ignores pauses, scales down under sustained load and recovers slowly", () => {
  const g = new ResolutionGovernor();
  let now = 0;
  const sample = (n: number, delta: number) => {
    for (let i = 0; i < n; i++) g.observe((now += delta), true);
  };
  sample(40, 50);
  g.observe(now, false);
  sample(40, 50);
  sample(1, 5000);
  assert.equal(g.scale, 1);
  sample(45, 110);
  assert.equal(g.scale, 0.86);
  sample(90, 52);
  assert.equal(g.scale, 0.72);
  sample(134, 16);
  assert.equal(g.scale, 0.72);
  sample(1, 16);
  assert.equal(g.scale, 0.86);
  sample(135, 16);
  assert.equal(g.scale, 1);
});

// A live match as the screen draws it: a new moment every `delta`, `work` of it
// spent drawing, and the same moment again after every 100 ms.
function play(g: ResolutionGovernor, seconds: number, delta: number, work = 5, from = 0) {
  const clock = new PlayClock();
  let now = from,
    pushed = from;
  const draw = (step: number) => {
    const state = clock.read(now, step);
    if (state !== "again") g.observe(now, state === "playing");
    if (state === "playing") clock.drawn(now + work);
  };
  while (now < from + seconds * 1000) {
    now += delta;
    draw(delta / 1000);
    if (now - pushed < 100) continue;
    pushed = now;
    now += work + 2;
    draw(0);
    now -= work + 2;
  }
  return now;
}

test("redrawing the same moment during a live match doesn't restart the readings", () => {
  const g = new ResolutionGovernor();
  play(g, 10, 45);
  assert.equal(g.scale, 0.72);
  const clock = new PlayClock();
  assert.equal(clock.read(0, 0), "paused");
  clock.drawn(1000);
  assert.equal(clock.read(1100, 0), "again");
  assert.equal(clock.read(1300, 0), "paused");
  assert.equal(clock.read(1100, -1), "paused");
});

test("3D counts as too slow only after it stays slow at the smallest size", () => {
  const slow = (seconds: number, delta: number, work?: number) => {
    const g = new ResolutionGovernor();
    play(g, seconds, delta, work);
    return g.overloaded;
  };
  assert.equal(slow(60, 16), false);
  assert.equal(slow(60, 33), false);
  assert.equal(slow(60, 40), false);
  assert.equal(slow(9, 50), false);
  assert.equal(slow(13, 50), true);
  // Three frames a second, nearly all of it spent drawing.
  assert.equal(slow(90, 333, 320), true);
  // The smaller size was enough.
  const g = new ResolutionGovernor();
  const now = play(g, 6, 50);
  assert.equal(g.scale, 0.72);
  play(g, 60, 30, 5, now);
  assert.equal(g.overloaded, false);
});

test("player detail has separate entry and exit boundaries", () => {
  assert.equal(playerLevel(90, 2, 1), 1);
  assert.equal(playerLevel(90, 2, 0), 0);
  assert.equal(playerLevel(35, 2, 1), 1);
  assert.equal(playerLevel(35, 2, 2), 2);
  assert.equal(playerLevel(200, 0, 1), 1);
  assert.equal(playerLevel(200, 3, 1), 0);
});

test("smaller player meshes preserve skin weights, body shapes and the same bound skeleton", () => {
  const meshes = [0, 1, 2].map(athleteGeometry);
  const player = new T.SkinnedMesh(meshes[0]);
  const sk = skeleton();
  player.add(sk.bones[0]);
  player.bind(sk);
  fitRig(player, identity(43), false);
  const keys = meshes[0].morphAttributes.position!.map((a) => a.name);
  let lastBytes = Infinity,
    lastCount = Infinity;
  for (const geo of meshes) {
    const { position, normal, skinIndex, skinWeight, uv } = geo.attributes;
    assert.equal(position.array.BYTES_PER_ELEMENT, 2);
    assert.equal(normal.array.BYTES_PER_ELEMENT, 1);
    assert.ok(uv.normalized && skinWeight.normalized);
    const shapes = geo.morphAttributes.position!;
    assert.deepEqual(
      shapes.map((a) => a.name),
      keys,
    );
    const attrs = [...Object.values(geo.attributes), ...shapes];
    assert.ok(attrs.every((a) => a.count === position.count));
    const bytes = attrs.reduce((sum, a) => sum + a.array.byteLength, geo.index!.array.byteLength);
    assert.ok(bytes < lastBytes && position.count < lastCount);
    lastBytes = bytes;
    lastCount = position.count;
    assert.ok(geo.index!.array.every((i) => i < position.count));
    assert.ok(skinIndex.array.every((i) => i < sk.bones.length));
    player.geometry = geo;
    player.updateMatrixWorld(true);
    const point = new T.Vector3();
    for (let i = 0; i < position.count; i++) {
      const sum = skinWeight.getX(i) + skinWeight.getY(i) + skinWeight.getZ(i) + skinWeight.getW(i);
      assert.ok(Math.abs(sum - 1) < 1e-6);
      assert.ok(player.getVertexPosition(i, point).length() < 3);
    }
  }
});

test("seating sections swap whole groups without exceeding the 3D crowd limit", () => {
  const scene = new T.Scene();
  const section = (z: number, n: number) => {
    const group = seats();
    for (let i = 0; i < n; i++) {
      group.matrices.push(new T.Matrix4().makeTranslation(i % 7, 0, z));
      group.data.push(1, 0, 0.5, 0.9);
    }
    return group;
  };
  const camera = new T.PerspectiveCamera(40, 1.7, 0.1, 800);
  const update = hybridCrowd(scene, section(-50, 25), [section(-15, 300), section(-25, 300)], new T.Texture(), "blue", "green", presets.medium);
  const draw = () => {
    camera.updateMatrixWorld();
    const n = update(3, 0, 1, camera, 720);
    assert.equal(scene.children.filter((o) => o.visible).length, 3);
    return n;
  };
  assert.equal(draw(), 300);
  camera.position.z = 250;
  assert.equal(draw(), 0);
  camera.position.z = -45;
  assert.equal(draw(), 0);
  camera.lookAt(0, 0, 0);
  assert.equal(draw(), 300);
  const geo = spectatorGeometry();
  assert.ok(geo.attributes.normal.array.every(Number.isFinite));
  assert.ok(geo.index!.array.every((i) => i < geo.attributes.position.count));
  const empty = hybridCrowd(new T.Scene(), seats(), [], new T.Texture(), "blue", "green", presets.low);
  assert.equal(empty(0, -1, Infinity, camera, 720), 0);
});

test("daylight and floodlight maps supply distinct finite linear HDR radiance", () => {
  const radiance = (dark: number) => {
    const map = skyMap(dark, false, new T.Vector3(0, 1, 0));
    assert.equal(map.mapping, T.EquirectangularReflectionMapping);
    assert.equal(map.colorSpace, T.LinearSRGBColorSpace);
    let peak = 0;
    for (const v of map.image.data) {
      const f = T.DataUtils.fromHalfFloat(v);
      assert.ok(Number.isFinite(f) && f >= 0);
      peak = Math.max(peak, f);
    }
    assert.ok(peak > 1);
    return peak;
  };
  assert.notEqual(radiance(1), radiance(0));
  radiance(0.4);
});

test("both stadium maps contain a complete BasisLZ mip chain", () => {
  for (const name of ["crowd", "turf"]) {
    const file = readFileSync(new URL("./maps/" + name + ".ktx2", import.meta.url));
    assert.equal(file.subarray(0, 12).toString("hex"), "ab4b5458203230bb0d0a1a0a");
    const width = file.readUInt32LE(20),
      height = file.readUInt32LE(24),
      levels = file.readUInt32LE(40);
    assert.equal(levels, 1 + Math.floor(Math.log2(Math.max(width, height))));
    assert.equal(file.readUInt32LE(44), 1);
    for (let i = 0; i < levels; i++) {
      const start = file.readBigUInt64LE(80 + 24 * i),
        length = file.readBigUInt64LE(88 + 24 * i);
      assert.ok(start > 0n && length > 0n && start + length <= BigInt(file.length));
    }
  }
});
