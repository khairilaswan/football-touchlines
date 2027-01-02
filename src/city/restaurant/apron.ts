import * as T from "three";
import type { Dressed } from "../../talk/press3d/person";

// The clothes were cut for people who sit. Whoever works here stands and
// walks, so the shirt is tucked in and a long apron hangs over the waist.

const { PI, sin, cos } = Math,
  { smoothstep, lerp } = T.MathUtils;

/** Bones: see `bonesByName` in athlete.ts. */
const [PELVIS, SPINE, RIGHT, LEFT] = [0, 1, 3, 9];
/** Above and below the hips, in metres. */
const WAIST = 0.138,
  HEM = -0.5;

/** A cloth round the hips that follows both legs, and the band that holds it. */
function cut(colour: number) {
  const at: number[] = [],
    tint: number[] = [],
    joints: number[] = [],
    weights: number[] = [],
    index: number[] = [],
    ink = new T.Color(colour);
  const sheet = (cols: number, rows: number, half: number, top: number, low: number, out: number, shade: number) => {
    const first = at.length / 3;
    for (let r = 0; r <= rows; r++) {
      const y = lerp(top, low, r / rows),
        down = smoothstep(-y, 0, 0.42),
        // Over the belly and the hips, and then straight down
        full = smoothstep(-y, -0.11, 0.06);
      for (let c = 0; c <= cols; c++) {
        const a = lerp(-half, half, c / cols),
          fold = 0.007 * down * sin(a * 11 + 1.3 * sin(a * 3)),
          x = (0.186 + 0.032 * full + out + fold) * sin(a),
          z = cos(a) > 0 ? 0.03 + (0.155 + 0.018 * full + out + fold) * cos(a) : 0.03 + (0.145 + 0.045 * full + out) * cos(a);
        at.push(x, y, z);
        tint.push(ink.r * shade, ink.g * shade, ink.b * shade, 0.94);
        const leg = 0.86 * smoothstep(-y, 0.02, 0.36),
          left = smoothstep(x, -0.11, 0.11),
          up = 0.35 * smoothstep(y, 0.02, WAIST);
        joints.push(PELVIS, SPINE, RIGHT, LEFT);
        weights.push(1 - leg - up, up, leg * (1 - left), leg * left);
      }
    }
    const row = cols + 1;
    for (let r = 0; r < rows; r++)
      for (let c = 0; c < cols; c++) {
        const i = first + r * row + c;
        index.push(i, i + row, i + 1, i + 1, i + row, i + row + 1);
      }
  };
  sheet(56, 16, PI * 1.02, WAIST - 0.012, HEM, 0, 1);
  sheet(36, 2, PI, WAIST, WAIST - 0.05, 0.005, 0.72);
  const g = new T.BufferGeometry();
  g.setAttribute("position", new T.Float32BufferAttribute(at, 3));
  g.setAttribute("tint", new T.Float32BufferAttribute(tint, 4));
  g.setAttribute("skinIndex", new T.Uint16BufferAttribute(joints, 4));
  g.setAttribute("skinWeight", new T.Float32BufferAttribute(weights, 4));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
}

/** Ties an apron round somebody. `material` is made of `solid()` and seen from both sides. */
export function apron(body: Dressed, colour: number, material: T.Material) {
  const mesh = new T.SkinnedMesh(cut(colour), material);
  mesh.bind(body.mesh.skeleton, body.mesh.bindMatrix);
  mesh.frustumCulled = false;
  body.mesh.add(mesh);
  return mesh;
}
