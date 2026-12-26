import * as T from "three";
import type { MatchPlayer } from "../../../../types";
import type { KitPattern } from "../../../../components/Kit";
import { hairCut, type AthleteArt } from "./athleteModel";
import { CHEST, readable, SLEEVE } from "./brand";
import type { Identity } from "./identity";
import type { Budget } from "./quality";
import { headwear, MARKS, markShader, paintMarks, planMarks } from "./skinMarks";
import { armbandColour, type Wear } from "./coldWear";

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
  const armband = { value: 0 },
    armbandInk = new T.Color(),
    armbandCloth = new T.Color();
  const look = new T.Vector4(); // hair brightness, beard style, scalp cover, brow brightness
  const features = new T.Vector4(); // beard density, eye tilt, jaw length, hairline
  const skinMean = new T.Vector3();
  const expression = new T.Vector4(); // blink, horizontal gaze, vertical gaze, mouth opening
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
      kitColours: { value: colours },
      kitStyle: { value: style },
      tracksuit: suit,
      longSleeves: sleeves,
      armband,
      armbandCloth: { value: armbandCloth },
      armbandInk: { value: armbandInk },
      look: { value: look },
      faceShape: { value: features },
      expression: { value: expression },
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
    });
    const varyings = `${budget.detail > 0 ? "#define FOLDS" : ""}
      varying float vPart;
      varying vec4 vDetail;
      varying vec3 bindPoint;
      varying float bindFacing;
      varying vec2 vSurfaceUv;
      uniform vec4 motionState, kitStyle, look, faceShape, expression;
      uniform float tracksuit, longSleeves, armband;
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
      "attribute float part;\nattribute vec4 detail;\n" +
      shader.vertexShader
        .replace(
          "#include <beginnormal_vertex>",
          `
        #include <beginnormal_vertex>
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
      // Warp both lids, brows and eyes together, before skinning. Keep
      // bindPoint fixed so the iris and beard stay attached to the face.
      if(position.y>.55 && position.z>.06 && (part<.5 || (part>4.5 && part<6.5))){
        float cheek=smoothstep(.06,.13,position.z);
        float eye=1.-smoothstep(.009,.032,abs(position.y-.684));
        transformed.y+=faceShape.y*eye*cheek*clamp((abs(position.x)-.03)*65.,-1.,1.);
        transformed.y+=faceShape.z*cheek*(1.-smoothstep(.575,.658,position.y));
        if(part<.5){
          // Draw the upper lid down over the globe. A slight forward arc
          // keeps the iris behind the moving lids at the peak of a blink.
          vec2 socket=vec2(abs(position.x)-.0305,position.y-.682);
          float lid=(1.-smoothstep(.009,.018,abs(socket.x)))*
            (1.-smoothstep(.005,.013,abs(socket.y)))*smoothstep(.14,.146,position.z);
          float close=lid*expression.x;
          transformed.y+=close*(.0018-.0082*smoothstep(-.002,.003,socket.y));
          transformed.z+=close*.002;
          float lip=(1.-smoothstep(.017,.041,abs(position.x)))*smoothstep(.12,.146,position.z);
          transformed.y-=expression.w*lip*(1.-smoothstep(.608,.614,position.y));
        }
      }
      bindPoint=position;
      bindFacing=normal.z;
      vSurfaceUv=uv;
      float cloth=step(.5,part)*step(part,2.5);
      float pulse=motionState.x+position.y*32.;
      float ripple=sin(pulse+position.x*21.)*.004+cos(pulse*1.36+position.z*47.)*.002;
      // objectNormal has already been skinned. Displace along the bind
      // normal here or turning to face the pitch turns the garment inside out.
      transformed+=normal*cloth*ripple*(.18+motionState.y);
      // Tracksuit sleeves and trousers sit a little off the skin and socks.
      // Trousers hang loose from the shorts hem and narrow to the ankle;
      // sleeves stay on the skin under the shirt's own short sleeve.
      float suitPart=suitOn(position,part,detail.y);
      float loose=mix(.012,.024,smoothstep(-.83,-.34,position.y));
      float socks=step(2.5,part)*step(part,3.5);
      // Socks already sit about 6 mm proud of the skin.
      float suit=suitPart<.5?tracksuit*socks*max(loose-.006,.003):
        suitPart<1.5?mix(.013,.021,longSleeves*smoothstep(.12,.26,position.y))*(1.-smoothstep(.24,.33,position.y))*(1.-smoothstep(.08,.48,detail.y)):loose;
      transformed+=normal*suit;
      // A long sleeve has no hem above the elbow: draw the short one in to meet it.
      float hem=longSleeves*step(.5,part)*step(part,1.5)*smoothstep(.45,.55,detail.y)*(1.-smoothstep(.27,.35,position.y));
      transformed-=normal*.011*hem;
      transformed+=normal*.004*bandOn(position,part,detail.y)*step(abs(position.y-.335),.024);
      if(suitPart>1.5||tracksuit*socks>.5){
        // Carry the fabric across the knee, then taper into the trainer.
        float calf=1.-smoothstep(-.78,-.46,position.y);
        vec2 centre=vec2(sign(position.x)*(.11+.01*calf),-.022*calf);
        vec2 dir=transformed.xz-centre;
        float ankle=1.-smoothstep(-.87,-.64,position.y);
        vec2 radius=mix(vec2(.084,.096),vec2(.053,.056),ankle);
        vec2 silhouette=centre+normalize(dir+vec2(.0001))*radius;
        transformed.xz=mix(transformed.xz,silhouette,.76*smoothstep(-.91,-.84,position.y));
      }
      // Under a tracksuit the roomy shorts legs taper in towards each thigh,
      // so the flared hem tucks inside the trousers instead of sticking out.
      if(tracksuit>.5&&part>1.5&&part<2.5){
        vec2 axis=vec2(sign(position.x)*.11,.02);
        // Only below where the trousers begin, and most at the front flap.
        transformed.xz=axis+(transformed.xz-axis)*(1.-vec2(.24,.34)*(1.-smoothstep(-.32,-.14,position.y)));
      }
    `,
        );
    shader.fragmentShader =
      varyings +
      `
      uniform vec3 kitColours[8];
      uniform vec3 eyeColour, hairColour, beardColour, skinTint, skinMean, armbandCloth, armbandInk;
      uniform sampler2D skinMap, features, prints, front;
      uniform float fronted;
      uniform vec2 headwear;
      ${markShader}
      float lum(vec3 c){return dot(c,vec3(.3,.59,.11));}
      // Subpixel piping and stitching should disappear smoothly in wide shots.
      float stripe(float d, float r){
        float aa=max(.00025,fwidth(d)*.6);
        return (1.-smoothstep(r-aa,r+aa,abs(d)))*min(1.,r/aa);
      }
      float grain(vec2 st){
        vec3 v=fract(vec3(st.xyx)*vec3(.1031,.103,.0973));
        v+=dot(v,v.yzx+33.33);
        return fract((v.x+v.y)*v.z);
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
      float cloth=0., boot=0., skin=0., soft=0., glint=0.;
      vec3 b=bindPoint;
      float wetness=clamp(kitStyle.w*.82+motionState.z*.72,0.,1.);
      float ax=abs(b.x);
      float texel=length(fwidth(b));
      float closeUp=1.-smoothstep(.0015,.006,texel);
      float noise=closeUp<.001?0.:(grain(floor((b.xy+b.z*vec2(.64,.29))*1120.))-.5)*closeUp;
      vec3 col;
      if(p<.5){
        // Skin: the texture closest in tone, brought to the player's
        // brightness, keeping most of its living hue (lips, cheeks, veins);
        // the flat portrait tones alone read grey under stadium light.
        vec3 t=texture2D(skinMap,vSurfaceUv).rgb;
        vec3 ratio=t/skinMean;
        col=mix(t*lum(skinTint)/lum(skinMean),skinTint*mix(vec3(lum(t)/lum(skinMean)),ratio,.3),.35);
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
        col*=mix(vec3(1.),vec3(1.02,.83,.85),lips*step(.14,b.z));
        mask*=1.-smoothstep(.020,.040,mouth+.32*ax-.009);
        float stubble=clamp(mask*(.96+noise*.27)*faceShape.x,0.,1.);
        // Keep hue through highlights and let dark complexions retain
        // indirect light in the shade of the roof.
        col*=mix(1.14,.91,smoothstep(.025,.46,lum(skinTint)))*(1.+noise*.085);
        col=mix(col,beardColour*(.82+noise*.35),stubble);
        float temples=smoothstep(.022,.064,ax);
        float edge=.736+faceShape.w+.012*temples-.074*(1.-smoothstep(.015,.14,b.z))+.002*sin(92.*b.x);
        float root=grain(floor((b.xy+b.zy*.37)*438.))-.5;
        float crop=smoothstep(edge-.009,edge+.006,b.y+root*.005*closeUp);
        col=mix(col,hairColour*(1.+noise*.7),crop*look.z*smoothstep(.62,.682,b.y));
        // Contact shading at the socket, nostrils and below the jaw.
        vec2 eye=vec2((ax-.031)/.024,(b.y-.683)/.013);
        col*=1.-.10*exp(-dot(eye,eye))*step(.11,b.z);
        // Warm cheeks, softer temples and a fine, broken hairline.
        vec2 cheek=vec2((ax-.043)/.028,(b.y-.655)/.018);
        col*=vec3(1.)+vec3(.07,-.042,-.032)*exp(-dot(cheek,cheek))*step(.108,b.z);
        col*=1.-.24*smoothstep(.518,.563,b.y)*(1.-smoothstep(.564,.594,b.y))*smoothstep(.018,.105,b.z);
        float glove=kitStyle.y*smoothstep(.45,.55,vDetail.y);
        col=mix(col,kitColours[7],glove);
        skin=1.-glove;
        cloth=glove*.6;
        float suit=suitOn(b,0.,vDetail.y);
        if(suit>.5){
          // Sleeves in the jacket colour with a trim cuff; trousers in the shorts colour.
          col=suit<1.5?mix(kitColours[0]*.88,kitColours[2],stripe(b.y+.048,.004)):kitColours[3];
          // A shirt's long sleeves carry its pattern down to a trim cuff.
          if(tracksuit<.5)col=mix(mix(kitColours[0],kitColours[1],pattern(b,1.))*.9,kitColours[2],1.-smoothstep(-.052,-.049,b.y));
          if(suit<1.5)col*=1.-.24*smoothstep(.04,.05,-b.y);
          skin=0.;
          cloth=1.;
        }
      }else if(p<2.5){
        cloth=1.;
        float sleeve=smoothstep(.08,.92,vDetail.y);
        col=p<1.5?mix(kitColours[0],kitColours[1],pattern(b,sleeve)):kitColours[3];
        // Collar and cuff bands in the trim colour.
        float band=(1.-smoothstep(.22,.28,vDetail.x))*(1.-max(tracksuit,longSleeves)*sleeve);
        if(p<1.5){
          // Raglan seams, shaded side panels and knitted double-edge trim.
          float line=ax-.080-(.538-b.y)*.66;
          float raglan=1.-smoothstep(.15,.19,ax);
          float shoulder=smoothstep(.32,.46,b.y)*raglan;
          float side=smoothstep(.120,.169,ax+.019*sin(b.y*8.))*(1.-sleeve);
          col*=1.-.23*side-.18*smoothstep(-.003,.006,line)*shoulder;
          float tape=stripe(line,.0017)*shoulder*smoothstep(.36,.44,vDetail.x);
          float piping=stripe(ax-.142+.014*sin(8.*b.y),.002)*(1.-smoothstep(.25,.35,b.y))*(1.-sleeve);
          float rib=stripe(vDetail.x-.374,.034)*(1.-max(tracksuit,longSleeves)*sleeve);
          col=mix(col,kitColours[2],max(max(tape*.85,piping),max(band,rib)));
          float hem=stripe(b.y-.001,.0012);
          col*=1.-.24*hem;
          // Tonal chevrons knitted into the chest and carried around the back.
          float weave=sin(226.*(b.y+.36*ax));
          col*=1.+.07*weave*(1.-smoothstep(.003,.012,texel))*(1.-sleeve)*(1.-band);
        }else if(tracksuit<.5){
          float seam=b.z-.016-.024*sin(b.y*8.);
          float side=smoothstep(.135,.168,ax);
          col*=1.-.21*side;
          col=mix(col,kitColours[2],side*max(stripe(seam,.006),stripe(seam+.014,.0018)));
          col=mix(col,kitColours[2],stripe(b.y+.313,.0025)*smoothstep(.067,.156,ax));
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
        float welt=max(stripe(b.y+.54,.009),stripe(b.y+.561,.0035));
        col=tracksuit>.5?kitColours[3]:mix(kitColours[4],kitColours[2],welt);
        col*=1.-.20*smoothstep(-.541,-.513,b.y)*(1.-tracksuit);
      }else if(p<4.5){
        boot=1.;
        // Moulded outsole, reinforced heel and a pair of swept side stripes.
        float u=b.z, h=b.y+.967-.006*smoothstep(.168,.21,u);
        float seam=h-.012-.005*smoothstep(.108,.18,u);
        float outsole=1.-smoothstep(.014,.019,h);
        float edge=smoothstep(.023,.037,abs(ax-.115));
        float heel=1.-smoothstep(-.032,-.026,u-.56*h);
        float mark=stripe(h-.021-.34*(.137-u),.006)*smoothstep(.0,.085,u);
        mark+=stripe(h-.014-.34*(.118-u),.0025);
        mark*=edge*smoothstep(.005,.039,u)*(1.-smoothstep(.122,.154,u));
        float collar=smoothstep(.058,.077,h)*(1.-smoothstep(.022,.061,u));
        col=mix(kitColours[5],kitColours[6],max(max(outsole,collar),max(heel*.36,clamp(mark,0.,1.))));
        col*=1.-.32*stripe(seam-.008,.0009);
        col*=1.-.18*stripe(u-.156+.42*abs(ax-.115),.0014);
        if(vDetail.y>.2)col=kitColours[6]*(vDetail.y>.6?1.:.65);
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
          vec2 e=vec2(b.x-sign(b.x)*.0302,b.y-.6834)-expression.yz;
          float r=length(e);
          float lid=1.-.52*smoothstep(.681,.688,b.y);
          vec3 sclera=vec3(.42,.38,.35)*lid*(1.-.38*smoothstep(.007,.015,abs(e.x)));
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
        .replace("#include <opaque_fragment>", "outgoingLight+=vec3(glint*.53);\n#include <opaque_fragment>")
        .replace(
          "#include <normal_fragment_maps>",
          `
      #include <normal_fragment_maps>
      if(p>=10. && p<=14. && !gl_FrontFacing)normal=-normal;
      #ifdef FOLDS
      // Drape folds on the shirt and shorts, rings on the sleeves and a fine
      // knit, bump-mapped in bind space. They fade out before they alias.
      float zoom=1.-smoothstep(.007,.02,texel);
      if(cloth*zoom>.01&&(p>.5||max(tracksuit,longSleeves)>.5)){
        float sleeve=smoothstep(.05,.95,vDetail.y)*step(p,1.5);
        float torso=step(.5,p)*step(p,1.5)*(1.-sleeve);
        float shorts=step(1.5,p)*step(p,2.5);
        float h=torso*(.005*(.3+.7*(1.-smoothstep(-.06,.32,b.y)))*sin(46.*(b.x+.035*sin(b.y*9.+b.x*7.)))
          +.0018*sin(31.*b.y+3.*sin(b.x*19.))*(1.-smoothstep(-.05,.15,b.y)));
        h+=sleeve*.0022*sin(62.*(b.y+.025*sin(b.z*38.+b.x*27.)));
        h+=shorts*.0038*(.4+.6*(1.-smoothstep(-.28,-.12,b.y)))*sin(52.*(b.x+.4*b.z+.03*sin(b.y*14.)));
        float knit=1.-smoothstep(.0006,.0016,texel);
        h+=torso*.0024*sin(108.*b.y+sin(b.x*20.+b.y*9.)*2.7+.6)*(1.-smoothstep(.025,.25,b.y));
        h+=step(2.5,p)*(.00023*sin(880.*(b.x+b.z*.73))*closeUp+.0007*sin(200.*b.y)*(1.-smoothstep(-.88,-.72,b.y)));
        h+=knit*.00018*abs(sin(b.x*1700.+abs(sin(b.y*1700.))*1.5));
        if((tracksuit>.5&&p!=1.)||(longSleeves>.5&&p<.5)){
          float joints=1.-smoothstep(.02,.15,min(abs(b.y+.46),abs(b.y-.18)));
          h+=.0019*(.18+.82*joints)*sin(106.*b.y+2.6*sin(33.*b.x+14.*b.z));
        }
        h*=zoom;
        vec3 sp=-vViewPosition, dpx=dFdx(sp), dpy=dFdy(sp);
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
      roughnessFactor=skin>.5?.60+noise*.09:boot>.5?.39:soft>.5?.80:p>4.5?.25:.88;
      roughnessFactor=clamp(roughnessFactor-wetness*(.13+.19*skin+.12*boot)+filth*.18,.2,.97);`,
        )
        .replace(
          "#include <lights_physical_fragment>",
          `
      #include <lights_physical_fragment>
      // Knitted fabric catches the light at grazing angles; boots are glossy.
      material.sheenColor=cloth*mix(diffuseColor.rgb,vec3(1.),.11)*(1.-.5*wetness);
      material.clearcoat=boot*.32+skin*wetness*.25+(p==5.?.34:0.);
      if(skin>.5)material.specularColor*=.64;
    `,
        );
  };
  const textures = art.meta.hairStyles;
  return {
    material,
    /** The hair style this player wears, for the geometry. */
    dress(person: MatchPlayer | undefined, profile: Identity, outfit: Outfit, wear?: Wear) {
      const cut = hairCut(textures, profile);
      const { shirt, trim, pattern, shorts, socks, keeper, official } = outfit;
      // Staff wear plain dark trainers; players their own boots.
      const boot = official || (outfit.tracksuit && !person) ? "#111111" : profile.boot;
      const sole = new T.Color(boot).getHSL({ h: 0, s: 0, l: 0 }).l > 0.55 ? "#1a1a1a" : "#f2f2f2";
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
    animate(time: number, offset: number, effort: number, fatigue: number, gasp: number, joy: boolean, _upset: boolean, contact: number) {
      // Replay time and a per-player phase give independent blinks and
      // short glances without timers drifting when the match is paused.
      const cycle = 3.3 + 0.8 * Math.sin(3.7 * offset);
      const phase = (time + offset * 1.91) % cycle;
      const blink = T.MathUtils.smoothstep(phase, 0, 0.072) * (1 - T.MathUtils.smoothstep(phase, 0.085, 0.19));
      const glance = Math.tanh(5 * Math.sin(time * 1.16 + offset * 4));
      expression.set(
        blink,
        0.0015 * glance * Math.cos(offset + time * 0.61),
        0.00065 * Math.sin(time * 1.43 + offset),
        Math.min(0.004, Math.max(0, gasp * 0.002 + (joy ? 0.002 : 0) + effort * 0.001)),
      );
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
  g.fillText(person.name.split(" ").pop()!.toUpperCase(), 128, (0.5 - 0.395) * m, 0.3 * m);
  g.letterSpacing = "0px";
  g.save();
  g.translate(128, (0.5 - 0.098) * m);
  g.scale(0.82, 1);
  g.font = "900 198px sans-serif";
  const max = 0.33 * m;
  g.strokeStyle = outfit.shirt;
  g.lineWidth = 6;
  g.strokeText(number, 0, 0, max);
  g.fillText(number, 0, 0, max);
  g.restore();
  g.fillStyle = readable(outfit.trim, outfit.shorts);
  g.font = "900 60px sans-serif";
  g.fillText(number, 128, DECAL_H - 10, 0.12 * m);
}
