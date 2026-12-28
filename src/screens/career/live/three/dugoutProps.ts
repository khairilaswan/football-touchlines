import * as T from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { reservedSeat } from "./dugout";
import { texture } from "./surfaces";
import { technicalAreaBounds, type ManagerZone } from "./touchlinePresence";

const { PI } = Math;

export interface Vec3Pos {
  x: number;
  y: number;
  z: number;
}

export interface TeamDugoutProps {
  team: number;
  tacticsBoard: Vec3Pos;
  dugoutTablet: Vec3Pos;
  managerSeat: Vec3Pos;
  waterCrate: Vec3Pos;
  physioBag: Vec3Pos;
  tvCamera: Vec3Pos;
}

export interface BottleKickState {
  active: boolean;
  elapsed: number;
  originX: number;
  originY: number;
  originZ: number;
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  rotX: number;
  rotZ: number;
}

/**
 * Computes deterministic touchline coordinates for the 5 Phase 2 interactive
 * dugout props around a team's technical area.
 */
export function dugoutPropPositions(L: number, W: number, team: number): TeamDugoutProps {
  const safeTeam = team === 1 ? 1 : 0;
  const cx = L * 0.5 + (safeTeam === 1 ? 1 : -1) * 9.5;
  // Inward points toward halfway (L * 0.5); outward points toward the corner flag
  const inward = safeTeam === 1 ? -1 : 1;
  const outward = -inward;

  return {
    team: safeTeam,
    tacticsBoard: { x: cx + outward * 1.95, y: 1.32, z: W + 3.45 },
    physioBag: { x: cx + outward * 4.05, y: 0.42, z: W + 3.55 },
    managerSeat: { x: cx + inward * reservedSeat, y: 1.05, z: W + 4.3 },
    dugoutTablet: { x: cx + inward * 4.45, y: 0.92, z: W + 3.15 },
    waterCrate: { x: cx + inward * 2.45, y: 0.34, z: W + 2.85 },
    // Pitchside broadcast TV camera on a tripod between the tunnel and the dugout, clear of the players' way out
    tvCamera: { x: L * 0.5 + (safeTeam === 1 ? 1 : -1) * 3.35, y: 1.46, z: W + 2.15 },
  };
}

export function createBottleKickState(origin: Vec3Pos): BottleKickState {
  return {
    active: false,
    elapsed: 0,
    originX: origin.x,
    originY: origin.y,
    originZ: origin.z,
    x: origin.x,
    y: origin.y,
    z: origin.z,
    vx: 0,
    vy: 0,
    vz: 0,
    rotX: 0,
    rotZ: 0,
  };
}

/**
 * Launches a 3D water bottle in a parabolic touchline arc away from the crate.
 */
export function launchBottleKick(state: BottleKickState, team: number): BottleKickState {
  const inward = team === 1 ? -1 : 1;
  state.active = true;
  state.elapsed = 0;
  state.x = state.originX;
  state.y = state.originY + 0.08;
  state.z = state.originZ;
  state.vx = inward * 6.2;
  state.vy = 4.2;
  state.vz = -1.9;
  state.rotX = 0;
  state.rotZ = 0;
  return state;
}

/**
 * Advances water-bottle kick physics with gravity, turf bounce, and rolling friction.
 * Automatically resets back into the crate after 4.4 seconds.
 */
export function stepBottleKick(state: BottleKickState, dt: number): BottleKickState {
  if (!state.active) return state;
  const stepDt = Math.max(0.001, Math.min(0.08, dt));
  state.elapsed += stepDt;

  if (state.elapsed >= 4.4) {
    state.active = false;
    state.elapsed = 0;
    state.x = state.originX;
    state.y = state.originY;
    state.z = state.originZ;
    state.vx = 0;
    state.vy = 0;
    state.vz = 0;
    state.rotX = 0;
    state.rotZ = 0;
    return state;
  }

  state.vy -= 9.81 * stepDt;
  state.x += state.vx * stepDt;
  state.y += state.vy * stepDt;
  state.z += state.vz * stepDt;

  const floorY = 0.085;
  if (state.y <= floorY) {
    state.y = floorY;
    if (Math.abs(state.vy) > 0.65) {
      state.vy = -state.vy * 0.46;
    } else {
      state.vy = 0;
    }
    state.vx *= Math.pow(0.28, stepDt);
    state.vz *= Math.pow(0.28, stepDt);
  }

  const speed = Math.hypot(state.vx, state.vy, state.vz);
  if (speed > 0.15) {
    state.rotX += speed * stepDt * 3.1;
    state.rotZ += state.vx * stepDt * 2.4;
  }

  return state;
}

