import * as T from "three";
import { relief, type Relief } from "./relief";

// One shader for the whole show. All light in it stands still, so it comes with the model: each point knows how bright
// white paper would be there, and how much of the hall it can see. Only what shines depends on where somebody looks from.

/** How a surface looks. Colours are linear, and light is 1 on white paper in good light. */
export interface Finish {
  colour: readonly [number, number, number];
  rough: number;
  metal?: number;
  /** Clear lacquer on top: how much of it there is. */
  coat?: number;
  /** Flakes in the paint. */
  flake?: number;
  /** A pattern in the surface: which, how many metres it takes to repeat, and how deep it is. */
  relief?: readonly [Relief, number, number];
  /** Light that it gives off. */
  glow?: readonly [number, number, number];
  /** How much light passes through. Without it, none does. */
  clear?: number;
  /** A picture in place of the colour. */
  picture?: T.Texture;
  /** The picture shines, like a screen. */
  screen?: number;
}

/** The hall around the car: half of its width, its height and half of its length. */
export const hall = new T.Vector3(7, 3.9, 8.5);
/** Where its picture is taken from. */
export const middle = new T.Vector3(0, 1.1, 0);

export type Shared = ReturnType<typeof shared>;
/** What all surfaces have in common. */
export function shared() {
  return {
    /** Sharp and blurred pictures of the hall. */
    sharp: { value: null as T.Texture | null },
    envMap: { value: null as T.Texture | null },
    /** How much of its light the car leaves to the floor, and the half size of that picture. */
    shade: { value: null as T.Texture | null },
    shadeHalf: { value: new T.Vector2(1, 1) },
    /** The car upside down, for the floor to mirror. */
    below: { value: null as T.Texture | null },
    screenSize: { value: new T.Vector2(1, 1) },
    /** -1 while that picture is drawn. */
    flip: { value: 1 },
    lightTop: { value: 1 },
    /** The eye gets used to the dim cabin, and light in the cabin goes up by this much. */
    boost: { value: 1 },
    /** A still picture adds up frames with other grains. */
    grain: { value: 0 },
  };
}

const vertexShader = `
attribute vec4 _light;
uniform float flip, lightTop;
varying vec4 vLight;
varying vec3 vAt, vFace, vSpot, vSide;
varying vec2 vUv;
void main(){
  vec4 at = modelMatrix*vec4(position,1.);
  gl_Position = projectionMatrix*viewMatrix*at;
  // Upside down, everything still looks as it does the right way up.
  at.y *= flip;
  vAt = at.xyz;
  vFace = mat3(modelMatrix)*normal;
  vFace.y *= flip;
  vSpot = position*length(modelMatrix[0].xyz);
  vSide = normal;
  vLight = vec4(_light.rgb*_light.rgb*_light.rgb*lightTop,_light.a);
  #ifdef PICTURE
    vUv = uv;
  #endif
}`;

