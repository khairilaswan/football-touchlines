import * as T from "three";
import { hairColour, SKIN_TONES } from "../../../../components/looks";
import type { MatchLook, MatchPlayer } from "../../../../types";
import type { AthleteMeta } from "./athleteModel";
import { movementStyle } from "./gait";
import { portrait } from "./portrait";
import { randomStream } from "./surfaces";

const { clamp, lerp } = T.MathUtils;
const axis = (n?: number) => clamp(((n || 50) - 50) / 50, -1, 1);
const gray = (color: string, n = 0) => "#" + new T.Color(color).lerp(new T.Color("#a6a39b"), (n / 100) ** 1.5).getHexString();
const faces = [
  [0, 1],
  [1, 2],
  [2, 4],
  [3, 5],
  [5, 6],
  [6, 7],
];

/** What decides the face of somebody where the look leaves it open. `id` is the number of the player or of staff. */
export const faceSeed = (id: number, look: Partial<MatchLook>) => ((look.face_seed ?? 0) % 2147483647) ^ Math.imul(id, 9187);

// Resolve once per identity change. Older team sheets have no visual DNA.
// Keep all variation stable across a substitution, camera cut or saved replay.
export function identity(id: number, player?: MatchPlayer, look?: MatchLook, model?: AthleteMeta) {
  const a: Partial<MatchLook> = look ?? {};
  const seed = faceSeed(id, a);
  const random = randomStream(seed);
  const head = portrait(seed, a);
  const tone = clamp((a.skin_tone || Math.ceil(random() * 6)) - 1, 0, 5);
  const tint =
    a.undertone === "olive" ? "#887537" : a.undertone === "warm" ? "#d07235" : a.undertone === "cool" ? "#9a5872" : SKIN_TONES[tone];
  const skin = new T.Color(SKIN_TONES[tone]).lerp(new T.Color(tint), 0.089).multiplyScalar(1.04 - 0.145 * ((a.skin_shade || 2) - 1));
  if (a.complexion === "ruddy") skin.r *= 1.09;
  if (a.complexion === "weathered") skin.multiplyScalar(0.9);
  skin.multiplyScalar(1 + .065 * head.shade);
  skin.r *= 1 + .046 * head.warmth;
  skin.b *= 1 - .062 * head.warmth;
  const face = faces[tone][random() < 0.5 ? 0 : 1];
  const style = a.hair_style || ["Short crop", "Fade", "Quiff", "Buzz", "Messy", "Slick", "Crew", "Fringe", "Curly"][Math.floor(random() * 9)];
  const hair = gray(
    hairColour(a.dyed_hair_colour || a.hair_colour) ?? ["#281d15", "#50372a", "#181613", "#785339"][Math.floor(random() * 4)],
    a.greying,
  );
  const beard = gray(hairColour(a.beard_colour || (a.dyed_hair_colour && a.hair_colour)) ?? hair, a.beard_greying);
  const brows = gray(hairColour(a.brow_colour) ?? hairColour(a.hair_colour) ?? hair, a.greying);
  const curl = a.hair_texture === "coily" ? 1 : a.hair_texture === "curly" ? 0.8 : a.hair_texture === "wavy" ? 0.45 : 0.09;
  const shaved = /shaved|bald/i.test(style) || a.hair_length === "shaved" || (a.baldness ?? 0) > 85;
  const buzz = /buzz/i.test(style) || a.hair_length === "buzz";
  const long = a.hair_length === "very_long" ? 1 : a.hair_length === "long" ? 0.76 : a.hair_length === "medium" ? 0.3 : 0;
  const volume =
    (/afro/i.test(style) ? 0.39 : /quiff|spiky|pompadour/i.test(style) ? 0.2 : 0.025) +
    curl * 0.12 +
    0.15 * long +
    0.06 * axis(a.hair_density);
  const height = clamp((a.height_cm || player?.height_cm || 182) / 100, 1.5, 2.2);
  const bmi = a.weight_kg ? clamp((a.weight_kg / (height * height) - 23) / 6, -1, 1) : 0;
  const frame = a.build === "slim" ? -1 : a.build === "lean" ? -0.6 : a.build === "stocky" ? 1 : a.build === "powerful" ? 0.76 : 0;
  const muscle = axis(a.muscularity);
  const mass = clamp(0.52 * frame + 0.5 * bmi + 0.32 * clamp(((a.body_fat || 13) - 13) / 9, -1, 1), -1, 1);
  const shoulders = 0.75 * axis(a.shoulder_width) + 0.25 * frame;
  const leg = 1 + 0.105 * axis(a.leg_length),
    torso = 1 + 0.115 * axis(a.torso_length),
    arm = 1 + 0.105 * axis(a.arm_length);
  const hips = 0.967 + 0.87 * (leg - 1);
  // The inverse scale on the chest cancels torso stretch above bone 16.
  // Use the bare crown, independent of the hairstyle.
  const aboveHips = model ? model.height + model.config[16][2] * (torso - 1) : 0.832 + 0.28 * (torso - 1);
  const scale = height / (hips + aboveHips);
  const wide = /square|round|broad/.test(a.face_shape ?? "") ? 0.6 : /long|narrow/.test(a.face_shape ?? "") ? -0.66 : 0;
  const jaw = /strong|square|wide/.test(a.jaw ?? "") ? 0.7 : a.jaw === "soft" ? -0.3 : 0;
  const morphs = {
    mass,
    muscle,
    shoulders,
    cheeks: wide + 0.34 * axis(a.cheek_fullness),
    jaw: jaw + (a.chin === "square" ? 0.32 : a.chin === "pointed" ? -0.46 : 0),
    nose: clamp(head.lines.nose_width, -1, 1),
    features:
      (a.eye_shape === "round" ? 0.4 : a.eye_shape === "deep_set" ? 0.52 : a.eye_shape === "hooded" ? -0.35 : -0.1) +
      0.42 * axis(a.cheekbones) +
      0.18 * axis(a.brow_thickness),
    ears: axis(a.ear_size),
    curls: shaved || buzz ? 0 : curl,
    length: shaved || buzz ? 0 : long,
    crest: shaved || buzz ? 0 : /mohawk/i.test(style) ? 1 : /undercut|fade|crew/i.test(style) ? 0.38 : 0,
    sweep: shaved || buzz ? 0 : /slick|pompadour|quiff/i.test(style) ? 0.86 : /curtain|fringe/i.test(style) ? -0.82 : 0,
    recess: clamp((a.baldness ?? 0) / 100 + (/high|receding/.test(a.hairline ?? "") ? 0.65 : a.forehead === "high" ? 0.32 : 0), 0, 1),
    lips: 0.65 * axis(a.lip_fullness) + (a.lip_shape === "full" ? 0.35 : a.lip_shape === "thin" ? -0.35 : 0),
  };
  if (model) {
    // The full cheek and brow targets both widen the same small area above
    // the jaw. Blend them conservatively to avoid a sharp ridge in profile.
    morphs.cheeks *= 0.62;
    morphs.features *= 0.58;
    morphs.jaw *= 0.72;
    morphs.cheeks = clamp(morphs.cheeks + .22 * head.cheek, -1, 1);
    morphs.jaw = clamp(morphs.jaw + .21 * head.jawWidth, -1, 1);
    morphs.lips = clamp(morphs.lips + .25 * head.lips, -1, 1);
  }
  const stats = player?.attributes;
  const traits = player?.traits ?? [];
  const power = traits.includes("powers_shots") ? 1.18 : 1;
  const control = (traits.includes("tries_tricks") ? 1.21 : traits.includes("runs_with_ball") ? 1.1 : 1) + 0.12 * axis(stats?.dribbling);
  const tackle = traits.includes("dives_into_tackles") ? 1.2 : traits.includes("stays_on_feet") ? 0.74 : 1;
  const flair = axis(stats?.flair);
  const gait = a.gait,
    run = a.run_style;
  const stride =
    (gait === "long" ? 1.13 : gait === "brisk" ? 0.92 : gait === "shuffling" ? 0.84 : 1) *
    (run === "loping" ? 1.09 : run === "choppy" ? 0.88 : 1) *
    leg;
  const bob = (gait === "bouncy" ? 1.48 : gait === "shuffling" ? 0.68 : 1) * (run === "gliding" ? 0.6 : run === "loping" ? 1.24 : 1);
  const posture = a.posture === "hunched" ? 0.14 : a.posture === "upright" ? -0.055 : a.posture === "relaxed" ? 0.035 : 0;
  const swing = (a.posture === "swaggering" ? 1.33 : 1) + 0.12 * flair + 0.09 * axis(stats?.aggression);
  const lean = (run === "low" ? 0.14 : run === "upright" ? -0.13 : run === "gliding" ? -0.05 : 0) + 0.04 * axis(stats?.acceleration);
  const boot = ["#161a20", "#cbcfd3", "#ec592f", "#dbe460", "#1c6c89", "#18181a"][Math.floor(random() * 6)];
  return {
    height,
    // The hair mesh picker reads the resolved style too. Legacy sheets
    // and staff have no DNA and would otherwise share the same crop.
    a: a.hair_style ? a : { ...a, hair_style: style },
    power,
    control,
    tackle,
    seed,
    head,
    brows,
    movement: movementStyle(seed, a),
    face,
    skin: "#" + skin.getHexString(),
    hair,
    beard,
    boot,
    morphs,
    leg,
    arm,
    torso,
    hips,
    scale,
    hairSize: shaved ? 0.72 : buzz ? 0.95 : 1 + volume * 0.68,
    shaved,
    buzz,
    curl,
    long,
    hairPart: a.parting === "left" ? -0.09 : a.parting === "right" ? 0.09 : /part|comb/i.test(style) ? 0.07 : 0,
    stride,
    bob,
    posture,
    swing,
    lean,
    flair,
    awareness: 0.6 * axis(stats?.vision) + 0.4 * axis(stats?.concentration),
    agility: axis(stats?.agility),
    balance: axis(stats?.balance),
    stamina: axis(stats?.stamina),
    condition: player?.condition ?? 1,
    offset: random() * Math.PI * 2,
    preferred: (player?.left_foot ?? 0) > (player?.right_foot ?? 0) ? 1 : -1,
  };
}
export type Identity = ReturnType<typeof identity>;

