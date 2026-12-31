import { trafficMap, groundSpray } from "./wear";
import { netStretch, type NetHit } from "../impacts";
import { moveFrame } from "../tracking";
import * as T from "three";
import { grassBlades } from "./blades";
import { turfBed, type TurfBed } from "./turfBed";
import { turfOcclusion } from "./contactShadows";
import type { Budget } from "./quality";
import { Blocks, randomStream, texture } from "./surfaces";
import type { MatchFrame } from "../matchFrame";

export function grass(L: number, W: number, weather: string, condition: number, bakeShade: boolean, width: number, surface?: string, bed?: TurfBed) {
  const random = randomStream(203);
  const scale = width / (L + 16),
    height = Math.round((W + 16) * scale);
  const snow = weather === "snow";
  return texture(width, height, (g) => {
    const ground = snow
      ? "#bdd0bc"
      : surface === "artificial"
        ? "#3f7d45"
        : weather === "rain"
          ? "#3d652c"
          : weather === "hot"
            ? "#6b8238"
            : surface === "hybrid"
              ? "#466a31"
              : "#4c6c31";
    g.fillStyle = bed?.colour ?? ground;
    g.fillRect(0, 0, width, height);
    g.save();
    g.scale(scale, scale);
    g.translate(8, 8);
    // Training pitches bake their cut and wear. The match reads them from the ground map.
    if (bed) bed.divots(g);
    else {
      // Alternate the cut along both axes. Most of the difference depends on
      // where you look from, and is added when the turf is lit.
      for (let i = 0; i < 18; i++) {
        const x = (i * L) / 18;
        g.fillStyle = i % 2 ? "#aac6710c" : "#082d240a";
        g.fillRect(x, -0.5, L / 18, W + 1);
        g.fillStyle = "#e7f4ad12";
        g.fillRect(x, -0.5, 0.07, W + 1);
      }
      for (let i = 0; i < 12; i += 2) {
        g.fillStyle = "#0722140d";
        g.fillRect(-0.5, (i * W) / 12, L + 1, W / 12);
      }
      // High traffic areas around the penalty spots, the six-yard boxes
      // and the centre circle wear away first.
      const worn = surface === "artificial" ? 0 : (1.1 - condition / 105) * (surface === "hybrid" ? 0.55 : 1);
      for (const side of [0, L, L / 2]) {
        for (let i = 0; i < 3200; i++) {
          const x = side + (random() - random()) * (side === L / 2 ? 10 : 5);
          const z = W / 2 + (random() - random()) * 9;
          g.fillStyle = random() < 0.7 ? "#aa8b4e" : "#574631";
          g.globalAlpha = worn * (0.05 + random() * 0.24);
          g.fillRect(x, z, 0.05 + random() * 0.45, 0.05 + random() * 0.24);
        }
      }
      g.globalAlpha = 1;
    }
    g.strokeStyle = g.fillStyle = snow ? "#e57226" : "#e0e7da";
    g.lineWidth = 0.125;
    const arc = (x: number, y: number, r: number, a = 0, b = Math.PI * 2, fill = false) => {
      g.beginPath();
      g.arc(x, y, r, a, b);
      if (fill) g.fill();
      else g.stroke();
    };
    g.strokeRect(0, 0, L, W);
    g.beginPath();
    g.moveTo(L / 2, 0);
    g.lineTo(L / 2, W);
    g.stroke();
    arc(L / 2, W / 2, 9.15);
    arc(L / 2, W / 2, 0.17, 0, Math.PI * 2, true);
    for (const end of [0, 1]) {
      g.save();
      if (end) {
        g.translate(L, W);
        g.rotate(Math.PI);
      }
      g.strokeRect(0, W / 2 - 20.16, 16.5, 40.32);
      g.strokeRect(0, W / 2 - 9.16, 5.5, 18.32);
      arc(11, W / 2, 0.15, 0, Math.PI * 2, true);
      const a = Math.acos(5.5 / 9.15);
      arc(11, W / 2, 9.15, -a, a);
      arc(0, 0, 1, 0, Math.PI / 2);
      arc(0, W, 1, -Math.PI / 2, 0);
      g.restore();
    }
    g.setLineDash([0.75, 0.5]);
    for (const x of [L / 2 - 15, L / 2 + 4]) g.strokeRect(x, W + 1, 11, 3.4);
    g.setLineDash([]);
    g.fillStyle = "#07191442";
    g.fillRect(-8, -8, L + 16, 6);
    g.fillRect(-8, W + 2, L + 16, 6);
    for (const x of [-8, L + 2]) g.fillRect(x, -2, 6, W + 4);
    if (bakeShade && (weather === "clear" || weather === "hot" || weather === "wind")) {
      // The cantilever canopy casts a broad, cool-edged shadow.
      const shade = g.createLinearGradient(0, 0, 2.4, 12);
      shade.addColorStop(0, "#07173580");
      shade.addColorStop(0.93, "#081a387b");
      shade.addColorStop(1, "#0a183400");
      g.fillStyle = shade;
      g.fillRect(-8, -8, L + 16, W + 16);
    }
    g.restore();
    // Multiscale grain, clover and divots baked once, rather than a costly
    // per-pixel noise function for every match frame.
    for (const size of [32, 128, 512]) {
      const layer = document.createElement("canvas");
      layer.width = size;
      layer.height = size;
      const c = layer.getContext("2d")!;
      const noise = c.createImageData(size, size);
      for (let i = 0; i < noise.data.length; i += 4) {
        noise.data[i] = noise.data[i + 1] = noise.data[i + 2] = random() * 255;
        noise.data[i + 3] = 255;
      }
      c.putImageData(noise, 0, 0);
      g.globalCompositeOperation = "soft-light";
      g.globalAlpha = 0.09;
      g.drawImage(layer, 0, 0, width, height);
    }
  });
}

