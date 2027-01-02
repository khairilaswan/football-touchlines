import * as T from "three";

// Glasses on the joint of the head: a rim round each eye, a bridge and two arms.

export const FRAMES = ["rectangle", "square", "round", "oval", "aviator", "browline", "cat_eye", "rimless"] as const;
export type Frames = (typeof FRAMES)[number];
export interface Glasses {
  frames: Frames;
  colour: string;
  /** Sunglasses. */
  dark?: boolean;
}

/** Half the width and height of a glass, how round its corners are, and how thick the rim is, in metres. */
const SIZES: Record<Frames, [wide: number, high: number, round: number, rim: number]> = {
  rectangle: [0.0235, 0.0165, 0.009, 0.0013],
  square: [0.0245, 0.0195, 0.0085, 0.0021],
  round: [0.0215, 0.0215, 0.0215, 0.0011],
  oval: [0.024, 0.0165, 0.0165, 0.0011],
  aviator: [0.0255, 0.021, 0.017, 0.0009],
  browline: [0.0238, 0.0185, 0.0125, 0.0008],
  cat_eye: [0.0245, 0.0172, 0.011, 0.0019],
  rimless: [0.0235, 0.0165, 0.0105, 0.0004],
};

/** The outline of one glass. `e` is 1 for the eye on the side of +x, and the outside of the glass is there. */
function outline(frames: Frames, e: number) {
  const [w, h, r] = SIZES[frames],
    shape = new T.Shape();
  shape.moveTo(-w + r, -h);
  shape.lineTo(w - r, -h).quadraticCurveTo(w, -h, w, -h + r);
  shape.lineTo(w, h - r).quadraticCurveTo(w, h, w - r, h);
  shape.lineTo(-w + r, h).quadraticCurveTo(-w, h, -w, h - r);
  shape.lineTo(-w, -h + r).quadraticCurveTo(-w, -h, -w + r, -h);
  return shape
    .getSpacedPoints(60)
    .slice(0, -1)
    .map(({ x, y }) => {
      if (w === h) [x, y] = [Math.cos(Math.atan2(y, x)) * w, Math.sin(Math.atan2(y, x)) * h];
      // A drop that hangs down on the outside, and corners that point up
      if (frames === "aviator") [x, y] = [x + 0.0025 * (y / h), y - 0.004 * (1 - (x / w) ** 2) * Number(y < 0) + 0.002 * (x / w)];
      if (frames === "cat_eye") y += 0.0042 * Math.max(0, x / w + 0.35) * Math.max(0, 0.35 + y / h);
      return new T.Vector2(x * e, y);
    });
}

export function spectacles({ frames, colour, dark }: Glasses, woman: boolean) {
  const group = new T.Group(),
    metal = frames === "aviator" || frames === "round" || frames === "rimless",
    frame = new T.MeshStandardMaterial({ color: colour, roughness: metal ? 0.28 : 0.35, metalness: metal ? 0.75 : 0.1 }),
    glass = new T.MeshStandardMaterial({ color: dark ? "#0c0d0f" : "#dfe8ee", roughness: 0.06, metalness: 0, transparent: true, opacity: dark ? 0.86 : 0.1, side: T.DoubleSide, depthWrite: false });
  // Just clear of the brows, and level with the eyes
  const y = woman ? 0.0365 : 0.0405,
    z = woman ? 0.1068 : 0.113,
    [w, h, , rim] = SIZES[frames];
  const add = (geometry: T.BufferGeometry, material: T.Material = frame) => group.add(new T.Mesh(geometry, material));
  const V = (x: number, up: number, out: number) => new T.Vector3(x, up, out);
  const arms = y + (frames === "aviator" ? 0.01 : Math.min(0.008, h - 0.006));
  for (const e of [-1, 1]) {
    const line = outline(frames, e),
      place = (g: T.BufferGeometry) => g.rotateY(e * 0.1).translate(e * (w + 0.009), y, z - 0.003);
    const tube = (points: T.Vector2[], thick: number, closed: boolean) => place(new T.TubeGeometry(new T.CatmullRomCurve3(points.map((p) => V(p.x, p.y, 0)), closed), closed ? 60 : 30, thick, 6, closed));
    add(tube(line, rim, true));
    // The bar over the brow
    if (frames === "browline") add(tube(line.filter((p) => p.y > h * 0.42).sort((a, b) => a.x - b.x), 0.0023, false));
    add(place(new T.ShapeGeometry(new T.Shape(line))), glass);
    const side = w * 2 + 0.0085,
      thick = metal ? 0.0009 : Math.max(0.0014, rim * 0.85);
    add(new T.TubeGeometry(new T.CatmullRomCurve3([V(e * side, arms, z - 0.005), V(e * 0.071, arms, z - 0.02), V(e * 0.0765, y + 0.007, 0.03), V(e * 0.077, y - 0.012, 0.004)]), 16, thick, 5));
  }
  const bridge = (up: number, rise: number) => add(new T.TubeGeometry(new T.QuadraticBezierCurve3(V(-0.0098, y + up, z), V(0, y + up + rise, z + 0.002), V(0.0098, y + up, z)), 8, Math.max(0.0009, rim), 5));
  bridge(0.004, 0.0045);
  if (frames === "aviator") bridge(0.0135, 0.001);
  return { group, materials: [frame, glass] };
}
