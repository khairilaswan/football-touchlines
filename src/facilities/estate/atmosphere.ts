import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";

// The sky of the exterior: a table of the light in clean and hazy air, a map
// of clouds that the graphics card paints once per sky, and a dome that puts
// both together at the resolution of the screen.

const width = 32,
  rows = 64;
// Scattering per kilometre at sea level: air, haze and the ozone layer.
const air = [0.0058, 0.0136, 0.0331],
  haze = 0.004,
  ozone = [0.00065, 0.00188, 0.000085];
const earth = 6360,
  edge = 6460;

function thickness(height: number, elevation: number) {
  // Kilometres of air, haze and ozone on the way out, weighed by density.
  const r = earth + height,
    c = Math.sin(elevation),
    length = -r * c + Math.sqrt(r * r * c * c + edge * edge - r * r);
  const sum = [0, 0, 0];
  const steps = 10;
  for (let i = 0; i < steps; i++) {
    const a = (i / steps) ** 2 * length,
      b = ((i + 1) / steps) ** 2 * length,
      t = (a + b) / 2;
    const h = Math.max(0, Math.sqrt(r * r + t * t + 2 * r * t * c) - earth);
    sum[0] += Math.exp(-h / 8) * (b - a);
    sum[1] += Math.exp(-h / 1.2) * (b - a);
    sum[2] += Math.max(0, 1 - Math.abs(h - 25) / 15) * (b - a);
  }
  return sum;
}
const through = ([a, b, o]: number[], murk: number) => air.map((k, i) => Math.exp(-(a * k + b * haze * murk * 1.1 + o * ozone[i])));

/** The colour of the sun after its way through the air. */
export const sunTint = (elevation: number, murk: number) => through(thickness(0, elevation), murk);

/** Light from the air for every direction, before the glow around the sun is applied to its second half.
 * Columns: angle away from the sun along the horizon. Rows: elevation, finer near the horizon. */
export function airTable(elevation: number, murk: number, strength: number) {
  const pixels = new Uint16Array(width * rows * 2 * 4);
  const sun = [Math.cos(elevation), Math.sin(elevation)];
  for (let row = 0; row < rows; row++) {
    const up = (row / (rows - 1)) ** 2 * (Math.PI / 2),
      c = Math.sin(up),
      r = earth + 0.05;
    const length = -r * c + Math.sqrt(r * r * c * c + edge * edge - r * r);
    const steps = 24;
    for (let column = 0; column < width; column++) {
      const turn = (column / (width - 1)) * Math.PI;
      const towards = Math.cos(up) * Math.cos(turn) * sun[0] + c * sun[1];
      const depth = [0, 0, 0],
        clean = [0, 0, 0],
        dust = [0, 0, 0];
      for (let i = 0; i < steps; i++) {
        const a = (i / steps) ** 2 * length,
          b = ((i + 1) / steps) ** 2 * length,
          t = (a + b) / 2;
        const x = Math.cos(up) * Math.cos(turn) * t,
          y = r + c * t,
          z = Math.cos(up) * Math.sin(turn) * t;
        const far = Math.hypot(x, y, z),
          h = Math.max(0, far - earth);
        const parts = [Math.exp(-h / 8) * (b - a), Math.exp(-h / 1.2) * (b - a), Math.max(0, 1 - Math.abs(h - 25) / 15) * (b - a)];
        parts.forEach((p, k) => (depth[k] += p / 2));
        const height = (x * sun[0] + y * sun[1]) / far;
        // The earth hides the sun from the low air at the far end.
        const seen = T.MathUtils.smoothstep(Math.asin(height) + Math.acos(Math.min(1, earth / far)), -0.02, 0.02);
        const out = thickness(h, Math.max(Math.asin(height), -Math.acos(Math.min(1, earth / far)) + 0.001));
        const light = through(
          depth.map((d, k) => d + out[k]),
          murk,
        );
        // Light that scatters twice fills in, mostly in blue.
        const soft = through(depth, murk);
        for (let k = 0; k < 3; k++) {
          const again = 0.05 * soft[k] * (0.3 + 0.7 * seen) * Math.max(0.05, sun[1] + 0.12);
          clean[k] += air[k] * parts[0] * (light[k] * seen * 0.0597 * (1 + towards * towards) + again);
          dust[k] += haze * murk * parts[1] * (light[k] * seen + again);
        }
        parts.forEach((p, k) => (depth[k] += p / 2));
      }
      const at = (row * width + column) * 4,
        below = at + rows * width * 4;
      for (let k = 0; k < 3; k++) {
        pixels[at + k] = T.DataUtils.toHalfFloat(clean[k] * strength);
        pixels[below + k] = T.DataUtils.toHalfFloat(dust[k] * strength);
      }
    }
  }
  return pixels;
}

