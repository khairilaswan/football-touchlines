import { attention } from "./awareness";
import { pressure } from "./tackles";
import { ContactPose, PlayerContacts } from "./playerContact";
import { collect, guardArm, throwBall, throwIn } from "./handling";
import { playerSurface } from "./playerSurface";
import { duelLeg, duelPose, saveLimb } from "./duels";
import { stridePlan } from "./locomotion";
import { isDive, moveFrame } from "../tracking";
import * as T from "three";
import { hairFur } from "./hairFur";
import { presets, playerLevel, type Budget } from "./quality";
import { fitRig, identity } from "./identity";
import { clipFor, keeperCatch, Layers, reaction } from "./clips";
import {
  aerialReach,
  bootTarget,
  closestTouch,
  contactPoint,
  bootTurn,
  groundElbow,
  gestureArm,
  gestureContact,
  kneelHeight,
  kneelLeg,
  placeLeg,
  palmReach,
  Plant,
  reachHand,
  shrug,
} from "./ik";
import type { MatchConditions, MatchEvent, MatchVisuals, TeamSheet } from "../../../../types";
import type { MatchActors, MatchFrame } from "../matchFrame";
import { resolveAwayKit } from "../kitColors";
import { athleteGeometry, skeleton, uniform } from "./athlete";
import type { AthleteArt } from "./athleteModel";
import { athleteSurface, type Outfit } from "./athleteSurface";
import type { ShirtFronts } from "./brand";
import type { KitPattern } from "../../../../components/Kit";
import { ease, interception, release } from "./motion";
import { soleHeight, armCycle, stepPose, swingFreedom, strideShape, strideDynamics, supportLength, landingDrop, restingPose } from "./gait";
import { swingFor } from "./swingLibrary";
import { strikePose, techniqueFor, strikeTravel } from "./kicks";
import { closeStride, carryPhase, contactWeight, dribblePose, oppositeControl, isControl, touchIntensity } from "./dribble";
import { party, type Act, type Party } from "./celebrations";
import type { GoalReaction } from "../../../../goalReaction";
import { reactions } from "./reactions";
import { captains, coldWear } from "./coldWear";
import { PRESS } from "./capture";
import { Mover } from "./mover";
import { Actions } from "./actions";
import { kitChoice, PLAIN, wearFit } from "./kitChoices";

const { sin, cos, PI } = Math;
const { clamp, lerp } = T.MathUtils;
const wrap = (a: number) => Math.atan2(sin(a), cos(a));
/** What the figures of one team need to know about it. */
export type Side = Pick<TeamSheet, "starters" | "bench" | "kit_primary" | "kit_secondary" | "kit" | "captain_id">;

