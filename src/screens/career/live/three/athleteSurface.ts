import * as T from "three";
import type { MatchPlayer } from "../../../../types";
import type { KitPattern } from "../../../../components/Kit";
import { CHARGE_KEYS, CHARGES, DIVISIONS, SHAPES } from "../../../../components/crestShapes";
import { pick, rng, shade } from "../../../../components/art";
import { hairCut, type AthleteArt } from "./athleteModel";
import type { Identity } from "./identity";
import type { Budget } from "./quality";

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
}

const PATTERNS: KitPattern[] = ["plain", "stripes", "hoops", "halves", "sash", "chevron", "pinstripes", "contrast_sleeves"];
const BEARDS: Record<string, number> = { stubble: 1, beard: 2, chin_strap: 2, goatee: 3, moustache: 4 };
// The decal canvas: back print on the left, front print on the right, each
// 0.4 m wide and 0.5 m tall (pelvis-relative 0 to 0.5 m) at 640 px a metre.
const DECAL_W = 512,
  DECAL_H = 320;

// One material per player for the MakeHuman body: the kit, its pattern and
// prints, skin, hair and boots are all chosen per fragment by `part`. Kit
// patterns and prints are laid out in bind space, so they follow the cloth.
export function athleteSurface(art: AthleteArt, budget: Budget, rain: boolean) {
  const { meta } = art;
  const state = new T.Vector4();
  const colours = Array.from({ length: 8 }, () => new T.Color());
  const style = new T.Vector4(); // pattern, keeper, official, rain
  const suit = { value: 0 };
  const look = new T.Vector4(); // hair brightness, beard style, scalp cover, brow brightness
  const skinMean = new T.Vector3();
  const hair = new T.Color(),
    beard = new T.Color(),
    tint = new T.Color();
  const decals = document.createElement("canvas");
  decals.width = DECAL_W;
  decals.height = DECAL_H;
  const prints = new T.CanvasTexture(decals);
  prints.colorSpace = T.SRGBColorSpace;
  prints.anisotropy = 4;
  const skinMap = { value: art.skins[0] };
  const physical = budget.detail > 0;
  const material = physical
    ? new T.MeshPhysicalMaterial({ metalness: 0, roughness: 0.8, sheen: 1, sheenRoughness: 0.6, clearcoat: 1, clearcoatRoughness: 0.3, side: T.DoubleSide })
    : new T.MeshPhongMaterial({ specular: 0x101012, shininess: 17, side: T.DoubleSide });
  material.userData.prints = prints;
  const [mouthY] = meta.face;
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, {
      motionState: { value: state },
      kitColours: { value: colours },
      kitStyle: { value: style },
      tracksuit: suit,
      look: { value: look },
      hairColour: { value: hair },
      beardColour: { value: beard },
      skinTint: { value: tint },
      skinMean: { value: skinMean },
      skinMap,
      features: { value: art.features },
      prints: { value: prints },
    });
    const varyings = `${budget.detail > 0 ? "#define FOLDS" : ""}
      varying float vPart;
      varying vec4 vDetail;
      varying vec3 bindPoint;
      varying float bindFacing;
      varying vec2 vSurfaceUv;
      uniform vec4 motionState, kitStyle, look;
      uniform float tracksuit;
      // Tracksuit cover on the skin: 1 on the forearms, 2 on the legs.
      float suitOn(vec3 b, float part, float hand){
        if(tracksuit<.5||part>.5||hand>.5)return 0.;
        if(abs(b.x)>.13&&b.y<.42&&b.y>-.09)return 1.;
        return b.y<-.02&&abs(b.x)<.19?2.:0.;
      }
    `;
    shader.vertexShader =
      varyings +
      "attribute float part;\nattribute vec4 detail;\n" +
      shader.vertexShader.replace(
        "#include <morphtarget_vertex>",
        `
      #include <morphtarget_vertex>
      vPart=part;
      vDetail=detail;
      bindPoint=position;
      bindFacing=normal.z;
      vSurfaceUv=uv;
      float cloth=step(.5,part)*step(part,2.5);
      float pulse=motionState.x+position.y*32.;
      float ripple=sin(pulse+position.x*21.)*.004+cos(pulse*1.36+position.z*47.)*.002;
      transformed+=objectNormal*cloth*ripple*(.18+motionState.y);
      // Tracksuit sleeves and trousers sit a little off the skin and socks.
      // Trousers hang loose from the shorts hem and narrow to the ankle;
      // sleeves stay on the skin under the shirt's own short sleeve.
      float suitPart=suitOn(position,part,detail.y);
      float loose=mix(.01,.022,smoothstep(-.78,-.3,position.y));
      float socks=step(2.5,part)*step(part,3.5);
      // Socks already sit about 6 mm proud of the skin.
      float suit=suitPart<.5?tracksuit*socks*max(loose-.006,.003):suitPart<1.5?.006*smoothstep(.27,.22,position.y):loose;
      transformed+=objectNormal*suit;
      // Under a tracksuit the roomy shorts legs taper in towards each thigh,
      // so the flared hem tucks inside the trousers instead of sticking out.
      if(tracksuit>.5&&part>1.5&&part<2.5){
        vec2 axis=vec2(sign(position.x)*.11,.02);
        // Only below where the trousers begin, and most at the front flap.
        transformed.xz=axis+(transformed.xz-axis)*(1.-vec2(.22,.3)*smoothstep(-.22,-.33,position.y));
      }
    `,
      );
    shader.fragmentShader =
      varyings +
      `
      uniform vec3 kitColours[8];
      uniform vec3 hairColour, beardColour, skinTint, skinMean;
      uniform sampler2D skinMap, features, prints;
      float lum(vec3 c){return dot(c,vec3(.3,.59,.11));}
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
      float cloth=0., boot=0., skin=0., soft=0.;
      vec3 b=bindPoint;
      float wetness=clamp(kitStyle.w*.82+motionState.z*.72,0.,1.);
      vec3 col;
      if(p<.5){
        // Skin: the texture closest in tone, brought to the player's
        // brightness, keeping most of its living hue (lips, cheeks, veins);
        // the flat portrait tones alone read grey under stadium light.
        vec3 t=texture2D(skinMap,vSurfaceUv).rgb;
        vec3 ratio=t/skinMean;
        col=mix(t*lum(skinTint)/lum(skinMean),skinTint*mix(vec3(lum(t)/lum(skinMean)),ratio,.3),.35);
        float beardStyle=look.y, mask=vDetail.z, mouth=b.y-${mouthY.toFixed(4)};
        // Beards stop below the cheekbones; the moustache sits on the upper lip.
        mask*=mix(smoothstep(.05,.012,mouth),1.,smoothstep(.035,.02,abs(b.x))*step(mouth,.03));
        mask*=beardStyle<.5?0.:beardStyle<1.5?.38:beardStyle<2.5?.86:beardStyle<3.5?smoothstep(.04,.022,abs(b.x))*step(mouth,.01):
          smoothstep(.045,.03,abs(b.x))*smoothstep(.0,.006,mouth)*smoothstep(.03,.018,mouth);
        float speck=sin(b.x*1900.+sin(b.y*700.)*3.)*sin(b.y*2300.+b.z*900.);
        col=mix(col,beardColour,clamp(mask*(.78+.22*speck),0.,1.));
        col=mix(col,hairColour*(.7+.3*speck),vDetail.w*look.z);
        float glove=kitStyle.y*smoothstep(.45,.55,vDetail.y);
        col=mix(col,kitColours[7],glove);
        skin=1.-glove;
        cloth=glove*.6;
        float suit=suitOn(b,0.,vDetail.y);
        if(suit>.5){
          // Sleeves in the jacket colour with a trim cuff; trousers in the shorts colour.
          col=suit<1.5?mix(kitColours[0],kitColours[2],step(b.y,-.05)):kitColours[3];
          skin=0.;
          cloth=1.;
        }
      }else if(p<2.5){
        cloth=1.;
        float sleeve=step(.5,vDetail.y);
        col=p<1.5?mix(kitColours[0],kitColours[1],pattern(b,sleeve)):kitColours[3];
        // Collar and cuff bands in the trim colour.
        float band=(1.-smoothstep(.22,.28,vDetail.x))*(1.-tracksuit*sleeve);
        if(p<1.5)col=mix(col,kitColours[2],band);
        if(p<1.5&&sleeve<.5&&abs(bindFacing)>.15){
          float front=step(0.,bindFacing);
          vec2 at=vec2(mix(.5*(.5-b.x/.4),.5+.5*(.5+b.x/.4),front),clamp(b.y/.5,0.,1.));
          float inside=step(abs(b.x),.2);
          vec4 print=texture2D(prints,at);
          col=mix(col,print.rgb,inside*print.a*smoothstep(.15,.35,abs(bindFacing)));
        }
      }else if(p<3.5){
        cloth=1.;
        col=tracksuit>.5?kitColours[3]:mix(kitColours[4],kitColours[2],1.-smoothstep(.5,.62,vDetail.x));
      }else if(p<4.5){
        boot=1.;
        col=mix(kitColours[6],kitColours[5],step(.5,vDetail.x));
      }else{
        vec4 t=texture2D(features,vSurfaceUv);
        if(p>5.5){
          if(t.a<.5)discard;
          float ref=p<6.5?look.w:look.x;
          col=hairColour*clamp(lum(t.rgb)/max(ref,.02),.35,2.2);
          soft=1.;
        }else col=t.rgb;
      }
      diffuseColor.rgb=col;
      float filth=motionState.w*(1.-smoothstep(-.87,-.20,b.y))*(1.-soft);
      vec2 kitUV=b.xy+b.z*vec2(.51,.29);
      float mud=sin(kitUV.x*87.+cos(kitUV.y*83.))*cos(kitUV.y*33.)+.38*sin(kitUV.x*273.-kitUV.y*201.);
      diffuseColor.rgb*=1.-.13*cloth*wetness;
      diffuseColor.rgb=mix(diffuseColor.rgb,vec3(.118,.069,.032),filth*smoothstep(.34,1.12,mud));
    `,
        )
        .replace(
          "#include <normal_fragment_maps>",
          `
      #include <normal_fragment_maps>
      #ifdef FOLDS
      // Drape folds on the shirt and shorts, rings on the sleeves and a fine
      // knit, bump-mapped in bind space. They fade out before they alias.
      float zoom=1.-smoothstep(.007,.02,length(fwidth(bindPoint)));
      if(cloth*zoom>.01&&p>.5){
        float sleeve=step(.5,vDetail.y)*step(p,1.5);
        float torso=step(p,1.5)*(1.-sleeve);
        float shorts=step(1.5,p)*step(p,2.5);
        float h=torso*(.005*(.3+.7*smoothstep(.32,-.06,b.y))*sin(46.*(b.x+.035*sin(b.y*9.+b.x*7.)))
          +.0018*sin(31.*b.y+3.*sin(b.x*19.))*smoothstep(.15,-.05,b.y));
        h+=sleeve*.0022*sin(62.*(b.y+.025*sin(b.z*38.+b.x*27.)));
        h+=shorts*.0038*(.4+.6*smoothstep(-.12,-.28,b.y))*sin(52.*(b.x+.4*b.z+.03*sin(b.y*14.)));
        float knit=1.-smoothstep(.0006,.0016,length(fwidth(bindPoint)));
        h+=knit*.00018*abs(sin(b.x*1700.+abs(sin(b.y*1700.))*1.5));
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
      roughnessFactor=skin>.5?.56:boot>.5?.36:soft>.5?.62:p>4.5?.2:.84;
      roughnessFactor=clamp(roughnessFactor-wetness*(.13+.19*skin+.12*boot)+filth*.18,.2,.97);`,
        )
        .replace(
          "#include <lights_physical_fragment>",
          `
      #include <lights_physical_fragment>
      // Knitted fabric catches the light at grazing angles; boots are glossy.
      material.sheenColor=cloth*mix(diffuseColor.rgb,vec3(1.),.45)*(1.-.5*wetness);
      material.clearcoat=boot*.45+skin*wetness*.25;
    `,
        );
  };
  const textures = art.meta.hairStyles;
  return {
    material,
    /** The hair style this player wears, for the geometry. */
    dress(person: MatchPlayer | undefined, profile: Identity, outfit: Outfit) {
      const cut = hairCut(textures, profile);
      const { shirt, trim, pattern, shorts, socks, keeper, official } = outfit;
      // Staff wear plain dark trainers; players their own boots.
      const boot = official || (outfit.tracksuit && !person) ? "#111111" : profile.boot;
      const sole = new T.Color(boot).getHSL({ h: 0, s: 0, l: 0 }).l > 0.55 ? "#1a1a1a" : "#f2f2f2";
      [shirt, trim, trim, shorts, socks, boot, sole, "#ecf0ea"].forEach((c, i) => colours[i].set(c));
      if (pattern === "plain") colours[1].set(shirt);
      style.set(PATTERNS.indexOf(pattern), Number(keeper), Number(official), Number(rain));
      suit.value = Number(!!outfit.tracksuit);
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
      prints.needsUpdate = true;
      return cut.style;
    },
    animate(time: number, offset: number, effort: number, fatigue: number, _gasp: number, _joy: boolean, _upset: boolean, contact: number) {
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
      material.dispose();
    },
  };
}
export type AthleteSurface = ReturnType<typeof athleteSurface>;