const fragmentShader = `
#define ENVMAP_TYPE_CUBE_UV
#include <common>
#include <cube_uv_reflection_fragment>
uniform samplerCube sharp;
uniform sampler2D envMap, shade;
uniform vec2 shadeHalf;
uniform mat4 modelMatrix;
uniform float flip, boost;
uniform vec3 colour;
uniform float rough, metal;
varying vec4 vLight;
varying vec3 vAt, vFace, vSpot, vSide;
varying vec2 vUv;
#ifdef RELIEF
  uniform sampler2D relief;
  uniform vec2 reliefSize;
#endif
#ifdef GLOW
  uniform vec3 glow;
#endif
#ifdef CLEAR
  uniform float clear;
#endif
#ifdef COAT
  uniform float coat;
#endif
#ifdef PICTURE
  uniform sampler2D picture;
#endif
#ifdef REAR
  uniform vec4 rear;
#endif
#ifdef FLOOR
  uniform sampler2D below;
  uniform vec2 screenSize;
  uniform float grain;
#endif
const vec3 low = vec3(${(-hall.x).toFixed(2)},0.,${(-hall.z).toFixed(2)}), high = vec3(${hall.x.toFixed(2)},${hall.y.toFixed(2)},${hall.z.toFixed(2)});
const vec3 middle = vec3(${middle.toArray().map((v) => v.toFixed(2))});
/** What the hall looks like from p that way. Its picture was taken from the middle, so follow the ray to the wall first. */
vec3 around(vec3 p, vec3 way, float rough){
  way += vec3(equal(way,vec3(0.)))*1e-4;
  p = clamp(p,low+.01,high-.01);
  vec3 reach = max((high-p)/way,(low-p)/way);
  float far = min(reach.x,min(reach.y,reach.z));
  vec3 hit = p+way*far, back = hit-middle;
  // A tightly curved edge shows much of the hall in one pixel. Without its average, lamps would glitter there.
  vec3 dx = dFdx(back), dy = dFdy(back), seen;
  float away = length(back), wx = length(dx)+1e-6, wy = length(dy)+1e-6, wide = max(wx,wy), turn = wide/away;
  if(rough<.13){
    // Six looks, spread over what the pixel covers, keep the edges of a lamp sharp. Lacquer blurs a little too. Up close,
    // one texel covers many pixels: then the looks spread over a whole texel, or its steps would show in the edge.
    float texel = 1.57*away/float(textureSize(sharp,0).x),
      lod = log2(max(max(length(cross(dx,dy))/wide,(wx+wy)/6.)/texel,exp2(rough*16.))), cell = texel*exp2(lod);
    dx *= max(1.,cell/wx); dy *= max(1.,cell/wy);
    seen = vec3(0.);
    for(int i=0;i<6;i++) seen += textureLod(sharp,back+dx*((float(i)+.5)/6.-.5)+dy*(fract((float(i)+.5)*.381966)-.5),lod).rgb/6.;
  } else seen = textureCubeUV(envMap,back,min(1.,sqrt(rough*rough+turn*.3))).rgb;
  #ifndef FLOOR
    // The floor is darker below the car than in the picture.
    if(hit.y<.05){
      vec2 at = hit.xz/shadeHalf*.5+.5;
      vec2 off = max(abs(at-.5)-.5,0.);
      seen *= mix(textureLod(shade,at,rough*6.).r,1.,smoothstep(0.,.12,max(off.x,off.y)));
    }
  #endif
  return seen;
}
/** How much of a mirror there is, by Karis. */
vec3 share(vec3 straight, float rough, float facing){
  vec4 r = rough*vec4(-1.,-.0275,-.572,.022)+vec4(1.,.0425,1.04,-.04);
  float a = min(r.x*r.x,exp2(-9.28*facing))*r.x+r.y;
  return straight*(-1.04*a+r.z)+(1.04*a+r.w);
}
#ifdef RELIEF
/** Slopes of the pattern, laid onto the car from three sides. The third number is its height. */
vec3 slopes(out float height){
  vec3 side = abs(normalize(vSide)), w = pow(side,vec3(6.));
  w /= w.x+w.y+w.z;
  vec3 at = vSpot/reliefSize.x;
  vec3 x = texture2D(relief,at.zy).rgb, y = texture2D(relief,at.xz).rgb, z = texture2D(relief,at.xy).rgb;
  height = dot(w,vec3(x.b,y.b,z.b));
  x = x*2.-1.; y = y*2.-1.; z = z*2.-1.;
  return vec3(0.,x.y,x.x)*w.x+vec3(y.x,0.,y.y)*w.y+vec3(z.x,z.y,0.)*w.z;
}
#endif
void main(){
  vec3 eye = vec3(cameraPosition.x,cameraPosition.y*flip,cameraPosition.z);
  vec3 N = normalize(vFace), V = normalize(eye-vAt);
  float back = gl_FrontFacing ? 0. : 1.;
  if(back>.5) N = -N;
  #ifdef SHELL
    // The back of a panel is never meant to be seen. It only keeps the light out.
    if(back>.5){gl_FragColor = vec4(vec3(.004),1.);return;}
  #endif
  vec3 tone = colour, light = max(vLight.rgb,0.);
  float open = clamp(vLight.a,0.,1.);
  #ifdef CABIN
    light *= boost;
  #endif
  #if defined(CLEAR) && !defined(CABIN)
    // From inside, a window mirrors the dim cabin.
    open *= 1.-back; light *= 1.-.9*back;
  #endif
  // Lacquer is smooth, whatever lies below it.
  vec3 smoothN = N;
  #ifdef RELIEF
    float height;
    vec3 lean = mat3(modelMatrix)*slopes(height)/length(modelMatrix[0].xyz);
    lean.y *= flip;
    #ifndef FLOOR
      N = normalize(N-lean*reliefSize.y);
    #endif
    #ifndef FLAKE
      tone *= mix(1.,.55+.9*height,min(1.,reliefSize.y));
    #endif
  #endif
  #ifdef PICTURE
    vec4 drawn = texture2D(picture,vUv);
    tone = drawn.rgb;
  #endif
  float facing = clamp(abs(dot(N,V)),.02,1.);
  vec3 R = reflect(-V,N);
  // A mirrored ray that would go into the surface itself
  R = normalize(R+N*max(0.,.02-dot(R,N)));
  vec3 straight = mix(vec3(.04),tone,metal);
  // The less a point sees of the hall, the less of it it mirrors. The rest is the car itself, in the light that is there.
  float seen = clamp(pow(facing+open,exp2(-16.*rough-1.))-1.+open,0.,1.);
  vec3 own = light*.16;
  vec3 result = tone*(1.-metal)*light;
  #ifdef REAR
    // The mirror inside: the cabin is dark, and the hall shows through its windows.
    vec3 reach = (vec3(rear.x*sign(R.x),R.y>0. ? rear.y : 0.,-rear.z)-vAt)/(R+vec3(equal(R,vec3(0.)))*1e-4);
    float stop = min(reach.x,min(reach.y,reach.z));
    vec3 there = vAt+R*stop;
    float window = smoothstep(.0,.02,there.y-rear.w)*smoothstep(.0,.02,rear.y-.07-there.y)*(1.-smoothstep(rear.x*.72,rear.x*.72+.02,abs(there.x))*step(reach.z,reach.x));
    vec3 base = mix(stop==reach.y&&R.y>0. ? light*.5 : vec3(.02),around(vAt,R,rough)*.8,window);
  #else
  vec3 base = mix(own,around(vAt,R,rough),seen);
  #endif
  vec3 part = share(straight,rough,facing);
  #if defined(CLEAR)
    // Glass has no colour of its own.
    vec3 shine = base*part;
    result = tone*light*(1.-clear)+shine;
    float through = clear*(1.-max(part.r,max(part.g,part.b)));
  #else
    result += base*part;
  #endif
  #ifdef COAT
    float top = coat*(.04+.96*pow(1.-clamp(abs(dot(smoothN,V)),0.,1.),5.));
    vec3 over = reflect(-V,smoothN);
    over = normalize(over+smoothN*max(0.,.02-dot(over,smoothN)));
    float free = clamp(pow(facing+open,.5)-1.+open,0.,1.);
    result = mix(result,mix(own,around(vAt,over,.05),free),top);
  #endif
  #ifdef FLOOR
  {
    // Polished concrete: the car and the hall show in it, a little soft.
    vec2 at = gl_FragCoord.xy/screenSize;
    float spin = 6.2831853*fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715)))+grain);
    vec2 wide = vec2(screenSize.y/screenSize.x,1.)*.0042/max(.35,length(eye-vAt)*.2);
    vec4 sum = vec4(0.);
    for(int i=0;i<8;i++){
      float a = spin+float(i)*2.399963, d = sqrt((float(i)+.5)/8.);
      sum += textureLod(below,at+vec2(cos(a),sin(a))*wide*d,1.);
    }
    sum /= 8.;
    vec2 spot = vAt.xz/shadeHalf*.5+.5;
    vec2 off = max(abs(spot-.5)-.5,0.);
    float left = mix(texture2D(shade,spot).r,1.,smoothstep(0.,.12,max(off.x,off.y)));
    float top = .035+.965*pow(1.-facing,5.);
    vec3 hallPart = around(vAt,R,.1);
    result = tone*light*left*(1.-top)+(hallPart*(1.-sum.a)+sum.rgb)*min(top*1.15,.85);
  }
  #endif
  #ifdef GLOW
    result += glow;
  #endif
  #ifdef SCREEN
    result = drawn.rgb*SCREEN+base*part*.6;
  #endif
  // One sample of a lamp may not outshine all others in its pixel.
  #ifndef GLOW
    result = min(result,vec3(7.));
  #endif
  #ifdef CLEAR
    gl_FragColor = vec4(result,1.-through);
  #else
    gl_FragColor = vec4(result,1.);
  #endif
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
}`;