export function goal(scene: T.Scene, x: number, z: number, sign: number) {
  const frame = new Blocks();
  const bars: T.Mesh[] = [];
  const enamel = new T.MeshStandardMaterial({ color: 0xf9faf4, metalness: 0.15, roughness: 0.26 });
  const post = (y: number, w: number, length: number, horizontal = false) => {
    const p = new T.Mesh(new T.CylinderGeometry(0.06, 0.06, length, 20), enamel);
    p.position.set(x, y, z + w);
    if (horizontal) p.rotation.x = Math.PI / 2;
    p.castShadow = p.receiveShadow = true;
    scene.add(p);
    bars.push(p);
  };
  for (const d of [-3.66, 3.66]) {
    post(1.245, d, 2.49);
    frame.add(x + sign * 1.2, 0.04, z + d, 2.4, 0.08, 0.08, 0xe3e6ec);
    frame.add(x + sign * 2.5, 1.35, z + d * 1.07, 0.045, 2.7, 0.045, 0x8e949b);
  }
  post(2.5, 0, 7.44, true);
  frame.add(x + sign * 2.4, 0.04, z, 0.075, 0.08, 7.4, 0xd9dfe8);
  frame.build(scene, true)!.castShadow = true;
  const points: number[] = [],
    weights: number[] = [];
  function mesh(cols: number, rows: number, surface: (u: number, v: number) => number[]) {
    const at = (i: number, j: number) => {
      const [d, h, w] = surface(i / cols, j / rows);
      points.push(x + sign * d, h, z + w);
      weights.push(Math.max(0, 1 - (w / 3.66) ** 2) * Math.sin((Math.PI * h) / 2.48) * sign);
    };
    for (let i = 0; i <= cols; i++)
      for (let j = 0; j <= rows; j++) {
        if (i) {
          at(i - 1, j);
          at(i, j);
        }
        if (j) {
          at(i, j - 1);
          at(i, j);
        }
      }
  }
  mesh(48, 16, (u, v) => [2.4 - v * 0.68, 2.47 * v, 7.32 * u - 3.66]);
  mesh(48, 11, (u, v) => [1.72 * v, 2.47 - 0.055 * Math.sin(v * Math.PI), 7.32 * u - 3.66]);
  for (const w of [-3.66, 3.66]) mesh(14, 16, (u, v) => [(2.4 - v * 0.68) * u, 2.47 * v, w]);
  const geo = new T.BufferGeometry();
  const attr = new T.Float32BufferAttribute(points, 3);
  geo.setAttribute("position", attr);
  scene.add(new T.LineSegments(geo, new T.LineBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.25, depthWrite: false })));
  let wasMoving = false;
  return (f: MatchFrame, side: number) => {
    let ring = 0;
    for (const m of f.moves) {
      if (m.kind !== "woodwork" || !m.contact || Math.abs(f.fx(m.contact[0] / 100) - x) > 1) continue;
      const dt = (f.viewFrame - moveFrame(m, f.fps)) / f.fps;
      if (dt >= 0) ring += Math.min(1, (m.speed ?? 18) / 25) * Math.exp(-8 * dt) * 0.025 * Math.sin(86 * dt);
    }
    for (const p of bars) p.position.x = x + sign * ring;
    const pulse = f.nets.find((n) => n.side === side);
    if (!pulse && !wasMoving) return;
    wasMoving = !!pulse;
    const hit = pulse && "depth" in pulse ? (pulse as NetHit) : undefined;
    const wall = hit && Math.abs(hit.across) > 3.54;
    const roof = hit && hit.height > 2.45;
    for (let i = 0; i < weights.length; i++) {
      const px = points[i * 3],
        py = points[i * 3 + 1],
        pz = points[i * 3 + 2];
      const v = hit ? netStretch(hit, (px - x) * sign, py, pz - z) : 0;
      attr.setXYZ(
        i,
        px + (hit ? (wall || roof ? 0 : sign * v) : weights[i] * (pulse?.amp ?? 0)),
        py + (roof ? v : 0),
        pz + (wall ? Math.sign(hit.across) * v : 0),
      );
    }
    attr.needsUpdate = true;
  };
}

