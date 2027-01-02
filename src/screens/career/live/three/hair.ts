import * as T from "three";
import type { AthleteArt } from "./athleteModel";
import type { AthleteSurface } from "./athleteSurface";
import { hairFur } from "./hairFur";
import { edges } from "./hairline";
import { hairStrands } from "./hairStrands";
import { hairdo, type Hairdo } from "./hairStyles";
import type { Identity } from "./identity";
import type { Budget } from "./quality";

// Somebody's hair near the camera: short hair as fur, and what is longer as
// locks over it. From further away the modelled cap of hair does as well.

/** Hair up to this long, in metres, has no depth of its own. */
const STUBBLE = 0.006;

export function hairOn(art: AthleteArt, budget: Budget, mesh: T.SkinnedMesh, surface: AthleteSurface) {
  const fur = hairFur(budget),
    strands = hairStrands();
  const wear = (geometry: T.BufferGeometry, material: T.Material) => {
    const part = new T.SkinnedMesh(geometry, material);
    part.bind(mesh.skeleton, mesh.bindMatrix);
    part.visible = false;
    mesh.add(part);
    return part;
  };
  const pelt = wear(art.scalp(fur.layers(0)), fur.material),
    locks = wear(new T.BufferGeometry(), strands.material);
  pelt.morphTargetInfluences = mesh.morphTargetInfluences;
  let style: Hairdo | null = null,
    edge: ReturnType<typeof edges> | undefined,
    seed = 0;
  return {
    meshes: [pelt, locks],
    materials: [fur.material, strands.material] as T.Material[],
    /** `accent` is the colour of an elastic or a headband. */
    dress(profile: Identity, accent?: string) {
      style = profile.shaved ? null : hairdo(profile.a);
      if (!style) return;
      edge = edges(profile.a, profile.morphs.recess, style.clip);
      seed = profile.head.hair % 3;
      fur.dress(profile, style.clip, edge);
      strands.dress(profile, profile.a.accessory_colour || accent);
    },
    /** True where it takes the place of the modelled cap. */
    show(level: number) {
      const near = fur.layers(level),
        // Clippers leave so little that it is painted on the skin.
        layers = style && (style.locks || style.clip.top > STUBBLE) ? near : 0;
      surface.capped(!near);
      pelt.visible = layers > 0;
      locks.visible = layers > 0 && !!(style?.locks || style?.band);
      if (layers) pelt.geometry = art.scalp(layers);
      if (locks.visible) locks.geometry = art.locks(style!, edge!, level < 0 ? 1 : 0, seed);
      return layers > 0;
    },
    dispose() {
      fur.material.dispose();
      strands.material.dispose();
    },
  };
}
