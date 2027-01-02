import * as T from "three";
import type { EstateBudget } from "./budget";

// Light for one closed room where nothing moves. It is worked out once on the
// graphics card, when somebody comes in: each small piece of a lamp draws one
// shadow map, and a grid of points in the air adds up what reaches it. The
// faces of the room do the same with the light that they throw back. All
// shadows are then as soft as the lamps are large, and cost nothing later.

/** A flat piece of a lamp, or of a wall that throws light back. */
export interface Glow {
  at: T.Vector3;
  /** The way it faces. */
  way: T.Vector3;
  /** Square metres. */
  area: number;
  /** Its brightness. White paper in good light is 1. For a wall, its colour. */
  tone: T.Color;
  /** In a home with walls between the rooms, faces only throw back light that starts in their own room. */
  room?: string;
}

/** Whatever stands in the way of the light has to be on this layer. */
export const casts = 2;

/** Half the width of a shadow map, one metre in front of the lamp. */
const spread = 3;
const near = 0.03,
  far = 15;
/** Unit of the stored light. Brighter places are cut off. */
const scale = "2.5";

/** How bright white paper at `at` is that faces `way`, if nothing stands between. */
function shine({ at: from, way, area }: Glow, at: T.Vector3, facing: T.Vector3) {
  const d = at.clone().sub(from),
    // A face does not light itself.
    square = d.lengthSq() || 1;
  return (area * Math.max(0, d.dot(way)) * Math.max(0, -d.dot(facing))) / (square * (Math.PI * square + area));
}

/** Light that has gone back and forth between the faces three times. */
function thrownBack(lamps: Glow[], faces: Glow[]) {
  const total = faces.map(() => new T.Color(0));
  let sources = lamps;
  for (let round = 0; round < 3; round++)
    sources = faces.map((face, i) => {
      const tone = new T.Color(0),
        part = new T.Color();
      for (const source of sources) if (source.room === face.room) tone.add(part.copy(source.tone).multiplyScalar(shine(source, face.at, face.way)));
      total[i].add(tone.multiply(face.tone));
      return { ...face, tone };
    });
  // A little more than what is true: the eye gets used to a dim ceiling, a picture does not.
  return faces.map((face, i) => ({ ...face, tone: total[i].multiplyScalar(1.9) }));
}

const gather = `
layout(location=0) out highp vec4 mean;
layout(location=1) out highp vec4 lean;
uniform highp sampler2DShadow depths;
uniform highp sampler2D glows; // a column for each: place and area, way, tone
uniform vec3 size, grid;
uniform float clear;
uniform vec2 pages;
uniform int lamps, tiles;
uniform float slack; // follows the size of one texel of a shadow map
void main(){
  vec2 at = floor(gl_FragCoord.xy), page = floor(at/grid.xz);
  vec3 cell = vec3(at.x-page.x*grid.x,page.x+page.y*pages.x,at.y-page.y*grid.z);
  if(cell.y>=grid.y) discard;
  vec3 p = ((cell+.5)/grid-vec3(.5,0.,.5))*size, sum = vec3(0.), turn = vec3(0.);
  float total = 0.;
  for(int i=0;i<lamps;i++){
    vec4 spot = texelFetch(glows,ivec2(i,0),0);
    vec3 d = p-spot.xyz, way = texelFetch(glows,ivec2(i,1),0).xyz;
    float ahead = dot(d,way);
    if(ahead<.02) continue;
    vec3 right = normalize(cross(way,abs(way.y)>.9 ? vec3(1.,0.,0.) : vec3(0.,1.,0.)));
    vec2 uv = vec2(dot(d,right),dot(d,cross(right,way)))/(ahead*${spread.toFixed(1)});
    // The map does not reach light that leaves a lamp flat under the ceiling. The steepest ray in it
    // that goes the same way tells whether something stands there. Above 'clear' nothing does.
    float beyond = max(1.,max(abs(uv.x),abs(uv.y))/.97), depth = ahead*beyond;
    float z = max(${near}, depth-.015-depth*slack), row = float(i/tiles);
    vec2 tile = (vec2(float(i)-row*float(tiles),row)+uv/beyond*.5+.5)/float(tiles);
    float lit = textureLod(depths,vec3(tile,${(far / (far - near)).toFixed(6)}*(1.-${near}/z)),0.);
    if(way.y<-.9) lit = mix(lit,1.,smoothstep(clear-.4,clear,p.y)*step(1.01,beyond));
    float square = dot(d,d), away = sqrt(square);
    float power = spot.w*ahead/(away*(3.14159*square+spot.w))*lit;
    vec3 light = texelFetch(glows,ivec2(i,2),0).rgb*power;
    float strength = dot(light,vec3(.2126,.7152,.0722));
    sum += light;
    turn -= d/away*strength;
    total += strength;
  }
  // A point inside a solid gets no light. It must not darken its neighbours, so it does not count.
  float air = step(1e-4,total);
  float grit = fract(52.9829*fract(dot(at,vec2(.06711056,.00583715))))-.5;
  mean = vec4(sqrt(sum*.25/UNIT)+grit/255.,1.)*air;
  lean = vec4(turn/max(total,1e-4)*.5+.5,1.)*air;
}`;

