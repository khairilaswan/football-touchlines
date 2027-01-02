import * as T from "three";
import { Parts, solid } from "../../talk/press3d/props";
import { gear } from "./moves";
import type { Fixture } from "./plan";

// The machines and the weights. Each stands around its own origin and faces
// +z, like whoever uses it. What moves is a shape of its own.

type Place = [x: number, y: number, z: number];
const { PI, sin, cos } = Math;
const black = 0x17191c,
  iron = 0x26292d,
  chrome = 0xc4c8ca,
  pad = 0x1d1f22;
/** Rougher than this is no bare metal, see `metals`. */
const shiny = 0.3;

/** What all machines are made of. Parts with little roughness are bare metal. */
export function metals() {
  const material = solid(),
    inner = material.onBeforeCompile;
  material.onBeforeCompile = (shader, gl) => {
    inner.call(material, shader, gl);
    shader.fragmentShader = shader.fragmentShader.replace("#include <metalnessmap_fragment>", `float metalnessFactor=step(vTint.a,${shiny.toFixed(2)});`);
  };
  material.customProgramCacheKey = () => "gym-metals";
  return material;
}

/** A straight tube between two points. */
function tube(p: Parts, a: Place, b: Place, r: number, colour: T.ColorRepresentation, rough = 0.45) {
  const way = new T.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]),
    long = way.length(),
    shape = new T.CylinderGeometry(r, r, long, 14);
  shape.applyQuaternion(new T.Quaternion().setFromUnitVectors(new T.Vector3(0, 1, 0), way.normalize()));
  return p.add(shape, colour, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2], undefined, rough);
}
/** A square post between two heights. */
const post = (p: Parts, x: number, z: number, low: number, high: number, colour: T.ColorRepresentation, wide = 0.07) => p.box([wide, high - low, wide], colour, [x, (low + high) / 2, z], undefined, 0.5, 0.08);

/** A disc of iron with a rubber rim. It lies across x. */
function plate(p: Parts, x: number, r: number, thick: number, colour: T.ColorRepresentation) {
  const half = thick / 2;
  p.turned([[0.026, -half * 0.8], [r * 0.3, -half * 0.8], [r * 0.34, -half * 0.45], [r * 0.78, -half * 0.45], [r * 0.83, -half], [r * 0.97, -half], [r, -half * 0.7], [r, half * 0.7], [r * 0.97, half], [r * 0.83, half], [r * 0.78, half * 0.45], [r * 0.34, half * 0.45], [r * 0.3, half * 0.8], [0.026, half * 0.8]], colour, [x, 0, 0], [0, 0, PI / 2], 0.62, 40);
  for (const e of [-1, 1]) p.turned([[0.026, 0], [0.05, 0], [0.05, 0.003], [0.026, 0.004]], chrome, [x + e * half * 0.8, 0, 0], [0, 0, (-e * PI) / 2], 0.28);
}

/** An Olympic bar along x. `load` 1 to 3 says how much is on it. */
export function barbell(load: number, tint: T.ColorRepresentation) {
  const p = new Parts();
  p.rod(0.0145, 0.0145, 1.32, chrome, undefined, [0, 0, PI / 2], 0.27);
  for (const e of [-1, 1]) {
    p.rod(0.025, 0.025, 0.43, chrome, [e * 0.875, 0, 0], [0, 0, PI / 2], 0.25, 20);
    p.rod(0.035, 0.035, 0.02, chrome, [e * 0.665, 0, 0], [0, 0, PI / 2], 0.25, 20);
    let x = 0.677;
    for (const [r, thick, colour] of [[0.225, 0.052, iron], [0.225, 0.045, tint], [0.16, 0.028, iron]].slice(0, load) as [number, number, number][]) {
      plate(p, e * (x + thick / 2), r, thick, colour);
      x += thick + 0.002;
    }
    p.rod(0.036, 0.036, 0.026, 0x8d9296, [e * (x + 0.015), 0, 0], [0, 0, PI / 2], 0.3);
  }
  return p.geometry();
}

