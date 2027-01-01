import * as T from "three";

// What a raised arm does to the shoulder. Skinning mixes the turns of two
// bones, and no mix of turns makes a muscle bunch up, and the folds of a sleeve
// that hung down turn with the arm. tools/makehuman/raise.ts lets the cloth fall
// over an arm out to the side, raised like a hand in class, straight up, and out
// in front. This mixes the four by where the arm points.

export const RAISED = ["out", "high", "up", "front"] as const;
export type Raise = (typeof RAISED)[number];
/** The attribute `face` counts rows in the table of expressions. From here on they are rows in this table. */
export const RAISE_FROM = 40000;
const ROW = 512;
const { clamp, smoothstep } = T.MathUtils;

/** Bytes for each vertex in a file of raise.ts: its number, and for each pose its way, the turn of its normal and the change of its light. */
export const RAISE_ROW = 2 + 10 * RAISED.length;

/** Write the rows into `face` and make the table. */
export function raiseTable(file: ArrayBuffer, face: T.BufferAttribute) {
  const count = file.byteLength / RAISE_ROW,
    vertices = new Uint16Array(file, 0, count),
    ways = new Int16Array(file, count * 2, count * 3 * RAISED.length),
    turns = new Int8Array(file, count * (2 + 6 * RAISED.length));
  const lines = Math.ceil(count / ROW),
    data = new Uint16Array(ROW * 2 * lines * RAISED.length * 4);
  vertices.forEach((v, i) => {
    face.setX(v, RAISE_FROM + i);
    for (let k = 0; k < RAISED.length; k++) {
      const from = k * count + i,
        to = ((k * lines + Math.floor(i / ROW)) * ROW + (i % ROW)) * 8;
      // Centimetres, because half floats are coarse near zero.
      for (let c = 0; c < 3; c++) {
        data[to + c] = T.DataUtils.toHalfFloat(ways[from * 3 + c] / 1000);
        data[to + 4 + c] = T.DataUtils.toHalfFloat(turns[from * 4 + c] / 63);
      }
      data[to + 3] = T.DataUtils.toHalfFloat(turns[from * 4 + 3] / 127);
    }
  });
  const table = new T.DataTexture(data, ROW * 2, lines * RAISED.length, T.RGBAFormat, T.HalfFloatType);
  table.needsUpdate = true;
  return table;
}

/** What the shader has to know of the right arm and of the left. */
export interface Lifted {
  /** How much of each pose it is in. */
  raised: T.Vector4[];
  /** Its joint in the bind pose, and how far it is rolled about its own length. */
  rolled: T.Vector4[];
}
/** For a rig with these joints: see `skeleton`. */
export function lifting(config?: readonly (readonly number[])[]): Lifted {
  const joint = (k: number): number[] => {
    if (!config || k < 0) return [0, 0, 0];
    const [parent, ...at] = config[k];
    return joint(parent).map((v, c) => v + at[c]);
  };
  const at = (k: number) => new T.Vector4(...(joint(k) as [number, number, number]), 0);
  return { raised: [new T.Vector4(), new T.Vector4()], rolled: [at(6), at(12)] };
}

/** From the shoulder, where the skin and the sleeve do not roll with the arm, to the elbow, where they do. */
export const ROLL_LENGTH = 0.25;
/** The roll of an arm that is turned by `q`: none when it went straight to where it points. */
export const rollOf = ({ y, w }: T.Quaternion) => 2 * Math.atan(y / (Math.abs(w) < 1e-6 ? 1e-6 : w));

const way = new T.Vector3(),
  whole = new T.Quaternion();
/** Where the arms point, for a shader. */
export function raising(bones: T.Bone[], { raised: to, rolled }: Lifted) {
  for (const k of [0, 1]) {
    const side = k ? 1 : -1;
    whole.multiplyQuaternions(bones[k ? 19 : 18].quaternion, bones[k ? 12 : 6].quaternion);
    way.set(0, -1, 0).applyQuaternion(whole);
    rolled[k].w = rollOf(whole);
    const lift = Math.acos(clamp(-way.y, -1, 1)),
      round = Math.atan2(way.z, side * way.x);
    const high = clamp((lift - 1.57) / 0.49, 0, 1),
      up = clamp((lift - 2.06) / 0.5, 0, 1),
      level = smoothstep(lift, 0.35, 1.55) * (1 - high),
      front = smoothstep(round, 0.1, 1.45);
    // An arm that swings back stays below the shoulder and needs little.
    const behind = smoothstep(-round, 0.3, 1.2);
    to[k].set(level * (1 - front) * (1 - 0.8 * behind), high - up, up, level * front);
  }
}

/** For skinning.ts, in a shader that has the attribute `face`. */
export const RAISE_PARS = /* glsl */ `
  uniform sampler2D raiseTable;
  uniform vec4 raised[2], rolled[2];
  // An arm rolls along its whole length. Most of it stays behind at the shoulder, or the sleeve would be wrung out there.
  mat4 rollBack(vec4 roll, float y){
    float a=-roll.w*(1.-clamp((roll.y-y)/${ROLL_LENGTH},0.,1.)), c=cos(a), s=sin(a);
    return mat4(c,0.,-s,0., 0.,1.,0.,0., s,0.,c,0., roll.x-c*roll.x-s*roll.z,0.,roll.z+s*roll.x-c*roll.z,1.);
  }`;
/** Comes before the bones are mixed. */
export const RAISE_ROLL = /* glsl */ `
  {
    int side=position.x<0.?0:1;
    if(abs(rolled[side].w)>.001&&position.y>rolled[side].y-${ROLL_LENGTH}){
      float upper=side==0?6.:12.;
      mat4 back=rollBack(rolled[side],position.y);
      if(skinIndex.x==upper)boneMatX=boneMatX*back;
      if(skinIndex.y==upper)boneMatY=boneMatY*back;
      if(skinIndex.z==upper)boneMatZ=boneMatZ*back;
      if(skinIndex.w==upper)boneMatW=boneMatW*back;
    }
  }`;
export const RAISE_BASE = /* glsl */ `
  vec3 raiseMove=vec3(0.),raiseFace=vec3(0.);
  float raiseLight=0., raiseAll=0.;
  if(face>=${RAISE_FROM}.){
    vec4 share=raised[position.x<0.?0:1];
    raiseAll=share.x+share.y+share.z+share.w;
    if(raiseAll>.001){
      int row=int(face)-${RAISE_FROM}, lines=textureSize(raiseTable,0).y/${RAISED.length};
      ivec2 from=ivec2(row%${ROW}*2,row/${ROW});
      for(int k=0;k<${RAISED.length};k++){
        if(share[k]<.001)continue;
        vec4 way=texelFetch(raiseTable,from+ivec2(0,k*lines),0);
        raiseMove+=share[k]*.01*way.xyz;
        raiseLight+=share[k]*way.w;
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
