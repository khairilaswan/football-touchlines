import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { HAIR_STYLES } from "../../../../components/Face";
import { parseAthlete, PART, type AthleteMeta } from "./athleteModel";
import { grassBlades } from "./blades";
import { daylight } from "./daylight";
import { furCut, hairFur, scalpGeometry } from "./hairFur";
import { identity } from "./identity";
import { lights, NEAR_SHADOWS, type Sunlight } from "./lighting";
import { turfMaterial } from "./pitch";
import { presets, type Quality } from "./quality";
import { daySky } from "./sky";
import { softSun } from "./sunShadow";
import { hybridCrowd } from "./supporters";

const dir = new URL("./maps/athlete/", import.meta.url);
const meta = JSON.parse(readFileSync(new URL("athlete.json", dir), "utf8")) as AthleteMeta;
const file = readFileSync(new URL("athlete.bin", dir));
const bin = file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength);
const renderer = { capabilities: { maxTextureSize: 16384 }, extensions: { has: () => true } } as unknown as T.WebGLRenderer;

/** What a material makes of the shader that three.js hands it. */
function shaderOf(material: T.Material, kind: keyof typeof T.ShaderLib = "physical") {
  const { vertexShader, fragmentShader } = T.ShaderLib[kind];
  const shader = { uniforms: {}, vertexShader, fragmentShader, defines: {} };
  material.onBeforeCompile(shader as never, renderer);
  return shader as { uniforms: Record<string, T.IUniform>; vertexShader: string; fragmentShader: string };
}
const looks = (hair_style: string, seed = 3) => identity(seed, undefined, { hair_style, hair_colour: "Black", build: "Athletic" } as never, meta);

test("every hairstyle in the game is cut from strands or keeps its own model", () => {
  const strands: string[] = [];
  for (const style of HAIR_STYLES)
    for (let seed = 1; seed < 12; seed++) {
      const cut = furCut(looks(style, seed));
      if (!cut) continue;
      strands.push(style);
      for (const length of [cut.top, cut.side, cut.nape]) assert.ok(length >= 0.0025 && length <= 0.03, `${style}: ${length}`);
      assert.ok(cut.side <= cut.top && cut.nape <= cut.top);
      assert.ok(cut.lie >= 0 && cut.lie <= 1 && cut.clump >= 0 && cut.clump <= 1);
    }
  for (const style of ["Short crop", "Buzz cut", "Crew cut", "Quiff", "Fade"]) assert.ok(strands.includes(style), style);
  for (const style of ["Clean bald", "Shaved", "Cornrows", "Locs", "Braids"]) assert.ok(!strands.includes(style), style);
  const buzz = furCut(looks("Buzz cut"))!,
    quiff = furCut(looks("Quiff"))!;
  assert.ok(buzz.top < quiff.top / 4 && quiff.forward < 0);
});

test("strands grow on the scalp alone, more layers on Ultra and none far away", () => {
  const { geometry } = parseAthlete(meta, bin);
  const body = geometry(-1, 1);
  const scalp = scalpGeometry(body.attributes as never, body.morphAttributes.position as never, body.index!.array, 14);
  assert.equal(scalp.instanceCount, 14);
  const { position, detail, layer } = scalp.attributes;
  assert.ok(Math.abs(layer.getX(0) - 1 / 14) < 1e-6 && layer.getX(13) === 1);
  assert.ok(position.count > 200 && position.count < 6000);
  assert.ok(scalp.index!.array.every((i) => i < position.count));
  assert.equal(scalp.morphAttributes.position!.length, body.morphAttributes.position!.length);
  for (let i = 0; i < position.count; i++) assert.ok(position.getY(i) > 0.55 && detail.getW(i) >= 0);
  const [high, ultra] = [hairFur(presets.high), hairFur(presets.ultra)];
  for (const level of [-1, 0]) assert.ok(ultra.layers(level) > high.layers(level) && high.layers(level) > 0);
  for (const level of [1, 2, 3]) assert.equal(ultra.layers(level), 0);
  assert.equal(ultra.dress(looks("Clean bald")), false);
  assert.equal(ultra.dress(looks("Fade")), true);
});