/** A short handle with two six-sided heads, along z. */
function dumbbellParts(p: Parts, size: number, at: Place = [0, 0, 0], yaw = 0) {
  const r = 0.042 + 0.022 * size,
    long = 0.07 + 0.05 * size;
  const put = (shape: T.BufferGeometry, colour: number, rough: number) => p.add(shape.rotateX(PI / 2).rotateY(yaw), colour, at, undefined, rough);
  put(new T.CylinderGeometry(0.0155, 0.0155, 0.14, 14), chrome, 0.28);
  for (const e of [-1, 1]) {
    put(new T.CylinderGeometry(r, r, long - 0.014, 6).translate(0, e * (0.064 + long / 2), 0), black, 0.66);
    for (const k of [-1, 1]) put(new T.CylinderGeometry(k > 0 ? r - 0.008 : r, k > 0 ? r : r - 0.008, 0.007, 6).translate(0, e * (0.064 + long / 2) - k * (long / 2 - 0.0035), 0), black, 0.66);
  }
}
export function dumbbell(size: number) {
  const p = new Parts();
  dumbbellParts(p, size);
  return p.geometry();
}

/** Held by the horns, so that the hands are at 6 cm on both sides of the origin. */
function bellParts(p: Parts, r: number, colour: T.ColorRepresentation, [x, y, z]: Place = [0, 0, 0]) {
  p.add(new T.SphereGeometry(r, 26, 18), iron, [x, y - r - 0.055, z], undefined, 0.6);
  p.add(new T.CylinderGeometry(r * 0.62, r * 0.62, 0.012, 22), iron, [x, y - 2 * r - 0.05, z], undefined, 0.6);
  p.add(new T.TorusGeometry(r * 0.74, 0.006, 8, 30).rotateX(PI / 2), colour, [x, y - r + 0.01, z], undefined, 0.6);
  p.cable([[x - 0.045, y - 0.085, z], [x - 0.066, y - 0.01, z], [x - 0.05, y + 0.042, z], [x, y + 0.054, z], [x + 0.05, y + 0.042, z], [x + 0.066, y - 0.01, z], [x + 0.045, y - 0.085, z]], 0.0165, iron);
}
export function kettlebell(colour: T.ColorRepresentation) {
  const p = new Parts();
  bellParts(p, 0.1, colour);
  return p.geometry();
}

// ------------------------------------------------------------ the bike