/** Mean of the squares of the blade picture's colours: what the shader divides by. */
const BLADE_MEAN = "vec3(.098,.232,.021)";

/**
 * Turf for a match. Seen at a low angle, grass shows upright blades and dark gaps
 * between them, which a flat picture turns into smears. So near the camera the view
 * goes on down into the picture, with its brightness as the height of the blades,
 * until it meets one. Mown stripes come from the way the blades lean: bright where
 * they lean away from you, dark where they lean towards you.
 */
function lawnShader(fragmentShader: string, march: number, mown: boolean) {
  return (
    `#define MARCH ${march}
    uniform sampler2D blades,trafficMap; uniform float scuff,bladeScale; uniform vec2 turfSize; uniform float pitchWet;
    // The blades at a place on the ground, in metres. Two sizes of the same
    // picture at two angles take turns, so that no tile repeats.
    vec3 lawn(vec2 at,vec2 dx,vec2 dy,float turns){
      const mat2 A=mat2(.82,.27,-.27,.82),B=mat2(.31,-.62,.62,.31);
      vec3 a=textureGrad(blades,A*at,A*dx,A*dy).rgb,b=textureGrad(blades,B*at,B*dx,B*dy).rgb;
      return mix(a,b,clamp((turns-.5)*5.+(b.g-a.g)*2.+.5,0.,1.));
    }
    float bladeHeight(vec3 c){return clamp((c.g-.16)/.60,0.,1.);}
    ` +
    fragmentShader
      .replace(
        "#include <map_fragment>",
        `
      #include <map_fragment>
      vec2 ground=vMapUv*turfSize;
      float away=length(vViewPosition);
      vec3 look=(vec4(vViewPosition/away,0.)*viewMatrix).xyz;
      vec2 toEye=vec2(look.x,-look.z);
      vec2 spanX=dFdx(ground),spanY=dFdy(ground);
      vec4 bed=texture2D(trafficMap,vMapUv);
      float lean=(bed.a*255.-128.)/127.;
      float crushed=clamp(bed.g+.65*bed.r*scuff,0.,1.);
      float water=bed.b*pitchWet;
      vec3 worn=texture2D(blades,mat2(.06,.034,-.034,.06)*ground).rgb;
      float turns=texture2D(blades,mat2(.021,-.05,.05,.021)*ground).g*1.6-.24;
      #ifdef BLADE
      vec3 micro=vec3(.28,.46,.09);
      float fibre=1.-smoothstep(.15,.46,diffuseColor.r);
      diffuseColor.rgb*=1.+(turns-.5)*vec3(.5,.24,.1)*fibre;
      #else
      vec2 at=ground;
      float deep=0.;
      #if MARCH > 0
      float march=1.-smoothstep(13.,24.,away);
      if(march>0.){
        // The relief follows the same blade height and compression as the tufts.
        float pile=bladeScale*(1.-.87*crushed)*(1.-.55*water);
        vec2 slant=-toEye*(.027*pile*march/max(look.y,.13));
        float jitter=fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715))));
        float above=1.,before=0.;
        for(int i=0;i<MARCH;i++){
          float t=(float(i)+jitter)/float(MARCH);
          float gap=(1.-t)-bladeHeight(lawn(ground+slant*t,spanX,spanY,turns));
          if(gap<0.){deep=mix(before,t,clamp(above/(above-gap),0.,1.));break;}
          above=gap;before=t;deep=t;
        }
        at+=slant*deep;
      }
      #endif
      vec3 micro=lawn(at,spanX,spanY,turns);
      vec3 tuft=micro*micro/${BLADE_MEAN};
      float shade=dot(micro*micro,vec3(.3,.6,.1))/dot(${BLADE_MEAN},vec3(.3,.6,.1));
      float fibre=1.-smoothstep(.15,.46,diffuseColor.r);
      vec3 blade=mix(vec3(shade),vec3(tuft.rg,shade),.34*fibre);
      // Less light gets down between the blades, where the eye now looks.
      blade*=1.-.42*deep*bladeScale;
      // Paint sits on the upper half of the blades.
      blade=mix(mix(vec3(1.),blade,.50),blade,fibre);
      diffuseColor.rgb*=clamp(blade,vec3(.12),vec3(2.7));
      #endif
      diffuseColor.rgb*=1.+(worn.g-.46)*vec3(.62,.44,.30)*fibre;
      ${
        mown
          ? `// Opposite passes of the roller expose different sides of the leaf.
      float nap=lean*fibre*(1.-crushed)*(1.-.6*water);
      float backlit=toEye.y/max(length(toEye),.2);
      diffuseColor.rgb*=1.+nap*(.025+.266*backlit*(1.-.36*look.y))*vec3(1.09,1.,.86);`
          : ""
      }
      // From straight above more of the gaps show than from the side.
      diffuseColor.rgb*=mix(1.06,.90,look.y*look.y);
      // Break up worn ground with the same fibres used for the surface.
      // The paint stays readable over the goalmouth and the penalty spots.
      float bare=smoothstep(.09,.94,bed.g*(.44+1.24*worn.g)+bed.r*scuff+(.46-micro.g)*.35);
      vec3 earth=mix(vec3(.15,.102,.044),vec3(.058,.038,.019),pitchWet);
      diffuseColor.rgb=mix(diffuseColor.rgb,earth*(.52+1.02*micro.g),bare*fibre);
      diffuseColor.rgb*=1.-water*.22*fibre;
      diffuseColor.rgb=max(diffuseColor.rgb,vec3(.004));`,
      )
      .replace(
        "#include <roughnessmap_fragment>",
        `
      #include <roughnessmap_fragment>
      float pool=smoothstep(.10,.91,water+pitchWet*(micro.g-.46)*.24);
      roughnessFactor=clamp(roughnessFactor+fibre*(.48-micro.g)*.42-pool*.24,.26,1.);`,
      )
      .replace(
        "#include <normal_fragment_maps>",
        `
      #include <normal_fragment_maps>
      #ifndef BLADE
      // The sides of the tufts catch the sun or lose it.
      float close=1.-smoothstep(5.,17.,away);
      if(close>0.){
        float here=bladeHeight(micro);
        vec2 slope=vec2(bladeHeight(lawn(at+vec2(.006,0.),spanX,spanY,turns)),bladeHeight(lawn(at+vec2(0.,.006),spanX,spanY,turns)))-here;
        normal=normalize(normal+mat3(viewMatrix)*vec3(-slope.x,0.,slope.y)*.8*close*(1.-pool*.77)*bladeScale);
      }
      normal=normalize(normal+mat3(viewMatrix)*vec3(0.,0.,.025*lean*fibre*(1.-crushed)*(1.-pool)));
      #endif`,
      )
      .replace(
        "#include <lights_physical_fragment>",
        `#include <lights_physical_fragment>
      // A wet lawn breaks up highlights even under a floodlight.
      material.specularColor*=mix(.5,.22,pitchWet)+pool*.38;`,
      )
      .replace(
        "#include <lights_fragment_end>",
        `#include <lights_fragment_end>
      // Wet grass glitters, but never as white as a mirror.
      reflectedLight.directSpecular/=1.+3.*pitchWet*reflectedLight.directSpecular;
      #if NUM_DIR_LIGHTS > 0
      {
        // Looking towards the sun, light comes through the blades.
        float through=max(0.,-dot(geometryViewDir,directionalLights[0].direction));
        reflectedLight.directDiffuse*=1.+vec3(.62,.70,.12)*fibre*through*through*through;
      }
      #endif`,
      )
  );
}

