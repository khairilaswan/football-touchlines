import * as T from "three";
import type { Budget } from "./quality";
import { randomStream } from "./surfaces";

// Tileable value noise for the high cloud layer. The sky texture is
// generated once, so there are no extra sky passes or animated seams.
function cloudField() {
  const rand = randomStream(3871);
  const grid = Float32Array.from({ length: 128 * 128 }, rand);
  const at = (x: number, y: number) => grid[(x & 127) + (y & 127) * 128];
  const { lerp, smoothstep } = T.MathUtils;
  return (x: number, y: number) => {
    const a = Math.floor(x), b = Math.floor(y);
    const u = smoothstep(x - a, 0, 1), v = smoothstep(y - b, 0, 1);
    return lerp(lerp(at(a, b), at(a + 1, b), u), lerp(at(a, b + 1), at(a + 1, b + 1), u), v);
  };
}

// Linear radiance for the roughness-filtered environment. A bright strip of sky
// and four banks of lamps give wet turf, painted steel and the ball a common
// horizon. Generate once per venue, without reading back a live cube camera.
export function skyMap(night: boolean, cloudy: boolean, sun: T.Vector3) {
  const w = 512,
    h = 256;
  const noise = cloudField();
  const pixels = new Uint16Array(w * h * 4);
  const horizon = new T.Color(night ? 0x44547c : cloudy ? 0xdce1ea : 0xd7ebff);
  const zenith = new T.Color(night ? 0x070e22 : cloudy ? 0x8899ac : 0x4189d0);
  const bowl = new T.Color(night ? 0x121927 : 0x435165);
  const grass = new T.Color(night ? 0x1b3424 : 0x406137);
  const mist = new T.Color(night ? 0x465577 : cloudy ? 0xe7edf6 : 0xfff8ed);
  const color = new T.Color(),
    ray = new T.Vector3();
  for (let row = 0; row < h; row++) {
    const phi = ((row + 0.5) / h - 0.5) * Math.PI;
    for (let col = 0; col < w; col++) {
      const theta = ((col + 0.5) / w - 0.5) * Math.PI * 2;
      ray.set(Math.cos(phi) * Math.cos(theta), Math.sin(phi), Math.cos(phi) * Math.sin(theta));
      if (ray.y < 0) color.copy(bowl).lerp(grass, Math.min(1, -ray.y * 2.6));
      else color.copy(horizon).lerp(zenith, Math.sqrt(ray.y));
      // Use ray direction to keep the cloud deck continuous at the seam.
      if (ray.y > 0) {
        const x = ray.x / (0.24 + ray.y),
          z = ray.z / (0.24 + ray.y);
        let field = 0;
        for (let octave = 1; octave <= 16; octave *= 2)
          field += (noise(x * 2.8 * octave + 23.7, z * 3.9 * octave + 19.2) - 0.5) / octave;
        const cover = T.MathUtils.smoothstep(field, cloudy ? -0.36 : 0.04, cloudy ? 0.16 : 0.34);
        const silver = T.MathUtils.smoothstep(ray.dot(sun), 0.42, 1);
        color.lerp(mist, cover * (night ? 0.32 : 0.8));
        if (!night) color.multiplyScalar(1 + cover * (0.27 * silver - 0.33 * field));
      }
      const light = night
        ? Math.exp(-Math.pow((phi - 0.38) * 36, 2)) * Math.pow(Math.abs(Math.sin(2 * theta)), 48) * 16
        : Math.pow(Math.max(0, ray.dot(sun)), cloudy ? 12 : 310) * (cloudy ? 0.42 : 8);
      const k = (row * w + col) * 4;
      pixels[k] = T.DataUtils.toHalfFloat(color.r + light * (night ? 0.85 : 1));
      pixels[k + 1] = T.DataUtils.toHalfFloat(color.g + light * 0.95);
      pixels[k + 2] = T.DataUtils.toHalfFloat(color.b + light * (night ? 1 : 0.84));
      pixels[k + 3] = T.DataUtils.toHalfFloat(1);
    }
  }
  const map = new T.DataTexture(pixels, w, h, T.RGBAFormat, T.HalfFloatType);
  map.mapping = T.EquirectangularReflectionMapping;
  map.magFilter = map.minFilter = T.LinearFilter;
  map.colorSpace = T.LinearSRGBColorSpace;
  map.needsUpdate = true;
  return map;
}

