import * as T from "three";
import type { Identity } from "./identity";
import { lifting, raising } from "./raise";

// Three displacement fields on the shared bind mesh. Rest refines the scan,
// build follows the player's measurements, and load changes with the pose.
// Both sides of a seam (and the skin under a cuff) use the same landmarks.
const { clamp, smoothstep } = T.MathUtils;
const rest = 0, frame = 1, waist = 2, arm = 3, leg = 4, breath = 5;
const shoulder = 6, elbow = 8, hand = 10, hip = 12, knee = 14, ankle = 16;
const roll = 18, channels = 20;
const bell = (v: number, centre: number, width: number) => {
  const u = (v - centre) / width;
  return Math.exp(-u * u);
};

class Field extends T.Vector3 {
  driver = rest;
  move(driver: number, x: number, y: number, z: number) {
    this.driver = driver;
    this.set(x, y, z);
  }
}

// Millimetres, origin at the pelvis. Use bind position rather than normals for
// the offsets so UV splits, flipped hems and overlapping layers stay together.
function shape(fields: Field[], part: number, cuff: boolean, x: number, y: number, z: number) {
  const [base, size, flex] = fields;
  const side = x < 0 ? -1 : 1, left = x > 0 ? 1 : 0;
  const ax = Math.abs(x);
  if (part === 2 || part === 3 || (part === 0 && y < -200)) {
    const thigh = bell(y, -235, 160), calf = bell(y, -610, 94);
    const cap = bell(y, -443, 49);
    const split = 1 - smoothstep(y, -185, -65);
    const out = clamp((ax - 104 - 17 * smoothstep(-y, 450, 570)) / 68, -1, 1);
    const forward = clamp((z - 13 + 36 * smoothstep(-y, 425, 565)) / 79, -1, 1);
    const front = Math.max(0, forward), back = Math.max(0, -forward);
    const inner = Math.max(0, -out);
    // The medial quad comes further down the knee. The calf has a higher
    // outside head and narrows into an Achilles tendon above the boot.
    const quad = bell(y, -292 - 62 * inner, 90);
    const soleus = bell(y, -570 - 34 * inner, 74);
    const tendon = bell(y, -721, 86);
    const seat = bell(y, -52, 108);
    const edge = side * smoothstep(ax, 0, 46);
    const outer = smoothstep(ax, 95, 175);
    const end = smoothstep(y, -846, -790) * (1 - smoothstep(y, 25, 91));
    base.move(rest,
      edge * end * (outer * (8 * seat + 10 * thigh) + out * (6 * quad - 2 * soleus - 4 * cap - 9 * tendon) - 9 * calf + 4 * cap),
      0, end * (forward * (5 * quad - 5 * cap - 7 * tendon) - 12 * seat * back - 4 * soleus * back + 4 * front * cap));
    size.move(leg, edge * end * (outer * 12 * seat + out * (11 * thigh + 6 * calf + 3 * cap)),
      0, end * forward * (10 * seat + 13 * thigh + 9 * calf + 3 * cap));
    if (y < -495) {
      const push = smoothstep(-y, 495, 565) * end;
      flex.move(ankle + left, edge * 4 * out * soleus * push, 5 * calf * push, -9 * soleus * back * push);
    } else if (y < -205) {
      const bend = smoothstep(y, -495, -452) * (1 - smoothstep(y, -263, -205));
      flex.move(knee + left, edge * out * bend * (6 * quad - 3 * cap),
        6 * front * cap * bend, bend * (front * (9 * cap - 4 * quad) - 8 * back * quad));
    } else {
      const drive = seat * (1 - split);
      flex.move(hip + left, edge * 6 * outer * drive, -4 * back * drive, -11 * back * drive);
    }
    return;
  }

  // Elbow, wrist and forearm. The brachioradialis is broad near the
  // elbow and becomes a tendon before it reaches the palm.
  if (part === 0 && y < 270) {
    const out = clamp((ax - 198) / 45, -1, 1);
    const across = clamp((z - 21 - 13 * bell(y, 181, 82)) / 47, -1, 1);
    const wrist = smoothstep(y, -78, 25);
    const fore = bell(y, 93, 67), hinge = bell(y, 186, 46);
    const upper = bell(y, 305, 73);
    const breadth = -4 * hinge - 3 * bell(y, 35, 54) + 5 * upper;
    base.move(rest, side * (out * breadth + 9 * upper) * wrist, 0, across * breadth * wrist);
    size.move(arm, side * (out * (4 + 6 * fore + 8 * upper) + 9 * upper) * wrist, 0,
      across * (5 + 6 * fore + 6 * upper) * wrist);
    if (y < 162) {
      const squeeze = fore * (1 - smoothstep(y, 110, 162)) * wrist;
      flex.move(hand + left, side * 5 * out * squeeze, 2 * squeeze, (4 * across + 2 * out) * squeeze);
    } else {
      const biceps = bell(y, 286, 62);
      flex.move(elbow + left, side * out * 5 * biceps, 4 * biceps, across * (across > 0 ? 12 : 5) * biceps);
    }
    return;
  }

  // Share the arm sculpt between the two layers at the sleeve opening.
  const sleeve = part === 0 ? y < 420 : cuff;
  const out = clamp((ax - 198) / 49, -1, 1);
  const depth = clamp((z - 22) / 58, -1, 1);
  const cap = bell(y, 421, 72) * smoothstep(ax, 136, 224);
  const upper = bell(y, 305, 73) * Number(sleeve);
  const chest = bell(y, 365, 98), belt = bell(y, 165, 81);
  const ribs = clamp(ax / 151, 0, 1) * (1 - smoothstep(ax, 145, 210)) * Number(!sleeve);
  const pec = bell(ax, 85, 61) * bell(y, 374, 58);
  const forward = clamp((z - 25) / 105, -1, 1) * Number(!sleeve);
  const trap = bell(y, 507, 56) * bell(ax, 105, 59);
  const neck = bell(y, 530, 51) * smoothstep(ax, 24, 62);
  const lift = smoothstep(y, 405, 485);
  base.move(rest, side * (ribs * (18 * chest - 8 * belt) + 16 * cap + (9 + 5 * out) * upper + 4 * neck),
    9 * cap * lift + 4 * trap,
    forward * (7 * chest + 11 * pec - 8 * belt) + depth * (10 * cap + 6 * upper));
  if (y < 262 && !sleeve) {
    const mid = bell(y, 132, 106) * (1 - smoothstep(y, 172, 262));
    size.move(waist, side * ribs * 17 * mid, 0, forward * 16 * mid);
  } else {
    const rib = chest * smoothstep(y, 262, 335);
    size.move(sleeve ? arm : frame,
      side * (ribs * 19 * rib + 19 * cap + (8 + 10 * out) * upper + 7 * neck),
      6 * cap * lift + 7 * trap, forward * (14 * rib + 7 * pec) + depth * (12 * cap + 11 * upper));
  }
  if (sleeve && y < 353) {
    const biceps = bell(y, 286, 62) * (1 - smoothstep(y, 306, 353));
    flex.move(elbow + left, side * out * 5 * biceps, 4 * biceps, depth * (depth > 0 ? 12 : 5) * biceps);
  } else if (sleeve || y > 441 || ax > 137) {
    const reach = smoothstep(y, 353, 428);
    flex.move(shoulder + left, side * (8 * cap + 5 * trap) * reach, (9 * cap + 7 * trap) * reach, 6 * depth * cap * reach);
  } else {
    const expand = bell(y, 343, 94) * (1 - smoothstep(y, 387, 441)) * (1 - smoothstep(ax, 100, 137));
    flex.move(breath, side * ribs * 4 * expand, 3 * expand, forward * 8 * expand);
  }
}