// Back: surname and number. Front: the club crest on the left chest.
function paintPrints(canvas: HTMLCanvasElement, person: MatchPlayer | undefined, outfit: Outfit) {
  const g = canvas.getContext("2d")!;
  g.clearRect(0, 0, DECAL_W, DECAL_H);
  const c = new T.Color(outfit.shirt);
  const t = new T.Color(outfit.trim);
  // Numbers sit on the shirt colour; pick the trim if it reads, else black or white.
  const contrast = (a: T.Color, b: T.Color) => Math.abs(a.r * 0.3 + a.g * 0.59 + a.b * 0.11 - (b.r * 0.3 + b.g * 0.59 + b.b * 0.11));
  const ink = contrast(c, t) > 0.3 ? outfit.trim : c.r * 0.3 + c.g * 0.59 + c.b * 0.11 > 0.35 ? "#111824" : "#faf9f2";
  const m = 640; // pixels a metre
  if (person && !outfit.official) {
    g.fillStyle = ink;
    g.textAlign = "center";
    g.textBaseline = "alphabetic";
    g.font = "bold 30px sans-serif";
    g.fillText(person.name.split(" ").pop()!.toUpperCase(), 128, (0.5 - 0.395) * m, 0.3 * m);
    g.font = "900 150px sans-serif";
    g.fillText(String(person.number), 128, (0.5 - 0.115) * m, 0.26 * m);
    g.font = "900 44px sans-serif";
    g.fillText(String(person.number), 256 + 128, (0.5 - 0.26) * m, 0.1 * m);
  }
  if (outfit.crest !== null && !outfit.official) crest(g, 256 + (0.5 + 0.085 / 0.4) * 256, (0.5 - 0.365) * m, 0.065 * m, outfit);
}

