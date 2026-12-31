import * as T from "three";
import type { MatchLook } from "../../../../types";

// Independent choices keep a change of haircut or a missing field in an old
// team sheet from re-rolling the rest of a face. The dimensions describe
// procedural variations of the shared sculpt, not a library of scan files.
export const ranges = { head: 40, eyes: 30, nose: 30, mouth: 25, jaw: 25, hair: 108, beard: 54, frame: 15, skin: 36 };
export function portrait(seed: number, a: Partial<MatchLook>) {
  function pick(channel: number, count: number) {
    let x = seed ^ Math.imul(channel, 0x9e3779b9);
    x = Math.imul(x ^ (x >>> 16), 0x7feb352d);
    x = Math.imul(x ^ (x >>> 15), 0x846ca68b);
    return ((x ^ (x >>> 16)) >>> 0) % count;
  }
  const head = pick(1, ranges.head), eyes = pick(2, ranges.eyes), nose = pick(3, ranges.nose);
  const mouth = pick(4, ranges.mouth), jaw = pick(5, ranges.jaw), frame = pick(6, ranges.frame);
  const hair = pick(7, ranges.hair), beard = pick(8, ranges.beard), skin = pick(9, ranges.skin);
  const axis = (i: number, count: number) => 2 * (i % count) / (count - 1) - 1;
  const strength = (n = 50) => T.MathUtils.clamp((n - 50) / 50, -1, 1);
  const asymmetry = (.65 - .35 * strength(a.symmetry)) * (pick(10, 2) ? 1 : -1);
  const shape = a.face_shape ?? "";
  const wide = /long|narrow/.test(shape) ? -.56 : /square|round|broad/.test(shape) ? .56 : 0;
  const bridge = /flat|button|small/.test(a.nose ?? "") ? -.55 : /aquiline|prominent|hooked/.test(a.nose ?? "") ? .64 : 0;
  const deep = a.eye_shape === "deep_set" ? -.0023 : 0;
  const brow = a.brow_shape ?? "";
  return {
    head, eyes, nose, mouth, jaw, frame, hair, beard, skin,
    // Width, cheekbone prominence, mandibular angle and chin depth.
    planes: new T.Vector4(.069 * (wide + axis(head, 8) * (wide ? .52 : 1)),
      .004 * axis(Math.floor(head / 8), 5) + .002 * strength(a.cheekbones),
      .006 * axis(jaw, 5), .0045 * axis(Math.floor(jaw / 5), 5) + (a.chin === "receding" ? -.003 : 0)),
    // Interocular spacing, socket depth, lip width and smile line.
    spacing: new T.Vector4(.0025 * axis(eyes, 6), deep + .0022 * axis(Math.floor(eyes / 6), 5),
      .135 * axis(mouth, 5), .0018 * axis(Math.floor(mouth / 5), 5)),
    profile: new T.Vector4(.005 * (axis(nose, 6) * .73 + bridge),
      .003 * axis(Math.floor(nose / 6), 5), asymmetry, .0018 * axis(pick(11, 9), 9)),
    brow: new T.Vector4(1 + .32 * strength(a.brow_thickness) + .12 * axis(pick(12, 5), 5),
      /arch|angled/.test(brow) ? .0027 : /straight/.test(brow) ? -.001 : .0013 * axis(pick(13, 7), 7),
      a.skin_texture === "rough" ? 1.32 : a.skin_texture === "smooth" ? .72 : 1 + .19 * axis(skin, 6),
      .55 + .45 * strength(a.wrinkles)),
    jawWidth: axis(jaw, 5), cheek: axis(head, 8), lips: axis(Math.floor(mouth / 5), 5),
    build: .63 * axis(frame, 5), power: .55 * axis(Math.floor(frame / 5), 3),
    warmth: axis(Math.floor(skin / 6), 6), shade: axis(skin, 6),
  };
}

// Keep the eye, its lids and lashes in one deformation field. Likewise the
// mouth, teeth and facial hair travel together. Fade out before the scalp
// and the base of the neck so the skull pivot and hairline stay attached.
export const portraitUniforms = `
  uniform vec4 planes, spacing, profileShape, browShape, faceShape;
`;

export const sculpt = `
  vec3 sculptHead(vec3 p, float kind) {
    if(p.y<.54||p.y>.795||p.z<.01||abs(p.x)>.107||(kind>.5&&kind<4.5)||(kind>9.5&&kind<17.5))return vec3(0.);
    float ax=abs(p.x), s=sign(p.x);
    float head=smoothstep(.54,.584,p.y)*(1.-smoothstep(.707,.79,p.y))*smoothstep(.01,.085,p.z);
    float face=smoothstep(.069,.124,p.z);
    float eyes=1.-smoothstep(.012,.037,abs(p.y-.6834));
    float socket=eyes*smoothstep(.002,.014,ax)*(1.-smoothstep(.049,.066,ax))*face;
    float cheek=(1.-smoothstep(.0,.033,abs(p.y-.653)))*smoothstep(.013,.038,ax);
    float jaw=1.-smoothstep(.591,.658,p.y);
    float lip=(1.-smoothstep(.011,.030,abs(p.y-.612)))*(1.-smoothstep(.019,.046,ax))*face;
    float bridge=(1.-smoothstep(.004,.021,ax))*(1.-smoothstep(.008,.035,abs(p.y-.647)))*face;
    float side=clamp(p.x/.043,-1.,1.);
    vec3 d=vec3(p.x*planes.x,0.,0.);
    d.x+=planes.z*jaw*s*smoothstep(.018,.052,ax)+s*spacing.x*socket+spacing.z*p.x*lip;
    d.x+=profileShape.z*(.0017*bridge-.0012*jaw);
    d.y=faceShape.y*socket*clamp((ax-.03)*65.,-1.,1.)+faceShape.z*jaw*face;
    d.y+=profileShape.y*bridge+lip*spacing.w*smoothstep(.006,.026,ax);
    d.y+=profileShape.z*side*(.0018*eyes-.0021*lip)+profileShape.w*eyes;
    d.z=planes.y*cheek+planes.w*jaw*face+profileShape.x*bridge+spacing.y*socket;
    if(kind==6.){
      float arch=1.-smoothstep(.001,.019,abs(ax-.038));
      d.y+=browShape.y*arch+(p.y-.694)*(browShape.x-1.);
    }
    return d*head;
  }
`;
