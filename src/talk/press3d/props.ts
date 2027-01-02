import * as T from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { randomStream, texture } from "../../screens/career/live/three/surfaces";

// What people hold or have on the table: laptops, pads, phones, microphones,
// cameras, bottles and glasses. Everything solid shares one material, with its
// colour and its roughness in the vertices.

type Place = [x: number, y: number, z: number];
type Turn = [x: number, y: number, z: number];

/** Collects simple shapes into one. */
export class Parts {
  private readonly all: T.BufferGeometry[] = [];
  add(geometry: T.BufferGeometry, colour: T.ColorRepresentation, [x, y, z]: Place = [0, 0, 0], turn: Turn = [0, 0, 0], rough = 0.5) {
    const g = geometry.index ? geometry.toNonIndexed() : geometry,
      c = new T.Color(colour);
    g.applyMatrix4(new T.Matrix4().makeRotationFromEuler(new T.Euler(...turn, "YXZ")).setPosition(x, y, z));
    const n = g.attributes.position.count,
      tint = new Float32Array(n * 4);
    for (let i = 0; i < n; i++) tint.set([c.r, c.g, c.b, rough], i * 4);
    for (const name of Object.keys(g.attributes)) if (!["position", "normal"].includes(name)) g.deleteAttribute(name);
    g.setAttribute("tint", new T.BufferAttribute(tint, 4));
    this.all.push(g);
    return this;
  }
  box(size: Place, colour: T.ColorRepresentation, at?: Place, turn?: Turn, rough?: number, round = 0.15) {
    const r = Math.min(...size) * round;
    return this.add(r > 0.0004 ? new RoundedBoxGeometry(...size, 2, r) : new T.BoxGeometry(...size), colour, at, turn, rough);
  }
  /** A round bar along y. */
  rod(top: number, bottom: number, length: number, colour: T.ColorRepresentation, at?: Place, turn?: Turn, rough?: number, sides = 16) {
    return this.add(new T.CylinderGeometry(top, bottom, length, sides), colour, at, turn, rough);
  }
  turned(outline: [number, number][], colour: T.ColorRepresentation, at?: Place, turn?: Turn, rough?: number, sides = 24) {
    return this.add(new T.LatheGeometry(outline.map(([x, y]) => new T.Vector2(x, y)), sides), colour, at, turn, rough);
  }
  /** A cable through these points. */
  cable(points: Place[], radius: number, colour: T.ColorRepresentation) {
    const line = new T.CatmullRomCurve3(points.map((p) => new T.Vector3(...p)));
    return this.add(new T.TubeGeometry(line, points.length * 8, radius, 6), colour, undefined, undefined, 0.7);
  }
  /** Takes over all of `other`, turned by `yaw` and moved to a place. */
  merge(other: Parts, [x, y, z]: Place, yaw = 0) {
    const place = new T.Matrix4().makeRotationY(yaw).setPosition(x, y, z);
    for (const g of other.all.splice(0)) this.all.push(g.applyMatrix4(place));
    return this;
  }
  /** Takes over what another one of these has made. */
  take(made: T.BufferGeometry, [x, y, z]: Place, turn: Turn = [0, 0, 0]) {
    this.all.push(made.applyMatrix4(new T.Matrix4().makeRotationFromEuler(new T.Euler(...turn, "YXZ")).setPosition(x, y, z)));
    return this;
  }
  geometry() {
    const merged = mergeGeometries(this.all);
    this.all.forEach((g) => g.dispose());
    this.all.length = 0;
    return merged;
  }
}

/** The one material of all solid things. */
export function solid() {
  const material = new T.MeshStandardMaterial({ metalness: 0 });
  material.onBeforeCompile = (shader) => {
    shader.vertexShader =
      "attribute vec4 tint; varying vec4 vTint;\n" + shader.vertexShader.replace("#include <begin_vertex>", "#include <begin_vertex>\nvTint=tint;");
    shader.fragmentShader =
      "varying vec4 vTint;\n" +
      shader.fragmentShader
        .replace("#include <color_fragment>", "#include <color_fragment>\ndiffuseColor.rgb=vTint.rgb;")
        .replace("#include <roughnessmap_fragment>", "float roughnessFactor=vTint.a;");
  };
  material.customProgramCacheKey = () => "press-props";
  return material;
}

