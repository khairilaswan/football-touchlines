import * as T from "three";
import { roundJoints } from "../../screens/career/live/three/skinning";
import type { Lifted } from "../../screens/career/live/three/raise";
import type { Garment } from "./wardrobe";

// What the clothes of wardrobe.ts are made of. The folds are in the mesh. The
// weave, the seams, the buttons and the colours are drawn here, by how the
// cloth was cut: metres round the body and up it, and metres to the next hem.

export const weaves = { cotton: 0, knit: 1, jersey: 2, wool: 3, denim: 4, chino: 5 } as const;
export const patterns = { plain: 0, stripes: 1, check: 2, marl: 3, hoops: 4 } as const;
export type Weave = keyof typeof weaves;
export type Pattern = keyof typeof patterns;

export interface Cloth {
  weave: Weave;
  colour: string;
  /** The second colour of a pattern, and of the collar of a club top. */
  second?: string;
  pattern?: Pattern;
  /** The shirt under a jacket. */
  under?: string;
  /** The tie that goes with it. */
  tie?: string;
  /** Crest on the left and maker on the right of the chest: see `badges`. */
  badges?: T.Texture;
  /** For somebody who stands in an apron: the shirt ends at the waist, and the folds that sitting makes in the lap are left out. */
  tucked?: boolean;
}

/** What an apron hides of a shirt and of trousers, in metres of the cut. */
const TUCK = { shirt: "torso&&at.y<.07", trousers: "leg&&at.y>-.36" };
/** Where the picture of `badges` lies on the chest, in metres of the cut: middle and size. */
export const BADGES = { y: 0.325, width: 0.24, height: 0.08 };

const kinds: Record<Garment, number> = { shirt: 0, jumper: 1, zip: 2, hoodie: 3, jacket: 4, trousers: 5 };

const blank = new T.DataTexture(new Uint8Array(4), 1, 1);
blank.needsUpdate = true;
blank.userData.shared = true;

/** What a raised arm does to a garment, and how far each arm is up: see raise.ts. */
export interface Lift extends Lifted {
  table: T.Texture;
}
function lifted(shader: T.WebGLProgramParametersWithUniforms, { table, raised, rolled }: Lift) {
  Object.assign(shader.uniforms, { raiseTable: { value: table }, raised: { value: raised }, rolled: { value: rolled } });
  shader.vertexShader = "#define RAISE\nattribute float face;\n" + roundJoints(shader.vertexShader);
}

/** The shadow of a garment bends the way the garment does. */
export function clothShadow(lift: Lift) {
  const material = new T.MeshDepthMaterial({ depthPacking: T.RGBADepthPacking });
  material.onBeforeCompile = (shader) => lifted(shader, lift);
  material.customProgramCacheKey = () => "press-cloth-shadow";
  return material;
}

