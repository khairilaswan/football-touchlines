import * as T from "three";
import { deformAthlete, type anatomy } from "./anatomy";
import { dressVertex, kitParameters } from "./kitFabric";
import { portraitUniforms, sculpt } from "./portrait";
import { beardLift, beardMask } from "./facialHair";
import { RAISE_BASE, RAISE_PARS, RAISE_ROLL } from "./raise";

// Skinning that keeps the flesh round a joint. The usual way mixes where
// each bone would carry a point, and a mix of two places on a circle lies
// inside the circle: a raised shoulder caves in, and so do a bent hip and
// knee. Here the turns are mixed instead, and the point swings round the
// centre between its bones (Le and Hodgins, "Real-time skeletal skinning with
// optimized centers of rotation", 2016). A point that follows one bone moves
// exactly as before.

const MAX = 1.6; // metres; the centres are packed into 16 bits
const ARMS = [6, 12];

/** Where each vertex turns: the joints between its bones, weighed by how much it
 * shares them. The last number is how much of the plain mix it keeps: all of it
 * in the armpit, which is pulled tight between the arm and the ribs. */
export function turningCentres(
  config: readonly (readonly number[])[],
  position: ArrayLike<number>,
  bones: ArrayLike<number>,
  weights: ArrayLike<number>,
  count: number,
) {
  const joints: number[][] = [],
    depth: number[] = [];
  const joint = (k: number): number[] => {
    if (joints[k]) return joints[k];
    const [parent, x, y, z] = config[k];
    const up = parent < 0 ? [0, 0, 0] : joint(parent);
    depth[k] = parent < 0 ? 0 : depth[parent] + 1;
    return (joints[k] = [x + up[0], y + up[1], z + up[2]]);
  };
  config.forEach((_, k) => joint(k));
  const centres = new Int16Array(count * 4);
  for (let i = 0; i < count; i++) {
    let sum = 0,
      x = 0,
      y = 0,
      z = 0;
    for (let a = i * 4; a < i * 4 + 3; a++) {
      for (let b = a + 1; b < i * 4 + 4; b++) {
        const w = weights[a] * weights[b];
        if (!w || bones[a] === bones[b]) continue;
        // Two bones meet at the joint of the one further from the hips.
        const da = depth[bones[a]],
          db = depth[bones[b]];
        for (const [k, share] of [[bones[a], da > db ? 1 : da === db ? 0.5 : 0], [bones[b], db > da ? 1 : da === db ? 0.5 : 0]]) {
          x += w * share * joints[k][0];
          y += w * share * joints[k][1];
          z += w * share * joints[k][2];
        }
        sum += w;
      }
    }
    if (sum) centres.set([x / sum, y / sum, z / sum].map((v) => Math.round((v / MAX) * 32767)), i * 4);
    let plain = sum ? 0 : 1; // what a mesh without this attribute reads, too
    for (const arm of ARMS) {
      if (![0, 1, 2, 3].some((k) => bones[i * 4 + k] === arm && weights[i * 4 + k])) continue;
      const [jx, jy] = joints[arm];
      const above = 0.6 * (position[i * 3] - jx) * Math.sign(jx) + 0.8 * (position[i * 3 + 1] - jy);
      if (position[i * 3 + 1] > jy - 0.17) plain = 1 - T.MathUtils.smoothstep(above, -0.05, 0.03);
    }
    centres[i * 4 + 3] = Math.round(plain * 32767);
  }
  return new T.BufferAttribute(centres, 4, true);
}