function crest(g: CanvasRenderingContext2D, x: number, y: number, width: number, outfit: Outfit) {
  const r = rng(outfit.crest!);
  const shapeIndex = Math.floor(r() * SHAPES.length);
  const division = pick(r, DIVISIONS);
  const charge = pick(r, CHARGE_KEYS);
  const a = outfit.shirt,
    b = outfit.trim.toLowerCase() === a.toLowerCase() ? shade(a, -0.4) : outfit.trim;
  g.save();
  g.translate(x - width / 2, y - (width * 1.2) / 2);
  g.scale(width / 100, width / 100);
  const shield = new Path2D(SHAPES[shapeIndex]);
  g.fillStyle = b;
  g.fill(shield);
  g.save();
  g.clip(shield);
  g.fillStyle = a;
  if (division === "pale") g.fillRect(50, 0, 50, 120);
  else if (division === "fess") g.fillRect(0, 60, 100, 60);
  else if (division === "quarterly") {
    g.fillRect(50, 0, 50, 60);
    g.fillRect(0, 60, 50, 60);
  } else if (division === "stripes") for (let i = 0; i < 5; i++) g.fillRect(10 + i * 20, 0, 10, 120);
  else g.fillRect(12, 12, 76, 96);
  g.restore();
  g.fillStyle = shade(b, 0.2);
  g.fill(new Path2D(CHARGES[charge]));
  g.lineWidth = 5;
  g.strokeStyle = shade(b, -0.5);
  g.stroke(shield);
  g.restore();
}
