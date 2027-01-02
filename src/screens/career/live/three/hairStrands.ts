import * as T from "three";
import type { Identity } from "./identity";
import { strandLight } from "./hairFur";

// The paint of the locks that hairGroom.ts grows. A lock is one ribbon, and
// each pixel decides which strand of it lies there, or none. Locs, twists and
// plaits are cords with their turns drawn on them.

export function hairStrands() {
  const colour = new T.Color(),
    streak = new T.Color(),
    tip = new T.Color(),
    band = new T.Color("#15161a"),
    mix = new T.Vector4();
  const material = new T.MeshStandardMaterial({ roughness: 0.55, metalness: 0, side: T.DoubleSide });
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, {
      hairColour: { value: colour }, streakColour: { value: streak }, tipColour: { value: tip }, bandColour: { value: band },
      // How many locks have the second colour, how grey it goes, and where the third one starts.
      hairMix: { value: mix },
    });
    const shared = "varying vec4 vLock; varying vec2 vKind; varying vec3 vStrand; flat varying vec2 vPick;\nfloat scatter(float n){return fract(sin(n*127.1+11.7)*43758.5453);}\n";
    shader.vertexShader =
      shared +
      "attribute vec3 along; attribute vec4 strand; attribute vec2 kind;\n" +
      shader.vertexShader.replace(
        "#include <skinnormal_vertex>",
        `#include <skinnormal_vertex>
        vLock=strand; vKind=kind; vStrand=along;
        vPick=vec2(scatter(strand.z*91.7),scatter(strand.z*53.3+2.));
        #ifdef USE_SKINNING
          vStrand=vec4(skinMatrix*vec4(vStrand,0.)).xyz;
        #endif
        vStrand=(viewMatrix*modelMatrix*vec4(vStrand,0.)).xyz;`,
      );
    shader.fragmentShader =
      shared +
      `uniform vec3 hairColour, streakColour, tipColour, bandColour; uniform vec4 hairMix;
      float hairLit=1.;
      ` +
      strandLight(shader.fragmentShader)
        .replace(
          "#include <color_fragment>",
          /* glsl */ `
      #include <color_fragment>
      vec3 lean=vec3(0.);
      {
        float u=vLock.x,v=vLock.y,seed=vLock.z,depth=vLock.w,size=max(vKind.y,.01);
        float tone=.84+.32*seed;
        vec3 ink=hairColour;
        if(vPick.y<hairMix.x)ink=streakColour;
        if(vPick.x<hairMix.y)ink=mix(ink,vec3(.38,.375,.36),.8);
        ink=mix(ink,tipColour,smoothstep(hairMix.z-.16,hairMix.z+.16,v+.12*(seed-.5)));
        if(vKind.x<.5){
          // Eleven strands across, each with its own length and its own bend.
          float bend=.5*sin(v*5.+seed*40.)+.22*sin(v*17.+seed*90.);
          float at=(u*.5+.5)*11.+bend;
          float px=max(.0001,fwidth(at));
          float id=floor(at)+seed*977.,f=fract(at)-.5,own=scatter(id);
          float ends=1.-smoothstep(.90,1.,v/(.52+.49*own));
          float thick=mix(.56,.17,smoothstep(.15,1.,v))*ends;
          float edge=1.-smoothstep(.72,1.,abs(u)+.3*(own-.5)+.25*v*v);
          float seen=mix(1.-smoothstep(thick-.08,thick+.08,abs(f)),min(1.,thick*1.9),smoothstep(.5,1.4,px));
          // Close to the skin the strands stand so dense that nothing shows between them.
          seen=max(seen,1.-smoothstep(.08,.3,v))*edge;
          if(seen<.34+.3*own*smoothstep(.1,.5,v)||v*size<.006*own)discard;
          float fine=mix(.66+.62*own,1.,smoothstep(.45,1.3,px));
          tone*=fine*(1.-.35*smoothstep(.2,.5,abs(f))*(1.-smoothstep(.3,1.,px)));
          lean=vec3(u*.5+f*.6*(1.-smoothstep(.3,1.,px)),0.,0.);
          // Deep in the hair, and at its roots, it is dark.
          hairLit=mix(.34,1.,depth)*mix(.62,1.,smoothstep(0.,.3,v+.25*depth));
        }else if(vKind.x<3.5){
          float s=v*size,round=u*3.14159;
          float px=fwidth(s);
          if(vKind.x<1.5){
            // A loc: matted, with soft rings and loose hairs.
            float lumps=sin(s*900.+3.*sin(round+seed*9.)+seed*50.)*.5+.5;
            tone*=.8+.3*lumps*(1.-smoothstep(.001,.004,px));
            lean=vec3(0.,cos(s*900.+3.*sin(round+seed*9.)+seed*50.)*.30,0.);
          }else if(vKind.x<2.5){
            float turn=s*620.+round;
            tone*=.55+.6*smoothstep(-.9,.3,sin(turn));
            lean=vec3(cos(turn)*.45,cos(turn)*.45,0.);
          }else{
            // Three strands over and under: a row of arrows down the front and the back.
            float arrow=s*560.+abs(mod(round,3.14159)-1.5708)*2.1;
            float groove=abs(fract(arrow/6.28318)-.5)*2.;
            tone*=mix(.42,1.16,smoothstep(.05,.5,groove));
            lean=vec3(0.,(fract(arrow/6.28318)-.5)*1.3,0.);
          }
          float fibre=sin(round*19.+s*500.*(1.+seed)+6.*sin(s*130.));
          tone*=1.+.16*fibre*(1.-smoothstep(.0004,.0014,px));
          hairLit=mix(.5,1.,depth)*mix(.6,1.,smoothstep(0.,.12,v));
        }else{
          ink=bandColour;
          hairLit=.8;
        }
        diffuseColor.rgb=(ink+.002)*tone*mix(.82,1.1,v);
      }`,
        )
        .replace(
          "#include <normal_fragment_maps>",
          `#include <normal_fragment_maps>
      {
        // The side of a ribbon that looks at us is lit, whichever side that is.
        normal=normalize(vNormal);
        vec3 tangent=normalize(vStrand-normal*dot(vStrand,normal)+vec3(1e-4)),across=cross(tangent,normal);
        normal=normalize(normal+across*lean.x+tangent*lean.y);
      }`,
        )
        .replace(
          "#include <aomap_fragment>",
          `#include <aomap_fragment>
      reflectedLight.indirectDiffuse*=hairLit;
      reflectedLight.indirectSpecular*=.24*hairLit;`,
        );
  };
  material.customProgramCacheKey = () => "hair-strands";
  return {
    material,
    dress({ hair, a }: Identity, accent?: string) {
      colour.set(hair);
      const light = new T.Color(hair).lerp(new T.Color("#d9b67c"), 0.42);
      streak.copy(light);
      tip.set(hair);
      mix.set(a.highlights ? 0.3 : 0, 0, 2, 0);
      if (accent) band.set(accent);
    },
  };
}
