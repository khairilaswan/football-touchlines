import * as T from "three";
import type { Budget } from "./quality";
import type { Angle } from "./director";
import type { MatchAir } from "./matchAir";

/** Depth of field per camera, in pixels of blur at 720 lines. Broadcast
 * cameras use deep focus like a real outside broadcast: a sharp crowd reads
 * as a full-size stadium, a blurred one as a model. Only the close shots
 * (celebration portraits and the dugout) keep a shallow lens. */
export function apertureFor(mode: Angle, targetDistance?: number) {
  // Keep play and tactical overlays sharp. Only separate the background
  // while looking directly at a nearby person or prop in the technical area.
  if (mode === "managerPov" && targetDistance !== undefined)
    return 3.7 * (1 - T.MathUtils.smoothstep(targetDistance, 2.4, 4.5));
  // The same for a free camera that somebody flies right up to a player.
  if (mode === "freeDrone" && targetDistance !== undefined) return 2.8 * (1 - T.MathUtils.smoothstep(targetDistance, 3.6, 7.5));
  if (mode === "portrait" || mode === "dugout") return 6.7;
  if (mode === "dugoutSeat") return 3.4;
  return 0;
}

/** Match exposure is anchored to the lighting, never the screen average.
 * A cut to a white shirt or a bright scoreboard cannot darken the pitch. */
export function gradeFor(night: boolean, weather: string) {
  const wet = weather === "rain",
    cloudy = wet || weather === "overcast" || weather === "snow";
  if (night) return {
    exposure: weather === "snow" ? 0.92 : wet ? 0.97 : 1.01,
    saturation: wet ? 0.91 : 0.96,
    lift: [0.001, 0.002, 0.003],
    gain: cloudy ? [1.012, 1, 0.994] : [1, 1, 1.012],
  };
  if (wet) return { exposure: 1.06, saturation: 0.86, lift: [0.004, 0.007, 0.013], gain: [0.975, 0.995, 1.03] };
  if (cloudy) return { exposure: 1.05, saturation: 0.91, lift: [0.003, 0.006, 0.012], gain: [0.99, 1.0, 1.02] };
  return { exposure: 1.07, saturation: 0.97, lift: [0.002, 0.003, 0.005], gain: [1.015, 1.0, 0.985] };
}

/** Between two grades: 0 is all of the first, 1 all of the second. */
export function mixGrades(a: ReturnType<typeof gradeFor>, b: ReturnType<typeof gradeFor>, share: number) {
  if (share <= 0) return a;
  if (share >= 1) return b;
  const mix = (x: number, y: number) => x + (y - x) * share;
  return {
    exposure: mix(a.exposure, b.exposure),
    saturation: mix(a.saturation, b.saturation),
    lift: a.lift.map((v, i) => mix(v, b.lift[i])),
    gain: a.gain.map((v, i) => mix(v, b.gain[i])),
  };
}

/** Screen-space ambient occlusion taps per preset. Low draws without any
 * post-processing; Medium gets a light pass, High and Ultra a fuller one. */
export function occlusionSamples(q: Pick<Budget, "detail" | "taps">) {
  return q.taps ? [0, 8, 12, 16][q.detail] : 0;
}

/** What a view that draws only on demand asks for beyond the match picture.
 * Without it every number below stays as the match has it. */
interface Quiet {
  /** Glow around lamps, the sun and glints. `grade` sets how much. */
  bloom: boolean;
  /** Radius of the ambient occlusion: least and most metres, metres per metre of distance, most pixels. */
  reach: [number, number, number, number];
  /** Frames that a still picture takes to become smooth. Each has its own place in the pixel. */
  frames: number;
}

/** Even places inside the pixel (Halton 2, 3) with their average exactly in the centre. */
export function pixelOffsets(count: number) {
  const radical = (i: number, base: number) => {
    let value = 0;
    for (let part = 1 / base; i > 0; i = Math.floor(i / base), part /= base) value += (i % base) * part;
    return value;
  };
  const all = Array.from({ length: count }, (_, i) => [radical(i + 1, 2), radical(i + 1, 3)]);
  const mean = [0, 1].map((axis) => all.reduce((sum, at) => sum + at[axis], 0) / count);
  return all.map((at) => [at[0] - mean[0], at[1] - mean[1]]);
}

