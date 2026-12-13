import * as T from "three";
import type { MatchPlayer, MatchVisuals, TeamSheet } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import type { Budget } from "./quality";
import type { Pulse } from "./atmosphere";
import { fitRig, identity } from "./identity";
import { athleteGeometry, skeleton, uniform } from "./athlete";
import { playerSurface } from "./playerSurface";
import { followPath } from "./procession";
import { Blocks } from "./surfaces";

const { PI, sin, cos } = Math;
export function coachPosition(L: number, W: number, team: number, time: number) {
  return { x: L / 2 + (team ? 1 : -1) * 9.5 + 0.59 * sin(0.65 * time + team), z: W + 2.47 };
}
export function touchline(
  scene: T.Scene,
  L: number,
  W: number,
  teams: TeamSheet[],
  colours: string[],
  faces: HTMLImageElement,
  looks: MatchVisuals["looks"] | undefined,
  geometry: (level: number) => T.BufferGeometry,
  budget: Budget,
  wet: boolean,
) {
  const updates: ((f: MatchFrame, pulse: Pulse, time: number, warming?: number[]) => void)[] = [];
  const dark = "#162234",
    trim = "#e3ecf4";
  const models: T.SkinnedMesh[] = [];
  const tracksuit = athleteGeometry(budget.detail > 0 ? 1 : 2, true);
  const crew = budget.detail ? athleteGeometry(3, true) : tracksuit;
  let seed = -1000;
  function person(shirt: string, edge: string, player?: MatchPlayer, coach = false) {
    const profile = identity(player?.id ?? seed--, player, player && looks?.[player.id]);
    const atlas = uniform(coach ? budget.atlas : 192);
    atlas.dress(player, faces, profile, shirt, edge, dark, false);
    const { material, animate } = playerSurface(atlas.map, budget, false, wet, !player);
    const mesh = new T.SkinnedMesh(coach ? tracksuit : player ? geometry(3) : crew, material);
    const rig = skeleton(),
      b = rig.bones;
    const [root, spine, head] = b;
    mesh.add(root);
    mesh.bind(rig);
    mesh.boundingSphere = new T.Sphere(new T.Vector3(), 1.35);
    fitRig(mesh, profile, false);
    mesh.receiveShadow = budget.detail > 0;
    scene.add(mesh);
    models.push(mesh);
    function pose(x: number, z: number, yaw: number, t: number, seat: number, stride: number, lift: number, look = 0, hold = 0) {
      const phase = t * 9.3 + profile.offset;
      const gait = stride * sin(phase);
      const y = T.MathUtils.lerp(0.979 * profile.scale, 0.627, seat) + 0.045 * Math.abs(gait);
      root.position.set(x, y, z);
      mesh.boundingSphere!.center.copy(root.position);
      root.rotation.y = yaw;
      spine.rotation.set(0.035 + 0.1 * seat + 0.13 * stride, 0.055 * sin(t + profile.offset), 0.05 * gait);
      head.rotation.set(-0.05 + 0.055 * sin(t * 1.2 + profile.offset), T.MathUtils.clamp(look, -0.89, 0.89), 0);
      for (const i of [3, 9]) {
        const side = i === 3 ? -1 : 1;
        const step = gait * side;
        b[i].rotation.set(-1.48 * seat - 0.52 * step - 0.23 * stride, 0, 0.047 * side);
        b[i + 5].rotation.set(0, 0, 0);
        b[side === 1 ? 21 : 20].rotation.x = 0;
        b[i + 1].rotation.x = 1.44 * seat + stride * (0.5 + 0.43 * cos(phase) * side);
        b[i + 2].rotation.x = -0.18 * stride;
        b[i + 3].rotation.set(
          -0.28 * seat + 0.63 * step - 0.93 * hold - (player ? 1.86 * lift : 0),
          0.17 * side,
          side * (0.14 + lift * (player ? 0.041 : 2.41 + 0.17 * sin(t * 6 + profile.offset))),
        );
        b[i + 4].rotation.x = -0.25 - 0.65 * seat - 0.81 * stride - 0.89 * hold - (player ? 0.92 * lift : 0);
      }
      animate(t, profile.offset, stride, 0, 0, lift > 0.5, false, 0);
    }
    return { mesh, pose, profile, animate };
  }
  teams.forEach((team, i) => {
    const coach = person(dark, colours[i], undefined, true);
    updates.push((f, p, t) => {
      const { x, z } = coachPosition(L, W, i, t);
      const reacts = p.reaction === i ? p.energy : 0.09 * p.energy;
      coach.pose(x, z, PI, t, 0, 0, reacts, Math.atan2(x - f.bm, z - f.bym), 0.23 + 0.22 * sin(t * 0.64));
    });
    // Never infer a future substitution from a saved replay.
    team.bench.slice(0, 15).forEach((player, index) => {
      const sub = person(colours[i], team.kit_secondary, player);
      updates.push((f, p, t, warming) => {
        const called = warming?.indexOf(player.id) ?? -1;
        sub.mesh.visible = !f.slots.includes(player.id) && !p.used.has(player.id);
        if (!sub.mesh.visible) return;
        if (called >= 0) {
          const phase = t * 0.44 + called * 1.03;
          const dir = i ? 1 : -1;
          // Integral of the absolute speed along the shuttle. A warm-up
          // changes direction at the ends without running the legs backwards.
          const laps = Math.floor(phase / PI + 0.5);
          const distance = 6 * (2 * laps + (laps % 2 ? -1 : 1) * sin(phase));
          followPath(
            sub.mesh,
            sub.profile,
            L / 2 + dir * (L * 0.31 + 6 * sin(phase)),
            W + 2.68 + (called % 3) * 0.4,
            ((dir * PI) / 2) * Math.tanh(cos(phase) * 5),
            distance,
            2.64 * Math.abs(cos(phase)),
            true,
          );
          sub.animate(t, sub.profile.offset, Math.abs(cos(phase)), 0, 0, false, false, 0);
        } else {
          const enthusiasm = 0.5 + 0.5 * sin(player.id * 3.81);
          const stand = p.reaction === i ? T.MathUtils.smoothstep(p.energy, 0.1 + 0.38 * enthusiasm, 0.82 + 0.19 * enthusiasm) : 0;
          const x = L / 2 + (i ? 1 : -1) * 9.5 + 0.637 * (index - Math.floor(Math.min(15, team.bench.length) / 2));
          sub.pose(
            x,
            W + 4.34 - stand * 0.44,
            PI,
            t,
            1 - stand,
            0,
            stand * (0.45 + 0.53 * enthusiasm),
            Math.atan2(x - f.bm, W + 4 - f.bym),
          );
        }
      });
    });
  });
  if (budget.detail) {
    const gear = new Blocks();
    for (const x of [L * 0.16, L * 0.84]) {
      const marshal = person("#e6fa31", trim);
      updates.push((_, __, t) => marshal.pose(x, -6.6, PI, t, 0, 0, 0, 0.42 * sin(0.65 * t + x)));
      const attendant = person("#15949c", trim);
      const spare = new T.Mesh(new T.SphereGeometry(0.112, 12, 8), new T.MeshLambertMaterial({ color: 0xfafaf2 }));
      spare.position.set(x + 0.38, 0.112, -3.42);
      scene.add(spare);
      updates.push((f, _, t) => attendant.pose(x, -3.6, 0, t, 0, 0, 0, Math.atan2(f.bm - x, f.bym + 3.6)));
    }
    for (const x of [-3.65, L + 3.65]) {
      for (const z of [W * 0.24, W * 0.76]) {
        const press = person("#885037", trim);
        gear.add(x, 0.34, z, 0.42, 0.59, 0.43, 0x292d35);
        const camera = new T.Group();
        const lens = new T.Mesh(
          new T.CylinderGeometry(0.094, 0.073, 0.47, 12).rotateX(PI / 2),
          new T.MeshLambertMaterial({ color: 0xedeef2 }),
        );
        lens.position.z = 0.29;
        const body = new T.Mesh(new T.BoxGeometry(0.24, 0.17, 0.15), new T.MeshLambertMaterial({ color: 0x13151c }));
        const glass = new T.Mesh(
          new T.CylinderGeometry(0.096, 0.098, 0.075, 12).rotateX(PI / 2),
          new T.MeshPhongMaterial({ color: 0x122035 }),
        );
        glass.position.z = 0.51;
        camera.add(body, lens, glass);
        scene.add(camera);
        updates.push((f, _, t) => {
          const yaw = Math.atan2(f.bm - x, f.bym - z);
          press.pose(x, z, yaw, t, 1, 0, 0, 0, 1);
          camera.position.set(x + 0.33 * sin(yaw), 1.27, z + 0.33 * cos(yaw));
          camera.lookAt(f.bm, f.bz + 0.61, f.bym);
        });
      }
    }
    gear.build(scene, true);
  }
  const step = (f: MatchFrame, pulse: Pulse, warming?: number[]) => {
    for (const update of updates) update(f, pulse, f.viewFrame / f.fps, warming);
  };
  return { models, step };
}
