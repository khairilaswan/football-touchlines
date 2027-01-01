import * as T from "three";
import type { MatchLook } from "../../types";
import { skeleton } from "../../screens/career/live/three/athlete";
import { athleteSurface, type Outfit } from "../../screens/career/live/three/athleteSurface";
import { hairFur } from "../../screens/career/live/three/hairFur";
import { fitRig, identity } from "../../screens/career/live/three/identity";
import { PLAIN, type KitChoice } from "../../screens/career/live/three/kitChoices";
import { playerLevel, type Budget } from "../../screens/career/live/three/quality";
import { raising } from "../../screens/career/live/three/raise";
import { clothMaterial, clothShadow, type Cloth } from "./cloth";
import { NARROW, levels, type Garment, type Sex, type Wardrobe } from "./wardrobe";

// One person in everyday clothes: the head, hands and shoes of the match
// athlete, and two garments on the same bones.

export interface Person {
  /** Decides everything about the face that `look` leaves open. */
  seed: number;
  sex: Sex;
  look: Partial<MatchLook>;
  top: { kind: Exclude<Garment, "trousers"> } & Cloth;
  trousers: Cloth;
  /** Upper, second colour and sole. */
  shoes: KitChoice["colours"];
  socks: string;
  glasses?: string;
}

const clamp = T.MathUtils.clamp;

/** An ordinary build, and not a footballer's. */
function ordinary({ seed, sex, look }: Person, art: Wardrobe["people"][Sex]) {
  const profile = identity(seed, undefined, { height_cm: sex === "woman" ? 167 : 179, ...look } as MatchLook, art.meta),
    { morphs } = profile;
  const heavy = clamp(0.35 + 0.75 * morphs.mass, 0, 1);
  if (sex === "man") Object.assign(morphs, { muscle: -0.67, mass: 0.15 + 0.5 * heavy, shoulders: 0 });
  else {
    // Her face has its own shape already. His variations are too coarse for it.
    Object.assign(morphs, { muscle: -0.2, mass: 0.4 * heavy - 0.1, shoulders: 0 });
    morphs.jaw = clamp(morphs.jaw * 0.35 - 0.12, -0.5, 0.3);
    morphs.nose = clamp(morphs.nose * 0.5 - 0.15, -0.7, 0.4);
    morphs.cheeks *= 0.6;
    morphs.features *= 0.5;
    morphs.ears = Math.min(0, morphs.ears) * 0.5 - 0.25;
    morphs.lips = clamp(morphs.lips * 0.6 + 0.25, -0.3, 0.8);
    morphs.recess = 0;
  }
  // Yellow hair turns green in the shade of a room, and brown in real life.
  for (const key of ["hair", "beard", "brows"] as const) {
    const colour = new T.Color(profile[key]),
      { h, s, l } = colour.getHSL({ h: 0, s: 0, l: 0 }, T.SRGBColorSpace);
    if (h > 0.09 && h < 0.17 && l > 0.4) profile[key] = "#" + colour.setHSL(h - 0.03, s * 0.8, l * 0.94, T.SRGBColorSpace).getHexString();
  }
  // The clothes were cut for these arms and legs.
  Object.assign(profile, { arm: 1 + (profile.arm - 1) * 0.4, leg: 1 + (profile.leg - 1) * 0.4, torso: 1 + (profile.torso - 1) * 0.4 });
  return { profile, heavy };
}

/** Plain frames, around the joint of the head. */
function spectacles(colour: string, woman: boolean) {
  const group = new T.Group(),
    frame = new T.MeshStandardMaterial({ color: colour, roughness: 0.35, metalness: 0.1 });
  // Just clear of the brows, and level with the eyes
  const y = woman ? 0.0365 : 0.0405,
    z = woman ? 0.1068 : 0.113;
  const rim = new T.Shape(),
    [w, h, r] = [0.0235, 0.0185, 0.011];
  rim.moveTo(-w + r, -h);
  rim.lineTo(w - r, -h).quadraticCurveTo(w, -h, w, -h + r);
  rim.lineTo(w, h - r).quadraticCurveTo(w, h, w - r, h);
  rim.lineTo(-w + r, h).quadraticCurveTo(-w, h, -w, h - r);
  rim.lineTo(-w, -h + r).quadraticCurveTo(-w, -h, -w + r, -h);
  const path = new T.CatmullRomCurve3(rim.getSpacedPoints(36).slice(0, -1).map(({ x, y }) => new T.Vector3(x, y, 0)), true);
  const add = (geometry: T.BufferGeometry) => group.add(new T.Mesh(geometry, frame));
  for (const e of [-1, 1]) {
    add(new T.TubeGeometry(path, 48, 0.0013, 5, true).rotateY(e * 0.1).translate(e * 0.0325, y, z - 0.003));
    const arm = new T.CatmullRomCurve3([
      new T.Vector3(e * 0.0555, y + 0.008, z - 0.005),
      new T.Vector3(e * 0.071, y + 0.008, z - 0.02),
      new T.Vector3(e * 0.0765, y + 0.007, 0.03),
      new T.Vector3(e * 0.077, y - 0.012, 0.004),
    ]);
    add(new T.TubeGeometry(arm, 16, 0.0014, 5));
  }
  add(new T.TubeGeometry(new T.QuadraticBezierCurve3(new T.Vector3(-0.0095, y + 0.004, z), new T.Vector3(0, y + 0.0085, z + 0.002), new T.Vector3(0.0095, y + 0.004, z)), 8, 0.0013, 5));
  return { group, frame };
}

