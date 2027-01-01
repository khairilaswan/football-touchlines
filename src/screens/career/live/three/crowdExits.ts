import * as T from "three";
import type { Matchday } from "../../../../matchday";
import type { Departure } from "../../../../terrace";
import { exitRank } from "./crowdPoses";

export type Aisle = { across: number; steps: number; rise: number; turn: number; tunnel?: boolean };
const { smoothstep, clamp } = T.MathUtils;
export const walkFrames = 16;

/** Travel distance determines gait. A recall is possible while walking
 * to the exit, never once the supporter has passed through it. */
export function walkToExit(route: Aisle, elapsed: number, recall?: number) {
  const across = Math.abs(route.across), steps = Math.abs(route.steps);
  const aisle = 0.92 + across / 0.94;
  const landing = aisle + steps * 0.93;
  const exit = landing + (route.tunnel ? 3.92 : 1.25);
  const returning = recall !== undefined && recall >= 0 && recall < exit - 1.25 && elapsed >= recall;
  const back = returning ? smoothstep(elapsed - recall, 0.45, 1.45) : 0;
  const t = returning ? recall - Math.max(0, elapsed - recall - 1.45) : elapsed;
  if (t <= 0) return;
  if (t >= exit) return { gone: true } as const;
  const move = smoothstep(t, 0, 0.89);
  const along = clamp((t - 0.92) * 0.94, 0, across);
  const stair = clamp((t - aisle) / 0.93, 0, steps);
  const climb = Math.floor(stair) + smoothstep(stair % 1, 0.08, 0.94);
  const end = route.tunnel ? 0 : smoothstep(t, exit - 1.15, exit);
  const side = Math.sign(route.across);
  const bend = smoothstep(t, aisle - 0.35, aisle + 0.35);
  // In procedural stands the opening is beside the stairs. Turn across
  // the landing and walk through it at full height, behind the concrete.
  let heading = side * Math.PI * 0.5 * (1 - bend) + (route.steps > 0 ? side * Math.PI : 0) * bend;
  let cross = 0, depth = 0;
  if (route.tunnel) {
    const edge = smoothstep(t, landing - 0.26, landing + 0.32);
    const enter = smoothstep(t, landing + 1.63, landing + 2.32);
    heading = heading * (1 - edge) + Math.PI * ((route.steps > 0 ? 1.5 : -0.5) * edge - 0.5 * enter);
    cross = clamp(t - landing, 0, 1.91);
    depth = Math.max(0, t - landing - 1.91);
  }
  const yaw = (heading + back * Math.PI) * move;
  const x = along * side - cross;
  const z = 0.28 * move - Math.sign(route.steps) * stair * 0.8 - end * 0.68 - depth;
  const angle = -route.turn;
  const phase = (along + cross + depth) / 1.04 + stair + 0.45 * end;
  return { gone: false, x: x * Math.cos(angle) + z * Math.sin(angle),
    y: Math.sign(route.steps) * climb * route.rise - end * 0.85, z: z * Math.cos(angle) - x * Math.sin(angle),
    yaw: yaw + angle * move, move, phase: phase - Math.floor(phase), size: 1 - end } as const;
}

// Seat tables without aisle metadata are stored in row order. Walk to the
// nearest break in that row, then take the steps towards the concourse.
export function rowAisles(matrices: T.Matrix4[]) {
  const routes: Aisle[] = [];
  for (let first = 0; first < matrices.length;) {
    let last = first;
    while (last + 1 < matrices.length) {
      const a = matrices[last].elements, b = matrices[last + 1].elements;
      if (Math.abs(a[13] - b[13]) > 0.16 || Math.hypot(a[12] - b[12], a[14] - b[14]) > 1.53 ||
          Math.abs((b[12] - a[12]) * a[8] + (b[14] - a[14]) * a[10]) > 0.33) break;
      last++;
    }
    for (let i = first; i <= last; i++) {
      const start = matrices[i].elements;
      const near = i - first < last - i ? first : last;
      const edge = matrices[near].elements, far = matrices[near === first ? last : first].elements;
      const dx = (edge[12] - start[12]) * start[10] - (edge[14] - start[14]) * start[8];
      const sign = Math.sign((edge[12] - far[12]) * start[10] - (edge[14] - far[14]) * start[8]) || 1;
      routes.push({ across: dx + sign * 0.83, steps: 5, rise: 0.36, turn: 0 });
    }
    first = last + 1;
  }
  return routes;
}

type Walker = { index: number; rank: number; route: Aisle; scaleX: number; scaleY: number };
function departureAt(trips: Departure[], rank: number) {
  let lo = 0, hi = trips.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (trips[mid].to < rank) lo = mid + 1;
    else hi = mid;
  }
  const leg = trips[lo];
  const start = leg.start + (rank - leg.from) / (leg.to - leg.from) * (leg.end - leg.start);
  return { start, recall: leg.recall };
}

export function aisleTraffic(seat: T.InstancedBufferAttribute, matrices: T.Matrix4[], routes: Aisle[]) {
  const travel = new T.InstancedBufferAttribute(new Float32Array(seat.count * 4), 4).setUsage(T.DynamicDrawUsage);
  const stride = new T.InstancedBufferAttribute(new Float32Array(seat.count * 3), 3).setUsage(T.DynamicDrawUsage);
  const queues: [Walker[], Walker[]] = [[], []];
  for (let i = 0; i < seat.count; i++) {
    const rank = exitRank(seat.getZ(i)) + 0.0001;
    if (rank > 0.35) continue;
    const e = matrices[i].elements;
    queues[seat.getY(i)].push({ rank, index: i, route: routes[i], scaleX: Math.hypot(e[0], e[2]), scaleY: e[5] });
  }
  for (const q of queues) q.sort((a, b) => a.rank - b.rank);
  const done = [0, 0], begun = [0, 0];
  let previous = -1;
  function sample(day?: Matchday) {
    const now = day?.teams[0].seconds ?? 0;
    if (now === previous) return;
    let changed = false;
    for (const side of [0, 1]) {
      const q = queues[side], limit = day?.departures[side] ?? 0;
      if (now < previous) {
        for (let i = 0; i < begun[side]; i++) stride.setXYZ(q[i].index, 0, 0, 0);
        changed ||= begun[side] > 0;
        done[side] = begun[side] = 0;
      }
      // Once a walk has finished, leave its final state in GPU memory.
      for (let i = done[side]; day && i < q.length && q[i].rank <= limit; i++) {
        const { rank, index, route, scaleX, scaleY } = q[i];
        const { start, recall } = departureAt(day.journeys[side], rank);
        const pose = walkToExit(route, now - start, recall === undefined ? undefined : recall - start);
        if (!pose || pose.gone) {
          stride.setXYZ(index, pose ? -1 : 0, 0, 0);
          if (i === done[side] && now > start) done[side]++;
        } else {
          travel.setXYZW(index, pose.x / scaleX, pose.y / scaleY, pose.z, pose.yaw);
          stride.setXYZ(index, pose.move, pose.phase, pose.size);
        }
        begun[side] = i + 1;
        changed = true;
      }
    }
    previous = now;
    if (changed) travel.needsUpdate = stride.needsUpdate = true;
  }
  return { travel, stride, sample };
}
