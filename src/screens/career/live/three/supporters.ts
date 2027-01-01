import type { Pulse } from "./atmosphere";
import * as T from "three";
import type { Budget } from "./quality";
import { poseIndex } from "./crowdPoses";
import { expressions, portraits, spectatorGeometry } from "./crowdGeometry";
import { crowdRig } from "./crowdRig";
import { crowdMaterial } from "./crowdMaterial";

export { spectatorGeometry };
export type Seats = { matrices: T.Matrix4[]; data: number[] };
export const seats = (): Seats => ({ matrices: [], data: [] });
// Joint space runs from the cushion to the ankle (-.35) and sole (-.067).
// Vary height about the ground so the shoe never hovers above its tread.
export const seatHeight = (scaleY: number) => 0.417 * scaleY;

// Far seats come in one array for the whole ground. Partition it once so
// that a pitch-level camera can cull the terraces behind and beside it.
function blocks(far: Seats) {
  if (far.matrices.length < 1600) return [far];
  const groups = new Map<string, Seats>();
  far.matrices.forEach((m, i) => {
    const e = m.elements;
    const key = Math.floor(e[12] / 31) + "," + Math.floor(e[14] / 31);
    let block = groups.get(key);
    if (!block) groups.set(key, (block = seats()));
    block.matrices.push(m);
    const j = i * 4;
    block.data.push(far.data[j], far.data[j + 1], far.data[j + 2], far.data[j + 3]);
  });
  return groups.values();
}

export function hybridCrowd(
  scene: T.Scene,
  far: Seats,
  sections: Seats[],
  map: T.Texture,
  home: string,
  away: string,
  budget: Budget,
  sheet?: T.Texture,
) {
  const near = sections.filter((group) => group.matrices.length);
  if (!near.length && !far.matrices.length) return () => 0;
  const rig = crowdRig();
  const { material, departures } = crowdMaterial(scene, map, rig.texture, home, away, sheet);
  const simple = spectatorGeometry(false), detail = near.length ? spectatorGeometry() : null;
  const complexion = new T.Color();
  function section(group: Seats, eligible: boolean) {
    const count = group.matrices.length;
    const seat = new T.InstancedBufferAttribute(new Float32Array(count * 4), 4);
    const portrait = new T.InstancedBufferAttribute(new Float32Array(count * 4), 4);
    const skin = new T.InstancedBufferAttribute(new Uint8Array(count * 3), 3, true);
    group.matrices.forEach((m, i) => {
      const j = i * 4, team = group.data[j + 1], seed = group.data[j + 2];
      const expression = sheet && expressions.get(group.data[j]);
      const [x, y, w, h, tint] = expression ?? portraits[group.data[j]];
      // Negative height marks a portrait from the expression sheet.
      if (expression) portrait.setXYZW(i, (192 * x + 96 - w / 2) / 2304, 1 - (y + h) / 1700, w / 2304, -h / 1700);
      else portrait.setXYZW(i, x / 1536, 1 - (y + h) / 1024, w / 1536, h / 1024);
      seat.setXYZW(i, poseIndex(m.elements[12], m.elements[14], team, seed), team, seed, group.data[j + 3]);
      complexion.setHex(tint);
      skin.setXYZ(i, complexion.r, complexion.g, complexion.b);
    });
    function mesh(source: T.BufferGeometry) {
      const geometry = new T.BufferGeometry().setIndex(source.index);
      for (const [name, attribute] of Object.entries(source.attributes)) geometry.setAttribute(name, attribute);
      geometry.setAttribute("seat", seat);
      geometry.setAttribute("portrait", portrait);
      geometry.setAttribute("skin", skin);
      const batch = new T.InstancedMesh(geometry, material, count);
      scene.add(batch);
      return batch;
    }
    const flat = mesh(simple);
    group.matrices.forEach((m, i) => flat.setMatrixAt(i, m));
    flat.computeBoundingSphere();
    // Geometry is stored in joint space. Include raised hands, legs and
    // the forward shift from the seat in the batch's view bounds.
    flat.boundingSphere!.radius += 1.9;
    if (!eligible || !detail) return;
    const model = mesh(detail);
    model.instanceMatrix = flat.instanceMatrix;
    model.boundingSphere = flat.boundingSphere;
    model.visible = false;
    return { flat, model, priority: 0 };
  }
  if (far.matrices.length) for (const block of blocks(far)) section(block, false);
  const zones = near.map((group) => section(group, true)!);
  const matrix = new T.Matrix4(), frustum = new T.Frustum();
  return (time: number, team: number, age: number, camera: T.PerspectiveCamera, height: number, pulse?: Pulse, welcome = 0) => {
    departures.set(pulse?.departures[0] ?? 0, pulse?.departures[1] ?? 0);
    rig.sample(time, pulse?.crowd ?? (team < 0 ? [] : [{ type: "goal", team, age, release: 1 }]), welcome, pulse?.matchday.teams);
    if (!zones.length) return 0;
    frustum.setFromProjectionMatrix(matrix.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    const focal = 0.5 * height * camera.projectionMatrix.elements[5];
    for (const zone of zones) {
      const sphere = zone.flat.boundingSphere!;
      const pixels = focal / Math.max(1, sphere.center.distanceTo(camera.position));
      zone.priority = frustum.intersectsSphere(sphere) ? pixels * (zone.model.visible ? 1.13 : 1) : 0;
    }
    zones.sort((a, b) => b.priority - a.priority);
    let remaining: number = budget.spectators;
    for (const { model, flat, priority } of zones) {
      model.visible = priority >= [Infinity, 36, 32, 28][budget.detail] && model.count <= remaining;
      flat.visible = !model.visible;
      if (model.visible) remaining -= model.count;
    }
    return budget.spectators - remaining;
  };
}