const lookUp = `
#define UNIT ${scale}
uniform sampler2D roomMean, roomLean;
uniform vec3 roomSize, roomGrid;
uniform vec2 roomPages;
varying vec3 vRoom;
vec3 airMean, airLean;
void feelAir(vec3 p, vec3 facing){
  // One step away from the face, or its own inside would count.
  vec3 g = clamp((p+facing*roomSize/roomGrid)/roomSize*roomGrid+vec3(roomGrid.x*.5,0.,roomGrid.z*.5)-.5,vec3(0.),roomGrid-1.001);
  float low = floor(g.y), up = g.y-low;
  vec2 whole = roomGrid.xz*roomPages, spot = (g.xz+.5)/whole;
  vec2 a = spot+vec2(mod(low,roomPages.x),floor(low/roomPages.x))/roomPages;
  vec2 b = spot+vec2(mod(low+1.,roomPages.x),floor((low+1.)/roomPages.x))/roomPages;
  vec4 m = mix(texture2D(roomMean,a),texture2D(roomMean,b),up), l = mix(texture2D(roomLean,a),texture2D(roomLean,b),up);
  float open = max(m.a,.004);
  m.rgb /= open;
  airMean = m.rgb*m.rgb*UNIT+.004;
  airLean = l.rgb/open*2.-1.;
  // Beyond the dressing room's probe volume the players pass under the
  // corridor strip lights. Blend through the doorway instead of clamping to the dark wall.
  float beyond = p.z - .5*roomSize.z;
  if (beyond > -.28) {
    float mixIn = smoothstep(-.28, .62, beyond);
    float strip = cos((beyond-1.28)*2.244);
    airMean = mix(airMean, vec3(.31,.36,.42)*(.95+.27*strip), mixIn);
    airLean = mix(airLean, vec3(0.,.47,.18), mixIn);
  }
}
// How bright white paper is that faces this way: the curve of Geomerics for light that comes mostly from one side.
vec3 airLight(vec3 facing){
  float side = min(length(airLean),.98), low = (1.-side)/(1.+side), power = 1.+2.*side;
  float q = .5+.5*dot(airLean/max(side,1e-4),facing);
  return airMean*(low+(1.-low)*(power+1.)*pow(max(q,0.),power));
}
#if defined(USE_ENVMAP) && defined(ENVMAP_TYPE_CUBE_UV)
uniform vec3 roomEye, mirrorLow, mirrorHigh;
// The picture was taken from one point. Follow the ray to the wall that it hits, and look at that place from there.
vec3 roomMirror(vec3 p, vec3 way, float rough){
  vec3 off = max(mirrorLow-p,p-mirrorHigh);
  p = clamp(p,mirrorLow+.01,mirrorHigh-.01);
  way += vec3(equal(way,vec3(0.)))*1e-4;
  vec3 reach = max((mirrorHigh-p)/way,(mirrorLow-p)/way);
  // Other rooms of a home do not show in it. They mirror the light in their own air.
  return mix(textureCubeUV(envMap,p+way*min(reach.x,min(reach.y,reach.z))-roomEye,rough).rgb,airLight(way)*.8,smoothstep(.55,.9,max(off.x,off.z)));
}
#endif
`;

