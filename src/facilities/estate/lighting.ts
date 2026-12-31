import * as T from "three";
import type { EstateBudget } from "./budget";
import type { Sky } from "./cameras";
import { airCode, airTable, airTexture, cloudPainter, skyDome, sunTint, type Clouds } from "./atmosphere";
import { movingMaps, patchFor, serves, snap, sunAxes, type Patch } from "./cascades";

// Light for the open air: sun with cascaded shadows, sky, haze, lamps at dusk
// and what glass and metal mirror. Any lit material inside the site receives
// all of it through `receive`, without a change to the shader chunks of three.

interface Look {
  /** Where the sun stands, in degrees: bearing from +x to +z, height for the light, height for the colours of the sky. */
  sun: [number, number, number];
  /** Strength of the sun, and how much haze is in the air (1 is a clear day). */
  power: number;
  murk: number;
  /** Factor on the light of the air. */
  air: number;
  /** Light that has scattered many times: at the horizon, overhead, their strength, and how much of the clear sky is left. */
  veil?: [T.ColorRepresentation, T.ColorRepresentation, number, number];
  clouds: Clouds;
  /** Brightness of the sunny and the shaded side of a cloud. */
  cloudSun: number;
  cloudSky: [T.ColorRepresentation, number];
  ground: T.ColorRepresentation;
  /** Metres until the air hides two thirds, and its height. */
  haze: [number, number];
  /** Radius of the shadow edge in metres, and its growth per metre of distance on Ultra. */
  edge: [number, number];
  /** For Low, which has no light from the sky map. */
  fill: [T.ColorRepresentation, T.ColorRepresentation, number];
  /** Rooms: lamps and daylight. Outdoor lamps. */
  rooms: [number, number, number];
  grade: { exposure: number; saturation: number; lift: number[]; gain: number[] };
  glow: number;
}

const looks: Record<Sky, Look> = {
  Day: {
    sun: [144.8, 36, 36],
    power: 5.2,
    murk: 1,
    air: 1.35,
    clouds: { cover: 0.38, density: 9, base: 1.5, top: 2.9, size: [6.4, 5.2], fray: 0.5 },
    cloudSun: 1.9,
    cloudSky: [0x9db8dc, 0.62],
    ground: 0x7d8468,
    haze: [5200, 260],
    edge: [0.03, 0.0085],
    fill: [0xcfe2ff, 0x9a9880, 2.3],
    rooms: [0.15, 0.13, 0],
    grade: { exposure: 1.05, saturation: 1.02, lift: [0.001, 0.002, 0.004], gain: [0.975, 1, 1.09] },
    glow: 0.025,
  },
  Dusk: {
    sun: [144.8, 8, 1.6],
    power: 2.1,
    murk: 1.1,
    air: 2.4,
    veil: [0xb4a8b4, 0x2468d8, 0.52, 0.3],
    clouds: { cover: 0.4, density: 4, base: 3.6, top: 4.4, size: [9, 3.6], fray: 0.42 },
    cloudSun: 0.8,
    cloudSky: [0x6c84c8, 0.42],
    ground: 0x2b2c30,
    haze: [3600, 200],
    edge: [0.045, 0.011],
    fill: [0x8f9fd6, 0x5a4a48, 2.1],
    rooms: [0.8, 0.02, 9],
    grade: { exposure: 1.4, saturation: 1.05, lift: [0.002, 0.003, 0.01], gain: [0.95, 1, 1.02] },
    glow: 0.075,
  },
  Overcast: {
    sun: [144.8, 52, 52],
    power: 0.55,
    murk: 1,
    air: 0.35,
    veil: [0xc3cbd2, 0xb3bdc8, 0.62, 0],
    clouds: { cover: 0.74, density: 2.4, base: 1.1, top: 2.3, size: [7, 5], fray: 0.3 },
    cloudSun: 0.9,
    cloudSky: [0xa4b3c6, 0.8],
    ground: 0x5c6054,
    haze: [3000, 260],
    edge: [0.5, 0],
    fill: [0xdde6ee, 0x8f9088, 2.4],
    rooms: [0.3, 0.1, 0],
    grade: { exposure: 1.4, saturation: 1, lift: [0.001, 0.002, 0.004], gain: [0.985, 1, 1.02] },
    glow: 0.02,
  },
};

// A table takes some 100 ms, and the estate opens a new viewer after each change of its plan.
const tables = new Map<Sky, Uint16Array>();

