import * as T from "three";
import type { MatchPlayer, MatchVisuals, TeamSheet } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import type { Budget } from "./quality";
import type { Pulse } from "./atmosphere";
import { fitRig, identity } from "./identity";
import { athleteGeometry, skeleton, uniform } from "./athlete";
import { playerSurface } from "./playerSurface";
import { athleteSurface, type Outfit } from "./athleteSurface";
import type { AthleteArt } from "./athleteModel";
import { followPath } from "./procession";
import { Blocks } from "./surfaces";
import type { TouchlineNpcSnapshot } from "./managerInteract";
import { createDugoutProps } from "./dugoutProps";
import { computeNpcLookYaw, type ManagerZone } from "./touchlinePresence";

export interface ManagerTouchlineContext {
  x: number;
  z: number;
  side: number;
  zone: ManagerZone;
}

const { PI, sin, cos } = Math;
export function coachPosition(L: number, W: number, team: number, time: number) {
  return { x: L / 2 + (team ? 1 : -1) * 9.5 + 0.59 * sin(0.65 * time + team), z: W + 2.47 };
}
export function fourthOfficialPosition(L: number, W: number) {
  return { x: L * 0.5, z: W + 2.85 };
}
export function assistantPosition(L: number, W: number, team: number) {
  return { x: L * 0.5 + (team === 1 ? 1 : -1) * 12.6, z: W + 2.95 };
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
  modelled?: AthleteArt,
  outfits?: Outfit[],
) {
  const updates: ((f: MatchFrame, pulse: Pulse, time: number, warming?: number[], mgr?: ManagerTouchlineContext) => void)[] = [];
  const dark = "#162234",
    trim = "#e3ecf4";
  const models: T.SkinnedMesh[] = [];
  const coaches: T.SkinnedMesh[] = [];
  const props = createDugoutProps(scene, L, W, [colours[0] ?? "#2563eb", colours[1] ?? "#dc2626"]);
  const npcs: TouchlineNpcSnapshot = {
    subs: [],
    ballBoys: [],
    fourthOfficial: { x: L * 0.5, y: 1.55, z: W + 2.85 },
    assistants: [],
    dugoutProps: props.byTeam,
  };
  // The code-built body is the fallback when the MakeHuman athlete did not load.
  const tracksuit = modelled ? undefined : athleteGeometry(budget.detail > 0 ? 1 : 2, true);
  const crew = modelled || !budget.detail ? tracksuit : athleteGeometry(3, true);
  let seed = -1000;
  // Everyone on the touchline wears long sleeves and trousers: the subs a
  // warm-up top in the club shirt, the staff a plain jacket.
  function clothes(shirt: string, edge: string, player?: MatchPlayer, team?: number): Outfit {
    const club = team === undefined ? undefined : outfits?.[team];
    return {
      shirt,
      trim: edge,
      pattern: player ? (club?.pattern ?? "plain") : "plain",
      shorts: dark,
      socks: dark,
      crest: club?.crest ?? null,
      keeper: false,
      official: false,
      tracksuit: true,
    };
  }
  function body(profile: ReturnType<typeof identity>, player: MatchPlayer | undefined, coach: boolean, outfit: Outfit) {
    if (modelled) {
      const surface = athleteSurface(modelled, budget, wet);
      const style = surface.dress(player, profile, outfit);
      const level = coach ? (budget.detail > 0 ? 1 : 2) : 3;
      return { surface, geometry: modelled.geometry(level, style), rig: skeleton(modelled.meta.config) };
    }
    const atlas = uniform(coach ? budget.atlas : 192);
    atlas.dress(player, faces, profile, outfit.shirt, outfit.trim, dark, false);
    return {
      surface: playerSurface(atlas.map, budget, false, wet, !player),
      geometry: coach ? tracksuit! : player ? geometry(3) : crew!,
      rig: skeleton(),
    };
  }
  function person(shirt: string, edge: string, player?: MatchPlayer, coach = false, team?: number) {
    const profile = identity(player?.id ?? seed--, player, player && looks?.[player.id], modelled?.meta);
    const { surface, geometry: shape, rig } = body(profile, player, coach, clothes(shirt, edge, player, team));
    const { material, animate } = surface;
    const mesh = new T.SkinnedMesh(shape, material);
    const b = rig.bones;
    const [root, spine, head] = b;
    mesh.add(root);
    mesh.bind(rig);
    mesh.boundingSphere = new T.Sphere(new T.Vector3(), 1.35);
    fitRig(mesh, profile, false, !!modelled);
    mesh.receiveShadow = budget.detail > 0;
    scene.add(mesh);
    models.push(mesh);
    function pose(x: number, z: number, yaw: number, t: number, seat: number, lift: number, look = 0, hold = 0) {
      const y = T.MathUtils.lerp(0.979 * profile.scale, 0.627, seat);
      root.position.set(x, y, z);
      mesh.boundingSphere!.center.copy(root.position);
      root.rotation.y = yaw;
      spine.rotation.set(0.035 + 0.1 * seat, 0.055 * sin(t + profile.offset), 0);
      head.rotation.set(-0.05 + 0.055 * sin(t * 1.2 + profile.offset), T.MathUtils.clamp(look, -0.89, 0.89), 0);
      for (const i of [3, 9]) {
        const side = i === 3 ? -1 : 1;
        b[i].rotation.set(-1.48 * seat, 0, 0.047 * side);
        b[i + 5].rotation.set(0, 0, 0);
        b[side === 1 ? 21 : 20].rotation.x = 0;
        b[i + 1].rotation.x = 1.44 * seat;
        b[i + 2].rotation.set(0, 0, 0);
        b[i + 3].rotation.set(
          -0.28 * seat - 0.93 * hold - (player ? 1.86 * lift : 0),
          0.17 * side,
          side * (0.14 + lift * (player ? 0.041 : 2.41 + 0.17 * sin(t * 6 + profile.offset))),
        );
        b[i + 4].rotation.x = -0.25 - 0.65 * seat - 0.89 * hold - (player ? 0.92 * lift : 0);
      }
      animate(t, profile.offset, 0, 0, 0, lift > 0.5, false, 0);
    }
    return { mesh, pose, profile, animate };
  }
  const subRecords: {
    team: number;
    playerId: number;
    name: string;
    number: number;
    position: string;
    mesh: T.SkinnedMesh;
    x: number;
    y: number;
    z: number;
    warming: boolean;
  }[] = [];

  // Fourth Official at halfway between both dugouts, holding an illuminated sub board
  const fourth = person("#111827", "#facc15", undefined, true);
  const fourthPos = fourthOfficialPosition(L, W);
  const subNumById = new Map<number, number>();
  for (const t of teams) {
    for (const p of t.bench) subNumById.set(p.id, p.number);
    for (const p of t.starters) subNumById.set(p.id, p.number);
  }
  const ledCanvas = document.createElement("canvas");
  ledCanvas.width = 128;
  ledCanvas.height = 64;
  const ledCtx = ledCanvas.getContext("2d");
  const ledTex = new T.CanvasTexture(ledCanvas);
  ledTex.colorSpace = T.SRGBColorSpace;
  let lastLedKey = "";
  const paintLedBoard = (offLabel: string, onLabel: string) => {
    const key = `${offLabel}:${onLabel}`;
    if (key === lastLedKey || !ledCtx) return;
    lastLedKey = key;
    ledCtx.fillStyle = "#09111c";
    ledCtx.fillRect(0, 0, 128, 64);
    ledCtx.fillStyle = "#ef4444";
    ledCtx.font = "900 34px monospace";
    ledCtx.textAlign = "center";
    ledCtx.textBaseline = "middle";
    ledCtx.fillText(offLabel, 34, 34);
    ledCtx.fillStyle = "#4ade80";
    ledCtx.fillText(onLabel, 94, 34);
    ledTex.needsUpdate = true;
  };
  paintLedBoard("--", "--");
  const subBoard = new T.Group();
  const boardFrame = new T.Mesh(new T.BoxGeometry(0.56, 0.3, 0.045), new T.MeshLambertMaterial({ color: 0x161c26 }));
  const boardFace = new T.Mesh(
    new T.PlaneGeometry(0.48, 0.22),
    new T.MeshBasicMaterial({ map: ledTex, toneMapped: false }),
  );
  boardFace.position.z = 0.025;
  const boardBack = new T.Mesh(
    new T.PlaneGeometry(0.48, 0.22),
    new T.MeshBasicMaterial({ map: ledTex, toneMapped: false }),
  );
  boardBack.rotation.y = PI;
  boardBack.position.z = -0.025;
  subBoard.add(boardFrame, boardFace, boardBack);
  subBoard.position.set(fourthPos.x, 1.18, fourthPos.z - 0.34);
  scene.add(subBoard);
  updates.push((f, p, t, warming, mgr) => {
    const sway = 0.16 * sin(0.45 * t);
    const fx = fourthPos.x + sway;
    const fz = fourthPos.z;
    const activeSub = (warming?.length ?? 0) > 0;
    if (activeSub && warming) {
      const num = subNumById.get(warming[0]);
      if (num != null) paintLedBoard("--", String(num).padStart(2, "0"));
    } else {
      paintLedBoard("--", "--");
    }
    const watchMgr = Boolean(mgr && (mgr.zone === "straying" || mgr.zone === "rival_zone"));
    const lookYaw = computeNpcLookYaw(fx, fz, f.bm, f.bym, mgr, 9.5, watchMgr);
    const liftAmt = activeSub ? 0.32 : watchMgr ? 0.22 : 0.05 * p.energy;
    fourth.pose(fx, fz, PI, t, 0, liftAmt, lookYaw, activeSub ? 0.72 : 0.38);
    subBoard.position.set(fx, activeSub ? 1.56 : 1.14, fz - 0.34);
    subBoard.rotation.y = Math.atan2(f.bm - fx, f.bym - fz) * 0.2;
    npcs.fourthOfficial.x = fx;
    npcs.fourthOfficial.y = 1.56;
    npcs.fourthOfficial.z = fz;
  });

  teams.forEach((team, i) => {
    const coach = person(dark, colours[i], undefined, true, i);
    coaches[i] = coach.mesh;
    updates.push((f, p, t, _warming, mgr) => {
      const { x, z } = coachPosition(L, W, i, t);
      const reacts = p.reaction === i ? p.energy : 0.09 * p.energy;
      const isRivalTrespass = Boolean(mgr && mgr.side !== i && mgr.zone === "rival_zone");
      const lookYaw = computeNpcLookYaw(x, z, f.bm, f.bym, mgr && mgr.side !== i ? mgr : null, 8.5, isRivalTrespass);
      coach.pose(x, z, PI, t, 0, isRivalTrespass ? Math.max(reacts, 0.25) : reacts, lookYaw, 0.23 + 0.22 * sin(t * 0.64));
    });

    // Assistant Manager beside the technical area with a tactics clipboard
    const asst = person("#223247", colours[i], undefined, true, i);
    const asstBase = assistantPosition(L, W, i);
    const clipBoard = new T.Mesh(new T.BoxGeometry(0.24, 0.31, 0.024), new T.MeshLambertMaterial({ color: 0xe6edf5 }));
    clipBoard.position.set(asstBase.x + (i ? -0.18 : 0.18), 1.12, asstBase.z - 0.3);
    clipBoard.rotation.set(-0.55, 0, 0);
    scene.add(clipBoard);
    const asstEntry = { team: i, x: asstBase.x, y: 1.55, z: asstBase.z };
    npcs.assistants.push(asstEntry);
    updates.push((f, p, t, _warming, mgr) => {
      const ax = asstBase.x + 0.22 * sin(0.4 * t + i * 2);
      const az = asstBase.z;
      const reacts = p.reaction === i ? p.energy * 0.6 : 0.06 * p.energy;
      const lookYaw = computeNpcLookYaw(ax, az, f.bm, f.bym, mgr && mgr.side === i ? mgr : null, 7.5);
      asst.pose(ax, az, PI, t, 0, reacts, lookYaw, 0.52);
      clipBoard.position.set(ax + (i ? -0.18 : 0.18), 1.14, az - 0.3);
      asstEntry.x = ax;
      asstEntry.y = 1.55;
      asstEntry.z = az;
    });

    // Never infer a future substitution from a saved replay.
    team.bench.slice(0, 15).forEach((player, index) => {
      const sub = person(colours[i], outfits?.[i]?.trim ?? team.kit_secondary, player, false, i);
      const rec = {
        team: i,
        playerId: player.id,
        name: player.name,
        number: player.number,
        position: player.natural_position,
        mesh: sub.mesh,
        x: L / 2 + (i ? 1 : -1) * 9.5,
        y: 1.25,
        z: W + 4.34,
        warming: false,
      };
      subRecords.push(rec);
      updates.push((f, p, t, warming, mgr) => {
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
          const sx = L / 2 + dir * (L * 0.31 + 6 * sin(phase));
          const sz = W + 2.68 + (called % 3) * 0.4;
          followPath(
            sub.mesh,
            sub.profile,
            sx,
            sz,
            ((dir * PI) / 2) * Math.tanh(cos(phase) * 5),
            distance,
            2.64 * Math.abs(cos(phase)),
            true,
          );
          sub.animate(t, sub.profile.offset, Math.abs(cos(phase)), 0, 0, false, false, 0);
          rec.x = sx;
          rec.y = 1.5;
          rec.z = sz;
          rec.warming = true;
        } else {
          const enthusiasm = 0.5 + 0.5 * sin(player.id * 3.81);
          const stand = p.reaction === i ? T.MathUtils.smoothstep(p.energy, 0.1 + 0.38 * enthusiasm, 0.82 + 0.19 * enthusiasm) : 0;
          const x = L / 2 + (i ? 1 : -1) * 9.5 + 0.637 * (index - Math.floor(Math.min(15, team.bench.length) / 2));
          const sz = W + 4.34 - stand * 0.44;
          const lookYaw = computeNpcLookYaw(x, W + 4, f.bm, f.bym, mgr && mgr.side === i ? mgr : null, 5.5);
          sub.pose(
            x,
            sz,
            PI,
            t,
            1 - stand,
            stand * (0.45 + 0.53 * enthusiasm),
            lookYaw,
          );
          rec.x = x;
          rec.y = 1.18 + stand * 0.35;
          rec.z = sz;
          rec.warming = false;
        }
      });
    });
  });

  // Near-side ball attendants positioned along the touchline apron outside the dugout shelters
  for (const bx of [L * 0.24, L * 0.76]) {
    const bz = W + 4.25;
    const nearBallBoy = person("#15949c", trim);
    const spareBall = new T.Mesh(new T.SphereGeometry(0.112, 12, 8), new T.MeshLambertMaterial({ color: 0xfafaf2 }));
    spareBall.position.set(bx + 0.38, 0.112, bz - 0.25);
    scene.add(spareBall);
    npcs.ballBoys.push({ x: bx, y: 1.25, z: bz });
    updates.push((f, _, t) => nearBallBoy.pose(bx, bz, PI, t, 1, 0, Math.atan2(bx - f.bm, bz - f.bym)));
  }
  if (budget.detail) {
    const gear = new Blocks();
    for (const x of [L * 0.16, L * 0.84]) {
      const marshal = person("#e6fa31", trim);
      updates.push((_, __, t) => marshal.pose(x, -6.6, PI, t, 0, 0, 0.42 * sin(0.65 * t + x)));
      const attendant = person("#15949c", trim);
      const spare = new T.Mesh(new T.SphereGeometry(0.112, 12, 8), new T.MeshLambertMaterial({ color: 0xfafaf2 }));
      spare.position.set(x + 0.38, 0.112, -3.42);
      scene.add(spare);
      updates.push((f, _, t) => attendant.pose(x, -3.6, 0, t, 0, 0, Math.atan2(f.bm - x, f.bym + 3.6)));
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
          press.pose(x, z, yaw, t, 1, 0, 0, 1);
          camera.position.set(x + 0.33 * sin(yaw), 1.27, z + 0.33 * cos(yaw));
          camera.lookAt(f.bm, f.bz + 0.61, f.bym);
        });
      }
    }
    gear.build(scene, true);
  }
  const step = (f: MatchFrame, pulse: Pulse, warming?: number[], realDt = 0.016, mgr?: ManagerTouchlineContext) => {
    for (const update of updates) update(f, pulse, f.viewFrame / f.fps, warming, mgr);
    props.setZoneHighlight(mgr?.side ?? 0, mgr ? mgr.zone : null);
    props.step(realDt);
    npcs.subs.length = 0;
    for (const rec of subRecords) {
      if (!rec.mesh.visible) continue;
      npcs.subs.push({
        team: rec.team,
        playerId: rec.playerId,
        name: rec.name,
        number: rec.number,
        position: rec.position,
        x: rec.x,
        y: rec.y,
        z: rec.z,
        warming: rec.warming,
      });
    }
  };
  return { models, coaches, npcs, step, kickBottle: props.kickBottle };
}
