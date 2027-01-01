import * as T from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { kneelHeight, kneelLeg, palmReach } from "../three/ik";
import type { Identity } from "../three/identity";
import type { AthleteSurface } from "../three/athleteSurface";
import type { Mood } from "./roomLife";
import type { Sitter } from "./sitting";

type Colour = T.ColorRepresentation;
const navy = 0x182636, white = 0xf7f6ec, mint = 0x1fddc1, cap = 0xf0962c;
const target = new T.Vector3(), tip = new T.Vector3();
const up = new T.Vector3(0, 1, 0);

/** Batch parts of the same prop into one draw. All kit gets the same indoor lighting as the players. */
function pieces() {
  const parts: T.BufferGeometry[] = [];
  function put(shape: T.BufferGeometry, colour: Colour, x: number, y: number, z: number, roll = 0) {
    const g = shape.index ? shape.toNonIndexed() : shape;
    g.rotateZ(roll).translate(x, y, z);
    const c = new T.Color(colour);
    const colours = new T.BufferAttribute(new Float32Array(g.attributes.position.count * 3), 3);
    for (let i = 0; i < colours.count; i++) colours.setXYZ(i, c.r, c.g, c.b);
    g.setAttribute("color", colours);
    parts.push(g);
  }
  function box(c: Colour, x: number, y: number, z: number, w: number, h: number, d: number, r = 0, roll = 0) {
    put(r ? new RoundedBoxGeometry(w, h, d, 1, r) : new T.BoxGeometry(w, h, d), c, x, y, z, roll);
  }
  function bottle(x = 0, y = 0, z = 0, body: Colour = mint) {
    const band = (c: Colour, a: number, b: number, bottom: number, h: number) =>
      put(new T.CylinderGeometry(a, b, h, 16), c, x, y + bottom + h / 2, z);
    band(body, 0.041, 0.038, -0.104, 0.176);
    band(navy, 0.041, 0.041, 0.042, 0.02);
    band(white, 0.041, 0.041, 0.028, 0.009);
    band(body, 0.028, 0.041, 0.072, 0.028);
    band(navy, 0.03, 0.03, 0.1, 0.021);
    band(cap, 0.009, 0.012, 0.121, 0.022);
  }
  function cloth(colour: Colour, x: number, y: number, z: number, w: number) {
    for (let j = 0; j < 5; j++) box(colour, x + (j - 2) * w / 5, y + Math.sin(j * 4) * 0.014, z + 0.009 * (j % 2),
      w * 0.27, w * 0.72, 0.047, 0.019, 0.09 * (j - 2));
  }
  function finish(group: T.Group) {
    const geometry = mergeGeometries(parts);
    const mesh = new T.Mesh(geometry, new T.MeshStandardMaterial({ vertexColors: true, roughness: 0.73 }));
    group.add(mesh);
    return mesh;
  }
  return { put, box, bottle, cloth, finish };
}

export function reach(b: T.Bone[], dir: number, point: T.Vector3, w = 1, high = 0) {
  const j = dir > 0 ? 12 : 6;
  palmReach(b[j], b[j + 1], b[j + 2], point, dir, w, high, undefined, true);
}

export interface PlayerRig {
  mesh: T.SkinnedMesh;
  sitter: Sitter;
  surface: AthleteSurface;
}