/** Side of the square around the middle of the estate (see `dress`) with maps of the open sky and of the lamps. */
const ground = 800;
/** The far edge of what can throw a shadow. */
const plainSite = new T.Box3(new T.Vector3(-385, 0, -285), new T.Vector3(385, 42, 285));

/** Light that a lamp throws on the ground, in the coordinates of the object that carries it. */
export interface Pool {
  x: number;
  z: number;
  /** Height of the lamp. Above it all stays dark. */
  height: number;
  /** Half the width and depth of a field of lamps. */
  spread?: [number, number];
  /** Metres from the lamp, or from the edge of the field, to the last light. */
  reach: number;
  colour: T.ColorRepresentation;
  /** 1 lights a white floor below the lamp as brightly as white paper in the sun. */
  power: number;
}

const vertexHead = "varying vec3 vAway;\n";
const vertexBody = "\nvAway = mvPosition.xyz*mat3(viewMatrix);\n";
const hazeCode = `
varying vec3 vAway;
${airCode}
uniform vec2 hazeSize; // thickness per metre, height
vec3 hazed(vec3 colour){
  float far = length(vAway), rise = vAway.y/hazeSize.y;
  vec3 way = vAway/max(far,1e-4);
  float thick = hazeSize.x*far*exp(-max(cameraPosition.y,0.)/hazeSize.y)*(abs(rise)>.001 ? (1.-exp(-rise))/rise : 1.);
  way.y = max(way.y,0.)+.012;
  colour = mix(airLight(normalize(way)),colour,exp(-thick));
  // A few pixels of a large triangle beside the camera can arrive without a
  // number (seen with SwiftShader). Every blur after this would spread them.
  return colour.r+colour.g+colour.b<6e4 ? colour : vec3(.1);
}
`;
const openCode = `
uniform sampler2D openMap, lampMap;
uniform vec4 siteLight; // size of the maps, strength of the lamps, middle of the maps
float beyond = 1.; // share of a place that no shadow map reaches
// How much of the sky a place sees between buildings and under roofs.
float openSky(vec3 p, vec3 n){
  vec2 at = (p.xz+n.xz*1.3-siteLight.zw)/siteLight.x;
  vec3 seen = texture2D(openMap,vec2(at.x,-at.y)+.5).rgb;
  float open = mix(seen.r,1.,smoothstep(0.,1.,p.y/max(seen.g*64.,.4)));
  open *= mix(1.,.55,smoothstep(.6,3.,seen.b*64.-p.y));
  open = mix(open,1.,smoothstep(.45,.49,max(abs(at.x),abs(at.y))));
  // The wall itself hides one half, which its light does not count anyway.
  return mix(open,min(1.,open*1.7),1.-abs(n.y));
}
vec3 lampLight(vec3 p, vec3 n){
  vec2 at = (p.xz+n.xz*1.8-siteLight.zw)/siteLight.x;
  vec4 pool = texture2D(lampMap,vec2(at.x,-at.y)+.5);
  float up = p.y/max(pool.a*64.,.5);
  return pool.rgb*siteLight.y*(1.-smoothstep(.5,1.,up))*(.62+.38*n.y);
}
`;
const shadowCode = (count: number, soft: boolean, taps: number) => `
uniform highp sampler2DShadow sunDepth[${count}];
${soft ? `uniform highp sampler2D sunGap[${count}];` : ""}
uniform mat4 sunMatrix[${count}];
uniform vec4 sunCell[${count}]; // metres per texel across and up, metres in depth, texels per side
uniform vec3 sunRight, sunUp;
uniform vec3 sunEdge; // radius of the edge, growth with distance, turn of the pattern
vec2 spiral(int i, float count, float turn){
  float a = float(i)*2.3999632+turn;
  return sqrt((float(i)+.5)/count)*vec2(cos(a),sin(a));
}
float sunPart(highp sampler2DShadow depth${soft ? ", highp sampler2D gaps" : ""}, vec3 at, vec4 cell, vec2 lean, float turn){
  vec2 metre = 1./(cell.xy*cell.w);
  float texel = max(cell.x,cell.y), slack = texel*(.5+.9*length(lean)), radius = sunEdge.x;
  ${
    soft
      ? `
  // How far away is what hides the sun? A far edge blurs more.
  float gap = 0., hits = 0.;
  for(int i=0;i<10;i++){
    vec2 o = spiral(i,10.,turn)*max(.32,texel*2.);
    float behind = (at.z-dot(texture2D(gaps,at.xy+o*metre),UnpackFactors4))*cell.z+dot(o,lean)-slack;
    if(behind>0.){
      gap += behind;
      hits += 1.;
    }
  }
  if(hits<.5) return 1.;
  radius = clamp(gap/hits*sunEdge.y,.008,.4);`
      : ""
  }
  radius = max(radius,texel*1.25);
  float lit = 0.;
  for(int i=0;i<${taps};i++){
    vec2 o = spiral(i,${taps}.,turn)*radius;
    lit += texture(depth,vec3(at.xy+o*metre,at.z+(dot(o,lean)-slack)/cell.z));
  }
  return lit/${taps}.;
}
float sunlight(vec3 p, vec3 n){
  float facing = dot(n,sunWay);
  if(facing<=0.) return 0.;
  // A slope hides itself from the sun unless each sample follows it.
  vec2 lean = vec2(dot(n,sunRight),dot(n,sunUp))/max(facing,.08);
  float turn = 6.2831853*fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715)))+sunEdge.z);
  float lit = 1., left = 1.;
  vec3 at, off;
  float share;
  ${Array.from(
    { length: count },
    (_, i) => `
  if(left>.001){
    at = (sunMatrix[${i}]*vec4(p+n*sunCell[${i}].x*.6,1.)).xyz;
    off = abs(at-.5)*2.;
    // Hand over to the next map across a wide band.
    share = left*(1.-smoothstep(.8,.97,max(off.x,off.y)))*step(off.z,1.);
    if(share>0.) lit -= share*(1.-sunPart(sunDepth[${i}]${soft ? `,sunGap[${i}]` : ""},at,sunCell[${i}],lean,turn));
    left -= share;
  }`,
  ).join("")}
  beyond = left;
  return lit;
}
`;
const mirrorCode = `
uniform samplerCube mirrorMap;
uniform vec4 mirrorAt; // where it was taken, how much it counts
// What a pane mirrors lies on the ground or some way off, not at the end of the world.
vec3 mirrored(vec3 p, vec3 n){
  vec3 way = reflect(normalize(vAway),n);
  float far = way.y<-.001 ? min(p.y/-way.y,70.) : 70.;
  return textureLod(mirrorMap,p+way*far-mirrorAt.xyz,.4+log2(1.+length(vAway)*.02)).rgb;
}
`;
const [beforeSun, , afterSun] = T.ShaderChunk.lights_fragment_begin.split(
  /(#if \( NUM_DIR_LIGHTS > 0 \) && defined\( RE_Direct \)[^]*?)(?=#if \( NUM_RECT_AREA_LIGHTS)/,
);

/** Replace the parts of a built-in shader that deal with sun, sky and fog. */
export function outdoors(shader: T.WebGLProgramParametersWithUniforms, budget: EstateBudget) {
  const swap = (text: string, parts: Record<string, string>) =>
    Object.entries(parts).reduce((all, [name, code]) => all.replace(`#include <${name}>`, () => code), text);
  shader.vertexShader =
    vertexHead +
    swap(shader.vertexShader, {
      project_vertex: "#include <project_vertex>" + vertexBody,
      shadowmap_pars_vertex: "",
      shadowmap_vertex: "",
      fog_pars_vertex: "",
      fog_vertex: "",
    });
  const lit = shader.fragmentShader.includes("#include <lights_fragment_begin>");
  shader.fragmentShader = swap(shader.fragmentShader, {
    // Rooms use the same materials. They have no sun, and nothing of this.
    fog_pars_fragment: lit ? "" : hazeCode,
    shadowmap_pars_fragment: `
    #if NUM_DIR_LIGHTS > 0
      ${hazeCode + openCode + (budget.cascades ? shadowCode(budget.cascades, budget.softShadows, budget.shadowTaps) : "")}
      #ifdef GLAZED
        ${mirrorCode}
      #endif
    #endif`,
    lights_fragment_begin: `
    ${beforeSun}
    #if NUM_DIR_LIGHTS > 0
      // The first lamp is the sun. The others only carry its shadow maps.
      vec3 place = cameraPosition+vAway, facing = inverseTransformDirection(nonPerturbedNormal,viewMatrix);
      getDirectionalLightInfo(directionalLights[0],directLight);
      #ifdef LEAFY
        // A crown has no side towards the sun: light reaches every leaf that no other one hides, also from behind.
        // The define says how many metres it gets in.
        ${budget.cascades ? "if(receiveShadow) directLight.color *= sunlight(place+sunWay*LEAFY,sunWay);" : ""}
        // Without a map, the far side of a crown is dark, and a low sun reaches only the outer trees of a wood.
        directLight.color *= mix(1.,(.3+.7*smoothstep(-.3,.7,dot(facing,sunWay)))*min(1.,.3+1.3*sunWay.y),beyond);
      #else
        ${budget.cascades ? "if(receiveShadow) directLight.color *= sunlight(place,facing);" : ""}
      #endif
      RE_Direct(directLight,geometryPosition,geometryNormal,geometryViewDir,geometryClearcoatNormal,material,reflectedLight);
    #endif
    ${afterSun}`,
    lights_fragment_maps: `
    #include <lights_fragment_maps>
    #if NUM_DIR_LIGHTS > 0
      float open = openSky(place,facing);
      #ifdef LEAFY
        open = mix(open,1.,LEAFY<.1 ? .85 : .5); // the map takes a crown for a roof, and a hedge for a wall
      #endif
      irradiance = irradiance*open+lampLight(place,facing)*PI;
      iblIrradiance *= open;
      #ifdef RE_IndirectSpecular
        radiance *= mix(1.,open,.8);
        #if defined(GLAZED) && defined(USE_ENVMAP)
          if((glazed || lacquer) && mirrorAt.w>0.) radiance = mirrored(place,inverseTransformDirection(normal,viewMatrix))*mirrorAt.w;
        #endif
      #endif
    #endif`,
    opaque_fragment: lit
      ? `#include <opaque_fragment>
    #if NUM_DIR_LIGHTS > 0
      gl_FragColor.rgb = hazed(gl_FragColor.rgb);
    #endif`
      : `#include <opaque_fragment>
      gl_FragColor.rgb = hazed(gl_FragColor.rgb);`,
    fog_fragment: "",
    tonemapping_fragment: `
    #ifdef TONE_MAPPING
      gl_FragColor.rgb = shown(gl_FragColor.rgb);
    #endif`,
  });
}

/**
 * What lights somebody who comes and goes. A player has six textures of his own, and Direct3D
 * allows a shader 16. So the shadows on him have no soft edge, which would take one more per map.
 */
export const guests = (budget: EstateBudget): EstateBudget => ({ ...budget, softShadows: false });

/** `top` is the height of the tallest roof, if the site is not the estate of a club. */
export function exterior(renderer: T.WebGLRenderer, scene: T.Scene, budget: EstateBudget, rooms: T.Vector3, top?: number) {
  const moving = movingMaps(budget.cascades),
    count = budget.cascades;
  const float = renderer.extensions.has("EXT_color_buffer_float") || renderer.extensions.has("EXT_color_buffer_half_float");
  const sunWay = new T.Vector3(0, 1, 0);
  const site = plainSite.clone();
  let axes = sunAxes(new T.Vector3(1, 1, 0)),
    look = looks.Day,
    current: Sky | undefined;

  // Sky
  const air = airTexture(),
    painter = cloudPainter(renderer, budget.clouds);
  const uniforms = {
    airMap: { value: air },
    sunWay: { value: sunWay },
    hazeSize: { value: new T.Vector2() },
    cloudMap: { value: painter.map },
    cloudSun: { value: new T.Color() },
    cloudSky: { value: new T.Color() },
    sunDisc: { value: new T.Color() },
    ground: { value: new T.Color() },
    bare: { value: 0 },
    openMap: { value: null as T.Texture | null },
    lampMap: { value: null as T.Texture | null },
    siteLight: { value: new T.Vector4(ground, 0, 0, 0) },
    sunDepth: { value: [] as T.Texture[] },
    sunGap: { value: [] as T.Texture[] },
    sunMatrix: { value: [] as T.Matrix4[] },
    sunCell: { value: [] as T.Vector4[] },
    sunRight: { value: new T.Vector3() },
    sunUp: { value: new T.Vector3() },
    sunEdge: { value: new T.Vector3() },
    mirrorMap: { value: null as T.Texture | null },
    mirrorAt: { value: new T.Vector4() },
  };
  const dome = skyDome(uniforms);
  scene.add(dome);

  // Lamps for three.js. The first is the sun, and each one brings a shadow map.
  const sun = Array.from({ length: Math.max(1, count) }, () => new T.DirectionalLight(0, 0));
  const patches: (Patch | undefined)[] = [],
    cells = sun.map(() => new T.Vector4());
  for (const lamp of sun) {
    scene.add(lamp, lamp.target);
    if (!count) break;
    const { shadow } = lamp;
    lamp.castShadow = true;
    shadow.autoUpdate = false;
    shadow.mapSize.setScalar(Math.min(budget.shadowSize, renderer.capabilities.maxTextureSize));
    // The graphics card compares and blends four depths at a time in a depth texture. Colour is only for the soft edge.
    const depth = new T.DepthTexture(shadow.mapSize.x, shadow.mapSize.y, T.UnsignedIntType);
    depth.compareFunction = T.LessEqualCompare;
    depth.magFilter = depth.minFilter = T.LinearFilter;
    shadow.map = new T.WebGLRenderTarget(shadow.mapSize.x, shadow.mapSize.y, {
      depthTexture: depth,
      format: budget.softShadows ? T.RGBAFormat : T.RedFormat,
      minFilter: T.NearestFilter,
      magFilter: T.NearestFilter,
    });
  }
  const hemisphere = new T.HemisphereLight(0, 0, 0);
  scene.add(hemisphere);

  /** Aim one shadow map. Without a patch it covers the whole estate. */
  function aim(index: number, patch?: Patch) {
    const lamp = sun[index],
      { shadow } = lamp,
      { camera, mapSize } = shadow;
    let half = [patch?.radius ?? 0, patch?.radius ?? 0],
      centre = patch?.centre ?? site.getCenter(new T.Vector3());
    if (!patch) {
      const size = site.getSize(new T.Vector3()).divideScalar(2);
      if (top) centre.y = size.y = top / 2;
      half = [axes.right, axes.up].map((a) => Math.abs(a.x) * size.x + Math.abs(a.y) * size.y + Math.abs(a.z) * size.z);
    }
    const texel = half.map((h) => (2 * h) / mapSize.x);
    if (patch) centre = snap(centre, axes, texel[0]);
    // Long shadows at dusk come from far outside the patch.
    const back = patch ? patch.radius + (top ?? 48) / Math.max(0.12, sunWay.y) : 640,
      front = patch ? patch.radius * 1.1 + 20 : 640;
    lamp.target.position.copy(centre);
    lamp.position.copy(centre).addScaledVector(sunWay, back);
    Object.assign(camera, { left: -half[0], right: half[0], top: half[1], bottom: -half[1], near: 0, far: back + front });
    camera.updateProjectionMatrix();
    lamp.updateMatrixWorld();
    lamp.target.updateMatrixWorld();
    shadow.updateMatrices(lamp);
    cells[index].set(texel[0], texel[1], back + front, mapSize.x);
    patches[index] = patch;
    // The last map always covers the whole estate. Any other that should do so shares it and is not drawn.
    const drawn = patch ? index : count - 1,
      { matrix, map } = sun[drawn].shadow;
    shadow.needsUpdate = drawn === index;
    renderer.shadowMap.needsUpdate = true;
    uniforms.sunMatrix.value[index] = matrix;
    uniforms.sunCell.value[index] = cells[drawn];
    uniforms.sunDepth.value[index] = map!.depthTexture!;
    uniforms.sunGap.value[index] = map!.texture;
  }

  // Maps of the ground from above: what stands there, how open the sky is, and the lamps.
  const above = new T.OrthographicCamera(-ground / 2, ground / 2, ground / 2, -ground / 2, 0, 400);
  above.position.y = 300;
  above.up.set(0, 0, -1);
  above.lookAt(0, 0, 0);
  const sheet = { minFilter: T.LinearFilter, magFilter: T.LinearFilter };
  const heights = new T.WebGLRenderTarget(1024, 1024, { ...sheet, format: T.RedFormat }),
    openness = new T.WebGLRenderTarget(1024, 1024, { ...sheet, depthBuffer: false }),
    lamps = new T.WebGLRenderTarget(1024, 1024, { ...sheet, depthBuffer: false, type: float ? T.HalfFloatType : T.UnsignedByteType });
  uniforms.openMap.value = openness.texture;
  uniforms.lampMap.value = lamps.texture;
  const survey = new T.ShaderMaterial({
    side: T.DoubleSide,
    vertexShader: `varying float height;
    void main(){
      vec4 place = vec4(position,1.);
      #ifdef USE_INSTANCING
        place = instanceMatrix*place;
      #endif
      place = modelMatrix*place;
      height = place.y;
      gl_Position = projectionMatrix*viewMatrix*place;
    }`,
    fragmentShader: `varying float height;void main(){gl_FragColor=vec4(clamp(height/64.,0.,1.),0.,0.,1.);}`,
  });
  const lookUp = new T.ShaderMaterial({
    uniforms: { heights: { value: heights.texture } },
    depthTest: false,
    depthWrite: false,
    vertexShader: `varying vec2 coord;void main(){coord=uv;gl_Position=vec4(position.xy,0.,1.);}`,
    // The highest thing in twelve directions hides the lower part of the sky there.
    fragmentShader: `uniform sampler2D heights;varying vec2 coord;
    void main(){
      float open=0.,height=0.,weight=.001,cover=0.;
      for(int i=0;i<12;i++){
        float a=(float(i)+.5)*.5235988,top=0.;
        vec2 way=vec2(cos(a),sin(a));
        for(int k=0;k<8;k++){
          float r=1.1*pow(1.75,float(k)),h=texture2D(heights,coord+way*r/${ground}.).r*64.;
          float rise=max(0.,h-.35)/r;
          if(rise>top)top=rise;
          float hidden=rise*rise/(1.+rise*rise);
          height+=h*hidden;
          weight+=hidden;
          if(k<1)cover=max(cover,h);
        }
        open+=1./(1.+top*top);
      }
      cover=min(cover,texture2D(heights,coord).r*64.);
      gl_FragColor=vec4(max(.24,open/12.),height/weight/64.,cover/64.,1.);
    }`,
  });
  const flat = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1),
    quad = new T.Mesh(new T.PlaneGeometry(2, 2), lookUp);
  const poolShader = new T.ShaderMaterial({
    depthTest: false,
    depthWrite: false,
    transparent: true,
    blending: T.CustomBlending,
    blendSrc: T.OneFactor,
    blendDst: T.OneFactor,
    blendEquationAlpha: T.MaxEquation,
    vertexShader: `
    attribute vec4 lamp; // half width, half depth, height, reach
    attribute vec3 tone;
    varying vec2 at;
    varying vec3 vTone;
    varying vec4 vLamp;
    void main(){
      at = position.xz*(lamp.xy+lamp.w);
      vTone = tone;
      vLamp = lamp;
      gl_Position = projectionMatrix*viewMatrix*instanceMatrix*vec4(at.x,0.,at.y,1.);
    }`,
    fragmentShader: `
    varying vec2 at;
    varying vec3 vTone;
    varying vec4 vLamp;
    void main(){
      float d = length(max(abs(at)-vLamp.xy,0.)), k = d/max(vLamp.z,1.);
      float light = pow(1.+k*k,-2.)*(1.-smoothstep(.55,1.,d/vLamp.w));
      gl_FragColor = vec4(vTone*light,light>.002 ? vLamp.z/64. : 0.);
    }`,
  });
  const plate = new T.PlaneGeometry(2, 2).rotateX(-Math.PI / 2);

  function lightPools(content: T.Scene) {
    const found: { pool: Pool; place: T.Matrix4 }[] = [];
    content.traverse((o) => (o.userData.pools as Pool[] | undefined)?.forEach((pool) => found.push({ pool, place: o.matrixWorld })));
    const geometry = plate.clone(),
      mesh = new T.InstancedMesh(geometry, poolShader, found.length),
      shape = new Float32Array(found.length * 4),
      tones = new Float32Array(found.length * 3),
      tone = new T.Color();
    found.forEach(({ pool: { x, z, height, spread = [0, 0], reach, colour, power }, place }, i) => {
      mesh.setMatrixAt(i, place.clone().multiply(new T.Matrix4().makeTranslation(x, 0, z)));
      shape.set([...spread, height, reach], i * 4);
      tone
        .set(colour)
        .multiplyScalar(power)
        .toArray(tones, i * 3);
    });
    geometry.setAttribute("lamp", new T.InstancedBufferAttribute(shape, 4));
    geometry.setAttribute("tone", new T.InstancedBufferAttribute(tones, 3));
    mesh.frustumCulled = false;
    renderer.setRenderTarget(lamps);
    renderer.setClearColor(0, 0);
    renderer.clear();
    if (found.length) renderer.render(mesh, above);
    geometry.dispose();
    mesh.dispose();
  }

  // Reflections
  const filter = budget.reflections && float ? new T.PMREMGenerator(renderer) : undefined;
  const mirror = filter && new T.WebGLCubeRenderTarget(budget.mirror, { type: T.HalfFloatType, generateMipmaps: true });
  if (mirror) mirror.texture.minFilter = T.LinearMipmapLinearFilter;
  const eye = mirror && new T.CubeCamera(0.4, 9000, mirror);
  let open: T.WebGLRenderTarget | undefined, // light of the bare sky
    around: T.WebGLRenderTarget | undefined; // light with the estate in it
  const vault = new T.Scene();

  let content: T.Scene | undefined,
    fresh = false,
    due = false,
    timer = 0;

  // Not a mark in userData: a clone copies that, but not the shader code.
  const received = new WeakSet<T.Material>();
  function receive(material: T.Material, budget: EstateBudget) {
    if (received.has(material)) return;
    if (!(
      material instanceof T.MeshStandardMaterial ||
      material instanceof T.MeshLambertMaterial ||
      material instanceof T.MeshBasicMaterial
    ))
      return;
    received.add(material);
    const inner = material.onBeforeCompile,
      key = material.customProgramCacheKey();
    material.onBeforeCompile = (shader, gl) => {
      inner.call(material, shader, gl);
      Object.assign(shader.uniforms, uniforms);
      outdoors(shader, budget);
    };
    material.customProgramCacheKey = () => key + "outdoors" + budget.softShadows;
  }
  /** Lamps and lit signs have two strengths in `userData.glow`: by day and at dusk. */
  function shine(material: T.Material) {
    const glow = material.userData.glow as [number, number] | undefined;
    if (!glow) return;
    const strength = glow[current === "Dusk" ? 1 : 0];
    if (material instanceof T.MeshBasicMaterial) material.color.setScalar(strength);
    else (material as T.MeshStandardMaterial).emissiveIntensity = strength;
  }

  function capture() {
    if (!content || !filter || !mirror || !eye || !open) return;
    due = false;
    // One moving map would leave most of the picture without shadows.
    const kept = patches.slice();
    if (count === 1) aim(0);
    scene.environment = open.texture;
    uniforms.mirrorAt.value.w = 0;
    uniforms.mirrorMap.value = null;
    eye.update(renderer, scene);
    vault.background = mirror.texture;
    around?.dispose();
    around = filter.fromScene(vault);
    scene.environment = around.texture;
    uniforms.mirrorMap.value = mirror.texture;
    uniforms.mirrorAt.value.w = 1;
    if (count === 1) aim(0, kept[0]);
  }

  return {
    /**
     * Light new content. Glass mirrors what stands around `position`, once `soon` has taken a picture there.
     * `middle` is the middle of the site, and `grown` how much longer and wider than usual it is.
     */
    dress(next: T.Scene, position: T.Vector3, middle = { x: 0, z: 0 }, grown = { x: 0, z: 0 }) {
      content = next;
      const { min, max } = plainSite;
      site.min.set(min.x + middle.x - grown.x / 2, min.y, min.z + middle.z - grown.z / 2);
      site.max.set(max.x + middle.x + grown.x / 2, max.y, max.z + middle.z + grown.z / 2);
      above.position.setX(middle.x).setZ(middle.z);
      above.updateMatrixWorld();
      uniforms.siteLight.value.setZ(middle.x).setW(middle.z);
      next.traverse((o) => {
        if (!(o instanceof T.Mesh)) return;
        for (const material of [o.material].flat() as T.Material[]) {
          receive(material, budget);
          shine(material);
        }
        o.receiveShadow = true;
      });
      eye?.position.copy(position);
      uniforms.mirrorAt.value.setX(position.x).setY(position.y).setZ(position.z);
      fresh = true;
    },
    /** Light something that comes and goes, and is not part of the site. */
    receive(root: T.Object3D) {
      root.traverse((o) => {
        if (o instanceof T.Mesh) ([o.material].flat() as T.Material[]).forEach((material) => receive(material, guests(budget)));
      });
    },
    /** Which way the sun is. */
    sunWay,
    /** Draw the shadows around the eye again, because somebody has moved. */
    moved() {
      moving.forEach((_, i) => {
        if (patches[i]) sun[i].shadow.needsUpdate = renderer.shadowMap.needsUpdate = true;
      });
    },
    /** Take that picture when no other change follows for a moment, then draw. */
    soon(draw: () => void) {
      if (!filter) return;
      clearTimeout(timer);
      timer = window.setTimeout(() => {
        due = true;
        draw();
      }, 320);
    },
    sky(mode: Sky) {
      if (current === mode) return false;
      current = mode;
      look = looks[mode];
      const [bearing, height, colours] = look.sun.map(T.MathUtils.degToRad);
      sunWay.set(Math.cos(height) * Math.cos(bearing), Math.sin(height), Math.cos(height) * Math.sin(bearing));
      axes = sunAxes(sunWay);
      uniforms.sunRight.value.copy(axes.right);
      uniforms.sunUp.value.copy(axes.up);
      const tint = sunTint(height, look.murk),
        peak = Math.max(...tint);
      // The strength of the light outside the air, so that sun and sky belong together.
      const above = look.power / peak;
      const kept = tables.get(mode);
      const table = kept ?? airTable(colours, look.murk, above * look.air);
      tables.set(mode, table);
      if (look.veil && !kept) {
        const [low, high, strength, rest] = look.veil;
        const a = new T.Color(low).multiplyScalar(strength),
          b = new T.Color(high).multiplyScalar(strength),
          c = new T.Color();
        for (let i = 0; i < table.length / 2; i += 4) {
          c.copy(a).lerp(b, Math.floor(i / 128) / 63);
          c.toArray().forEach((value, k) => {
            table[i + k] = T.DataUtils.toHalfFloat(value + T.DataUtils.fromHalfFloat(table[i + k]) * rest);
          });
        }
      }
      (air.image.data as unknown as Uint16Array).set(table);
      air.needsUpdate = true;
      const beam = new T.Color().fromArray(tint).multiplyScalar(above);
      sun[0].color.copy(beam).multiplyScalar(1 / look.power);
      // Without shadows the sun reaches too much, and a low sun most of all.
      sun[0].intensity = look.power * (count ? 1 : Math.min(0.6, sunWay.y * 2.4));
      uniforms.sunDisc.value.copy(beam).multiplyScalar(mode === "Overcast" ? 0 : 30);
      uniforms.cloudSun.value.copy(beam).multiplyScalar(look.cloudSun / look.power);
      uniforms.cloudSky.value.set(look.cloudSky[0]).multiplyScalar(look.cloudSky[1]);
      uniforms.ground.value.set(look.ground).multiplyScalar(look.power * sunWay.y * 0.32 + 0.1);
      uniforms.hazeSize.value.set(1 / look.haze[0], look.haze[1]);
      uniforms.siteLight.value.y = mode === "Dusk" ? 2 : 0;
      uniforms.sunEdge.value.set(...look.edge, 0);
      hemisphere.color.set(look.fill[0]);
      hemisphere.groundColor.set(look.fill[1]);
      hemisphere.intensity = filter ? 0 : look.fill[2];
      rooms.set(...look.rooms);
      painter.paint(sunWay, look.clouds);
      if (filter) {
        uniforms.bare.value = 1;
        vault.background = null;
        vault.add(dome);
        open?.dispose();
        open = filter.fromScene(vault, 0, 0.1, 10);
        scene.add(dome);
        uniforms.bare.value = 0;
        scene.environment = open.texture;
        due = !!content;
      }
      content?.traverse((o) => {
        if (o instanceof T.Mesh) [o.material].flat().forEach(shine);
      });
      for (let i = 0; i < count; i++) aim(i, patches[i]);
      return true;
    },
    look: () => look,
    /** Before each picture of the exterior. `turn` moves the shadow pattern between frames that add up. */
    prepare(camera: T.PerspectiveCamera, turn: number) {
      uniforms.sunEdge.value.z = turn;
      camera.updateMatrixWorld();
      moving.forEach((reach, i) => {
        const wanted = patchFor(camera, reach, top);
        // From high above the map of the whole estate does the job of all.
        const all = wanted.radius > 300 ? undefined : wanted;
        if (fresh || (all ? !serves(patches[i], all) : patches[i])) aim(i, all);
      });
      if (fresh && content) {
        if (count > moving.length) aim(count - 1);
        content.updateMatrixWorld();
        const before = renderer.getRenderTarget();
        content.overrideMaterial = survey;
        renderer.setRenderTarget(heights);
        renderer.setClearColor(0, 1);
        renderer.render(content, above);
        content.overrideMaterial = null;
        renderer.setRenderTarget(openness);
        renderer.render(quad, flat);
        lightPools(content);
        renderer.setRenderTarget(before);
        fresh = false;
      }
      if (due) capture();
    },
    dispose() {
      clearTimeout(timer);
      sun.forEach((lamp) => lamp.dispose());
      hemisphere.dispose();
      for (const thing of [
        air,
        painter,
        heights,
        openness,
        lamps,
        survey,
        lookUp,
        poolShader,
        plate,
        quad.geometry,
        dome.geometry,
        dome.material,
      ])
        thing.dispose();
      open?.dispose();
      around?.dispose();
      mirror?.dispose();
      filter?.dispose();
    },
  };
}
