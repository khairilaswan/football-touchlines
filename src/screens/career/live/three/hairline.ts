import * as T from "three";
import type { MatchLook } from "../../../../types";
import type { Clip } from "./hairStyles";

// Where hair grows on the scalp, and where the clippers took it off. The fur,
// the locks and the skin under them all ask here, so that their edges agree.

const { clamp, smoothstep, lerp } = T.MathUtils;

/** What the shader has to know about one person's hairline and clip. */
export interface Edges {
  /** How far the hairline went back, how deep its peak and its temples are, and the bald spot on the crown. */
  line: T.Vector4;
  /** Heights between which the sides fade, lines shaved into the side, and where a parting was shaved. */
  fade: T.Vector4;
  /** Half the width of the strip that is left, 1 for a bare top, and how far down the sideburns go. */
  left: T.Vector3;
}
const PEAK: Record<string, [peak: number, temples: number]> = {
  widows_peak: [0.011, 0.009],
  m_shaped: [0.003, 0.016],
  rounded: [0, -0.007],
  straight: [-0.001, -0.009],
  receding: [0.002, 0.012],
};
const SIDEBURNS: Record<string, number> = { none: 0.694, short: 0.681, medium: 0.669, long: 0.652, mutton: 0.645 };
// A new Vector4 has a 1 at its end, which would be a bald crown.
export const noEdges = (): Edges => ({ line: new T.Vector4(0, 0, 0, 0), fade: new T.Vector4(0, 0.001, 0, 0), left: new T.Vector3(0, 0, SIDEBURNS.medium) });
export function edges(look: Partial<MatchLook>, recess: number, clip?: Clip): Edges {
  const [peak, temples] = PEAK[look.hairline ?? ""] ?? [0, 0],
    parted = look.parting === "right" ? -1 : 1;
  return {
    line: new T.Vector4(0.011 * recess, peak, temples, 0.052 * clamp(((look.baldness ?? 0) - 45) / 40, 0, 1)),
    fade: new T.Vector4(clip?.fade?.[0] ?? 0, clip?.fade?.[1] ?? 0.001, clip?.lines ?? 0, clip?.hard ? 0.038 * parted : 0),
    left: new T.Vector3(clip?.strip ?? 0, Number(!!clip?.bare), Math.min(SIDEBURNS[look.sideburns ?? ""] ?? SIDEBURNS.medium, /^(beard|stubble|chin_strap|mutton_chops)$/.test(look.facial_hair ?? "") ? 0.66 : 1)),
  };
}

const CROWN = new T.Vector3(0, 0.784, 0);

/** 0 on bare skin and 1 well inside the hairline. */
export function rooted(p: T.Vector3, { line, left }: Edges) {
  const side = Math.abs(p.x),
    out = smoothstep(side, 0.022, 0.064),
    brow = 0.737 + line.x + (0.012 + line.z) * out - line.y * Math.exp((-side * side) / 0.00012),
    temple = 0.086 + 0.034 * smoothstep(p.y, 0.695, 0.745) - 1.2 * line.x - 0.8 * line.z,
    low = lerp(0.638 + 0.016 * smoothstep(p.z, -0.02, 0.03), left.z, smoothstep(p.z, 0.04, 0.05)),
    ear = Math.hypot((p.z - 0.045) / 0.027, (p.y - 0.668) / 0.04);
  const behind = (1 - smoothstep(p.z, temple - 0.012, temple + 0.002)) * smoothstep(p.y, low - 0.004, low + 0.008);
  let deep = Math.max(smoothstep(p.y, brow - 0.004, brow + 0.018), behind) * lerp(1, smoothstep(ear, 0.85, 1.25), smoothstep(side, 0.068, 0.0735));
  if (line.w > 0.001) deep *= smoothstep(p.distanceTo(CROWN), line.w * 0.7, line.w * 1.25);
  if (left.x) deep *= 1 - smoothstep(side, left.x - 0.002, left.x + 0.002);
  if (left.y) deep *= 1 - smoothstep(p.y + 0.02 * smoothstep(p.z, 0, 0.1), 0.698, 0.735);
  return deep;
}

/** The same for the shaders. `hairShaved` is for what is too fine for the corners of the mesh. */
export const hairline = /* glsl */ `
  uniform vec4 hairEdge, hairFade; uniform vec3 hairLeft;
  // lift: how much higher it starts under a modelled cap of hair.
  float hairCover(vec3 b, float lift){
    float side=abs(b.x),back=hairEdge.x+lift;
    float brow=.737+back+(.012+hairEdge.z)*smoothstep(.022,.064,side)-hairEdge.y*exp(-side*side/.00012);
    float temple=.086+.034*smoothstep(.695,.745,b.y)-1.2*back-.8*hairEdge.z;
    float low=mix(.638+.016*smoothstep(-.02,.03,b.z),hairLeft.z,smoothstep(.04,.05,b.z));
    float behind=(1.-smoothstep(temple-.012,temple+.002,b.z))*smoothstep(low-.004,low+.008,b.y);
    float ear=length(vec2((b.z-.045)/.027,(b.y-.668)/.040));
    float kept=max(smoothstep(brow-.004,brow+.018,b.y),behind)*mix(1.,smoothstep(.85,1.25,ear),smoothstep(.068,.0735,side));
    if(hairEdge.w>.001)kept*=smoothstep(hairEdge.w*.7,hairEdge.w*1.25,distance(b,vec3(0.,${CROWN.y},0.)));
    if(hairLeft.x>0.)kept*=1.-smoothstep(hairLeft.x-.002,hairLeft.x+.002,side);
    if(hairLeft.y>0.)kept*=1.-smoothstep(.698,.735,b.y+.02*smoothstep(0.,.1,b.z));
    return kept;
  }
  // How long the sides are, from nothing to all of it. The line dips behind the ears.
  float hairFaded(vec3 b){
    return smoothstep(hairFade.x,hairFade.y,b.y+.03*smoothstep(.03,-.035,b.z)-.006*smoothstep(.05,.12,b.z));
  }
  float hairShaved(vec3 b){
    float bare=0.;
    if(hairFade.z>0.&&b.x>.03){
      float d=b.y-.717-.22*(b.z-.03);
      bare=(1.-smoothstep(.0009,.0017,abs(d)))*smoothstep(-.02,-.016,b.z)*(1.-smoothstep(.092,.096,b.z));
      if(hairFade.z>1.)bare=max(bare,(1.-smoothstep(.0009,.0017,abs(d-.0075)))*smoothstep(-.005,-.001,b.z)*(1.-smoothstep(.088,.092,b.z)));
    }
    if(hairFade.w!=0.)bare=max(bare,(1.-smoothstep(.0011,.0019,abs(b.x-hairFade.w-.09*hairFade.w*(.12-b.z))))*smoothstep(.025,.03,b.z)*step(.72,b.y));
    return bare;
  }
`;