const distance = 0.00025; // metres per signed byte
const byte = (v: number) => clamp(Math.round(v), -127, 127);

/** Bake once when loading the asset. The slope of each field is the first
 * order inverse-transpose correction to the scan normal: -transpose(J) n.
 * Keep its tangent part so a bulge changes the lighting, not its intensity. */
export function anatomyAttributes(attributes: Record<string, T.BufferAttribute>) {
  const { position, normal, part, detail, skinIndex, skinWeight } = attributes;
  const fields = [new Field(), new Field(), new Field()];
  const sample = fields.map(() => new Field());
  const layers = fields.map((_, k) => {
    const move = new Int8Array(position.count * 4), turn = new Int8Array(position.count * 4);
    attributes["bodyMove" + k] = new T.BufferAttribute(move, 4);
    attributes["bodyTurn" + k] = new T.BufferAttribute(turn, 4, true);
    return { move, turn };
  });
  const n = new T.Vector3(), slope = new T.Vector3();
  const jacobian = fields.map(() => new T.Vector3());
  for (let i = 0; i < position.count; i++) {
    const p = part.getX(i), cuff = detail.getY(i) > 0.5;
    const x = position.getX(i) * 1000, y = position.getY(i) * 1000, z = position.getZ(i) * 1000;
    if (p === 0 && y < 172 && y > -123) {
      // Spread pronation along the radius. The wrist's own bone weights
      // already supply the last part of the turn near the glove cuff.
      let share = 0;
      for (let k = 0; k < 4; k++) {
        const bone = skinIndex.getComponent(i, k);
        if (bone === 7 || bone === 13) share += skinWeight.getComponent(i, k);
      }
      layers[0].turn[4 * i + 3] = byte(127 * share * smoothstep(-y, -172, 85));
    }
    if (p > 3 || y > 601 || (p === 0 && cuff) || (p === 3 && cuff)) continue;
    shape(fields, p, cuff, x, y, z);
    n.fromBufferAttribute(normal, i).normalize();
    for (let axis = 0; axis < 3; axis++) {
      shape(sample, p, cuff, x + Number(axis === 0), y + Number(axis === 1), z + Number(axis === 2));
      for (let k = 0; k < fields.length; k++) {
        const gradient = fields[k].driver === sample[k].driver ? fields[k].dot(n) - sample[k].dot(n) : 0;
        jacobian[k].setComponent(axis, gradient);
      }
    }
    for (let k = 0; k < fields.length; k++) {
      const { move, turn } = layers[k];
      const direction = fields[k];
      slope.copy(jacobian[k]).addScaledVector(n, -jacobian[k].dot(n));
      for (let j = 0; j < 3; j++) {
        move[i * 4 + j] = byte(direction.getComponent(j) / (1000 * distance));
        turn[i * 4 + j] = byte(slope.getComponent(j) * 127);
      }
      move[i * 4 + 3] = direction.driver;
    }
  }
}