export function lights(
  scene: T.Scene,
  L: number,
  W: number,
  night: boolean,
  weather: string,
  kickoff: number,
  q: Budget,
  renderer: T.WebGLRenderer,
  floodlights?: [number, number, number][],
  masts?: [number, number, number][],
) {
  const cloudy = ["overcast", "rain", "snow"].includes(weather);
  scene.background = new T.Color(night ? 0x101934 : cloudy ? 0xb5c7d4 : 0x90c5ed);
  scene.fog = new T.Fog(night ? 0x27304a : cloudy ? 0xa5b2bf : 0x8da5bf, cloudy ? 34 : 48, cloudy ? 228 : 330);
  const centre = new T.Vector3(L / 2, 0, W / 2);
  const key = new T.DirectionalLight(night ? 0xe6f3ff : cloudy ? 0xf1f6ff : 0xfff2d9, night ? 2.05 : cloudy ? 1.52 : 3.34);
  key.target.position.copy(centre);
  key.castShadow = q.shadow > 0;
  const d = Math.hypot(L, W) * 0.525;
  const limit = Math.min(q.shadow, renderer.capabilities.maxTextureSize);
  Object.assign(key.shadow.camera, { left: -d, right: d, top: d, bottom: -d, near: 1, far: 240 });
  key.shadow.camera.updateProjectionMatrix();
  key.shadow.mapSize.set(limit, limit);
  key.shadow.normalBias = 0.008;
  key.shadow.bias = -0.00004;
  key.shadow.radius = cloudy ? 3 : 1.4;
  // Split the key intensity between the whole-pitch shadow map and a
  // higher-resolution field around play to preserve exposure.
  const local = q.detail >= 2 ? new T.DirectionalLight(key.color, key.intensity * 0.32) : null;
  if (local) {
    key.intensity -= local.intensity;
    local.castShadow = true;
    const size = Math.min(limit, 1024);
    local.shadow.mapSize.set(size, size);
    Object.assign(local.shadow.camera, { left: -14, right: 14, bottom: -14, top: 14, near: 1, far: 240 });
    local.shadow.camera.updateProjectionMatrix();
    local.shadow.bias = -0.00003;
    local.shadow.normalBias = 0.004;
    scene.add(local, local.target);
  }
  const original = key.color.clone(),
    amber = new T.Color(0xffbe8f);
  const sun = new T.Vector3();
  function position(time: number, x = L / 2, z = W / 2) {
    // Advance the bearing with match time, including seeks and half-time.
    const angle = ((kickoff + time / 60 - 720) / 720) * Math.PI;
    if (night) sun.set(-0.82, 0.85, -0.68);
    else sun.set(-Math.sin(angle), 0.53 + 0.75 * Math.max(0, Math.cos(angle)), -0.5);
    sun.normalize();
    key.position.copy(centre).addScaledVector(sun, 112);
    if (!night && !cloudy) key.color.copy(original).lerp(amber, T.MathUtils.smoothstep(kickoff + time / 60, 970, 1110));
    if (local) {
      const grid = 28 / local.shadow.mapSize.x;
      local.color.copy(key.color);
      local.target.position.set(Math.round(x / grid) * grid, 0, Math.round(z / grid) * grid);
      local.position.copy(local.target.position).addScaledVector(sun, 112);
    }
  }
  position(0);
  const env = q.detail > 0 && (renderer.extensions.has("EXT_color_buffer_float") || renderer.extensions.has("EXT_color_buffer_half_float"));
  if (env) {
    const sky = skyMap(night, cloudy, sun);
    scene.environment = sky;
    scene.environmentIntensity = night ? 0.64 : cloudy ? 0.56 : 0.7;
    // The four HDR lobes in the night map are reflection sources only.
    // Visible floodlights belong on the stadium structure, never in the sky.
    if (!night) scene.background = sky;
  }
  // Keep the sky fill well below the sun. An even, bright fill removes the
  // shape from bodies and stands and reads as a lit model. The ground colour
  // is bounce light off the turf, cooler sky against a warmer sun.
  const skyFill = (night ? 1.38 : cloudy ? 1.74 : 1.22) - (env ? 0.34 : 0);
  scene.add(key, key.target, new T.HemisphereLight(night ? 0xd8e6ff : 0xdce9ff, night ? 0x818985 : 0xa19d83, skyFill));
  // Broad, low-angle light reflected from the open side of the dugout.
  // Grazes the grass and reaches the eyes even under a canopy.
  const bounce = new T.DirectionalLight(night ? 0xe8efff : 0xffebd5, night ? 0.4 : cloudy ? 0.49 : 0.51);
  bounce.position.set(0.36, 0.12, -1);
  scene.add(bounce);
  // Keep the back light on all settings. At night the close tiers also get
  // inverse-square spot lights from the four pitch corners.
  const banks = night && q.detail >= 2;
  const fill = new T.DirectionalLight(0xc7dbf9, night ? (banks ? 0.68 : 1.32) : 0.4);
  fill.position.set(25, 25, 48);
  scene.add(fill);
  if (banks) {
    const bankPositions: [number, number, number][] =
      floodlights && floodlights.length > 0
        ? floodlights
        : [
            [-7, 32, -7],
            [-7, 32, W + 7],
            [L + 7, 32, -7],
            [L + 7, 32, W + 7],
          ];
    for (const [corner, [x, y, z]] of bankPositions.entries()) {
      const lamp = new T.SpotLight(0xe1eeff, 1560, 175, Math.PI * 0.315, 0.59, 2);
      lamp.position.set(x, y, z);
      lamp.target.position.copy(centre);
      scene.add(lamp, lamp.target);
      // The visible beam starts at the lamps of the stand or tower. The light
      // itself keeps one place, so the pitch is as bright on every ground.
      const source = masts ? new T.Vector3(...masts[corner]) : lamp.position;
      const axis = centre.clone().sub(source);
      const cone = new T.CylinderGeometry(1.4, 18, axis.length(), 28, 1, true);
      const beam = new T.Mesh(
        cone,
        new T.ShaderMaterial({
          transparent: true,
          depthWrite: false,
          side: T.BackSide,
          blending: T.AdditiveBlending,
          uniforms: { density: { value: cloudy ? 0.145 : 0.068 } },
          vertexShader: `varying float fade;
          void main(){
            vec4 v=modelViewMatrix*vec4(position,1.);
            fade=pow(uv.y,2.)*pow(abs(dot(normalize(normalMatrix*normal),normalize(v.xyz))),.65);
            gl_Position=projectionMatrix*v;
          }`,
          fragmentShader: `varying float fade;uniform float density;
          void main(){gl_FragColor=vec4(.68,.82,1.,fade*density);}`,
        }),
      );
      beam.position.lerpVectors(source, centre, 0.5);
      beam.quaternion.setFromUnitVectors(new T.Vector3(0, -1, 0), axis.normalize());
      scene.add(beam);
    }
  }
  // The direction towards the sun or the main floodlight bank, for the
  // painted shadows that stand in when the shadow map is off.
  return Object.assign(position, { direction: sun, night });
}
