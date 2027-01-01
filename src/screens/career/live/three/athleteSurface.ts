import * as T from "three";
import { roundJoints, shadowMaterial } from "./skinning";
import { dressVertex, kitParameters, tailoring, wrinkles } from "./kitFabric";
import { kitMotion } from "./kitMotion";
import { portraitUniforms, sculpt } from "./portrait";
import { blinkAt, eyeSurface, fixate } from "./eyes";
import { beardLift, beardMask, facialHair, whiskers } from "./facialHair";
import { anatomy, bodyLight, deformAthlete } from "./anatomy";
import { turfOcclusion } from "./contactShadows";
import type { MatchPlayer } from "../../../../types";
import type { KitPattern } from "../../../../components/Kit";
import { FACE_ROW, hairCut, type AthleteArt } from "./athleteModel";
import { CHEST, readable, SLEEVE } from "./brand";
import type { Identity } from "./identity";
import type { Budget } from "./quality";
import { headwear, MARKS, markShader, paintMarks, planMarks } from "./skinMarks";
import { armbandColour, type Wear } from "./coldWear";
import { BOOTS, PLAIN, SOCKS, type KitChoice } from "./kitChoices";

/** Everything a player wears, as colours. */
export interface Outfit {
  shirt: string;
  trim: string;
  pattern: KitPattern;
  shorts: string;
  socks: string;
  /** Crest seed, or null for none (officials, older sheets). */
  crest: number | null;
  keeper: boolean;
  official: boolean;
  /** Touchline staff: long sleeves in the shirt colour, trousers in the shorts colour. */
  tracksuit?: boolean;
  /** Crest, kit maker and sponsors, shared by everybody in this kit (see brand.ts). */
  front?: T.Texture;
}

const PATTERNS: KitPattern[] = ["plain", "stripes", "hoops", "halves", "sash", "chevron", "pinstripes", "contrast_sleeves"];
const EYES: Record<string, string> = {
  brown: "#744328",
  dark_brown: "#43291d",
  hazel: "#897343",
  amber: "#b07332",
  green: "#607e55",
  blue: "#537998",
  grey: "#727d84",
};

// Each player's own prints at 640 px a metre: name and number on the back,
// 0.4 m wide and 0.5 m tall from the pelvis, and below them the small number
// on the right leg of the shorts.
const DECAL_W = 256,
  BACK = 320,
  LEG = 64,
  DECAL_H = BACK + LEG;

const chart = (at: number[]) => `vec4(${at.map((v) => v.toFixed(6)).join(",")})`;