export function crank() {
  const p = new Parts();
  p.rod(0.022, 0.022, 0.16, chrome, undefined, [0, 0, PI / 2], 0.28);
  for (const e of [-1, 1]) p.box([0.018, gear.crank + 0.03, 0.03], chrome, [e * 0.075, (e * gear.crank) / 2, 0], undefined, 0.3, 0.3);
  return p.geometry();
}
export function pedal() {
  const p = new Parts();
  p.box([0.1, 0.018, 0.085], black, undefined, undefined, 0.7, 0.3);
  p.box([0.1, 0.012, 0.014], 0x8b1f1f, [0, 0.008, 0.045], undefined, 0.7, 0);
  return p.geometry();
}
/** Turns about x. */
export function flywheel(colour: T.ColorRepresentation) {
  const p = new Parts(),
    r = gear.flywheel;
  p.turned([[r * 0.8, -0.016], [r * 0.99, -0.016], [r, -0.01], [r, 0.01], [r * 0.99, 0.016], [r * 0.8, 0.016], [r * 0.8, -0.016]], chrome, undefined, [0, 0, PI / 2], 0.27, 48);
  p.turned([[0.02, -0.01], [r * 0.81, -0.005], [r * 0.81, 0.005], [0.02, 0.01]], iron, undefined, [0, 0, PI / 2], 0.5, 40);
  for (let i = 0; i < 3; i++) for (const e of [-1, 1]) p.box([0.002, 0.11, 0.05], colour, [e * 0.0095, 0.1 * cos((i * 2 * PI) / 3), 0.1 * sin((i * 2 * PI) / 3)], [(i * 2 * PI) / 3, 0, 0], 0.5, 0);
  return p.geometry();
}
export const wheelAt = new T.Vector3(0, 0.34, 0.52);
function bike(p: Parts, colour: T.ColorRepresentation) {
  for (const z of [-0.52, 0.72]) {
    p.box([0.52, 0.05, 0.07], black, [0, 0.035, z], undefined, 0.5, 0.2);
    for (const e of [-1, 1]) p.rod(0.028, 0.032, 0.02, black, [e * 0.22, 0.01, z], undefined, 0.8);
  }
  tube(p, [0, 0.06, -0.52], [0, 0.34, gear.axle.z], 0.032, colour);
  tube(p, [0, gear.axle.y, gear.axle.z], [0, 0.14, 0.72], 0.032, colour);
  tube(p, [0, gear.axle.y, gear.axle.z], [0, 0.66, -0.17], 0.036, colour);
  tube(p, [0, 0.55, -0.12], [0, 0.78, 0.38], 0.032, colour);
  tube(p, [0, 0.62, 0.36], [0, 1.0, 0.43], 0.03, colour);
  for (const e of [-1, 1]) tube(p, [e * 0.045, 0.66, 0.38], [e * 0.045, 0.34, 0.52], 0.014, black);
  for (const e of [-1, 1]) tube(p, [e * 0.045, 0.34, 0.52], [e * 0.045, 0.08, 0.72], 0.014, black);
  // The cover of the chain
  p.box([0.035, 0.15, 0.56], black, [-0.055, 0.34, 0.27], undefined, 0.5, 0.45);
  // The bars, as far from the floor as the hands expect
  tube(p, [0, 0.98, 0.43], [0, 1.03, 0.44], 0.02, chrome, 0.28);
  tube(p, [-0.2, 1.035, 0.42], [0.2, 1.035, 0.42], 0.016, black, 0.8);
  for (const e of [-1, 1]) p.cable([[e * 0.2, 1.035, 0.42], [e * 0.215, 1.045, 0.5], [e * 0.2, 1.075, 0.6]], 0.017, black);
  p.box([0.15, 0.1, 0.02], black, [0, 1.13, 0.5], [-0.5, 0, 0], 0.5, 0.2);
  p.box([0.125, 0.075, 0.003], 0x6fb8c9, [0, 1.1335, 0.4905], [-0.5, 0, 0], 0.35, 0);
}
/** One metre of the post under the saddle, to be stretched like a cable. */
export const seatPost = () => new Parts().rod(0.019, 0.019, 1, chrome, [0, 0.5, 0], undefined, 0.28).geometry();
/** In the tube of the frame, where the post begins. */
export const postFrom = new T.Vector3(0, 0.64, -0.158);
/** The origin is the top of the saddle. */
export function saddleTop() {
  const p = new Parts();
  const shape = new T.Shape();
  shape.moveTo(0, 0.15).bezierCurveTo(0.035, 0.15, 0.022, 0.02, 0.07, -0.05).bezierCurveTo(0.1, -0.12, 0.03, -0.13, 0, -0.12).bezierCurveTo(-0.03, -0.13, -0.1, -0.12, -0.07, -0.05).bezierCurveTo(-0.022, 0.02, -0.035, 0.15, 0, 0.15);
  p.add(new T.ExtrudeGeometry(shape, { depth: 0.02, bevelSize: 0.012, bevelThickness: 0.014, bevelSegments: 3, curveSegments: 14 }).rotateX(PI / 2), pad, [0, -0.014, 0], undefined, 0.75);
  return p.geometry();
}

// ------------------------------------------------------------ the rower