export function dress(wardrobe: Wardrobe, budget: Budget, body: Budget, person: Person) {
  const { sex, top, trousers } = person,
    art = wardrobe.people[sex],
    { profile, heavy } = ordinary(person, art);
  const surface = athleteSurface(art, body, false, false);
  const outfit: Outfit = {
    ...{ shirt: top.colour, trim: top.colour, shorts: trousers.colour, socks: person.socks },
    ...{ pattern: "plain", crest: null, keeper: false, official: false },
  };
  const style = surface.dress(undefined, profile, outfit, undefined, { ...PLAIN, colours: person.shoes });
  const mesh = new T.SkinnedMesh(art.geometry(1, style, PLAIN), surface.material),
    rig = skeleton(art.meta.config, art.meta.arms);
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  const sample = surface.bindBody(mesh);
  const fur = body.detail >= 2 ? hairFur(body) : undefined;
  let pelt: T.SkinnedMesh | undefined,
    grown = false;
  if (fur) {
    pelt = new T.SkinnedMesh(art.scalp(fur.layers(0)), fur.material);
    pelt.bind(rig, mesh.bindMatrix);
    pelt.morphTargetInfluences = mesh.morphTargetInfluences;
    mesh.add(pelt);
    grown = fur.dress(profile);
    pelt.visible = false;
  }
  fitRig(mesh, profile, false, true);
  for (const i of [6, 12]) rig.bones[i].position.x *= NARROW[sex];
  const own = mesh.morphTargetDictionary!.woman;
  if (own !== undefined) mesh.morphTargetInfluences![own] = 1;

  const clothes = [top, { kind: "trousers" as const, ...trousers }].map((cloth) => {
    const garment = wardrobe.garment(sex, cloth.kind, 1),
      lift = garment.userData.raise && { table: garment.userData.raise as T.Texture, raised: [new T.Vector3(), new T.Vector3()] };
    const wear = new T.SkinnedMesh(garment, clothMaterial(cloth.kind, cloth, lift));
    if (lift) {
      wear.customDepthMaterial = clothShadow(lift);
      wear.onBeforeRender = wear.onBeforeShadow = () => raising(rig.bones, lift.raised);
    }
    wear.bind(rig, mesh.bindMatrix);
    wear.morphTargetInfluences = [heavy];
    mesh.add(wear);
    return { kind: cloth.kind, wear };
  });
  const glasses = person.glasses ? spectacles(person.glasses, sex === "woman") : undefined;
  if (glasses) rig.bones[2].add(glasses.group);

  let level = 1;
  const parts = [mesh, ...clothes.map((c) => c.wear), ...(pelt ? [pelt] : [])];
  return {
    mesh,
    profile,
    surface,
    bones: rig.bones,
    /** What the room has to light. */
    materials: [surface.material, ...clothes.map((c) => c.wear.material as T.Material), ...(glasses ? [glasses.frame] : []), ...(fur ? [fur.material] : [])],
    /** One ball holds somebody who never gets up. */
    holds(ball: T.Sphere) {
      for (const part of parts) part.boundingSphere = ball;
    },
    /** `pixels` is how tall he or she would be standing up. */
    detail(pixels: number) {
      sample(pixels);
      const next = playerLevel(pixels, budget.detail, level);
      if (next === level) return;
      level = next;
      const layers = grown ? fur!.layers(level) : 0;
      mesh.geometry = art.geometry(level, layers ? -1 : style, PLAIN);
      for (const { kind, wear } of clothes) wear.geometry = wardrobe.garment(sex, kind, clamp(level, 0, levels - 1));
      if (!pelt) return;
      pelt.visible = layers > 0;
      if (layers) pelt.geometry = art.scalp(layers);
    },
    dispose() {
      rig.dispose();
      surface.dispose();
      (pelt?.material as T.Material | undefined)?.dispose();
      for (const { wear } of clothes) {
        (wear.material as T.Material).dispose();
        wear.customDepthMaterial?.dispose();
      }
      glasses?.frame.dispose();
      glasses?.group.traverse((o) => o instanceof T.Mesh && o.geometry.dispose());
    },
  };
}
export type Dressed = ReturnType<typeof dress>;