/**
 * Light and reflections of a room of `size` metres around the middle of its floor. `mirrored` is the part that shows in
 * reflections, half a metre smaller on each side, and the place that they are seen from.
 */
export function roomLight(
  renderer: T.WebGLRenderer,
  budget: EstateBudget,
  size: T.Vector3,
  mirrored = {
    box: new T.Box3(new T.Vector3(0.5 - size.x / 2, 0, 0.5 - size.z / 2), new T.Vector3(size.x / 2 - 0.5, size.y, size.z / 2 - 0.5)),
    eye: new T.Vector3(0, 1.5, 0.4),
  },
) {
  const grid = size.clone().multiplyScalar(budget.air).round();
  const pages = new T.Vector2(Math.max(1, Math.floor(2048 / grid.x)), 0);
  pages.y = Math.ceil(grid.y / pages.x);
  const air = new T.WebGLRenderTarget(grid.x * pages.x, grid.z * pages.y, { count: 2, depthBuffer: false });
  const { box, eye } = mirrored;
  const uniforms = {
    roomMean: { value: air.textures[0] },
    roomLean: { value: air.textures[1] },
    roomSize: { value: size },
    roomGrid: { value: grid },
    roomPages: { value: pages },
    roomEye: { value: eye },
    mirrorLow: { value: box.min },
    mirrorHigh: { value: box.max },
  };
  let around: T.WebGLRenderTarget | undefined;
  // It stays, so that a second look at the light needs no new shader.
  const gathers = {
    depths: { value: null as T.Texture | null },
    glows: { value: null as T.Texture | null },
    size: { value: size },
    clear: { value: 0 },
    grid: { value: grid },
    pages: { value: pages },
    lamps: { value: 0 },
    tiles: { value: 1 },
    slack: { value: 0 },
  };
  const sum = new T.ShaderMaterial({
    glslVersion: T.GLSL3,
    defines: { UNIT: scale },
    uniforms: gathers,
    depthTest: false,
    depthWrite: false,
    vertexShader: "void main(){gl_Position=vec4(position.xy,0.,1.);}",
    fragmentShader: gather,
  });

  /**
   * Work out all light and shadows in `scene`. `lamps` shine, and `faces` throw their light back.
   * Above the height `clear` nothing throws a shadow.
   */
  function light(scene: T.Scene, lamps: Glow[], faces: Glow[], clear: number) {
    const all = [...lamps, ...thrownBack(lamps, faces)],
      tiles = Math.ceil(Math.sqrt(all.length)),
      side = Math.floor(2048 / tiles);
    const depth = new T.DepthTexture(side * tiles, side * tiles, T.UnsignedIntType);
    depth.compareFunction = T.LessEqualCompare;
    depth.magFilter = depth.minFilter = T.LinearFilter;
    const maps = new T.WebGLRenderTarget(side * tiles, side * tiles, { depthTexture: depth, format: T.RedFormat });
    const from = new T.PerspectiveCamera(T.MathUtils.radToDeg(Math.atan(spread) * 2), 1, near, far),
      solid = new T.MeshBasicMaterial({ colorWrite: false, side: T.DoubleSide });
    from.layers.set(casts);
    const before = renderer.getRenderTarget(),
      clears = renderer.autoClear;
    scene.overrideMaterial = solid;
    all.forEach(({ at, way }, i) => {
      from.up.set(Math.abs(way.y) > 0.9 ? 1 : 0, Math.abs(way.y) > 0.9 ? 0 : 1, 0);
      from.position.copy(at);
      from.lookAt(at.clone().add(way));
      maps.viewport.set((i % tiles) * side, Math.floor(i / tiles) * side, side, side);
      renderer.setRenderTarget(maps);
      renderer.autoClear = !i;
      renderer.render(scene, from);
    });
    scene.overrideMaterial = null;

    // A texture, because weak graphics cards have no room for so many uniforms.
    const glows = new T.DataTexture(
      new Float32Array([
        ...all.flatMap(({ at, area }) => [...at.toArray(), area]),
        ...all.flatMap(({ way }) => [...way.toArray(), 0]),
        ...all.flatMap(({ tone }) => [...tone.toArray(), 0]),
      ]),
      all.length,
      3,
      T.RGBAFormat,
      T.FloatType,
    );
    glows.needsUpdate = true;
    gathers.depths.value = depth;
    gathers.glows.value = glows;
    gathers.clear.value = clear;
    gathers.lamps.value = all.length;
    gathers.tiles.value = tiles;
    gathers.slack.value = (spread * 1.4) / side;
    const quad = new T.Mesh(new T.PlaneGeometry(2, 2), sum);
    quad.frustumCulled = false;
    quad.layers.set(casts);
    // In strips, so that no single draw keeps a slow graphics card busy for long.
    air.scissorTest = true;
    for (let row = 0; row < pages.y; row++) {
      air.scissor.set(0, row * grid.z, air.width, grid.z);
      renderer.setRenderTarget(air);
      renderer.render(quad, from);
    }
    air.scissorTest = false;
    renderer.setRenderTarget(before);
    renderer.autoClear = clears;
    for (const thing of [maps, depth, glows, solid, quad.geometry]) thing.dispose();
  }

  /** Wait for the shaders of `scene`. The graphics card can compile them while the page goes on. */
  async function compiled(scene: T.Scene) {
    const before = renderer.getRenderTarget();
    // Where a picture goes decides how its shaders write colours. Only Low draws straight to the screen.
    renderer.setRenderTarget(budget.reflections ? air : null);
    const materials = [...renderer.compile(scene, new T.Camera())];
    renderer.setRenderTarget(before);
    const busy = (material: T.Material) =>
      (renderer.properties.get(material) as { currentProgram?: { isReady(): boolean } }).currentProgram?.isReady() === false;
    while (materials.some(busy)) await new Promise((done) => setTimeout(done, 10));
  }

  return {
    light,
    compiled,
    /** What metal, tiles and the floor mirror. */
    mirror(scene: T.Scene) {
      if (!budget.reflections) return;
      const filter = new T.PMREMGenerator(renderer);
      around?.dispose();
      around = filter.fromScene(scene, 0, 0.05, 30, { size: 256, position: eye });
      filter.dispose();
      scene.environment = around.texture;
    },
    /** Every lit material of the room goes through this. */
    lit<M extends T.MeshStandardMaterial>(material: M) {
      const inner = material.onBeforeCompile,
        key = material.customProgramCacheKey();
      material.onBeforeCompile = (shader, gl) => {
        inner.call(material, shader, gl);
        Object.assign(shader.uniforms, uniforms);
        shader.vertexShader =
          "varying vec3 vRoom;\n" +
          shader.vertexShader.replace(
            "#include <project_vertex>",
            "#include <project_vertex>\nvRoom = cameraPosition+mvPosition.xyz*mat3(viewMatrix);",
          );
        shader.fragmentShader = shader.fragmentShader
          .replace("#include <lights_pars_begin>", () => "#include <lights_pars_begin>\n" + lookUp)
          .replace(
            "#include <lights_fragment_maps>",
            `feelAir(vRoom,inverseTransformDirection(nonPerturbedNormal,viewMatrix));
            vec3 facing = inverseTransformDirection(normal,viewMatrix);
            irradiance = airLight(facing)*PI;
            vec3 mirrorWay = reflect(normalize(vRoom-cameraPosition),facing);
            #if defined(USE_ENVMAP) && defined(ENVMAP_TYPE_CUBE_UV)
              mirrorWay = normalize(mix(mirrorWay,facing,material.roughness*material.roughness));
              radiance = roomMirror(vRoom,mirrorWay,material.roughness);
              // Whatever hides the lamps from here also stands in the way of their reflection.
              radiance *= smoothstep(0.,1.,dot(airMean,vec3(.2126,.7152,.0722))*5.);
            #else
              radiance = airLight(mirrorWay)*.8;
            #endif`,
          );
      };
      material.customProgramCacheKey = () => key + "room";
      return material;
    },
    dispose() {
      air.dispose();
      sum.dispose();
      around?.dispose();
    },
  };
}
