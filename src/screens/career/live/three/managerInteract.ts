import * as T from "three";
import type { ConfrontTarget, DugoutStaffStation, Id, TeamSheet } from "../../../../types";
import type { MatchActors, MatchFrame } from "../matchFrame";
import { assistantPosition, coachPosition, fourthOfficialPosition } from "./touchline";
import { dugoutPropPositions, type TeamDugoutProps } from "./dugoutProps";

export { assistantPosition, dugoutPropPositions, fourthOfficialPosition };

export type InteractableKind =
  | "sub"
  | "staff"
  | "fourth_official"
  | "linesman"
  | "referee"
  | "their_manager"
  | "their_bench"
  | "our_fans"
  | "their_fans"
  | "ball_boys"
  | "pitch_player"
  | "tactics_board"
  | "dugout_tablet"
  | "manager_seat"
  | "water_crate"
  | "physio_bag"
  | "tv_camera";

export interface WorldInteractable {
  id: string;
  kind: InteractableKind;
  label: string;
  role: string;
  x: number;
  y: number;
  z: number;
  /** Maximum metres from Manager POV eye at which this NPC can be targeted. */
  maxDist: number;
  /** Optional angular half-cone in radians (defaults by kind). */
  maxAngle?: number;
  /** Mapped backend ConfrontTarget for officials, rival bench, fans, and ball boys. */
  confrontTarget?: ConfrontTarget;
  /** Player ID for bench subs and on-pitch players. */
  playerId?: Id;
  /** Staff ID for individual bench staff humans (assistant, physio, analyst, coaches). */
  staffId?: Id;
  /** Station hint for individual bench staff humans. */
  staffStation?: DugoutStaffStation;
  /** True when a bench sub is currently warming up on the touchline. */
  warming?: boolean;
  /** Shirt number when applicable. */
  number?: number;
  /** Natural position label when applicable. */
  position?: string;
}

export interface FocusedInteractable {
  target: WorldInteractable;
  distance: number;
  /** Normalized viewport coordinates [0..1] for subtle HUD reticle/marker projection. */
  screenX: number;
  screenY: number;
}

export interface TouchlineStaffNpc {
  team: number;
  staffId: Id;
  name: string;
  role: string;
  station: DugoutStaffStation;
  x: number;
  y: number;
  z: number;
  seated: boolean;
}

export interface TouchlineNpcSnapshot {
  subs: { team: number; playerId: Id; name: string; number: number; position: string; x: number; y: number; z: number; warming: boolean }[];
  ballBoys: { x: number; y: number; z: number }[];
  fourthOfficial: { x: number; y: number; z: number };
  assistants: { team: number; x: number; y: number; z: number }[];
  staff?: TouchlineStaffNpc[];
  dugoutProps?: [TeamDugoutProps, TeamDugoutProps];
}

/**
 * Builds the full spatial list of Phase 1 interactable NPCs around the manager
 * from the live 3D scene state and match frame.
 */
