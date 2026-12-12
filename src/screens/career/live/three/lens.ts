import * as T from "three";
import type { Budget } from "./quality";
import type { CameraMode } from "./stadium";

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
  const uniforms = {
    source: { value: target.texture },
    depthMap: { value: depth },
    pixel: { value: pixel },
    focus: { value: 20 },
    aperture: { value: 0 },
    clip: { value: new T.Vector2(camera.near, camera.far) },
  };
  const mat = new T.ShaderMaterial({
    uniforms,
    depthTest: false,
    depthWrite: false,
    vertexShader: `varying vec2 coord;
    void main(){coord=uv;gl_Position=vec4(position.xy,0.,1.);}`,
    fragmentShader: `
    uniform sampler2D source,depthMap;
    uniform vec2 pixel,clip;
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
      gl_FragColor=vec4(light,1.);
      #include <colorspace_fragment>
      // Low-amplitude display dithering suppresses banding in dark seats.
      gl_FragColor.rgb+=(fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711,.00584))))-.5)/255.;
    }`,
  });
  const quad = new T.Mesh(new T.PlaneGeometry(2, 2), mat);
  return {
    render(scene: T.Scene, mode: CameraMode, focus: number) {
      const { width, height } = renderer.domElement;
      if (target.width !== width || target.height !== height) {
        target.setSize(width, height);
        pixel.set(1 / width, 1 / height);
      }
      uniforms.focus.value = focus;
      uniforms.aperture.value = ((mode === "touchline" ? 6.7 : mode === "end" ? 3.5 : mode === "broadcast" ? 2.6 : 0) * height) / 720;
      renderer.setRenderTarget(target);
      renderer.render(scene, camera);
      renderer.setRenderTarget(null);
      renderer.render(quad, screen);
    },
    dispose() {
      target.dispose();
      quad.geometry.dispose();
      mat.dispose();
    },
  };
}