export const chainFrom = new T.Vector3(0, 0.5, 0.88);
export function rowerSeat() {
  const p = new Parts();
  p.box([0.31, 0.045, 0.25], pad, [0, gear.rail + 0.042, 0], undefined, 0.7, 0.45);
  p.box([0.1, 0.05, 0.2], black, [0, gear.rail + 0.005, 0], undefined, 0.5, 0.2);
  return p.geometry();
}
export function handle(wide: number, curved = 0) {
  const p = new Parts();
  p.cable([[-wide, -curved, 0], [-wide * 0.72, 0, 0], [0, 0, 0], [wide * 0.72, 0, 0], [wide, -curved, 0]], 0.0145, black);
  p.rod(0.02, 0.02, 0.03, chrome, [0, 0.014, 0], undefined, 0.28);
  return p.geometry();
}
function rower(p: Parts, colour: T.ColorRepresentation) {
  p.box([0.07, 0.07, 1.5], 0xa9aeb1, [0, gear.rail - 0.045, 0.02], undefined, 0.29, 0.1);
  for (const e of [-1, 1]) tube(p, [0, gear.rail - 0.06, -0.62], [e * 0.2, 0.02, -0.72], 0.02, black);
  tube(p, [-0.24, 0.022, -0.72], [0.24, 0.022, -0.72], 0.022, black);
  for (const e of [-1, 1]) tube(p, [e * 0.05, 0.3, 0.85], [e * 0.24, 0.02, 1.05], 0.022, black);
  tube(p, [-0.28, 0.022, 1.05], [0.28, 0.022, 1.05], 0.022, black);
  // The fan in its cage
  p.add(new T.CylinderGeometry(0.27, 0.27, 0.12, 44).rotateZ(PI / 2), black, [0, 0.42, 0.98], undefined, 0.5);
  for (const e of [-1, 1]) {
    p.add(new T.TorusGeometry(0.24, 0.012, 8, 44).rotateY(PI / 2), colour, [e * 0.062, 0.42, 0.98], undefined, 0.45);
    for (let i = 1; i < 5; i++) p.add(new T.TorusGeometry(0.045 * i, 0.003, 5, 30).rotateY(PI / 2), 0x55595d, [e * 0.063, 0.42, 0.98], undefined, 0.4);
  }
  for (const e of [-1, 1]) {
    p.box([0.11, 0.014, 0.3], black, [e * 0.1, 0.235, 0.66], [-0.72, 0, 0], 0.7, 0.3);
    p.box([0.115, 0.012, 0.03], 0x3c4044, [e * 0.1, 0.31, 0.64], [-0.72, 0, 0], 0.8, 0.3);
  }
  tube(p, [0, 0.6, 0.9], [0, 1.02, 0.82], 0.016, black);
  p.box([0.17, 0.13, 0.03], black, [0, 1.06, 0.8], [0.25, 0, 0], 0.5, 0.2);
  p.box([0.135, 0.09, 0.003], 0x9fc3ad, [0, 1.06, 0.784], [0.25, 0, 0], 0.35, 0);
}

// ------------------------------------------------------------ cables