// One material per player for the MakeHuman body: the kit, its pattern and
// prints, skin, hair and boots are all chosen per fragment by `part`. Kit
// patterns and prints are laid out in bind space, so they follow the cloth.
// `closeUps`: people on the pitch, whose tattoos and freckles a camera can reach.
export function athleteSurface(art: AthleteArt, budget: Budget, rain: boolean, closeUps = true) {
  const { meta } = art;
  const state = new T.Vector4();
  let grass = 0, lastTime = -1;
  const colours = Array.from({ length: 8 }, () => new T.Color());
  const style = new T.Vector4(); // pattern, gloves, official, rain
  const suit = { value: 0 };
  const sleeves = { value: 0 };
  // How clearly muscles and tendons show under the skin.
  const physique = { value: 1 },
    bodyHair = { value: 0 };
  // How loose the shirt and shorts are, and how deep their creases go.
  const fit = new T.Vector4(0, 0, 1, 1);
  const over = new T.Vector2(); // 1 where the socks cover the knees and -1 where they leave the calves bare, and 1 where a boot's collar covers the socks
  const bootDesign = { value: 0 },
    bootSecond = new T.Color();
  const armband = { value: 0 },
    armbandInk = new T.Color(),
    armbandCloth = new T.Color();
  const look = new T.Vector4(); // hair brightness, beard style, scalp cover, brow brightness
  const features = new T.Vector4(); // beard density, eye tilt, jaw length, hairline
  const planes = new T.Vector4(), spacing = new T.Vector4(), profileShape = new T.Vector4(), browShape = new T.Vector4();
  const skinMean = new T.Vector3();
  const gaze = new T.Vector2();
  const body = anatomy(art.meta.config);
  const faceMix = new Float32Array(meta.faces.names.length); // how much of each expression
  const { grip } = body;
  const grooming = new T.Vector4();
  const iris = new T.Color(),
    brows = new T.Color(),
    hair = new T.Color(),
    beard = new T.Color(),
    tint = new T.Color();
  const decals = document.createElement("canvas");
  decals.width = DECAL_W;
  decals.height = DECAL_H;
  const prints = new T.CanvasTexture(decals);
  prints.colorSpace = T.SRGBColorSpace;
  prints.anisotropy = 4;
  const front: { value: T.Texture } = { value: prints },
    fronted = { value: 0 };
  const skinMap = { value: art.skins[0] };
  // Painted for the first player who has any, then reused by substitutes.
  const marks: { value: T.CanvasTexture | null } = { value: null };
  const marked = { value: 0 };
  const band = new T.Vector2();
  const physical = budget.detail > 0;
  const ajar = { value: 0 }; // lit teeth between resting lips would look like a white line
  const faces = Object.fromEntries(meta.faces.names.map((name, k) => [name, k]));
  /** Mix the expressions. A player's own temper and the moment decide how joy and disappointment look on him. `smile` keeps his mouth shut. */
  const feel = (time: number, offset: number, blink: number, effort: number, fatigue: number, gasp: number, joy: number, upset: number, smile: number) => {
    const { smoothstep } = T.MathUtils;
    const temper = 0.5 + 0.5 * Math.sin(offset * 7.3 + 1);
    const swell = 0.5 + 0.35 * Math.sin(time * 1.9 + offset * 3) + 0.15 * Math.sin(time * 4.3 + offset);
    const calm = Math.max(0, 1 - joy - upset - smile);
    const laugh = joy * smoothstep(joy, 0.45, 0.9);
    const roar = laugh * smoothstep(temper + swell, 0.8, 1.5);
    const angry = upset * smoothstep(temper + 0.4 * swell, 0.5, 0.9);
    const disbelief = 0.7 * smoothstep(swell, 0.55, 0.85);
    const breath = 0.72 + 0.28 * Math.sin(time * (4 + 3 * effort) + offset);
    const strain = calm * smoothstep(effort, 0.75, 1) * (0.15 + 0.2 * temper);
    const tired = (calm - strain) * Math.min(1, 0.75 * gasp + 0.45 * fatigue + 0.3 * effort) * breath;
    const set = (name: string, much: number) => (faceMix[faces[name]] = much);
    set("smile", (joy - laugh) * 1.1 + smile);
    set("joy", (laugh - roar) * (0.75 + 0.25 * swell));
    set("roar", roar * (0.8 + 0.25 * swell));
    set("anger", angry);
    set("sad", (upset - angry) * (1 - disbelief));
    set("shock", (upset - angry) * disbelief);
    set("pain", strain);
    set("tired", tired);
    set("focus", (calm - strain - 0.5 * tired) * (0.25 + 0.5 * temper));
    ajar.value = Math.min(1, 2.2 * (laugh + strain + tired + faceMix[faces.shock]));
    // Eyes that are half shut already have less far to go.
    set("blink", blink * (1 - 0.3 * Math.max(laugh, strain, 0.7 * upset)));
    // The corners do not rise equally. Supply the dynamic part separately
    // so the resting shape is preserved across changes of expression.
    expression.set(joy + smile, upset, strain, tired);
  };
  const expression = new T.Vector4();
  const material = physical
    ? new T.MeshPhysicalMaterial({
        metalness: 0,
        roughness: 0.8,
        sheen: 1,
        sheenRoughness: 0.6,
        clearcoat: 1,
        clearcoatRoughness: 0.3,
        side: T.DoubleSide,
      })
    : new T.MeshPhongMaterial({ specular: 0x101012, shininess: 17, side: T.DoubleSide });
  material.userData.prints = prints;
  const [mouthY] = meta.face;
  const motion = kitMotion(budget.detail);
  const benchTop = { value: -1e3 };
  const garment = {
    tracksuit: suit, longSleeves: sleeves, armband, benchTop, fit: { value: fit }, over: { value: over }, ...motion.uniforms,
    planes: { value: planes }, spacing: { value: spacing }, profileShape: { value: profileShape },
    grooming: { value: grooming },
    browShape: { value: browShape }, faceShape: { value: features },
  };
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, {
      motionState: { value: state },
      expression: { value: expression },
      ...body.uniforms,
      bodyCentres: { value: body.centres },
      kitColours: { value: colours },
      kitStyle: { value: style },
      ...garment,
      physique,
      bodyHair,
      bootDesign,
      bootSecond: { value: bootSecond },
      armbandCloth: { value: armbandCloth },
      armbandInk: { value: armbandInk },
      look: { value: look },
      gaze: { value: gaze },
      ajar,
      faceMix: { value: faceMix },
      faceTable: { value: art.faces },
      raiseTable: { value: art.raise },
      hairColour: { value: hair },
      eyeColour: { value: iris },
      browColour: { value: brows },
      beardColour: { value: beard },
      skinTint: { value: tint },
      skinMean: { value: skinMean },
      skinMap,
      features: { value: art.features },
      prints: { value: prints },
      front,
      fronted,
      marks,
      marked,
      headwear: { value: band },
      kitRelief: { value: art.kit },
    });
    const varyings = `${budget.detail > 0 ? "#define FOLDS" : ""}
      #define KIT_SPAN ${meta.kit.toFixed(4)}
      #define ARM_CHART ${chart(meta.charts.arm)}
      #define LEG_CHART ${chart(meta.charts.leg)}
      #define CALF_CHART ${chart(meta.charts.calf)}
      #define HAND_CHART ${chart(meta.charts.hand)}
      #define RELIEF_SCALE ${(1536 / meta.kit).toFixed(1)}
      varying float vPart;
      varying float vShelter;
      varying vec4 vDetail;
      varying vec3 bindPoint;
      varying float bindFacing;
      varying vec2 vSurfaceUv;
      uniform vec4 motionState, kitStyle, look, expression;
      ${portraitUniforms}
      ${beardMask}
      uniform vec2 gaze;
      uniform float physique;
      ${kitParameters}
    `;
    shader.vertexShader =
      varyings +
      `attribute float part, face;
      attribute vec4 detail;
      ${bodyLight}
      ${sculpt}
      uniform sampler2D faceTable;
      uniform float faceMix[${faceMix.length}];
      vec3 faceMove=vec3(0.), faceTurn=vec3(0.);
      void feelFace(){
        if(face<.5)return;
        int i=int(face)-1;
        ivec2 at=ivec2(i%${FACE_ROW}*2,i/${FACE_ROW});
        for(int k=0;k<${faceMix.length};k++){
          if(faceMix[k]==0.)continue;
          ivec2 from=at+ivec2(0,k*(textureSize(faceTable,0).y/${faceMix.length}));
          faceMove+=faceMix[k]*.001*texelFetch(faceTable,from,0).xyz;
          faceTurn+=faceMix[k]*texelFetch(faceTable,from+ivec2(1,0),0).xyz;
        }
      }
      ` +
      shader.vertexShader
        .replace(
          "#include <project_vertex>",
          `#include <project_vertex>
          vShelter=bodyShade(mvPosition.xyz,normalize(transformedNormal));`,
        )
        .replace(
          "#include <beginnormal_vertex>",
          `
        #include <beginnormal_vertex>
        feelFace();
        objectNormal=normalize(objectNormal+faceTurn);
        // Shade short hair as a continuous volume across overlapping cards.
        if(part>=10. && part<=14.){
          vec3 radial=normalize((position-vec3(0.,.698,.050))*vec3(1.28,1.,.92));
          objectNormal=normalize(mix(objectNormal,radial,part>13.5?.94:.78));
        }
      `,
        )
        .replace(
          "#include <morphtarget_vertex>",
          `
      #include <morphtarget_vertex>
      vPart=part;
      vDetail=detail;
      transformed+=faceMove+sculptHead(position,part);
      if(face>.5){
        float corner=1.-smoothstep(.004,.023,length(vec2(abs(position.x)-.022,position.y-.612)));
        float brow=1.-smoothstep(.004,.019,abs(position.y-.698));
        float asym=profileShape.z*clamp(position.x/.027,-1.,1.);
        transformed.y+=asym*(corner*expression.x*.0023+brow*(expression.y-expression.z)*.0014);
      }
      ${beardLift}
      bindPoint=position;
      bindFacing=normal.z;
      vSurfaceUv=uv;
    `,
        );
    shader.vertexShader = (art.raise ? "#define RAISE\n" : "") + "#define KIT_PARTS\n" + roundJoints(dressVertex(deformAthlete(shader.vertexShader)));
    shader.fragmentShader =
      varyings +
      `
      uniform vec3 kitColours[8];
      uniform float bodyHair, bootDesign;
      uniform vec3 bootSecond, eyeColour, hairColour, beardColour, skinTint, skinMean, armbandCloth, armbandInk;
      uniform sampler2D skinMap, features, prints, front, kitRelief;
      uniform vec3 browColour;
      uniform float fronted;
      uniform vec2 headwear;
      uniform float ajar;
      ${markShader}
      float lum(vec3 c){return dot(c,vec3(.3,.59,.11));}
      // Subpixel piping and stitching should disappear smoothly in wide shots.
      float stripe(float d, float r){
        float aa=max(.00025,fwidth(d)*.6);
        return (1.-smoothstep(r-aa,r+aa,abs(d)))*min(1.,r/aa);
      }
      // Where bare skin lies in the charts of the kit's shared picture: xy the
      // place, z how much of it shows there, w 1 on an arm, 2 on a leg, 3 on a calf, 4 on a hand.
      vec4 limbAt(vec3 b, float hand){
        float ax=abs(b.x);
        if(ax>.12&&b.y>-.26&&b.y<.36){
          if(hand>.5||b.y<-.09)return vec4((b.z-.018)/.14+.5,(b.y+.26)/.17,smoothstep(.0,.008,ax-.198-.236*(b.y+.1))*smoothstep(-.232,-.205,b.y),4.);
          return vec4(atan(b.z-.024,ax-.197)/6.28319+.5,(b.y+.09)/.45,smoothstep(-.09,-.075,b.y),1.);
        }
        if(hand<.5&&b.y<-.24&&b.y>-.73){
          float around=atan(ax-.108,b.z-.008)/6.28319+.5;
          return b.y>-.56?vec4(around,(b.y+.56)/.32,1.,2.):vec4(around,(b.y+.73)/.17,1.,3.);
        }
        return vec4(0.);
      }
      float grain(vec2 st){
        vec3 v=fract(vec3(st.xyx)*vec3(.1031,.103,.0973));
        v+=dot(v,v.yzx+33.33);
        return fract((v.x+v.y)*v.z);
      }
      // Smooth noise through the body, for what has no edges: blood, oil and pores.
      float mottle(vec3 p){
        vec3 i=floor(p),f=fract(p);
        f=f*f*(3.-2.*f);
        vec4 n=i.x+i.y*57.+113.*i.z+vec4(0.,57.,113.,170.);
        vec4 a=fract(sin(n)*43758.5453),c=fract(sin(n+1.)*43758.5453);
        vec4 m=mix(a,c,f.x);
        return mix(mix(m.x,m.y,f.y),mix(m.z,m.w,f.y),f.z);
      }
      // How much of a pixel is living skin, and how oily it is there.
      float flesh=0.,oil=0.;
      ${wrinkles}
      ${whiskers}
      // 0 primary, 1 secondary: the club's pattern in bind space.
      float pattern(vec3 b, float sleeve){
        float p=kitStyle.x, ax=abs(b.x), w=fwidth(b.x)+fwidth(b.y)+.0005;
        if(p<.5)return 0.;
        if(p<1.5)return sleeve>.5?0.:smoothstep(-w,w,sin((b.x+.03)*52.36)-.0);
        if(p<2.5)return smoothstep(-w,w,sin((b.y-.06)*44.9)-.15);
        if(p<3.5)return sleeve>.5?step(b.x,0.):step(0.,b.x);
        if(p<4.5)return sleeve>.5?0.:1.-smoothstep(.05-w,.05+w,abs(b.y-.47+(b.x+.2)*1.05));
        if(p<5.5)return sleeve>.5?0.:1.-smoothstep(.026-w,.026+w,abs(b.y-.34+ax*.7))*step(ax,.2);
        if(p<6.5)return sleeve>.5?0.:1.-smoothstep(.0035-w,.0035+w,abs(fract(b.x/.055+.5)-.5)*.055);
        return sleeve;
      }
    ` +
      shader.fragmentShader
        .replace(
          "#include <color_fragment>",
          `
      #include <color_fragment>
      float p=floor(vPart+.5);
      float cloth=0., boot=0., skin=0., soft=0., glint=0., shut=0.; // shut: how little light from outside gets there
      vec3 b=bindPoint;
      float wetness=clamp(kitStyle.w*.82+motionState.z*.72,0.,1.);
      float printInk=0.,embroidery=0.;
      float ax=abs(b.x);
      float texel=length(fwidth(b));
      float closeUp=1.-smoothstep(.0015,.006,texel);
      // The kit's shared picture: slope along its two axes, and how deep the spot lies.
      vec3 relief=vec3(.5,.5,.75);
      vec4 limb=vec4(0.);
      #ifdef FOLDS
      if(p>.5&&p<4.5)relief=texture2D(kitRelief,vSurfaceUv).rgb;
      // Trousers have no hem above the knee, and hide the shin pads.
      // Loose cloth folds deeper than tight cloth, and a knitted boot is nearly smooth.
      float fold=p<.5?1.:p<1.5?fit.z:p<2.5?fit.w:p>3.5&&abs(bootDesign-1.)<.5?.35:1.;
      relief=mix(vec3(.5,.5,.75),relief,fold);
      if(tracksuit>.5&&p>1.5&&p<3.5)relief=mix(vec3(.5,.5,.75),relief,p>2.5?0.:smoothstep(.4,1.,vDetail.x));
      if(p<.5&&suitOn(b,0.,vDetail.y)<.5){
        limb=limbAt(b,vDetail.y);
        if(limb.z>0.){
          // Level by hand: the wrap round a limb would confuse the automatic one.
          vec4 chart=limb.w<1.5?ARM_CHART:limb.w<2.5?LEG_CHART:limb.w<3.5?CALF_CHART:HAND_CHART;
          relief=textureLod(kitRelief,chart.xy+clamp(limb.xy,.002,.998)*chart.zw,clamp(log2(max(texel*RELIEF_SCALE,1.)),0.,3.)).rgb;
          relief=mix(vec3(.5,.5,.75),relief,limb.z);
        }
      }
      #endif
      float noise=closeUp<.001?0.:(grain(floor((b.xy+b.z*vec2(.64,.29))*1120.))-.5)*closeUp;
      vec3 col;
      if(p<.5){
        // Skin: the texture closest in tone, brought to the player's
        // brightness, keeping most of its living hue (lips, cheeks, veins);
        // the flat portrait tones alone read grey under stadium light.
        vec3 t=texture2D(skinMap,vSurfaceUv).rgb;
        vec3 ratio=t/skinMean;
        col=mix(t*lum(skinTint)/lum(skinMean),skinTint*mix(vec3(lum(t)/lum(skinMean)),ratio,.3),.35);
        // Sun, blood and rough joints: forearms are darker outside than inside,
        // and elbows and knees are redder on light skin and darker on dark skin.
        float fair=smoothstep(.06,.34,lum(skinTint));
        float hands=step(.5,vDetail.y), legs=step(b.y,-.2)*(1.-hands), arms=step(.12,ax)*step(b.y,.42)*(1.-legs);
        float outer=mix(.5,smoothstep(-.8,.9,(ax-.197)/.040),arms);
        vec3 elbow=vec3((ax-.194)/.026,(b.y-.187)/.024,min(0.,b.z+.012)/.05), knee=vec3((ax-.110)/.036,(b.y+.438)/.034,min(0.,b.z-.030)/.02);
        float joint=arms*exp(-dot(elbow,elbow))*smoothstep(.016,-.002,b.z)+legs*exp(-dot(knee,knee));
        col*=mix(vec3(1.),mix(vec3(1.05,1.05,1.04),vec3(.95,.905,.87),outer),arms);
        col*=mix(vec3(1.),mix(vec3(.80),vec3(1.0,.84,.80),fair),joint*.85);
        #ifdef FOLDS
        // Short dark hairs on the outside of the arms and down the legs.
        float hairy=bodyHair*(arms*(1.-hands)*smoothstep(.25,.8,outer)*smoothstep(.30,.17,b.y)*smoothstep(-.085,-.04,b.y)+
          legs*(1.-.9*exp(-.35*dot(knee,knee)))*(.45+.55*smoothstep(-.05,.02,b.z)));
        if(hairy>.01){
          float around=arms>.5?atan(b.z-.024,ax-.197)*.042:atan(ax-.108,b.z-.008)*.060;
          vec2 g=vec2(around,b.y)/vec2(.0013,.0068);
          g.x+=g.y*.8;
          float seed=grain(floor(g)+vec2(b.x>0.?211.:97.,131.));
          vec2 f=fract(g)-.5;
          float wide=clamp(texel/.0013,.07,.5);
          float hairs=step(.35,seed)*(1.-smoothstep(wide*.4,wide,abs(f.x+(seed-.68)*.7+f.y*(seed-.6)*.9)))*smoothstep(.5,.15,abs(f.y))*min(1.,.09/wide);
          col=mix(col,hairColour*.6,hairy*mix(.075,hairs*.8,1.-smoothstep(.0004,.0012,texel)));
        }
        #endif
        col=markedSkin(col,skinMarks(b,vDetail.y,texel));
        float mouth=b.y-${mouthY.toFixed(4)};
        float mask=growth(b,vDetail.z);
        float lip=length(vec2(b.x*.61,mouth));
        float lips=1.-smoothstep(.008,.014,length(vec2(b.x*.44,mouth)));
        col*=mix(vec3(1.),mix(vec3(.90,.80,.80),vec3(.90,.73,.73),fair),lips*step(.14,b.z));
        // Even a clean shave leaves a cool shadow of the beard.
        float shaven=vDetail.z*smoothstep(.05,.012,mouth)*smoothstep(.010,.017,lip)*smoothstep(.536,.578,b.y);
        float stubble=clamp(mask*(.89+noise*.19)*(grooming.x==1.?.39:1.),0.,1.);
        // Keep hue through highlights and let dark complexions retain
        // indirect light in the shade of the roof.
        col*=mix(vec3(1.),vec3(.83,.88,.93),shaven*.42*fair);
        col*=mix(1.42,.84,smoothstep(.015,.42,lum(skinTint)))*(1.+noise*.05);
        // Players live outdoors: the face, neck and arms are tanned, the thighs under the shorts are not.
        float browned=clamp(arms+step(.42,b.y),0.,1.)*(1.-.5*hands);
        col*=mix(vec3(1.),mix(vec3(1.02,.98,.945),vec3(1.02,.905,.815),browned),fair);
        #ifdef FOLDS
        {
          // Blood shows in the nose, the ears, the chin and in blotches everywhere.
          vec3 nose=vec3(b.x/.017,(b.y-.643)/.015,(b.z-.168)/.02),chin=vec3(b.x/.022,(b.y-.587)/.012,(b.z-.145)/.03);
          float ears=smoothstep(.071,.079,ax)*step(.63,b.y)*step(b.y,.705);
          float red=clamp(.75*exp(-dot(nose,nose))+.4*exp(-dot(chin,chin))+.8*ears,0.,1.);
          col*=mix(vec3(1.),mix(vec3(.95,.86,.84),vec3(1.0,.80,.77),fair),red);
          vec2 bag=vec2((ax-.030)/.017,(b.y-.669)/.0055);
          col*=1.-vec3(.10,.13,.10)*exp(-dot(bag,bag))*step(.11,b.z);
          float near=1.-smoothstep(.0014,.005,texel);
          if(b.y>.56&&b.z>.09){
            // The softer skin around the eyes and lips carries less shine.
            vec2 trough=vec2((ax-.031)/.021,(b.y-.673)/.008);
            vec2 flush=vec2((ax-.044)/.023,(b.y-.656)/.019);
            float heat=clamp(.55*motionState.y+.6*expression.w+.25*expression.z,0.,1.);
            col*=1.-vec3(.066,.087,.072)*exp(-dot(trough,trough));
            col*=1.+vec3(.14,-.063,-.084)*heat*exp(-dot(flush,flush));
            float arch=.714+.006*cos(53.*b.x)+profileShape.w;
            float line=abs(b.y-arch);
            float crease=exp(-line*line/0.000002)+.58*exp(-pow(abs(b.y-arch-.006)*680.,2.));
            col*=1.-.14*near*crease*browShape.w*(1.-smoothstep(.024,.052,ax));
          }
          if(near>0.){
            float blotch=.6*mottle(b*88.)+.4*mottle(b*231.+17.)-.5;
            col*=1.+near*blotch*mix(vec3(.30),vec3(.12,.34,.36),fair);
          }
          // Sweat and oil gather on the forehead, the nose and the cheekbones.
          vec2 brow=vec2(b.x/.045,(b.y-.722)/.018),bone=vec2((ax-.046)/.018,(b.y-.668)/.010);
          oil=step(.10,b.z)*clamp(exp(-dot(nose,nose)*.5)+.8*exp(-dot(brow,brow))+.6*exp(-dot(bone,bone)),0.,1.);
        }
        #endif
        if(stubble>.001){
          float density=stubble*(.99+.10*noise);
          col=mix(col,whiskersAt(b,texel,beardColour),clamp(density,0.,.98));
        }
        float temples=smoothstep(.022,.064,ax);
        float edge=.736+faceShape.w+.012*temples-.074*(1.-smoothstep(.015,.14,b.z))+.002*sin(92.*b.x);
        // Roots thin out one by one towards the skin.
        float root=closeUp>0.?.5*mottle(b*vec3(1500.,620.,1500.))+.5*mottle(b*vec3(560.,330.,560.)+3.)-.5:0.;
        float crop=smoothstep(edge-.009,edge+.014,b.y+root*.022*closeUp);
        vec2 round=vec2((b.z-.045)/.027,(b.y-.668)/.040);
        crop*=1.-smoothstep(.068,.0735,ax)*(1.-smoothstep(.85,1.2,length(round)));
        col=mix(col,hairColour*(1.+noise*.7),crop*look.z*smoothstep(.62,.682,b.y));
        // Contact shading at the socket, nostrils and below the jaw.
        vec2 eye=vec2((ax-.031)/.024,(b.y-.683)/.013);
        col*=1.-.10*exp(-dot(eye,eye))*step(.11,b.z);
        // Warm cheeks, softer temples and a fine, broken hairline.
        vec2 cheek=vec2((ax-.043)/.028,(b.y-.655)/.018);
        col*=vec3(1.)+vec3(.07,-.042,-.032)*exp(-dot(cheek,cheek))*step(.108,b.z);
        col*=1.-.24*smoothstep(.518,.563,b.y)*(1.-smoothstep(.564,.594,b.y))*smoothstep(.018,.105,b.z);
        // The mouth mask shares its channel with uncovered low-sock calves.
        shut=b.y>.5?1.-vDetail.x:0.;
        col*=mix(vec3(1.),vec3(.10,.045,.04),shut);
        float glove=kitStyle.y*smoothstep(.45,.55,vDetail.y);
        col=mix(col,kitColours[7],glove);
        skin=1.-glove;
        flesh=skin*(1.-crop*look.z*.8);
        cloth=glove*.6;
        float suit=suitOn(b,0.,vDetail.y);
        if(suit>.5){
          // Sleeves in the jacket colour with a trim cuff; trousers in the shorts colour.
          col=suit<1.5?mix(kitColours[0]*.88,kitColours[2],stripe(b.y+.048,.004)):kitColours[3];
          // A shirt's long sleeves carry its pattern down to a trim cuff.
          if(tracksuit<.5)col=mix(mix(kitColours[0],kitColours[1],pattern(b,1.))*.9,kitColours[2],1.-smoothstep(-.052,-.049,b.y));
          if(suit<1.5){
            float wrist=smoothstep(.032,.039,-b.y);
            float knit=sin(1450.*(b.x+b.z))*(1.-smoothstep(.001,.003,texel));
            col*=1.-wrist*(.21+.11*knit)-.24*stripe(b.y+.035,.0018);
          }
          skin=flesh=0.;
          cloth=1.;
        }
      }else if(p<2.5){
        cloth=1.;
        float sleeve=smoothstep(.08,.92,vDetail.y);
        col=p<1.5?mix(kitColours[0],kitColours[1],pattern(b,sleeve)):kitColours[3];
        // Collar and cuff bands in the trim colour.
        float band=(1.-smoothstep(.22,.28,vDetail.x))*(1.-max(tracksuit,longSleeves)*sleeve);
        if(p<1.5){
          // A knitted double edge at the cuffs.
          float rib=stripe(vDetail.x-.374,.034)*(1.-max(tracksuit,longSleeves)*sleeve);
          col=mix(col,kitColours[2],max(band,rib));
        }else if(tracksuit<.5){
          float seam=b.z-.016-.024*sin(b.y*8.);
          float side=smoothstep(.135,.168,ax);
          col=mix(col,kitColours[2],side*max(stripe(seam,.006),stripe(seam+.014,.0018)));
          col=mix(col,kitColours[2],stripe(vDetail.x-.36,.05)*smoothstep(.067,.156,ax));
        }
        if(p<1.5&&sleeve<.5&&bindFacing<-.15){
          vec2 at=vec2(.5-b.x/.4,mix(${(LEG / DECAL_H).toFixed(4)},1.,clamp(b.y/.5,0.,1.)));
          vec4 print=texture2D(prints,at);
          printInk=step(abs(b.x),.2)*print.a*smoothstep(.15,.35,-bindFacing);
          col=mix(col,print.rgb,printInk);
        }else if(p<1.5&&fronted>.5){
          // The kit's shared picture: the chest, and the badge on the left sleeve below it.
          vec2 chest=vec2(b.x/${CHEST.width.toFixed(4)}+.5,(b.y-${CHEST.bottom.toFixed(4)})/${CHEST.height.toFixed(4)});
          vec2 badge=vec2(.5-(b.z-${SLEEVE.z.toFixed(4)})/${SLEEVE.width.toFixed(4)},(b.y-${SLEEVE.y.toFixed(4)})/${SLEEVE.height.toFixed(4)}+.5);
          vec2 at=clamp(sleeve>.5?badge:chest,0.,1.);
          vec2 inside=step(abs((sleeve>.5?badge:chest)-.5),vec2(.499));
          float shown=inside.x*inside.y*(sleeve>.5?step(.2,b.x):smoothstep(.15,.35,bindFacing));
          vec4 print=texture2D(front,sleeve>.5?at*vec2(${(SLEEVE.width / CHEST.width).toFixed(4)},${(SLEEVE.height / CHEST.width).toFixed(4)}):vec2(at.x,mix(${(1 - CHEST.height / CHEST.width).toFixed(4)},1.,at.y)));
          printInk=shown*print.a;
          col=mix(col,print.rgb,printInk);
          embroidery=printInk*max(sleeve,step(.32,b.y));
          printInk-=embroidery;
        }
        if(bandOn(b,p,vDetail.y)>.5){
          // A plain band with thin edges and a C facing out.
          vec2 at=vec2(b.z-${SLEEVE.z.toFixed(4)},b.y-.335);
          float w=max(.0004,texel*.6);
          float cover=1.-smoothstep(.022-w,.022+w,abs(at.y));
          float c=stripe(length(at)-.0095,.0022)*(1.-step(at.x,0.)*step(abs(at.y),.0055))*step(.2,b.x);
          vec3 cloth=mix(armbandCloth,armbandInk,max(c,stripe(abs(at.y)-.0185,.0013)));
          col=mix(col,cloth,cover);
        }else if(p>1.5&&tracksuit<.5&&bindFacing>.15){
          vec2 at=vec2(b.x+.105,b.y+.235)/vec2(.4,.1)+.5;
          vec2 inside=step(abs(at-.5),vec2(.499));
          vec4 print=texture2D(prints,vec2(at.x,at.y*${(LEG / DECAL_H).toFixed(4)}));
          printInk=inside.x*inside.y*print.a*smoothstep(.15,.35,bindFacing);
          col=mix(col,print.rgb,printInk);
        }
      }else if(p<3.5){
        cloth=1.;
        float down=vDetail.x*.05; // metres below the top
        if(vDetail.y>.5)col=mix(kitColours[5]*.78,bootSecond,stripe(down-.004,.0032)); // a high boot's collar
        else col=tracksuit>.5?kitColours[3]:mix(kitColours[4],kitColours[2],max(stripe(down-.016,.0055),stripe(down-.035,.0055)));
      }else if(p<4.5){
        boot=1.;
        float u=b.z,h=b.y+.967,piece=vDetail.y;
        vec3 main=kitColours[5],accent=kitColours[6];
        if(piece<.03){
          // The upper: a heel panel behind a swept seam, a knitted collar and a dark lining.
          float seam=u+.012-.62*(h-.02)-4.5*(h-.05)*(h-.05), aa=max(.0004,fwidth(seam));
          if(bootDesign<.5)col=mix(bootSecond,main,smoothstep(-aa,aa,seam));
          else if(bootDesign<1.5){
            // Slanted hairlines that thin out from the heel to the toe.
            float much=clamp(1.12-(u+.4*(h-.03)+.06)/.235,0.,1.);
            float at=(.62*u-h)*170., wide=fwidth(at)*1.4;
            float lines=smoothstep(-wide,wide,much-abs(fract(at)-.5)*2.);
            col=mix(main,bootSecond,mix(lines,much,smoothstep(.35,.9,wide)));
          }else if(bootDesign<2.5){
            // Two blocks that meet on a slant, with a fine line in front.
            float slant=u-.066-1.15*(h-.035);
            col=mix(bootSecond,main,smoothstep(-aa,aa,slant));
            col=mix(col,bootSecond,stripe(slant-.0062,.0011));
          }else{
            // Raised contour lines round the striking side of the foot.
            float from=length((vec3(ax,h,u)-vec3(.140,.034,.142))*vec3(1.,1.25,.72));
            float ring=abs(fract(from/.0092+.22*sin(u*52.+h*70.))-.5)*.0092;
            float shown=smoothstep(.052,.080,u-.35*(h-.03));
            float lines=1.-smoothstep(.0011-aa*.5,.0011+aa*.8,ring);
            col=mix(main,bootSecond,shown*mix(lines,.24,smoothstep(.0018,.004,texel)));
            col=mix(bootSecond,col,smoothstep(-aa,aa,seam+.020));
          }
          col=mix(col,main*.42,(1.-smoothstep(.29,.32,vDetail.z))*step(u,.052));
          col=mix(col,vec3(.012),vDetail.x);
        }else if(piece<.08)col=abs(bootDesign-1.)<.5?main*.62:mix(main*.42,vec3(.62),smoothstep(.0011,.004,texel)*.55);
        else if(piece<.2)col=accent*.92;
        else if(piece<.6)col=mix(main,accent*.92,smoothstep(.0075,.0085,h));
        else if(piece<.7){
          // The stretchy band of a boot without laces.
          col=main*.70*mix(.62,1.,smoothstep(0.,.16,vDetail.x));
          cloth=.6;
          boot=.25;
        }else col=vec3(.86);
      }else if(p==18.){
        float cover=growth(b,vDetail.z);
        if(cover<.23||grooming.x<.5)discard;
        col=mix((beardColour+.004)*(.65+.84*vSurfaceUv.y),skinTint,.14*(1.-cover));
        soft=1.;
      }else if(p>7.5&&p<8.5){
        shut=1.;
        col=vec3(.21,.065,.055)*smoothstep(.085,.150,b.z);
      }else if(p>6.5&&p<9.5){
        vec4 t=texture2D(features,vSurfaceUv);
        if(p>8.5){
          // Lashes. The picture is of a woman's, so only the thickest hairs stay.
          if(t.a<.55)discard;
          col=mix(hairColour,vec3(.012,.009,.007),.7);
          soft=1.;
        }else{
          // A mouth is dark, and darker towards the throat.
          if(t.a<.5)discard;
          shut=.75;
          float deep=smoothstep(.095,.140,b.z);
          col=t.rgb*(.15+.65*ajar)*(.04+.96*deep*deep);
        }
      }else{
        vec4 t=texture2D(features,vSurfaceUv);
        if(p>5.5){
          if(t.a<(p<6.5?.19:p==14.?.095:.23))discard;
          float ref=p<6.5?look.w:look.x;
          col=hairColour*clamp(lum(t.rgb)/max(ref,.02),.35,2.2);
          if(p<6.5){
            float comb=sin(3850.*(ax-.55*b.y)+sin(b.y*285.));
            float alpha=smoothstep(.22,.98,t.a)*smoothstep(.009,.017,ax)*(1.-smoothstep(.046,.062,ax));
            col=mix(skinTint*.48,browColour*(.7+.52*t.a+.43*comb*closeUp),.44+.51*alpha);
          }
          else{
            float strand=sin(1920.*(b.x+b.z*.24)+sin(85.*b.y)+sin(192.*b.x));
            float curl=p==14.?1.:0.;
            float locks=sin(498.*b.x+174.*b.z+sin(193.*b.y)+cos(47.*b.x)*4.);
            float mass=1.-smoothstep(.002,.011,texel);
            col=mix(col,hairColour,.19+.51*curl)*(1.+(.27+.64*curl)*noise+.22*closeUp*strand+.17*mass*locks);
            col*=.72+.36*smoothstep(.65,.82,b.y);
          }
          soft=1.;
        }else{
          ${eyeSurface}
        }
      }
      if(headwear.x>0.&&(p<.5||p>9.5)&&b.y>.69){
        // Round the hairline and down to the nape, or over the crown from ear to ear.
        float d=headwear.y<.5?b.y-.7253-.11*(b.z-.05):b.z-.052-.3*(b.y-.72);
        col=mix(col,headwear.y<.5?kitColours[2]:vec3(.012),stripe(d,headwear.x));
      }
      if(tracksuit>.5&&cloth>.5){
        // Quarter zip with a short metal pull and ribbed tape. The side
        // stripe on the joggers follows the outer seam through knee bends.
        if(p==1.&&b.z>.08&&b.y>.326){
          float zip=stripe(b.x,.007);
          col=mix(col,kitColours[3],zip*.88);
          col=mix(col,vec3(.37,.41,.44),stripe(b.x,.0018)*.75);
          col=mix(col,vec3(.64,.67,.69),stripe(b.x,.004)*stripe(b.y-.44,.011));
        }
        if(b.y<-.035&&b.y>-.85&&ax>.16&&p!=1.&&suitOn(b,p,vDetail.y)!=1.){
          float tape=stripe(b.z-.004,.005)+.5*stripe(b.z+.007,.0018);
          col=mix(col,kitColours[2],.34*tape*smoothstep(.16,.18,ax));
        }
      }
      if(p>.5&&p<4.5)col*=clamp(1.+(relief.b/.75-1.)*.6,.6,1.08)*(1.-vDetail.w);
      #ifdef FOLDS
      float extension=suitOn(b,p,vDetail.y);
      float drapeFade=1.-smoothstep(.006,.022,texel);
      float hung=0.;
      if(drapeFade>0.&&(p==1.||p==2.||extension>.5||(tracksuit>.5&&p==3.))){
        hung=drape(b,p,vDetail.y,extension)*drapeFade*(1.-.16*kitStyle.w);
        col*=clamp(1.+min(hung,0.)*48.+max(hung,0.)*12.,.68,1.10);
      }
      #else
      // At Low, shade a single compression fold and a tension line without
      // texture reads, surface gradients or simulated lag.
      if((p==1.||p==2.)&&texel<.021){
        vec4 pull=mix(rightPull,leftPull,smoothstep(-.078,.078,b.x));
        float side=smoothstep(.035,.14,ax);
        float tuck=pleat(b.y-.114-.019*pull.y+.24*b.x*torsoPull.x,.022);
        float tension=pleat(b.y-.347+(.16-ax)*.42+.017*pull.x,.015);
        float thigh=pleat(b.y+.123+(ax-.115)*.67-.029*pull.z,.024);
        col*=1.+.18*(p==1.?tuck+side*tension:side*thigh)*(1.-smoothstep(.005,.021,texel));
      }
      #endif
      if(p<.5&&cloth<.5)col*=1.+(relief.b*4.-3.)*vec3(.21,.36,.42);
      ${tailoring}
      diffuseColor.rgb=col;
    `,
        )
        .replace(
          "#include <lights_physical_pars_fragment>",
          // Red light travels furthest under the skin and comes out past the edge of the shade.
          T.ShaderChunk.lights_physical_pars_fragment.replace(
            "reflectedLight.directDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );",
            `vec3 under=flesh*vec3(.30,.115,.06);
            reflectedLight.directDiffuse+=clamp((dot(geometryNormal,directLight.direction)+under)/(1.+under),0.,1.)*directLight.color*BRDF_Lambert(material.diffuseColor);`,
          ),
        )
        .replace(
          "#include <opaque_fragment>",
          `
      #ifdef FOLDS
      // Light travels a little way under skin, so the edge of a shadow glows red.
      if(skin>.5){
        // Grass throws green light up, but skin gives little of it back.
        outgoingLight-=reflectedLight.indirectDiffuse*vec3(-.05,.07,.05);
        // The sky's shine carries most of the light that dark skin gives back in the shade.
        outgoingLight+=reflectedLight.indirectDiffuse*.55*(1.-smoothstep(.05,.26,lum(skinTint)));
        float lit=lum(reflectedLight.directDiffuse);
        lit/=lit+lum(reflectedLight.indirectDiffuse)+.0001;
        outgoingLight+=reflectedLight.indirectDiffuse*vec3(.27,.05,.015)*smoothstep(.02,.20,lit)*(1.-smoothstep(.22,.58,lit));
      }
      #endif
      // Broad, moving contact shadows survive even when the broadcast
      // camera can no longer resolve the folds or the skin normal map.
      outgoingLight*=1.-vShelter;
      outgoingLight+=vec3(.88,.95,1.)*glint;
      #include <opaque_fragment>`,
        )
        .replace(
          "#include <normal_fragment_maps>",
          `
      #include <normal_fragment_maps>
      if(p>=10. && p<=14. && !gl_FrontFacing)normal=-normal;
      #ifdef FOLDS
      // Creases, seams and padding come from the kit's shared picture.
      vec3 sp=-vViewPosition, dpx=dFdx(sp), dpy=dFdy(sp);
      if(p>.5&&p<4.5){
        vec2 along=dFdx(vSurfaceUv), up=dFdy(vSurfaceUv);
        vec3 a=cross(dpy,normal), c=cross(normal,dpx);
        vec3 across=a*along.x+c*up.x, down=a*along.y+c*up.y;
        float size=max(dot(across,across),dot(down,down));
        if(size>0.){
          vec2 slope=(relief.rg*2.-1.)*(p<2.5?1.12:.8);
          normal=normalize(normal*sqrt(1.-min(.9,dot(slope,slope)))+(across*slope.x+down*slope.y)*(gl_FrontFacing?1.:-1.)*inversesqrt(size));
        }
      }
      // Evaluate signed gradients across both faces of every fold, even
      // on a regular or fitted shirt. Never branch on the height itself.
      vec2 slopes=vec2(dFdx(hung),dFdy(hung));
      if(cloth>.5){
        vec3 r1=cross(dpy,normal), r2=cross(normal,dpx);
        float det=dot(dpx,r1);
        vec3 grad=sign(det)*(slopes.x*r1+slopes.y*r2);
        normal=normalize(max(abs(det),1.75*length(grad))*normal-grad);
      }
      // A raised knit, and creases on sleeves and trousers that cover the
      // skin, are bump-mapped here. They fade out before they alias.
      else if(limb.z>0.){
        // The same on bare arms, legs and hands, measured round the limb and along it.
        vec2 along=dFdx(limb.xy), up=dFdy(limb.xy);
        if(limb.w<3.5){along.x-=floor(along.x+.5);up.x-=floor(up.x+.5);} // over the join at the back
        vec3 a=cross(dpy,normal), c=cross(normal,dpx);
        vec3 across=normalize(a*along.x+c*up.x+1e-12), down=normalize(a*along.y+c*up.y+1e-12);
        vec2 slope=(relief.rg*2.-1.)*physique;
        normal=normalize(normal+(across*slope.x+down*slope.y)*(gl_FrontFacing?1.:-1.));
      }
      // Pores and fine lines break up the shine of skin seen from close by.
      float fine=flesh*(1.-smoothstep(.00033,.00135,texel));
      if(b.y>.54)fine*=browShape.z*.64;
      if(fine>.01){
        float h=(.00009*mottle(b*vec3(1250.,1250.,1250.))+.00017*mottle(b*vec3(520.,390.,520.)+9.))*fine;
        vec3 r1=cross(dpy,normal),r2=cross(normal,dpx);
        float det=dot(dpx,r1);
        normal=normalize(abs(det)*normal-sign(det)*(dFdx(h)*r1+dFdy(h)*r2));
      }
      float zoom=1.-smoothstep(.007,.02,texel);
      if(cloth*zoom>.01&&(p>.5||max(tracksuit,longSleeves)>.5)){
        float knit=1.-smoothstep(.0010,.0030,texel);
        vec2 thread=vSurfaceUv*KIT_SPAN; // metres of cloth
        float h=0.;
        if(p>.5&&p<1.5){
          // Raised rows broken into short bars, deeper in some areas than others.
          float row=thread.y/.0052, bar=thread.x/.0086+.5*floor(row);
          vec2 cell=vec2(abs(fract(bar)-.5),abs(fract(row)-.5));
          float bump=(1.-smoothstep(.28,.47,cell.x))*(1.-smoothstep(.18,.46,cell.y));
          h=.00028*bump*(.55+.45*sin(thread.y*21.+sin(thread.x*13.)*1.4))*smoothstep(.30,.42,vDetail.x);
          h+=.0002*sin(thread.x*1500.)*(1.-smoothstep(.22,.34,vDetail.x));
        }else if(p>1.5&&p<2.5)h=.00007*sin(thread.x*2100.+thread.y*1300.);
        else if(p>2.5&&p<3.5&&tracksuit<.5)h=.00016*sin(thread.x*1500.);
        else if(p>3.5)h=.00012*sin(bindPoint.x*2600.);
        h*=knit*(1.-smoothstep(.15,.45,length(relief.rg*2.-1.)));
        // The larger arm and knee folds are driven by the skeleton above.
        h=h*zoom+trimHeight*nearKit;
        vec3 r1=cross(dpy,normal), r2=cross(normal,dpx);
        float det=dot(dpx,r1);
        vec3 grad=sign(det)*(dFdx(h)*r1+dFdy(h)*r2);
        normal=normalize(max(abs(det),1.85*length(grad))*normal-grad);
      }
      #endif
    `,
        )
        .replace(
          "#include <roughnessmap_fragment>",
          `
      #include <roughnessmap_fragment>
      roughnessFactor=skin>.5?mix(.56,.40,oil)+noise*.09:boot>.5?.39:soft>.5?.80:p>4.5?.25:.88;
      float finish=cloth*(.09+.045*tracksuit-.055*meshPanel)+.20*printInk+.12*embroidery;
      roughnessFactor=clamp(roughnessFactor-finish-wetness*(.13+.19*skin+.12*boot+.115*cloth)+filth*.18,.2,.97);`,
        )
        .replace(
          "#include <lights_physical_fragment>",
          `
      #include <lights_physical_fragment>
      // Knitted fabric catches the light at grazing angles; boots are glossy.
      material.sheenColor=cloth*mix(diffuseColor.rgb,vec3(1.),.13+.14*embroidery)*(1.-.5*wetness)*(1.-.76*printInk)*(1.-.29*tracksuit);
      material.clearcoat=boot*.32+skin*wetness*(.12+.09*oil)+(p==5.?.48:0.);
      if(p==5.)material.clearcoatRoughness=.105;
      if(skin>.5)material.specularColor*=.72+.3*oil;
      if(p==6.||p==9.||p==18.)material.specularColor*=.24;
      // Neither the sky nor the sun is mirrored inside a mouth.
      material.specularColor*=1.-shut;
      material.specularF90*=1.-shut;
      material.clearcoat*=1.-shut;
    `,
        );
    turfOcclusion(shader);
  };
  const textures = art.meta.hairStyles;
  return {
    material,
    bindBody(mesh: T.SkinnedMesh) {
      const depth = shadowMaterial(body.uniforms, garment, art.raise);
      material.addEventListener("dispose", () => depth.dispose());
      mesh.customDepthMaterial = depth;
      // Sample the final skeleton, including IK, walkouts and photo poses.
      mesh.onBeforeShadow = () => body.pose(mesh.skeleton.bones);
      mesh.onBeforeRender = (_renderer, _scene, camera) => body.pose(mesh.skeleton.bones, camera.matrixWorldInverse);
      return (pixels: number, intro?: number) => motion.sample(mesh.skeleton.bones, pixels, lastTime, intro);
    },
    resetMotion: motion.reset,
    /** He sits on a bench of this height, in the space of his mesh. */
    sit(height: number) {
      benchTop.value = height;
    },
    attend(time: number, offset: number, lead: number, elevation: number) {
      fixate(gaze, time, offset, lead, elevation);
    },
    grip,
    /** The hair style this player wears, for the geometry. */
    dress(person: MatchPlayer | undefined, profile: Identity, outfit: Outfit, wear?: Wear, choice: KitChoice = PLAIN) {
      grass = 0;
      lastTime = -1;
      motion.reset();
      body.fit(profile);
      planes.copy(profile.head.planes);
      spacing.copy(profile.head.spacing);
      profileShape.copy(profile.head.profile);
      browShape.copy(profile.head.brow);
      const cut = hairCut(textures, profile);
      const { shirt, trim, pattern, shorts, socks, keeper, official } = outfit;
      // Staff wear plain dark trainers; players their own boots.
      const [boot, second, sole] = official || (outfit.tracksuit && !person) ? PLAIN.colours : choice.colours;
      bootSecond.set(second);
      bootDesign.value = choice.design;
      over.set(Number(choice.socks === SOCKS.high) - Number(choice.socks === SOCKS.low), Number(choice.boots === BOOTS.collared));
      fit.set(choice.shirt, choice.shorts, 1 + 0.45 * choice.shirt, 1 + 0.4 * choice.shorts);
      [shirt, trim, trim, shorts, socks, boot, sole, keeper ? "#ecf0ea" : "#17191d"].forEach((c, i) => colours[i].set(c));
      if (pattern === "plain") colours[1].set(shirt);
      style.set(PATTERNS.indexOf(pattern), Number(keeper || !!wear?.gloves), Number(official), Number(rain));
      suit.value = Number(!!outfit.tracksuit);
      sleeves.value = Number(!outfit.tracksuit && !!wear?.sleeves);
      const [cloth, ink] = armbandColour(shirt, trim);
      armbandCloth.set(cloth);
      armbandInk.set(ink);
      const dna = profile.a;
      features.set(
        0.77 + (0.46 * (dna.beard_density ?? 50)) / 100,
        dna.eye_shape === "upturned" ? 0.002 : dna.eye_shape === "downturned" ? -0.002 : 0,
        dna.face_shape === "long" ? -0.008 : dna.face_shape === "round" ? 0.005 : 0,
        0.011 * profile.morphs.recess + (cut.style >= 0 ? 0.013 : 0),
      );
      physique.value = T.MathUtils.clamp(1 + 0.35 * profile.morphs.muscle - 0.4 * profile.morphs.mass, 0.45, 1.5);
      bodyHair.value = T.MathUtils.clamp((0.35 * (dna.beard_density ?? 50)) / 50 + 0.0065 * (profile.seed % 61), 0.05, 0.85);
      iris.set(EYES[profile.a.eye_colour?.toLowerCase().replace(" ", "_") ?? ""] ?? EYES.brown);
      hair.set(profile.hair);
      beard.set(profile.beard);
      brows.set(profile.brows);
      grooming.copy(facialHair(profile));
      // The texture closest in brightness to the player's tone, tinted to it.
      const tone = new T.Color(profile.skin);
      const brightness = (c: readonly number[]) => c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
      const target = brightness([tone.r, tone.g, tone.b]);
      let best = 0;
      meta.skins.forEach((m, i) => {
        if (Math.abs(brightness(m) - target) < Math.abs(brightness(meta.skins[best]) - target)) best = i;
      });
      skinMap.value = art.skins[best];
      const mean = meta.skins[best];
      tint.copy(tone);
      skinMean.set(mean[0], mean[1], mean[2]);
      look.set(cut.style >= 0 ? meta.features[2 + cut.style] : 0.15, grooming.x, cut.scalp, meta.features[1]);
      paintPrints(decals, person, outfit);
      front.value = outfit.front ?? prints;
      fronted.value = Number(!!outfit.front);
      prints.needsUpdate = true;
      band.set(...headwear(dna));
      const strokes = closeUps ? planMarks(profile) : [];
      marked.value = Number(strokes.length > 0);
      if (strokes.length) {
        if (!marks.value) {
          const picture = document.createElement("canvas");
          picture.width = picture.height = MARKS;
          marks.value = new T.CanvasTexture(picture); // amounts, not colours, so no colour space
        }
        paintMarks((marks.value.image as HTMLCanvasElement).getContext("2d")!, strokes);
        marks.value.needsUpdate = true;
      }
      return cut.style;
    },
    /** Put the armband on, or pass it to somebody else. */
    captain(on: boolean) {
      armband.value = Number(on);
    },
    animate(time: number, offset: number, effort: number, fatigue: number, gasp: number, joy: boolean | number, upset: boolean | number, contact: number, smile = 0) {
      // Replay time and a per-player phase give independent blinks and
      // short glances without timers drifting when the match is paused.
      const blink = blinkAt(time, offset);
      body.breathe(time, offset, effort, fatigue);
      fixate(gaze, time, offset);
      feel(time, offset, blink, effort, fatigue, gasp, Number(joy), Number(upset), smile);
      // Retain marks from a fall through recovery. Clear the history on
      // substitutions and replay cuts instead of staining an earlier frame.
      const elapsed = time - lastTime;
      if (elapsed < 0 || elapsed > 1) grass = 0;
      grass = Math.max(contact, grass * Math.exp(-Math.max(0, elapsed) / 420));
      lastTime = time;
      const wear = Math.min(1, time / 5300);
      state.set(
        offset,
        effort,
        Math.min(1, fatigue * 0.6 + effort * 0.42 + wear * 0.35),
        Math.min(1, wear * (rain ? 0.91 : 0.58) + grass * 0.68),
      );
    },
    dispose() {
      prints.dispose();
      marks.value?.dispose();
      material.dispose();
    },
  };
}
export type AthleteSurface = ReturnType<typeof athleteSurface>;