/** `dress` gives each place its own outfit, for a scene that is no match. There only a goalkeeper in goal moves like one. */
export function buildPlayers(
  scene: T.Object3D,
  home: Side,
  away: Side,
  portraits: HTMLImageElement,
  looks?: MatchVisuals["looks"],
  budget: Budget = presets.high,
  rain = false,
  modelled?: AthleteArt,
  fronts?: ShirtFronts,
  occasion?: Pick<MatchVisuals, "derby" | "returning" | "matchday">,
  conditions?: MatchConditions | null,
  dress?: (slot: number) => Outfit,
) {
  const people = new Map([...home.starters, ...away.starters, ...home.bench, ...away.bench].map((p) => [p.id, p]));
  const outfits = teamOutfits(home, away);
  outfits.forEach((side, team) => [side.outfield, side.keeper].forEach((outfit) => (outfit.front = fronts?.of(team, outfit))));
  const geometries = new Map<number, T.BufferGeometry>();
  // The code-built body: the fallback, and the touchline staff.
  function geometry(level: number) {
    if (!geometries.has(level)) geometries.set(level, athleteGeometry(level));
    return geometries.get(level)!;
  }
  const styles = new Int8Array(25).fill(-1);
  /** Short hair that is drawn strand by strand near the camera, in place of a modelled style. */
  const pelts: { pelt: T.SkinnedMesh; layers: (level: number) => number; grown: boolean }[] = [];
  function wear(i: number) {
    const fur = pelts[i],
      layers = fur?.grown ? fur.layers(levels[i]) : 0;
    models[i].geometry = modelled!.geometry(levels[i], layers ? -1 : styles[i], choices[i]);
    if (!fur) return;
    fur.pelt.visible = layers > 0;
    if (layers) fur.pelt.geometry = modelled!.scalp(layers);
  }
  const choices = Array.from({ length: 25 }, () => PLAIN);
  const models: T.SkinnedMesh[] = [];
  const kits: (((pixels: number, intro?: number) => void) | undefined)[] = [];
  /** How far each player's fingers curl, right then left. The code-built hands do not. */
  const grips: (T.Vector2 | undefined)[] = [];
  const profiles: ReturnType<typeof identity>[] = [];
  const levels = new Int8Array(25).fill(1);
  const displayBall = new T.Vector3();
  let handBall: T.Vector3 | undefined;
  const soles = new T.Vector3(),
    targetFoot = new T.Vector3(),
    impact = new T.Vector3(),
    targetHand = new T.Vector3(),
    localBall = new T.Vector3(),
    otherBall = new T.Vector3(),
    footGoal = new T.Vector3(),
    rolling = new T.Vector3(),
    raised = new T.Quaternion();
  const boots: T.Bone[] = [],
    centres: T.Vector3[] = [];
  const contacts = new PlayerContacts();
  const rigs = Array.from({ length: 25 }, (_, i) => {
    const official = i >= 22,
      goal = !official && i % 11 === 0,
      team = i < 11 ? 0 : 1;
    const outfit: Outfit = dress?.(i) ?? (official ? OFFICIAL : goal ? outfits[team].keeper : outfits[team].outfield);
    const keeper = goal && outfit.keeper;
    const { shirt, trim } = outfit;
    const modelSurface = modelled ? athleteSurface(modelled, budget, rain) : undefined;
    const painter = modelled ? undefined : uniform(budget.atlas);
    const { material, animate } = modelSurface ?? playerSurface(painter!.map, budget, keeper, rain);
    const mesh = new T.SkinnedMesh(modelled ? modelled.geometry(1, -1) : geometry(1), material);
    models.push(mesh);
    grips.push(modelSurface?.grip);
    const rig = skeleton(modelled?.meta.config, modelled?.meta.arms),
      bones = rig.bones;
    const [root, spine, skull] = bones;
    centres.push(root.position);
    mesh.add(root);
    mesh.bind(rig);
    mesh.boundingSphere = new T.Sphere(new T.Vector3(), 2.25);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    kits.push(modelSurface?.bindBody(mesh));
    scene.add(mesh);
    const hair = modelled && budget.detail >= 2 ? hairFur(budget) : undefined;
    if (modelled && hair) {
      const pelt = new T.SkinnedMesh(modelled.scalp(hair.layers(0)), hair.material);
      pelt.bind(rig, mesh.bindMatrix);
      pelt.boundingSphere = mesh.boundingSphere;
      pelt.morphTargetInfluences = mesh.morphTargetInfluences;
      pelt.receiveShadow = true;
      mesh.add(pelt);
      pelts.push({ pelt, layers: hair.layers, grown: false });
    }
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
      return { hip, shin, ankle, shoulder, elbow, wrist, booking, plant: new Plant(), side: index ? 1 : -1 };
    });
    // Move with the runner through contact, then slow to plant the boot.
    // At age zero this is exactly the recorded world-space point.
    function guideBoot(f: MatchFrame, pose: ReturnType<typeof dribblePose>, side: number, out: T.Vector3) {
      const pos = f.coords[i]!;
      const follow = pose.age <= 0 ? pose.age : 0.04 * (1 - Math.exp(-pose.age / 0.04));
      contactPoint(f, pose.move, impact);
      impact.x += pos.vx * follow;
      impact.z += pos.vy * follow;
      // The body is already running onto the ball. Pulling the pelvis
      // down for each distant contact produces a squat on every step.
      const turn = bootTarget(root, bones[side === 1 ? 9 : 3], impact, yaw, side, 0, false, out, pose.move.surface, true);
      out.x += (sin(yaw) * pose.forward + cos(yaw) * pose.across) * profile.scale;
      out.z += (cos(yaw) * pose.forward - sin(yaw) * pose.across) * profile.scale;
      out.y += pose.lift * profile.scale;
      return turn;
    }
    const layers = new Layers();
    const contactPose = !official && !keeper && !dress ? new ContactPose() : undefined;
    const balance = new Float32Array(layers.values.length);
    const chest = bones[16],
      neck = bones[17];
    let profile = identity(-i);
    let mover: Mover | undefined;
    let actions: Actions | undefined;
    let id: number | undefined,
      phase = 0,
      strideIndex = -1,
      strideLength = 1.6,
      yaw = 0,
      turnRate = 0,
      speed = 0,
      acceleration = 0,
      brake = 0,
      start = 0,
      plantLoad = 0,
      shielding = 0,
      carrying = 0,
      lead = 0,
      contain = 0,
      pushAway = 0,
      forward = 1,
      across = 0,
      pivot = 0,
      lastX = 0,
      lastZ = 0,
      roomX = 0,
      roomZ = 0,
      shoulderLoad = 0,
      jockey = 0,
      strayX = 0,
      strayZ = 0,
      arms = 0,
      fall = 0,
      gaze = 0,
      watch = 0,
      prepare = 0,
      braceSide = 0,
      guard = 0,
      cradle = 0,
      bank = 0,
      fatigue = 0,
      strain = 0,
      breath = 0;
    return (
      f: MatchFrame,
      actors: MatchActors,
      events: MatchEvent[],
      elapsed: number,
      legacyStrike: ReturnType<typeof release>,
      act: Act | undefined,
      leader: boolean,
    ) => {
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
      if (reset) modelSurface?.resetMotion();
      // A paused redraw can change the camera, but must not advance the
      // skeleton or reacquire a foot plant at the same timestamp.
      if (!reset && elapsed === 0) return;
      const dt = reset ? 0 : elapsed;
      const damp = (a: number, b: number, rate: number) => (reset ? b : lerp(a, b, 1 - Math.exp(-dt * rate)));
      mesh.visible = true;
      if (id !== pid) {
        id = pid;
        const player = people.get(pid);
        profile = identity(pid, player, looks?.[pid], modelled?.meta);
        profiles[i] = profile;
        if (modelSurface) {
          choices[i] = official ? PLAIN : { ...kitChoice(pid, player), collar: outfit.details?.collar };
          styles[i] = modelSurface.dress(player, profile, outfit, coldWear(pid, outfit.keeper, official, conditions), choices[i]);
          if (hair) pelts[i].grown = hair.dress(profile);
          wear(i);
        } else painter!.dress(player, portraits, profile, shirt, trim, outfit.shorts, keeper);
        fitRig(mesh, profile, outfit.keeper, !!modelled);
        wearFit(mesh, choices[i]);
        mover = modelled?.motion && new Mover(modelled.motion, profile.scale, profile.leg, profile.seed, keeper);
        actions = official || !modelled?.motion ? undefined : new Actions(modelled.motion, profile);
      }
      modelSurface?.captain(leader);
      // An action can take the body a stride off the recorded track.
      const action = f.tracked ? actions?.update(f, i) : undefined;
      const acting = action?.acts.reduce((most, a) => Math.max(most, a.weight), 0) ?? 0;
      const press = official || keeper || act || !pos ? undefined : pressure(f, i);
      const available = 1 - acting;
      // A crossing of the two tracks must not kick the marker backwards
      // at sprint speed as the nearest shoulder changes.
      const collision = contactPose && contacts.bodies[i];
      const adjustX = damp(roomX, collision?.x ?? 0, 17) - roomX;
      const adjustZ = damp(roomZ, collision?.z ?? 0, 17) - roomZ;
      const share = reset ? 1 : Math.min(1, 1.8 * dt / Math.max(1e-6, Math.hypot(adjustX, adjustZ)));
      roomX += adjustX * share;
      roomZ += adjustZ * share;
      const shiftX = (action?.x ?? 0) + roomX * available;
      const shiftZ = (action?.z ?? 0) + roomZ * available;
      const x = (pos?.xm ?? (i === 22 ? officials.refX : i === 23 ? officials.ar1X : officials.ar2X)) + shiftX;
      const z = (pos?.ym ?? (i === 22 ? officials.refY : i === 23 ? -1.55 : f.W + 1.55)) + shiftZ;
      const extraX = dt > 0 ? (shiftX - strayX) / dt : 0,
        extraZ = dt > 0 ? (shiftZ - strayZ) / dt : 0;
      strayX = shiftX;
      strayZ = shiftZ;
      const { preferred, movement } = profile;
      const recorded = f.tracked ? release(f, i) : legacyStrike?.index === i ? legacyStrike : undefined;
      const strike = action?.covers(recorded?.move) ? undefined : recorded;
      const technique = strike?.move ? techniqueFor(strike.move, profile.seed) : undefined;
      const form = strike?.move && technique ? swingFor(strike.move, profile.seed, technique) : undefined;
      const touch = closestTouch(f, i);
      const touchAge = touch ? (viewFrame - moveFrame(touch, fps)) / fps : Infinity;
      const contactWindow = form ? Math.min(0.126, touchAge < 0 ? form.load * 0.6 : form.follow * 0.42) : 0.126;
      if (touch) contactPoint(f, touch, impact);
      const glove = keeper && touch?.kind === "keeper_touch";
      const holding = keeper && f.carrierIdx === i && f.bz > 0.35;
      const caught = glove && keeperCatch(f, touch);
      const header = !action && touch?.kind === "header";
      const bootTouch = !!touch && !glove && !header && impact.y < 1.04;
      const fitness = pos?.condition?.fitness ?? profile.condition;
      const reserve = pos?.condition?.reserve ?? 1;
      fatigue = damp(fatigue, ease((0.93 - fitness) / 0.62) * (1 - 0.13 * profile.stamina), 2.2);
      strain = damp(strain, pos?.condition?.overdrafting ? 1 : ease((0.49 - reserve) / 0.49) * 0.79, reserve < 0.3 ? 4 : 1.3);
      const time = viewFrame / fps;
      const kneel = act?.kneel ?? 0;
      const posed = poses.get(i);
      // The fixed hands-on-head hold is for 2D. Never bring it back as a
      // shorter 3D reaction fades or after a card at the end of a period.
      const pose = posed === "hands_head" || (act && (posed === "arms_up" || posed === "jump")) ||
        (action && (posed === "down" || posed === "dive")) ? undefined : posed;
      const moved = Math.hypot(x - lastX, z - lastZ);
      const vx = (pos?.vx ?? 0) + extraX,
        vz = (pos?.vy ?? 0) + extraZ;
      const pace = action ? Math.hypot(vx, vz) : pos?.speed ?? (reset ? 0 : dt > 0 ? Math.min(8, moved / dt) : speed);
      lastX = x;
      lastZ = z;
      const delivery = !official && f.moves.length ? throwIn(f, i, preferred, profile.scale) : undefined;
      const throwing = delivery?.grip ?? 0;
      const plantThrow = delivery?.plant ?? 0;
      const onBall = f.carrierIdx === i && !keeper && !delivery;
      carrying = damp(carrying, Number(onBall), 12);
      const contact = strike ? strikePose(strike.age, strike.power, technique, movement.carriage, form) : undefined;
      const kick = contact?.blend ?? 0;
      const control = carrying * (1 - kick);
      speed = damp(speed, clamp(pace, 0, 9), 11 - 4 * control);
      const effort = ease((speed - 1.1) / 6.8),
        stride = ease(speed / 1.18);
      const plan = stridePlan(f, i, reset ? -1 : strideIndex, reset ? undefined : yaw);
      strideIndex = plan?.sample.index ?? -1;
      const planned = plan?.length ?? 1.16 + speed * 0.331;
      const naturalLength = mover ? mover.strideLength(speed, plan?.short) : planned;
      const carryingLength = Math.min(naturalLength, 0.85 + 0.36 * speed);
      const nextLength = onBall ? closeStride(f, i, speed, carryingLength) : carryingLength;
      strideLength = damp(strideLength, lerp(naturalLength, nextLength, control), 11 - 4 * control);
      // Bound cadence for short-legged and tiring players, especially
      // during a fast change of direction. Advance by actual metres covered.
      const desired = strideLength * profile.scale * profile.stride * movement.rhythm * (1 - 0.08 * fatigue - 0.055 * strain);
      const length = Math.max(desired * (0.44 + 0.56 * ease(speed / 1.35)), speed / (2.48 - 0.16 * control), 0.52);
      const offset = bootTouch && plan ? (impact.x - x) * cos(plan.yaw) - (impact.z - z) * sin(plan.yaw) : 0;
      const touchSide = touch?.left !== undefined ? (touch.left ? 1 : -1) : Math.abs(offset) > 0.1 ? Math.sign(offset) : preferred;
      const dribble = bootTouch && pos && isControl(touch) ? dribblePose(f, touch, profile.seed, touchAge, touchSide, speed) : undefined;
      const proximity = dribble?.weight ?? (touch ? contactWeight(f, touch, touchAge, touch === strike?.move ? contactWindow : 0.17) : 0);
      // A control with the other foot may overlap the pass wind-up.
      const kickingSide = strike?.left !== undefined ? (strike.left ? 1 : -1) : touchSide;
      const duelMove = official || keeper ? undefined : duelPose(f, i, preferred, profile.seed);
      // The recorded plan owns the tackler and any actual fall. The other
      // player still has to ride the challenge, even with motion loaded.
      const runner = duelMove && !duelMove.fall && !duelMove.form ? duelMove : undefined;
      const duel = action ? undefined : duelMove;
      const challenge = duel?.form ? duel.weight : 0;
      const tumble = duel?.fall ? duel : undefined;
      const accel = pos ? clamp((pos.ax * pos.vx + pos.ay * pos.vy) / Math.max(1, pos.speed), -6, 6) : 0;
      // Close control produces small speed reversals between touches.
      // Absorb them at the ankles instead of pitching the spine forward
      // and back for each step.
      acceleration = damp(acceleration, accel, 10 - 6 * control);
      const effortChange = lerp(accel, acceleration, control);
      plantLoad = damp(plantLoad, plan?.plant ?? 0, 12);
      brake = damp(brake, Math.max(plan?.brake ?? 0, plantLoad, ease(-effortChange / 6)), 10 - 5 * control);
      start = damp(start, Math.max(plan?.start ?? 0, stride * ease(effortChange / 6)), 10 - 5 * control);
      const save = keeper && !action ? interception(f, events, i) : undefined;
      const attempt = keeper ? action?.acts[action.acts.length - 1] : undefined;
      const diving = attempt?.dive;
      const spreading = attempt && attempt.clip === modelled?.motion?.spread;
      const dive = save?.weight ?? 0;
      const diveSide = (save?.side ?? 1) * (x < f.L / 2 ? 1 : -1);
      let gloveSide = preferred;
      if (glove && diving) gloveSide = impact.y > 1.65 ? -diving.side : diving.side;
      else if (spreading) gloveSide = attempt.mirror ? -1 : 1;
      else if (glove && touch.contact) {
        const across = f.fy(f.at(touch.frame, 4 + i * 2) / 10) - f.fy(touch.contact[1] / 100);
        gloveSide = Math.sign(across * (x < f.L / 2 ? 1 : -1)) || preferred;
      }
      const distance = Math.hypot(bm - x, bym - z);
      const close = keeper ? ease((11 - distance) / 8) : 0;
      const gathering = keeper && f.moves.find(m => {
        if (m.slot !== i || m.kind !== "keeper_touch" || !keeperCatch(f, m)) return false;
        const age = (viewFrame - moveFrame(m, fps)) / fps;
        return age >= -0.34 && age < 0.9;
      });
      const catchAge = gathering ? (viewFrame - moveFrame(gathering, fps)) / fps : Infinity;
      const gather = gathering ? collect(gathering, catchAge) : undefined;
      const scoop = action ? 0 : (gather?.depth ?? 0) * (1 - dive);
      const cover = action ? 0 : (gather?.cover ?? 0) * (1 - dive);
      // Fetching the ball and putting it down before a restart.
      const taking = f.taking?.slot === i && action ? f.taking : undefined;
      const secured = !delivery && (holding || (!!gather && catchAge >= 0 && catchAge < 0.16));
      const distribute = secured && strike ? ease((strike.age + 0.265) / 0.235) : 0;
      cradle = damp(cradle, Number(secured) * (1 - distribute), 18);
      // Get set at the strike, including free kicks beyond the normal
      // guarding distance. Land the split step before driving either way.
      let setAge = Infinity;
      if (keeper) for (const m of f.moves) {
        if (m.slot === i && m.kind === "keeper_set") setAge = (viewFrame - moveFrame(m, fps)) / fps;
      }
      const alert = ease((setAge + 0.4) / 0.28) * (1 - ease((setAge - 1.2) / 0.55));
      guard = damp(guard, keeper && f.carrierIdx !== i && !taking ? Math.max(alert, ease((24 - distance) / 13)) * (1 - (act?.upset ?? 0)) : 0, 12);
      const ready = guard * (1 - dive) * (1 - scoop) * (1 - plantThrow);
      const spring = ready * (1 - ease(Math.abs(setAge + 0.015) / 0.085));
      const compress = ready * (0.6 * (1 - ease(Math.abs(setAge + 0.16) / 0.12)) + 1 - ease(Math.abs(setAge - 0.108) / 0.135));
      const toBall = Math.atan2(bm - x, bym - z);
      let target = plan?.yaw ?? PI / 2 - (pos?.angle ?? (i === 22 ? officials.refAngle : i === 23 ? PI / 2 : -PI / 2));
      const containWeight = press && !press.shielding ? press.weight * (1 - ease((speed - 1.7) / 2.8)) : 0;
      jockey = damp(jockey, containWeight, 12);
      if (press && !press.shielding) target += clamp(wrap(toBall - target), -1.12, 1.12) * jockey * ease(distance / 0.38);
      if (keeper) {
        const field = x < f.L / 2 ? PI / 2 : -PI / 2;
        const track = ease((distance - 0.45) / 1.25) * (1 - ease(dive / 0.45));
        const face = field + clamp(wrap(toBall - field), -1.36, 1.36) * track;
        target += wrap(face - target) * Math.max(guard, ease(dive / 0.31), scoop);
      }
      if (delivery) target += wrap(delivery.yaw - target) * plantThrow;
      if (strike && contact && touch?.surface !== "heel") target += wrap(strike.yaw - target) * kick;
      if (header) {
        const bearing = Math.atan2(impact.x - x, impact.z - z);
        target += clamp(wrap(bearing - target), -1.45, 1.45) * (1 - ease(Math.abs(touchAge) / 0.35));
      }
      if (act) target += wrap(act.yaw - target) * act.turn;
      const protesting = act?.look === undefined ? 0 : (act.watch ?? act.upset ?? 0) * (1 - Math.max(acting, kick, fall, challenge, throwing));
      if (act?.look !== undefined) target += wrap(act.look - target) * protesting * (1 - ease((speed - 0.45) / 1.8));
      if (action?.face) target += wrap(action.yaw - target) * action.face;
      const turn = wrap(target - yaw);
      bank = damp(bank, clamp(turn + 0.65 * (plan?.curve ?? 0), -1, 1), 7);
      if (reset) bank = 0;
      // Build angular velocity through a cut. A target changing shoulders
      // must not send the hips from full left to full right in one frame.
      const responseTime = 10 + profile.agility * 2.5;
      const desiredTurn = dt > 0 ? clamp(damp(0, turn, responseTime) / dt, -7.2, 7.2) : 0;
      turnRate = damp(turnRate, desiredTurn, 27 + 14 * Math.max(kick, plan?.receive ?? 0));
      const yawStep = reset ? turn : turnRate * dt;
      yaw = wrap(yaw + yawStep);
      if (delivery) yaw += wrap(delivery.yaw - yaw) * plantThrow;
      // A stationary defender turns with alternating small steps, instead
      // of dragging both soles through the turf as the torso pivots.
      pivot = damp(pivot, dt ? ease((Math.abs(yawStep) / dt - 0.6) / 3) * (1 - stride) : 0, 16);
      if (reset) phase = (movement.phase + (time * speed) / length) % 1;
      else if (moved < Math.max(0.96, dt * 12)) phase = (phase + moved / length + (pivot * Math.abs(yawStep)) / 3.15) % 1;
      if (pos && speed > 0.35 && (reset || (dt > 0 && moved < Math.max(0.96, dt * 12)))) {
        // A filtered speed may still be nonzero just after a stop.
        // Limit steering by the actual step so the cycle can't reverse.
        const rate = reset
          ? speed / length
          : Math.min(2.7, (moved * 1.5) / (dt * length), lerp(moved / dt, speed, 0.72 * control) / length);
        phase = carryPhase(f, i, phase, rate, reset ? -1 : dt);
      }
      const angle = phase * 2 * PI;
      const receive = plan?.receive ?? 0;
      const look = pos && !keeper ? attention(f, i, yaw, profile, receive) : undefined;
      // Shoulders follow a fraction later than the eyes. Leave contact,
      // fall and aerial poses in charge throughout their own actions.
      const attentionWeight = 1 - Math.max(kick, challenge, fall, throwing, Number(header));
      watch = damp(watch, (look?.chest ?? 0) * attentionWeight * (1 - protesting), 9);
      const glance = look ? look.head * attentionWeight * (1 - (act?.turn ?? 0)) : clamp(wrap(toBall - yaw), -0.86, 0.86);
      // Waiting to take a dead ball, they look for a team-mate here, then there.
      const around = taking?.scan ? glance + (0.75 * sin(Math.floor(time / 1.6 + 7 * profile.seed) * 91.7 + i) - glance) * taking.scan : glance;
      const focus = act?.look === undefined ? around : lerp(around, clamp(wrap(act.look - yaw), -1.02, 1.02), protesting);
      const nextGaze = damp(gaze, focus, look ? 16 : 9);
      // A new marker can become closest mid-glance. Limit neck speed
      // when the target changes shoulders, including across the yaw seam.
      gaze = reset || !look ? nextGaze : gaze + clamp(nextGaze - gaze, -dt * 8, dt * 8);
      const load = receive * attentionWeight * (1 - 0.75 * effort);
      prepare = damp(prepare, load * (0.72 + 0.28 * (look?.pressure ?? 0)), 16);
      braceSide = damp(braceSide, touch?.kind === "control" ? load * touchSide : 0, 15);
      const down = Number(pose === "down" || pose === "dive");
      fall = tumble?.grounded ?? damp(fall, down, 9);
      arms = damp(arms, Number(!delivery && (pose === "arms_up" || pose === "jump")), 10);
      animate(
        time,
        profile.offset,
        effort,
        fatigue,
        strain,
        (!delivery && pose === "arms_up") || pose === "jump" ? 1 : (act?.joy ?? 0),
        act?.upset ?? 0,
        Math.max(dive, fall),
      );
      const targetHeight = Math.atan2(f.bz + .11 - profile.height * .93, Math.max(2, Math.hypot(bm - x, bym - z)));
      modelSurface?.attend(time, profile.offset, focus - .8 * gaze, targetHeight * (1 - protesting) * .53);
      const jump = (action ? undefined : actors.jumps.get(i)) ?? act?.lift ?? (pose === "jump" ? 0.245 * Math.max(0, sin(time * 6.1 + i)) ** 2 : 0);
      const drive = stride * (1 - dive) * (1 - fall) * (1 - plantThrow) * (1 - scoop);
      const travelSpeed = Math.max(0.24, pos?.speed ?? 0);
      forward = damp(forward, pos ? (pos.vx * sin(yaw) + pos.vy * cos(yaw)) / travelSpeed : 1, 18);
      across = damp(across, pos ? (pos.vx * cos(yaw) - pos.vy * sin(yaw)) / travelSpeed : 0, 18);
      const reverse = Math.max(0, -forward);
      shielding = damp(shielding, press?.shielding ? press.weight : 0, 12);
      shoulderLoad = damp(shoulderLoad, press?.shielding ? press.weight * Math.sin(press.bearing - yaw) : 0, 14);
      const closing =
        pos && !keeper && f.possession.team !== null && f.possession.team !== pos.team
          ? ease((6 - Math.hypot(bm - x, bym - z)) / 4.2) * (1 - ease((speed - 2.15) / 2.6))
          : 0;
      contain = damp(contain, closing * (1 - challenge), 8);
      pushAway = damp(pushAway, bank * start, 6);
      // Run onto a long knock-on over several steps. Leave space in front
      // for the recorded stride to finish its swing before the foot lands.
      const ahead = (bm - x) * sin(yaw) + (bym - z) * cos(yaw);
      lead = damp(
        lead,
        onBall && f.possession.phase === "held" && f.bz < 0.3
          ? (action ? 0.33 : 0.43) * ease((ahead - 0.33) / 0.72) * ease(speed / 4.3) - 0.1 * ease((0.29 - ahead) / 0.36)
          : 0,
        6,
      );
      const strideX = x + sin(yaw) * lead + (act?.dx ?? 0),
        strideZ = z + cos(yaw) * lead + (act?.dz ?? 0);
      const running = 0.45 * ease((speed - 1.45) / 1.95) + 0.55 * ease((speed - 2.7) / 4.6);
      const shape = strideShape(movement, running, across, reverse, carrying);
      const dynamics = strideDynamics(movement, time, start, brake, plantLoad, control);
      // Counter the thigh, not the boot. At full pace the knee is already
      // driving forward while the heel is still behind the hips.
      const armAngle = angle + 0.38 + 1.33 * running;
      const swing = cos(angle + 0.72 * running) * drive * (1 - 0.17 * fatigue) * (1 - kick * 0.72) * (1 - 1.78 * reverse);
      breath = reset ? (time * 0.47 + profile.offset) % 1 : (breath + dt * (0.47 + 0.29 * effort + 0.12 * fatigue)) % 1;

      layers.reset();
      layers.add("breathe", breath, 1 - drive);
      layers.add("walk", phase, drive * (1 - ease((speed - 1.2) / 1.25)));
      layers.add("jog", phase, drive * ease((speed - 1.2) / 1.25) * (1 - effort));
      layers.add("sprint", phase, drive * effort);
      const sideways = across;
      layers.add("shuffle", phase, drive * Math.abs(sideways), Math.sign(sideways));
      layers.add("backpedal", phase, drive * reverse);
      layers.add("bank", phase, drive * Math.abs(bank) * (1 - 0.3 * profile.balance), -Math.sign(bank));
      layers.add("brake", phase, drive * brake * (1 - control * 0.58));
      layers.add("accelerate", phase, start * (1 - control * 0.55));
      const carry = carrying * drive * (1 - kick) * profile.control;
      layers.add("quickFeet", phase, carry * (1 - running));
      layers.add("openRun", phase, carry * running);
      layers.add("contain", phase, contain * (1 - fall) * (1 - kick), preferred);
      layers.add("pushAway", phase, drive * Math.abs(pushAway), -Math.sign(pushAway));
      layers.add("shield", phase, shielding * (1 - effort) * (1 - kick), preferred);
      layers.add("tired", breath, fatigue);
      layers.add("gasping", breath, strain * (1 - 0.54 * drive));
      layers.add("rest", breath, Math.max(fatigue, strain) * (1 - drive) * (1 - arms) * (1 - ready));
      const reactionClip = reaction(pose, keeper, profile.flair);
      if (reactionClip && !throwing) layers.add(reactionClip, time * 0.78 + profile.offset, pose === "down" ? fall : arms);
      if (keeper) {
        layers.add("set", breath, ready * (1 - drive));
        layers.add("rush", phase, ready * drive);
      }
      let split = 0, block = 0, stepAcross = 0, blockSide = preferred;
      for (const move of f.moves) {
        if (move.slot !== i) continue;
        const age = (viewFrame - moveFrame(move, fps)) / fps;
        // Choose the take from the approach, so decelerating through a
        // tackle or a header can't switch clips halfway through the pose.
        const approach = move.kind === "tackle" || move.kind === "header" || move.kind === "touch"
          ? f.motionAt(i, Math.max(0, moveFrame(move, fps) - 0.1 * fps))
          : undefined;
        const clip = clipFor(f, move, approach?.speed ?? speed);
        const side =
          (move.kind === "contact" || move.kind === "tackle") && duel
            ? duel.side
            : move.left === undefined
              ? kickingSide
              : move.left
                ? 1
                : -1;
        const weight = move.kind === "tackle" ? profile.tackle : move.kind === "shot" ? profile.power : 1;
        if (clip && !(delivery && move.kind === "throw")) {
          // Don't stack a full receiving pose on every short footfall.
          // A true first touch still absorbs the weight of the incoming pass.
          const carryWeight = move.kind === "carry" ? touchIntensity(move, speed) * (move.control === "close" ? 0.16 : 0.46) : 1;
          layers.addMove(clip, move, profile.seed, age, weight * carryWeight, side);
        }
        if (move.kind === "keeper_set") split = Math.max(split, 1 - ease(Math.abs(age) / 0.13));
        if (keeper && move.kind !== "keeper_set" && (move.save === "step" || move.save === "spread")) {
          const direction = sin((move.direction ?? 0) * PI / 128) * (f.flip ? -1 : 1);
          const side = Math.sign(direction * (x < f.L / 2 ? -1 : 1)) || preferred;
          if (move.save === "step") stepAcross = side * (1 - ease(Math.abs(age - 0.13) / 0.18));
          else {
            blockSide = side;
            block = Math.max(block, 1 - ease(Math.abs(age - 0.08) / 0.36)) * (1 - scoop);
          }
        }
        if (move.control === "heavy" || move.kind === "contact") layers.add("regain", age - 0.34, 0.65, side);
        if (isDive(move) && save) {
          const direction = diveSide;
          layers.add((move.save ? move.save === "high" : f.at(move.frame, 2) > 11) ? "highDive" : "lowDive", age - 0.22, 1, direction);
          layers.add("land", age - 0.55, 1, direction);
          layers.add("rise", age - 0.96, 1, direction);
        }
      }
      // Smooth the accumulated upper-body pose. The contact foot below
      // still follows the recorded subframe, including a one-touch pass.
      const settleBody = control * (1 - dive) * (1 - fall) * (1 - challenge);
      const response = damp(0, 1, 12);
      for (let k = 0; k < balance.length; k++) {
        balance[k] = lerp(balance[k], layers.values[k], response);
        layers.values[k] = lerp(layers.values[k], balance[k], settleBody);
      }
      const [lean, twist, roll, drop, armPitch, spreadArm, curl, nod] = layers.values;
      const balanceSpread = spreadArm > 0.23 && !keeper ? 0.23 + 0.32 * Math.tanh((spreadArm - 0.23) / 0.32) : spreadArm;
      const aerial = header ? 1 - ease(Math.abs(touchAge) / 0.35) : 0;
      const free = act ? 1 - Math.max(acting, kick, throwing, plantThrow, challenge, fall, dive, scoop, block, aerial, cradle, proximity) : 0;
      const steadyHead = drive * (1 - Math.max(kick, challenge, throwing, arms, dive, fall, aerial));
      const reachSide = header ? clamp((impact.x - x) * cos(yaw) - (impact.z - z) * sin(yaw), -0.43, 0.43) * aerial : 0;
      const aim = header ? clamp((impact.x - x) * sin(yaw) + (impact.z - z) * cos(yaw), -0.55, 0.55) * aerial : 0;
      const support = supportLength(length / profile.scale, running, shape.span);
      const midStance = angle - PI * support;
      // Walkers vault over the support leg. Runners compress it on landing.
      const bob = cos(2 * midStance) * (1 - 2 * ease((speed - 1.6) / 1.5));
      const idle = (1 - prepare) * (1 - drive) * (1 - kick) * (1 - fall) * (1 - dive) * (1 - pivot);
      const rest = restingPose(time, movement, preferred, Math.max(ready, proximity, challenge, shielding, throwing));
      const stagger = rest.stagger * idle;
      const reachWeight = ease(speed / 0.46) * (1 - fall) * (1 - dive);
      const baseHips =
        profile.hips -
        rest.drop * idle -
        landingDrop(profile.leg, length / profile.scale, running, angle, shape.span) * drive * (1 - kick) +
        split * 0.035 -
        0.047 * plantLoad -
        clamp(drop, -0.08, 0.235) +
        shape.bounce * drive * bob * clamp(profile.bob, 0.84, 1.13) * (1 - 0.34 * running) -
        0.047 * drive -
        0.015 * effort -
        (0.085 + 0.073 * close) * ready -
        (duel?.sink ?? 0) -
        (0.03 + (contact?.dip ?? 0)) * kick +
        0.004 * sin(breath * 2 * PI);
      const carryHips =
        profile.hips -
        0.045 -
        0.039 * drive -
        0.022 * effort -
        0.023 * plantLoad -
        0.014 * running +
        shape.bounce * drive * bob * 0.71 -
        clamp(drop, -0.04, 0.1) * 0.32;
      const hips = lerp(baseHips, carryHips, settleBody) - 0.036 * prepare - (act?.dip ?? 0);
      const rise = header ? clamp(impact.y - 0.12 - (hips + 0.81) * profile.scale, -0.12, 0.65) : jump;
      // Transfer weight to the support foot before a cut or a boot contact.
      const shift =
        0.105 * stepAcross - blockSide * 0.073 * block +
        rest.shift * idle +
        drive * ((shape.sway + 0.042 * plantLoad) * cos(midStance) - 0.035 * bank) * (1 - kick) -
        braceSide * 0.032 -
        kickingSide * 0.049 * kick -
        touchSide * (bootTouch ? 0.028 * proximity : 0);
      root.position.set(
        strideX + cos(yaw) * shift,
        root.scale.y * lerp(hips - (save?.drop ?? 0), 0.216, fall) + lerp(jump, rise, proximity) * (1 - fall),
        strideZ - sin(yaw) * shift,
      );
      if (delivery) {
        const { x, anchor, transfer, load } = delivery;
        root.position.x = lerp(root.position.x, x + sin(yaw) * transfer * profile.scale, plantThrow);
        root.position.y = lerp(root.position.y, (profile.hips - 0.056 - 0.065 * load) * profile.scale, plantThrow);
        root.position.z = lerp(root.position.z, anchor + cos(yaw) * transfer * profile.scale, plantThrow);
        throwBall(f, delivery, profile.scale, profile.hips, displayBall);
        handBall = displayBall;
      }
      if (scoop) root.position.y = lerp(root.position.y, (0.48 - 0.076 * cover) * profile.scale, scoop);
      if (block) root.position.y = lerp(root.position.y, kneelHeight(profile), block);
      if (kneel) root.position.y = lerp(root.position.y, kneelHeight(profile), kneel);
      root.rotation.set(
        fall * (tumble?.pitch ?? 1.38),
        yaw +
          (duel?.twist ?? 0) +
          (dribble?.twist ?? 0) * 0.45 +
          rest.twist * idle -
          swing * 0.092 * profile.swing +
          (contact?.twist ?? 0) * kickingSide * kick * 0.36,
        (save?.lean ?? 0) * diveSide + (tumble ? tumble.roll * fall : 0) + rest.roll * idle - 0.03 * swing * profile.swing,
        "YXZ",
      );
      spine.rotation.set(
        0.6 * lean +
          (contact?.lean ?? 0) * kick +
          profile.posture +
          profile.lean * effort +
          aim +
          0.057 +
          acceleration * (0.013 - 0.008 * control) +
          0.2 * challenge +
          0.12 * effort +
          0.044 * drive +
          (0.18 + 0.13 * close) * ready -
          (0.045 + 0.095 * effort) * kick -
          0.055 * arms,
        0.35 * watch + 0.4 * twist -
          (dribble?.twist ?? 0) * 0.8 -
          rest.twist * idle * 0.65 +
          0.14 * swing -
          (contact?.twist ?? 0) * kick * kickingSide * 0.38,
        (duel && !duel.fall ? duel.roll : 0) -
          reachSide -
          rest.roll * idle +
          0.46 * roll -
          0.11 * bank * effort +
          0.058 * swing +
          0.16 * kick * kickingSide,
      );
      chest.rotation.set(
        0.4 * lean + 0.018 * sin(breath * 2 * PI),
        0.65 * watch + 0.6 * twist + (contact?.rotation ?? 0) * kick * kickingSide,
        0.54 * roll,
      );
      if (delivery) {
        const pitch = delivery.lean;
        spine.rotation.set(lerp(spine.rotation.x, pitch * 0.64, plantThrow), spine.rotation.y * (1 - plantThrow), spine.rotation.z * (1 - plantThrow));
        chest.rotation.set(lerp(chest.rotation.x, pitch * 0.36, plantThrow), chest.rotation.y * (1 - plantThrow), chest.rotation.z * (1 - plantThrow));
      }
      if (scoop) {
        spine.rotation.x = lerp(spine.rotation.x, 0.78 + 0.16 * cover, scoop);
        chest.rotation.x = lerp(chest.rotation.x, 0.42, scoop);
      }
      if (save) {
        // Roll over the bottom shoulder on impact. The head comes up
        // before the hips on recovery, keeping the loose ball in view.
        const rollIn = diveSide * save.landing * dive;
        spine.rotation.y -= 0.42 * rollIn;
        chest.rotation.y -= 0.21 * rollIn;
      }
      neck.rotation.set(-0.45 * profile.posture + 0.4 * nod, 0.38 * gaze - 0.29 * twist, 0.045 * bank);
      for (const side of [-1, 1])
        bones[side === 1 ? 19 : 18].rotation.set(0, side * 0.07 * armPitch, 0.047 * swing + side * (0.16 * arms + 0.065 * ready));
      skull.rotation.set(
        0.14 * prepare +
          0.6 * nod -
          0.035 -
          0.14 * effort -
          0.12 * ready -
          clamp((f.bz - 1.3) / Math.max(5, Math.hypot(bm - x, bym - z)), -0.12, 0.34),
        0.62 * gaze - 0.65 * (contact?.rotation ?? 0) * kick * kickingSide - 0.25 * twist - 0.14 * swing,
        0.064 * bank - steadyHead * (0.58 * roll + 0.025 * swing),
      );
      skull.rotation.x -= 0.46 * scoop + 0.08 * close * ready + 0.73 * (delivery?.lean ?? 0) * plantThrow;
      skull.rotation.z += .012 * idle * Math.sin(time * 1.27 + profile.offset) * attentionWeight;
      // Ordinary movement comes from recordings of real people. Actions with
      // the ball still in the formulas above take over as they begin.
      const natural = mover
        ? acting + (1 - acting) * (1 - kick) * (1 - throwing) * (1 - plantThrow) * (1 - challenge) * (1 - fall) * (1 - dive) * (1 - scoop) * (1 - block) * (1 - aerial) * (1 - kneel) * (1 - (act?.turn ?? 0))
        : 0;
      if (mover) {
        // The shared shoulder load absorbs acceleration along the line
        // between the two bodies. Banking on it again pushes them apart.
        const ax = pos?.ax ?? 0, az = pos?.ay ?? 0;
        const nx = collision?.nx ?? 0, nz = collision?.nz ?? 0;
        const normal = (ax * nx + az * nz) * available;
        mover.stride({
          x: strideX, z: strideZ, yaw, speed, phase, length, pivot, time, dt, reset,
          vx: pos ? vx : sin(yaw) * speed, vz: pos ? vz : cos(yaw) * speed,
          acts: action?.acts ?? [],
          reaches: action?.reaches,
          // Stay balanced over the ball even between steps, when drive falls to zero.
          carry: control,
          contest: action ? { shoulder: shoulderLoad, jockey, runner } : undefined,
          ball: action && f.bz < 0.25 && distance < 1.6 ? rolling.set(bm, f.bz + 0.119, bym) : undefined,
          ax: ax - nx * normal, az: az - nz * normal,
          ready: Math.max(ready, 0.6 * contain, 0.45 * shielding),
          keeper: keeper ? { spring, load: compress, step: stepAcross } : undefined,
          watch, gaze,
          nod: (1 - (taking?.scan ?? 0)) * clamp(Math.atan2(f.bz - 1.55, Math.hypot(bm - x, bym - z)), -0.32, 0.45),
          tired: Math.max(fatigue, strain),
        });
        mover.wearBody(bones, natural);
      }
      // Add body language after the recorded stride, leaving the legs and
      // the root on their track. Contacts and recoveries still take priority.
      if (act && free > 0) {
        spine.rotateX(0.62 * act.lean * free);
        spine.rotateZ(act.roll * free);
        chest.rotateX(0.38 * act.lean * free);
        chest.rotateY((act.twist ?? 0) * free);
        neck.rotateX(0.4 * act.nod * free);
        skull.rotateX(0.6 * act.nod * free);
        skull.rotateY((act.shake ?? 0) * free);
      }
      if (contactPose && collision) {
        const response = act || delivery || taking ? 0 : 1 - Math.max(acting, challenge, fall, kick, aerial, runner?.weight ?? 0);
        contactPose.update(collision, yaw, response, dt, reset);
        contactPose.body(bones, profile.scale, control);
      }
      root.updateMatrixWorld(true);
      if (header || (glove && !diving && !spreading)) aerialReach(root, skull, bones[12], bones[6], impact, touchAge, header ? "header" : caught ? "catch" : "parry");
      const otherPose = dribble && touch ? oppositeControl(f, touch, profile.seed, touchSide, speed) : undefined;
      let touchTurn = bootTurn(touch?.surface),
        otherTurn = 0;
      if (dribble) {
        if (dribble.boot) touchTurn = guideBoot(f, dribble, touchSide, localBall);
        if (otherPose) otherTurn = guideBoot(f, otherPose, -touchSide, otherBall);
      } else if (bootTouch) {
        bootTarget(
          root,
          bones[touchSide === 1 ? 9 : 3],
          impact,
          yaw,
          touchSide,
          proximity,
          touch.kind === "shot" || touch.kind === "clear",
          localBall,
          touch.surface,
        );
        if (technique && strike && touch === strike.move) {
          const through = strikeTravel(strike.age, strike.power, technique, form) * profile.scale;
          localBall.x += sin(yaw) * through;
          localBall.z += cos(yaw) * through;
        }
      }
      for (const { hip, shin, ankle, side, plant } of limbs) {
        const u = (phase + (side === 1 ? 0 : 0.5)) % 1;
        const foot = stepPose(u, length / profile.scale, shape, control, side, dynamics);
        const strikeFoot = kickingSide === side;
        const active = touchSide === side;
        const footPose = active ? dribble : otherPose;
        const routine = footPose?.move.kind === "carry" && (footPose.move.control === "close" || footPose.move.control === "sprint");
        const free = routine ? lerp(1, swingFreedom(foot.swing, running), ease((speed - 0.35) / 0.95)) : 1;
        const blend = footPose ? footPose.boot * free : bootTouch && active ? proximity : 0;
        const reach = foot.forward * reachWeight;
        const step = duel && duelLeg(duel, side);
        const contest = step && duel ? duel.weight * (1 - kick) * (1 - blend) : 0;
        const savePose = save && saveLimb(save.style, side === -diveSide, save.landing);
        // The support boot plants for just the weight-bearing part of a
        // strike. At a sprint it must release earlier than on a standing pass.
        const braceAge = strike?.age ?? 0;
        const brace = strikeFoot ? 0 : kick * (1 - ease((Math.abs(braceAge) - 0.024) / (0.145 - effort * 0.087)));
        const swingKick = strikeFoot ? kick : 0;
        const kickReach = strikeFoot ? (contact?.reach ?? 0) : clamp(0.035 - (braceAge * speed) / profile.scale, -0.33, 0.32);
        const legBlend = swingKick + brace;
        const shuffleLift = pivot * 0.075 * sin(PI * foot.swing) ** 2;
        const lift =
          split * 0.065 +
          lerp(lerp(foot.lift * drive + shuffleLift, strikeFoot ? (contact?.lift ?? 0) : 0, legBlend), step?.lift ?? 0, contest);
        const touchPitch = footPose?.pitch ?? (touch?.surface === "sole" ? 0 : touch === strike?.move ? (contact?.pitch ?? 0.11) : 0.11);
        const pitch = lerp(lerp(foot.pitch * drive, strikeFoot ? (contact?.pitch ?? 0) : 0, legBlend), touchPitch, blend) * (1 - contest) * (1 - plantThrow);
        const width = lerp(0.131, shape.width, drive) + 0.032 * prepare + 0.048 * contain + 0.135 * ready +
          Math.max(0, stepAcross * side) * 0.19 + (side === blockSide ? 0.41 : 0.03) * block;
        const arc = side * reach * across * (1 - legBlend);
        const room = Math.max(0.015, width - 0.056);
        // Round the inside step into a shuffle instead of hard-clamping
        // it at the midline, where its sideways velocity would jump.
        const lateral =
          side *
          (width +
            (step?.wide ?? 0) * contest +
            (contact?.out ?? 0) * swingKick +
            0.044 * brace +
            (arc < 0 ? room * Math.tanh(arc / room) : arc));
        const travel = lerp(
          lerp(reach * forward - 0.023 - 0.037 * running + side * stagger, kickReach, legBlend),
          step?.reach ?? 0,
          contest,
        );
        const stance =
          (foot.stance || (drive < 0.09 && pivot < 0.1) || brace > 0.88) &&
          lift < 0.018 &&
          fall < 0.001 &&
          dive < 0.01 &&
          jump < 0.01 &&
          contest < 0.1 &&
          swingKick < 0.04 &&
          (blend === 0 || !!footPose);
        const clearance = soleHeight(pitch) - (mover ? PRESS : 0);
        targetFoot.set(
          strideX + (cos(yaw) * lateral + sin(yaw) * travel) * profile.scale,
          (clearance + lift) * profile.scale + 1.08 * jump,
          strideZ + (-sin(yaw) * lateral + cos(yaw) * travel) * profile.scale,
        );
        if (header || glove) {
          const follow = header ? 0.62 : 0.42;
          targetFoot.x += follow * (root.position.x - x);
          targetFoot.z += follow * (root.position.z - z);
        }
        if (blend) {
          targetFoot.lerp(active ? localBall : otherBall, blend);
          targetFoot.y = Math.max(targetFoot.y, clearance * profile.scale);
        }
        // Keep the supporting boot fixed through the light ends of a
        // touch. Release its residual correction before actual impact.
        const turnFoot = plant.apply(
          targetFoot,
          u,
          yaw,
          stance,
          reset || moved > 0.9 || dt > 0.18 || dive > 0.01 || fall > 0.01 || kneel > 0.01 || plantThrow > 0 || scoop > 0 || block > 0 || !!stepAcross,
          dt,
          blend,
        );
        const freeStride = drive * (1 - legBlend) * (1 - contest) * (1 - blend);
        const rollTravel = foot.roll * profile.scale * freeStride;
        targetFoot.x += sin(yaw + turnFoot) * rollTravel;
        targetFoot.z += cos(yaw + turnFoot) * rollTravel;
        if (delivery && plantThrow) {
          const step = delivery.stagger;
          targetFoot.lerp(footGoal.set(
            delivery.x + side * (0.146 * cos(yaw) + step * sin(yaw)) * profile.scale,
            (soleHeight(0) - (mover ? PRESS : 0)) * profile.scale,
            delivery.anchor + side * (-0.146 * sin(yaw) + step * cos(yaw)) * profile.scale,
          ), plantThrow);
        }
        footGoal.copy(targetFoot);
        root.worldToLocal(footGoal);
        const angleBoot = active ? touchTurn : otherTurn;
        placeLeg(
          hip,
          shin,
          ankle,
          footGoal,
          pitch,
          side * ((strikeFoot && contact ? contact.turn * swingKick : angleBoot * blend) + (step?.open ?? 0) * contest) +
            turnFoot + side * foot.open * freeStride +
            side * 0.055 * (footPose ? 1 - blend : 1) +
            yaw -
            root.rotation.y,
        );
        bones[side === 1 ? 21 : 20].rotation.x = -0.66 * Math.max(0, pitch) * (1 - ease(lift / 0.145));
        if (dive > 0 || fall > 0.001) {
          const prone = Math.max(dive, fall);
          const tucked = tumble && side === tumble.side;
          const bend = tumble ? tumble.bend + (tucked ? 0.42 : -0.18) : 0.24 + 0.16 * side;
          const hipPitch = tumble ? (tumble.kind === "fold" ? -0.82 : -0.34) * bend : side * 0.24 - 0.18;
          hip.rotation.set(
            lerp(hip.rotation.x, savePose?.hip ?? hipPitch, prone),
            0,
            lerp(hip.rotation.z, side * (savePose?.spread ?? (tucked ? 0.32 : 0.09)), prone),
          );
          shin.rotation.x = lerp(shin.rotation.x, savePose?.knee ?? bend, prone);
          ankle.rotation.x = lerp(ankle.rotation.x, 0.56, prone);
        }
        mover?.wearLeg(bones, side, Math.max(acting, natural * (1 - legBlend) * (1 - contest) * (action ? 1 : 1 - blend)));
        if (act?.knee && free > 0) {
          // Drive the knee opposite the punching arm. The trailing foot
          // leaves the turf last and both boots unfold before touchdown.
          const driveKnee = act.knee * side > 0;
          const air = Math.abs(act.knee) * free;
          hip.rotateX((driveKnee ? -0.94 : 0.19) * air);
          shin.rotateX((driveKnee ? 0.88 : 0.33) * air);
          ankle.rotateX((driveKnee ? 0.44 : 0.19) * air);
        }
        if (kneel) kneelLeg(hip, shin, ankle, side, kneel);
        if (scoop && side === preferred) kneelLeg(hip, shin, ankle, side, scoop);
        if (block && !action && side !== blockSide) kneelLeg(hip, shin, ankle, side, block);
      }
      // Correct the landing before solving a glove contact. Lifting the
      // whole rig afterwards would pull the gloves off a low shot.
      if (diving || dive || scoop || block || fall > 0.001 || kneel) {
        root.updateMatrixWorld(true);
        const support = diving?.support ?? 0;
        const hip = support ? root.position.y - 0.17 * profile.scale : 0;
        let floor = Math.min(hip, soles.setFromMatrixPosition(skull.matrixWorld).y - 0.12);
        for (const { ankle, shin } of limbs) {
          for (const tip of [-0.04, 0.185]) floor = Math.min(floor, soles.set(0, -0.086, tip).applyMatrix4(ankle.matrixWorld).y);
          floor = Math.min(floor, soles.setFromMatrixPosition(shin.matrixWorld).y - 0.057);
        }
        if (floor > 0) {
          root.position.y -= floor * support;
          root.updateMatrixWorld(true);
        }
        if (floor < 0) {
        root.position.y -= floor;
          root.updateMatrixWorld(true);
        }
      }
      if (secured) {
        // Bring the ball into the chest, then keep it with the rolling
        // torso instead of hovering at standing height through a dive.
        displayBall.set(0, 0.055 - 0.04 * cover, 0.28).applyMatrix4(chest.matrixWorld);
        if (gathering && gather && gather.tuck < 1) {
          displayBall.lerp(contactPoint(f, gathering, targetHand), 1 - gather.tuck);
        }
        if (distribute) displayBall.lerp(targetHand.set(bm, f.bz + 0.119, bym), distribute);
        // Make room for the lower glove when the keeper rolls onto it.
        const inset = Math.abs(footGoal.setFromMatrixColumn(chest.matrixWorld, 0).normalize().y) * 0.137;
        displayBall.y = Math.max(0.119, 0.083 + inset * (gather?.tuck ?? 1), displayBall.y);
        handBall = displayBall;
      }
      if (taking?.hands) {
        // Held in front of the belt on the walk, and let down onto the grass
        // or taken up over the head for a throw.
        if (delivery) otherBall.copy(displayBall);
        displayBall.set(bm, f.bz + 0.119, bym);
        if (taking.grip) displayBall.lerp(targetHand.set(0, -0.13, 0.31).applyMatrix4(chest.matrixWorld), taking.grip);
        if (delivery) displayBall.lerp(otherBall, throwing);
        handBall = displayBall;
      }
      for (const { shoulder, elbow, wrist, side, booking } of limbs) {
        const strikeFoot = kickingSide === side;
        const savePose = save && saveLimb(save.style, side === -diveSide, save.landing);
        const signal =
          side === 1 && ((i === 23 && offsideSide === "right") || (i === 24 && offsideSide === "left") || (i === 22 && !!recentCardEv));
        if (booking) {
          booking.visible = signal;
          booking.material.color.setHex(recentCardEv?.kind.type === "red" ? 0xef2a19 : 0xffda00);
        }
        const cycle = armCycle(armAngle, shape, side, dynamics.bias * preferred, dynamics);
        if (modelSurface) {
          const squeeze = touch?.save === "punch" && gloveSide === side ? 1 - ease(Math.abs(touchAge) / 0.25) : 0;
          const relaxed = 0.16 + (0.17 + 0.075 * cycle.pitch) * running + 0.04 * drive;
          const curl = keeper ? lerp(0.03, 0.38, cradle) + 0.91 * squeeze : lerp(relaxed, 0.19, throwing);
          modelSurface.grip.setComponent(side === 1 ? 1 : 0, clamp(curl, 0, 1));
        }
        // Keep shoulder extension relative to the ground. Torso lean and
        // a strong backswing would otherwise put the elbow above the shoulder.
        const pump = cycle.pitch * drive * profile.swing * (1 - 0.3 * strain) * (1 - 0.78 * kick);
        const leanCompensation = clamp(spine.rotation.x + chest.rotation.x, -0.12, 0.58) * 0.8 * running;
        const arm = (pump > 0.69 ? 0.69 + 0.23 * Math.tanh((pump - 0.69) / 0.23) : pump) - leanCompensation;
        const counter = (contact?.counter ?? 0) * kick;
        const braceArm = strikeFoot ? 0.28 : 1;
        const settle = sin(breath * 2 * PI + side * 0.7) * (1 - drive);
        const liftArm = signal ? 1 : Math.max(arms * (1 - dive), pose === "dive" ? fall : 0);
        const spread = signal ? 3.07 : 2.39 + 0.15 * sin(time * 5 + i + side);
        shoulder.rotation.set(
          armPitch +
            lerp(
              0.085 + arm + 0.035 * settle + 0.18 * running + (strikeFoot ? 0.32 : -0.42) * counter,
              0,
              liftArm,
            ),
          -side * (0.085 + (0.065 + 0.58 * cycle.inward) * drive) * (1 - liftArm),
          side * balanceSpread +
            lerp(
              side *
                (0.13 +
                  (0.055 + cycle.out) * drive +
                  0.19 * prepare - 0.07 * side * braceSide +
                  braceArm * counter +
                  (side !== touchSide ? (dribble?.freeArm ?? 0) : 0) +
                  (strikeFoot ? 0 : (contact?.freeArm ?? 0) * kick) +
                  0.95 * fall),
              side * spread,
              liftArm,
            ),
          "ZXY",
        );
        elbow.rotation.set(
          curl + lerp(lerp(-0.29, cycle.elbow, drive) + 0.13 * counter, -0.14, liftArm),
          0,
          side * (0.15 * liftArm - 0.045 * drive * (1 - liftArm)),
        );
        // Locomotion clips, marking and braking all add balance. Compress
        // their combined excursion before applying deliberate gestures.
        if (!official) {
          const natural = 1 - Math.max(liftArm, kick, challenge, fall, aerial, shielding);
          const open = side * shoulder.rotation.z;
          const limit = 0.12 + 0.10 * contain + 0.09 * Math.abs(bank) + 0.05 * prepare;
          shoulder.rotation.z = side * lerp(open, limit + 0.16 * Math.tanh((open - limit) * 4.2), natural);
          shoulder.rotation.x = lerp(shoulder.rotation.x, 0.15 + 0.96 * Math.tanh(shoulder.rotation.x - 0.15), natural);
          elbow.rotation.x = lerp(elbow.rotation.x, clamp(elbow.rotation.x, -1.86, -0.23), natural);
        }
        if (duel && !duel.fall) {
          const same = side === duel.side;
          shoulder.rotation.z += side * (same ? 0.15 : 0.46) * duel.weight;
          shoulder.rotation.x += (same ? 0.37 : -0.38) * duel.weight;
          elbow.rotation.x -= (same ? 0.19 : 0.33) * duel.weight;
        }
        if (tumble) {
          // Hands brace the fall before the elbow folds under load.
          const near = side === -tumble.side;
          shoulder.rotation.x = lerp(shoulder.rotation.x, (tumble.kind === "fold" ? 0.65 : -1.28) * tumble.brace, fall);
          shoulder.rotation.z = lerp(shoulder.rotation.z, side * (near ? 0.61 : 0.91), fall);
          elbow.rotation.x = lerp(elbow.rotation.x, -0.89 + 0.6 * tumble.brace, fall);
        }
        wrist.rotation.set(-0.025 + cycle.wrist * drive * 0.64, side * (0.14 + 0.07 * running), side * (0.024 * settle - 0.048 * running));
        if (keeper) {
          const set = Math.max(ready, block) * (1 - liftArm);
          const phase = 2 * PI * breath + 0.65 * sin(angle) * drive;
          const stance = guardArm(side, phase, close, across, drive, block);
          shoulder.rotation.set(lerp(shoulder.rotation.x, stance.pitch - 0.14 * compress, set),
            lerp(shoulder.rotation.y, -side * 0.22, set), lerp(shoulder.rotation.z, side * (stance.open + 0.12 * spring), set), "ZXY");
          elbow.rotation.x = lerp(elbow.rotation.x, stance.bend + 0.18 * compress, set);
          wrist.rotation.y = lerp(wrist.rotation.y, side * 0.51, set);
          if (savePose && save) {
            const lead = side === -diveSide;
            const brace = save.landing;
            shoulder.rotation.set(lerp(shoulder.rotation.x, lerp(-0.44, lead ? -1.24 : -0.59, brace), dive),
              shoulder.rotation.y * (1 - dive), lerp(shoulder.rotation.z, side * lerp(savePose.arm, lead ? 0.07 : 0.33, brace), dive), "ZXY");
            elbow.rotation.x = lerp(elbow.rotation.x, savePose.curl - 0.32 * brace, dive);
          }
        }
        if (tumble && fall > 0) {
          // Bend the arm into a turf contact. A straight hanging arm
          // would prop the entire torso up on one wrist after impact.
          const width = side * 0.23;
          const front = tumble.kind === "fold" ? -0.35 : 0.32;
          targetHand.setFromMatrixPosition(shoulder.matrixWorld);
          targetHand.x += cos(yaw) * width + sin(yaw) * front;
          targetHand.z += -sin(yaw) * width + cos(yaw) * front;
          targetHand.y = 0.025;
          reachHand(shoulder, elbow, wrist, targetHand, side, ease(fall / 0.82));
        }
        mover?.wearArm(bones, side, Math.max(acting, natural * (1 - liftArm) * (1 - (keeper ? Math.max(ready, cradle) : 0))));
        // The locomotion recordings leave the wrist locked to the forearm.
        // Roll the thumb up as the elbow folds, releasing on the backswing.
        // Deliberate hand targets and gestures still get the final say.
        if (modelSurface && !keeper && !official && !taking && !delivery && !act && natural > 0) {
          const q = elbow.quaternion;
          const flex = ease(1.7 * (q.x * q.x + q.z * q.z));
          const move = natural * drive * (1 - liftArm);
          wrist.rotateY(side * move * (0.14 + 0.51 * flex));
          wrist.rotateZ(side * move * (0.05 - 0.14 * flex));
        }
        if (act && free > 0) {
          const index = side === 1 ? 1 : 0;
          const a = act.arms[index];
          gestureArm(bones, side, a, free, modelSurface?.grip);
        }
        if (taking?.arm && side === -preferred) {
          // An arm straight up before a corner, for everybody in the box to see.
          raised.setFromEuler(shoulder.rotation.clone().set(-0.12, 0, side * (2.82 + 0.05 * sin(time * 2.1)), "ZXY"));
          shoulder.quaternion.slerp(raised, taking.arm);
          elbow.quaternion.slerp(raised.setFromAxisAngle(ELBOW, -0.16), taking.arm);
        }
        if (taking?.wave && side === -preferred) {
          // Go on, up the pitch: an arm out in front, waving them away.
          const beat = 0.5 + 0.5 * sin(time * 6.4);
          raised.setFromEuler(shoulder.rotation.clone().set(-2.05 - 0.28 * beat, 0, side * 0.32, "ZXY"));
          shoulder.quaternion.slerp(raised, taking.wave);
          elbow.quaternion.slerp(raised.setFromAxisAngle(ELBOW, -0.25 - 0.85 * beat), taking.wave);
        }
        contactPose?.arm(bones, side, control);
        shrug(bones[side === 1 ? 19 : 18], shoulder, side);
        if (act && free > 0) {
          const a = act.arms[side === 1 ? 1 : 0];
          gestureContact(bones, side, a, free);
          if (a.reach) {
            const ahead = cos(Math.atan2(a.x - strideX, a.z - strideZ) - yaw);
            palmReach(shoulder, elbow, wrist, targetHand.set(a.x, a.y, a.z), side, a.reach * free * ease((ahead - 0.15) / 0.55));
          }
        }
        if (taking?.hands) {
          const alone = taking.hand && !taking.grip;
          if (!alone || taking.hand === side) {
            // Hands up in front of the chest first, and out to the ball as it arrives.
            targetHand.set(0, 0.04, 0.36).applyMatrix4(chest.matrixWorld);
            targetHand.lerp(displayBall, Math.max(taking.grip, ease((1.02 - footGoal.setFromMatrixPosition(chest.matrixWorld).distanceTo(displayBall)) / 0.36)));
            targetHand.addScaledVector(footGoal.setFromMatrixColumn(chest.matrixWorld, 0).normalize(), side * (alone ? 0.05 : 0.127));
            if (alone) targetHand.y += 0.115;
            palmReach(shoulder, elbow, wrist, targetHand, side, taking.hands);
          }
        }
        if (delivery && throwing) {
          // Both palms share a centre until release. Their paths continue
          // forward and apart as the trunk folds over the planted foot.
          const out = 0.129 + 0.108 * ease(delivery.age / 0.18);
          if (delivery.age <= 0) {
            targetHand.copy(displayBall);
            targetHand.x += side * cos(yaw) * out;
            targetHand.z -= side * sin(yaw) * out;
          } else {
            targetHand.set(side * out, 0.45 + 0.535 * sin(delivery.angle), 0.535 * cos(delivery.angle)).applyMatrix4(root.matrixWorld);
          }
          const overhead = ease((delivery.angle + 0.04) / 1.22);
          palmReach(shoulder, elbow, wrist, targetHand, side, throwing, overhead);
        } else if (glove || secured || cradle > 0.001) {
          const single = !secured && (touch?.save === "tip" || touch?.save === "punch" || (spreading && !caught) ||
            (touch?.save === "parry" && (!!save || (!!diving && (impact.y > 1.55 || impact.y < 0.55)))));
          // Release the contact point as the ball deflects, so the wrist
          // follows the falling shoulder instead of twisting back up.
          const releaseTime = diving && !caught ? 0.16 : 0.31;
          const approach = glove ? ease((touchAge + 0.31) / 0.29) * (1 - ease(touchAge / releaseTime)) : 0;
          const offHand = single && side !== gloveSide;
          const counterArm = touch?.save === "punch" ? 1 : diving && touch?.save === "tip" ? 0.55 : 0;
          const weight = secured ? 1 - distribute : Math.max(cradle, approach * (offHand ? counterArm : 1));
          if (secured) targetHand.copy(displayBall);
          else if (glove) targetHand.copy(impact);
          else targetHand.set(0, 0.055, 0.28).applyMatrix4(chest.matrixWorld);
          if (!single) {
            const inset = caught || secured || !glove ? 0.137 : 0.081;
            targetHand.addScaledVector(footGoal.setFromMatrixColumn(chest.matrixWorld, 0).normalize(), side * inset);
          } else if (offHand) {
            // Counterbalance a one-fist clearance or trail a fingertip save.
            targetHand.set(side * 0.46, 0.08, 0.38).applyMatrix4(chest.matrixWorld);
          } else {
            // A tip brushes the underside. A punch drives the knuckles
            // through the back of the ball, a parry angles it away.
            const through = ease(touchAge / 0.115);
            const tip = touch?.save === "tip", punch = touch?.save === "punch";
            const push = punch ? -0.132 + 0.22 * through : tip ? -0.043 : -0.112;
            targetHand.addScaledVector(footGoal.setFromMatrixColumn(root.matrixWorld, 2).normalize(), push);
            if (punch) {
              // Cock the fist before driving it up and through the ball.
              const draw = ease(-touchAge / 0.15);
              targetHand.y += 0.07 * through - 0.29 * draw;
              targetHand.addScaledVector(footGoal, -0.12 * draw);
            } else if (tip) targetHand.y += -0.113 + 0.105 * through;
            else if (!punch) targetHand.addScaledVector(footGoal.setFromMatrixColumn(chest.matrixWorld, 0).normalize(), side * 0.14 * through);
          }
          targetHand.y = Math.max(0.083, targetHand.y);
          footGoal.copy(targetHand);
          chest.worldToLocal(footGoal);
          palmReach(shoulder, elbow, wrist, targetHand, side, weight, ease((footGoal.y - 0.27) / 0.39));
        }
        if ((diving ? side === diving.side : save && side === -diveSide) && !secured && !caught) {
          // After a deflection plant the bottom palm just ahead of the
          // shoulder. Unload the hand as the knees come underneath.
          const brace = (diving?.brace ?? (save?.landing ?? 0) * ease(dive / 0.79)) * (1 - cradle);
          targetHand.setFromMatrixPosition(shoulder.matrixWorld);
          targetHand.x += 0.32 * sin(yaw) + side * 0.17 * cos(yaw);
          targetHand.z += 0.32 * cos(yaw) - side * 0.17 * sin(yaw);
          targetHand.y = 0.061;
          palmReach(shoulder, elbow, wrist, targetHand, side, brace, 0, attempt?.yaw);
        }
      }
      if (diving || dive || fall > 0.001 || kneel || scoop) {
        root.updateMatrixWorld(true);
        let floor = 0;
        for (const { wrist, shoulder, elbow } of limbs) {
          if (diving) floor = Math.min(floor, groundElbow(shoulder, elbow, wrist));
          floor = Math.min(floor, soles.set(0, -0.12, 0).applyMatrix4(wrist.matrixWorld).y - 0.025);
        }
        root.position.y -= floor;
        if (secured) displayBall.y -= floor * (gather?.tuck ?? 1);
      }
      mesh.boundingSphere!.center.copy(root.position);
    };
  });
  const guests = { people, ...occasion };
  let celebrating: Party | undefined;
  const step = (f: MatchFrame, actors: MatchActors, events: MatchEvent[], dt: number, acts?: Map<number, Act>, goal?: GoalReaction) => {
    if (dt !== 0) handBall = undefined;
    const strike = f.tracked ? undefined : release(f);
    celebrating = party(f, events, guests, goal);
    const leaders = dress ? [] : captains(f, [home.captain_id, away.captain_id], people);
    const responses = reactions(f, actors, events, people);
    const gesture = (i: number) => acts?.get(i) ?? celebrating?.acts.get(i) ?? responses.get(i);
    if (!dress) contacts.solve(f, i => !!gesture(i), i => looks?.[f.slots[i]]);
    rigs.forEach((update, i) => update(f, actors, events, dt, strike, gesture(i), leaders.includes(i)));
  };
  function detail(camera: Pick<T.PerspectiveCamera, "position" | "projectionMatrix">, height: number, intro?: number) {
    const projected = height * 0.91 * camera.projectionMatrix.elements[5];
    for (let i = 0; i < models.length; i++) {
      const model = models[i];
      if (!model.visible) continue;
      const distance = camera.position.distanceTo(centres[i]);
      const pixels = projected / Math.max(1, distance);
      kits[i]?.(pixels, intro);
      const level = playerLevel(pixels, budget.detail, levels[i]);
      if (level !== levels[i]) {
        levels[i] = level;
        if (modelled) wear(i);
        else model.geometry = geometry(level);
      }
    }
  }
  // Geometries from previous camera distances may no longer be in the scene.
  // The outfield kits, for the subs and staff on the touchline.
  const outfield = outfits.map((side) => side.outfield);
  return { step, get handBall() { return handBall; }, celebration: () => celebrating, boots, centres, detail, geometries, geometry, models, profiles, grips, outfits: outfield };
}