/** Contact pass after posing the entire team, so the other shoulder is from this frame too. */
export function business(group: T.Group, man: PlayerRig, mate: PlayerRig | undefined, colour: string) {
  const { sitter, surface, mesh } = man;
  const { activity: a } = sitter.part;
  const b = mesh.skeleton.bones, root = b[0], head = b[2];
  const kit = pieces();
  if (a === "drink") kit.bottle();
  if (a === "wipe") kit.cloth(white, 0, -0.054, 0, 0.21);
  if (a === "shirt") {
    kit.cloth(colour, 0, -0.11, 0, 0.38);
    for (const d of [-1, 1]) {
      kit.box(colour, d * 0.21, -0.05, 0, 0.13, 0.13, 0.05, 0.025, d * 0.28);
      kit.box(white, d * 0.22, -0.102, 0, 0.13, 0.014, 0.052, 0, d * 0.28);
    }
    kit.box(white, 0, 0.016, 0.006, 0.13, 0.018, 0.05, 0.009);
  }
  if (a === "phones") {
    kit.put(new T.TorusGeometry(0.118, 0.013, 7, 24, Math.PI), navy, 0, 0.068, 0);
    for (const dir of [-1, 1]) {
      kit.box(navy, dir * 0.113, 0.044, 0, 0.054, 0.124, 0.094, 0.027);
      kit.box(mint, dir * 0.139, 0.044, 0, 0.008, 0.066, 0.057, 0.004);
    }
  }
  const prop = ["drink", "wipe", "phones", "shirt"].includes(a) ? kit.finish(group) : undefined;
  const rest = new T.Vector3(), rotation = new T.Quaternion();
  return (time: number) => {
    const { w, dir, reach: pat } = sitter.motion;
    const index = Number(dir > 0);
    if (prop && a === "phones") {
      head.getWorldQuaternion(prop.quaternion);
      prop.position.set(0, 0.012, -0.007).applyMatrix4(head.matrixWorld);
    } else if (prop && a === "drink") {
      // Keep the nozzle on the lips as he tips his head. Lower the bottle to his own thigh to listen.
      rest.set(dir * 0.18, 0.21, 0.385).applyMatrix4(root.matrixWorld);
      tip.set(dir * 0.012, 0.014, 0.145).applyMatrix4(head.matrixWorld);
      prop.quaternion.copy(root.quaternion).multiply(rotation.setFromAxisAngle(axis, -w * (1.89 + 0.055 * Math.sin(time * 5))));
      tip.addScaledVector(target.copy(up).applyQuaternion(prop.quaternion), -0.143);
      prop.position.lerpVectors(rest, tip, w);
      target.set(dir * 0.036, 0, 0).applyQuaternion(prop.quaternion).add(prop.position);
      reach(b, dir, target, 1, 0.7 * w);
      surface.grip.setComponent(index, 0.81);
    } else if (prop && a === "wipe") {
      rest.set(dir * 0.31, sitter.part.standing ? -0.045 : 0.14, 0.21).applyMatrix4(root.matrixWorld);
      tip.set(dir * 0.087 * Math.sin(time * 3), 0.09, 0.158).applyMatrix4(head.matrixWorld);
      prop.position.lerpVectors(rest, tip, w);
      prop.quaternion.copy(root.quaternion).slerp(head.getWorldQuaternion(rotation), w);
      target.set(0, 0, 0.036).applyQuaternion(prop.quaternion).add(prop.position);
      reach(b, dir, target, 1, w);
      surface.grip.setComponent(index, 0.42);
    } else if (prop && a === "shirt") {
      const s = sitter.shirtTime, ease = T.MathUtils.smoothstep;
      const lift = ease(s, 0.22, 2.35), over = ease(s, 1.82, 2.7), pull = ease(s, 2.68, 3.92);
      prop.visible = s < 3.92;
      if (s >= 4.4) return;
      prop.scale.set(1 - pull * 0.22, 1 - pull * 0.8, 1);
      prop.position.set(0, 0.14 + lift * 0.85 - pull * 0.62, 0.38 - 0.19 * over - 0.07 * pull).applyMatrix4(root.matrixWorld);
      prop.quaternion.copy(root.quaternion).multiply(rotation.setFromAxisAngle(axis, -1.44 * (1 - lift)));
      for (const d of [-1, 1]) {
        target.set(d * 0.16, 0, 0.02).applyQuaternion(prop.quaternion).add(prop.position);
        reach(b, d, target, w, lift * (1 - pull));
      }
      surface.grip.setScalar(0.15 + 0.49 * w);
    } else if (a === "boots" || a === "pads") {
      const j = dir === 1 ? 9 : 3;
      for (const d of [-1, 1]) {
        if (a === "boots") target.set(d * 0.052, 0.03, 0.098 + 0.026 * Math.sin(time * 5 + d)).applyMatrix4(b[j + 2].matrixWorld);
        else target.set(d * 0.058, -0.14 + 0.07 * Math.sin(time * 3 + d), 0.051).applyMatrix4(b[j + 1].matrixWorld);
        reach(b, d, target, w);
      }
    } else if (mate && pat) {
      const shoulder = mate.mesh.skeleton.bones[dir === 1 ? 6 : 12];
      target.set(-dir * 0.057, 0.022 + 0.026 * Math.sin(time * 5), 0.024).applyMatrix4(shoulder.matrixWorld);
      reach(b, dir, target, pat);
    } else return;
    root.updateMatrixWorld(true);
  };
}
const axis = new T.Vector3(1, 0, 0);