test("skin under the collar moves with the shirt, and the face moves by itself", () => {
  const { attributes } = parseAthlete(meta, bin).geometry(-1, 1);
  const { position: p, part, skinIndex: bones, skinWeight: weights, detail } = attributes;
  const mix = (i: number) => {
    const sum = new Map<number, number>();
    for (let k = 0; k < 4; k++) sum.set(bones.getComponent(i, k), (sum.get(bones.getComponent(i, k)) ?? 0) + weights.getComponent(i, k));
    return sum;
  };
  const shirt: number[] = [];
  for (let i = 0; i < p.count; i++) if (part.getX(i) === PART.shirt && p.getY(i) > 0.45 && detail.getY(i) < 0.5) shirt.push(i);
  let under = 0;
  for (let i = 0; i < p.count; i++) {
    const total = [...mix(i).values()].reduce((a, b) => a + b, 0);
    assert.ok(Math.abs(total - 1) < 0.01, `weights of ${i} add up to ${total}`);
    if (part.getX(i) !== PART.skin || Math.abs(p.getX(i)) > 0.11 || p.getY(i) < 0.52 || p.getY(i) > 0.55) continue;
    let best = -1,
      least = 0.03;
    for (const k of shirt) {
      const d = Math.hypot(p.getX(i) - p.getX(k), p.getY(i) - p.getY(k), p.getZ(i) - p.getZ(k));
      if (d < least) [best, least] = [k, d];
    }
    if (best < 0) continue;
    under++;
    const [skin, cloth] = [mix(i), mix(best)];
    for (const [bone, weight] of cloth) assert.ok(Math.abs((skin.get(bone) ?? 0) - weight) < 0.03);
  }
  assert.ok(under > 30, `${under} points under the collar`);
});