const ELBOW = new T.Vector3(1, 0, 0);

const OFFICIAL: Outfit = {
  shirt: "#171b24",
  trim: "#d8e552",
  pattern: "plain",
  shorts: "#171b24",
  socks: "#171b24",
  crest: null,
  keeper: false,
  official: true,
};

/** What each side's outfield players and goalkeeper wear, from the team sheets. */
export function teamOutfits(home: Side, away: Side): Record<"outfield" | "keeper", Outfit>[] {
  const worn = resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary);
  return [home, away].map((sheet, team) => {
    const [shirt, trim] = team === 0 ? [home.kit_primary, home.kit_secondary] : [worn.primary, worn.secondary];
    // The sheet's own kit details hold only when the shirt is the one it describes.
    const kit = sheet.kit && shirt === sheet.kit_primary ? sheet.kit : undefined;
    const pattern: KitPattern = kit?.pattern ?? "plain";
    const keeperShirt = sheet.kit?.keeper_primary || ["#dda119", "#744499"][team];
    const keeperTrim = sheet.kit?.keeper_secondary || "#232331";
    // Recordings from before the kit editor know only the two colours of the keeper's kit.
    const own = sheet.kit?.keeper;
    const crest = sheet.kit ? sheet.kit.crest : null;
    return {
      outfield: { shirt, trim, pattern, shorts: kit?.shorts || trim, socks: kit?.socks || shirt, details: kit?.details, crest, keeper: false, official: false },
      keeper: {
        shirt: keeperShirt,
        trim: keeperTrim,
        pattern: own?.pattern ?? "plain",
        shorts: own?.shorts || keeperShirt,
        socks: own?.socks || keeperShirt,
        details: own?.details,
        crest,
        keeper: true,
        official: false,
      },
    };
  });
}