export function buildMatchInteractables(
  f: Pick<MatchFrame, "L" | "W" | "slots" | "coords" | "viewFrame" | "fps">,
  actors: Pick<MatchActors, "officials">,
  teams: [TeamSheet, TeamSheet],
  userSide: number,
  people: Map<Id, { name: string; number: number; natural_position: string }>,
  touchlineNpcs: TouchlineNpcSnapshot,
): WorldInteractable[] {
  const side = userSide === 1 ? 1 : 0;
  const oppSide = 1 - side;
  const { L, W } = f;
  const time = f.viewFrame / f.fps;
  const out: WorldInteractable[] = [];

  // 1. Fourth Official (at halfway between the dugouts)
  out.push({
    id: "confront:fourth_official",
    kind: "fourth_official",
    label: "Fourth Official",
    role: "Match Official",
    x: touchlineNpcs.fourthOfficial.x,
    y: touchlineNpcs.fourthOfficial.y,
    z: touchlineNpcs.fourthOfficial.z,
    maxDist: 28,
    maxAngle: 0.28,
    confrontTarget: "fourth_official",
  });

  // 2. Your Bench Staff humans (Assistant Manager, Physio/Medic, Analyst, Coaches)
  const myStaff = (touchlineNpcs.staff ?? []).filter((s) => s.team === side);
  if (myStaff.length > 0) {
    for (const st of myStaff) {
      out.push({
        id: `staff:${st.staffId}`,
        kind: "staff",
        label: st.name,
        role: st.role,
        x: st.x,
        y: st.y,
        z: st.z,
        maxDist: st.seated ? 20 : 24,
        maxAngle: st.seated ? 0.22 : 0.26,
        staffId: st.staffId,
        staffStation: st.station,
      });
    }
  } else {
    const myAssistant = touchlineNpcs.assistants.find((a) => a.team === side);
    if (myAssistant) {
      out.push({
        id: "staff:assistant",
        kind: "staff",
        label: "Assistant Manager",
        role: "Bench Staff",
        x: myAssistant.x,
        y: myAssistant.y,
        z: myAssistant.z,
        maxDist: 22,
        maxAngle: 0.28,
        staffStation: "assistant",
      });
    }
  }

  // 3. Your Substitutes (seated in dugout or warming up along the apron)
  for (const sub of touchlineNpcs.subs) {
    if (sub.team !== side) continue;
    out.push({
      id: `sub:${sub.playerId}`,
      kind: "sub",
      label: sub.name,
      role: sub.warming ? `Sub · Warming up` : `Sub · ${sub.position}`,
      x: sub.x,
      y: sub.y,
      z: sub.z,
      maxDist: 24,
      maxAngle: 0.22,
      playerId: sub.playerId,
      warming: sub.warming,
      number: sub.number,
      position: sub.position,
    });
  }

  // 4. Opposing Manager & Opposing Bench
  const oppCoach = coachPosition(L, W, oppSide, time);
  const oppManagerName = teams[oppSide].manager_name || `${teams[oppSide].short_name} Manager`;
  out.push({
    id: "confront:their_manager",
    kind: "their_manager",
    label: oppManagerName,
    role: `${teams[oppSide].short_name} Manager`,
    x: oppCoach.x,
    y: 1.55,
    z: oppCoach.z,
    maxDist: 34,
    maxAngle: 0.22,
    confrontTarget: "their_manager",
  });

  const oppBenchX = L * 0.5 + (oppSide === 1 ? 1 : -1) * 9.5;
  out.push({
    id: "confront:their_bench",
    kind: "their_bench",
    label: `${teams[oppSide].short_name} Bench`,
    role: "Opposition Dugout",
    x: oppBenchX,
    y: 1.3,
    z: W + 4.35,
    maxDist: 34,
    maxAngle: 0.24,
    confrontTarget: "their_bench",
  });

  // 5. Near-Side Assistant Referee (Linesman) & Main Referee
  out.push({
    id: "confront:linesman",
    kind: "linesman",
    label: "Assistant Referee",
    role: "Near-side Linesman",
    x: actors.officials.ar2X,
    y: 1.55,
    z: W + 1.55,
    maxDist: 42,
    maxAngle: 0.2,
    confrontTarget: "linesman",
  });

  out.push({
    id: "confront:referee",
    kind: "referee",
    label: "Referee",
    role: "Match Referee",
    x: actors.officials.refX,
    y: 1.55,
    z: actors.officials.refY,
    maxDist: 55,
    maxAngle: 0.16,
    confrontTarget: "referee",
  });

  // 6. Ball Boys / Attendants
  touchlineNpcs.ballBoys.forEach((bb, idx) => {
    out.push({
      id: `confront:ball_boys:${idx}`,
      kind: "ball_boys",
      label: "Ball Attendant",
      role: "Touchline Ball Boy",
      x: bb.x,
      y: bb.y,
      z: bb.z,
      maxDist: 44,
      maxAngle: 0.22,
      confrontTarget: "ball_boys",
    });
  });

  // 7. Home / Our Fans (main stand behind your dugout) & Away / Their Fans (far/away stand)
  const myAnchorX = L * 0.5 + (side === 1 ? 1 : -1) * 9.5;
  out.push({
    id: "confront:our_fans",
    kind: "our_fans",
    label: `${teams[side].short_name} Fans`,
    role: side === 0 ? "Home Support" : "Travelling Support",
    x: myAnchorX,
    y: 3.4,
    z: W + 11.5,
    maxDist: 32,
    maxAngle: 0.34,
    confrontTarget: "our_fans",
  });

  out.push({
    id: "confront:their_fans",
    kind: "their_fans",
    label: `${teams[oppSide].short_name} Fans`,
    role: side === 0 ? "Away Support" : "Home Support",
    x: oppSide === 1 ? L + 11.5 : L * 0.5,
    y: 3.8,
    z: oppSide === 1 ? W * 0.6 : -11.5,
    maxDist: 85,
    maxAngle: 0.24,
    confrontTarget: "their_fans",
  });

  // 8. Your On-Pitch Players (closer players easier to catch from the touchline)
  const startSlot = side * 11;
  for (let i = startSlot; i < startSlot + 11; i++) {
    const coord = f.coords[i];
    if (!coord) continue;
    const pid = f.slots[i];
    const info = people.get(pid);
    if (!info) continue;
    out.push({
      id: `player:${pid}`,
      kind: "pitch_player",
      label: info.name,
      role: `#${info.number} ${info.natural_position} · On Pitch`,
      x: coord.xm,
      y: 1.45,
      z: coord.ym,
      maxDist: 52,
      maxAngle: 0.14,
      playerId: pid,
      number: info.number,
      position: info.natural_position,
    });
  }

  // 9. Phase 2 Physical Dugout Props & Interactive Touchline Stations
  const props = touchlineNpcs.dugoutProps?.[side] ?? dugoutPropPositions(L, W, side);
  out.push(
    {
      id: "prop:tactics_board",
      kind: "tactics_board",
      label: "Tactics Board",
      role: "Presets & Shape",
      x: props.tacticsBoard.x,
      y: props.tacticsBoard.y,
      z: props.tacticsBoard.z,
      maxDist: 14,
      maxAngle: 0.28,
    },
    {
      id: "prop:dugout_tablet",
      kind: "dugout_tablet",
      label: "Analyst Monitor",
      role: "Live Stats & Heatmaps",
      x: props.dugoutTablet.x,
      y: props.dugoutTablet.y,
      z: props.dugoutTablet.z,
      maxDist: 14,
      maxAngle: 0.28,
    },
    {
      id: "prop:manager_seat",
      kind: "manager_seat",
      label: "Dugout Seat",
      role: "Sit Down · Team Shouts",
      x: props.managerSeat.x,
      y: props.managerSeat.y,
      z: props.managerSeat.z,
      maxDist: 12,
      maxAngle: 0.26,
    },
    {
      id: "prop:water_crate",
      kind: "water_crate",
      label: "Drinks Crate",
      role: "Hydration · Kick Bottle",
      x: props.waterCrate.x,
      y: props.waterCrate.y,
      z: props.waterCrate.z,
      maxDist: 11,
      maxAngle: 0.3,
    },
    {
      id: "prop:physio_bag",
      kind: "physio_bag",
      label: "Medical Cooler",
      role: "Squad Fitness & Physio",
      x: props.physioBag.x,
      y: props.physioBag.y,
      z: props.physioBag.z,
      maxDist: 14,
      maxAngle: 0.28,
    },
    {
      id: "prop:tv_camera",
      kind: "tv_camera",
      label: "Touchline TV Camera",
      role: "Broadcast Feed & Cameras",
      x: props.tvCamera.x,
      y: props.tvCamera.y,
      z: props.tvCamera.z,
      maxDist: 18,
      maxAngle: 0.26,
    },
  );

  return out;
}

