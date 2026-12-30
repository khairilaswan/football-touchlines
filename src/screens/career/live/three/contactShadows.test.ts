import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import { skeleton } from "./athlete";
import { contactShadows } from "./contactShadows";
import { soleHeight } from "./gait";
import { broadcastLens } from "./lens";
import { presets } from "./quality";

function player() {
  const mesh = new T.SkinnedMesh();
  const rig = skeleton();
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  rig.bones[0].position.set(10, 0.967, 12);
  return mesh;
}

function ground(players: T.SkinnedMesh[], balls: T.Object3D[], mapped = true, sideline: T.SkinnedMesh[] = []) {
  const scene = new T.Scene();
  const places: [number, number, number][] = [[-20, 30, -20], [120, 30, -20], [-20, 30, 80], [120, 30, 80]];
  const light = { sun: 0.5, lamps: 0.5, direction: new T.Vector3(1, 1, 0), places, air: 0.5 };
  const draw = contactShadows(scene, players, sideline, balls, light, mapped);
  assert.equal(scene.children.length, 1);
  const geometry = (scene.children[0] as T.Mesh<T.InstancedBufferGeometry>).geometry;
  const a = geometry.getAttribute("startShade"), b = geometry.getAttribute("endShade");
  return () => {
    draw();
    assert.ok(geometry.instanceCount <= a.count && a.count === b.count);
    return Array.from({ length: geometry.instanceCount }, (_, i) => ({
      x: a.getX(i), z: a.getY(i), radius: a.getZ(i), start: a.getW(i),
      endX: b.getX(i), endZ: b.getY(i), end: b.getW(i),
    }));
  };
}

test("heel and toe trade contact through push-off, landing and a raised foot", () => {
  const mesh = player();
  const ankle = mesh.skeleton.bones[5];
  const draw = ground([mesh], []);
  const rest = ankle.position.y;
  function roll(angle: number, lift = 0) {
    ankle.rotation.x = angle;
    ankle.position.y = rest + soleHeight(angle) - soleHeight(0) + lift;
    return draw().find((s) => s.x < 10);
  }
  const flat = roll(0)!, push = roll(0.8)!, heel = roll(-0.8)!;
  assert.equal(push.end, flat.end);
  assert.equal(heel.start, flat.start);
  assert.ok(push.start < flat.start / 2 && heel.end < flat.end / 2);
  assert.ok(roll(0, 0.11)!.start < flat.start);
  assert.equal(roll(0, 0.24), undefined);
  assert.deepEqual(roll(0), flat);
  mesh.rotation.y = Math.PI / 2;
  const rotated = draw().find((s) => s.start === flat.start)!;
  assert.ok(Math.abs(rotated.endX - rotated.x - 0.195) < 0.0001);
});

test("a landing keeper shades low limbs, a jump softens the torso and hidden actors leave no shadow", () => {
  const mesh = player();
  const draw = ground([mesh], []);
  const root = mesh.skeleton.bones[0];
  const standing = draw();
  assert.equal(standing.length, 3);
  root.position.y += 0.7;
  const jump = draw();
  assert.equal(jump.length, 1);
  assert.ok(jump[0].start < standing[0].start && jump[0].radius > standing[0].radius);
  root.position.y = 0.11;
  root.rotation.x = Math.PI / 2;
  const fallen = draw();
  assert.equal(fallen.length, 8);
  assert.ok(fallen[0].endZ - fallen[0].z > 0.65);
  for (const bone of [5, 11, 8, 14]) {
    const { x, z } = mesh.skeleton.bones[bone].getWorldPosition(new T.Vector3());
    assert.ok(fallen.some((s) => Math.hypot(s.endX - x, s.endZ - z) < 0.001 && s.end > 0));
  }
  mesh.visible = false;
  assert.deepEqual(draw(), []);
});

test("the ball's core fades faster than its penumbra, including during a two-ball restart", () => {
  const main = new T.Group(), other = new T.Mesh();
  const draw = ground([], [main, other]);
  other.visible = false;
  main.position.set(35, 0.119, 22);
  const [wide, core] = draw();
  assert.ok(core.start > wide.start && core.radius < wide.radius);
  for (const gap of [0.05, 0.25, 0.8]) {
    main.position.y = 0.119 + gap;
    const [soft, centre] = draw();
    assert.ok(soft.radius > wide.radius && soft.start < wide.start);
    assert.ok(centre.start / core.start < soft.start / wide.start);
  }
  other.visible = true;
  other.scale.setScalar(2);
  other.position.set(4, 0.238, 11);
  assert.equal(draw().length, 4);
  main.visible = false;
  const [loose, contact] = draw();
  assert.deepEqual([loose.x, loose.z, contact.start, contact.radius], [4, 11, core.start, 2 * core.radius]);
  other.visible = false;
  assert.deepEqual(draw(), []);
});

test("Low fits a full landing, sideline, sun and all four lamp projections into one draw at dusk", () => {
  const keeper = player(), official = player(), sub = player();
  const root = keeper.skeleton.bones[0];
  root.position.y = 0.11;
  root.rotation.x = Math.PI / 2;
  official.castShadow = true;
  const ball = new T.Group();
  ball.position.set(50, 0.8, 32);
  const draw = ground([keeper], [ball], false, [official, sub]);
  const all = draw();
  assert.equal(all.length, 8 + 5 + 3 + 1 + 2 + 5);
  assert.ok(all.some((s) => Math.abs(s.x - 49.2) < 0.001 && s.z === 32));
  ball.visible = keeper.visible = sub.visible = false;
  assert.equal(draw().length, 3);
});

test("match occlusion retains two half-resolution passes and the per-tier depth sample limits", () => {
  for (const [q, taps] of [[presets.low, 0], [presets.medium, 8], [presets.high, 12], [presets.ultra, 16]] as const) {
    const half: T.WebGLRenderTarget[] = [];
    const samples: number[] = [];
    const renderer = {
      capabilities: { maxSamples: 4 },
      extensions: { has: () => true },
      domElement: { width: 1001, height: 601 },
      getContext: () => ({ getInternalformatParameter: () => [4] }),
      setRenderTarget(t: T.WebGLRenderTarget | null) {
        if (t?.width === 501 && t.height === 301) half.push(t);
      },
      render(o: T.Mesh<T.BufferGeometry, T.ShaderMaterial>) {
        const d = o.material?.defines;
        if (d?.SAMPLES && d.MATCH_AO) samples.push(d.SAMPLES);
      },
    } as unknown as T.WebGLRenderer;
    const lens = broadcastLens(renderer, new T.PerspectiveCamera(), q, { film: true, night: false, weather: "clear" });
    lens.render(new T.Scene(), "broadcast", 35, -1);
    lens.dispose();
    assert.deepEqual(samples, taps ? [taps] : []);
    assert.equal(half.length, taps ? 2 : 0);
  }
});