export function airTexture() {
  const map = new T.DataTexture(new Uint16Array(width * rows * 2 * 4), width, rows * 2, T.RGBAFormat, T.HalfFloatType);
  map.magFilter = map.minFilter = T.LinearFilter;
  map.needsUpdate = true;
  return map;
}

/** GLSL: `airLight(direction)`, for the dome and for the haze in front of far things, and `shown(light)` for Low. */
export const airCode = `
#ifdef TONE_MAPPING
// Low draws without the lens. This is the curve of the lens: the one of three.js makes dark greens glow.
vec3 shown(vec3 c){
  c *= toneMappingExposure;
  c *= 1.-.28*(1.-smoothstep(0.,.23,min(c.r,min(c.g,c.b))));
  float peak = max(c.r,max(c.g,c.b));
  if(peak<.76) return c;
  float top = 1.-.0576/(peak-.52);
  return mix(c*top/peak,vec3(top),1.-1./(.15*(peak-top)+1.));
}
#endif
uniform sampler2D airMap;
uniform vec3 sunWay;
vec3 airLight(vec3 way){
  float up = sqrt(clamp(asin(clamp(way.y,0.,1.))*.63662,0.,1.));
  float turn = acos(clamp(dot(way.xz,sunWay.xz)*inversesqrt(max(dot(way.xz,way.xz)*dot(sunWay.xz,sunWay.xz),1e-8)),-1.,1.))*.31831;
  vec2 at = (vec2(turn*${width - 1}.,up*${rows - 1}.)+.5)/vec2(${width}.,${rows * 2}.);
  // The haze throws most of its light forward (Henyey-Greenstein, .78).
  float glow = .0312/pow(1.6084-1.56*dot(way,sunWay),1.5);
  return texture2D(airMap,at).rgb+texture2D(airMap,at+vec2(0.,.5)).rgb*glow;
}
`;

// Tiling 3D noise. r: soft lumps, g: cauliflower edges. Made once per session.
const grain = 48;
let lumps: Uint8Array | undefined;
function noiseField() {
  if (lumps) return lumps;
  const rng = randomStream(9173);
  const n = grain;
  lumps = new Uint8Array(n * n * n * 2);
  const soft = [4, 8, 16].map((cells) => ({ cells, values: Float32Array.from({ length: cells ** 3 }, rng) }));
  const round = [6, 12].map((cells) => ({ cells, points: Float32Array.from({ length: cells ** 3 * 3 }, rng) }));
  for (let z = 0, at = 0; z < n; z++)
    for (let y = 0; y < n; y++)
      for (let x = 0; x < n; x++, at += 2) {
        let sum = 0,
          weight = 0.55;
        for (const { cells, values } of soft) {
          const px = (x / n) * cells,
            py = (y / n) * cells,
            pz = (z / n) * cells;
          const ix = Math.floor(px),
            iy = Math.floor(py),
            iz = Math.floor(pz);
          const ease = (t: number) => t * t * (3 - 2 * t);
          const fx = ease(px - ix),
            fy = ease(py - iy),
            fz = ease(pz - iz);
          let value = 0;
          for (let c = 0; c < 8; c++) {
            const a = c & 1,
              b = (c >> 1) & 1,
              d = c >> 2;
            value +=
              values[((ix + a) % cells) + ((iy + b) % cells) * cells + ((iz + d) % cells) * cells * cells] *
              (a ? fx : 1 - fx) *
              (b ? fy : 1 - fy) *
              (d ? fz : 1 - fz);
          }
          sum += value * weight;
          weight *= 0.5;
        }
        lumps[at] = (sum / 0.9625) * 255;
        let edges = 0;
        for (const [octave, { cells, points }] of round.entries()) {
          const px = (x / n) * cells,
            py = (y / n) * cells,
            pz = (z / n) * cells;
          const ix = Math.floor(px),
            iy = Math.floor(py),
            iz = Math.floor(pz);
          let best = 9;
          for (let c = -1; c < 2; c++)
            for (let b = -1; b < 2; b++)
              for (let a = -1; a < 2; a++) {
                const cell =
                  (((ix + a + cells) % cells) + ((iy + b + cells) % cells) * cells + ((iz + c + cells) % cells) * cells * cells) * 3;
                const dx = ix + a + points[cell] - px,
                  dy = iy + b + points[cell + 1] - py,
                  dz = iz + c + points[cell + 2] - pz;
                best = Math.min(best, dx * dx + dy * dy + dz * dz);
              }
          edges += Math.max(0, 1 - Math.sqrt(best)) * (octave ? 0.38 : 0.62);
        }
        lumps[at + 1] = Math.min(1, edges * 1.25) * 255;
      }
  return lumps;
}