/** The numbers that three's blurred picture of the surroundings needs to be read. */
export function blurred(texture: T.Texture) {
  const tall = (texture.image as { height: number }).height,
    top = Math.log2(tall) - 2;
  return { CUBEUV_TEXEL_WIDTH: 1 / (3 * Math.max(2 ** top, 112)), CUBEUV_TEXEL_HEIGHT: 1 / tall, CUBEUV_MAX_MIP: `${top}.0` };
}

const number = (v: number) => (Number.isInteger(v) ? v.toFixed(1) : String(v));

/**
 * A surface with this finish. `cabin` ones get brighter when somebody sits in the car, and `shell` ones are panels that
 * are dark from behind. `rear` is for the mirror inside: half the width of the cabin, its height, how far back its window
 * is and where the windows begin.
 */
export function surface(all: Shared, look: Finish, kind: { cabin?: boolean; floor?: boolean; shell?: boolean; rear?: readonly number[] } = {}) {
  const { colour, rough, metal = 0, coat, flake, relief: pattern, glow, clear, picture, screen } = look;
  const defines: Record<string, string | number> = { ...(all.envMap.value && blurred(all.envMap.value)) },
    uniforms: Record<string, T.IUniform> = { ...all, colour: { value: new T.Color(...colour) }, rough: { value: rough }, metal: { value: metal } };
  const on = (name: string, value?: [string, unknown]) => {
    defines[name] = 1;
    if (value) uniforms[value[0]] = { value: value[1] };
  };
  if (kind.cabin) on("CABIN");
  if (kind.floor) on("FLOOR");
  if (kind.shell && !clear) on("SHELL");
  if (kind.rear) on("REAR", ["rear", new T.Vector4(...kind.rear)]);
  if (coat) on("COAT", ["coat", coat]);
  if (glow) on("GLOW", ["glow", new T.Color(...glow)]);
  if (clear) on("CLEAR", ["clear", clear]);
  if (picture) on("PICTURE", ["picture", picture]);
  if (screen) defines.SCREEN = number(screen);
  if (flake) on("FLAKE");
  const wanted = flake ? (["flakes", 0.06, flake] as const) : pattern;
  if (wanted) {
    on("RELIEF", ["relief", relief(wanted[0])]);
    uniforms.reliefSize = { value: new T.Vector2(wanted[1], wanted[2]) };
  }
  const material = new T.ShaderMaterial({ vertexShader, fragmentShader, defines, uniforms, side: clear || kind.shell ? T.DoubleSide : T.FrontSide });
  if (clear) {
    // What it mirrors comes on top of what passes.
    Object.assign(material, { transparent: true, depthWrite: false, blending: T.CustomBlending, blendSrc: T.OneFactor, blendDst: T.OneMinusSrcAlphaFactor, blendSrcAlpha: T.OneFactor, blendDstAlpha: T.OneMinusSrcAlphaFactor });
  }
  return material;
}
