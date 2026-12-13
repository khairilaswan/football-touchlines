import * as T from "three";
import type { Budget } from "./quality";
import type { Angle } from "./director";

// Resolve the depth and colour buffers together. Use a small circle of
// confusion behind the play and leave the separate tactical canvas sharp.
export function broadcastLens(renderer: T.WebGLRenderer, camera: T.PerspectiveCamera, q: Budget) {
  // Low skips the full-screen resolve and its second pair of render targets.
  if (!q.taps)
    return {
      render(scene: T.Scene) {
        renderer.render(scene, camera);
      },
      dispose() {},
    };
  const depth = new T.DepthTexture(1, 1, T.UnsignedIntType);
  const gl = renderer.getContext() as WebGL2RenderingContext;
  const hdr = q.detail >= 2 && renderer.extensions.has("EXT_color_buffer_float");
  const supported = gl.getInternalformatParameter(gl.RENDERBUFFER, hdr ? gl.RGBA16F : gl.RGBA8, gl.SAMPLES) as Int32Array;
  const samples = Math.max(0, ...Array.from(supported).filter((n) => n <= q.msaa && n <= renderer.capabilities.maxSamples));
  const target = new T.WebGLRenderTarget(1, 1, { depthTexture: depth, samples, type: hdr ? T.HalfFloatType : T.UnsignedByteType });
  const screen = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  const pixel = new T.Vector2();
  // Alpha stores logarithmic view depth to reject disocclusions.
  const history = q.detail >= 2 ? [0, 1].map(() => new T.WebGLRenderTarget(1, 1, { depthBuffer: false })) : [];
  const projection = new T.Matrix4(),
    vp = new T.Matrix4();
  let index = 0,
    phase = 0,
    previous: Angle | undefined;
  const uniforms = {
    lastFrame: { value: history[0]?.texture },
    blend: { value: 0 },
    inverseVP: { value: new T.Matrix4() },
    previousView: { value: new T.Matrix4() },
    source: { value: target.texture },
    depthMap: { value: depth },
    pixel: { value: pixel },
    focus: { value: 20 },
    aperture: { value: 0 },
    clip: { value: new T.Vector2(camera.near, camera.far) },
  };
  const mat = new T.ShaderMaterial({
    uniforms,
    defines: history.length ? { TEMPORAL: 1 } : {},
    depthTest: false,
    depthWrite: false,
    vertexShader: `varying vec2 coord;
    void main(){coord=uv;gl_Position=vec4(position.xy,0.,1.);}`,
    fragmentShader: `
    uniform sampler2D source,depthMap;
    uniform vec2 pixel,clip;
    #ifdef TEMPORAL
    uniform sampler2D lastFrame;
    uniform float blend;
    uniform mat4 previousView,inverseVP;
    float encodeDepth(float z){return log2(1.+max(0.,z))/log2(1.+clip.y);}
    #endif
    uniform float focus,aperture;
    varying vec2 coord;
    float distanceAt(vec2 p){
      float d=texture2D(depthMap,p).r;
      return clip.x*clip.y/(clip.y-d*(clip.y-clip.x));
    }
    void main(){
      vec3 centre=texture2D(source,coord).rgb;
      float z=distanceAt(coord);
      float delta=abs(z-focus)/max(z,focus*.78);
      float coc=aperture*clamp(delta-.12,0.,.83);
      vec3 light=centre;
      if(coc>.42){
        vec3 sum=centre;float total=1.;
        vec2 v=vec2(.0,1.);
        for(int i=0;i<${q.taps};i++){
          v=mat2(-.73737,.67549,-.67549,-.73737)*v;
          vec2 q=coord+v*pixel*coc*sqrt((float(i)+.5)/${q.taps}.);
          float tapDepth=distanceAt(q);
          // Reject foreground silhouettes in background bokeh and vice versa.
          float w=smoothstep(.07,.28,abs(tapDepth-focus)/focus)*step(0.,(tapDepth-focus)*(z-focus));
          sum+=texture2D(source,q).rgb*w;
          total+=w;
        }
        light=mix(centre,sum/total,smoothstep(.42,.99,coc));
      }
      #ifdef TEMPORAL
      // Opposite pairs avoid darkening uniformly sloped grass.
      float ao=0.;
      for(int j=0;j<4;j++){
        float a=float(j)*.785398;
        vec2 r=vec2(cos(a),sin(a))*pixel*clamp(125./z,1.5,8.);
        float lo=z-distanceAt(coord-r),hi=z-distanceAt(coord+r);
        ao+=smoothstep(.035,.29,lo+hi)*(1.-smoothstep(.36,1.05,max(abs(lo),abs(hi))));
      }
      light*=1.-.047*ao;
      vec4 old=previousView*inverseVP*vec4(coord*2.-1.,texture2D(depthMap,coord).r*2.-1.,1.);
      vec2 prior=old.xy/max(old.w,.00001)*.5+.5;
      vec2 motion=prior-coord;
      float speed=length(motion/pixel);
      vec4 past=texture2D(lastFrame,prior);
      float keep=blend*(1.-smoothstep(.002,.013,abs(encodeDepth(old.w*z)-past.a)));
      if(old.w<=0. || any(greaterThan(abs(prior-.5),vec2(.5)))) keep=0.;
      vec2 shutter=motion*min(.17,1.4/max(speed,.01))*blend;
      for(int i=-1;i<=1;i+=2){
        vec2 tap=coord+float(i)*shutter;
        float same=1.-smoothstep(.15,.65,abs(distanceAt(tap)-z));
        light=mix(light,texture2D(source,tap).rgb,.18*same*smoothstep(2.,12.,speed));
      }
      #endif
      // Soft highlight rolloff and slightly cool shadows. Grade in linear
      // light before the final transfer to the display colour space.
      vec2 radial=(coord-.5)*2.;
      light*=1.08-.095*dot(radial,radial);
      float lum=dot(light,vec3(.2126,.7152,.0722));
      light=mix(vec3(lum),light,.92);
      light=pow(max(light,vec3(0.)),vec3(1.055,1.046,1.036));
      light=light*vec3(1.126,1.112,1.073)/(1.+.194*light);
      light+=vec3(.003,.005,.009);
      light-=.10*max(light-.82,vec3(0.));
      #ifdef TEMPORAL
      // Limit history by local contrast to avoid trails from moving limbs.
      vec3 extent=vec3(.018);
      for(int i=0;i<4;i++){
        vec2 stepUV=(i<2?vec2(1,0):vec2(0,1))*pixel*(i%2==0?1.:-1.);
        extent=max(extent,abs(centre-texture2D(source,coord+stepUV).rgb));
      }
      extent=min(extent,vec3(.14));
      float trust=keep*.63*(1.-smoothstep(.05,.23,length(past.rgb-light)));
      gl_FragColor=vec4(mix(light,clamp(past.rgb,light-extent,light+extent),trust),encodeDepth(z));
      #else
      gl_FragColor=vec4(light,1.);
      #include <colorspace_fragment>
      // Low-amplitude display dithering suppresses banding in dark seats.
      gl_FragColor.rgb+=(fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711,.00584))))-.5)/255.;
      #endif
    }`,
  });
  const quad = new T.Mesh(new T.PlaneGeometry(2, 2), mat);
  const display = new T.Mesh(quad.geometry, new T.MeshBasicMaterial({ depthTest: false, depthWrite: false }));
  const jitter = [
    [-0.375, -0.125],
    [0.125, -0.375],
    [0.375, 0.125],
    [-0.125, 0.375],
  ];
  return {
    render(scene: T.Scene, mode: Angle, focus: number, dt: number) {
      const { width, height } = renderer.domElement;
      if (target.width !== width || target.height !== height) {
        target.setSize(width, height);
        history.forEach((t) => t.setSize(width, height));
        previous = undefined;
        pixel.set(1 / width, 1 / height);
      }
      uniforms.focus.value = focus;
      uniforms.aperture.value =
        ((["touchline", "portrait", "dugout", "follow"].includes(mode) ? 6.7 : mode === "end" ? 3.5 : mode === "broadcast" ? 2.6 : 0) *
          height) /
        720;
      const temporal = history.length > 0;
      const valid = temporal && previous === mode && dt > 0 && dt <= 0.14;
      projection.copy(camera.projectionMatrix);
      if (valid) {
        const [dx, dy] = jitter[phase++ % 4];
        camera.projectionMatrix.elements[8] += (2 * dx) / width;
        camera.projectionMatrix.elements[9] += (2 * dy) / height;
        camera.projectionMatrixInverse.copy(camera.projectionMatrix).invert();
      } else phase = 0;
      vp.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
      uniforms.inverseVP.value.copy(vp).invert();
      uniforms.blend.value = valid ? 1 : 0;
      try {
        renderer.setRenderTarget(target);
        renderer.render(scene, camera);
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
        renderer.setRenderTarget(null);
        camera.projectionMatrix.copy(projection);
        camera.projectionMatrixInverse.copy(projection).invert();
      }
    },
    dispose() {
      history.forEach((t) => t.dispose());
      display.material.dispose();
      target.dispose();
      quad.geometry.dispose();
      mat.dispose();
    },
  };
}