export function clothMaterial(kind: Garment, { weave, colour, second = colour, pattern = "plain", under = "#f2f2ee", tie, badges, tucked }: Cloth, lift?: Lift) {
  const own = {
    clothColour: { value: new T.Color(colour) },
    clothSecond: { value: new T.Color(second) },
    clothUnder: { value: new T.Color(under) },
    /** The last is 1 when there is one. */
    clothTie: { value: new T.Vector4(...new T.Color(tie ?? "#000").toArray(), Number(!!tie)) },
    /** Garment, weave, pattern, badges */
    clothKind: { value: new T.Vector4(kinds[kind], weaves[weave], patterns[pattern], Number(!!badges)) },
    clothBadges: { value: badges ?? blank },
  };
  const material = new T.MeshStandardMaterial({ roughness: 0.9, metalness: 0, side: T.DoubleSide });
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, own);
    const shared = "varying vec2 vCut; varying vec4 vDetail; varying vec2 vHang;\n";
    shader.vertexShader =
      shared +
      "attribute vec4 detail;\n" +
      shader.vertexShader.replace("#include <begin_vertex>", `#include <begin_vertex>
      vCut=uv;vHang=position.xy;vDetail=vec4(detail.x*255.,detail.y*.08,detail.z,detail.w*255.);
      #if defined(RAISE)&&defined(USE_SKINNING)
      // The light was painted on with the arms down.
      vDetail.z=clamp(vDetail.z+raiseLight,0.,1.);
      #endif`);
    shader.fragmentShader =
      shared +
      /* glsl */ `
      uniform vec3 clothColour, clothSecond, clothUnder;
      uniform vec4 clothKind, clothTie;
      uniform sampler2D clothBadges;
      float clothHeight=0., clothRough=.9, clothFuzz=0., clothShade=1.;
      float speck(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
      float cloud(vec2 p){
        vec2 i=floor(p),f=fract(p);
        f=f*f*(3.-2.*f);
        return mix(mix(speck(i),speck(i+vec2(1.,0.)),f.x),mix(speck(i+vec2(0.,1.)),speck(i+vec2(1.,1.)),f.x),f.y);
      }
      // A line of half the width r around d=0 that fades out before it gets thinner than a pixel.
      float line(float d, float r, float px){
        float aa=max(.0002,px*.7);
        return (1.-smoothstep(r-aa,r+aa,abs(d)))*min(1.,2.*r/max(px,1e-5));
      }
      // Stitches, 3 mm long
      float seam(float d, float along, float px){
        return line(d,.0005,px)*mix(step(.3,fract(along/.0032)),.7,smoothstep(.0006,.0018,px));
      }
      ` +
      shader.fragmentShader
        .replace(
          "#include <color_fragment>",
          /* glsl */ `
      #include <color_fragment>
      {
        int kind=int(clothKind.x+.5), weave=int(clothKind.y+.5), pattern=int(clothKind.z+.5);
        float zone=floor(vDetail.x+.5), part=floor(vDetail.w+.5), hem=vDetail.y;
        vec2 at=vCut;
        float px=max(length(fwidth(at)),1e-5), fine=1.-smoothstep(.0004,.0011,px);
        // A whole turn round the back is no slope.
        if(px>.05)px=.004;
        vec3 c=clothColour;
        float ribs=0.;
        bool torso=part<.5, sleeve=part>.5&&part<1.5, leg=part>1.5;
        ${tucked ? `if(kind==5?${TUCK.trousers}:${TUCK.shirt})discard;` : ""}
        bool inner=zone==2.;
        if(inner){c=clothUnder;weave=0;}
        else if(zone==3.)c=mix(clothSecond,vec3(.72),.75);

        // The colours of the yarn
        if(!inner&&pattern==1){
          float s=abs(fract(at.x/.0125)-.5)*.0125;
          c=mix(c,clothSecond,mix(1.-smoothstep(.0012,.0012+px,s),.2,smoothstep(.004,.011,px)));
        }else if(!inner&&pattern==2){
          vec2 s=abs(fract(at/vec2(.034,.034))-.5)*.034;
          vec2 on=mix(1.-smoothstep(vec2(.0045),vec2(.0045+px),s),vec2(.26),smoothstep(.01,.03,px));
          c=mix(c,clothSecond,.62*on.x);
          c=mix(c,clothSecond,.62*on.y);
        }else if(pattern==3){
          float m=mix(cloud(at*vec2(900.,260.)),.5,smoothstep(.0006,.003,px));
          c=mix(c,clothSecond,.25+.5*m);
        }else if(pattern==4&&torso&&zone<.5){
          c=mix(c,clothSecond,line(at.y-.27,.028,px));
          c=mix(c,clothSecond,line(at.y-.20,.006,px));
        }

        // How it is woven
        float h=0.;
        if(weave==1){
          vec2 st=at/vec2(.0042,.0030);
          float row=floor(st.y);
          float v=abs(fract(st.x)-.5);
          h=.00042*(1.-abs(fract(st.y+v*1.1)-.5)*1.2)*(1.-.9*smoothstep(.3,.5,v));
          clothRough=.96;clothFuzz=.55;
          c*=1.-.20*smoothstep(.30,.5,v)*fine;
        }else if(weave==2){
          h=.00009*sin(at.x*2600.)*sin(at.y*2100.);
          clothRough=.88;clothFuzz=.28;
        }else if(weave==3){
          h=.00011*sin((at.x+at.y)*2700.);
          c*=.95+.10*mix(cloud(at*vec2(700.,2100.)),.5,smoothstep(.0008,.003,px));
          clothRough=.93;clothFuzz=.34;
        }else if(weave==4){
          float twill=sin((at.x*1.+at.y*1.7)*2600.);
          h=.00012*twill;
          float worn=.5*cloud(at*vec2(260.,30.))+.5*cloud(at*vec2(70.,55.)+7.);
          // White threads show where it rubs: along the front of the thighs and on the knees.
          float rub=leg?smoothstep(.10,.0,abs(at.x))*smoothstep(.02,.18,at.y)*(1.-.45*smoothstep(.5,.75,at.y)):0.;
          c=mix(c,c*1.9+.045,clamp(.30*rub+.34*(worn-.5),0.,1.));
          c*=1.+.10*twill*fine;
          clothRough=.92;clothFuzz=.12;
        }else if(weave==5){
          h=.00008*sin((at.x+at.y*1.6)*2400.);
          c*=.97+.06*cloud(at*vec2(45.,60.));
          clothRough=.9;clothFuzz=.14;
        }else{
          h=.00005*(sin(at.x*3600.)+sin(at.y*3600.));
          clothRough=.78;clothFuzz=.06;
        }
        h*=fine;

        // Knitted bands at the hem, the cuffs and the neck
        if((kind==1||kind==2||kind==3)&&zone<1.5){
          float band=zone==1.?1.:1.-smoothstep(.049,.051,hem);
          if(kind==2&&zone==1.)band=0.;
          ribs=band;
          float rib=sin(at.x*(kind==1?1500.:1750.));
          float seen=1.-smoothstep(.0006,.0016,px);
          h=mix(h,.00036*rib*seen,ribs);
          c*=1.-ribs*(.10-.10*rib*seen);
          if(zone<.5)h-=.0008*line(hem-.0505,.0012,px);
        }
        if(kind==0||(inner&&kind==4)){
          // A band down the front with its seams and buttons
          if(torso&&(zone<.5||inner)){
            float d=abs(at.x);
            h+=.0007*(1.-smoothstep(.0165,.0178,d));
            c*=1.-.35*line(d-.0172,.0006,px)-.16*seam(d-.0128,at.y,px);
            vec2 b=vec2(at.x,mod(at.y+.012,.088)-.044);
            float r=length(b), button=1.-smoothstep(.0054,.0054+px,r);
            float holes=1.-smoothstep(.0008,.0008+px,length(abs(b)-.0015));
            button*=step(at.y,.47);
            c=mix(c,mix(vec3(.93,.92,.88),clothColour,.12)*(1.-.5*holes)*(1.-.25*smoothstep(.0035,.0054,r)),button);
            h+=.0013*button*(1.-.5*smoothstep(.0,.0035,r)*(1.-smoothstep(.0035,.0045,r)));
            clothRough=mix(clothRough,.35,button);
            // The pocket on his heart
            if(kind==0){
              vec2 p=vec2(abs(at.x-.082)-.05,at.y-.325);
              float edge=max(p.x,max(p.y,-p.y-.115));
              c*=1.-.28*line(edge,.0007,px)-.10*seam(edge+.004,at.x+at.y,px);
              h+=.0004*(1.-smoothstep(-.0012,.0,edge));
            }
          }
          if(zone<.5){
            c*=1.-.18*line(hem-.006,.0005,px);
            if(sleeve){c*=1.-.3*line(hem-.060,.0007,px);h+=.0005*(1.-smoothstep(.0585,.060,hem));}
          }
        }
        if(clothTie.w>.5&&torso&&(inner||(kind==0&&zone<.5))){
          // The blade grows wider on its way down from the knot, which is a mesh of its own (person.ts).
          float top=.495-vHang.y;
          float half_=mix(.0115,.040,smoothstep(.030,.42,top));
          // By where it hangs, because the collar was cut across the middle
          float d=abs(vHang.x), on=(1.-smoothstep(half_-px,half_,d))*step(.022,top)*step(abs(at.x),.06);
          vec3 silk=clothTie.rgb*(.93+.14*step(.5,fract((at.x+at.y)*90.)));
          silk*=1.-.25*smoothstep(half_-.006,half_,d);
          c=mix(c,silk,on);
          h=mix(h,.0022*(1.-smoothstep(half_-.004,half_,d)),on);
          clothRough=mix(clothRough,.5,on);
        }
        if(kind==2&&torso){
          // The zip and its two lips, closed from here down
          float d=abs(at.x), down=smoothstep(.335,.337,at.y);
          if(zone<.5){
            h+=.0010*line(d-.0075,.0035,px)*down;
            float teeth=.5+.5*sign(sin(at.y*2100.))*(1.-smoothstep(.0008,.002,px));
            c=mix(c,mix(vec3(.05),vec3(.62),.35+.5*teeth),line(d,.0022,px)*down);
            c*=1.-.2*seam(d-.014,at.y,px)*down;
          }
        }
        if(kind==3){
          if(torso&&zone<.5){
            // The pouch
            float wide=mix(.135,.085,smoothstep(.06,.17,at.y)), edge=max(abs(at.x)-wide,max(at.y-.17,.035-at.y));
            c*=1.-.30*line(edge,.0009,px)-.12*seam(edge+.005,at.x+at.y,px);
            h+=.0011*(1.-smoothstep(-.002,.0,edge));
          }
        }
        if(kind==4&&zone<.5){
          if(torso){
            float d=abs(at.x-.012);
            // One side over the other, and two buttons
            c*=1.-.45*line(at.x+.004,.0008,px)*step(at.y,.16);
            for(int i=0;i<2;i++){
              float r=length(vec2(at.x-.012,at.y-.125+.105*float(i)));
              float button=1.-smoothstep(.0098,.0098+px,r);
              c=mix(c,vec3(.035,.034,.036)*(1.+.8*smoothstep(.006,.0098,r)),button);
              clothRough=mix(clothRough,.32,button);
              h+=.002*button;
            }
            // Flaps of the pockets, and the slit on the chest
            vec2 f=vec2(abs(abs(at.x)-.128)-.066,abs(at.y-.035)-.021);
            float flap=max(f.x,f.y);
            h+=.0012*(1.-smoothstep(-.0015,.0,flap));
            c*=1.-.38*line(flap,.0009,px);
            vec2 s=vec2(abs(at.x-.095)-.048,abs(at.y-.335-.10*(at.x-.095))-.010);
            c*=1.-.35*line(max(s.x,s.y),.0008,px);
            // The seam down the back
            c*=1.-.22*line(abs(at.x)-.5184,.0008,px);
          }else if(sleeve){
            // Small buttons at the back of the cuff
            vec2 b=vec2(abs(at.x)-.125,mod(hem,.016)-.008);
            float button=(1.-smoothstep(.0052,.0052+px,length(b)))*step(.014,hem)*step(hem,.064);
            c=mix(c,vec3(.035),button);
          }
          c*=1.-.14*line(hem-.004,.0004,px);
        }
        if(kind==5){
          if(leg){
            float side=abs(abs(at.x)-.1335);
            bool jeans=weave==4;
            c*=1.-.30*line(side,.0009,px);
            vec3 thread=jeans?vec3(.46,.25,.09):c*.72;
            c=mix(c,thread,seam(side-.0045,at.y,px)*(jeans?.9:.5));
            c=mix(c,thread,seam(hem-.018,at.x,px)*(jeans?.9:.4));
            if(!jeans)h+=.0007*line(at.x,.0016,px); // the crease
            // The edge of the pocket
            vec2 k=vec2(abs(at.x)-.125,at.y-.045);
            c*=1.-.3*line(length(k)-.07,.0009,px)*step(at.y,.115)*step(abs(at.x),.125);
          }
        }
        if(clothKind.w>.5&&torso&&zone<.5){
          vec2 b=vec2(at.x/${BADGES.width.toFixed(3)},(at.y-${BADGES.y.toFixed(3)})/${BADGES.height.toFixed(3)})+.5;
          if(all(lessThan(abs(b-.5),vec2(.499)))){
            vec4 badge=textureLod(clothBadges,b,clamp(log2(px*${(512 / 0.24).toFixed(1)}),0.,6.));
            c=mix(c,badge.rgb,badge.a);
            h+=.0006*badge.a;
            clothRough=mix(clothRough,.7,badge.a);
          }
        }
        if(zone==4.)c*=.55;
        // Where two cloths meet, little light gets in.
        clothShade=mix(.16,1.,smoothstep(.02,.72,vDetail.z));
        if(zone==4.)clothShade=max(clothShade,.3);${tucked ? "\n        clothShade=max(clothShade,.6);" : ""}
        diffuseColor.rgb=min(c,vec3(.9));
        clothHeight=h;
      }`,
        )
        .replace("#include <roughnessmap_fragment>", "float roughnessFactor=clothRough;")
        .replace(
          "#include <normal_fragment_maps>",
          /* glsl */ `
      {
        vec3 dpx=dFdx(-vViewPosition), dpy=dFdy(-vViewPosition);
        vec3 r1=cross(dpy,normal), r2=cross(normal,dpx);
        float det=dot(dpx,r1);
        vec3 grad=sign(det)*(dFdx(clothHeight)*r1+dFdy(clothHeight)*r2);
        normal=normalize(max(abs(det),1.1*length(grad))*normal-grad);
      }`,
        )
        .replace(
          "#include <aomap_fragment>",
          /* glsl */ `
      {
        float away=pow(1.-clamp(dot(geometryNormal,geometryViewDir),0.,1.),3.);
        // Loose fibres catch the light at the edge.
        reflectedLight.indirectDiffuse*=1.+clothFuzz*away*1.6;
        reflectedLight.indirectDiffuse*=clothShade;
        // No lamp shines to the bottom of a narrow fold.
        reflectedLight.directDiffuse*=mix(.35,1.,smoothstep(.16,.62,clothShade));
        reflectedLight.indirectSpecular*=clothShade*clothShade*(1.-.6*clothFuzz);
      }`,
        );
    if (lift) lifted(shader, lift);
  };
  material.customProgramCacheKey = () => (lift ? "press-cloth-lift" : "press-cloth") + (tucked ? "-tucked" : "");
  return material;
}