/**
 * Turf with visible blades, for a plane of `L + 16` by `W + 16`. `paint` comes from `grass`,
 * `blades` holds the picture of the blades, and `traffic` shows where the ground is worn.
 * `march` is how many steps a look down between the blades takes near the camera (0 for none).
 * Without it the turf is drawn the simpler way that the training ground uses.
 */
export function turfMaterial(
  paint: T.Texture,
  blades: T.IUniform<T.Texture>,
  traffic: T.Texture,
  L: number,
  W: number,
  weather: string,
  surface?: string,
  march?: number,
  bladeScale = 1,
) {
  const wet = weather === "rain";
  const snow = weather === "snow";
  const material = new T.MeshStandardMaterial({
    map: paint,
    metalness: 0,
    roughness: wet ? 0.52 : surface === "artificial" ? 0.66 : 0.85,
    envMapIntensity: wet ? 0.87 : 0.65,
  });
  material.onBeforeCompile = (s) => {
    s.uniforms.trafficMap = { value: traffic };
    s.uniforms.scuff = { value: surface === "artificial" ? 0.055 : snow ? 0.12 : wet ? 0.58 : 0.38 };
    s.uniforms.blades = blades;
    s.uniforms.turfSize = { value: new T.Vector2(L + 16, W + 16) };
    s.uniforms.pitchWet = { value: wet ? 1 : 0 };
    if (march !== undefined) {
      s.uniforms.bladeScale = { value: bladeScale };
      s.fragmentShader = lawnShader(s.fragmentShader, march, !snow && surface !== "artificial");
      return;
    }
    s.fragmentShader =
      "uniform sampler2D blades,trafficMap; uniform float scuff; uniform vec2 turfSize; uniform float pitchWet;\n" +
      s.fragmentShader
        .replace(
          "#include <map_fragment>",
          `
      #include <map_fragment>
      vec2 ground = vMapUv*turfSize;
      vec2 bladeUV=ground*.246;
      vec3 micro = texture2D(blades,bladeUV).rgb;
      vec3 worn = texture2D(blades,mat2(.06,.034,-.034,.06)*ground).rgb;
      float detail = 1.+(micro.g-.49)*1.08 + (worn.g-.49)*.54;
      // Break up repetition in the first few metres. Fade the finest
      // fibres before minification turns them into moving noise.
      float closeTurf=1.-smoothstep(3.,12.,length(vViewPosition));
      float nap=0.;
      if(closeTurf>0.){
        vec2 nearUv=mat2(.69,-.41,.41,.69)*ground;
        nap=(texture2D(blades,nearUv).g-.49)*closeTurf;
        detail+=nap*.52;
      }
      float fibre = 1.-smoothstep(.15,.46,diffuseColor.r);
      diffuseColor.rgb *= mix(.94+nap*.46,clamp(detail,.44,1.76),fibre);
      diffuseColor.rgb *= 1.+fibre*vec3(.24,.07,-.12)*nap;
      diffuseColor.rgb += (micro-vec3(.25,.49,.025))*.042*fibre;
      float tracks = texture2D(trafficMap,vMapUv).r*scuff*clamp(1.+(micro.r-.25)*4.,.1,1.5);
      diffuseColor.rgb = mix(diffuseColor.rgb,vec3(.118,.069,.032),tracks*fibre);
      diffuseColor.rgb = max(diffuseColor.rgb,vec3(.006));`,
        )
        .replace(
          "#include <roughnessmap_fragment>",
          `
      #include <roughnessmap_fragment>
      float pool = smoothstep(.49,.58,worn.g)*pitchWet;
      roughnessFactor = clamp(roughnessFactor+fibre*(.48-micro.g)*.42-pool*.14,.32,1.);`,
        )
        .replace(
          "#include <normal_fragment_maps>",
          `
      #include <normal_fragment_maps>
      // Blade slopes follow the cut and relax under standing water.
      vec2 slope = vec2(texture2D(blades,bladeUV+vec2(.002,0.)).g,texture2D(blades,bladeUV+vec2(0.,.002)).g)-micro.gg;
      float cut=sign(sin(56.54867*(ground.x-8.)/(turfSize.x-16.)));
      vec3 grain = vec3(-slope.x*.59+cut*.038,0.,slope.y*.59+nap*.17);
      normal=normalize(normal+mat3(viewMatrix)*grain*fibre*(1.-pool*.77));`,
        )
        .replace(
          "#include <lights_physical_fragment>",
          `#include <lights_physical_fragment>
          // A wet lawn breaks up highlights even under a floodlight.
          material.specularColor*=mix(.65,.34,pitchWet)+pool*.16;`,
        );
  };
  return material;
}

