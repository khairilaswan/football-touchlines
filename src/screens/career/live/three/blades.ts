import type { MatchFrame } from "../matchFrame";
import * as T from "three";
import { randomStream } from "./surfaces";

// One instanced tuft batch around the play. Wrap existing blade roots in
// world space as the camera tracks, shrinking them before they cross an edge.
export function grassBlades(scene: T.Scene, ground: T.MeshStandardMaterial, L: number, W: number, count: number, wind: boolean) {
  if (!count) return () => {};
  const random = randomStream(813);
  const roots = new Float32Array(4 * count);
  for (let k = 0; k < roots.length; k += 4) {
    roots[k] = random() * 16;
    roots[k + 1] = random() * 16;
    roots[k + 2] = random() * Math.PI * 2;
    roots[k + 3] = random();
  }
  const geo = new T.InstancedBufferGeometry();
  geo.instanceCount = count;
  geo.setAttribute("rootData", new T.InstancedBufferAttribute(roots, 4));
  geo.setAttribute(
    "position",
    new T.Float32BufferAttribute([-0.009, 0, 0, 0.009, 0, 0, 0.004, 1, 0.013, 0, 0, -0.008, 0, 0, 0.008, -0.018, 0.84, 0.004], 3),
  );
  geo.setAttribute(
    "normal",
    new T.Float32BufferAttribute(
      Array.from({ length: 18 }, (_, i) => +(i % 3 === 1)),
      3,
    ),
  );
  geo.setAttribute("uv", new T.Float32BufferAttribute(new Float32Array(12), 2));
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
      "uniform vec2 boots[6]; attribute vec4 rootData; uniform vec2 patchCentre, pitchSpan; uniform float elapsed; varying float bladeShade;\n" +
      s.vertexShader.replace(
        "#include <begin_vertex>",
        `
      vec2 rel=mod(rootData.xy-patchCentre+8.,16.)-8.;
      vec2 base=patchCentre+rel;
      float t=rootData.z;
      float weight=1.-smoothstep(5.,7.9,length(rel));
      float bend=sin(base.x*1.23+base.y*.85+elapsed)*position.y;
      vec2 offset=mat2(cos(t),sin(t),-sin(t),cos(t))*position.xz;
      offset.x+=bend*.012;
      for(int i=0;i<6;i++){
        vec2 diff=base-boots[i];
        float tread=1.-smoothstep(.07,.205,length(diff));
        offset+=diff*tread*.24*position.y;
        weight*=1.-.89*tread;
      }
      vec3 transformed=vec3(base.x+offset.x,position.y*(.021+rootData.w*.021)*weight,base.y+offset.y);
      vMapUv=(vec2(base.x,pitchSpan.y-base.y)+vec2(8.,-8.))/pitchSpan;
      bladeShade=.82+position.y*.31+rootData.w*.15;
    `,
      );
    // Both sides of a cut blade receive the same upward turf lighting.
    s.fragmentShader = s.fragmentShader.replace(
      "#include <normal_fragment_begin>",
      "#include <normal_fragment_begin>\n normal *= faceDirection;",
    );
    s.fragmentShader =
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
    focus.set(T.MathUtils.clamp(x, 0, L), T.MathUtils.clamp(z, 0, W));
    clock.value = time * (wind ? 5 : 2.3);
  };
}
