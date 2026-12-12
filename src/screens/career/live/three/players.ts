import * as T from "three";
import { HAIR_COLOURS } from "../../../../components/Face";
import type { MatchEvent, MatchVisuals, TeamSheet } from "../../../../types";
import type { MatchActors, MatchFrame } from "../matchFrame";
import { resolveAwayKit } from "../kitColors";
import { randomStream } from "./surfaces";
import { athleteGeometry, skeleton, uniform } from "./athlete";
import { ease, footCycle, interception, legAngles, release, strikePose } from "./motion";

const { sin, cos, PI } = Math;
const { clamp, lerp } = T.MathUtils;
const wrap = (a: number) => Math.atan2(sin(a), cos(a));
const skin = ["#dca087", "#e3ad94", "#c78f71", "#ac7255", "#89523c", "#56392f"];
const faces = [
  [0, 1],
  [1, 2],
  [2, 4],
  [3, 5],
  [5, 6],
  [6, 7],
];

export function buildPlayers(scene: T.Scene, home: TeamSheet, away: TeamSheet, portraits: HTMLImageElement, looks?: MatchVisuals["looks"]) {
  const people = new Map([...home.starters, ...away.starters, ...home.bench, ...away.bench].map((p) => [p.id, p]));
  const kit = resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary);
  const geometry = athleteGeometry();
  const soles = new T.Vector3();
  const boots: T.Bone[] = [];
  const rigs = Array.from({ length: 25 }, (_, i) => {
    const official = i >= 22,
      keeper = !official && i % 11 === 0,
      team = i < 11 ? 0 : 1;
    const shirt = official ? "#171b24" : keeper ? ["#dda119", "#744499"][team] : [home.kit_primary, kit.primary][team];
    const trim = official ? "#d8e552" : keeper ? "#232331" : [home.kit_secondary, kit.secondary][team];
    const { map, dress } = uniform();
    const material = new T.MeshPhongMaterial({ map, vertexColors: true, specular: 0x09090a, shininess: 17 });
    const mesh = new T.SkinnedMesh(geometry, material);
    const rig = skeleton(),
      bones = rig.bones;
    const [root, spine, skull] = bones;
    mesh.add(root);
    mesh.bind(rig);
    mesh.boundingSphere = new T.Sphere(new T.Vector3(), 2.25);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    scene.add(mesh);
    const limbs = [3, 9].map((b, index) => {
      const [hip, shin, ankle, shoulder, elbow, wrist] = bones.slice(b, b + 6);
      boots.push(ankle);
      if (index && i > 22) {
        const pole = new T.Mesh(new T.CylinderGeometry(0.013, 0.013, 0.64, 8), new T.MeshLambertMaterial({ color: 0x141414 }));
        pole.position.y = -0.31;
        const flag = new T.Mesh(new T.BoxGeometry(0.012, 0.32, 0.4), new T.MeshLambertMaterial({ color: 0xff7512 }));
        flag.position.set(0, -0.46, 0.2);
        wrist.add(pole, flag);
      }
      const booking = i === 22 && index ? new T.Mesh(new T.BoxGeometry(0.11, 0.17, 0.014), new T.MeshLambertMaterial()) : null;
      if (booking) {
        booking.position.y = -0.16;
        wrist.add(booking);
      }
      return { hip, shin, ankle, shoulder, elbow, wrist, booking, side: index ? 1 : -1 };
    });
    let id: number | undefined,
      phase = 0,
      yaw = 0,
      speed = 0,
      lastX = 0,
      lastZ = 0,
      arms = 0,
      fall = 0,
      gaze = 0,
      bank = 0,
      preferred = 1;
    return (f: MatchFrame, actors: MatchActors, events: MatchEvent[], elapsed: number, strike: ReturnType<typeof release>) => {
      const { coords, slots, bm, bym, viewFrame, fps } = f;
      const { officials, poses, offsideSide, recentCardEv } = actors;
      const pos = coords[i],
        pid = official ? -i : slots[i];
      if (!pos && !official) {
        mesh.visible = false;
        id = undefined;
        return;
      }
      const reset = elapsed < 0 || id !== pid;
      const dt = reset ? 0 : elapsed;
      const damp = (a: number, b: number, rate: number) => (reset ? b : lerp(a, b, 1 - Math.exp(-dt * rate)));
      const x = pos?.xm ?? (i === 22 ? officials.refX : i === 23 ? officials.ar1X : officials.ar2X);
      const z = pos?.ym ?? (i === 22 ? officials.refY : i === 23 ? -1.55 : f.W + 1.55);
      if (id !== pid) {
        id = pid;
        mesh.visible = true;
        const player = people.get(pid),
          random = randomStream(pid * 9187),
          look = looks?.[pid];
        const tone = clamp((look?.skin_tone ?? Math.floor(random() * 6) + 1) - 1, 0, 5);
        const style = look?.hair_style ?? ["Short crop", "Fade", "Quiff", "Short crop", "Buzz"][Math.floor(random() * 5)];
        const colour =
          HAIR_COLOURS[look?.hair_colour ?? ""] ?? ["#281d15", "#50372a", "#181613", "#121113", "#785339"][Math.floor(random() * 5)];
        const hair = bones[15];
        hair.scale.set(1, /curl|afro|quiff|pompadour|spiky/i.test(style) ? 1.22 : /buzz|fade/i.test(style) ? 0.955 : 1.03, 1);
        if (/shaved|bald/i.test(style)) hair.scale.setScalar(0.84);
        hair.rotation.z = /part|comb/i.test(style) ? 0.09 : 0;
        const boot = ["#161a20", "#cbcfd3", "#ec592f", "#dbe460", "#1c6c89", "#18181a"][Math.floor(random() * 6)];
        dress(
          player,
          portraits,
          faces[tone][random() < 0.5 ? 0 : 1],
          skin[tone],
          colour,
          shirt,
          trim,
          official || keeper ? shirt : trim,
          boot,
          keeper,
        );
        const h = clamp((player?.height_cm || 182) / 182, 0.87, 1.14),
          build = look?.build;
        const width =
          build === "slim" ? 0.91 : build === "lean" ? 0.95 : build === "powerful" || build === "stocky" ? 1.09 : 0.97 + random() * 0.06;
        root.scale.set(h * width, h, h * width);
        preferred = (player?.left_foot ?? 0) > (player?.right_foot ?? 0) ? 1 : -1;
        if (keeper) limbs.forEach((l) => l.wrist.scale.set(1.6, 1.28, 1.44));
      }
      const time = viewFrame / fps,
        pose = poses.get(i);
      const moved = Math.hypot(x - lastX, z - lastZ);
      const pace = pos?.speed ?? (dt > 0 ? Math.min(8, moved / dt) : speed);
      lastX = x;
      lastZ = z;
      speed = damp(speed, clamp(pace, 0, 9), 11);
      const effort = ease((speed - 1.1) / 6.8),
        stride = ease(speed / 1.18);
      const length = (1.16 + speed * 0.331) * root.scale.y;
      if (reset) phase = (i * 0.337 + (time * speed) / length) % 1;
      else if (dt > 0 && moved < Math.max(0.96, dt * 12)) phase = (phase + moved / length) % 1;
      const angle = phase * 2 * PI;
      const contact = strike?.index === i ? strikePose(strike.age, strike.power) : undefined;
      const kick = contact?.blend ?? 0;
      const kickingSide = strike?.left === undefined ? preferred : strike.left ? 1 : -1;
      const challenge = actors.challenges.get(i) ?? 0;
      const throwAge = actors.throws.get(i);
      const throwing = throwAge === undefined ? 0 : ease((throwAge + 0.4) / 0.23) * (1 - ease((throwAge - 0.1) / 0.25));
      const acceleration = pos ? clamp((pos.ax * pos.vx + pos.ay * pos.vy) / Math.max(1, pos.speed), -6, 6) : 0;
      const save = keeper ? interception(f, events, i) : undefined;
      const dive = save?.weight ?? 0;
      const ready = keeper ? ease((24 - Math.hypot(bm - x, bym - z)) / 13) * (1 - dive) : 0;
      const toBall = Math.atan2(bm - x, bym - z);
      let target = PI / 2 - (pos?.angle ?? (i === 22 ? officials.refAngle : i === 23 ? PI / 2 : -PI / 2));
      if (keeper) target += wrap((x < f.L / 2 ? PI / 2 : -PI / 2) - target) * Math.max(ready, ease(dive / 0.31));
      if (strike && contact) target += wrap(strike.yaw - target) * kick;
      const turn = wrap(target - yaw);
      bank = damp(bank, clamp(turn, -1, 1), 7);
      if (reset) bank = 0;
      yaw = wrap(yaw + clamp(damp(0, turn, 11), reset ? -PI : -dt * 8.5, reset ? PI : dt * 8.5));
      gaze = damp(gaze, clamp(wrap(toBall - yaw), -0.86, 0.86), 9);
      const down = Number(pose === "down" || pose === "dive");
      fall = damp(fall, down, 9);
      arms = damp(arms, Number(pose === "arms_up" || pose === "jump" || pose === "hands_head"), 10);
      const jump = actors.jumps.get(i) ?? (pose === "jump" ? 0.245 * Math.max(0, sin(time * 6.1 + i)) ** 2 : 0);
      const drive = stride * (1 - dive) * (1 - fall);
      const swing = cos(angle + 0.78) * drive;
      const bob = -cos(2 * (angle - PI * Math.min(0.5, 0.72 / (length / root.scale.y))));
      const hips =
        0.967 +
        (0.018 + 0.021 * effort) * drive * bob -
        0.045 * drive -
        0.032 * effort -
        0.116 * ready -
        0.13 * challenge -
        0.03 * kick +
        0.004 * sin(time * 3 + i);
      root.position.set(x, root.scale.y * lerp(hips + jump - (save?.drop ?? 0), 0.216, fall), z);
      mesh.boundingSphere!.center.copy(root.position);
      root.rotation.set(
        fall * 1.38,
        yaw - swing * 0.092,
        (save?.lean ?? 0) * (save?.side ?? 1) * (x < f.L / 2 ? 1 : -1) - 0.03 * swing,
        "YXZ",
      );
      spine.rotation.set(
        0.057 + acceleration * 0.013 + 0.20 * challenge + 0.22 * effort + 0.07 * drive + 0.22 * ready - 0.16 * kick - 0.055 * arms,
        0.242 * swing + 0.22 * kick * kickingSide,
        -0.17 * bank * effort + 0.058 * swing + 0.16 * kick * kickingSide,
      );
      skull.rotation.set(
        -0.045 - 0.22 * effort - 0.12 * ready - clamp((f.bz - 1.3) / Math.max(5, Math.hypot(bm - x, bym - z)), -0.12, 0.34),
        gaze - 0.14 * swing,
        0.064 * bank,
      );
      for (const { hip, shin, ankle, shoulder, elbow, wrist, side, booking } of limbs) {
        const foot = footCycle(phase + (side === 1 ? 0 : 0.5), length / root.scale.y, effort);
        const strikeFoot = kickingSide === side;
        const reach = lerp(foot.forward * drive - 0.023 + challenge * (side === preferred ? 0.35 : -0.12), contact && strikeFoot ? contact.reach : 0.07, kick);
        const lift = lerp(foot.lift * drive, contact && strikeFoot ? contact.lift : 0, kick);
        const pitch = lerp(foot.pitch * drive, contact && strikeFoot ? contact.pitch : 0, kick);
        const leg = legAngles(reach, hips - 0.114 - lift - 0.08 * jump, pitch);
        hip.rotation.set(
          leg.hip * (1 - dive) + dive * (side * 0.24 - 0.18),
          0.04 * side,
          side * (0.045 + 0.21 * ready + 0.036 * dive + 0.06 * kick),
        );
        shin.rotation.x = lerp(leg.knee, 0.24 + 0.16 * side, dive);
        ankle.rotation.x = lerp(leg.ankle, 0.56, dive);
        const signal =
          side === 1 && ((i === 23 && offsideSide === "right") || (i === 24 && offsideSide === "left") || (i === 22 && !!recentCardEv));
        if (booking) {
          booking.visible = signal;
          booking.material.color.setHex(recentCardEv?.kind.type === "red" ? 0xef2a19 : 0xffda00);
        }
        const arm = swing * side;
        const liftArm = signal ? 1 : Math.max(throwing, arms * (1 - dive), dive, pose === "dive" ? fall : 0);
        const spread = signal ? 3.07 : dive > 0.03 ? 2.92 : pose === "hands_head" ? 2.21 : 2.39 + 0.15 * sin(time * 5 + i + side);
        shoulder.rotation.set(
          lerp(0.04 + (0.45 + 0.43 * effort) * arm + 0.32 * effort - 0.19 * ready, -0.27 * dive, liftArm),
          side * (0.12 + 0.17 * drive),
          lerp(side * (0.104 + 0.065 * drive + 0.405 * ready + 0.79 * kick + 0.95 * fall), side * spread, liftArm),
          "ZXY",
        );
        elbow.rotation.set(
          lerp(-0.24 - 0.44 * drive - 0.74 * effort - 0.23 * ready - 0.13 * arm, -0.14, liftArm),
          0,
          side * (pose === "hands_head" && dive < 0.04 ? 1.99 : 0.15) * liftArm,
        );
        if (throwAge !== undefined) {
          const forward = ease((throwAge + 0.17) / 0.29);
          shoulder.rotation.x = lerp(shoulder.rotation.x, -0.55 + 1.3 * forward, throwing);
          shoulder.rotation.z = lerp(shoulder.rotation.z, side * 2.97, throwing);
          elbow.rotation.x = lerp(elbow.rotation.x, -0.9 + 0.72 * forward, throwing);
        }
        wrist.rotation.x = -0.08 - 0.14 * effort;
      }
      // Arrest the landing against the turf, including the lower boot
      // during the side roll. The engine still owns both horizontal axes.
      if (dive > 0 || fall > 0.001) {
        root.updateMatrixWorld(true);
        let floor = 0;
        for (const { ankle, wrist, shin } of limbs) {
          for (const tip of [-0.04, 0.185]) floor = Math.min(floor, soles.set(0, -0.086, tip).applyMatrix4(ankle.matrixWorld).y);
          floor = Math.min(
            floor,
            soles.set(0, -0.12, 0).applyMatrix4(wrist.matrixWorld).y - 0.025,
            soles.setFromMatrixPosition(shin.matrixWorld).y - 0.057,
          );
        }
        root.position.y -= floor;
      }
    };
  });
  const step = (f: MatchFrame, actors: MatchActors, events: MatchEvent[], dt: number) => {
    const strike = release(f);
    for (const update of rigs) update(f, actors, events, dt, strike);
  };
  return { step, boots };
}
