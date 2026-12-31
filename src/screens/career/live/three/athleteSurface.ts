import * as T from "three";
import { roundJoints, shadowMaterial } from "./skinning";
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
const BEARDS: Record<string, number> = { stubble: 1, beard: 2, chin_strap: 2, goatee: 3, moustache: 4 };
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
  const colours = Array.from({ length: 8 }, () => new T.Color());
  const style = new T.Vector4(); // pattern, gloves, official, rain
  const suit = { value: 0 };
  const sleeves = { value: 0 };
  // How clearly muscles and tendons show under the skin.
  const physique = { value: 1 },
    bodyHair = { value: 0 };
  // How loose the shirt and shorts are, and how deep their creases go.
  const fit = new T.Vector4(0, 0, 1, 1);
  const over = new T.Vector2(); // 1 where the socks cover the knees, and where a boot's collar covers the socks
  const bootDesign = { value: 0 },
    bootSecond = new T.Color();
  const armband = { value: 0 },
    armbandInk = new T.Color(),
    armbandCloth = new T.Color();
  const look = new T.Vector4(); // hair brightness, beard style, scalp cover, brow brightness
  const features = new T.Vector4(); // beard density, eye tilt, jaw length, hairline
  const skinMean = new T.Vector3();
  const gaze = new T.Vector2();
  const body = anatomy();
  const faceMix = new Float32Array(meta.faces.names.length); // how much of each expression
  const { grip } = body;
  const iris = new T.Color(),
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
  /** Mix the expressions. A player's own temper and the moment decide how joy and disappointment look on him. */
  const feel = (time: number, offset: number, blink: number, effort: number, fatigue: number, gasp: number, joy: number, upset: number) => {
    const { smoothstep } = T.MathUtils;
    const temper = 0.5 + 0.5 * Math.sin(offset * 7.3 + 1);
    const swell = 0.5 + 0.35 * Math.sin(time * 1.9 + offset * 3) + 0.15 * Math.sin(time * 4.3 + offset);
    const calm = Math.max(0, 1 - joy - upset);
    const laugh = joy * smoothstep(joy, 0.45, 0.9);
    const roar = laugh * smoothstep(temper + swell, 0.8, 1.5);
    const angry = upset * smoothstep(temper + 0.4 * swell, 0.5, 0.9);
    const disbelief = 0.7 * smoothstep(swell, 0.55, 0.85);
    const breath = 0.72 + 0.28 * Math.sin(time * (4 + 3 * effort) + offset);
    const strain = calm * smoothstep(effort, 0.75, 1) * (0.15 + 0.2 * temper);
    const tired = (calm - strain) * Math.min(1, 0.75 * gasp + 0.45 * fatigue + 0.3 * effort) * breath;
    const set = (name: string, much: number) => (faceMix[faces[name]] = much);
    set("smile", (joy - laugh) * 1.1);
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
  };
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
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, {
      motionState: { value: state },
      ...body.uniforms,
      bodyCentres: { value: body.centres },
      kitColours: { value: colours },
      kitStyle: { value: style },
      tracksuit: suit,
      longSleeves: sleeves,
      physique,
      bodyHair,
      fit: { value: fit },
      over: { value: over },
      bootDesign,
      bootSecond: { value: bootSecond },
      armband,
      armbandCloth: { value: armbandCloth },
      armbandInk: { value: armbandInk },
      look: { value: look },
      faceShape: { value: features },
      gaze: { value: gaze },
      ajar,
      faceMix: { value: faceMix },
      faceTable: { value: art.faces },
      hairColour: { value: hair },
      eyeColour: { value: iris },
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
      uniform vec4 motionState, kitStyle, look, faceShape, fit;
      uniform vec2 over, gaze;
      uniform float tracksuit, longSleeves, armband, physique;
      // Cover on the skin: 1 on the forearms in long sleeves or a tracksuit,
      // 2 on the legs in a tracksuit.
      float suitOn(vec3 b, float part, float hand){
        if(max(tracksuit,longSleeves)<.5||part>.5||hand>.5)return 0.;
        if(abs(b.x)>.13&&b.y<.42&&b.y>-.125)return 1.;
        return tracksuit>.5&&b.y<-.02&&abs(b.x)<.19?2.:0.;
      }
      // The captain's armband, on the left sleeve below the badge.
      float bandOn(vec3 b, float part, float sleeve){
        return armband*step(.5,part)*step(part,1.5)*step(.5,sleeve)*step(.13,b.x);
      }
    `;
    shader.vertexShader =
      varyings +
      `attribute float part, face;
      attribute vec4 detail;
      ${bodyLight}
      uniform sampler2D faceTable;
      uniform float faceMix[${faceMix.length}];
      vec3 faceMove=vec3(0.), faceTurn=vec3(0.);
      void feelFace(){
        if(face<.5)return;
        int i=int(face)-1;
        ivec2 at=ivec2(i%${FACE_ROW}*2,i/${FACE_ROW});
        for(int k=0;k<${faceMix.length};k++){
          if(faceMix[k]==0.)continue;
          ivec2 from=at+ivec2(0,k*${Math.ceil(meta.faces.count / FACE_ROW)});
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
      transformed+=faceMove;
      // Tilt the lids, brows and eyes together, and make the jaw longer or
      // shorter. bindPoint stays, so the iris and beard keep their place.
      if(position.y>.55 && position.z>.06 && (part<.5 || (part>4.5 && part<9.5))){
        float cheek=smoothstep(.06,.13,position.z);
        float eye=1.-smoothstep(.009,.032,abs(position.y-.684));
        transformed.y+=faceShape.y*eye*cheek*clamp((abs(position.x)-.03)*65.,-1.,1.);
        transformed.y+=faceShape.z*cheek*(1.-smoothstep(.575,.658,position.y));
      }
      bindPoint=position;
      bindFacing=normal.z;
      vSurfaceUv=uv;
      float cloth=step(.5,part)*step(part,2.5);
      float pulse=motionState.x+position.y*32.;
      float ripple=sin(pulse+position.x*21.)*.004+cos(pulse*1.36+position.z*47.)*.002;
      // objectNormal has already been skinned. Displace along the bind
      // normal here or turning to face the pitch turns the garment inside out.
      transformed+=normal*cloth*ripple*(.1+.6*motionState.y);
      // Tracksuit sleeves and trousers sit a little off the skin and socks.
      // Trousers hang loose from the shorts hem and narrow to the ankle;
      // a long sleeve carries on from inside the shirt's own short one.
      float suitPart=suitOn(position,part,detail.y);
      float loose=mix(.012,.024,smoothstep(-.83,-.34,position.y));
      float socks=step(2.5,part)*step(part,3.5);
      // Socks already sit about 7 mm proud of the skin.
      float suit=suitPart<.5?tracksuit*socks*max(loose-.0075,.003):
        suitPart<1.5?mix(.006,.0095,smoothstep(-.03,.10,position.y))*(1.-smoothstep(.292,.318,position.y)):loose;
      transformed+=normal*suit;
      // No cuff above the elbow: draw the short sleeve in, until the long one comes out of it.
      float hem=max(tracksuit,longSleeves)*step(.5,part)*step(part,1.5)*smoothstep(.45,.55,detail.y)*(1.-smoothstep(.272,.312,position.y));
      transformed-=normal*.010*hem;
      if(part>.5&&part<2.5){
        // A tight fit is shorter, but skin must not come through at its hems.
        // A loose short sleeve has to fit inside the long one too.
        float shorts=step(1.5,part);
        vec2 middle=mix(vec2(.197,.022),vec2(.112,.012),shorts)*vec2(sign(position.x),1.);
        float room=mix(.007*max(0.,-fit.x)*detail.y*(1.-smoothstep(.29,.35,position.y))-.013*max(0.,fit.x)*hem,.007*max(0.,-fit.y)*(1.-smoothstep(-.20,-.12,position.y)),shorts);
        transformed.xz+=normalize(position.xz-middle)*room;
        // The waistband stays inside the shirt when a player lunges or bends.
        transformed.xz-=(transformed.xz-vec2(0.,.02))*.19*shorts*(1.-tracksuit)*smoothstep(.024,.068,position.y);
      }
      // Whatever lies underneath is drawn in, or it would come through the
      // coarser cloth of a distant player.
      if(tracksuit<.5&&position.y<-.15&&abs(position.x)<.25){
        float hemline=-.306-.032*fit.y;
        float covered=part<.5?.006*(1.-detail.y)*max(smoothstep(hemline+.004,hemline+.022,position.y),
            over.x*smoothstep(-.368,-.378,position.y)):
          part>2.5&&part<3.5?.004*over.y*(1.-detail.y)*smoothstep(-.822,-.830,position.y):0.;
        transformed-=normal*covered;
      }
      // So is the upper arm inside a sleeve that lies on it when the arm is raised.
      if(part<.5&&detail.y<.5&&abs(position.x)>.13)transformed-=normal*.007*smoothstep(.292,.314,position.y)*(1.-smoothstep(.44,.48,position.y));
      // And the slope of the neck under the shirt, beside the collar.
      if(part<.5&&position.y>.44&&position.y<.565)transformed-=normal*.009*smoothstep(.058,.078,abs(position.x))*(1.-smoothstep(.13,.17,abs(position.x)));
      transformed+=normal*.004*bandOn(position,part,detail.y)*step(abs(position.y-.335),.024);
      // Trousers are the shorts, the thighs and the socks in one: draw all three
      // to one round leg, and let each go under the next where they meet.
      if(tracksuit>.5&&(suitPart>1.5||socks>.5||(part>1.5&&part<2.5))){
        float calf=1.-smoothstep(-.78,-.46,position.y);
        float seat=smoothstep(-.45,-.29,position.y); // as wide as the shorts at the top
        vec2 centre=vec2(sign(position.x)*(.11+.01*calf-.018*seat),.014*seat-.022*calf);
        vec2 dir=normalize(transformed.xz-centre+vec2(.0001));
        float ankle=1.-smoothstep(-.87,-.64,position.y);
        vec2 radius=mix(vec2(.084,.096)+.010*seat,vec2(.053,.056),ankle);
        float under=part>1.5&&part<2.5?smoothstep(-.268,-.298,position.y):
          socks>.5?smoothstep(-.505,-.480,position.y):max(smoothstep(-.505,-.525,position.y),smoothstep(-.285,-.262,position.y));
        float amount=socks>.5||suitPart>1.5?.80*smoothstep(-.91,-.84,position.y):smoothstep(-.20,-.29,position.y);
        transformed.xz=mix(transformed.xz,centre+dir*radius,amount)-dir*.007*under;
      }
    `,
        );
    shader.vertexShader = "#define KIT_PARTS\n" + roundJoints(deformAthlete(shader.vertexShader));
    shader.fragmentShader =
      varyings +
      `
      uniform vec3 kitColours[8];
      uniform float bodyHair, bootDesign;
      uniform vec3 bootSecond, eyeColour, hairColour, beardColour, skinTint, skinMean, armbandCloth, armbandInk;
      uniform sampler2D skinMap, features, prints, front, kitRelief;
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
      float hung=0.;
      // How a shirt or a pair of shorts hangs on this player, in metres above the cloth: creases
      // that run from the armpits to the waist, and folds that stack up where the cloth gathers.
      // The second number is how open to the light the spot is, about 1.
      vec2 drape(vec3 b, float shorts){
        float ax=abs(b.x),who=skinMean.r*37.+look.w*91.+floor(b.x+1.)*13.+step(0.,b.z)*29.;
        vec2 pull=shorts>.5?vec2(ax*.97-b.y*.24,b.y):vec2(ax*.92+b.y*.39,b.y*.92-ax*.39);
        float n=mottle(vec3(pull.x*21.+4.*mottle(vec3(pull*9.,who)),pull.y*6.,b.z*9.+who));
        float m=mottle(vec3(ax*9.+who,b.y*31.+ax*11.,b.z*8.));
        float crease=1.-abs(2.*n-1.),stack=1.-abs(2.*m-1.);
        crease*=crease;
        stack*=stack;
        if(shorts>.5){
          float low=smoothstep(.09,-.03,b.y);
          return vec2(.0084*crease*low,1.+.42*low*(crease-.55));
        }
        float hang=mix(.30,1.,smoothstep(.40,.16,b.y)),gather=smoothstep(.25,.06,b.y);
        return vec2(.0105*crease*hang+.0088*stack*gather,1.+.40*hang*(crease-.55)+.30*gather*(stack-.55));
      }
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
        float beardStyle=look.y, mask=vDetail.z, mouth=b.y-${mouthY.toFixed(4)};
        // Beards stop below the cheekbones; the moustache sits on the upper lip.
        mask*=mix(smoothstep(.05,.012,mouth),1.,smoothstep(.035,.02,abs(b.x))*step(mouth,.03));
        mask*=beardStyle<.5?0.:beardStyle<1.5?.38:beardStyle<2.5?.86:beardStyle<3.5?smoothstep(.04,.022,abs(b.x))*step(mouth,.01):
          smoothstep(.045,.03,abs(b.x))*smoothstep(.0,.006,mouth)*smoothstep(.03,.018,mouth);
        // Feather the growth at the cheeks and around the corners of the mouth.
        float lip=length(vec2(b.x*.61,mouth));
        mask*=smoothstep(.010,.017,lip)*smoothstep(.536,.578,b.y);
        if(beardStyle>2.5 && beardStyle<3.5)mask*=smoothstep(.011,-.004,mouth);
        mask*=smoothstep(-.014,.006,mouth+.035+ax*.24);
        float lips=1.-smoothstep(.008,.014,length(vec2(b.x*.44,mouth)));
        col*=mix(vec3(1.),mix(vec3(.90,.80,.80),vec3(.90,.73,.73),fair),lips*step(.14,b.z));
        // Even a clean shave leaves a cool shadow of the beard.
        float shaven=vDetail.z*smoothstep(.05,.012,mouth)*smoothstep(.010,.017,lip)*smoothstep(.536,.578,b.y);
        mask*=1.-smoothstep(.020,.040,mouth+.32*ax-.009);
        float stubble=clamp(mask*(.96+noise*.27)*faceShape.x,0.,1.);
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
          if(near>0.){
            float blotch=.6*mottle(b*88.)+.4*mottle(b*231.+17.)-.5;
            col*=1.+near*blotch*mix(vec3(.30),vec3(.12,.34,.36),fair);
          }
          // Sweat and oil gather on the forehead, the nose and the cheekbones.
          vec2 brow=vec2(b.x/.045,(b.y-.722)/.018),bone=vec2((ax-.046)/.018,(b.y-.668)/.010);
          oil=step(.10,b.z)*clamp(exp(-dot(nose,nose)*.5)+.8*exp(-dot(brow,brow))+.6*exp(-dot(bone,bone)),0.,1.);
        }
        #endif
        col=mix(col,beardColour*(.82+noise*.35),stubble);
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
          if(suit<1.5)col*=1.-.24*smoothstep(.04,.05,-b.y);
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
          col=mix(col,print.rgb,step(abs(b.x),.2)*print.a*smoothstep(.15,.35,-bindFacing));
        }else if(p<1.5&&fronted>.5){
          // The kit's shared picture: the chest, and the badge on the left sleeve below it.
          vec2 chest=vec2(b.x/${CHEST.width.toFixed(4)}+.5,(b.y-${CHEST.bottom.toFixed(4)})/${CHEST.height.toFixed(4)});
          vec2 badge=vec2(.5-(b.z-${SLEEVE.z.toFixed(4)})/${SLEEVE.width.toFixed(4)},(b.y-${SLEEVE.y.toFixed(4)})/${SLEEVE.height.toFixed(4)}+.5);
          vec2 at=clamp(sleeve>.5?badge:chest,0.,1.);
          vec2 inside=step(abs((sleeve>.5?badge:chest)-.5),vec2(.499));
          float shown=inside.x*inside.y*(sleeve>.5?step(.2,b.x):smoothstep(.15,.35,bindFacing));
          vec4 print=texture2D(front,sleeve>.5?at*vec2(${(SLEEVE.width / CHEST.width).toFixed(4)},${(SLEEVE.height / CHEST.width).toFixed(4)}):vec2(at.x,mix(${(1 - CHEST.height / CHEST.width).toFixed(4)},1.,at.y)));
          col=mix(col,print.rgb,shown*print.a);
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
          col=mix(col,print.rgb,inside.x*inside.y*print.a*smoothstep(.15,.35,bindFacing));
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
          if(p<6.5)col=mix(skinTint*.62,col,smoothstep(.15,.72,t.a));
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
          // The two eye meshes share an atlas but have separate bind-space centres.
          vec2 e=vec2(b.x-sign(b.x)*.0302,b.y-.6834)-gaze;
          float r=length(e);
          float lid=1.-.52*smoothstep(.681,.688,b.y);
          // The white of an eye is grey, pink at the corners, and lies in the shade of the lid.
          vec3 sclera=vec3(.30,.265,.24)*lid*(1.-vec3(.38,.52,.54)*smoothstep(.006,.014,abs(e.x)));
          float spokes=sin(atan(e.y,e.x+.000001)*32.+r*1280.);
          vec3 iris=eyeColour*(.86+.22*noise+.18*closeUp*spokes)*lid;
          iris*=1.-.66*smoothstep(.0045,.006,r);
          float pupil=smoothstep(.0021,.003,r);
          col=mix(sclera,mix(vec3(.006,.004,.003),iris,pupil),stripe(r,.0061));
          float aa=clamp(texel*.38,.00012,.002);
          float catchlight=1.-smoothstep(.00062-aa,.0009+aa,length(e-vec2(.002,.0018)));
          glint=catchlight*min(1.,.0011/aa)*(1.-smoothstep(.004,.008,texel));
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
      if(p>.5&&p<2.5&&vDetail.y<.5&&tracksuit<.5){
        vec2 folds=drape(b,step(1.5,p));
        float near=1.-smoothstep(.004,.014,texel);
        hung=folds.x*near;
        col*=clamp(mix(1.,folds.y,near),.60,1.14);
      }
      #endif
      else if(p<.5)col*=1.+(relief.b*4.-3.)*vec3(.21,.36,.42);
      diffuseColor.rgb=col;
      float filth=motionState.w*(1.-smoothstep(-.87,-.20,b.y))*(1.-soft);
      vec2 kitUV=b.xy+b.z*vec2(.51,.29);
      float mud=sin(kitUV.x*87.+cos(kitUV.y*83.))*cos(kitUV.y*33.)+.38*sin(kitUV.x*273.-kitUV.y*201.);
      // Fine heather and warp yarns, filtered to the current pixel size.
      #ifdef FOLDS
      if(cloth>.5 && texel<.009){
        float thread=grain(floor(kitUV*vec2(350.,160.)))-.5;
        float twill=sin(850.*(kitUV.x+kitUV.y*.53));
        float fade=1.-smoothstep(.002,.009,texel);
        diffuseColor.rgb*=1.+fade*(.15*thread+.049*twill);
      }
      #endif
      diffuseColor.rgb*=1.-.13*cloth*wetness;
      diffuseColor.rgb=mix(diffuseColor.rgb,vec3(.118,.069,.032),filth*smoothstep(.34,1.12,mud));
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
      outgoingLight+=vec3(glint*.53);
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
        if(hung>0.){
          float h=hung*(p<1.5?fit.x:1.);
          vec3 r1=cross(dpy,normal),r2=cross(normal,dpx);
          float det=dot(dpx,r1);
          normal=normalize(abs(det)*normal-sign(det)*(dFdx(h)*r1+dFdy(h)*r2));
        }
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
      float fine=flesh*(1.-smoothstep(.00025,.0011,texel));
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
        if((tracksuit>.5&&p!=1.)||(longSleeves>.5&&p<.5)){
          float joints=1.-smoothstep(.02,.15,min(abs(b.y+.46),abs(b.y-.18)));
          h+=.0013*(.12+.88*joints)*sin(106.*b.y+2.6*sin(33.*b.x+14.*b.z));
        }
        h*=zoom;
        vec3 r1=cross(dpy,normal), r2=cross(normal,dpx);
        float det=dot(dpx,r1);
        vec3 grad=sign(det)*(dFdx(h)*r1+dFdy(h)*r2);
        normal=normalize(abs(det)*normal-grad);
      }
      #endif
    `,
        )
        .replace(
          "#include <roughnessmap_fragment>",
          `
      #include <roughnessmap_fragment>
      roughnessFactor=skin>.5?mix(.56,.40,oil)+noise*.09:boot>.5?.39:soft>.5?.80:p>4.5?.25:.88;
      roughnessFactor=clamp(roughnessFactor-wetness*(.13+.19*skin+.12*boot)+filth*.18,.2,.97);`,
        )
        .replace(
          "#include <lights_physical_fragment>",
          `
      #include <lights_physical_fragment>
      // Knitted fabric catches the light at grazing angles; boots are glossy.
      material.sheenColor=cloth*mix(diffuseColor.rgb,vec3(1.),.11)*(1.-.5*wetness);
      material.clearcoat=boot*.32+skin*wetness*.25+(p==5.?.34:0.);
      if(skin>.5)material.specularColor*=.72+.3*oil;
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
      const depth = shadowMaterial(body.uniforms);
      material.addEventListener("dispose", () => depth.dispose());
      mesh.customDepthMaterial = depth;
      // Sample the final skeleton, including IK, walkouts and photo poses.
      mesh.onBeforeShadow = () => body.pose(mesh.skeleton.bones);
      mesh.onBeforeRender = (_renderer, _scene, camera) => body.pose(mesh.skeleton.bones, camera.matrixWorldInverse);
    },
    grip,
    /** The hair style this player wears, for the geometry. */
    dress(person: MatchPlayer | undefined, profile: Identity, outfit: Outfit, wear?: Wear, choice: KitChoice = PLAIN) {
      body.fit(profile);
      const cut = hairCut(textures, profile);
      const { shirt, trim, pattern, shorts, socks, keeper, official } = outfit;
      // Staff wear plain dark trainers; players their own boots.
      const [boot, second, sole] = official || (outfit.tracksuit && !person) ? PLAIN.colours : choice.colours;
      bootSecond.set(second);
      bootDesign.value = choice.design;
      over.set(Number(choice.socks === SOCKS.high), Number(choice.boots === BOOTS.collared));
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
      const beardStyle = BEARDS[profile.a.facial_hair ?? ""] ?? (profile.a.moustache && profile.a.moustache !== "none" ? 4 : 0);
      look.set(cut.style >= 0 ? meta.features[2 + cut.style] : 0.15, beardStyle, cut.scalp, meta.features[1]);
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
    animate(time: number, offset: number, effort: number, fatigue: number, gasp: number, joy: boolean | number, upset: boolean | number, contact: number) {
      // Replay time and a per-player phase give independent blinks and
      // short glances without timers drifting when the match is paused.
      const cycle = 3.3 + 0.8 * Math.sin(3.7 * offset);
      const phase = (time + offset * 1.91) % cycle;
      const blink = T.MathUtils.smoothstep(phase, 0, 0.072) * (1 - T.MathUtils.smoothstep(phase, 0.085, 0.19));
      const glance = Math.tanh(5 * Math.sin(time * 1.16 + offset * 4));
      body.breathe(time, offset, effort, fatigue);
      gaze.set(0.0015 * glance * Math.cos(offset + time * 0.61), 0.00065 * Math.sin(time * 1.43 + offset));
      feel(time, offset, blink, effort, fatigue, gasp, Number(joy), Number(upset));
      const wear = Math.min(1, time / 5300);
      state.set(
        time * 9 + offset,
        effort,
        Math.min(1, fatigue * 0.6 + effort * 0.42 + wear * 0.35),
        Math.min(1, wear * (rain ? 0.91 : 0.58) + contact * 0.42),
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