/** One metre of cable from the origin up y, to be stretched. */
export const cable = () => new Parts().rod(0.004, 0.004, 1, black, [0, 0.5, 0], undefined, 0.5, 6).geometry();
export const pulley = new T.Vector3(0, 2.18, 0.13);
/** The part of the weights that goes up. It hangs at the height where the pile begins. */
export function stack() {
  const p = new Parts();
  for (let i = 0; i < 5; i++) p.box([0.24, 0.036, 0.1], iron, [0, 0.96 - i * 0.041, 0], undefined, 0.55, 0.08);
  return p.geometry();
}
export const stackAt = new T.Vector3(0, 0, 0.66);
function tower(p: Parts, colour: T.ColorRepresentation) {
  p.box([0.1, 0.06, 1.35], black, [0, 0.03, 0.1], undefined, 0.5, 0.1);
  p.box([0.75, 0.06, 0.1], black, [0, 0.03, 0.72], undefined, 0.5, 0.1);
  p.box([0.55, 0.06, 0.09], black, [0, 0.03, -0.52], undefined, 0.5, 0.1);
  for (const e of [-1, 1]) {
    post(p, e * 0.2, 0.72, 0.05, 2.2, colour, 0.06);
    tube(p, [e * 0.075, 0.1, 0.66], [e * 0.075, 2.14, 0.66], 0.009, chrome, 0.27);
  }
  p.box([0.48, 0.08, 0.1], colour, [0, 2.2, 0.72], undefined, 0.5, 0.1);
  p.box([0.07, 0.08, 0.68], colour, [0, 2.24, 0.42], undefined, 0.5, 0.1);
  for (const z of [0.13, 0.66]) p.add(new T.CylinderGeometry(0.05, 0.05, 0.022, 22).rotateZ(PI / 2), black, [0, 2.2, z], undefined, 0.5);
  for (let i = 0; i < 11; i++) p.box([0.24, 0.036, 0.1], iron, [0, 0.145 + i * 0.041, 0.66], undefined, 0.55, 0.08);
  p.box([0.38, 0.075, 0.38], pad, [0, gear.seat - 0.037, -0.02], undefined, 0.72, 0.4);
  post(p, 0, 0.0, 0.05, 0.4, black);
  post(p, 0, 0.3, 0.05, 0.64, black, 0.055);
  p.add(new T.CylinderGeometry(0.055, 0.055, 0.46, 20).rotateZ(PI / 2), pad, [0, 0.655, 0.27], undefined, 0.75);
}

// ------------------------------------------------------------ racks, benches and tables

function rack(p: Parts, colour: T.ColorRepresentation) {
  const [back, front, half] = [-0.66, -0.2, 0.61];
  for (const e of [-1, 1]) {
    post(p, e * half, back, 0, 2.3, colour);
    post(p, e * half, front, 0, 2.3, colour);
    p.box([0.07, 0.07, 1.4], colour, [e * half, 0.036, 0.0], undefined, 0.5, 0.08);
    p.box([0.07, 0.07, front - back], colour, [e * half, 2.27, (back + front) / 2], undefined, 0.5, 0.08);
    // Arms that catch the bar, and the hooks that it rests on
    p.box([0.06, 0.07, 0.72], black, [e * half, 0.56, 0.14], undefined, 0.5, 0.1);
    p.box([0.05, 0.05, 0.13], black, [e * half, 1.42, front + 0.09], undefined, 0.6, 0.15);
    p.box([0.05, 0.11, 0.025], black, [e * half, 1.46, front + 0.15], undefined, 0.6, 0.15);
    for (let i = 0; i < 26; i++) p.add(new T.CylinderGeometry(0.0105, 0.0105, 0.002, 10).rotateX(PI / 2), 0x0b0c0d, [e * half, 0.35 + i * 0.072, front + 0.0355], undefined, 0.8);
    // Spare weights at the back
    for (const [i, r] of [0.225, 0.19, 0.15].entries()) {
      const y = 0.5 + i * 0.5;
      p.rod(0.024, 0.024, 0.2, chrome, [e * (half + 0.13), y, back], [0, 0, PI / 2], 0.28);
      for (let k = 0; k < 3 - (i % 2); k++) {
        const own = new Parts();
        plate(own, 0, r, 0.036, k ? iron : 0x2d3034);
        p.merge(own, [e * (half + 0.065 + k * 0.039), y, back]);
      }
    }
  }
  for (const [y, z] of [[2.27, back], [2.27, front], [0.3, back]]) p.box([2 * half, 0.07, 0.07], colour, [0, y, z], undefined, 0.5, 0.08);
  tube(p, [-half, 2.2, front + 0.06], [half, 2.2, front + 0.06], 0.016, chrome, 0.28);
}

