import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as T from "three";
import { HAIR_GROUPS } from "../../../../components/looks";
import { parseAthlete, PART, type AthleteMeta } from "./athleteModel";
import { grassBlades } from "./blades";
import { daylight } from "./daylight";
import { hairFur, scalpGeometry } from "./hairFur";
import { edges, noEdges, rooted } from "./hairline";
import { hairdo } from "./hairStyles";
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

test("every hairstyle in the game has hair of its own, and a shaved head has none", () => {
  const styles = HAIR_GROUPS.flatMap(([, names]) => names),
    drawn = new Map<string, string>();
  assert.equal(new Set(styles).size, styles.length);
  for (const hair_style of styles) {
    const own = hairdo({ hair_style });
    if (/^(clean bald|shaved)$/i.test(hair_style)) {
      assert.equal(own, null, hair_style);
      continue;
    }
    const { clip, locks } = own!;
    for (const length of [clip.top, clip.side, clip.nape]) assert.ok(length >= 0 && length <= 0.03, `${hair_style}: ${length}`);
    assert.ok(clip.lie >= 0 && clip.lie <= 1 && clip.clump >= 0 && clip.clump <= 1);
    if (locks) for (const length of locks.length) assert.ok(length >= 0 && length <= 0.6, `${hair_style}: ${length}`);
    const same = drawn.get(JSON.stringify(own));
    assert.equal(same, undefined, `${hair_style} is ${same}`);
    drawn.set(JSON.stringify(own), hair_style);
  }
  // Names from old saves and databases, and names that nobody knows
  for (const hair_style of ["Long locs", "Short afro", "Side part", "Curly", "Something new"]) assert.ok(hairdo({ hair_style }), hair_style);
  assert.ok(hairdo({ hair_style: "Quiff", hair_length: "very_long" })!.locks!.length[0] > hairdo({ hair_style: "Quiff" })!.locks!.length[0]);
  assert.equal(hairdo({ hair_style: "Quiff", baldness: 90 }), null);
});

test("hair covers the crown, and leaves the face, the ears and a bald spot free", () => {
  const at = (x: number, y: number, z: number, line = noEdges()) => rooted(new T.Vector3(x, y, z), line);
  assert.equal(at(0, 0.8, 0), 1);
  assert.equal(at(0, 0.7, 0.13), 0);
  assert.equal(at(0.075, 0.668, 0.045), 0);
  assert.ok(at(0, 0.784, 0, edges({ baldness: 80 }, 0)) < 0.01);
  assert.ok(at(0, 0.738, 0.11, edges({}, 1)) < at(0, 0.738, 0.11, edges({}, -1)));
});

test("strands grow on the scalp alone, more layers on Ultra and none far away", () => {
  const { geometry } = parseAthlete(meta, bin);
  const body = geometry(-1, 1);
  const scalp = scalpGeometry(body.attributes as never, body.morphAttributes.position as never, body.index!.array, 14);
  assert.equal(scalp.instanceCount, 14);
  const { position, layer } = scalp.attributes;
  assert.ok(Math.abs(layer.getX(0) - 1 / 14) < 1e-6 && layer.getX(13) === 1);
  assert.ok(position.count > 200 && position.count < 6000);
  assert.ok(scalp.index!.array.every((i) => i < position.count));
  assert.equal(scalp.morphAttributes.position!.length, body.morphAttributes.position!.length);
  for (let i = 0; i < position.count; i++) assert.ok(position.getY(i) > 0.55);
  const [high, ultra] = [hairFur(presets.high), hairFur(presets.ultra)];
  for (const level of [-1, 0]) assert.ok(ultra.layers(level) > high.layers(level) && high.layers(level) > 0);
  for (const level of [1, 2, 3]) assert.equal(ultra.layers(level), 0);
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