const lid = 0.32,
  deep = 0.222;
/** How far a laptop's screen leans back from upright. */
const open = 0.33;
/** A laptop around the middle of its base. Whoever uses it sits at -z and looks to +z. */
export function laptop(colour: string) {
  const p = new Parts();
  p.box([lid, 0.014, deep], colour, [0, 0.007, 0], undefined, 0.38, 0.3);
  p.box([lid - 0.05, 0.002, 0.1], 0x1b1c1e, [0, 0.0145, 0.03], undefined, 0.6, 0);
  p.box([0.1, 0.0015, 0.062], colour, [0, 0.0147, -0.066], undefined, 0.3, 0);
  for (let row = 0; row < 5; row++)
    for (let k = 0; k < 13; k++) p.box([0.0165, 0.0026, 0.0155], 0x2b2d30, [(k - 6) * 0.0202, 0.0165, 0.07 - row * 0.0192], undefined, 0.55, 0);
  const [s, c] = [Math.sin(open), Math.cos(open)];
  const at = (up: number, out: number): Place => [0, 0.014 + up * c - out * s, deep / 2 + up * s + out * c];
  p.box([lid, 0.216, 0.0065], colour, at(0.108, 0), [open, 0, 0], 0.38, 0.3);
  p.box([lid - 0.006, 0.208, 0.001], 0x08090a, at(0.108, -0.0036), [open, 0, 0], 0.3, 0);
  // A plain round badge, of no maker
  p.rod(0.014, 0.014, 0.001, 0xe9ecee, at(0.112, 0.0036), [Math.PI / 2 + open, 0, 0], 0.25);
  const screen = new T.PlaneGeometry(lid - 0.022, 0.19).rotateY(Math.PI);
  screen.applyMatrix4(new T.Matrix4().makeRotationX(open).setPosition(...at(0.109, -0.0045)));
  return { solid: p.geometry(), screen };
}

/** Words on a screen: an article under way. Nobody can read it, and nobody has to. */
export function article(seed: number, tint: string) {
  const random = randomStream(seed);
  return texture(256, 168, (g) => {
    g.fillStyle = "#f4f5f3";
    g.fillRect(0, 0, 256, 168);
    g.fillStyle = "#d8dcde";
    g.fillRect(0, 0, 256, 13);
    g.fillStyle = tint;
    g.fillRect(0, 13, 46, 155);
    g.fillStyle = "#2b2f33";
    g.fillRect(66, 26, 120 + 40 * random(), 9);
    for (let i = 0; i < 13; i++) {
      g.fillStyle = "#8b9196";
      if (i % 5 !== 4) g.fillRect(66, 46 + i * 9, (i % 5 === 3 ? 60 : 130) + 36 * random(), 3);
    }
  });
}

/** A reporter's pad, the long side to the front. */
export function pad(colour: string) {
  const p = new Parts();
  p.box([0.128, 0.007, 0.2], colour, [0, 0.0035, 0], undefined, 0.7, 0);
  p.box([0.124, 0.004, 0.194], 0xf3f0e6, [0, 0.0085, -0.001], undefined, 0.9, 0);
  for (let i = 0; i < 12; i++) p.add(new T.TorusGeometry(0.0055, 0.0008, 5, 10), 0x55595c, [(i - 5.5) * 0.0098, 0.0085, 0.098], [0, Math.PI / 2, 0], 0.35);
  const random = randomStream(colour.length * 7919);
  for (let i = 0; i < 9; i++) p.box([0.05 + 0.05 * random(), 0.0004, 0.0013], 0x35405e, [-0.012 + 0.008 * random(), 0.0107, 0.07 - i * 0.0135], undefined, 0.9, 0);
  return p.geometry();
}

