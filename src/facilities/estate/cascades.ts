import * as T from "three";

// Where the sun's shadow maps lie. The small ones move with the camera, the
// last one covers the whole estate and is drawn only when the estate changes.

/** Metres in front of a walker that each moving map serves, for 1, 3 and 4 maps. One map alone has to do all of it. */
const reaches: Record<number, number[]> = { 1: [84], 3: [17, 80], 4: [9, 34, 130] };
export const movingMaps = (count: number) => reaches[count] ?? [];

export interface Patch {
  centre: T.Vector3;
  radius: number;
}

/** Nothing on the estate is much taller, so the air above needs no shadows. */
const roofline = 16;

/** The part of the ground that one map should cover. `reach` holds at eye height and grows with the distance to the ground. */
export function patchFor(camera: T.PerspectiveCamera, reach: number, roofs = roofline): Patch {
  const eye = camera.position,
    ahead = camera.getWorldDirection(new T.Vector3());
  // The lower edge of the picture meets the ground first.
  const low = Math.sin(Math.min(Math.PI / 2, Math.asin(T.MathUtils.clamp(-ahead.y, -1, 1)) + T.MathUtils.degToRad(camera.fov / 2)));
  const clear = low > 0.02 ? Math.max(0, eye.y - roofs) / low : 0;
  const growth = 1 + clear / 14;
  // Zooming changes the size in steps, so the texels keep their size in between.
  const radius = 0.62 * reach * 2 ** (Math.ceil(2 * Math.log2(growth)) / 2);
  const ground = ahead.y < -0.02 ? eye.y / -ahead.y : Infinity;
  const centre = eye.clone().addScaledVector(ahead, Math.min(clear + (reach * growth) / 2, ground));
  centre.y = Math.min(centre.y, roofs / 2);
  return { centre, radius };
}

/** A map stays in use until the wanted patch has moved a good step or changed its size. */
export function serves(drawn: Patch | undefined, wanted: Patch) {
  return !!drawn && drawn.radius === wanted.radius && drawn.centre.distanceTo(wanted.centre) < wanted.radius * 0.14;
}

/** Axes of the picture that the sun sees. */
export function sunAxes(sun: T.Vector3) {
  const back = sun.clone().normalize(),
    right = new T.Vector3(0, 1, 0).cross(back).normalize();
  return { right, up: back.cross(right) };
}

/** Move a point by less than one texel, so that every map drawn from the same sun has its texels in the same places. */
export function snap(centre: T.Vector3, { right, up }: ReturnType<typeof sunAxes>, texel: number) {
  const step = (axis: T.Vector3) => {
    const at = centre.dot(axis);
    return Math.round(at / texel) * texel - at;
  };
  return centre.clone().addScaledVector(right, step(right)).addScaledVector(up, step(up));
}
