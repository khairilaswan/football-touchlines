import * as T from "three";

// What a raised arm does to the shoulder. Skinning mixes the turns of two
// bones, and no mix of turns makes a muscle bunch up or keeps a sleeve round.
// tools/makehuman/raise.ts works out the shape of the cloth for an arm out to
// the side, up, and out in front. This mixes them by where the arm points.

export const RAISED = ["out", "up", "front"] as const;
export type Raise = (typeof RAISED)[number];
/** The attribute `face` counts rows in the table of expressions. From here on they are rows in this table. */
export const RAISE_FROM = 40000;
const ROW = 512;
const { clamp, smoothstep } = T.MathUtils;

/** Write the rows into `face` and make the table. The file lists the vertices, then for each pose where they go and how their normals turn. */
export function raiseTable(file: ArrayBuffer, face: T.BufferAttribute) {
  const count = file.byteLength / (2 + 12 * RAISED.length),
    vertices = new Uint16Array(file, 0, count),
    raw = new Int16Array(file, count * 2);
  const lines = Math.ceil(count / ROW),
    data = new Uint16Array(ROW * 2 * lines * RAISED.length * 4);
  vertices.forEach((v, i) => {
    face.setX(v, RAISE_FROM + i);
    for (let k = 0; k < RAISED.length; k++) {
      const from = (k * count + i) * 6,
        to = ((k * lines + Math.floor(i / ROW)) * ROW + (i % ROW)) * 8;
      // Centimetres, because half floats are coarse near zero.
      for (let c = 0; c < 3; c++) data[to + c] = T.DataUtils.toHalfFloat(raw[from + c] / 1000);
      for (let c = 0; c < 3; c++) data[to + 4 + c] = T.DataUtils.toHalfFloat(raw[from + 3 + c] / 10000);
    }
  });
  const table = new T.DataTexture(data, ROW * 2, lines * RAISED.length, T.RGBAFormat, T.HalfFloatType);
  table.needsUpdate = true;
  return table;
}

const way = new T.Vector3();
/** How much of each pose the right arm and the left arm are in. */
export function raising(bones: T.Bone[], to: T.Vector3[]) {
  for (const k of [0, 1]) {
    const side = k ? 1 : -1;
    way.set(0, -1, 0).applyQuaternion(bones[k ? 12 : 6].quaternion).applyQuaternion(bones[k ? 19 : 18].quaternion);
    const lift = Math.acos(clamp(-way.y, -1, 1)),
      round = Math.atan2(way.z, side * way.x);
    const up = clamp((lift - 1.5) / 1.35, 0, 1),
      level = smoothstep(lift, 0.35, 1.5) * (1 - up),
      front = smoothstep(round, 0.1, 1.45);
    // An arm that swings back stays below the shoulder and needs little.
    const behind = smoothstep(-round, 0.3, 1.2);
    to[k].set(level * (1 - front) * (1 - 0.8 * behind), up, level * front);
  }
}

/** For skinning.ts, in a shader that has the attribute `face`. */
export const RAISE_PARS = /* glsl */ `
  uniform sampler2D raiseTable;
  uniform vec3 raised[2];`;
export const RAISE_BASE = /* glsl */ `
  vec3 raiseMove=vec3(0.),raiseFace=vec3(0.);
  if(face>=${RAISE_FROM}.){
    vec3 share=raised[position.x<0.?0:1];
    if(share.x+share.y+share.z>.001){
      int row=int(face)-${RAISE_FROM}, lines=textureSize(raiseTable,0).y/${RAISED.length};
      ivec2 from=ivec2(row%${ROW}*2,row/${ROW});
      for(int k=0;k<${RAISED.length};k++){
        raiseMove+=share[k]*.01*texelFetch(raiseTable,from+ivec2(0,k*lines),0).xyz;
        raiseFace+=share[k]*texelFetch(raiseTable,from+ivec2(1,k*lines),0).xyz;
      }
      float wide=skinWeight.x*length(boneMatX[0])+skinWeight.y*length(boneMatY[0])+skinWeight.z*length(boneMatZ[0])+skinWeight.w*length(boneMatW[0]);
      float tall=skinWeight.x*length(boneMatX[1])+skinWeight.y*length(boneMatY[1])+skinWeight.z*length(boneMatZ[1])+skinWeight.w*length(boneMatW[1]);
      float deep=skinWeight.x*length(boneMatX[2])+skinWeight.y*length(boneMatY[2])+skinWeight.z*length(boneMatZ[2])+skinWeight.w*length(boneMatW[2]);
      mat3 own=turnOf(mat3(mixed[0].xyz/wide,mixed[1].xyz/tall,mixed[2].xyz/deep));
      raiseMove=own*raiseMove*wide;
      raiseFace=own*raiseFace;
    }
  }`;