function makeTacticsTexture(teamColour: string) {
  return texture(768, 512, (g) => {
    g.scale(4, 4);
    // Magnetic pitch surface
    g.fillStyle = "#14532d";
    g.fillRect(0, 0, 192, 128);
    // Subtle turf stripes
    g.fillStyle = "rgba(255,255,255,0.05)";
    for (let x = 0; x < 192; x += 24) g.fillRect(x, 0, 12, 128);
    // Crisp chalk pitch markings
    g.strokeStyle = "rgba(241,245,249,0.88)";
    g.lineWidth = 2;
    g.strokeRect(10, 10, 172, 108);
    g.beginPath();
    g.moveTo(96, 10);
    g.lineTo(96, 118);
    g.stroke();
    g.beginPath();
    g.arc(96, 64, 18, 0, PI * 2);
    g.stroke();
    g.strokeRect(10, 34, 28, 60);
    g.strokeRect(154, 34, 28, 60);

    // Tactical arrow (wide overload / press trigger)
    g.strokeStyle = "#bcff47";
    g.lineWidth = 2.5;
    g.beginPath();
    g.moveTo(74, 42);
    g.quadraticCurveTo(118, 22, 148, 36);
    g.stroke();
    g.beginPath();
    g.moveTo(74, 86);
    g.quadraticCurveTo(116, 104, 148, 90);
    g.stroke();

    // 4-3-3 magnet counters
    const magnets: [number, number][] = [
      [22, 64],
      [54, 24],
      [50, 50],
      [50, 78],
      [54, 104],
      [92, 34],
      [84, 64],
      [92, 94],
      [134, 28],
      [142, 64],
      [134, 100],
    ];
    for (const [mx, my] of magnets) {
      g.fillStyle = "#00000073";
      g.beginPath();
      g.arc(mx + 0.8, my + 1.5, 5.7, 0, PI * 2);
      g.fill();
      g.fillStyle = teamColour;
      g.beginPath();
      g.arc(mx, my, 5.2, 0, PI * 2);
      g.fill();
      g.strokeStyle = "#ffffff";
      g.lineWidth = 1.1;
      g.stroke();
      g.fillStyle = "#ffffff4d";
      g.beginPath();
      g.arc(mx - 1.7, my - 2, 1.6, 0, PI * 2);
      g.fill();
    }
  });
}

function makeAnalystMonitorTexture(teamColour: string) {
  return texture(576, 384, (g) => {
    g.scale(3, 3);
    g.fillStyle = "#081220";
    g.fillRect(0, 0, 192, 128);
    // Header strip
    g.fillStyle = "#11233a";
    g.fillRect(0, 0, 192, 20);
    g.fillStyle = "#bcff47";
    g.font = "700 10px monospace";
    g.fillText("LIVE ANALYST FEED", 8, 13);

    // Mini pitch heatmap box
    g.fillStyle = "#0f3322";
    g.fillRect(10, 28, 102, 66);
    g.strokeStyle = "rgba(255,255,255,0.35)";
    g.lineWidth = 1;
    g.strokeRect(10, 28, 102, 66);
    g.beginPath();
    g.moveTo(61, 28);
    g.lineTo(61, 94);
    g.stroke();

    // Heat blobs
    const grad = g.createRadialGradient(78, 52, 2, 78, 52, 26);
    grad.addColorStop(0, "rgba(250,204,21,0.85)");
    grad.addColorStop(0.55, "rgba(239,68,68,0.45)");
    grad.addColorStop(1, "rgba(239,68,68,0)");
    g.fillStyle = grad;
    g.fillRect(10, 28, 102, 66);

    // Stat telemetry bars on right
    const bars = [
      { y: 34, w: 46, c: teamColour },
      { y: 50, w: 38, c: "#bcff47" },
      { y: 66, w: 54, c: "#38bdf8" },
      { y: 82, w: 30, c: "#f59e0b" },
    ];
    for (const b of bars) {
      g.fillStyle = "rgba(255,255,255,0.12)";
      g.fillRect(120, b.y, 62, 8);
      g.fillStyle = b.c;
      g.fillRect(120, b.y, b.w, 8);
    }

    // Bottom ticker
    g.fillStyle = "rgba(188,255,71,0.18)";
    g.fillRect(10, 102, 172, 16);
    g.fillStyle = "#e2e8f0";
    g.font = "600 9px monospace";
    g.fillText("xG  POSS  PRESS  HEAT", 18, 113);
  });
}

