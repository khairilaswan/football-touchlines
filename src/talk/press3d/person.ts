import * as T from "three";
import type { MatchLook } from "../../types";
import { skeleton } from "../../screens/career/live/three/athlete";
import { athleteSurface, type Outfit } from "../../screens/career/live/three/athleteSurface";
import { hairOn } from "../../screens/career/live/three/hair";
import { fitRig, identity } from "../../screens/career/live/three/identity";
import { PLAIN, type KitChoice } from "../../screens/career/live/three/kitChoices";
import { playerLevel, type Budget } from "../../screens/career/live/three/quality";
import { lifting, raising } from "../../screens/career/live/three/raise";
import { clothMaterial, clothShadow, type Cloth } from "./cloth";
import { FRAMES, spectacles, type Glasses } from "./spectacles";
import { NARROW, joints, levels, type Garment, type Sex, type Wardrobe } from "./wardrobe";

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
  const profile = identity(seed, undefined, { ...look, height_cm: look.height_cm || (sex === "woman" ? 167 : 179) } as MatchLook, art.meta),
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

/** The knot of a tie, between the leaves of the collar. */
function knot(colour: string, sex: Sex, art: Wardrobe["people"][Sex]) {
  const material = new T.MeshStandardMaterial({ color: colour, roughness: 0.55 }),
    mesh = new T.Mesh(new T.CylinderGeometry(0.0195, 0.0122, 0.042, 18, 4).scale(1, 1, 0.58), material),
    p = mesh.geometry.attributes.position;
  // Full in the middle, and round at its edges
  for (let i = 0; i < p.count; i++) p.setZ(i, p.getZ(i) * (1 + 0.25 * Math.cos((p.getY(i) / 0.042) * Math.PI)));
  mesh.geometry.computeVertexNormals();
  mesh.rotation.x = -0.34;
  mesh.position.set(0, sex === "woman" ? 0.482 : 0.486, sex === "woman" ? 0.0915 : 0.0955).sub(joints(art.meta.config)[16]);
  return { mesh, material };
}

/** What somebody has on the nose: what the room says, or what belongs to the person. */
function glassesOf({ glasses, look }: Person): Glasses | undefined {
  if (glasses) return { frames: "rectangle", colour: glasses };
  const dark = look.eyewear === "sunglasses";
  if (!dark && look.eyewear !== "glasses") return undefined;
  return { frames: FRAMES.find((f) => f === look.frames) ?? "rectangle", colour: look.frame_colour || "#1b1c1f", dark };
}

export function dress(wardrobe: Wardrobe, budget: Budget, body: Budget, person: Person) {
  const { sex } = person,
    art = wardrobe.people[sex],
    { profile, heavy } = ordinary(person, art);
  const surface = athleteSurface(art, body, false, false);
  const paint = ({ top, trousers, socks, shoes }: Person) => {
    const outfit: Outfit = {
      ...{ shirt: top.colour, trim: top.colour, shorts: trousers.colour, socks },
      ...{ pattern: "plain", crest: null, keeper: false, official: false },
    };
    return surface.dress(undefined, profile, outfit, undefined, { ...PLAIN, colours: shoes });
  };
  let style = paint(person);
  const mesh = new T.SkinnedMesh(art.geometry(1, style, PLAIN), surface.material),
    rig = skeleton(art.meta.config, art.meta.arms);
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  const sample = surface.bindBody(mesh);
  const hair = body.detail >= 2 ? hairOn(art, body, mesh, surface) : undefined;
  hair?.dress(profile);
  fitRig(mesh, profile, false, true);
  for (const i of [6, 12]) rig.bones[i].position.x *= NARROW[sex];
  const own = mesh.morphTargetDictionary!.woman;
  if (own !== undefined) mesh.morphTargetInfluences![own] = 1;

  let level = 1;
  /** The clothes, glasses and tie of `person`, over the body. */
  function put(person: Person, heavy: number) {
    const { top, trousers } = person;
    const clothes = [top, { kind: "trousers" as const, ...trousers }].map((cloth) => {
      const garment = wardrobe.garment(sex, cloth.kind, clamp(level, 0, levels - 1)),
        lift = garment.userData.raise && { table: garment.userData.raise as T.Texture, ...lifting(art.meta.config) };
      const wear = new T.SkinnedMesh(garment, clothMaterial(cloth.kind, cloth, lift));
      if (lift) {
        wear.customDepthMaterial = clothShadow(lift);
        wear.onBeforeRender = wear.onBeforeShadow = () => raising(rig.bones, lift);
      }
      wear.bind(rig, mesh.bindMatrix);
      wear.morphTargetInfluences = [heavy];
      mesh.add(wear);
      return { kind: cloth.kind, wear };
    });
    const worn = glassesOf(person),
      glasses = worn && spectacles(worn, sex === "woman");
    if (glasses) rig.bones[2].add(glasses.group);
    const tied = top.tie && (top.kind === "jacket" || top.kind === "shirt") ? knot(top.tie, sex, art) : undefined;
    if (tied) rig.bones[16].add(tied.mesh);
    return {
      clothes,
      materials: [...clothes.map((c) => c.wear.material as T.Material), ...(glasses?.materials ?? []), ...(tied ? [tied.material] : [])],
      off() {
        for (const { wear } of clothes) {
          wear.removeFromParent();
          (wear.material as T.Material).dispose();
          wear.customDepthMaterial?.dispose();
        }
        tied?.mesh.removeFromParent();
        tied?.mesh.geometry.dispose();
        tied?.material.dispose();
        glasses?.group.removeFromParent();
        glasses?.materials.forEach((m) => m.dispose());
        glasses?.group.traverse((o) => o instanceof T.Mesh && o.geometry.dispose());
      },
    };
  }
  let on = put(person, heavy);

  return {
    mesh,
    profile,
    surface,
    bones: rig.bones,
    /** What the room has to light. */
    materials: [surface.material, ...on.materials, ...(hair?.materials ?? [])],
    /** One ball holds somebody who never gets up. */
    holds(ball: T.Sphere) {
      for (const part of [mesh, ...on.clothes.map((c) => c.wear), ...(hair?.meshes ?? [])]) part.boundingSphere = ball;
    },
    /** `pixels` is how tall he or she would be standing up. */
    detail(pixels: number) {
      sample(pixels);
      const next = playerLevel(pixels, budget.detail, level);
      if (next === level) return;
      level = next;
      mesh.geometry = art.geometry(level, hair?.show(level) ? -1 : style, PLAIN);
      for (const { kind, wear } of on.clothes) wear.geometry = wardrobe.garment(sex, kind, clamp(level, 0, levels - 1));
    },
    /** Another look or other clothes for the same person, in the appearance editor. A room that lit `materials` does not know the new ones. */
    restyle(next: Person) {
      const made = ordinary(next, art);
      Object.assign(profile, made.profile);
      style = paint(next);
      hair?.dress(profile);
      fitRig(mesh, profile, false, true);
      mesh.geometry = art.geometry(level, hair?.show(level) ? -1 : style, PLAIN);
      on.off();
      on = put(next, made.heavy);
    },
    dispose() {
      rig.dispose();
      surface.dispose();
      hair?.dispose();
      on.off();
    },
  };
}
export type Dressed = Omit<ReturnType<typeof dress>, "restyle">;