function bench(p: Parts, colour: T.ColorRepresentation) {
  p.box([0.29, 0.08, 1.22], pad, [0, gear.bench - 0.04, -0.4], undefined, 0.68, 0.35);
  p.box([0.06, 0.06, 1.12], colour, [0, gear.bench - 0.11, -0.4], undefined, 0.5, 0.1);
  for (const z of [-0.9, 0.1]) {
    post(p, 0, z, 0.05, gear.bench - 0.1, colour, 0.06);
    p.box([z < 0 ? 1.1 : 0.5, 0.055, 0.07], colour, [0, 0.0275, z], undefined, 0.5, 0.1);
  }
  for (const e of [-1, 1]) {
    post(p, e * 0.53, -0.9, 0.05, 1.0, colour, 0.06);
    p.box([0.055, 0.03, 0.11], black, [e * 0.53, 0.94, -0.84], undefined, 0.6, 0.15);
    p.box([0.055, 0.08, 0.025], black, [e * 0.53, 0.965, -0.79], undefined, 0.6, 0.15);
  }
}

/** How steep the end of the table for his back is. */
const raised = 0.82;
function table(p: Parts, colour: T.ColorRepresentation) {
  const y = gear.table - 0.035;
  p.box([0.68, 0.07, 1.42], colour, [0, y, 0.27], undefined, 0.6, 0.35);
  const long = 0.66;
  p.box([0.68, 0.07, long], colour, [0, y + (sin(raised) * long) / 2, -0.46 - (cos(raised) * long) / 2], [raised, 0, 0], 0.6, 0.35);
  p.box([0.62, 0.05, 1.5], 0xb9bdbd, [0, y - 0.06, 0.2], undefined, 0.5, 0.1);
  for (const e of [-1, 1]) {
    for (const k of [-1, 1]) tube(p, [e * 0.24, 0.05, 0.2 + k * 0.5], [e * 0.24, y - 0.07, 0.2 - k * 0.42], 0.018, 0xc9cccc, 0.4);
    p.box([0.05, 0.05, 1.4], 0xb9bdbd, [e * 0.27, 0.05, 0.2], undefined, 0.5, 0.1);
  }
}

function shelf(p: Parts, colour: T.ColorRepresentation, accent: T.ColorRepresentation) {
  for (const e of [-1, 1]) {
    tube(p, [e * 1.02, 0.02, 0.24], [e * 1.02, 1.02, -0.16], 0.028, colour);
    p.box([0.06, 0.05, 0.56], colour, [e * 1.02, 0.03, 0.0], undefined, 0.5, 0.1);
  }
  [0, 1, 2].forEach((k) => {
    const [y, z, size] = [0.24 + k * 0.34, 0.14 - k * 0.13, 0.95 - k * 0.38];
    for (const e of [-1, 1]) tube(p, [-1.02, y + e * 0.02, z + e * 0.07], [1.02, y + e * 0.02, z + e * 0.07], 0.014, colour);
    const n = 8 + k * 2;
    for (let i = 0; i < n; i++) dumbbellParts(p, size - (i / n) * 0.3, [-0.92 + (i / (n - 1)) * 1.84, y + 0.06 + 0.02 * size, z]);
  });
  for (let i = 0; i < 5; i++) bellParts(p, 0.105 - i * 0.008, i % 2 ? accent : 0xe0a526, [1.36 + (i % 2) * 0.02, 0.265 - i * 0.016, 0.55 - i * 0.27]);
}

function mat(p: Parts, colour: T.ColorRepresentation) {
  p.box([0.68, 0.014, 1.84], colour, [0, 0.0075, 0], undefined, 0.85, 0.4);
}