// Shared by the occlusion passes: a view-space position from the depth
// buffer and a 16-bit logarithmic depth packed into two 8-bit channels.
const depthCode = `
  uniform sampler2D depthMap;
  uniform vec2 clip;
  float viewDistance(float d){return clip.x*clip.y/(clip.y-d*(clip.y-clip.x));}
  float encodeLog(float z){return log2(1.+max(0.,z))/log2(1.+clip.y);}
  float unpackLog(vec4 c){return c.g+c.b/255.;}
`;

// Resolve the depth and colour buffers together: ambient occlusion, the
// close-up lens, temporal smoothing, the tone curve and the grade. The
// separate tactical canvas stays sharp.
export function broadcastLens(
  renderer: T.WebGLRenderer,
  camera: T.PerspectiveCamera,
  q: Budget,
  look: { night: boolean; weather: string; glow?: boolean; film?: boolean; air?: MatchAir } = { night: false, weather: "clear" },
  quiet?: Quiet,
) {
  // Low skips the full-screen resolve and its second pair of render targets.
  // Low maps directly to the display using Three's built-in neutral curve.
  if (!q.taps) {
    renderer.toneMapping = T.NeutralToneMapping;
    renderer.toneMappingExposure = gradeFor(look.night, look.weather).exposure;
    return {
      render(scene: T.Scene) {
        renderer.render(scene, camera);
      },
      grade(next: ReturnType<typeof gradeFor>, _glow = 0) {
        renderer.toneMappingExposure = next.exposure;
      },
      dispose() {},
    };
  }
  const depth = new T.DepthTexture(1, 1, T.UnsignedIntType);
  const gl = renderer.getContext() as WebGL2RenderingContext;
  // Medium never reads scene alpha or uses MSAA. Packed RGB keeps the full
  // range of lamp and fabric highlights in the same four bytes as RGBA8.
  const floating = renderer.extensions.has("EXT_color_buffer_float");
  const hdr = (q.detail >= 2 || quiet) && floating;
  const packed = look.film && !hdr && floating && !q.msaa;
  // Thin edges fill a quiet view, also on Medium.
  const msaa = quiet ? 4 : q.msaa;
  const supported = msaa
    ? (gl.getInternalformatParameter(gl.RENDERBUFFER, hdr ? gl.RGBA16F : gl.SRGB8_ALPHA8, gl.SAMPLES) as Int32Array)
    : [];
  const samples = Math.max(0, ...Array.from(supported).filter((n) => n <= msaa && n <= renderer.capabilities.maxSamples));
  // With several samples in each pixel, a quiet view in motion needs no jitter. It would only shake.
  const steady = !!quiet && samples > 0;
  // The eight-bit fallback uses sRGB storage to keep dark seats and turf smooth.
  const target = new T.WebGLRenderTarget(1, 1, {
    depthTexture: depth,
    samples,
    format: packed ? T.RGBFormat : T.RGBAFormat,
    type: packed ? T.UnsignedInt101111Type : hdr ? T.HalfFloatType : T.UnsignedByteType,
    colorSpace: hdr || packed ? T.LinearSRGBColorSpace : T.SRGBColorSpace,
  });
  const screen = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  const pixel = new T.Vector2();
  // Alpha stores logarithmic view depth to reject disocclusions.
  // A still picture adds up many frames, which needs more than eight bits.
  const fine = quiet && hdr;
  const history =
    q.detail >= 2 || quiet
      ? [0, 1].map(() => new T.WebGLRenderTarget(1, 1, { depthBuffer: false, type: fine ? T.HalfFloatType : T.UnsignedByteType }))
      : [];
  if (!fine) history.forEach((h) => (h.texture.colorSpace = T.SRGBColorSpace));
  const projection = new T.Matrix4(),
    vp = new T.Matrix4();
  let index = 0,
    phase = 0,
    previous: Angle | undefined;
  const taps = occlusionSamples(q);
  // The match uses the existing half-size targets. R holds visibility,
  // GB logarithmic depth, and A a compact normal for the bilateral filter.
  // The estate and other still viewers keep their original sampling pattern.
  const matchAO = look.film && !quiet;
  const half = { depthBuffer: false, minFilter: T.NearestFilter, magFilter: T.NearestFilter, generateMipmaps: false };
  const occlusion = taps ? [0, 1].map(() => new T.WebGLRenderTarget(1, 1, half)) : [];
  const shared = {
    depthMap: { value: depth },
    clip: { value: new T.Vector2(camera.near, camera.far) },
    pixel: { value: pixel },
  };
  const aoPixel = new T.Vector2();
  const ambient = {
    ...shared,
    inverseProjection: { value: new T.Matrix4() },
    projScale: { value: 1 },
    spin: { value: 0 },
    reach: { value: new T.Vector4(...(quiet?.reach ?? (matchAO ? [0.36, 1.6, 0.016, 56] : [0.14, 1.3, 0.009, 40]))) },
  };
  const vertexShader = `varying vec2 coord;
    void main(){coord=uv;gl_Position=vec4(position.xy,0.,1.);}`;
  const sampleOcclusion = new T.ShaderMaterial({
    uniforms: ambient,
    defines: { SAMPLES: taps || 1, MATCH_AO: matchAO ? 1 : 0 },
    depthTest: false,
    depthWrite: false,
    vertexShader,
    fragmentShader: `
    ${depthCode}
    uniform mat4 inverseProjection;
    uniform vec2 pixel;
    uniform float projScale,spin;
    uniform vec4 reach;
    varying vec2 coord;
    vec3 viewAt(vec2 p,float d){vec4 v=inverseProjection*vec4(p*2.-1.,d*2.-1.,1.);return v.xyz/v.w;}
    // Reconstruct at the centre of the texel actually read. Half-resolution
    // pixels sit on full-resolution texel edges, and on steep turf half a
    // texel of disagreement reads as a step.
    vec3 viewPos(vec2 p){p=(floor(p/pixel)+.5)*pixel;return viewAt(p,texture2D(depthMap,p).r);}
    #if MATCH_AO
    // How much of this direction is blocked above the tangent plane.
    // A sample across a depth discontinuity must be within the world radius.
    float horizon(vec2 p,vec3 P,vec3 n,float radius){
      if(any(lessThan(p,vec2(0.)))||any(greaterThanEqual(p,vec2(1.))))return 0.;
      vec3 delta=viewPos(p)-P;
      float d2=dot(delta,delta);
      float elevation=max(0.,dot(delta,n)*inversesqrt(d2+.000001)-.09);
      float range=max(0.,1.-d2/(radius*radius));
      return elevation*range*range;
    }
    #endif
    void main(){
      vec2 at=(floor(coord/pixel)+.5)*pixel;
      float d=texture2D(depthMap,at).r;
      if(d>=.99999){gl_FragColor=vec4(1.,1.,1.,1.);return;}
      vec3 P=viewAt(at,d);
      float z=-P.z;
      // Choose the flatter neighbour on each axis so silhouettes do not
      // tilt the normal of the surface in front.
      vec3 r=viewPos(at+vec2(pixel.x,0.)),l=viewPos(at-vec2(pixel.x,0.));
      vec3 u=viewPos(at+vec2(0.,pixel.y)),b=viewPos(at-vec2(0.,pixel.y));
      vec3 dx=abs(r.z-P.z)<abs(P.z-l.z)?r-P:P-l;
      vec3 dy=abs(u.z-P.z)<abs(P.z-b.z)?u-P:P-b;
      vec3 n=normalize(cross(dx,dy));
      // Body-sized close up, seat-row sized in the far stand.
      float radius=clamp(z*reach.z,reach.x,reach.y);
      float rpx=clamp(radius*projScale/z,2.5,reach.w);
      radius=rpx*z/projScale;
      vec2 cell=mod(floor(gl_FragCoord.xy),4.);
      float slot=cell.x+4.*cell.y;
      float jitter=fract(slot*.4375+.03);
      float sum=0.;
      #if MATCH_AO
      // Pair a short contact probe with a longer one along the same ray.
      // The larger horizon wins, so a single wall cannot occlude twice.
      const int rays=SAMPLES/2;
      // Rotate within a single sector. A full quarter-turn would give
      // four or eight rays exactly the same directions every frame.
      float turn=6.2831853*fract(slot*.3125+spin)/float(rays);
      for(int i=0;i<rays;i++){
        float angle=turn+6.2831853*float(i)/float(rays);
        vec2 stepUV=vec2(cos(angle),sin(angle))*pixel;
        float phase=fract(jitter+float(i)*.618034);
        float inner=max(1.25,rpx*(.08+.21*phase));
        float outer=rpx*(.37+.53*phase);
        float contact=horizon(at+stepUV*inner,P,n,radius*.53);
        float broad=horizon(at+stepUV*outer,P,n,radius);
        sum+=max(contact,broad*.81);
      }
      float ao=clamp(1.-1.76*sum/float(rays),.34,1.);
      vec2 normalBits=floor(clamp(n.xy*.5+.5,0.,1.)*15.+.5);
      float surface=(normalBits.x+16.*normalBits.y)/255.;
      #else
      float turn=6.2831853*fract(slot*.3125+spin);
      for(int i=0;i<SAMPLES;i++){
        float t=(float(i)+jitter)/float(SAMPLES);
        float a=turn+t*19.;
        vec3 v=viewPos(at+vec2(cos(a),sin(a))*pixel*rpx*t)-P;
        float vv=dot(v,v);
        float cosine=dot(v,n)*inversesqrt(vv+1e-6);
        // Near occluders count more, as they hide more of the sky.
        float near=radius/(sqrt(vv)+.25*radius);
        sum+=max(0.,1.-vv/(radius*radius))*max(0.,cosine-.14)*near;
      }
      float ao=clamp(1.-2.45*sum/float(SAMPLES),.32,1.);
      float surface=1.;
      #endif
      float e=encodeLog(z);
      gl_FragColor=vec4(ao,floor(e*255.)/255.,fract(e*255.),surface);
    }`,
  });
  const blurOcclusion = new T.ShaderMaterial({
    defines: { MATCH_AO: matchAO ? 1 : 0 },
    uniforms: { ...shared, aoMap: { value: occlusion[0]?.texture }, aoPixel: { value: aoPixel } },
    depthTest: false,
    depthWrite: false,
    vertexShader,
    fragmentShader: `
    ${depthCode}
    uniform sampler2D aoMap;
    uniform vec2 aoPixel;
    varying vec2 coord;
    vec2 facing(float a){
      float bits=floor(a*255.+.5);
      return vec2(mod(bits,16.),floor(bits/16.))*(2./15.)-1.;
    }
    void main(){
      vec4 c=texture2D(aoMap,coord);
      float e=unpackLog(c),sum=0.,total=0.;
      #if MATCH_AO
      // Symmetric kernel, with less bleeding across a boot edge or a step.
      vec2 normal=facing(c.a);
      for(int x=-1;x<=1;x++)for(int y=-1;y<=1;y++){
        vec2 offset=vec2(float(x),float(y));
        vec4 s=texture2D(aoMap,coord+offset*aoPixel);
        vec2 delta=facing(s.a)-normal;
        float w=(1.-smoothstep(.002,.012,abs(unpackLog(s)-e)))
                *(1.-smoothstep(.04,.52,dot(delta,delta)))/(1.+.55*dot(offset,offset));
      #else
      for(int x=-2;x<2;x++)for(int y=-2;y<2;y++){
        vec4 s=texture2D(aoMap,coord+vec2(float(x),float(y))*aoPixel);
        float w=1.-smoothstep(.004,.02,abs(unpackLog(s)-e));
      #endif
        sum+=s.r*w;
        total+=w;
      }
      gl_FragColor=vec4(sum/max(total,.0001),c.gba);
    }`,
  });
  const grade = gradeFor(look.night, look.weather);
  const uniforms = {
    ...shared,
    ...look.air?.uniforms,
    lastFrame: { value: history[0]?.texture },
    blend: { value: 0 },
    inverseVP: { value: new T.Matrix4() },
    previousView: { value: new T.Matrix4() },
    source: { value: target.texture },
    focus: { value: 20 },
    aperture: { value: 0 },
    aoMap: { value: occlusion[1]?.texture },
    aoPixel: { value: aoPixel },
    exposure: { value: grade.exposure },
    saturation: { value: grade.saturation },
    lift: { value: new T.Vector3(...grade.lift) },
    gain: { value: new T.Vector3(...grade.gain) },
    share: { value: 0 },
    glow: { value: 0 },
    glowMap: { value: null as T.Texture | null },
  };
  const defines: Record<string, number> = {};
  if (history.length) defines.TEMPORAL = 1;
  if (taps) defines.OCCLUSION = 1;
  if (quiet) defines.QUIET = 1;
  if (look.film) defines.FILM = 1;
  if (matchAO) defines.MATCH_AO = 1;
  if (look.air) defines.MATCH_AIR = 1;
  const bloom = (quiet ? quiet.bloom : look.glow) && hdr ? glowChain(renderer, screen) : undefined;
  if (bloom) defines.GLOW = 1;
  const mat = new T.ShaderMaterial({
    uniforms,
    defines,
    depthTest: false,
    depthWrite: false,
    vertexShader,
    fragmentShader: `
    ${depthCode}
    uniform sampler2D source;
    uniform vec2 pixel;
    #ifdef TEMPORAL
    uniform sampler2D lastFrame;
    uniform float blend;
    uniform mat4 previousView;
    #endif
    uniform mat4 inverseVP;
    ${look.air?.shader ?? ""}
    #ifdef OCCLUSION
    uniform sampler2D aoMap;
    uniform vec2 aoPixel;
    #endif
    #ifdef QUIET
    uniform float share;
    #endif
    #ifdef GLOW
    uniform sampler2D glowMap;
    uniform float glow;
    #endif
    uniform float focus,aperture,exposure,saturation;
    uniform vec3 lift,gain;
    varying vec2 coord;
    float distanceAt(vec2 p){return viewDistance(texture2D(depthMap,p).r);}
    // A material that divides by zero leaves a pixel that is no number at all.
    // Blurred, that one pixel turns into a black disc as wide as the blur.
    bool broken(vec3 c){return any(isnan(c))||any(isinf(c))||!all(lessThan(abs(c),vec3(6e4)));}
    vec3 lightAt(vec2 p){
      vec3 c=texture2D(source,p).rgb;
      if(!broken(c))return c;
      vec3 sum=vec3(0.);float total=0.;
      for(int i=0;i<4;i++){
        vec3 near=texture2D(source,p+(i<2?vec2(1,0):vec2(0,1))*pixel*(i%2==0?1.5:-1.5)).rgb;
        if(!broken(near)){sum+=near;total+=1.;}
      }
      return total>0.?sum/total:vec3(0.);
    }
    #ifdef FILM
    // The shoulder joins the midtones at the same value and slope. A long
    // tail leaves room for folds in white shirts above diffuse white.
    vec3 filmPart(vec3 x){
      const float grey=.18, slope=1.18, start=.38, head=1.-grey-slope*(start-grey);
      vec3 below=max(1.-x/grey,0.);
      vec3 line=grey+slope*(x-grey);
      vec3 toe=line+grey*below*below*(slope-1.-.15*x/grey);
      vec3 u=max(x-start,0.)*(slope/head);
      vec3 shoulder=1.-head/(1.+u+.32*u*u);
      return mix(toe,shoulder,step(vec3(start),x));
    }
    vec3 filmCurve(vec3 c){
      float peak=max(max(c.r,max(c.g,c.b)),1e-4);
      // Preserve team dyes in the midtones. Let specular reflections and
      // emitters converge on the display white even under tinted lamps.
      float top=filmPart(vec3(peak)).x;
      vec3 mapped=mix(filmPart(c),c*(top/peak),.46);
      return mix(mapped,vec3(top),smoothstep(1.25,7.,peak)*.84);
    }
    #endif
    // Khronos PBR Neutral: linear below 0.76, then a smooth shoulder that
    // keeps kit colours and hues instead of clipping sunlit white shirts.
    vec3 neutralCurve(vec3 c){
      float x=min(c.r,min(c.g,c.b));
      // A gentler toe keeps neutral shadow detail in hair and darker
      // complexions. Retain colour ratios instead of subtracting grey.
      c*=1.-.28*(1.-smoothstep(.0,.23,x));
      float peak=max(c.r,max(c.g,c.b));
      if(peak<.76)return c;
      float top=1.-.0576/(peak-.52);
      c*=top/peak;
      return mix(c,vec3(top),1.-1./(.15*(peak-top)+1.));
    }
    void main(){
      vec3 centre=lightAt(coord);
      float rawDepth=texture2D(depthMap,coord).r;
      float z=viewDistance(rawDepth);
      vec3 light=centre;
      if(aperture>0.){
        float delta=abs(z-focus)/max(z,focus*.78);
        float coc=aperture*clamp(delta-.12,0.,.83);
        if(coc>.42){
          vec3 sum=centre;float total=1.;
          vec2 v=vec2(.0,1.);
          for(int i=0;i<${q.taps};i++){
            v=mat2(-.73737,.67549,-.67549,-.73737)*v;
            vec2 q=coord+v*pixel*coc*sqrt((float(i)+.5)/${q.taps}.);
            float tapDepth=distanceAt(q);
            // Reject foreground silhouettes in background bokeh and vice versa.
            float w=smoothstep(.07,.28,abs(tapDepth-focus)/focus)*step(0.,(tapDepth-focus)*(z-focus));
            sum+=lightAt(q)*w;
            total+=w;
          }
          light=mix(centre,sum/total,smoothstep(.42,.99,coc));
        }
      }
      #ifdef OCCLUSION
      {
        // Depth-aware upsample of the blurred half-resolution occlusion.
        float e=encodeLog(z),sum=0.,total=0.;
        vec2 base=(floor(coord/aoPixel-.5)+.5)*aoPixel;
        vec2 f=fract(coord/aoPixel-.5);
        for(int i=0;i<4;i++){
          vec2 o=vec2(float(i-2*(i/2)),float(i/2));
          vec4 s=texture2D(aoMap,base+o*aoPixel);
          vec2 bw=mix(1.-f,f,o);
          float w=bw.x*bw.y*(1.-smoothstep(.003,.016,abs(unpackLog(s)-e)));
          #ifndef MATCH_AO
          w+=1e-4;
          #endif
          sum+=s.r*w;
          total+=w;
        }
        // Lit faces keep more of their light than surfaces in shade.
        float lum=dot(light,vec3(.2126,.7152,.0722));
        #ifdef MATCH_AO
        // If every tap missed a thin foreground object, keep it unshaded.
        float ao=total>.001?sum/total:1.;
        light*=mix(ao,1.,.52*smoothstep(.16,1.1,lum)+.48*smoothstep(1.1,2.,lum));
        #else
        light*=mix(sum/total,1.,.35*smoothstep(.25,1.4,lum));
        #endif
      }
      #endif
      #if defined(TEMPORAL) || defined(MATCH_AIR)
      vec4 hit=inverseVP*vec4(coord*2.-1.,rawDepth*2.-1.,1.);
      #endif
      #ifdef TEMPORAL
      vec4 old=previousView*hit;
      vec2 prior=old.xy/max(old.w,.00001)*.5+.5;
      vec2 motion=prior-coord;
      float speed=length(motion/pixel);
      vec4 past=texture2D(lastFrame,prior);
      float keep=blend*(1.-smoothstep(.002,.013,abs(encodeLog(old.w*z)-past.a)));
      if(old.w<=0. || any(greaterThan(abs(prior-.5),vec2(.5)))) keep=0.;
      vec2 shutter=motion*min(.17,1.4/max(speed,.01))*blend;
      for(int i=-1;i<=1;i+=2){
        vec2 tap=coord+float(i)*shutter;
        float same=1.-smoothstep(.15,.65,abs(distanceAt(tap)-z));
        light=mix(light,lightAt(tap),.18*same*smoothstep(2.,12.,speed));
      }
      #endif
      #ifdef MATCH_AIR
      light=throughAir(light,hit.xyz/max(hit.w,.00001)-observer,rawDepth>=1.);
      #endif
      #ifdef GLOW
      light+=texture2D(glowMap,coord).rgb*glow;
      #endif
      // Tone curve, then the weather grade in display-referred linear light.
      vec2 radial=(coord-.5)*2.;
      #ifdef FILM
      // Bring back the fine detail that smoothing takes out, and let the corners fall off a little.
      vec3 around=.25*(lightAt(coord+vec2(pixel.x,0.))+lightAt(coord-vec2(pixel.x,0.))+lightAt(coord+vec2(0.,pixel.y))+lightAt(coord-vec2(0.,pixel.y)));
      // Limit sharpening at bright/dark boundaries such as LED boards.
      vec3 detail=centre-around;
      float edge=max(max(abs(detail.r),abs(detail.g)),abs(detail.b));
      light=max(light+clamp(detail*(.38/(1.+5.*edge)),-.18*light,.18*light),vec3(0.));
      light*=gain*exposure*(1.02-.065*dot(radial,radial));
      light=filmCurve(light);
      #else
      light*=exposure*(1.03-.05*dot(radial,radial));
      light=neutralCurve(max(light,vec3(0.)));
      #endif
      float lum=dot(light,vec3(.2126,.7152,.0722));
      light=mix(vec3(lum),light,saturation);
      #ifdef FILM
      light=clamp(light+lift*(1.-smoothstep(.0,.22,lum)),0.,1.);
      #else
      light=clamp(light*gain+lift*(1.-light),0.,1.);
      #endif
      #ifdef TEMPORAL
      // Limit history by local contrast to avoid trails from moving limbs.
      vec3 extent=vec3(.018);
      for(int i=0;i<4;i++){
        vec2 stepUV=(i<2?vec2(1,0):vec2(0,1))*pixel*(i%2==0?1.:-1.);
        extent=max(extent,abs(centre-lightAt(coord+stepUV)));
      }
      extent=min(extent,vec3(.14));
      float trust=keep*.63*(1.-smoothstep(.05,.23,length(past.rgb-light)));
      gl_FragColor=vec4(mix(light,clamp(past.rgb,light-extent,light+extent),trust),encodeLog(z));
      #ifdef QUIET
      // Nothing moves: take the plain average of all frames so far.
      if(share>0.) gl_FragColor.rgb=mix(light,texture2D(lastFrame,coord).rgb,share);
      #endif
      #else
      gl_FragColor=vec4(light,1.);
      #include <colorspace_fragment>
      // Low-amplitude display dithering suppresses banding in dark seats.
      gl_FragColor.rgb+=(fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711,.00584))))-.5)/255.;
      #endif
    }`,
  });
  const quad = new T.Mesh(new T.PlaneGeometry(2, 2), mat);
  const display = new T.Mesh(
    quad.geometry,
    new T.MeshBasicMaterial({ depthTest: false, depthWrite: false, toneMapped: false, dithering: !!fine }),
  );
  const jitter = [
    [-0.375, -0.125],
    [0.125, -0.375],
    [0.375, 0.125],
    [-0.125, 0.375],
  ];
  const offsets = quiet ? pixelOffsets(quiet.frames) : [];
  return {
    /** `still` counts the frames since the last change of a quiet view: 0 in motion, then 1 to `frames`. */
    render(scene: T.Scene, mode: Angle, focus: number, dt: number, nearby?: number, still = 0) {
      const { width, height } = renderer.domElement;
      if (target.width !== width || target.height !== height) {
        target.setSize(width, height);
        history.forEach((t) => t.setSize(width, height));
        occlusion.forEach((t) => t.setSize(Math.ceil(width / 2), Math.ceil(height / 2)));
        aoPixel.set(1 / Math.ceil(width / 2), 1 / Math.ceil(height / 2));
        bloom?.resize(width, height);
        previous = undefined;
        pixel.set(1 / width, 1 / height);
      }
      if (shared.clip.value.x !== camera.near || shared.clip.value.y !== camera.far) {
        shared.clip.value.set(camera.near, camera.far);
        previous = undefined;
      }
      uniforms.focus.value = Math.max(0.1, nearby ?? focus);
      uniforms.aperture.value = (apertureFor(mode, nearby) * height) / 720;
      const temporal = history.length > 0;
      const valid = temporal && previous === mode && dt > 0 && (still > 0 || dt <= 0.14);
      projection.copy(camera.projectionMatrix);
      if (valid) {
        const [dx, dy] = still ? offsets[still - 1] : steady ? [0, 0] : jitter[phase % 4];
        phase++;
        camera.projectionMatrix.elements[8] += (2 * dx) / width;
        camera.projectionMatrix.elements[9] += (2 * dy) / height;
        camera.projectionMatrixInverse.copy(camera.projectionMatrix).invert();
      } else phase = 0;
      // Rasterize at the offset sample, but reconstruct air and reproject
      // its history at the pixel centre. Jitter is not camera motion.
      vp.multiplyMatrices(look.air || quiet ? projection : camera.projectionMatrix, camera.matrixWorldInverse);
      uniforms.inverseVP.value.copy(vp).invert();
      uniforms.blend.value = valid ? 1 : 0;
      // The first still frame blends as in motion, then all weigh the same.
      uniforms.share.value = valid && still > 1 ? (still - 1) / still : 0;
      ambient.inverseProjection.value.copy(camera.projectionMatrixInverse);
      ambient.projScale.value = 0.5 * height * camera.projectionMatrix.elements[5];
      // Rotate the sample pattern each frame only where history averages it.
      ambient.spin.value = temporal && valid ? (still ? (still * 0.618) % 1 : (phase % 4) * 0.25 + 0.0625) : 0;
      try {
        renderer.setRenderTarget(target);
        renderer.render(scene, camera);
        if (taps) {
          quad.material = sampleOcclusion;
          renderer.setRenderTarget(occlusion[0]);
          renderer.render(quad, screen);
          quad.material = blurOcclusion;
          renderer.setRenderTarget(occlusion[1]);
          renderer.render(quad, screen);
          quad.material = mat;
        }
        if (bloom && uniforms.glow.value > 0) uniforms.glowMap.value = bloom.render(target.texture);
        uniforms.lastFrame.value = history[index]?.texture;
        index = 1 - index;
        renderer.setRenderTarget(history[index] ?? null);
        renderer.render(quad, screen);
        if (temporal) {
          renderer.setRenderTarget(null);
          display.material.map = history[index].texture;
          renderer.render(display, screen);
        }
        uniforms.previousView.value.copy(vp);
        previous = mode;
      } finally {
        quad.material = mat;
        renderer.setRenderTarget(null);
        camera.projectionMatrix.copy(projection);
        camera.projectionMatrixInverse.copy(projection).invert();
      }
    },
    /** Another sky: the next picture gets this exposure, tint and glow. */
    grade(next: ReturnType<typeof gradeFor>, glow = 0) {
      uniforms.exposure.value = next.exposure;
      uniforms.saturation.value = next.saturation;
      uniforms.lift.value.fromArray(next.lift);
      uniforms.gain.value.fromArray(next.gain);
      uniforms.glow.value = glow;
    },
    dispose() {
      bloom?.dispose();
      history.forEach((t) => t.dispose());
      occlusion.forEach((t) => t.dispose());
      display.material.dispose();
      target.dispose();
      quad.geometry.dispose();
      mat.dispose();
      sampleOcclusion.dispose();
      blurOcclusion.dispose();
    },
  };
}