/** `side` is -1 for the right hand. In the space of a hand bone: the fingers hang down and the thumb is ahead. */
export function pen(side: number, colour: string) {
  const p = new Parts();
  p.rod(0.0042, 0.0042, 0.132, colour, [0, 0.008, 0], undefined, 0.35, 10);
  p.rod(0.0042, 0.0008, 0.014, 0x8f9498, [0, -0.065, 0], undefined, 0.3, 10);
  const g = p.geometry();
  g.applyMatrix4(new T.Matrix4().makeRotationFromEuler(new T.Euler(0.95, 0, side * -0.42, "ZXY")).setPosition(-side * 0.046, -0.112, 0.04));
  return g;
}

/** A phone that records, held out in front. */
export function phone(side: number) {
  const p = new Parts();
  p.box([0.0085, 0.148, 0.071], 0x17181b, [0, 0, 0], undefined, 0.3, 0.3);
  p.box([0.001, 0.14, 0.064], 0x0a0d12, [-side * 0.0045, 0, 0], undefined, 0.12, 0);
  p.rod(0.0045, 0.0045, 0.001, 0xd63a2e, [-side * 0.0052, -0.045, 0], [0, 0, Math.PI / 2], 0.4, 12);
  const g = p.geometry();
  g.translate(-side * 0.041, -0.128, 0.018);
  return g;
}

/** A radio microphone that goes round the room, in a fist: its head is on the side of the thumb. */
export function handheld(side: number, colour: T.ColorRepresentation = 0x17181a) {
  const p = new Parts();
  p.rod(0.0165, 0.0125, 0.17, 0x1d1e21, [0, 0, 0], [Math.PI / 2, 0, 0], 0.45);
  p.turned(
    [
      [0.0165, 0],
      [0.0235, 0.012],
      [0.0255, 0.028],
      [0.0215, 0.047],
      [0.011, 0.058],
      [0, 0.061],
    ],
    0x3b3e42,
    [0, 0, 0.083],
    [Math.PI / 2, 0, 0],
    0.5,
  );
  p.rod(0.0262, 0.0262, 0.006, 0xaeb2b5, [0, 0, 0.11], [Math.PI / 2, 0, 0], 0.3);
  p.rod(0.0169, 0.0169, 0.012, colour, [0, 0, 0.066], [Math.PI / 2, 0, 0], 0.5);
  const g = p.geometry();
  g.rotateX(0.12).translate(-side * 0.04, -0.088, 0.02);
  return g;
}

/** A camera at the eye. In the space of the head, with its lens to the front. */
export function stills(white: boolean) {
  const p = new Parts(),
    barrel = white ? 0xdcdbd4 : 0x1b1c1e;
  const [y, z] = [0.032, 0.178];
  p.box([0.142, 0.084, 0.052], 0x1a1b1d, [0, y - 0.008, z], undefined, 0.6, 0.25);
  p.box([0.062, 0.034, 0.05], 0x1a1b1d, [0, y + 0.05, z], undefined, 0.6, 0.3);
  p.box([0.034, 0.1, 0.062], 0x151617, [-0.062, y - 0.02, z + 0.012], undefined, 0.75, 0.35);
  p.rod(0.036, 0.036, 0.05, 0x1b1c1e, [0, y - 0.002, z + 0.048], [Math.PI / 2, 0, 0], 0.45, 28);
  p.rod(0.041, 0.037, 0.085, barrel, [0, y - 0.002, z + 0.11], [Math.PI / 2, 0, 0], 0.45, 28);
  p.rod(0.0385, 0.0385, 0.013, 0x2a2b2e, [0, y - 0.002, z + 0.09], [Math.PI / 2, 0, 0], 0.8, 28);
  p.rod(0.044, 0.042, 0.03, 0x202124, [0, y - 0.002, z + 0.165], [Math.PI / 2, 0, 0], 0.5, 28);
  p.rod(0.036, 0.036, 0.002, 0x0b1420, [0, y - 0.002, z + 0.1795], [Math.PI / 2, 0, 0], 0.05, 28);
  p.rod(0.012, 0.014, 0.03, 0x111214, [0, y + 0.045, z - 0.04], [Math.PI / 2, 0, 0], 0.8);
  // The flash on top
  p.box([0.03, 0.02, 0.03], 0x17181a, [0, y + 0.075, z], undefined, 0.6, 0.2);
  p.box([0.07, 0.04, 0.05], 0x17181a, [0, y + 0.103, z + 0.005], undefined, 0.55, 0.2);
  p.box([0.062, 0.03, 0.002], 0xe6ebef, [0, y + 0.103, z + 0.031], undefined, 0.25, 0);
  return p.geometry();
}
/** Where its flash is, in the space of the head. */
export const flashAt = new T.Vector3(0, 0.135, 0.215);