export function buildPitch(
  scene: T.Scene,
  L: number,
  W: number,
  weather: string,
  condition: number,
  night: boolean,
  blades: T.Texture,
  budget: Budget,
  width: number,
  surface?: string,
) {
  const wet = weather === "rain";
  const snow = weather === "snow";
  const bed = turfBed(L, W, weather, condition, surface);
  const paint = grass(L, W, weather, condition, !night && budget.detail < 2, width, surface, bed);
  blades.wrapS = blades.wrapT = T.MirroredRepeatWrapping;
  blades.anisotropy = [2, 4, 8, 16][budget.detail];
  const traffic = trafficMap(L, W, bed);
  const material = turfMaterial(paint, { value: blades }, traffic.map, L, W, weather, surface, [0, 0, 10, 16][budget.detail], bed.height);
  // Low has no film curve, which turns a deep green towards yellow.
  if (budget.detail === 0 && !snow) material.color.setRGB(0.92, 1.14, 1.5);
  const turf = new T.Mesh(new T.PlaneGeometry(L + 16, W + 16), material);
  const spray = groundSpray(scene, wet, snow, budget.detail > 0 && (wet || snow || surface !== "artificial"));
  material.addEventListener("dispose", () => traffic.map.dispose());
  const tuft = grassBlades(scene, material, L, W, snow ? 0 : budget.blades, weather === "wind", true);
  turf.rotation.x = -Math.PI / 2;
  turf.position.set(L / 2, 0, W / 2);
  turf.receiveShadow = true;
  scene.add(turf);
  const goals = [goal(scene, 0, W / 2, -1), goal(scene, L, W / 2, 1)];
  const flags: T.Mesh[] = [];
  for (const x of [0, L])
    for (const z of [0, W]) {
      const pole = new T.Mesh(new T.CylinderGeometry(0.025, 0.025, 1.6, 8), new T.MeshLambertMaterial({ color: 0xffffff }));
      pole.position.set(x, 0.8, z);
      pole.castShadow = true;
      scene.add(pole);
      const cloth = new T.Mesh(
        new T.PlaneGeometry(0.49, 0.31, 6, 2).translate(0.245, 0, 0),
        new T.MeshLambertMaterial({ color: 0xff5b14, side: T.DoubleSide }),
      );
      cloth.position.set(x, 1.44, z);
      scene.add(cloth);
      flags.push(cloth);
    }
  return (f: MatchFrame, close: boolean, boots: T.Bone[], focus?: T.Vector3) => {
    goals.forEach((animate, i) => animate(f, i));
    const time = f.viewFrame / f.fps;
    traffic.advance(f);
    spray(f, boots);
    tuft(focus?.x ?? f.bm, focus?.z ?? f.bym, time, close, boots, f.coords);
    flags.forEach((flag, i) => {
      const p = flag.geometry.attributes.position;
      flag.rotation.y = 0.45 + Math.sin(time * 2 + i) * 0.25;
      for (let k = 0; k < p.count; k++) p.setZ(k, p.getX(k) * 0.22 * Math.sin(16 * p.getX(k) - time * (weather === "wind" ? 16 : 8) + i));
      p.needsUpdate = true;
    });
  };
}