/** A wheeled tactics board, the kit man's water carrier and discarded towels. */
export function sidelines(group: T.Group, mood: Mood, colour: string) {
  const { box, put, finish } = pieces();
  const before = mood === "prepare", breakTime = mood === "interval";
  if (before || breakTime) {
    for (const dir of [-1, 1]) {
      box(navy, dir * 0.46, 0.54, 0, 0.032, 1.01, 0.035);
      box(navy, dir * 0.46, 0.08, 0, 0.044, 0.05, 0.48);
      for (const z of [-0.18, 0.18]) put(new T.SphereGeometry(0.042, 8, 6), navy, dir * 0.46, 0.044, z);
    }
    box(navy, 0, 1.12, 0, 1.22, 0.81, 0.066, 0.032);
    box(0x287566, 0, 1.12, 0.033, 1.16, 0.75, 0.016);
    box(white, 0, 1.12, 0.044, 0.009, 0.655, 0.004);
    put(new T.TorusGeometry(0.095, 0.005, 5, 24), white, 0, 1.12, 0.044);
    for (const d of [-1, 1]) {
      box(white, 0.53 * d, 1.12, 0.044, 0.01, 0.66, 0.004);
      box(white, 0, 1.12 + d * 0.33, 0.044, 1.07, 0.01, 0.004);
      box(white, 0.39 * d, 1.12, 0.044, 0.01, 0.34, 0.004);
      for (const e of [-1, 1]) box(white, 0.46 * d, 1.12 + e * 0.17, 0.044, 0.15, 0.009, 0.004);
      const lines = breakTime && d < 0 ? [1, 3, 4, 3] : [1, 4, 4, 2];
      lines.forEach((n, i) => {
        for (let k = 0; k < n; k++) put(new T.SphereGeometry(0.021, 9, 6), d < 0 ? cap : white,
          d * (0.49 - 0.14 * i), 1.12 + 0.14 * (k - (n - 1) / 2), 0.057);
      });
    }
    const board = finish(group);
    board.position.set(-4.67, 0, -2.26);
    board.rotation.y = 0.92;
  }
  const gear = pieces();
  gear.box(navy, 0, 0.09, 0, 0.47, 0.18, 0.252, 0.025);
  gear.box(colour, 0, 0.102, 0, 0.474, 0.062, 0.255);
  const n = before ? 8 : breakTime ? 5 : 2;
  for (let i = 0; i < n; i++) gear.bottle(((i % 4) - 1.5) * 0.107, 0.196, i < 4 ? 0.055 : -0.055);
  const carrier = gear.finish(group);
  carrier.position.set(3.18, 0, -2.74);
  carrier.rotation.y = -0.28;
  if (!before) {
    for (let i = 0; i < (breakTime ? 3 : 7); i++) {
      const towel = pieces();
      towel.cloth(i % 3 ? white : colour, 0, 0, 0, 0.36);
      const pile = towel.finish(group);
      pile.position.set((i * 2.39) % 7.5 - 3.45, 0.034, -2.31 + 0.39 * Math.sin(i * 6.96));
      pile.rotation.set(-Math.PI / 2, 0, 1.2 * i);
    }
  }
}