/** A television camera on its tripod, around the floor under it. The lens looks to +z at the height `up`. */
export function television(up: number) {
  const p = new Parts(),
    black = 0x1c1d20;
  const top = up - 0.16;
  p.box([0.13, 0.17, 0.3], black, [0, up, -0.02], undefined, 0.55, 0.12);
  p.box([0.1, 0.12, 0.12], 0x26272a, [0, up - 0.01, -0.22], undefined, 0.6, 0.12);
  p.box([0.135, 0.02, 0.2], 0x3a3c40, [0, up + 0.09, -0.02], undefined, 0.5, 0.3);
  p.rod(0.052, 0.058, 0.16, 0x232427, [0, up - 0.005, 0.2], [Math.PI / 2, 0, 0], 0.45, 26);
  p.box([0.16, 0.12, 0.08], 0x17181a, [0, up - 0.002, 0.31], undefined, 0.7, 0.08);
  p.box([0.13, 0.092, 0.006], 0x0a1018, [0, up - 0.002, 0.351], undefined, 0.06, 0);
  p.rod(0.012, 0.012, 0.24, 0x2a2b2e, [0.088, up + 0.06, 0.1], [Math.PI / 2, 0, 0], 0.95);
  p.rod(0.02, 0.02, 0.16, 0x3a3b3d, [0.088, up + 0.06, 0.18], [Math.PI / 2, 0, 0], 1);
  p.box([0.07, 0.05, 0.1], black, [-0.1, up + 0.05, 0.03], undefined, 0.6, 0.2);
  p.add(new T.TorusGeometry(0.05, 0.009, 8, 20, Math.PI), black, [0, up + 0.1, -0.02], [0, Math.PI / 2, 0], 0.6);
  // Head, its bar, and three legs of two tubes
  p.rod(0.055, 0.045, 0.1, 0x303236, [0, up - 0.14, -0.02], undefined, 0.5);
  p.rod(0.01, 0.01, 0.5, 0x2b2c2f, [-0.13, up - 0.22, -0.28], [1.05, 0.35, 0], 0.5);
  for (let i = 0; i < 3; i++) {
    const a = (i / 3) * Math.PI * 2 + 0.5,
      out = 0.46;
    const foot = new T.Vector3(Math.sin(a) * out, 0.02, Math.cos(a) * out - 0.02),
      head = new T.Vector3(Math.sin(a) * 0.05, top - 0.02, Math.cos(a) * 0.05 - 0.02);
    for (const e of [-1, 1]) {
      const aside = new T.Vector3(Math.cos(a) * 0.024 * e, 0, -Math.sin(a) * 0.024 * e);
      const line = new T.LineCurve3(head.clone().add(aside), foot.clone().add(aside));
      p.add(new T.TubeGeometry(line, 1, 0.0115, 8), 0x26272a, undefined, undefined, 0.45);
    }
    p.box([0.09, 0.03, 0.05], 0x17181a, [foot.x, 0.02, foot.z], [0, a, 0], 0.9, 0.3);
  }
  return p.geometry();
}
/** Its red light, when it is on the air. */
export const tally = (up: number) => new T.Vector3(0.03, up + 0.072, 0.136);