// Surname and number on the back, and the number again on the shorts.
function paintPrints(canvas: HTMLCanvasElement, person: MatchPlayer | undefined, outfit: Outfit) {
  const g = canvas.getContext("2d")!;
  g.clearRect(0, 0, DECAL_W, DECAL_H);
  if (!person || outfit.official) return;
  const m = 640; // pixels a metre
  const number = String(person.number);
  g.fillStyle = readable(outfit.trim, outfit.shirt);
  g.textAlign = "center";
  g.textBaseline = "alphabetic";
  g.font = "900 29px sans-serif";
  g.letterSpacing = "2px";
  // Edged in the shirt's own colour, or a stripe in the print's colour would swallow it.
  g.strokeStyle = outfit.shirt;
  g.lineJoin = "round";
  g.lineWidth = 7;
  const name = person.name.split(" ").pop()!.toUpperCase();
  g.strokeText(name, 128, (0.5 - 0.395) * m, 0.3 * m);
  g.fillText(name, 128, (0.5 - 0.395) * m, 0.3 * m);
  g.letterSpacing = "0px";
  g.save();
  g.translate(128, (0.5 - 0.098) * m);
  g.scale(0.82, 1);
  g.font = "900 198px sans-serif";
  const max = 0.33 * m;
  g.lineWidth = 14;
  g.strokeText(number, 0, 0, max);
  g.fillText(number, 0, 0, max);
  g.restore();
  g.fillStyle = readable(outfit.trim, outfit.shorts);
  g.font = "900 60px sans-serif";
  g.fillText(number, 128, DECAL_H - 10, 0.12 * m);
}
