import * as T from "three";
import type { Budget } from "./quality";
import { turfOcclusion } from "./contactShadows";

// Capture local coordinates before skinning to keep kit and facial effects attached.
export function playerSurface(map: T.Texture, budget: Budget, keeper: boolean, rain: boolean, staff = false) {
  const state = new T.Vector4(),
    face = new T.Vector4();
  const mat =
    budget.detail === 0
      ? new T.MeshPhongMaterial({ map, vertexColors: true, specular: 0x101012, shininess: 17 })
      : new T.MeshStandardMaterial({ map, vertexColors: true, metalness: 0, roughness: 0.82 });
  const flags = new T.Vector3(Number(keeper), Number(rain), Number(staff));
  mat.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, { motionState: { value: state }, expression: { value: face }, equipment: { value: flags } });
    const prelude = `${budget.detail > 0 ? "#define FOLDS" : ""}
      varying vec4 kitPart;
      varying vec3 bindPoint;
      uniform vec4 motionState, expression;
      uniform vec3 equipment;
    `;
    shader.vertexShader =
      prelude +
      "attribute vec4 region;\n" +
      shader.vertexShader.replace(
        "#include <morphtarget_vertex>",
        `
      #include <morphtarget_vertex>
      kitPart=region;
      bindPoint=position;
      if(equipment.z>.5&&region.y>.5&&abs(position.x)>.145)transformed+=objectNormal*.008;
      float pulse=motionState.x+position.y*32.;
      float ripple=sin(pulse+position.x*21.)*.004+cos(pulse*1.36+position.z*47.)*.002;
      transformed+=objectNormal*region.w*ripple*(.18+motionState.y);
      transformed.z+=region.w*motionState.y*.006;
      float lowerJaw=(1.-smoothstep(.62,.662,position.y))*smoothstep(.56,.602,position.y);
      transformed.y-=expression.y*.010*lowerJaw*region.y*smoothstep(.058,.094,position.z);
    `,
      );
    shader.fragmentShader =
      prelude +
      shader.fragmentShader
        .replace(
          "#include <color_fragment>",
          `
      #include <color_fragment>
      float gear=kitPart.z;
      float leather=gear*max(equipment.x,1.-step(-.63,bindPoint.y));
      float skin=min(1.,kitPart.y+gear-leather);
      if(equipment.z>.5&&gear<.5&&(bindPoint.y<-.18||(abs(bindPoint.x)>.145&&skin>.5))){
        float seam=smoothstep(.14,.169,abs(bindPoint.x))*(1.-smoothstep(.006,.013,abs(bindPoint.z)));
        diffuseColor.rgb=mix(vec3(.014,.023,.047),vec3(.26,.29,.36),seam);
        skin=0.;
      }
      float wetness=clamp(equipment.y*.82+motionState.z*.72,0.,1.);
      if(kitPart.y>.5 && bindPoint.y>.57 && vMapUv.x<.395 && vMapUv.y<.43){
        vec2 p=vec2(vMapUv.x,1.-vMapUv.y)*768.-vec2(150.,448.);
        vec2 eye=vec2((abs(p.x)-39.)/18.,(p.y-131.)/9.);
        float lid=(1.-smoothstep(.63,1.2,length(eye)))*expression.x;
        vec3 skinTone=texture2D(map,vec2(356.,285.)/768.).rgb;
        diffuseColor.rgb=mix(diffuseColor.rgb,skinTone*(.78-.53*exp(-eye.y*eye.y*36.)),lid);
        float lip=207.-expression.z*pow(abs(p.x)*.04,2.)*4.;
        float mouth=length(vec2(p.x/23.,(p.y-lip)/(1.6+expression.y*6.)));
        diffuseColor.rgb=mix(diffuseColor.rgb,vec3(.043,.012,.009),1.-smoothstep(.59,1.05,mouth));
        diffuseColor.rgb*=1.-.21*expression.w*exp(-pow(abs(p.y-111.)*.10,2.));
      }
      float filth=motionState.w*(1.-smoothstep(-.87,-.20,bindPoint.y));
      vec2 kitUV=bindPoint.xy+bindPoint.z*vec2(.51,.29);
      float mud=sin(kitUV.x*87.+cos(kitUV.y*83.))*cos(kitUV.y*33.)+.38*sin(kitUV.x*273.-kitUV.y*201.);
      diffuseColor.rgb*=1.-.13*kitPart.x*wetness;
      diffuseColor.rgb=mix(diffuseColor.rgb,vec3(.118,.069,.032),filth*smoothstep(.34,1.12,mud));
    `,
        )
        .replace(
          "#include <normal_fragment_maps>",
          `
      #include <normal_fragment_maps>
      #ifdef FOLDS
      // Drape folds on the shirt and shorts and rings on the sleeves,
      // bump-mapped in bind space. They fade out before they would alias.
      float cloth=kitPart.x*(1.-kitPart.z)*(1.-step(bindPoint.y,-.36));
      float zoom=1.-smoothstep(.007,.02,length(fwidth(bindPoint)));
      if(cloth*zoom>.01){
        vec3 b=bindPoint;
        float torso=step(.43,vMapUv.y);
        float sleeve=(1.-torso)*step(.25,b.y);
        float shorts=(1.-torso)*(1.-sleeve);
        float h=torso*(.006*(.3+.7*smoothstep(.32,-.06,b.y))*sin(46.*(b.x+.035*sin(b.y*9.+b.x*7.)))
          +.0026*smoothstep(.1,.19,abs(b.x))*smoothstep(.42,.25,b.y)*smoothstep(.04,.2,b.y)*sin(70.*(b.y+.8*abs(b.x)))
          +.0018*sin(31.*b.y+3.*sin(b.x*19.))*smoothstep(.15,-.05,b.y));
        h+=sleeve*.0026*sin(62.*(b.y+.025*sin(b.z*38.+b.x*27.)));
        h+=shorts*.0042*(.4+.6*smoothstep(-.12,-.28,b.y))*sin(52.*(b.x+.4*b.z+.03*sin(b.y*14.)));
        h*=cloth*zoom;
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
          "#include <lights_fragment_end>",
          `
      #include <lights_fragment_end>
      #ifdef FOLDS
      // Brushed fabric catches the sky at grazing angles; plastic does not.
      float grazing=1.-clamp(dot(normal,normalize(vViewPosition)),0.,1.);
      reflectedLight.indirectDiffuse+=kitPart.x*(1.-kitPart.z)*pow(grazing,3.)*.55*reflectedLight.indirectDiffuse;
      #endif
    `,
        )
        .replace(
          "#include <roughnessmap_fragment>",
          `
      #include <roughnessmap_fragment>
      roughnessFactor=mix(mix(roughnessFactor,.44,leather),.62,skin);
      roughnessFactor=clamp(roughnessFactor-wetness*(.13+.19*skin+.12*leather)+filth*.18,.24,.97);`,
        );
    turfOcclusion(shader);
  };
  return {
    material: mat,
    animate(time: number, offset: number, effort: number, fatigue: number, gasp: number, joy: boolean | number, upset: boolean | number, contact: number) {
      const blink = Math.abs(((time + offset) % 3.87) - 0.14),
        exhale = 0.5 + 0.5 * Math.sin(time * 4.5 + offset),
        wear = Math.min(1, time / 5300);
      state.set(
        time * 9 + offset,
        effort,
        Math.min(1, fatigue * 0.6 + effort * 0.42 + wear * 0.35),
        Math.min(1, wear * (rain ? 0.91 : 0.58) + contact * 0.42),
      );
      face.set(
        1 - T.MathUtils.smoothstep(blink, 0.016, 0.09),
        T.MathUtils.lerp((0.08 + 0.34 * effort + 0.48 * gasp) * exhale, 0.85, Number(joy)),
        Number(joy) - Number(upset),
        T.MathUtils.lerp(gasp, 1, Number(upset)),
      );
    },
  };
}
