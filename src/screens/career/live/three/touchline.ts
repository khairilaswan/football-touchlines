import * as T from "three";
import type { DugoutStaff, MatchLook, MatchPlayer, MatchVisuals, Note, TeamSheet } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import { playerLevel, type Budget } from "./quality";
import type { Pulse } from "./atmosphere";
import { fitRig, identity } from "./identity";
import { athleteGeometry, skeleton, uniform } from "./athlete";
import { playerSurface } from "./playerSurface";
import { athleteSurface, type Outfit } from "./athleteSurface";
import type { ShirtFronts } from "./brand";
import type { AthleteArt } from "./athleteModel";
import { helperSpots } from "../deadBall";
import { gestureArm, gestureContact, palmReach, reachHand, shrug } from "./ik";
import { technicalCue, benchState, benchResponse, type Cue, type Response } from "./technicalArea";
import { ease } from "./motion";
import { benchPose, holdBoard } from "./touchlinePose";
import { followPath } from "./procession";
import { Blocks } from "./surfaces";
import type { TouchlineNpcSnapshot, TouchlineStaffNpc } from "./managerInteract";
import { dugoutStaffSeats, substituteSeat } from "./dugout";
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
  return { x: L / 2 + (team ? 1 : -1) * 9.5 + 0.05 * sin(0.65 * time + team), z: W + 2.47 };
}
export function fourthOfficialPosition(L: number, W: number) {
  return { x: L * 0.5, z: W + 2.85 };
}
export function assistantPosition(L: number, W: number, team: number) {
  return { x: L * 0.5 + (team === 1 ? 1 : -1) * 12.6, z: W + 2.95 };
}
export function ballBoyPositions(L: number, W: number) {
  return [L * 0.24, L * 0.76].map((x) => ({ x, z: W + 4.25, stoolTopY: 0.46 }));
}

function defaultBenchStaff(team: number): DugoutStaff[] {
  const base = -(2000 + team * 20);
  return [
    { id: base - 1, name: "Assistant Manager", role: "Assistant manager", station: "assistant" },
    { id: base - 2, name: "Head Physio", role: "Head physio", station: "physio" },
    { id: base - 3, name: "Performance Analyst", role: "Head performance analyst", station: "analyst" },
  ];
}

