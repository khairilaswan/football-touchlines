import type { Pulse } from "./atmosphere";
import * as T from "three";
import type { Budget } from "./quality";
import { carriesScarf, pairSection, poseIndex } from "./crowdPoses";
import { expressions, portraits, spectatorGeometry } from "./crowdGeometry";
import { crowdRig } from "./crowdRig";
import { crowdMaterial } from "./crowdMaterial";
import { aisleTraffic, rowAisles, type Aisle } from "./crowdExits";
import { terraceBanners } from "./terraceBanners";

export { spectatorGeometry };
export type Seats = { matrices: T.Matrix4[]; data: number[]; routes?: Aisle[] };
export const seats = (): Seats => ({ matrices: [], data: [], routes: [] });
// Joint space runs from the cushion to the ankle (-.35) and sole (-.067).
// Vary height about the ground so the shoe never hovers above its tread.
export const seatHeight = (scaleY: number) => 0.417 * scaleY;

// Both procedural and authored stands list occupied seats along each row.
// Check the actual gap and orientation too: an aisle, a step, a team change
// or a supporter who can leave early breaks the pair.
export function pairSeats(group: Seats, seat: T.InstancedBufferAttribute) {
  const stays = (seed: number) => T.MathUtils.euclideanModulo(seed * 83.23, 1) > 0.36;
  for (let i = 1; i < group.matrices.length; i++) {
    const a = group.matrices[i - 1].elements, b = group.matrices[i].elements;
    if (seat.getY(i - 1) !== seat.getY(i) || !stays(seat.getZ(i - 1)) || !stays(seat.getZ(i))) continue;
    const dx = b[12] - a[12], dz = b[14] - a[14];
    const across = dx * a[10] - dz * a[8];
    const depth = dx * a[8] + dz * a[10];
    if (Math.abs(across) < 0.49 || Math.abs(across) > 0.91 || Math.abs(depth) > 0.11 ||
        Math.abs(a[13] - b[13]) > 0.075 || a[8] * b[8] + a[10] * b[10] < 0.98) continue;
    const scale = (a[0] * a[10] - a[2] * a[8] + b[0] * b[10] - b[2] * b[8]) / 1.2;
    // Project the gap at hand level, accounting for the individual seat yaw.
    const gap = Math.abs(across + 0.52 * (b[8] * a[10] - b[10] * a[8]));
    const section = pairSection(seat.getX(i), gap / scale);
    const five = Math.abs(gap - section.width * scale) < 0.038 &&
      Math.abs(b[13] - a[13] + 1.2 * (b[5] - a[5])) < 0.062 && Math.abs(depth) < 0.06;
    const first = section.first + (five ? 2 : 0);
    seat.setX(i - 1, first + Number(across < 0));
    seat.setX(i, first + Number(across > 0));
    // Leave an independent supporter between pairs, so a long occupied
    // row cannot turn into a run of identical embraces.
    i += 2;
  }
}