// Light that spreads in the lens: shrink the bright parts of the picture in
// steps, then widen them again on the way back (dual filter).
function glowChain(renderer: T.WebGLRenderer, screen: T.Camera) {
  const levels = [0, 1, 2, 3, 4, 5].map(() => new T.WebGLRenderTarget(1, 1, { depthBuffer: false, type: T.HalfFloatType }));
  const uniforms = { map: { value: null as T.Texture | null }, texel: { value: new T.Vector2() } };
  const pass = (body: string, blend = false) =>
    new T.ShaderMaterial({
      uniforms,
      depthTest: false,
      depthWrite: false,
      ...(blend && { blending: T.CustomBlending, blendSrc: T.OneFactor, blendDst: T.OneFactor, transparent: true }),
      vertexShader: `varying vec2 coord;void main(){coord=uv;gl_Position=vec4(position.xy,0.,1.);}`,
      fragmentShader: `uniform sampler2D map;uniform vec2 texel;varying vec2 coord;
        vec3 at(float x,float y){return texture2D(map,coord+vec2(x,y)*texel).rgb;}
        ${body}`,
    });
  const shrink = "(at(0.,0.)*4.+at(-1.,-1.)+at(1.,-1.)+at(-1.,1.)+at(1.,1.))*.125";
  // One white pixel of a glint must not flicker as a large blob. A black one must not divide by zero: every blur would spread that.
  const pick =
    pass(`vec3 keep(float x,float y){vec3 c=at(x,y);if(any(isnan(c))||any(isinf(c)))return vec3(0.);c=min(c,vec3(24.));float l=max(c.r,max(c.g,c.b));return l>1.15 ? c*(l-1.15)/(l*(1.+l*.12)) : vec3(0.);}
    void main(){gl_FragColor=vec4(keep(-.5,-.5)+keep(.5,-.5)+keep(-.5,.5)+keep(.5,.5),4.)*.25;}`);
  const down = pass(`void main(){gl_FragColor=vec4(${shrink},1.);}`);
  const up = pass(
    `void main(){gl_FragColor=vec4((at(-1.,0.)+at(1.,0.)+at(0.,-1.)+at(0.,1.)+(at(-.5,.5)+at(.5,.5)+at(-.5,-.5)+at(.5,-.5))*2.)/12.,1.);}`,
    true,
  );
  const quad = new T.Mesh(new T.PlaneGeometry(2, 2), pick);
  const draw = (material: T.ShaderMaterial, from: T.Texture, to: T.WebGLRenderTarget, width: number, height: number) => {
    uniforms.map.value = from;
    uniforms.texel.value.set(1 / width, 1 / height);
    quad.material = material;
    renderer.setRenderTarget(to);
    renderer.render(quad, screen);
  };
  let full = [1, 1];
  return {
    resize(width: number, height: number) {
      full = [width, height];
      levels.forEach((t, i) => t.setSize(Math.max(1, width >> (i + 1)), Math.max(1, height >> (i + 1))));
    },
    render(picture: T.Texture) {
      draw(pick, picture, levels[0], full[0], full[1]);
      for (let i = 1; i < levels.length; i++) draw(down, levels[i - 1].texture, levels[i], levels[i - 1].width, levels[i - 1].height);
      // The wider rings add to the narrower ones.
      const clear = renderer.autoClear;
      renderer.autoClear = false;
      for (let i = levels.length - 1; i > 0; i--) draw(up, levels[i].texture, levels[i - 1], levels[i].width, levels[i].height);
      renderer.autoClear = clear;
      return levels[0].texture;
    },
    dispose() {
      levels.forEach((t) => t.dispose());
      [pick, down, up].forEach((m) => m.dispose());
      quad.geometry.dispose();
    },
  };
}