/** A microphone on a small stand on the table, with a cube in the colours of a station. Its head is at the origin of the cube. */
export function standing(p: Parts, at: Place, yaw: number, lean: number, kind: "cube" | "slim" | "foam", colour: string) {
  const [x, y, z] = at,
    way = new T.Vector3(Math.sin(yaw) * Math.cos(lean), Math.sin(lean), Math.cos(yaw) * Math.cos(lean)); // from the foot to the head
  const foot = new T.Vector3(x, y + 0.008, z);
  p.rod(0.046, 0.05, 0.016, 0x1a1b1d, [x, y + 0.008, z], undefined, 0.5, 28);
  const long = kind === "slim" ? 0.3 : 0.12,
    neck = foot.clone().add(new T.Vector3(0, kind === "slim" ? 0.02 : 0.09, 0));
  const head = neck.clone().addScaledVector(way, long);
  p.cable([foot.toArray() as Place, [foot.x, foot.y + 0.03, foot.z], neck.toArray() as Place, head.toArray() as Place], kind === "slim" ? 0.0035 : 0.006, 0x202124);
  const turn: Turn = [Math.PI / 2 - lean, yaw, 0];
  const put = (along: number): Place => head.clone().addScaledVector(way, along).toArray() as Place;
  if (kind === "slim") {
    p.rod(0.0065, 0.0065, 0.07, 0x1b1c1e, put(0.03), turn, 0.5);
    p.rod(0.0105, 0.0105, 0.045, 0x141516, put(0.07), turn, 1);
    return;
  }
  p.rod(0.0125, 0.0105, 0.14, 0x1b1c1e, put(0.02), turn, 0.45);
  if (kind === "cube") p.box([0.058, 0.05, 0.058], colour, put(0.062), turn, 0.45, 0.12);
  p.add(new T.SphereGeometry(kind === "foam" ? 0.03 : 0.0245, 18, 14).scale(1, kind === "foam" ? 1.35 : 1.1, 1), kind === "foam" ? colour : 0x45484c, put(0.115), turn, kind === "foam" ? 1 : 0.5);
}

/** A phone or a small recorder that somebody has left in front of the manager. */
export function recorder(p: Parts, at: Place, yaw: number, kind: "phone" | "recorder", colour: string) {
  if (kind === "phone") {
    p.box([0.072, 0.009, 0.15], colour, [at[0], at[1] + 0.0045, at[2]], [0, yaw, 0], 0.35, 0.3);
    p.box([0.066, 0.001, 0.142], 0x0a0d12, [at[0], at[1] + 0.0092, at[2]], [0, yaw, 0], 0.1, 0);
  } else {
    p.box([0.04, 0.02, 0.118], colour, [at[0], at[1] + 0.01, at[2]], [0, yaw, 0], 0.4, 0.25);
    p.box([0.028, 0.001, 0.04], 0x9fb3a4, [at[0], at[1] + 0.0203, at[2]], [0, yaw, 0], 0.2, 0);
  }
}

/** A bottle of water. The label is a mesh of its own, because it says something. */
export function bottle(p: Parts, at: Place, drink: T.ColorRepresentation, cap: T.ColorRepresentation) {
  p.turned(
    [
      [0, 0.001],
      [0.029, 0.001],
      [0.0325, 0.008],
      [0.0325, 0.05],
      [0.031, 0.055],
      [0.0325, 0.06],
      [0.0325, 0.145],
      [0.029, 0.165],
      [0.015, 0.19],
      [0.0125, 0.2],
      [0.0125, 0.212],
    ],
    drink,
    at,
    undefined,
    0.12,
    28,
  );
  p.rod(0.0145, 0.0145, 0.018, cap, [at[0], at[1] + 0.219, at[2]], undefined, 0.45, 20);
}
export function glass(p: Parts, at: Place) {
  p.turned(
    [
      [0, 0.004],
      [0.027, 0.002],
      [0.033, 0.1],
      [0.0315, 0.1],
      [0.0285, 0.07],
      [0, 0.07],
    ],
    0xb9c4c9,
    at,
    undefined,
    0.06,
    28,
  );
}