/** A tub of cold water. The water itself is not in it. */
export const tubWater = { radius: 0.42, height: 0.74 };
function tub(p: Parts, colour: T.ColorRepresentation) {
  const r = tubWater.radius;
  p.turned([[0, 0.01], [r + 0.02, 0.01], [r + 0.06, 0.8], [r + 0.075, 0.83], [r + 0.04, 0.845], [r + 0.005, 0.82], [r - 0.02, 0.06], [0, 0.06]], 0x33383d, undefined, undefined, 0.5, 48);
  for (const y of [0.24, 0.6]) p.add(new T.TorusGeometry(r + 0.03 + y * 0.05, 0.012, 8, 60).rotateX(PI / 2), colour, [0, y, 0], undefined, 0.45);
  p.box([0.5, 0.2, 0.3], 0x4a3a2c, [0, 0.1, r + 0.27], undefined, 0.7, 0.06);
}

function sled(p: Parts, colour: T.ColorRepresentation) {
  for (const e of [-1, 1]) {
    p.box([0.07, 0.03, 1.02], chrome, [e * 0.3, 0.018, 0], undefined, 0.28, 0.3);
    tube(p, [e * 0.3, 0.03, 0.38], [e * 0.3, 1.0, 0.42], 0.024, colour);
    tube(p, [e * 0.3, 0.05, -0.3], [e * 0.3, 0.5, 0.39], 0.018, colour);
  }
  for (const z of [-0.34, 0.1]) p.box([0.66, 0.05, 0.07], colour, [0, 0.055, z], undefined, 0.5, 0.1);
  p.rod(0.024, 0.024, 0.42, chrome, [0, 0.27, -0.12], undefined, 0.28);
  for (let k = 0; k < 3; k++) {
    const y = 0.085 + k * 0.05;
    p.turned([[0.026, y + 0.004], [0.18, y + 0.004], [0.19, y], [0.22, y], [0.225, y + 0.006], [0.225, y + 0.042], [0.22, y + 0.048], [0.19, y + 0.048], [0.18, y + 0.044], [0.026, y + 0.044]], k === 1 ? colour : iron, [0, 0, -0.12], undefined, 0.62, 40);
  }
}

/** Padded boxes to jump on. */
function boxes(p: Parts, colour: T.ColorRepresentation) {
  p.box([0.74, 0.6, 0.6], black, [-0.34, 0.3, 0], undefined, 0.8, 0.12);
  p.box([0.72, 0.4, 0.58], colour, [0.42, 0.2, 0.02], [0, 0.12, 0], 0.8, 0.14);
  p.box([0.5, 0.012, 0.03], colour, [-0.34, 0.46, 0.3], undefined, 0.8, 0);
}

/** Everything that stands still, in one shape in the coordinates of the room. */
export function fittings(fixtures: Fixture[], { frame, main }: { frame: T.ColorRepresentation; main: T.ColorRepresentation }, drawn: readonly Fixture["kind"][]) {
  const all = new Parts(),
    build: Partial<Record<Fixture["kind"], (p: Parts) => void>> = {
      rack: (p) => rack(p, frame),
      bench: (p) => bench(p, frame),
      bike: (p) => bike(p, frame),
      rower: (p) => rower(p, main),
      tower: (p) => tower(p, frame),
      dumbbells: (p) => shelf(p, frame, main),
      table: (p) => table(p, 0x2f5f73),
      mat: (p) => mat(p, main),
      tub: (p) => tub(p, main),
      sled: (p) => sled(p, main),
      boxes: (p) => boxes(p, main),
    };
  for (const { kind, x, z, yaw } of fixtures) {
    if (!drawn.includes(kind)) continue;
    const own = new Parts();
    build[kind]?.(own);
    // The footprint of a tower goes further ahead than the one who uses it.
    const ahead = kind === "tower" ? -0.15 : 0;
    all.merge(own, [x + sin(yaw) * ahead, 0, z + cos(yaw) * ahead], yaw);
  }
  return all.geometry();
}