const PARS = /* glsl */ `
#include <skinning_pars_vertex>
#ifdef USE_SKINNING
  attribute vec4 centre;
  // The turn in a mix of turns: the nearest rotation, by Higham's iteration.
  mat3 turnOf(mat3 m){
    for(int i=0;i<6;i++){
      vec3 a=cross(m[1],m[2]),b=cross(m[2],m[0]),c=cross(m[0],m[1]);
      float d=dot(m[0],a);
      if(d<1e-6)break;
      m=.5*(m+mat3(a,b,c)/d);
    }
    return m;
  }
  #ifdef RAISE
${RAISE_PARS}
  #endif
#endif`;
const BASE = /* glsl */ `
#include <skinbase_vertex>
#ifdef USE_SKINNING
  #ifdef RAISE
${RAISE_ROLL}
  #endif
  mat4 mixed=skinWeight.x*boneMatX+skinWeight.y*boneMatY+skinWeight.z*boneMatZ+skinWeight.w*boneMatW;
  mat3 swing=mat3(mixed);
  if(centre.w<1.){
    // Bones may be stretched to fit a player, so keep their lengths.
    vec3 size=skinWeight.x*vec3(length(boneMatX[0]),length(boneMatX[1]),length(boneMatX[2]))
      +skinWeight.y*vec3(length(boneMatY[0]),length(boneMatY[1]),length(boneMatY[2]))
      +skinWeight.z*vec3(length(boneMatZ[0]),length(boneMatZ[1]),length(boneMatZ[2]))
      +skinWeight.w*vec3(length(boneMatW[0]),length(boneMatW[1]),length(boneMatW[2]));
    swing=turnOf(mat3(mixed[0].xyz/size.x,mixed[1].xyz/size.y,mixed[2].xyz/size.z));
    swing=mat3(swing[0]*size.x,swing[1]*size.y,swing[2]*size.z);
  }
  #ifdef RAISE
${RAISE_BASE}
  #endif
#endif`;
const NORMAL = /* glsl */ `
#ifdef USE_SKINNING
  objectNormal=mat3(bindMatrix)*objectNormal;
  objectNormal=mat3(bindMatrixInverse)*mix(swing*objectNormal,mat3(mixed)*objectNormal,centre.w);
  #ifdef RAISE
  objectNormal=normalize(objectNormal)+mat3(bindMatrixInverse)*raiseFace;
  #endif
#endif`;
const VERTEX = /* glsl */ `
#ifdef USE_SKINNING
  #ifdef KIT_PARTS
  if(part>.5&&part<1.5&&detail.y>.5){
    // A sleeve lies on top of a raised arm and hangs from the underside.
    float right=step(position.x,0.);
    mat3 armTurn=mat3(getBoneMatrix(right>.5?${ARMS[0]}.:${ARMS[1]}.));
    vec3 fall=-vec3(armTurn[0].y,0.,armTurn[2].y)/length(armTurn[1]);
    vec3 round=normalize(vec3(position.x-.2+.4*right,0.,position.z-.022));
    float open=1.-smoothstep(.27,.40,position.y);
    #ifdef RAISE
    open*=1.-raiseAll; // the table has it hanging already
    #endif
    transformed+=fall*open*(.006+.022*max(0.,dot(round,fall)));
  }
  #endif
  vec3 pivot=centre.xyz*${MAX.toFixed(1)};
  vec4 placed=bindMatrix*vec4(transformed,1.);
  vec3 swung=(mixed*vec4(pivot,1.)).xyz+swing*(placed.xyz-pivot);
  transformed=(bindMatrixInverse*vec4(mix(swung,(mixed*placed).xyz,centre.w),1.)).xyz;
  #ifdef RAISE
  transformed+=mat3(bindMatrixInverse)*raiseMove;
  #endif
#endif`;

/** Put this skinning into a material's vertex shader. With KIT_PARTS defined and the
 * attributes `part` and `detail` declared, sleeves hang from raised arms too. */
export function roundJoints(vertexShader: string) {
  return vertexShader
    .replace("#include <skinning_pars_vertex>", PARS)
    .replace("#include <skinbase_vertex>", BASE)
    .replace("#include <skinnormal_vertex>", NORMAL)
    .replace("#include <skinning_vertex>", VERTEX);
}

/** The players' shadows bend the way the players do. */
export function shadowMaterial(uniforms: ReturnType<typeof anatomy>["uniforms"], garment?: Record<string, T.IUniform>, raise?: T.Texture) {
  const material = new T.MeshDepthMaterial({ depthPacking: T.RGBADepthPacking });
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms, garment, raise && { raiseTable: { value: raise } });
    const source = deformAthlete(shader.vertexShader);
    const dressed = garment ? dressVertex(source).replace("#include <morphtarget_vertex>",
      "#include <morphtarget_vertex>\ntransformed+=sculptHead(position,part);" + beardLift) : source;
    shader.vertexShader = (raise ? "#define RAISE\nattribute float face;\n" : "") + "#define KIT_PARTS\nattribute float part;\nattribute vec4 detail;\n" +
      (garment ? kitParameters + portraitUniforms + beardMask + sculpt : "") + roundJoints(dressed);
  };
  material.customProgramCacheKey = () => (garment ? "round-joints-kit" : "round-joints") + (raise ? "-raise" : "");
  return material;
}
