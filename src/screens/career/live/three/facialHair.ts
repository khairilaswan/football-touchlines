import * as T from "three";
import type { Identity } from "./identity";

/** Where it grows: cheeks and jaw, along the jaw only, the chin, beside the mouth, below the lip, and the sides without the chin. */
type Parts = Partial<Record<"full" | "strap" | "chin" | "bars" | "soul" | "chops", number>>;
const styles: Record<string, Parts & { kind: number; lip?: string }> = {
  stubble: { kind: 1, full: 1, soul: 1, lip: "chevron" },
  beard: { kind: 2, full: 1, soul: 1, lip: "chevron" },
  goatee: { kind: 3, chin: 1, soul: 1, lip: "chevron" },
  moustache: { kind: 4, lip: "chevron" },
  chin_strap: { kind: 5, strap: 1 },
  soul_patch: { kind: 3, soul: 1 },
  van_dyke: { kind: 3, chin: 0.72, soul: 1, lip: "handlebar" },
  circle_beard: { kind: 3, chin: 1, bars: 1, soul: 1, lip: "chevron" },
  anchor: { kind: 3, chin: 1.45, soul: 1, lip: "pencil" },
  balbo: { kind: 3, chin: 1.9, soul: 1, lip: "chevron" },
  mutton_chops: { kind: 2, chops: 1 },
};
const moustaches: Record<string, number> = { none: 0, chevron: 1, pencil: 2, handlebar: 3, walrus: 4, horseshoe: 5 };

/** Measured in metres. Nine lengths, three cheek lines and two directions of
 * growth vary within the saved style. A clean shave always takes precedence. */
export function facialHair(p: Identity) {
  const { a, head } = p;
  const chosen = a.facial_hair === "clean_shaven" ? undefined : a.moustache && a.moustache !== "none" ? a.moustache : undefined;
  const style = styles[a.facial_hair ?? ""] ?? (chosen ? styles.moustache : { kind: 0 });
  const { kind, full = 0, strap = 0, chin = 0, bars = 0, soul = 0, chops = 0 } = style;
  const lip = kind ? (moustaches[(style.lip && chosen) || style.lip || "none"] ?? 1) : 0;
  const length = kind === 0 ? 0 : kind === 1 ? .0012 : kind === 4 ? (lip === 4 ? .0062 : lip === 2 ? .002 : .0032) :
    a.beard_length === "very_long" ? .046 : a.beard_length === "long" ? .027 : a.beard_length === "medium" ? .009 : .005;
  return {
    grooming: new T.Vector4(kind, length * (.78 + .055 * (head.beard % 9)),
      .005 * ((Math.floor(head.beard / 9) % 3) - 1), head.beard < 27 ? -1 : 1),
    parts: new T.Vector4(full, strap, chin, Math.max(bars, lip === 5 ? 1.6 : 0)),
    /** The last is how thick it grows. */
    lip: new T.Vector4(lip, soul, chops, .55 + .009 * (a.beard_density ?? 50)),
  };
}

export const beardMask = `
  uniform vec4 grooming, groomingParts, groomingLip;
  float growth(vec3 b, float region){
    if(grooming.x<.5||b.y<.553||b.y>.68||b.z<.050)return 0.;
    float x=abs(b.x), y=b.y-.612;
    float lips=1.-smoothstep(.0085,.0128,length(vec2(b.x*.43,y*(y<0.?.92:.8))));
    // Over the lip
    float kind=groomingLip.x;
    float philtrum=.0022*(1.-smoothstep(.001,.009,x)), end=max(0.,x-.017);
    float arc=y+.17*x-philtrum;
    vec4 band=vec4(.0075,.013,.0172,.0235);
    vec2 ends=vec2(.019,.033);
    if(kind==2.){band=vec4(.0075,.010,.0118,.0145);ends=vec2(.024,.031);}
    if(kind==3.){arc-=27.*end*end;band=vec4(.008,.0135,.0165,.0235);band=mix(band,vec4(.0115,.0145,.0155,.0185),smoothstep(.015,.035,x));ends=vec2(.038,.044);}
    if(kind==4.){arc+=14.*end*end;band=vec4(.000,.006,.019,.027);ends=vec2(.030,.040);}
    if(kind==5.)ends=vec2(.026,.036);
    float upper=kind<.5?0.:smoothstep(band.x,band.y,arc)*(1.-smoothstep(band.z,band.w,arc))*
      (1.-smoothstep(ends.x,ends.y,x))*(1.-smoothstep(.163,.167,b.z-.012*(1.-smoothstep(.019,.025,y))))*step(.1,b.z);
    // Cheeks and jaw, and up to the sideburns in front of the ear
    float side=1.-smoothstep(.080,.112,b.z);
    float cheek=smoothstep(.01,.054,x);
    float line=.004+cheek*(.020+grooming.z)+.044*(1.-smoothstep(.064,.090,b.z));
    float jaw=(1.-smoothstep(line-.015,line+.005,y))*smoothstep(-.056,-.039,y+.11*x);
    jaw*=smoothstep(.052,.060,b.z)*(1.-smoothstep(.077,.084,x))*smoothstep(.555,.567,b.y);
    jaw*=max(region,side)*(1.-lips);
    float chin=groomingParts.z;
    float shape=jaw*groomingParts.x;
    shape=max(shape,jaw*groomingParts.y*(1.-smoothstep(-.031,-.017,y-.35*x-.08*(1.-smoothstep(.060,.082,b.z)))));
    if(chin>0.)shape=max(shape,jaw*(1.-smoothstep(.019*chin,.019*chin+.014,x))*(1.-smoothstep(-.022,-.012,y-max(0.,chin-1.)*.3*x)));
    if(groomingParts.w>0.){
      // Round the corners of the mouth, and for a horseshoe straight on down
      float ring=groomingParts.w>1.5&&y<-.006?x:length(vec2(x,y+.006));
      shape=max(shape,max(region,.7)*smoothstep(.0225,.0265,ring)*(1.-smoothstep(.0325,.0385,ring))*(1.-smoothstep(.010,.016,y))*smoothstep(-.048,-.036,y));
    }
    shape=max(shape,groomingLip.y*jaw*(1.-smoothstep(.0045,.0085,x))*smoothstep(-.036,-.029,y));
    shape=max(shape,groomingLip.z*jaw*smoothstep(.026,.040,x));
    return clamp(max(shape,upper)*faceShape.x,0.,1.);
  }
`;

export const beardLift = `
  if((part==0.||part==18.)&&position.y>.55&&position.y<.685){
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
