import * as T from "three";
import type { Identity } from "./identity";

const styles: Record<string, number> = { stubble: 1, beard: 2, goatee: 3, moustache: 4, chin_strap: 5 };

/** Measured in metres. Nine lengths, three cheek lines and two directions of
 * growth vary within the saved style. A clean shave always takes precedence. */
export function facialHair(p: Identity) {
  const { a, head } = p;
  const kind = styles[a.facial_hair ?? ""] ?? (a.moustache && a.moustache !== "none" ? 4 : 0);
  const length = kind === 0 ? 0 : kind === 1 ? .0012 : kind === 4 ? .0032 :
    a.beard_length === "long" ? .017 : a.beard_length === "medium" ? .009 : .005;
  return new T.Vector4(kind, length * (.78 + .055 * (head.beard % 9)),
    .005 * ((Math.floor(head.beard / 9) % 3) - 1), head.beard < 27 ? -1 : 1);
}

export const beardMask = `
  uniform vec4 grooming;
  float growth(vec3 b, float region){
    if(grooming.x<.5||b.y<.553||b.y>.67||b.z<.051)return 0.;
    float x=abs(b.x), y=b.y-.612;
    float lips=1.-smoothstep(.009,.016,length(vec2(b.x*.49,y)));
    float chin=1.-smoothstep(.019,.035,x);
    float philtrum=.0022*(1.-smoothstep(.001,.009,x));
    float arc=y+.17*x-philtrum;
    float upper=smoothstep(.009,.017,arc)*(1.-smoothstep(.017,.024,arc))*
      (1.-smoothstep(.013,.032,x))*smoothstep(.142,.154,b.z)*(1.-smoothstep(.163,.167,b.z));
    float cheek=smoothstep(.01,.054,x);
    float line=.004+cheek*(.020+grooming.z);
    float jaw=(1.-smoothstep(line-.015,line+.005,y))*smoothstep(-.056,-.039,y+.11*x);
    jaw*=smoothstep(.060,.092,b.z)*(1.-smoothstep(.064,.080,x))*smoothstep(.555,.567,b.y);
    jaw*=region*(1.-lips);
    float shape=max(jaw,upper);
    if(grooming.x==3.)shape=max(chin*jaw,upper);
    if(grooming.x==4.)shape=upper;
    if(grooming.x==5.)shape=jaw*(1.-smoothstep(-.031,-.017,y-.35*x));
    return clamp(shape*faceShape.x,0.,1.);
  }
`;

export const beardLift = `
  if((part==0.||part==18.)&&position.y>.55&&position.y<.68){
    float coverage=growth(position,detail.z);
    float upper=smoothstep(.61,.621,position.y);
    float chin=1.-smoothstep(.577,.638,position.y);
    float depth=grooming.y*mix(.36+chin*.45,.19,upper)*coverage;
    transformed+=normal*depth*.75;
    transformed.y-=depth*(.24+.53*chin);
    if(part==18.){
      vec3 tangent=normalize(cross(normal,vec3(.0001,1.,0.)));
      float height=min(.0036,.37*grooming.y)*coverage*(.68+.63*uv.y);
      float side=uv.x==0.?-1.:uv.x==1.?1.:0.;
      vec2 jitter=fract(uv.y*vec2(41.37,73.29))-.5;
      vec3 grow=vec3((uv.y-.5)*.86+.72*upper*sign(position.x),-.86,.04);
      transformed+=tangent*side*min(.00031,height*.18);
      transformed+=min(height,.0019)*(tangent*jitter.x+cross(normal,tangent)*jitter.y);
      if(uv.x==2.)transformed+=height*(normal*.39+grow);
    }
  }
`;

// A stable field of fine, tapered, slightly disordered hairs. Anchor the
// pattern to the undeformed face so it follows the jaw through expressions.
export const whiskers = `
  vec3 whiskersAt(vec3 b, float texel, vec3 colour){
    float upper=smoothstep(.608,.622,b.y);
    float direction=sign(b.x)*mix(-.31,.82,upper)+.12*grooming.w;
    vec2 uv=vec2(atan(b.x,b.z-.062)*.092+direction*(b.y-.612),b.y);
    uv.x+=.0008*sin(116.*b.y+34.*b.x)+.0009*mottle(b*529.);
    uv.y+=.003*sin(233.*uv.x);
    vec2 cell=uv/vec2(.00117,.0042);
    float seed=grain(floor(cell));
    vec2 f=fract(cell)-.5;
    float w=abs(f.x+.52*(seed-.5)*f.y+.20*(seed-.5));
    float strand=(1.-smoothstep(.063,.20,w))*(1.-smoothstep(.23,.5,abs(f.y)));
    float near=1.-smoothstep(.0005,.0025,texel);
    float grainValue=.78+.38*mottle(b*vec3(300.,137.,240.));
    return (colour+.004)*grainValue*mix(1.,.71+.53*seed+strand*(seed-.5)*1.36,near);
  }
`;