// `modelled`: the MakeHuman body, whose head, hair and shoulders are real
// geometry and morphs, so the code body's corrections must not apply.
export function fitRig(mesh: T.SkinnedMesh, p: Identity, keeper: boolean, modelled = false) {
  const bones = mesh.skeleton.bones;
  const dictionary = mesh.morphTargetDictionary!;
  for (const [name, value] of Object.entries(p.morphs)) if (name in dictionary) mesh.morphTargetInfluences![dictionary[name]] = value;
  bones[0].scale.setScalar(p.scale);
  // About 7.6 heads tall, like a real adult, rather than a mascot's 6.5.
  bones[2].scale.setScalar(modelled ? 1 : 0.9);
  bones[1].scale.y = p.torso;
  bones[16].scale.y = 1 / p.torso;
  const h = modelled ? 1 : p.hairSize;
  bones[15].scale.set(h < 1 ? h : lerp(1, h, 0.34), h, h < 1 ? h : lerp(1, h, 0.24));
  bones[15].rotation.z = modelled ? 0 : p.hairPart;
  const tie = !modelled && (/bun|tied|pony/i.test(p.a.hair_style ?? "") || p.a.hair_accessory === "hair_tie");
  bones[22].position.z = tie ? -0.097 : 0;
  bones[22].scale.setScalar(tie ? 1 : 0.01);
  if (tie) mesh.morphTargetInfluences![dictionary.length] = 0.12;
  for (const i of [3, 9]) {
    bones[i].scale.setScalar(p.leg);
    bones[i + 2].scale.setScalar(1 / p.leg);
    if (!modelled) bones[i + 3].position.x = Math.sign(bones[i + 3].position.x) * (0.107 + 0.022 * p.morphs.shoulders);
    bones[i + 3].scale.setScalar(p.arm);
    // Goalkeeper gloves: the code body's hands are mitts; real hands only need the glove's bulk.
    const glove = modelled ? [1.12, 1.08, 1.12] : [1.6, 1.28, 1.44];
    bones[i + 5].scale.set(keeper ? glove[0] : 1, keeper ? glove[1] : 1, keeper ? glove[2] : 1).divideScalar(p.arm);
  }
}