test("the sun gets soft shadows once, and three.js still has the lines they replace", () => {
  const before = T.ShaderChunk.lights_fragment_begin;
  assert.ok(/getShadow\( directionalShadowMap\[ i \]/.test(before));
  const [far, near] = [new T.DirectionalLight(0xffffff, 5), new T.DirectionalLight(0xffffff, 5)];
  for (let k = 0; k < 3; k++) softSun(far, near, 0.0075);
  const { lights_fragment_begin: begin, shadowmap_pars_fragment: pars } = T.ShaderChunk;
  assert.equal(begin.split("sunThrough(directionalShadowMap[1]").length, 2);
  assert.equal(pars.split("float sunThrough(").length, 2);
  // The fine map gives no light of its own, and a wider sun blurs more.
  assert.equal(near.intensity, 0);
  assert.equal(far.intensity, 5);
  const crisp = far.shadow.radius;
  softSun(far, near, 0.11);
  assert.ok(crisp < 0 && far.shadow.radius < crisp && near.shadow.radius < -32);
});

test("sunlight falls on fans on a clear day, and Low gets a softer sun", () => {
  const lit = (quality: Quality, weather = "clear") => {
    const scene = new T.Scene();
    const day = daylight({ visuals: { date: "2026-09-19", kickoff: 900, place: { nation: "ENG", latitude: 51.5, longitude: -0.12 } } }, weather);
    const light = lights(scene, 105, 68, day, weather, presets[quality], renderer);
    light(930, 40, 30, { x: 40, z: 30, half: 8 });
    const suns = scene.children.filter((o): o is T.DirectionalLight => o instanceof T.DirectionalLight);
    return { scene, suns, sun: Math.max(...suns.map((l) => l.intensity)), sunlight: scene.userData.sunlight as Sunlight };
  };
  const ultra = lit("ultra"),
    low = lit("low");
  assert.ok(low.sun < ultra.sun * 0.75 && low.sun > 2);
  assert.ok(lit("ultra", "overcast").sun < ultra.sun / 3);
  assert.equal(ultra.scene.children.filter((o) => o.name === "day sky").length, 1);
  assert.equal(low.scene.children.filter((o) => o.name === "day sky").length, 0);
  // Without a shadow map nobody knows who sits in the sun.
  assert.equal(ultra.sunlight.sunWay.value.w, 0);
  const fine = ultra.suns.filter((l) => l.castShadow).map((l) => l.shadow.camera.right);
  assert.deepEqual(fine.sort((a, b) => a - b), [NEAR_SHADOWS, 106]);
  // The fine map follows the view in whole pixels, so shadows do not crawl.
  const near = ultra.suns.find((l) => l.shadow.camera.right === NEAR_SHADOWS && l.castShadow)!;
  const pixel = (2 * NEAR_SHADOWS) / near.shadow.mapSize.x;
  assert.ok(Math.abs(near.target.position.x / pixel - Math.round(near.target.position.x / pixel)) < 1e-6);
});

test("the day sky has more detail on better settings and moves with the clock", () => {
  const octaves = [0, 1, 2, 3].map((detail) => (daySky(false, detail).material as T.ShaderMaterial).defines.OCTAVES);
  assert.deepEqual(octaves, [...octaves].sort((a, b) => a - b));
  const sky = daySky(true, 3),
    uniforms = (sky.material as T.ShaderMaterial).uniforms;
  assert.equal(uniforms.cover.value, 1);
  sky.show(900, new T.Vector3(0, 0.6, -0.8));
  const drift = uniforms.drift.value;
  sky.show(901, new T.Vector3(0, 0.6, -0.8));
  assert.ok(uniforms.drift.value > drift && uniforms.drift.value - drift < 0.02);
  assert.equal(uniforms.sun.value.z, -0.8);
});

test("a match looks down between the blades of grass, and the training ground stays as it was", () => {
  const blades = { value: new T.Texture() };
  const turf = (march?: number, weather = "clear", surface?: string) => shaderOf(turfMaterial(new T.Texture(), blades, new T.Texture(), 105, 68, weather, surface, march)).fragmentShader;
  const near = turf(16);
  assert.ok(near.includes("#define MARCH 16"));
  // Each part of three's shader that the grass builds on is still there.
  for (const part of ["vec3 micro=lawn(", "float pool=", "vec2 slope=", "A wet lawn", "light comes through the blades"]) assert.equal(near.split(part).length, 2, part);
  // Only natural grass has a directional response to mowing.
  const mowing = "float nap=lean*fibre";
  assert.ok(near.includes(mowing));
  assert.ok(!turf(16, "snow").includes(mowing) && !turf(16, "clear", "artificial").includes(mowing));
  assert.ok(!turf().includes("MARCH") && turf().includes("vec2 bladeUV"));
});

test("blades in a match are thin and bent, five to a tuft", () => {
  const tuft = (fine: boolean) => {
    const scene = new T.Scene();
    grassBlades(scene, turfMaterial(new T.Texture(), { value: new T.Texture() }, new T.Texture(), 105, 68, "clear", undefined, 16), 105, 68, 100, false, fine);
    return scene.children[0] as T.Mesh<T.InstancedBufferGeometry, T.Material>;
  };
  const p = tuft(true).geometry.attributes.position;
  assert.equal(p.count, 45);
  for (let i = 0; i < p.count; i++) assert.ok(p.getY(i) >= 0 && p.getY(i) <= 1 && Math.hypot(p.getX(i), p.getZ(i)) < 0.06);
  assert.equal(tuft(false).geometry.attributes.position.count, 12);
  assert.ok(shaderOf(tuft(true).material).fragmentShader.startsWith("#define BLADE"));
});

test("near and far fans take the sun, and each wears something of their own", () => {
  const scene = new T.Scene();
  scene.userData.sunlight = { sunMap: { value: null }, sunMatrix: { value: new T.Matrix4() }, sunWay: { value: new T.Vector4(0, 1, 0, 0) } } satisfies Sunlight;
  const group = {
    matrices: Array.from({ length: 40 }, (_, i) => new T.Matrix4().setPosition(i % 8, 1, Math.floor(i / 8))),
    data: Array.from({ length: 40 }, (_, i) => [i % 24, i % 2, (i * 0.37) % 1, 0.84]).flat(),
  };
  hybridCrowd(scene, group, [group], new T.Texture(), "blue", "green", presets.ultra);
  const flat: T.Material[] = [];
  scene.traverse((o) => {
    if (o instanceof T.Mesh && o.material instanceof T.MeshBasicMaterial) flat.push(o.material);
  });
  assert.ok(flat.length > 0);
  for (const material of new Set(flat)) {
    const { uniforms, vertexShader, fragmentShader } = shaderOf(material, "basic");
    assert.ok(uniforms.sunMap && uniforms.sunWay);
    assert.equal(vertexShader.split("sunSeat(modelMatrix").length, 2);
    assert.ok(uniforms.joints.value instanceof T.DataTexture);
    assert.ok(fragmentShader.includes("sunOn(dye)") && fragmentShader.includes("own(seed,team)"));
  }
});
