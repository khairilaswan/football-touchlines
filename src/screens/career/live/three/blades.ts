import type { MatchFrame } from "../matchFrame";
import * as T from "three";
import { randomStream } from "./surfaces";

// One instanced tuft batch around the play. Wrap existing blade roots in
// world space as the camera tracks, shrinking them before they cross an edge.
// `fine` is for matches: narrow, bent blades that stand in the turf of `lawnShader`.
export function grassBlades(scene: T.Scene, ground: T.MeshStandardMaterial, L: number, W: number, count: number, wind: boolean, fine = false) {
  if (!count) return () => {};
  const random = randomStream(813);
  const roots = new Float32Array(4 * count);
  for (let k = 0; k < roots.length; k += 4) {
    roots[k] = random() * 11;
    roots[k + 1] = random() * 11;
    roots[k + 2] = random() * Math.PI * 2;
    roots[k + 3] = random();
  }
  const geo = new T.InstancedBufferGeometry();
  geo.instanceCount = count;
  geo.setAttribute("rootData", new T.InstancedBufferAttribute(roots, 4));
  const position = fine
    ? bentBlades(random)
    : [
        -0.005, 0, 0, 0.005, 0, 0, 0.004, 1, 0.012,
        0, 0, -0.005, 0, 0, 0.005, -0.014, 0.84, 0.004,
        0.003, 0, -0.004, 0.01, 0, 0.003, 0.019, 0.94, -0.013,
        -0.009, 0, 0.003, -0.003, 0, -0.003, -0.011, 0.72, -0.014,
      ];
  geo.setAttribute("position", new T.Float32BufferAttribute(position, 3));
  geo.setAttribute("normal", new T.Float32BufferAttribute(position.map((_, i) => +(i % 3 === 1)), 3));
  geo.setAttribute("uv", new T.Float32BufferAttribute(new Float32Array((position.length / 3) * 2), 2));
  const focus = new T.Vector2(),
    clock = { value: 0 };
  // Share colour, roughness and reflection response with the surface below.
  const feet = Array.from({ length: 6 }, () => new T.Vector2());
  const point = new T.Vector3();
  const mat = ground.clone();
  mat.side = T.DoubleSide;
  mat.onBeforeCompile = (s, renderer) => {
    ground.onBeforeCompile(s, renderer);
    s.uniforms.boots = { value: feet };
    Object.assign(s.uniforms, { patchCentre: { value: focus }, elapsed: clock, pitchSpan: { value: new T.Vector2(L + 16, W + 16) } });
    s.vertexShader =
      (fine ? "uniform sampler2D trafficMap; uniform float bladeScale;\n" : "") +
      "uniform vec2 boots[6]; attribute vec4 rootData; uniform vec2 patchCentre, pitchSpan; uniform float elapsed; varying float bladeShade;\n" +
      s.vertexShader.replace(
        "#include <begin_vertex>",
        `
      vec2 rel=mod(rootData.xy-patchCentre+5.5,11.)-5.5;
      vec2 base=patchCentre+rel;
      float t=rootData.z;
      float weight=1.-smoothstep(3.1,5.45,length(rel));
      // No blades through the rubber backing of either shelter.
      vec2 bench=vec2(abs(abs(base.x-pitchSpan.x*.5+8.)-9.5),abs(base.y-pitchSpan.y+11.64));
      if(bench.x<5.01 && bench.y<.80)weight=0.;
      float bend=sin(base.x*1.23+base.y*.85+elapsed)*position.y;
      vec2 offset=mat2(cos(t),sin(t),-sin(t),cos(t))*position.xz;
      vMapUv=(vec2(base.x,pitchSpan.y-base.y)+vec2(8.,-8.))/pitchSpan;
      ${fine ? `
      // Pin roots to the surface. Worn patches expose more earth and the
      // mower bends tips in the direction used by the distant pitch.
      vec4 bed=texture2D(trafficMap,vMapUv);
      float lean=(bed.a*255.-128.)/127.;
      weight*=bladeScale*(1.-.87*min(1.,bed.g+bed.r*.30))*(1.-.55*bed.b);
      offset.y+=lean*.009*position.y*position.y*weight;
      offset.x+=bend*weight*${wind ? ".013" : ".0035"}*(.7+.3*rootData.w);` : "offset.x+=bend*.012;"}
      for(int i=0;i<6;i++){
        vec2 diff=base-boots[i];
        float tread=1.-smoothstep(.07,.205,length(diff));
        offset+=diff*tread*.24*position.y;
        weight*=1.-.89*tread;
      }
      vec3 transformed=vec3(base.x+offset.x,position.y*${fine ? "(.012+rootData.w*.016)" : "(.016+rootData.w*.017)"}*weight,base.y+offset.y);
      if(weight<=0.)transformed.y=-.04;
      bladeShade=${fine ? ".50+position.y*.80+(fract(rootData.w*7.3)-.5)*.36" : ".63+position.y*.59+rootData.w*.12"};
    `,
      );
    // Both sides of a cut blade receive the same upward turf lighting.
    s.fragmentShader = s.fragmentShader.replace(
      "#include <normal_fragment_begin>",
      "#include <normal_fragment_begin>\n normal *= faceDirection;",
    );
    s.fragmentShader =
      (fine ? "#define BLADE\n" : "") +
      "varying float bladeShade;\n" +
      s.fragmentShader.replace("#include <map_fragment>", "#include <map_fragment>\n diffuseColor.rgb *= bladeShade;");
  };
  const mesh = new T.Mesh(geo, mat);
  mesh.receiveShadow = true;
  mesh.frustumCulled = false;
  scene.add(mesh);
  return (x: number, z: number, time: number, close: boolean, boots: T.Bone[], coords: MatchFrame["coords"]) => {
    mesh.visible = close;
    if (!close) return;
    let n = 0;
    for (let k = 0; k < 44 && n < feet.length; k++) {
      const p = coords[k >> 1];
      if (!p || Math.hypot(p.xm - x, p.ym - z) > 8) continue;
      point.set(0, -0.078, 0.055);
      boots[k].localToWorld(point);
      if (point.y < 0.06) feet[n++].set(point.x, point.z);
    }
    while (n < feet.length) feet[n++].set(-100, -100);
    focus.set(T.MathUtils.clamp(x, -4, L + 4), T.MathUtils.clamp(z, -4, W + 4));
    clock.value = time * (wind ? 5 : 2.3);
  };
}

/** A tuft of five blades, each of three triangles that lean over as they rise. The height is 0 to 1. */
function bentBlades(random: () => number) {
  const out: number[] = [];
  for (let k = 0; k < 5; k++) {
    const turn = random() * Math.PI * 2,
      way = turn + (random() - 0.5) * 2;
    const x = (random() - 0.5) * 0.044,
      z = (random() - 0.5) * 0.044,
      tall = 0.62 + 0.38 * random(),
      lean = 0.006 + 0.012 * random(),
      wide = 0.0019 + 0.0008 * random();
    const at = (side: number, height: number, width: number) => [
      x + side * width * Math.cos(turn) + lean * height * height * Math.sin(way),
      height * tall,
      z - side * width * Math.sin(turn) + lean * height * height * Math.cos(way),
    ];
    const [a, b, c, d, tip] = [at(-1, 0, wide), at(1, 0, wide), at(-1, 0.6, wide * 0.8), at(1, 0.6, wide * 0.8), at(0, 1, 0)];
    out.push(...a, ...b, ...c, ...c, ...b, ...d, ...c, ...d, ...tip);
  }
  return out;
}