// Angle of the long axis to its rest direction. A forearm turning palm-up
// must not recruit the biceps as if the elbow had bent by the same amount.
function bend(bone: T.Bone, start: number, full: number) {
  const q = bone.quaternion;
  return smoothstep(2 * (q.x * q.x + q.z * q.z), start, full);
}

/** `config`: the joints of the rig, for a body that has a table of raise.ts. */
export function anatomy(config?: readonly (readonly number[])[]) {
  const weights = new Float32Array(channels);
  weights[rest] = 1;
  const grip = new T.Vector2();
  const lifted = lifting(config),
    { raised, rolled } = lifted;
  const joints = [0, 16, 2, 6, 7, 8, 12, 13, 14, 3, 4, 9, 10];
  const centres = joints.map(() => new T.Vector3());
  let tone = 1;
  return {
    grip,
    centres,
    uniforms: { muscleLoad: { value: weights }, palmGrip: { value: grip }, raised: { value: raised }, rolled: { value: rolled } },
    fit(profile: Identity) {
      const { mass, muscle, shoulders } = profile.morphs;
      const { a, head } = profile;
      // Older saves have no measurements. Keep the same small range of
      // variation on every replay without changing height, reach or stride.
      const fallback = !a.build && !a.weight_kg && !a.muscularity && !a.shoulder_width;
      const build = fallback ? head.build : mass;
      const power = fallback ? head.power : muscle;
      weights[frame] = clamp(0.7 * shoulders + 0.38 * build + 0.39 * power, -1, 1);
      weights[waist] = clamp(1.21 * build - 0.31 * power, -1, 1);
      weights[arm] = clamp(0.66 * build + 0.68 * power + 0.16 * shoulders - 2 * (profile.arm - 1), -1, 1);
      weights[leg] = clamp(0.93 * build + 0.63 * power - 2 * (profile.leg - 1), -1, 1);
      tone = clamp(0.9 + 0.27 * power - 0.14 * build, 0.55, 1.12);
    },
    breathe(time: number, offset: number, effort: number, fatigue: number) {
      const inhale = 0.5 + 0.5 * Math.sin(time * 1.73 + offset + 0.24 * Math.sin(time * 3.46 + offset));
      weights[breath] = inhale * clamp(0.43 + 0.38 * effort + 0.31 * fatigue, 0.4, 1);
    },
    pose(bones: T.Bone[], view?: T.Matrix4) {
      if (view) {
        for (let i = 0; i < joints.length; i++) {
          const centre = centres[i], world = bones[joints[i]].matrixWorld;
          if (i === 1) centre.set(0, 0.184, 0.018).applyMatrix4(world);
          else if (i === 2) centre.set(0, 0.024, 0.026).applyMatrix4(world);
          else centre.setFromMatrixPosition(world);
          centre.applyMatrix4(view);
        }
      }
      raising(bones, lifted);
      for (let i = 0; i < 2; i++) {
        const thigh = 3 + i * 6;
        const curl = grip.getComponent(i);
        const wrist = bones[thigh + 5].quaternion;
        weights[roll + i] = 2 * wrist.y * wrist.w;
        const flex = bend(bones[thigh + 4], 0.04, 1.25);
        // Above the shoulder the table of raise.ts has the whole shape.
        weights[shoulder + i] = tone * (1 - raised[i].z - 0.5 * raised[i].y) * (0.72 * bend(bones[thigh + 3], 0.04, 1.2) + 0.28 * bend(bones[18 + i], 0, 0.045));
        weights[elbow + i] = tone * flex;
        weights[hand + i] = tone * (0.46 * flex + 0.54 * curl);
        weights[hip + i] = tone * bend(bones[thigh], 0.02, 0.7);
        weights[knee + i] = tone * bend(bones[thigh + 1], 0.02, 1.22);
        weights[ankle + i] = tone * (0.65 * bend(bones[thigh + 2], 0, 0.19) + 0.35 * bend(bones[20 + i], 0, 0.08));
      }
    },
  };
}