function createBallBoyStool(x: number, z: number, accentColour: string) {
  const group = new T.Group();
  const seatMat = new T.MeshStandardMaterial({ color: 0x1b2432, roughness: 0.78 });
  const trimMat = new T.MeshStandardMaterial({ color: new T.Color(accentColour), roughness: 0.55 });
  const frameMat = new T.MeshStandardMaterial({ color: 0x5c6878, metalness: 0.55, roughness: 0.36 });
  const footMat = new T.MeshStandardMaterial({ color: 0x11161e, roughness: 0.88 });

  // Cushioned folding-stool seat pad positioned flush with seated hip height (0.46m)
  const pad = new T.Mesh(new T.BoxGeometry(0.42, 0.065, 0.36), seatMat);
  pad.position.y = 0.43;
  const trimBand = new T.Mesh(new T.BoxGeometry(0.43, 0.022, 0.37), trimMat);
  trimBand.position.y = 0.405;
  group.add(pad, trimBand);

  // Crossed tubular steel folding legs (left & right X-frames) + crossbar + rubber feet
  const legGeo = new T.CylinderGeometry(0.015, 0.015, 0.5, 8);
  for (const sx of [-0.17, 0.17]) {
    const legA = new T.Mesh(legGeo, frameMat);
    legA.position.set(sx, 0.21, 0);
    legA.rotation.x = 0.46;
    const legB = new T.Mesh(legGeo, frameMat);
    legB.position.set(sx, 0.21, 0);
    legB.rotation.x = -0.46;
    group.add(legA, legB);
    for (const sz of [-0.13, 0.13]) {
      const foot = new T.Mesh(new T.CylinderGeometry(0.02, 0.022, 0.025, 8), footMat);
      foot.position.set(sx, 0.0125, sz);
      group.add(foot);
    }
  }
  const crossbar = new T.Mesh(new T.CylinderGeometry(0.013, 0.013, 0.36, 8), frameMat);
  crossbar.rotation.z = PI / 2;
  crossbar.position.y = 0.16;
  group.add(crossbar);

  group.position.set(x, 0, z);
  group.traverse((part) => {
    if (part instanceof T.Mesh) {
      part.receiveShadow = true;
      part.castShadow = part === pad;
    }
  });
  return group;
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
  benchStaff?: [DugoutStaff[], DugoutStaff[]],
  fronts?: ShirtFronts,
) {
  const updates: ((f: MatchFrame, pulse: Pulse, time: number, warming?: number[], mgr?: ManagerTouchlineContext) => void)[] = [];
  let cue: Cue | undefined;
  const benches: (ReturnType<typeof benchState> | undefined)[] = [];
  const dark = "#162234",
    trim = "#e3ecf4";
  const models: T.SkinnedMesh[] = [];
  const coaches: T.SkinnedMesh[] = [];
  const actors: { mesh: T.SkinnedMesh; style: number; level: number; scale: number; kit?: (pixels: number) => void }[] = [];
  const view = new T.Matrix4();
  const sight = new T.Frustum();
  function detail(camera: T.PerspectiveCamera, height: number) {
    if (!modelled) return;
    sight.setFromProjectionMatrix(view.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    const focal = height * 0.91 * camera.projectionMatrix.elements[5];
    for (const actor of actors) {
      const { mesh, style, scale } = actor;
      const bounds = mesh.boundingSphere!;
      const distance = camera.position.distanceTo(bounds.center);
      const visible = mesh.visible && sight.intersectsSphere(bounds);
      // A head may fill the view even if play is at the opposite end.
      const size = (focal * scale) / Math.max(1, distance);
      actor.kit?.(visible ? size : 0);
      const distant = size < (actor.level === 3 ? 28 : 23);
      const level = visible && !distant ? Math.max(0, playerLevel(size, budget.detail, actor.level)) : 3;
      if (actor.level !== level) {
        mesh.geometry = modelled.geometry(level, style);
        actor.level = level;
      }
      mesh.castShadow = budget.detail >= 2 && distance < 13 && mesh.visible;
    }
  }
  const props = createDugoutProps(scene, L, W, [colours[0] ?? "#2563eb", colours[1] ?? "#dc2626"]);
  const npcs: TouchlineNpcSnapshot = {
    subs: [],
    ballBoys: [],
    fourthOfficial: { x: L * 0.5, y: 1.55, z: W + 2.85 },
    assistants: [],
    staff: [],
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
    const outfit: Outfit = {
      shirt,
      trim: edge,
      pattern: player ? (club?.pattern ?? "plain") : "plain",
      shorts: dark,
      socks: dark,
      crest: club?.crest ?? null,
      keeper: false,
      official: false,
      tracksuit: true,
      // A warm-up top has the pattern of the shirt, but not its cut.
      details: player && club?.details && { pattern_colour: club.details.pattern_colour, pattern_edge: club.details.pattern_edge },
    };
    if (team !== undefined) outfit.front = fronts?.of(team, outfit, true);
    return outfit;
  }
  function body(profile: ReturnType<typeof identity>, player: MatchPlayer | undefined, coach: boolean, outfit: Outfit) {
    if (modelled) {
      const surface = athleteSurface(modelled, budget, wet, false);
      const style = surface.dress(player, profile, outfit);
      return { surface, bindBody: surface.bindBody, geometry: modelled.geometry(3, style), rig: skeleton(modelled.meta.config, modelled.meta.arms), style };
    }
    const atlas = uniform(coach ? budget.atlas : 192);
    atlas.dress(player, faces, profile, outfit.shirt, outfit.trim, dark, false);
    return {
      surface: playerSurface(atlas.map, budget, false, wet, !player),
      repaint: (p: MatchPlayer, look: ReturnType<typeof identity>) => atlas.dress(p, faces, look, outfit.shirt, outfit.trim, dark, false),
      bindBody: undefined,
      geometry: coach ? tracksuit! : player ? geometry(3) : crew!,
      rig: skeleton(),
      style: -1,
    };
  }
  function person(
    shirt: string,
    edge: string,
    player?: MatchPlayer,
    coach = false,
    team?: number,
    explicitId?: number,
    explicitLook?: MatchLook | null,
  ) {
    const resolvedId = player?.id ?? explicitId ?? seed--;
    const resolvedLook = player ? looks?.[player.id] : (explicitLook ?? undefined);
    let profile = identity(resolvedId, player, resolvedLook, modelled?.meta);
    const outfit = clothes(shirt, edge, player, team);
    const { surface, bindBody, geometry: shape, rig, style, repaint } = body(profile, player, coach, outfit);
    const { material, animate } = surface;
    const mesh = new T.SkinnedMesh(shape, material);
    const kit = bindBody?.(mesh);
    const b = rig.bones;
    const [root, spine, head] = b;
    mesh.add(root);
    mesh.bind(rig);
    mesh.boundingSphere = new T.Sphere(new T.Vector3(), 1.35);
    fitRig(mesh, profile, false, !!modelled);
    mesh.receiveShadow = budget.detail > 0;
    scene.add(mesh);
    models.push(mesh);
    const actor = { mesh, style, level: 3, scale: profile.scale, kit };
    if (modelled) actors.push(actor);
    // Exchange the owner of a seat in both directions on a replay seek.
    // Keep the same rig, material and texture budget as before the substitution.
    function occupant(next: MatchPlayer) {
      if (player === next) return;
      player = next;
      profile = identity(next.id, next, looks?.[next.id], modelled?.meta);
      actor.scale = profile.scale;
      if (modelled && "dress" in surface) {
        actor.style = surface.dress(next, profile, outfit);
        mesh.geometry = modelled.geometry(actor.level, actor.style);
      } else repaint?.(next, profile);
      fitRig(mesh, profile, false, !!modelled);
    }
    const fingers = "grip" in surface && surface.grip instanceof T.Vector2 ? surface.grip : undefined;
    function pose(x: number, z: number, yaw: number, t: number, seat: number, lift: number, look = 0, hold = 0, lookUp = 0, response?: Response, sway = 0) {
      const a = response?.body;
      const step = response?.step ?? 0;
      const across = (response?.appeal ?? 0) * (team ? 1 : -1);
      const y = T.MathUtils.lerp((profile.hips - 0.004) * profile.scale, 0.52 + 0.092 * profile.scale, seat);
      root.position.set(x, y - (a?.dip ?? 0) - 0.025 * step, z - 0.17 * step);
      mesh.boundingSphere!.center.copy(root.position);
      root.rotation.set(0, yaw, 0, "YXZ");
      const phase = profile.offset;
      const breath = sin(1.63 * t + phase);
      const lean = 0.035 + seat * (0.17 + 0.15 * sin(phase * 2.7) + 0.045 * sin(t * 0.52 + phase));
      const rise = 4 * seat * (1 - seat);
      spine.rotation.set(lean + 0.012 * breath + 0.2 * rise + 0.6 * (a?.lean ?? 0), 0.037 * sin(t + phase) + 0.23 * across, 0.027 * sin(phase) * seat);
      b[16].rotation.set(0.4 * (a?.lean ?? 0), (a?.twist ?? 0) + 0.22 * across, a?.roll ?? 0);
      b[17].rotation.set(0, 0, 0);
      // Counter the forward lean. Seated players glance up at a nearby
      // manager and periodically check play, instead of all staring at once.
      const attention = 0.22 * seat * sin(phase * 5.23 + 0.54 * t);
      const pitch = -lean + 0.026 * breath - seat * (0.05 + lookUp + 0.042 * sin(phase + t * 0.74));
      const gaze = T.MathUtils.lerp(look + attention, Math.sign(across) * 0.84, Math.abs(across)) * (1 - (response?.watch ?? 0));
      head.rotation.set(pitch + (a?.nod ?? 0) - 0.14 * rise, T.MathUtils.clamp(gaze + (a?.shake ?? 0), -0.95, 0.95), 0.03 * sin(t * 0.54 + phase), "XYZ");
      fingers?.set(0.1, 0.1);
      for (const i of [3, 9]) {
        const side = i === 3 ? -1 : 1;
        const clavicle = b[i === 3 ? 18 : 19];
        clavicle.rotation.set(0, 0, 0);
        b[i].rotation.set(-1.48 * seat, 0, 0.047 * side, "ZXY");
        b[i + 5].rotation.set(0, 0, 0);
        b[side === 1 ? 21 : 20].rotation.x = 0;
        b[i + 1].rotation.set(1.44 * seat, 0, 0);
        b[i + 2].rotation.set(0, 0, 0);
        b[i + 3].rotation.set(
          -0.28 * seat - 0.93 * hold,
          0.17 * side,
          side * (0.12 + lift * 2.41),
          "ZXY",
        );
        b[i + 4].rotation.set(-0.25 - 0.65 * seat - 0.89 * hold, 0, 0);
      }
      if (team !== undefined || seat > 0.5) benchPose(b, profile, seat, t, step, sway);
      if (team !== undefined) for (const side of [-1, 1]) {
        const arm = a?.arms[side === 1 ? 1 : 0];
        if (arm) gestureArm(b, side, arm, 1, fingers);
        shrug(b[side === 1 ? 19 : 18], b[side === 1 ? 12 : 6], side);
        if (arm) gestureContact(b, side, arm, 1, Boolean(player) || seat > 0 || !!response?.stand);
      }
      animate(t, profile.offset, 0, 0, 0, a?.joy ?? 0, a?.upset ?? 0, 0);
    }
    return { mesh, pose, get profile() { return profile; }, animate, occupant };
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
    replaced: boolean;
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
  // While the teams come out, the fourth official and two stewards wait beside the tunnel.
  let arriving = false;
  if (budget.detail)
    for (const side of [-1, 1]) {
      const steward = person("#e6fa31", trim);
      updates.push((_, __, t) => {
        steward.mesh.visible = arriving;
        if (arriving) steward.pose(L / 2 + side * 3.7, W + 4.95, PI - side * 0.75, t, 0, 0, side * 0.5 + 0.2 * sin(0.5 * t + side));
      });
    }
  updates.push((f, p, t, warming, mgr) => {
    if (arriving) {
      subBoard.visible = false;
      return fourth.pose(fourthPos.x + 3.05, W + 3.9, -0.62 * PI, t, 0, 0, 0.25 * sin(0.4 * t));
    }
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
    fourth.pose(fx, fz, PI, t, 0, liftAmt, lookYaw, activeSub ? 0.72 : 0.06);
    subBoard.visible = activeSub;
    if (activeSub) {
      subBoard.position.set(fx, 1.48, fz - 0.36);
      holdBoard(fourth.mesh.skeleton.bones, subBoard);
    }
    npcs.fourthOfficial.x = fx;
    npcs.fourthOfficial.y = 1.56;
    npcs.fourthOfficial.z = fz;
  });

  teams.forEach((team, i) => {
    const cx = L / 2 + (i ? 1 : -1) * 9.5;
    const inward = i === 1 ? -1 : 1;
    const outward = -inward;
    const teamProps = props.byTeam[i];
    const subCount = Math.min(15, team.bench.length);

    const coach = person(dark, colours[i], undefined, true, i);
    coaches[i] = coach.mesh;
    const strap = new T.Mesh(new T.CylinderGeometry(0.042, 0.04, 0.048, 12), new T.MeshStandardMaterial({ color: 0x131a21 }));
    const dial = new T.Mesh(new T.CylinderGeometry(0.024, 0.024, 0.012, 16), new T.MeshStandardMaterial({ color: 0x88b4c5, metalness: 0.52 }));
    const wrist = coach.mesh.skeleton.bones[7];
    strap.position.y = coach.mesh.skeleton.bones[8].position.y + 0.042;
    dial.rotation.z = Math.PI / 2;
    dial.position.x = -0.041;
    strap.add(dial);
    wrist.add(strap);
    updates.push((f, _pulse, t, _warming, mgr) => {
      const { x, z } = coachPosition(L, W, i, t);
      const response = benchResponse(cue, i, "manager", -100 - i, benches[i]);
      const isRivalTrespass = Boolean(mgr && mgr.side !== i && mgr.zone === "rival_zone");
      const lookYaw = computeNpcLookYaw(x, z, f.bm, f.bym, mgr && mgr.side !== i ? mgr : null, 8.5, isRivalTrespass);
      coach.pose(x, z, PI, t, 0, isRivalTrespass ? 0.25 : 0, lookYaw, 0.23 + 0.22 * sin(t * 0.64), 0, response, x - cx);
    });

    // Resolve real matchday backroom staff for this dugout (fallback to core trio for legacy replays)
    const roster = benchStaff?.[i] && benchStaff[i].length > 0 ? benchStaff[i] : defaultBenchStaff(i);
    const assistantMember = roster.find((s) => s.station === "assistant") ?? roster[0];
    const physioMember = roster.find((s) => s.station === "physio" && s !== assistantMember) ?? null;
    const analystMember = roster.find((s) => s.station === "analyst" && s !== assistantMember && s !== physioMember) ?? null;
    const extraCoaches = roster.filter((s) => s !== assistantMember && s !== physioMember && s !== analystMember);

    // 1. Assistant Manager beside the technical area with a tactics clipboard
    if (assistantMember) {
      const asst = person("#223247", colours[i], undefined, true, i, assistantMember.id, assistantMember.look);
      const asstBase = assistantPosition(L, W, i);
      const clipBoard = new T.Mesh(new T.BoxGeometry(0.24, 0.31, 0.024), new T.MeshLambertMaterial({ color: 0xe6edf5 }));
      clipBoard.position.set(asstBase.x + (i ? -0.18 : 0.18), 1.12, asstBase.z - 0.3);
      clipBoard.rotation.set(-0.55, 0, 0);
      scene.add(clipBoard);
      const grip = new T.Vector3();
      const asstEntry = { team: i, x: asstBase.x, y: 1.55, z: asstBase.z };
      npcs.assistants.push(asstEntry);
      const staffEntry: TouchlineStaffNpc = {
        team: i,
        staffId: assistantMember.id,
        name: assistantMember.name,
        role: assistantMember.role,
        station: "assistant",
        x: asstBase.x,
        y: 1.55,
        z: asstBase.z,
        seated: false,
      };
      npcs.staff!.push(staffEntry);
      updates.push((f, _pulse, t, _warming, mgr) => {
        const ax = asstBase.x + 0.044 * sin(0.4 * t + i * 2);
        const az = asstBase.z;
        const response = benchResponse(cue, i, "assistant", assistantMember.id, benches[i]);
        const lookYaw = computeNpcLookYaw(ax, az, f.bm, f.bym, mgr && mgr.side === i ? mgr : null, 7.5);
        asst.pose(ax, az, PI, t, 0, 0, lookYaw, 0.52, 0, response, ax - asstBase.x);
        clipBoard.position.set(ax + (i ? -0.18 : 0.18), 1.14, az - 0.3);
        const hand = i ? 12 : 6;
        const bones = asst.mesh.skeleton.bones;
        grip.set(i ? -0.12 : 0.12, -0.11, 0.025);
        clipBoard.localToWorld(grip);
        reachHand(bones[hand], bones[hand + 1], bones[hand + 2], grip, i ? 1 : -1, 1, true);
        asstEntry.x = ax;
        asstEntry.y = 1.55;
        asstEntry.z = az;
        staffEntry.x = ax;
        staffEntry.y = 1.55;
        staffEntry.z = az;
      });
    }

    // 2. Real Human Head Physio / Medic stationed beside the medical cooler box
    if (physioMember) {
      const physio = person("#dbe4ef", "#dc2626", undefined, true, i, physioMember.id, physioMember.look);
      const medBaseX = teamProps.physioBag.x + outward * 1.32;
      const medBaseZ = teamProps.physioBag.z - 0.14;
      const medPouch = new T.Group();
      const pouchBody = new T.Mesh(new T.BoxGeometry(0.24, 0.19, 0.11), new T.MeshLambertMaterial({ color: 0xb91c1c }));
      const pouchCrossV = new T.Mesh(new T.BoxGeometry(0.035, 0.1, 0.015), new T.MeshLambertMaterial({ color: 0xf8fafc }));
      pouchCrossV.position.z = -0.058;
      const pouchCrossH = new T.Mesh(new T.BoxGeometry(0.1, 0.035, 0.015), new T.MeshLambertMaterial({ color: 0xf8fafc }));
      pouchCrossH.position.z = -0.058;
      medPouch.add(pouchBody, pouchCrossV, pouchCrossH);
      medPouch.position.set(medBaseX + (i ? 0.24 : -0.24), 0.94, medBaseZ - 0.1);
      scene.add(medPouch);
      const medGrip = new T.Vector3();
      const staffEntry: TouchlineStaffNpc = {
        team: i,
        staffId: physioMember.id,
        name: physioMember.name,
        role: physioMember.role,
        station: "physio",
        x: medBaseX,
        y: 1.54,
        z: medBaseZ,
        seated: false,
      };
      npcs.staff!.push(staffEntry);
      updates.push((f, _pulse, t, _warming, mgr) => {
        const px = medBaseX + 0.034 * sin(0.32 * t + 1.1 + i);
        const pz = medBaseZ;
        const response = benchResponse(cue, i, "physio", physioMember.id, benches[i]);
        const lookYaw = computeNpcLookYaw(px, pz, f.bm, f.bym, mgr && mgr.side === i ? mgr : null, 7.0);
        physio.pose(px, pz, PI, t, 0, 0, lookYaw, 0.18, 0, response, px - medBaseX);
        medPouch.position.set(px + (i ? 0.23 : -0.23), 0.92 + 0.012 * sin(1.63 * t), pz - 0.12);
        const hand = i ? 6 : 12;
        const bones = physio.mesh.skeleton.bones;
        medGrip.set(0, 0.09, 0);
        medPouch.localToWorld(medGrip);
        palmReach(bones[hand], bones[hand + 1], bones[hand + 2], medGrip, i ? -1 : 1, 1);
        staffEntry.x = px;
        staffEntry.y = 1.54;
        staffEntry.z = pz;
      });
    }

    // 3. Real Human Performance Analyst stationed beside the live analyst monitor with a tablet
    if (analystMember) {
      const analyst = person("#1e293b", "#38bdf8", undefined, true, i, analystMember.id, analystMember.look);
      const anBaseX = teamProps.dugoutTablet.x + inward * 0.94;
      const anBaseZ = teamProps.dugoutTablet.z + 0.12;
      const handheld = new T.Group();
      const tabFrame = new T.Mesh(new T.BoxGeometry(0.25, 0.18, 0.018), new T.MeshLambertMaterial({ color: 0x0f172a }));
      const tabGlow = new T.Mesh(
        new T.PlaneGeometry(0.22, 0.15),
        new T.MeshBasicMaterial({ color: 0x38bdf8, toneMapped: false }),
      );
      tabGlow.position.z = 0.011;
      handheld.add(tabFrame, tabGlow);
      handheld.rotation.set(-0.72, inward * -0.25, 0);
      scene.add(handheld);
      const tabGrip = new T.Vector3();
      const staffEntry: TouchlineStaffNpc = {
        team: i,
        staffId: analystMember.id,
        name: analystMember.name,
        role: analystMember.role,
        station: "analyst",
        x: anBaseX,
        y: 1.54,
        z: anBaseZ,
        seated: false,
      };
      npcs.staff!.push(staffEntry);
      updates.push((f, _pulse, t, _warming, mgr) => {
        const ax = anBaseX + 0.034 * sin(0.28 * t + 2.4 + i);
        const az = anBaseZ;
        const response = benchResponse(cue, i, "analyst", analystMember.id, benches[i]);
        const lookYaw = computeNpcLookYaw(ax, az, f.bm, f.bym, mgr && mgr.side === i ? mgr : null, 7.0);
        analyst.pose(ax, az, PI + inward * 0.18, t, 0, 0, lookYaw, 0.48, 0, response, ax - anBaseX);
        handheld.position.set(ax + (i ? 0.16 : -0.16), 1.15, az - 0.32);
        const hand = i ? 6 : 12;
        const bones = analyst.mesh.skeleton.bones;
        tabGrip.set(0, -0.05, 0.015);
        handheld.localToWorld(tabGrip);
        reachHand(bones[hand], bones[hand + 1], bones[hand + 2], tabGrip, i ? -1 : 1, 1, true);
        staffEntry.x = ax;
        staffEntry.y = 1.54;
        staffEntry.z = az;
      });
    }

    // 4. Remaining Bench Coaches (First-team Coach, Set-piece, GK, Fitness) seated in spare dugout seats
    const freeSeatOffsets = dugoutStaffSeats(i, subCount, extraCoaches.length);
    extraCoaches.forEach((member, idx) => {
      const isGkCoach = /goalkeep/i.test(member.role);
      const jacket = isGkCoach ? "#143528" : "#1b2a3e";
      const accent = isGkCoach ? "#4ade80" : colours[i];
      const staffNpc = person(jacket, accent, undefined, true, i, member.id, member.look);
      const seatOffset = freeSeatOffsets[idx];
      const isSeated = seatOffset !== undefined;
      const baseX = isSeated ? cx + seatOffset : cx + outward * (5.55 + (idx - freeSeatOffsets.length) * 0.72);
      const baseZ = isSeated ? W + 4.34 : W + 3.85;
      const staffEntry: TouchlineStaffNpc = {
        team: i,
        staffId: member.id,
        name: member.name,
        role: member.role,
        station: "coach",
        x: baseX,
        y: isSeated ? 1.2 : 1.54,
        z: baseZ,
        seated: isSeated,
      };
      npcs.staff!.push(staffEntry);
      updates.push((f, _pulse, t, _warming, mgr) => {
        const response = benchResponse(cue, i, "coach", member.id, benches[i]);
        if (isSeated) {
          const stand = response?.stand ?? 0;
          const sz = baseZ - stand * 0.42;
          const watch = Math.atan2(baseX - f.bm, sz - f.bym);
          const glance = computeNpcLookYaw(baseX, sz, f.bm, f.bym, mgr && mgr.side === i ? mgr : null, 4.8);
          const interest = T.MathUtils.smoothstep(sin(t * 0.62 + staffNpc.profile.offset * 3.1), -0.45, 0.48);
          const lookYaw = T.MathUtils.lerp(watch, glance, interest);
          const distance = mgr && mgr.side === i ? Math.hypot(baseX - mgr.x, sz - mgr.z) : Infinity;
          const lookUp = interest * (1 - T.MathUtils.smoothstep(distance, 2, 4.6)) * Math.atan2(0.4, Math.max(distance, 1));
          staffNpc.pose(baseX, sz, PI, t, 1 - stand, 0, lookYaw, 0, lookUp, response);
          staffEntry.seated = stand < 0.5;
          staffEntry.x = baseX;
          staffEntry.y = 1.18 + stand * 0.34;
          staffEntry.z = sz;
        } else {
          const sx = baseX + 0.035 * sin(0.35 * t + idx);
          const lookYaw = computeNpcLookYaw(sx, baseZ, f.bm, f.bym, mgr && mgr.side === i ? mgr : null, 6.5);
          staffNpc.pose(sx, baseZ, PI, t, 0, 0, lookYaw, 0.14, 0, response, sx - baseX);
          staffEntry.x = sx;
          staffEntry.y = 1.54;
          staffEntry.z = baseZ;
        }
      });
    });

    // Never infer a future substitution from a saved replay.
    const rosterById = new Map([...team.starters, ...team.bench].map((p) => [p.id, p]));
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
        replaced: false,
      };
      subRecords.push(rec);
      updates.push((f, p, t, warming, mgr) => {
        const swap = p.returns.get(player.id);
        const here = swap ? rosterById.get(swap.id) : player;
        const since = swap ? (f.viewFrame - swap.frame) / f.fps : 0;
        const samePeriod = swap && swap.frame >= (benches[i]?.start ?? 0);
        // The incoming substitute vacates the seat. An injured player heads for treatment.
        rec.replaced = !!swap;
        sub.mesh.visible = !!here && !f.slots.includes(here.id) && !swap?.injured && (!samePeriod || since >= 3);
        if (!sub.mesh.visible) return;
        sub.occupant(here!);
        const called = swap ? -1 : warming?.indexOf(player.id) ?? -1;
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
          const response = benchResponse(cue, i, "sub", here!.id, benches[i], samePeriod ? since - 3 : undefined);
          const stand = response?.stand ?? 0;
          const x = L / 2 + (i ? 1 : -1) * 9.5 + substituteSeat(i, index, subCount);
          const sz = W + 4.34 - stand * 0.44;
          const watch = Math.atan2(x - f.bm, sz - f.bym);
          const glance = computeNpcLookYaw(x, sz, f.bm, f.bym, mgr && mgr.side === i ? mgr : null, 4.3);
          const interest = T.MathUtils.smoothstep(sin(t * 0.73 + sub.profile.offset * 3.73), -0.42, 0.47);
          const lookYaw = T.MathUtils.lerp(watch, glance, interest);
          const distance = mgr && mgr.side === i ? Math.hypot(x - mgr.x, sz - mgr.z) : Infinity;
          const lookUp = interest * (1 - T.MathUtils.smoothstep(distance, 2, 4.3)) * Math.atan2(0.4, Math.max(distance, 1));
          sub.pose(x, sz, PI, t, 1 - stand, 0, lookYaw, 0, lookUp, response);
          rec.x = x;
          rec.y = 1.18 + stand * 0.35;
          rec.z = sz;
          rec.warming = false;
        }
      });
    });
  });

  // Near-side ball attendants positioned along the touchline apron on pitchside folding stools
  const nearby: ReturnType<typeof person>[] = [];
  for (const bb of ballBoyPositions(L, W)) {
    const { x: bx, z: bz } = bb;
    nearby.push(person("#15949c", trim));
    const stool = createBallBoyStool(bx, bz + 0.04, colours[0] ?? "#15949c");
    scene.add(stool);
    const spareBall = new T.Mesh(new T.SphereGeometry(0.112, 12, 8), new T.MeshLambertMaterial({ color: 0xfafaf2 }));
    spareBall.position.set(bx + 0.38, 0.112, bz - 0.25);
    scene.add(spareBall);
    npcs.ballBoys.push({ x: bx, y: 1.25, z: bz });
  }
  // The rest stand round the pitch with a ball in hand, and throw it to whoever takes the restart.
  const round = new T.SphereGeometry(0.119, 14, 10),
    white = new T.MeshLambertMaterial({ color: 0xfafaf2 });
  const palm = new T.Vector3();
  helperSpots(L, W).forEach(({ x, z, seated }, index) => {
    if (seated ? index >= npcs.ballBoys.length : !budget.detail) return;
    const helper = seated ? nearby[index] : person("#15949c", trim);
    const held = new T.Mesh(round, white);
    held.castShadow = budget.detail >= 2;
    scene.add(held);
    const home = seated ? PI : Math.atan2(L / 2 - x, W / 2 - z);
    updates.push((f, _, t) => {
      const mine = f.helping?.index === index ? f.helping : undefined;
      const age = mine?.age ?? -9;
      const bearing = Math.atan2(f.bm - x, f.bym - z);
      // Turned to them from just before the throw until just after it.
      const aim = mine?.to ? Math.atan2(mine.to.x - x, mine.to.z - z) : home;
      const turned = mine ? ease((age + 1.3) / 0.5) * (1 - ease((age - 1.2) / 0.8)) : 0;
      const yaw = home + Math.atan2(sin(aim - home), Math.cos(aim - home)) * turned * (seated ? 0.35 : 1);
      const look = Math.atan2(sin(bearing - yaw), Math.cos(bearing - yaw));
      const stoop = mine?.rolled ? ease((age + 0.6) / 0.45) * (1 - ease((age - 0.15) / 0.6)) : 0;
      helper.pose(x, z, yaw, t, Number(seated), 0, look, 0.5);
      const b = helper.mesh.skeleton.bones;
      b[1].rotation.x += 0.72 * stoop;
      const load = ease((age + 0.5) / 0.32) * (1 - ease((age + 0.18) / 0.18)),
        go = ease((age + 0.18) / 0.18);
      const ahead = (seated ? 0.36 : 0.31) - 0.07 * load + 0.14 * go,
        up = (seated ? 0.86 : 1.0) - 0.24 * load + 0.1 * go - 0.6 * stoop;
      const dir = yaw + (seated ? turned * 0.65 * Math.atan2(sin(aim - home), Math.cos(aim - home)) : 0);
      held.position.set(x + sin(dir) * ahead, up, z + Math.cos(dir) * ahead);
      held.visible = !(age >= 0 && mine);
      const away = age >= 0 ? 1 - ease((age - 0.12) / 0.5) : 1;
      if (away <= 0) return;
      for (const side of [-1, 1]) {
        const at = side === 1 ? 12 : 6;
        palm.set(held.position.x + side * Math.cos(dir) * 0.115, up, held.position.z - side * sin(dir) * 0.115);
        reachHand(b[at], b[at + 1], b[at + 2], palm, side, away);
      }
    });
  });
  if (budget.detail) {
    const gear = new Blocks();
    for (const x of [L * 0.16, L * 0.84]) {
      const marshal = person("#e6fa31", trim);
      updates.push((_, __, t) => marshal.pose(x, -6.6, PI, t, 0, 0, 0.42 * sin(0.65 * t + x)));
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
  const step = (f: MatchFrame, pulse: Pulse, warming?: number[], realDt = 0.016, mgr?: ManagerTouchlineContext, walkout?: number, notes: readonly Note[] = []) => {
    arriving = walkout !== undefined;
    cue = arriving ? undefined : technicalCue(f, pulse, notes);
    for (let i = 0; i < 2; i++) benches[i] = arriving ? undefined : benchState(f, pulse, i);
    // The match clock stands still before kick-off, but people do not.
    const time = f.viewFrame / f.fps + (walkout ?? 0);
    for (const update of updates) update(f, pulse, time, warming, mgr);
    props.setZoneHighlight(mgr?.side ?? 0, mgr ? mgr.zone : null);
    props.step(realDt);
    npcs.subs.length = 0;
    for (const rec of subRecords) {
      if (!rec.mesh.visible || rec.replaced) continue;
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
  return { models, coaches, npcs, step, detail, kickBottle: props.kickBottle };
}