// Far seats come in one array for the whole ground. Partition it once so
// that a pitch-level camera can cull the terraces behind and beside it.
function blocks(far: Seats) {
  if (far.matrices.length < 1600) return [far];
  const routes = far.routes?.length === far.matrices.length ? far.routes : rowAisles(far.matrices);
  const groups = new Map<string, Seats>();
  far.matrices.forEach((m, i) => {
    const e = m.elements;
    const key = Math.floor(e[12] / 31) + "," + Math.floor(e[14] / 31);
    let block = groups.get(key);
    if (!block) groups.set(key, (block = seats()));
    block.matrices.push(m);
    block.routes!.push(routes[i]);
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
  const { material, gaze } = crowdMaterial(scene, map, rig.texture, home, away, sheet);
  const traffic: ReturnType<typeof aisleTraffic>[] = [];
  const simple = spectatorGeometry(false), detail = near.length ? spectatorGeometry() : null;
  const complexion = new T.Color();
  const scarves = seats();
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
      let pose = poseIndex(m.elements[12], m.elements[14], team, seed);
      // Keep neighbours from playing the very same take. The alternate
      // stays within its group of four, preserving exit and scarf eligibility.
      if (i && seat.getX(i - 1) === pose) pose ^= 1;
      seat.setXYZW(i, pose, team, seed, group.data[j + 3]);
      complexion.setHex(tint);
      skin.setXYZ(i, complexion.r, complexion.g, complexion.b);
    });
    pairSeats(group, seat);
    const routes = group.routes?.length === count ? group.routes : rowAisles(group.matrices);
    const aisle = aisleTraffic(seat, group.matrices, routes);
    traffic.push(aisle);
    for (let i = 0; i < count; i++) {
      if (!carriesScarf(seat.getX(i))) continue;
      scarves.matrices.push(group.matrices[i]);
      scarves.data.push(seat.getX(i), seat.getY(i), seat.getZ(i), seat.getW(i));
    }
    function mesh(source: T.BufferGeometry) {
      const geometry = new T.BufferGeometry().setIndex(source.index);
      for (const [name, attribute] of Object.entries(source.attributes)) geometry.setAttribute(name, attribute);
      geometry.setAttribute("seat", seat);
      geometry.setAttribute("travel", aisle.travel);
      geometry.setAttribute("stride", aisle.stride);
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
    const seatedRadius = flat.boundingSphere!.radius;
    for (const r of routes) flat.boundingSphere!.radius = Math.max(flat.boundingSphere!.radius,
      seatedRadius + Math.hypot(r.across, r.steps * 0.8, r.steps * r.rise));
    if (!eligible || !detail) return;
    const model = mesh(detail);
    model.instanceMatrix = flat.instanceMatrix;
    model.boundingSphere = flat.boundingSphere;
    model.visible = false;
    return { flat, model, priority: 0 };
  }
  if (far.matrices.length) for (const block of blocks(far)) section(block, false);
  const zones = near.map((group) => section(group, true)!);
  // A single optional batch for the whole ground. The vertex shader follows
  // both wrists from the same palette as the near and distant fans.
  let cloth: T.InstancedMesh | undefined;
  if (scarves.matrices.length) {
    const g = new T.PlaneGeometry(1, 1, 8, 1);
    const n = g.attributes.position.count;
    const part = new T.BufferAttribute(new Float32Array(n * 2), 2);
    for (let i = 0; i < n; i++) part.setY(i, 12);
    g.setAttribute("part", part);
    g.setAttribute("seat", new T.InstancedBufferAttribute(new Float32Array(scarves.data), 4));
    g.setAttribute("portrait", new T.BufferAttribute(new Float32Array(n * 4), 4));
    g.setAttribute("skin", new T.BufferAttribute(new Float32Array(n * 3), 3));
    g.setAttribute("travel", new T.BufferAttribute(new Float32Array(n * 4), 4));
    g.setAttribute("stride", new T.BufferAttribute(new Float32Array(n * 3), 3));
    cloth = new T.InstancedMesh(g, material, scarves.matrices.length);
    scarves.matrices.forEach((m, i) => cloth!.setMatrixAt(i, m));
    cloth.visible = false;
    cloth.frustumCulled = false;
    scene.add(cloth);
  }
  const matrix = new T.Matrix4(), frustum = new T.Frustum();
  const banners = terraceBanners(scene, [...near, far], [home, away]);
  return (time: number, team: number, age: number, camera: T.PerspectiveCamera, height: number, pulse?: Pulse, welcome = 0) => {
    for (const aisle of traffic) aisle.sample(pulse?.matchday);
    banners(pulse?.matchday);
    const view = pulse?.sightline;
    if (view) gaze.set(view.now.x, view.now.z, view.past.x, view.past.z);
    else gaze.set(0, 0, -1000, 0);
    const raised = rig.sample(time, pulse?.crowd ?? (team < 0 ? [] : [{ type: "goal", team, age, release: 1 }]), welcome, pulse?.matchday.teams);
    if (cloth) cloth.visible = raised;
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