// Both the lit and depth passes use the same fitted shape and grip. Compute
// them before Three begins either the normals or the position (the depth
// shader normally skips normals).
const declarations = /* glsl */ `
  attribute vec4 bodyMove0, bodyMove1, bodyMove2;
  attribute vec4 bodyTurn0, bodyTurn1, bodyTurn2;
  uniform float muscleLoad[${channels}];
  uniform vec2 palmGrip;
  mat2 curlJoint(float angle) {
    float c=cos(angle), s=sin(angle);
    return mat2(c,-s,s,c);
  }
`;
const deformation = /* glsl */ `
  float buildWeight=muscleLoad[int(bodyMove1.w)];
  float loadWeight=muscleLoad[int(bodyMove2.w)];
  vec3 bodyShift=(bodyMove0.xyz+bodyMove1.xyz*buildWeight+bodyMove2.xyz*loadWeight)*${distance};
  vec3 bodyNormal=normal+bodyTurn0.xyz+bodyTurn1.xyz*buildWeight+bodyTurn2.xyz*loadWeight;
  if(bodyTurn0.w>0.){
    float spin=muscleLoad[position.x<0.?${roll}:${roll+1}]*bodyTurn0.w;
    mat2 twist=curlJoint(spin);
    vec2 delta=position.xz+bodyShift.xz-vec2(sign(position.x)*.1995,.0204);
    bodyShift.xz+=twist*delta-delta;
    bodyNormal.xz=twist*bodyNormal.xz;
  }
  if(part<.5 && detail.y>.5 && position.y<-.114){
    // The scan already has curved fingers. Open them for a keeper reaching
    // for the ball. From little finger to index the knuckles form an arc.
    float side=sign(position.x);
    float grip=clamp(side<0.?palmGrip.x:palmGrip.y,0.,1.);
    float little=1.-smoothstep(-.034,.044,position.z);
    float thumb=smoothstep(.048,.062,position.z);
    float root=.175-.019*little;
    float reach=-position.y;
    vec2 digit=vec2(abs(position.x),position.y);
    vec2 facing=vec2(side*normal.x,normal.y);
    // Tips in the scan double back towards the palm, particularly the
    // little finger. Distance down the hand alone misses their last joint.
    float downFinger=reach-root+max(0.,.181-digit.x)*.92;
    float shortDigit=smoothstep(.60,1.,little);
    vec2 tip=vec2(.176-.005*shortDigit,-root-.048+.014*shortDigit);
    vec2 middle=vec2(.190-.008*shortDigit,-root-.032+.010*shortDigit);
    vec2 base=vec2(.196-.006*shortDigit,-root);
    // Distal first so the second joint follows the first one. A loose
    // hand closes on the little-finger side before the index finger.
    float fold=grip+.31*little*grip*(1.-grip);
    float finger=1.-thumb;
    mat2 distal=curlJoint((1.05*fold-.38)*smoothstep(.041,.067,downFinger+.014*shortDigit)*finger);
    mat2 centreJoint=curlJoint((1.47*fold-.71)*smoothstep(.020,.043,downFinger+.011*shortDigit)*finger);
    mat2 proximal=curlJoint((1.21*fold-.20)*smoothstep(-.014,.014,reach-root)*finger);
    vec2 bent=middle+centreJoint*(tip+distal*(digit-tip)-middle);
    bent=base+proximal*(bent-base);
    // Contact with the heel of the palm arrests the last two joints of a
    // fist. Leave the fingertips free for running and catching the ball.
    float tight=smoothstep(.58,.98,grip);
    float contact=tight*finger*smoothstep(.018,.063,downFinger);
    vec2 stop=vec2(.159,-.178);
    bent=mix(bent,stop+(bent-stop)*vec2(.66,.46),contact);
    bodyShift.xy+=(bent-digit)*vec2(side,1.);
    bodyNormal.xy=proximal*centreJoint*distal*facing*vec2(side,1.);
    bodyShift.z+=(.007-position.z)*.32*smoothstep(.015,.063,downFinger)*finger*fold;
    // Oppose the thumb across the fingers without moving the palm target.
    float closeThumb=thumb*smoothstep(.135,.175,reach);
    vec2 joint=vec2(.174,.050);
    mat2 oppose=curlJoint((.42-.67*grip)*closeThumb);
    vec2 pad=vec2(abs(position.x),position.z)-joint;
    bodyShift.xz+=(oppose*pad-pad)*vec2(side,1.);
    bodyNormal.xz=oppose*(bodyNormal.xz*vec2(side,1.))*vec2(side,1.);
    mat2 tuck=curlJoint(-1.08*tight*closeThumb);
    vec2 thumbTip=position.yz+bodyShift.yz-vec2(-.158,.069);
    bodyShift.yz+=tuck*thumbTip-thumbTip;
    bodyNormal.yz=tuck*bodyNormal.yz;
  }
`;

