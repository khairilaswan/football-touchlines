import * as T from "three";
import { HAIR_COLOURS, SKIN_TONES } from "../../../../components/Face";
import type { MatchEvent, MatchPlayer, MatchVisuals, TeamSheet } from "../../../../types";
import type { MatchActors, MatchFrame } from "../matchFrame";
import { resolveAwayKit } from "../kitColors";
import { texture, randomStream } from "./surfaces";

const { sin, cos, PI } = Math;
const clamp = T.MathUtils.clamp;
const TAU = PI * 2;
const wrap = (a: number) => Math.atan2(sin(a), cos(a));

// Elliptical sections describe a garment or body part in metres. Local
// +Z faces forward, with the origin at its parent joint.
function profile(rings: number[][], n = 12) {
  const pos: number[] = [],
    indices: number[] = [];
  rings.forEach(([y, w, d, z = 0], j) => {
    for (let i = 0; i < n; i++) {
      const a = (i * TAU) / n;
      pos.push(sin(a) * w, y, cos(a) * d + z);
      if (j) {
        const p = (j - 1) * n + i,
          q = (j - 1) * n + ((i + 1) % n);
        indices.push(p, q, p + n, p + n, q, q + n);
      }
    }
  });
  for (let i = 1; i < n - 1; i++) {
    const b = (rings.length - 1) * n;
    indices.push(0, i + 1, i, b, b + i, b + i + 1);
  }
  const geo = new T.BufferGeometry();
  geo.setAttribute("position", new T.Float32BufferAttribute(pos, 3));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

function joint(parent: T.Object3D, x = 0, y = 0, z = 0) {
  const obj = new T.Group();
  obj.position.set(x, y, z);
  parent.add(obj);
  return obj;
}

function kitPrint() {
  const map = texture(256, 256, () => {});
  const geo = new T.PlaneGeometry(0.294, 0.32, 8, 1);
  const pos = geo.attributes.position;
  for (let i = 0; i < pos.count; i++) pos.setZ(i, -0.04 * (pos.getX(i) / 0.147) ** 2);
  const mesh = new T.Mesh(geo, new T.MeshLambertMaterial({ map, transparent: true, depthWrite: false }));
  mesh.rotation.y = PI;
  mesh.position.set(0, 0.341, -0.14);
  function print(person: MatchPlayer | undefined, shirt: string) {
    const g = (map.image as HTMLCanvasElement).getContext("2d")!;
    g.clearRect(0, 0, 256, 256);
    if (person) {
      const c = new T.Color(shirt);
      g.fillStyle = c.r * 0.3 + c.g * 0.59 + c.b * 0.11 > 0.45 ? "#0a1626" : "#ffffff";
      g.textAlign = "center";
      g.font = "bold 32px sans-serif";
      g.fillText(person.name.split(" ").pop()!.toUpperCase(), 128, 42, 236);
      g.font = "900 190px sans-serif";
      g.fillText(String(person.number), 128, 224, 220);
    }
    map.needsUpdate = true;
  }
  return { mesh, print };
}

// All 25 rigs share the same geometry batches. Joint transforms vary each
// frame, while skin, boots and kit colours only change on a substitution.
export function buildPlayers(scene: T.Scene, home: TeamSheet, away: TeamSheet, looks?: MatchVisuals["looks"]) {
  const people = new Map([...home.starters, ...home.bench, ...away.starters, ...away.bench].map((p) => [p.id, p]));
  const kit = resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary);
  const shirts = [home.kit_primary, kit.primary],
    trims = [home.kit_secondary, kit.secondary];
  const batches: { mesh: T.InstancedMesh; nodes: T.Object3D[] }[] = [];
  const material = new T.MeshPhongMaterial({ specular: 0x0b0c0f, shininess: 9 });
  function shape(geo: T.BufferGeometry, capacity = 50) {
    const mesh = new T.InstancedMesh(geo, material, capacity);
    mesh.frustumCulled = false;
    mesh.castShadow = true;
    const nodes: T.Object3D[] = [];
    scene.add(mesh);
    batches.push({ mesh, nodes });
    return (parent: T.Object3D, x = 0, y = 0, z = 0) => {
      const node = joint(parent, x, y, z);
      const i = nodes.push(node) - 1;
      return {
        node,
        colour: (v: string) => {
          mesh.setColorAt(i, new T.Color(v));
          mesh.instanceColor!.needsUpdate = true;
        },
      };
    };
  }
  const jersey = shape(
    profile([
      [-0.02, 0.16, 0.11],
      [0.05, 0.198, 0.12],
      [0.145, 0.168, 0.104],
      [0.23, 0.173, 0.11],
      [0.39, 0.216, 0.136],
      [0.495, 0.22, 0.117],
      [0.55, 0.162, 0.086],
      [0.574, 0.091, 0.073],
    ]),
  );
  const collar = shape(new T.CylinderGeometry(0.092, 0.111, 0.032, 14));
  const neck = shape(new T.CylinderGeometry(0.073, 0.079, 0.125, 10));
  const head = shape(
    profile([
      [-0.122, 0.044, 0.05, 0.043],
      [-0.072, 0.082, 0.085, 0.021],
      [0.008, 0.097, 0.106],
      [0.072, 0.09, 0.093, -0.006],
      [0.112, 0.055, 0.07, -0.008],
      [0.123, 0.016, 0.02],
    ]),
  );
  const hair = shape(
    profile([
      [0.005, 0.099, 0.096, -0.014],
      [0.04, 0.103, 0.114],
      [0.087, 0.097, 0.106],
      [0.127, 0.073, 0.08],
      [0.146, 0.035, 0.04],
    ]),
  );
  const detail = shape(new T.SphereGeometry(1, 7, 5), 250);
  const shorts = shape(
    profile([
      [-0.18, 0.176, 0.099, 0],
      [-0.065, 0.194, 0.134, -0.018],
      [0.07, 0.175, 0.106],
    ]),
  );
  const shortLeg = shape(
    profile([
      [-0.264, 0.098, 0.102, 0.008],
      [-0.235, 0.107, 0.113, 0.007],
      [-0.08, 0.102, 0.129, -0.008],
      [0.002, 0.091, 0.106],
    ]),
  );
  const thigh = shape(
    profile([
      [-0.47, 0.045, 0.047],
      [-0.441, 0.063, 0.069, 0.006],
      [-0.36, 0.064, 0.079],
      [-0.24, 0.084, 0.092],
      [-0.13, 0.095, 0.115],
    ]),
  );
  const sock = shape(
    profile([
      [-0.46, 0.04, 0.045],
      [-0.35, 0.043, 0.048],
      [-0.215, 0.06, 0.074, -0.005],
      [-0.144, 0.064, 0.077, -0.01],
      [-0.067, 0.056, 0.065],
    ]),
  );
  const cuff = shape(new T.CylinderGeometry(0.068, 0.071, 0.033, 12));
  const knee = shape(
    profile([
      [-0.115, 0.052, 0.061],
      [-0.02, 0.057, 0.07],
      [0.035, 0.055, 0.059],
    ]),
  );
  const shoe = shape(
    profile([
      [-0.079, 0.057, 0.143, 0.066],
      [-0.045, 0.064, 0.151, 0.074],
      [-0.016, 0.06, 0.127, 0.052],
      [0.035, 0.05, 0.065],
    ]),
  );
  const sole = shape(
    profile([
      [-0.091, 0.054, 0.136, 0.067],
      [-0.073, 0.061, 0.147, 0.067],
    ]),
  );
  const upper = shape(
    profile([
      [-0.32, 0.041, 0.043],
      [-0.2, 0.054, 0.056],
      [-0.07, 0.063, 0.068],
    ]),
  );
  const sleeve = shape(
    profile([
      [-0.199, 0.067, 0.072],
      [-0.065, 0.078, 0.081],
      [0.02, 0.071, 0.075],
      [0.062, 0.039, 0.048],
    ]),
  );
  const band = shape(new T.CylinderGeometry(0.075, 0.075, 0.03, 12));
  const lower = shape(
    profile([
      [-0.27, 0.03, 0.027],
      [-0.18, 0.033, 0.035],
      [-0.074, 0.05, 0.049],
      [0.019, 0.042, 0.043],
    ]),
  );
  const hand = shape(
    profile([
      [-0.129, 0.021, 0.028, 0.014],
      [-0.081, 0.032, 0.048],
      [-0.03, 0.027, 0.044],
      [0.018, 0.027, 0.034],
    ]),
  );
  const pole = shape(new T.CylinderGeometry(0.015, 0.015, 0.67, 6));
  const flag = shape(new T.BoxGeometry(0.013, 0.34, 0.42));
  const card = shape(new T.BoxGeometry(0.11, 0.17, 0.02));
  const rigs = Array.from({ length: 25 }, (_, i) => {
    const root = new T.Group(),
      spine = joint(root),
      skull = joint(spine, 0, 0.704, 0.024);
    const official = i >= 22,
      keeper = !official && i % 11 === 0,
      team = i < 11 ? 0 : 1;
    const shirt = official ? "#141925" : keeper ? ["#e8c14a", "#9b59b6"][team] : shirts[team];
    const trim = official ? "#f5d636" : keeper ? "#202127" : trims[team];
    const fabric = official || keeper ? shirt : trim;
    const skinParts = [neck(spine, 0, 0.583, 0.02), head(skull)];
    const hairPart = hair(skull);
    const mouth = detail(skull, 0, -0.071, 0.105);
    mouth.node.scale.set(0.025, 0.005, 0.008);
    mouth.colour("#763932");
    const bun = detail(skull, 0, 0.054, -0.123);
    const boots: ReturnType<typeof shoe>[] = [];
    jersey(spine).colour(shirt);
    collar(spine, 0, 0.55, 0).colour(trim);
    shorts(root).colour(fabric);
    const print = official ? null : kitPrint();
    if (print) spine.add(print.mesh);
    // Club badge, nose, ears, brows, eyes.
    const badge = detail(spine, -0.092, 0.411, 0.121);
    badge.node.scale.set(0.024, 0.03, 0.007);
    badge.colour(trim);
    skinParts.push(detail(skull, 0, -0.019, 0.108));
    skinParts[skinParts.length - 1].node.scale.set(0.018, 0.032, 0.019);
    const limbs = [-1, 1].map((side) => {
      const ear = detail(skull, 0.092 * side, -0.016, 0);
      ear.node.scale.set(0.018, 0.034, 0.024);
      skinParts.push(ear);
      const eye = detail(skull, 0.04 * side, 0.006, 0.099);
      eye.node.scale.set(0.013, 0.007, 0.006);
      eye.colour("#241818");
      const hip = joint(root, 0.095 * side, -0.018, 0),
        shin = joint(hip, 0, -0.435),
        ankle = joint(shin, 0, -0.435);
      shortLeg(hip).colour(fabric);
      skinParts.push(thigh(hip), knee(shin));
      sock(shin).colour(shirt);
      cuff(shin, 0, -0.091).colour(trim);
      boots.push(shoe(ankle));
      sole(ankle).colour("#181d29");
      const shoulder = joint(spine, side * 0.211, 0.475),
        elbow = joint(shoulder, 0, -0.306),
        wrist = joint(elbow, 0, -0.254);
      skinParts.push(upper(shoulder));
      sleeve(shoulder).colour(shirt);
      band(shoulder, 0, -0.185).colour(trim);
      const fist = hand(wrist),
        forearm = lower(elbow);
      if (keeper) {
        fist.node.scale.setScalar(1.45);
        fist.colour("#f2faf1");
        forearm.colour(shirt);
      } else skinParts.push(fist, forearm);
      if (i > 22 && side === 1) {
        pole(wrist, 0, -0.31).colour("#21202a");
        flag(wrist, 0, -0.47, 0.2).colour("#ff7817");
      }
      const booking = i === 22 && side === 1 ? card(wrist, 0, -0.17) : null;
      return { hip, shin, ankle, shoulder, elbow, side, booking };
    });
    scene.add(root);
    let id: number | undefined,
      phase = i * 2.11,
      yaw = 0,
      stride = 0,
      speed = 0,
      lastX = 0,
      lastZ = 0,
      arms = 0,
      fall = 0;
    function update(f: MatchFrame, actors: MatchActors, events: MatchEvent[], elapsed: number, kick: number) {
      const { coords, slots, bm, bym, viewFrame, fps } = f;
      const { officials, poses, offsideSide, recentCardEv } = actors;
      const pos = coords[i];
      const pid = official ? -i : slots[i];
      if (!official && !pos) {
        root.visible = false;
        root.scale.setScalar(0);
        root.updateMatrixWorld(true);
        id = undefined;
        return;
      }
      const reset = elapsed < 0 || pid !== id;
      const dt = reset ? 0 : elapsed;
      const x = pos?.xm ?? (i === 22 ? officials.refX : i === 23 ? officials.ar1X : officials.ar2X);
      const z = pos?.ym ?? (i === 22 ? officials.refY : i === 23 ? -1.55 : f.W + 1.55);
      const save = keeper
        ? events.find((e) => {
            const age = (viewFrame - e.frame) / fps;
            return (
              age >= -0.35 &&
              age <= 1.1 &&
              ((e.kind.type === "save" && e.kind.keeper === pid) || (e.kind.type === "goal" && e.team !== team && !e.kind.own_goal))
            );
          })
        : undefined;
      const target = save
        ? x < f.L / 2
          ? PI / 2
          : -PI / 2
        : PI / 2 - (pos?.angle ?? (i === 22 ? officials.refAngle : i === 23 ? PI / 2 : -PI / 2));
      const moved = Math.hypot(lastX - x, lastZ - z);
      const pace = pos?.speed ?? (dt > 0 ? Math.min(8, moved / dt) : speed);
      if (pid !== id) {
        id = pid;
        const player = people.get(pid);
        const random = randomStream(pid * 9187);
        const look = looks?.[pid];
        const skin = SKIN_TONES[(look?.skin_tone ?? 0) - 1] ?? SKIN_TONES[Math.floor(random() * 6)];
        skinParts.forEach((p) => p.colour(skin));
        const style = look?.hair_style ?? "Short crop";
        const colour =
          HAIR_COLOURS[look?.hair_colour ?? ""] ?? ["#281d15", "#51372a", "#171419", "#141210", "#866247"][Math.floor(random() * 5)];
        const bald = /shaved|bald/i.test(style);
        const volume = /curl|afro|quiff|pompadour|spiky/i.test(style) ? 1.35 : /buzz|fade/i.test(style) ? 0.96 : 1 + random() * 0.15;
        hairPart.colour(colour);
        hairPart.node.scale.set(1, volume, 1).multiplyScalar(bald ? 0 : 1);
        hairPart.node.rotation.z = /part|comb/i.test(style) ? 0.14 : 0;
        bun.node.scale.setScalar(/bun|tail|knot/i.test(style) ? 0.065 : 0);
        bun.colour(colour);
        const boot = ["#141623", "#f1ece7", "#ff552a", "#e3ed45", "#22b9da"][Math.floor(random() * 5)];
        boots.forEach((p) => p.colour(boot));
        print?.print(player, shirt);
        const h = clamp((player?.height_cm || 182) / 182, 0.87, 1.14);
        const build = look?.build;
        const width = build === "slim" ? 0.9 : build === "lean" ? 0.94 : build === "powerful" || build === "stocky" ? 1.1 : 1;
        root.scale.set(h * width, h, h * width);
        root.visible = true;
      }
      const time = viewFrame / fps;
      const pose = poses.get(i);
      const turn = wrap(target - yaw);
      yaw = reset ? target : yaw + turn * (1 - Math.exp(-dt * 14));
      speed = reset ? pace : speed + (pace - speed) * (1 - Math.exp(-dt * 12));
      lastX = x;
      lastZ = z;
      const run = clamp(speed / 7, 0, 1),
        moving = clamp(speed / 0.95, 0, 1);
      const stepLength = 1.32 + run * 2.5;
      if (reset) phase = i * 2.11 + (time * TAU * speed) / stepLength;
      else if (moved < Math.max(1, dt * 12)) phase += (TAU * moved) / stepLength;
      stride = reset ? moving : stride + (moving - stride) * (1 - Math.exp(-dt * 15));
      const tick = sin(phase);
      const jump = pose === "jump" ? 0.27 * Math.max(0, sin(time * 9 + i)) : 0;
      const down = Number(pose === "down" || pose === "dive");
      fall = reset ? down : fall + (down - fall) * (1 - Math.exp(-dt * 12));
      const saveAge = save ? (viewFrame - save.frame) / fps : 2;
      const dive = clamp(Math.min((saveAge + 0.35) / 0.45, (1.1 - saveAge) / 0.55), 0, 1);
      const intercept = save ? Math.min(f.total - 1, save.frame) : f.f0;
      // Keep the dive on the same side even after the ball rebounds.
      const lateral = save ? f.fy(f.at(intercept, 1) / 10) - f.fy(f.at(intercept, 4 + i * 2) / 10) : 0;
      const lean = dive * Math.sign(lateral || 1) * (x < f.L / 2 ? 1 : -1);
      const raise = Number(pose === "arms_up" || pose === "jump" || pose === "hands_head");
      arms = reset ? raise : arms + (raise - arms) * (1 - Math.exp(-dt * 10));
      const ready = keeper ? clamp((22 - Math.hypot(x - bm, z - bym)) / 10, 0, 1) : 0;
      const bounce = 0.032 * run * -cos(phase * 2) + 0.005 * sin(time * 3 + i);
      const hips = 0.969 + bounce - 0.072 * run - 0.12 * ready - 0.047 * stride * cos(phase) ** 2;
      root.position.set(x, root.scale.y * T.MathUtils.lerp(hips + jump - 0.54 * dive, 0.245, fall), z);
      root.rotation.set(fall * 1.45, yaw, lean * 1.36, "YXZ");
      spine.rotation.set(0.045 + 0.24 * run + 0.22 * ready, 0.13 * tick * stride, -0.12 * clamp(turn, -1, 1) * run + 0.035 * tick * stride);
      skull.rotation.set(-0.02 - 0.14 * run, clamp(wrap(Math.atan2(bm - x, bym - z) - yaw), -0.64, 0.64), 0);
      for (const { hip, shin, ankle, shoulder, elbow, side, booking } of limbs) {
        // The planted boot travels backwards in local space. Solve a two-
        // link leg for the ankle target so the knee bends on recovery.
        const p = phase + (side === 1 ? 0 : PI);
        const lift = Math.max(0, sin(p));
        const strike = side === 1 ? kick : 0;
        const reach = (0.24 + 0.17 * run) * stride;
        const footZ = T.MathUtils.lerp(-cos(p) * reach, strike * 0.72, Math.min(1, Math.abs(strike) * 3));
        const footY = hips - 0.109 - lift * stride * (0.105 + 0.36 * run) * (1 - Math.min(1, Math.abs(strike) * 3)) - Math.abs(strike) * 0.23;
        const bend = 2 * Math.acos(clamp(Math.hypot(footZ, footY) / 0.87, 0.08, 1));
        hip.rotation.x = -Math.atan2(footZ, footY) - bend / 2;
        hip.rotation.z = side * (0.055 + 0.19 * ready);
        shin.rotation.x = bend;
        ankle.rotation.x = -hip.rotation.x - bend + lift * run * 0.51;
        const signal =
          side === 1 && ((i === 23 && offsideSide === "right") || (i === 24 && offsideSide === "left") || (i === 22 && !!recentCardEv));
        if (booking) {
          booking.node.scale.setScalar(signal ? 1 : 0);
          booking.colour(recentCardEv?.kind.type === "red" ? "#ef2a19" : "#ffda00");
        }
        shoulder.rotation.set(-cos(p) * (0.34 + run * 0.71) * stride + 0.2 + 0.45 * run, 0, side * (0.14 + 0.16 * run + ready * 0.48));
        elbow.rotation.set(-0.29 - run * 1.16 - 0.27 * ready, 0, 0);
        const reachUp = signal ? 1 : Math.max(arms, Math.min(1, dive * 2), pose === "dive" ? fall : 0);
        if (reachUp > 0.01) {
          const spread = signal ? 3.05 : pose === "hands_head" ? 2.22 : 2.5 + 0.2 * sin(time * 5 + i);
          shoulder.rotation.x *= 1 - reachUp;
          shoulder.rotation.z = T.MathUtils.lerp(shoulder.rotation.z, side * spread, reachUp);
          elbow.rotation.set(elbow.rotation.x * (1 - reachUp), 0, side * (pose === "hands_head" ? 1.96 : 0.28) * reachUp);
        } else if (pose === "down") shoulder.rotation.z = side * 1.16;
      }
      root.updateMatrixWorld(true);
    }
    return update;
  });
  return (f: MatchFrame, actors: MatchActors, events: MatchEvent[], dt: number) => {
    // Ball releases between engine ticks cover passes as well as named shots.
    const { fps, f0, total, at } = f;
    let kicker = -1,
      kick = 0;
    for (let k = Math.max(1, f0 - Math.ceil(fps * 0.26)); k <= Math.min(total - 2, f0 + Math.ceil(fps * 0.21)); k++) {
      const velocity = (t: number) => (Math.hypot(at(t + 1, 0) - at(t, 0), at(t + 1, 1) - at(t, 1)) * fps) / 10;
      if (at(k, 2) > 5 || velocity(k) < 8 || velocity(k) > 45 || velocity(k) - velocity(k - 1) < 3) continue;
      let nearest = 12;
      for (let j = 0; j < 22; j++) {
        const dist = Math.hypot(at(k, 3 + j * 2) - at(k, 0), at(k, 4 + j * 2) - at(k, 1));
        if (dist < nearest) {
          nearest = dist;
          kicker = j;
        }
      }
      const age = (f.viewFrame - k) / fps;
      kick = sin((age + 0.04) * 15) * Math.max(0, 1 - Math.abs(age) * 3.7);
    }
    rigs.forEach((update, i) => update(f, actors, events, dt, i === kicker ? kick : 0));
    for (const { mesh, nodes } of batches) {
      mesh.count = nodes.length;
      nodes.forEach((obj, i) => mesh.setMatrixAt(i, obj.matrixWorld));
      mesh.instanceMatrix.needsUpdate = true;
    }
  };
}