function makeMedicalCrossTexture() {
  return texture(64, 64, (g) => {
    g.fillStyle = "#f4f7fb";
    g.fillRect(0, 0, 64, 64);
    g.strokeStyle = "#cbd5e1";
    g.lineWidth = 4;
    g.strokeRect(2, 2, 60, 60);
    g.fillStyle = "#dc2626";
    g.fillRect(25, 12, 14, 40);
    g.fillRect(12, 25, 40, 14);
  });
}

export interface DugoutPropsController {
  byTeam: [TeamDugoutProps, TeamDugoutProps];
  kickBottle: (team: number) => void;
  setZoneHighlight: (team: number, zone: ManagerZone | null) => void;
  step: (dt: number) => void;
}

/**
 * Builds the 5 physical 3D interactive dugout props for both teams (tactics easel,
 * analyst monitor, manager bucket seat, water bottle crate with kickable bottle,
 * and medical cooler box).
 */
export function createDugoutProps(
  scene: T.Scene,
  L: number,
  W: number,
  colours: [string, string],
): DugoutPropsController {
  const byTeam: [TeamDugoutProps, TeamDugoutProps] = [
    dugoutPropPositions(L, W, 0),
    dugoutPropPositions(L, W, 1),
  ];

  const metalMat = new T.MeshStandardMaterial({ color: 0x586576, metalness: 0.64, roughness: 0.34 });
  const darkPlasticMat = new T.MeshStandardMaterial({ color: 0x19202a, roughness: 0.49 });
  const capMat = new T.MeshLambertMaterial({ color: 0xf1f5f9 });
  const medTex = makeMedicalCrossTexture();
  const medFaceMat = new T.MeshLambertMaterial({ map: medTex });
  const medBodyMat = new T.MeshLambertMaterial({ color: 0xeff4f9 });
  const redHandleMat = new T.MeshLambertMaterial({ color: 0xb91c1c });
  const tallyLightMat = new T.MeshBasicMaterial({ color: 0xef4444, toneMapped: false });
  const lensGlassMat = new T.MeshStandardMaterial({ color: 0x142e46, metalness: 0.68, roughness: 0.085 });

  const bottleKicks: {
    state: BottleKickState;
    mesh: T.Group;
  }[] = [];

  const boundaryLoops: {
    line: T.LineLoop;
    mat: T.LineBasicMaterial;
  }[] = [];
  const tvRigHeads: { head: T.Group; baseYaw: number }[] = [];

  for (let team = 0; team < 2; team++) {
    const pos = byTeam[team];
    const teamColorHex = new T.Color(colours[team]);
    const teamMat = new T.MeshLambertMaterial({ color: teamColorHex });
    const inward = team === 1 ? -1 : 1;
    const mgrX = L * 0.5 + (team === 1 ? 1 : -1) * 9.5;
    const mgrZ = W + 2.47;

    // 1. Magnetic Tactics Easel (angled tripod facing directly toward the manager)
    const easel = new T.Group();
    const boardTex = makeTacticsTexture(colours[team]);
    const boardFrame = new T.Mesh(new RoundedBoxGeometry(0.92, 0.64, 0.045, 2, 0.022), metalMat);
    const boardFace = new T.Mesh(
      new T.PlaneGeometry(0.84, 0.56),
      new T.MeshBasicMaterial({ map: boardTex, toneMapped: false }),
    );
    boardFace.position.z = 0.026;
    const boardBack = new T.Mesh(new T.PlaneGeometry(0.84, 0.56), metalMat);
    boardBack.rotation.y = PI;
    boardBack.position.z = -0.026;

    const boardHead = new T.Group();
    boardHead.add(boardFrame, boardFace, boardBack);
    boardHead.position.set(0, 1.32, 0);
    boardHead.rotation.x = -0.14;
    easel.add(boardHead);

    // Three tripod legs
    const legGeo = new T.CylinderGeometry(0.018, 0.016, 1.48, 6);
    const legSpecs: [number, number, number, number][] = [
      [-0.28, 0.08, 0.14, -0.12],
      [0.28, 0.08, -0.14, -0.12],
      [0, -0.22, 0, 0.24],
    ];
    for (const [lx, lz, rz, rx] of legSpecs) {
      const leg = new T.Mesh(legGeo, metalMat);
      leg.position.set(lx, 0.72, lz);
      leg.rotation.set(rx, 0, rz);
      easel.add(leg);
    }
    easel.position.set(pos.tacticsBoard.x, 0, pos.tacticsBoard.z);
    // Point +Z front face directly at the manager's standing position
    easel.rotation.y = Math.atan2(mgrX - pos.tacticsBoard.x, mgrZ - pos.tacticsBoard.z);
    scene.add(easel);

    // 2. Dugout Analyst Monitor on angled pedestal facing directly toward the manager
    const tabletStand = new T.Group();
    const basePlate = new T.Mesh(new T.CylinderGeometry(0.24, 0.27, 0.04, 12), darkPlasticMat);
    basePlate.position.y = 0.02;
    const pole = new T.Mesh(new T.CylinderGeometry(0.028, 0.032, 0.82, 12), metalMat);
    pole.position.y = 0.43;
    const monitorBezel = new T.Mesh(new RoundedBoxGeometry(0.68, 0.44, 0.04, 2, 0.018), darkPlasticMat);
    const monitorScreen = new T.Mesh(
      new T.PlaneGeometry(0.62, 0.38),
      new T.MeshBasicMaterial({ map: makeAnalystMonitorTexture(colours[team]), toneMapped: false }),
    );
    monitorScreen.position.z = 0.023;
    const screenHead = new T.Group();
    screenHead.add(monitorBezel, monitorScreen);
    screenHead.position.set(0, pos.dugoutTablet.y, 0.02);
    screenHead.rotation.x = -0.46;
    tabletStand.add(basePlate, pole, screenHead);
    tabletStand.position.set(pos.dugoutTablet.x, 0, pos.dugoutTablet.z);
    tabletStand.rotation.y = Math.atan2(mgrX - pos.dugoutTablet.x, mgrZ - pos.dugoutTablet.z);
    scene.add(tabletStand);

    // The reserved seat is part of the instanced seating row in dugout.ts.

    // 4. Water Bottle Crate + 6 Sports Bottles (1st bottle is physically kickable!)
    const crate = new T.Group();
    const crateBox = new T.Mesh(new RoundedBoxGeometry(0.46, 0.2, 0.3, 1, 0.02), darkPlasticMat);
    crateBox.position.y = 0.1;
    const crateHandle = new T.Mesh(new T.BoxGeometry(0.46, 0.04, 0.04), metalMat);
    crateHandle.position.y = 0.34;
    const sidePostL = new T.Mesh(new T.BoxGeometry(0.035, 0.22, 0.035), metalMat);
    sidePostL.position.set(-0.21, 0.24, 0);
    const sidePostR = new T.Mesh(new T.BoxGeometry(0.035, 0.22, 0.035), metalMat);
    sidePostR.position.set(0.21, 0.24, 0);
    crate.add(crateBox, crateHandle, sidePostL, sidePostR);

    const makeBottleMesh = () => {
      const b = new T.Group();
      const body = new T.Mesh(new T.CylinderGeometry(0.038, 0.038, 0.19, 8), teamMat);
      body.position.y = 0.095;
      const cap = new T.Mesh(new T.CylinderGeometry(0.022, 0.036, 0.045, 8), capMat);
      cap.position.y = 0.21;
      b.add(body, cap);
      return b;
    };

    const slots: [number, number][] = [
      [-0.14, -0.07],
      [0, -0.07],
      [0.14, -0.07],
      [-0.14, 0.07],
      [0, 0.07],
      [0.14, 0.07],
    ];
    for (let s = 1; s < slots.length; s++) {
      const bottle = makeBottleMesh();
      bottle.position.set(slots[s][0], 0.06, slots[s][1]);
      crate.add(bottle);
    }
    crate.position.set(pos.waterCrate.x, 0, pos.waterCrate.z);
    scene.add(crate);

    // Kickable loose bottle resting in front slot [0]
    const looseBottle = makeBottleMesh();
    const looseOrigin = {
      x: pos.waterCrate.x + slots[0][0],
      y: 0.06,
      z: pos.waterCrate.z + slots[0][1],
    };
    looseBottle.position.set(looseOrigin.x, looseOrigin.y, looseOrigin.z);
    scene.add(looseBottle);
    bottleKicks.push({
      state: createBottleKickState(looseOrigin),
      mesh: looseBottle,
    });

    // 5. Medical / Physio Cooler Box with Red Cross emblem
    const medBox = new T.Group();
    const cooler = new T.Mesh(new RoundedBoxGeometry(0.62, 0.42, 0.4, 2, 0.033), medBodyMat);
    cooler.position.y = 0.21;
    const lid = new T.Mesh(new RoundedBoxGeometry(0.65, 0.07, 0.43, 2, 0.023), redHandleMat);
    lid.position.y = 0.43;
    const frontCross = new T.Mesh(new T.PlaneGeometry(0.26, 0.26), medFaceMat);
    frontCross.position.set(0, 0.22, -0.203);
    frontCross.rotation.y = PI;
    const topCross = new T.Mesh(new T.PlaneGeometry(0.24, 0.24), medFaceMat);
    topCross.position.set(0, 0.468, 0);
    topCross.rotation.x = -PI / 2;
    medBox.add(cooler, lid, frontCross, topCross);
    medBox.position.set(pos.physioBag.x, 0, pos.physioBag.z);
    medBox.rotation.y = inward * 0.22;
    scene.add(medBox);

    // Pitchside TV camera with a flared lens hood and focus rings.
    const tvRig = new T.Group();
    const tvLegGeo = new T.CylinderGeometry(0.018, 0.015, 1.44, 6);
    const tvLegs: [number, number, number, number][] = [
      [-0.24, 0.14, 0.14, -0.1],
      [0.24, 0.14, -0.14, -0.1],
      [0, -0.26, 0, 0.18],
    ];
    for (const [lx, lz, rz, rx] of tvLegs) {
      const leg = new T.Mesh(tvLegGeo, metalMat);
      leg.position.set(lx, 0.7, lz);
      leg.rotation.set(rx, 0, rz);
      tvRig.add(leg);
    }
    const tvHead = new T.Group();
    const camBody = new T.Mesh(new RoundedBoxGeometry(0.24, 0.22, 0.42, 2, 0.022), darkPlasticMat);
    const camLens = new T.Mesh(new T.CylinderGeometry(0.075, 0.068, 0.26, 24).rotateX(PI / 2), metalMat);
    camLens.position.set(0, 0.01, 0.3);
    const camHood = new T.Mesh(
      new T.CylinderGeometry(0.104, 0.074, 0.1, 24, 1, true).rotateX(PI / 2),
      new T.MeshStandardMaterial({ color: 0x171b21, roughness: 0.55, side: T.DoubleSide }),
    );
    camHood.position.set(0, 0.01, 0.47);
    const camGlass = new T.Mesh(new T.SphereGeometry(0.071, 24, 12), lensGlassMat);
    camGlass.scale.z = 0.23;
    camGlass.position.set(0, 0.01, 0.429);
    const rings = new T.InstancedMesh(new T.TorusGeometry(0.075, 0.006, 6, 24), darkPlasticMat, 7);
    const ring = new T.Matrix4();
    for (let i = 0; i < rings.count; i++) rings.setMatrixAt(i, ring.makeTranslation(0, 0.01, 0.263 + i * 0.018));
    tvHead.add(rings);
    const tallyLight = new T.Mesh(new T.BoxGeometry(0.08, 0.036, 0.04), tallyLightMat);
    tallyLight.position.set(0, 0.135, 0.16);
    const viewfinder = new T.Mesh(new T.BoxGeometry(0.16, 0.1, 0.06), metalMat);
    viewfinder.position.set(0, 0.13, -0.2);
    tvHead.add(camBody, camLens, camHood, camGlass, tallyLight, viewfinder);
    tvHead.position.set(0, 1.44, 0);
    const baseYaw = Math.atan2(mgrX - pos.tvCamera.x, mgrZ - pos.tvCamera.z);
    tvHead.rotation.y = baseYaw;
    tvRig.add(tvHead);
    tvRig.position.set(pos.tvCamera.x, 0, pos.tvCamera.z);
    for (const group of [tvRig, easel, medBox, tabletStand, crate]) {
      group.traverse((part) => {
        if (part instanceof T.Mesh) {
          part.receiveShadow = true;
          // Skip the fasteners, handles and tripod legs in the shadow pass.
          part.castShadow = part === camBody || part === monitorBezel || part === boardFrame || part === cooler || part === crateBox;
        }
      });
    }
    scene.add(tvRig);
    tvRigHeads.push({ head: tvHead, baseYaw });

    // 7. Phase 3 Technical Area Perimeter Highlight (subtle glowing line on turf when straying)
    const bounds = technicalAreaBounds(L, W, team);
    const ringPts = [
      new T.Vector3(bounds.minX, 0.032, bounds.minZ),
      new T.Vector3(bounds.maxX, 0.032, bounds.minZ),
      new T.Vector3(bounds.maxX, 0.032, bounds.maxZ),
      new T.Vector3(bounds.minX, 0.032, bounds.maxZ),
    ];
    const ringGeo = new T.BufferGeometry().setFromPoints(ringPts);
    const ringMat = new T.LineBasicMaterial({
      color: 0xbcff47,
      transparent: true,
      opacity: 0,
      depthWrite: false,
    });
    const ringLine = new T.LineLoop(ringGeo, ringMat);
    ringLine.visible = false;
    scene.add(ringLine);
    boundaryLoops.push({ line: ringLine, mat: ringMat });
  }

  let pulsePhase = 0;

  return {
    byTeam,
    kickBottle(team: number) {
      const idx = team === 1 ? 1 : 0;
      launchBottleKick(bottleKicks[idx].state, idx);
    },
    setZoneHighlight(team: number, zone: ManagerZone | null) {
      const activeIdx = team === 1 ? 1 : 0;
      for (let i = 0; i < boundaryLoops.length; i++) {
        const entry = boundaryLoops[i];
        if (!zone || i !== activeIdx || zone === "technical_area") {
          entry.line.visible = false;
          entry.mat.opacity = 0;
          continue;
        }
        entry.line.visible = true;
        if (zone === "rival_zone") {
          entry.mat.color.setHex(0xef4444);
          entry.mat.opacity = 0.92;
        } else if (zone === "straying") {
          entry.mat.color.setHex(0xf59e0b);
          entry.mat.opacity = 0.84;
        } else {
          // touchline_edge
          entry.mat.color.setHex(0xbcff47);
          entry.mat.opacity = 0.55;
        }
      }
    },
    step(dt: number) {
      pulsePhase += Math.max(0.001, Math.min(0.08, dt));
      for (const bk of bottleKicks) {
        if (!bk.state.active) continue;
        stepBottleKick(bk.state, dt);
        bk.mesh.position.set(bk.state.x, bk.state.y, bk.state.z);
        bk.mesh.rotation.set(bk.state.rotX, 0, bk.state.rotZ);
      }
      // Subtle panning scan on pitchside TV camera rigs
      for (let i = 0; i < tvRigHeads.length; i++) {
        const rig = tvRigHeads[i];
        rig.head.rotation.y = rig.baseYaw + Math.sin(pulsePhase * 0.45 + i * 1.7) * 0.22;
      }
    },
  };
}