/** One extra rig, sharing the squad's mesh, skin maps, clothing shader and levels of detail.
 * In the interval both palms follow the moving leg instead of a fixed point over the floor. */
export function attendant(group: T.Group, staff: { mesh: T.SkinnedMesh; profile: Identity; surface: AthleteSurface }, patient?: PlayerRig) {
  const { mesh, profile, surface } = staff;
  const b = mesh.skeleton.bones, root = b[0], phase = profile.offset;
  const ice = patient?.sitter.part.activity === "ice";
  const { box, finish } = pieces();
  if (ice) {
    box(0x4eacdb, 0, 0, 0, 0.14, 0.165, 0.058, 0.029);
    for (const d of [-1, 1]) box(white, 0, 0.05 * d, 0, 0.146, 0.023, 0.064, 0.011);
  }
  const pack = ice ? finish(group) : null;
  const med = pieces();
  med.box(0x202938, 0, 0.138, 0, 0.44, 0.266, 0.26, 0.043);
  med.box(0xc12830, 0, 0.13, 0.131, 0.4, 0.162, 0.055, 0.025);
  med.box(white, 0, 0.13, 0.16, 0.105, 0.032, 0.006);
  med.box(white, 0, 0.13, 0.16, 0.032, 0.105, 0.006);
  const bag = patient ? med.finish(group) : null;
  const calf = new T.Vector3(), at = new T.Vector3();
  root.position.set(3.73, kneelHeight(profile), -2.46);
  for (const i of [3, 9]) kneelLeg(b[i], b[i + 1], b[i + 2], i === 3 ? -1 : 1, 1);
  return (time: number) => {
    const stroke = Math.sin(time * (ice ? 1.9 : 3.7) + phase);
    if (patient) {
      const { seat, motion } = patient.sitter;
      const shin = patient.mesh.skeleton.bones[motion.dir === 1 ? 10 : 4];
      const yaw = seat.yaw, dx = motion.dir * 0.47;
      root.position.x = seat.x + Math.sin(yaw) * 1.1 + Math.cos(yaw) * dx;
      root.position.z = seat.z + Math.cos(yaw) * 1.1 - Math.sin(yaw) * dx;
      bag!.position.set(seat.x + Math.sin(yaw) * 1.26 - Math.cos(yaw) * dx, 0, seat.z + Math.cos(yaw) * 1.26 + Math.sin(yaw) * dx);
      bag!.rotation.y = yaw + 0.31;
      calf.set(0, ice ? -0.09 : -0.205 + 0.067 * stroke, ice ? 0.092 : 0.003).applyMatrix4(shin.matrixWorld);
      if (pack) {
        pack.position.copy(calf);
        shin.getWorldQuaternion(pack.quaternion);
      }
      at.copy(calf);
    } else {
      at.set(3.3, 0.32, -2.71);
    }
    root.rotation.set(0, Math.atan2(at.x - root.position.x, at.z - root.position.z), 0);
    b[1].rotation.set(0.52 + 0.042 * stroke, 0, 0);
    b[16].rotation.set(0.27, 0, 0);
    b[2].rotation.set(0.33 + 0.052 * stroke, 0.08 * Math.sin(time), 0);
    root.updateMatrixWorld(true);
    for (const d of [-1, 1]) {
      target.set(d * 0.082, d * 0.036, ice ? -0.044 : 0).applyQuaternion(root.quaternion).add(at);
      if (!patient) {
        target.x -= 0.075 * (1 + Math.sin(time * 1.6 + d));
        target.y += 0.082 * (1 + Math.sin(time * 2 + d));
      }
      reach(b, d, target);
    }
    surface.grip.set(0.36, 0.36);
    surface.animate(time, phase, 0, 0, 0, 0, 0, 0);
    root.updateMatrixWorld(true);
  };
}