export interface Clouds {
  /** 0 clear, 1 closed. */
  cover: number;
  /** Extinction per kilometre. */
  density: number;
  /** Lower and upper edge in kilometres. */
  base: number;
  top: number;
  /** Size of the lumps in kilometres, along and across the wind. */
  size: [number, number];
  /** How far small lumps eat into the edges. */
  fray: number;
}

/** Paint the clouds of one sky, seen from the ground. r: sunlight, g: sky light, b: haze in front, a: cover. */
export function cloudPainter(renderer: T.WebGLRenderer, size: number) {
  const target = new T.WebGLRenderTarget(size, size / 4, { depthBuffer: false, wrapS: T.RepeatWrapping });
  const field = new T.Data3DTexture(noiseField(), grain, grain, grain);
  Object.assign(field, { format: T.RGFormat, magFilter: T.LinearFilter, minFilter: T.LinearFilter, unpackAlignment: 1 });
  field.wrapS = field.wrapT = field.wrapR = T.RepeatWrapping;
  field.needsUpdate = true;
  const uniforms = {
    field: { value: field },
    sunWay: { value: new T.Vector3() },
    layer: { value: new T.Vector4() },
    shape: { value: new T.Vector4() },
  };
  const material = new T.ShaderMaterial({
    uniforms,
    depthTest: false,
    depthWrite: false,
    vertexShader: `varying vec2 coord;void main(){coord=uv;gl_Position=vec4(position.xy,0.,1.);}`,
    fragmentShader: `
    precision highp sampler3D;
    uniform sampler3D field;
    uniform vec3 sunWay;
    uniform vec4 layer; // base, top, extinction, cover
    uniform vec4 shape; // size along x and z, fray
    varying vec2 coord;
    // Soft body of the cloud, and its frayed edge.
    float body(vec3 p,float h){
      vec3 q=vec3(p.x/shape.x,p.y/(.6*shape.x),p.z/shape.y);
      vec2 lump=texture(field,q*.5).rg;
      float wide=texture(field,q*.21+.37).r;
      // Flat below, domed above.
      float rise=smoothstep(0.,.12,h)*(1.-smoothstep(.25,1.,h)*.62);
      return (lump.r*.68+lump.g*.32+(wide-.5)*.75)*rise-(1.-layer.w);
    }
    float dense(vec3 p,float d){
      vec3 q=vec3(p.x/shape.x,p.y/(.6*shape.x),p.z/shape.y);
      float small=texture(field,q*1.9).g*.5+texture(field,q*4.7).g*.32+texture(field,q*11.3).g*.18;
      return clamp(d*4.-(1.-small)*shape.z*(1.-smoothstep(0.,.5,d)),0.,1.);
    }
    float shell(float up,float h){
      const float R=6360.;
      return -R*up+sqrt(R*R*up*up+2.*R*h+h*h);
    }
    float forward(float c,float g){return (1.-g*g)/pow(1.+g*g-2.*g*c,1.5);}
    void main(){
      float turn=(coord.x-.5)*6.2831853,rise=pow(coord.y,1.4)*1.5707963;
      vec3 way=vec3(cos(turn)*cos(rise),sin(rise),sin(turn)*cos(rise));
      float near=shell(way.y,layer.x),far=shell(way.y,layer.y);
      float c=dot(way,sunWay),stride=(far-near)/float(STEPS);
      float left=1.,sum=0.,sunny=0.,sky=0.,reach=0.;
      for(int i=0;i<STEPS;i++){
        float t=near+(float(i)+.5)*stride;
        vec3 p=way*t;
        // The layer bends down with the earth.
        float h=(p.y+dot(p.xz,p.xz)/12720.-layer.x)/(layer.y-layer.x);
        float d=body(p,h);
        if(d>0.)d=dense(p,d);
        if(d>0.){
          float depth=0.,ahead=.05*(layer.y-layer.x);
          for(int k=0;k<4;k++){
            float up=h+sunWay.y*ahead/(layer.y-layer.x);
            if(up<1.)depth+=clamp(body(p+sunWay*ahead,up)*3.,0.,1.)*ahead*.9;
            ahead*=2.1;
          }
          depth*=layer.z;
          // Light finds its way through thick cloud by many turns: add three softer copies.
          float light=exp(-depth)*forward(c,.6)*.34+exp(-depth*.35)*forward(c,.3)*.36+exp(-depth*.1)*.3;
          float block=1.-exp(-d*layer.z*stride);
          float w=left*block;
          sum+=w;
          sunny+=w*light;
          sky+=w*(.3+.7*h)*(1.-.35*d);
          reach+=w*t;
          left*=1.-block;
          if(left<.01)break;
        }
      }
      float a=1.-left;
      if(a<.004){gl_FragColor=vec4(.5,.5,1.,0.);return;}
      gl_FragColor=vec4(sunny/sum*.4,sky/sum,1.-exp(-reach/sum/38.),a);
    }`,
    defines: { STEPS: size > 2048 ? 26 : 18 },
  });
  const quad = new T.Mesh(new T.PlaneGeometry(2, 2), material),
    screen = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  return {
    map: target.texture,
    paint(sun: T.Vector3, { cover, density, base, top, size: [x, z], fray }: Clouds) {
      uniforms.sunWay.value.copy(sun);
      uniforms.layer.value.set(base, top, density, cover);
      uniforms.shape.value.set(x, z, fray, 0);
      const before = renderer.getRenderTarget();
      renderer.setRenderTarget(target);
      renderer.render(quad, screen);
      renderer.setRenderTarget(before);
    },
    dispose() {
      target.dispose();
      field.dispose();
      material.dispose();
      quad.geometry.dispose();
    },
  };
}