const _camPos = new T.Vector3();
const _camDir = new T.Vector3();
const _toTarget = new T.Vector3();
const _proj = new T.Vector3();

/**
 * Finds the best NPC currently under the Manager POV aim cone.
 * Prefers targets tightly aligned with the center reticle and closer to the manager.
 */
export function findFocusedInteractable(
  camera: T.PerspectiveCamera,
  interactables: WorldInteractable[],
): FocusedInteractable | null {
  camera.getWorldPosition(_camPos);
  camera.getWorldDirection(_camDir);

  let best: FocusedInteractable | null = null;
  let bestScore = Infinity;

  for (const item of interactables) {
    _toTarget.set(item.x - _camPos.x, item.y - _camPos.y, item.z - _camPos.z);
    const dist = _toTarget.length();
    if (dist < 0.35 || dist > item.maxDist) continue;

    _toTarget.divideScalar(dist);
    const dot = _camDir.dot(_toTarget);
    const maxAngle = item.maxAngle ?? 0.2;
    const cosLimit = Math.cos(maxAngle);
    if (dot < cosLimit) continue;

    const angle = Math.acos(T.MathUtils.clamp(dot, -1, 1));
    // Project to NDC to confirm target sits inside the visible frame
    _proj.set(item.x, item.y, item.z).project(camera);
    if (_proj.z < -1 || _proj.z > 1) continue;
    const screenX = (_proj.x + 1) * 0.5;
    const screenY = (1 - _proj.y) * 0.5;
    if (screenX < 0.08 || screenX > 0.92 || screenY < 0.08 || screenY > 0.92) continue;

    // Lower score wins: tightly centered angle dominates, with a gentle proximity preference
    const normalizedAngle = angle / maxAngle;
    const distFactor = dist / item.maxDist;
    // Slightly prioritize close touchline officials and dugout props over distant crowd/rival zones
    const isProp =
      item.kind === "tactics_board" ||
      item.kind === "dugout_tablet" ||
      item.kind === "manager_seat" ||
      item.kind === "water_crate" ||
      item.kind === "physio_bag" ||
      item.kind === "tv_camera";
    const kindBias =
      item.kind === "our_fans" || item.kind === "their_fans"
        ? 0.35
        : item.kind === "fourth_official" || item.kind === "staff"
          ? -0.08
          : isProp
            ? -0.04
            : 0;
    const score = normalizedAngle * 0.72 + distFactor * 0.28 + kindBias;

    if (score < bestScore) {
      bestScore = score;
      best = { target: item, distance: dist, screenX, screenY };
    }
  }

  return best;
}