// Ball designs by competition: accent and second colour on white panels
// (no greens: the graphic has to stand out against the pitch).
const BALL_COLOURS: [string, string][] = [
  ["#d7262e", "#13233f"],
  ["#1d58c8", "#f2b705"],
  ["#c61f5f", "#1d2a44"],
  ["#f26a1b", "#202734"],
  ["#7b2bc4", "#22c3d6"],
  ["#e3b21a", "#173a8c"],
  ["#0f9fb4", "#e2314b"],
  ["#202733", "#c8ef3d"],
];

/**
 * A modern six-panel ball: wavy panel seams pressed into the cover, a bold
 * graphic per panel in the competition's colours, mud in the rain and a wet
 * clear coat. Everything is drawn in the shader from the ball's own
 * direction, so it has no texture seams and shows the spin.
 */
export function ballMesh(snow: boolean, design: string | number = 0, wet = false, mud = 0) {
  let seed = 7;
  for (const c of String(design)) seed = (seed * 31 + c.charCodeAt(0)) >>> 0;
  const [accent, second] = BALL_COLOURS[seed % BALL_COLOURS.length];
  const material = new T.MeshPhysicalMaterial({
    color: snow ? 0xff6a10 : 0xf3f2ec,
    roughness: wet ? 0.24 : 0.4,
    clearcoat: wet ? 1 : 0.5,
    clearcoatRoughness: wet ? 0.05 : 0.28,
  });
  const uniforms = {
    ballAccent: { value: new T.Color(snow ? "#13233f" : accent) },
    ballSecond: { value: new T.Color(snow ? "#f3f2ec" : second) },
    ballStyle: { value: new T.Vector3((seed >>> 4) % 3, ((seed >>> 8) % 628) / 100, mud) },
  };
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader = "varying vec3 ballDir;\n" + shader.vertexShader.replace("#include <begin_vertex>", "#include <begin_vertex>\nballDir=position;");
    shader.fragmentShader =
      `varying vec3 ballDir;
      uniform vec3 ballAccent, ballSecond, ballStyle;
      float ballNoise(vec3 p){
        vec3 i=floor(p), f=fract(p); f=f*f*(3.-2.*f);
        float n=dot(i,vec3(1.,57.,113.));
        vec4 a=fract(sin(vec4(n,n+1.,n+57.,n+58.))*43758.55), b=fract(sin(vec4(n+113.,n+114.,n+170.,n+171.))*43758.55);
        vec4 m=mix(a,b,f.z); vec2 k=mix(m.xy,m.zw,f.y); return mix(k.x,k.y,f.x);
      }
      ` +
      shader.fragmentShader
        .replace(
          "#include <color_fragment>",
          `#include <color_fragment>
      vec3 n=normalize(ballDir);
      float tw=ballStyle.y;
      // Six panels around the cube axes, their seams bent into waves.
      vec3 q=n+.2*sin(3.1*n.yzx+tw);
      vec3 a=abs(q);
      float top=max(a.x,max(a.y,a.z));
      float mid=a.x+a.y+a.z-top-min(a.x,min(a.y,a.z));
      float seam=1.-smoothstep(.012,.03,top-mid);
      // Panel coordinates for its graphic.
      vec2 uv=a.x==top?q.yz/q.x:a.y==top?q.zx/q.y:q.xy/q.z;
      float face=a.x==top?sign(q.x):a.y==top?2.*sign(q.y):3.*sign(q.z);
      float turn=face*1.7+tw;
      uv=mat2(cos(turn),sin(turn),-sin(turn),cos(turn))*uv;
      float shape;
      if(ballStyle.x<.5){
        // A bold triangle with a thin echo.
        float tri=max(abs(uv.x)*.866+uv.y*.5,-uv.y);
        shape=step(tri,.32)+.5*step(abs(tri-.42),.025);
      }else if(ballStyle.x<1.5){
        // A swept band across each panel.
        float band=abs(uv.y+.28*sin(3.4*uv.x));
        shape=step(band,.12)+.5*step(abs(band-.19),.022);
      }else{
        // A chevron with a thin echo.
        float v=uv.y+.12-.62*abs(uv.x);
        shape=step(abs(v),.085)*step(abs(uv.x),.62)+.5*step(abs(v-.17),.022)*step(abs(uv.x),.55);
      }
      vec3 paint=shape>.9?ballAccent:shape>.4?ballSecond:diffuseColor.rgb;
      // Thin seam-side lines in the second colour.
      paint=mix(paint,ballSecond,(1.-smoothstep(.04,.05,top-mid))*smoothstep(.03,.04,top-mid)*.85);
      diffuseColor.rgb=paint*(1.-.6*seam);
      float dirt=min(1.,ballStyle.z*2.2)*smoothstep(.68,.9,ballNoise(n*6.)+.4*ballNoise(n*21.));
      diffuseColor.rgb=mix(diffuseColor.rgb,vec3(.26,.15,.06),dirt*.8);`,
        )
        .replace(
          "#include <roughnessmap_fragment>",
          `#include <roughnessmap_fragment>
      roughnessFactor=min(1.,roughnessFactor+.35*seam+.45*dirt);`,
        );
    turfOcclusion(shader);
  };
  const ball = new T.Mesh(new T.SphereGeometry(0.119, 40, 24), material);
  ball.userData.design = uniforms;
  ball.castShadow = ball.receiveShadow = true;
  return ball;
}