export function deformAthlete(source: string) {
  return declarations + source
    .replace("#include <batching_vertex>", "#include <batching_vertex>\n" + deformation)
    .replace("#include <beginnormal_vertex>", "#include <beginnormal_vertex>\nobjectNormal=normalize(bodyNormal);")
    .replace("#include <morphtarget_vertex>", "#include <morphtarget_vertex>\ntransformed+=bodyShift;");
}

// Estimate the fraction of the sky blocked by the nearest point on a
// neighbouring limb. Evaluate at vertices, after skinning, so the shadow
// opens up as the elbow moves away from the ribs or the chin lifts.
export const bodyLight = /* glsl */ `
  uniform vec3 bodyCentres[13];
  float shelter(vec3 at,vec3 n,int a,int b,float r){
    vec3 d=bodyCentres[b]-bodyCentres[a], delta=bodyCentres[a]-at;
    delta+=d*clamp(-dot(delta,d)/max(dot(d,d),.0001),0.,1.);
    float inv=inversesqrt(max(dot(delta,delta),.0001));
    float view=clamp(.36+.64*dot(delta,n)*inv,0.,1.);
    return view*min(1.,r*r*inv*inv);
  }
  float bodyShade(vec3 at,vec3 n){
    float shade=0.;
    bool arm=part<.5?(detail.y>.5||(position.y>-.15&&position.y<.42)):(part<1.5&&detail.y>.5);
    if(part>4.5||position.y>.55){
      shade=.42*shelter(at,n,0,1,.155);
    }else if(arm){
      shade=.52*shelter(at,n,0,1,.163);
    }else if(part<1.5 && position.y>0.){
      int s=position.x<0.?3:6;
      shade=.60*shelter(at,n,2,2,.132)+.47*shelter(at,n,s,s+1,.073)+.37*shelter(at,n,s+1,s+2,.055);
    }else{
      int other=position.x<0.?11:9;
      shade=.56*shelter(at,n,other,other+1,.105);
      if(position.y<-.45)shade+=.39*shelter(at,n,0,1,.154);
    }
    return min(shade,.59);
  }
`;