/** The sky behind everything. It lies at the far end of the depth range and covers what no building hides. */
export function skyDome(uniforms: Record<string, T.IUniform>) {
  const dome = new T.Mesh(
    new T.PlaneGeometry(2, 2),
    new T.ShaderMaterial({
      uniforms,
      side: T.DoubleSide,
      depthWrite: false,
      vertexShader: `
      varying vec3 vWay;
      void main(){
        // One sheet across the picture. A box around the eye has corners behind it, whose depth is not a number once they are clipped.
        vWay = (inverse(projectionMatrix)*vec4(position.xy,1.,1.)).xyz*mat3(viewMatrix);
        gl_Position = vec4(position.xy,1.,1.);
      }`,
      fragmentShader: `
      ${airCode}
      uniform sampler2D cloudMap;
      uniform vec3 cloudSun, cloudSky, sunDisc, ground;
      uniform float bare;
      varying vec3 vWay;
      void main(){
        vec3 way = normalize(vWay);
        vec3 light = airLight(way);
        float open = 1.;
        if(way.y>0.){
          vec2 at = vec2(atan(way.z,way.x)*.1591549+.5,pow(asin(way.y)*.63662,1./1.4));
          vec4 cloud = textureLod(cloudMap,at,0.);
          vec3 body = cloudSun*cloud.r*2.5+cloudSky*cloud.g;
          light = mix(light,mix(body,light,cloud.b),cloud.a);
          open = 1.-cloud.a;
        }
        // Bare: only the light for the surfaces. The sun has its own lamp, and the ground is not the horizon.
        light = mix(light,ground,bare*smoothstep(.0,-.08,way.y));
        float off = 1.-dot(way,sunWay);
        light += sunDisc*open*(1.-bare)*(smoothstep(6e-5,2e-5,off)+.025*exp(-off*1500.));
        gl_FragColor = vec4(light,1.);
        #ifdef TONE_MAPPING
          gl_FragColor.rgb = shown(gl_FragColor.rgb);
        #endif
        #include <colorspace_fragment>
      }`,
    }),
  );
  dome.frustumCulled = false;
  // After the solid things, so that hidden sky costs nothing.
  dome.renderOrder = 1;
  return dome;
}
