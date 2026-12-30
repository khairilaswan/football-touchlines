import * as T from "three";
import type { Daylight } from "./daylight";
import type { Budget } from "./quality";
import { daySky, eveningOf, eveningSky } from "./sky";
import { softSun } from "./sunShadow";
import { randomStream } from "./surfaces";
import { lightBowl } from "./bowlLight";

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
// `dark` is 0 by day, 1 at night and between them at dusk.
export function skyMap(dark: number, cloudy: boolean, sun: T.Vector3, banks?: T.Vector3[]) {
  const w = 512,
    h = 256;
  const noise = cloudField();
  const pixels = new Uint16Array(w * h * 4);
  const mixed = (day: number, night: number) => new T.Color(day).lerp(new T.Color(night), dark);
  const horizon = mixed(cloudy ? 0xdce1ea : 0xd7ebff, 0x44547c);
  const zenith = mixed(cloudy ? 0x8899ac : 0x4189d0, 0x070e22);
  const bowl = mixed(0x435165, 0x121927);
  const grass = mixed(cloudy ? 0x406137 : 0x687647, 0x1b3424);
  // On the pitch the stands hide the sky up to some twenty degrees, so by day the light comes from
  // above. Without them it comes from all around, and a body in the shade of a roof looks flat.
  const rim = (ray: T.Vector3) => (1 - dark) * (1 - T.MathUtils.smoothstep(ray.y, 0.22, 0.42));
  const mist = mixed(cloudy ? 0xe7edf6 : 0xfff8ed, 0x465577);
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
        color.lerp(mist, cover * (0.8 - 0.48 * dark));
        color.multiplyScalar(1 + (1 - dark) * cover * (0.27 * silver - 0.33 * field));
      }
      if (ray.y > 0) color.lerp(bowl, 0.86 * rim(ray));
      // Keep glints on wet grass and the ball aligned with the stadium.
      // The angular size of a bank stays finite even in a small ground.
      let lamps = 0;
      if (dark && ray.y > 0) {
        if (banks) {
          for (const bank of banks) {
            const delta = 1 - ray.dot(bank);
            if (delta < 0.025) lamps += dark * 19 * Math.exp(-350 * delta - 860 * (ray.y - bank.y) ** 2);
          }
        } else lamps = dark * Math.exp(-Math.pow((phi - 0.38) * 36, 2)) * Math.pow(Math.abs(Math.sin(2 * theta)), 48) * 16;
      }
      const disc = (1 - dark) * Math.pow(Math.max(0, ray.dot(sun)), cloudy ? 12 : 310) * (cloudy ? 0.42 : 8);
      const k = (row * w + col) * 4;
      pixels[k] = T.DataUtils.toHalfFloat(color.r + lamps * 0.85 + disc);
      pixels[k + 1] = T.DataUtils.toHalfFloat(color.g + (lamps + disc) * 0.95);
      pixels[k + 2] = T.DataUtils.toHalfFloat(color.b + lamps + disc * 0.84);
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

/** Radius of the ground, in metres, that the shadows of the lamps cover for a
 * view that is `half` as wide. Few steps: another size draws every edge anew. */
export const shadowReach = (half: number) => [16, 28, 44, 68].find((r) => r >= half * 0.95) ?? 68;

/** One corner's bank of lamps, with a shadow for everybody on the pitch. */
function floodlight([x, y, z]: Point, centre: T.Vector3, size: number) {
  // A bank represents a fan of individually aimed fixtures. Aim down into
  // its own quadrant so the goal line is lit even under a low roof. The
  // camera side provides a neutral key, the other side a cooler rim.
  const front = z > centre.z;
  const lamp = new T.SpotLight(front ? 0xfffdf9 : 0xdcecff, 1, 0, 1.53, 0.46, 0);
  lamp.position.set(x, y, z);
  lamp.target.position.copy(centre).lerp(lamp.position, 0.7).setY(0);
  // Compensate for projected area on horizontal turf. Bound the gain
  // so low masts cannot blow out a player's vertical shirt front.
  const cosine = y / lamp.position.distanceTo(centre);
  const weight = (front ? 1.18 : 0.82) * (x < centre.x ? 1.09 : 0.91);
  const power = weight * T.MathUtils.clamp(0.59 / cosine, 0.98, 1.91);
  const { shadow } = lamp,
    view = shadow.camera,
    target = new T.Object3D();
  lamp.castShadow = true;
  shadow.mapSize.set(size, size);
  shadow.bias = -0.0004;
  shadow.normalBias = 0.012;
  // The light covers the whole ground, its shadow map only what the camera
  // looks at. The view always starts at the lamp, so shadows keep their direction.
  const update = Object.getPrototypeOf(Object.getPrototypeOf(shadow)).updateMatrices;
  shadow.updateMatrices = () => update.call(shadow, { matrixWorld: lamp.matrixWorld, target });
  return {
    lamp,
    power,
    aim(x: number, z: number, reach: number) {
      const step = reach / 8;
      target.position.set(Math.round(x / step) * step, 0.9, Math.round(z / step) * step);
      target.updateMatrixWorld();
      const away = target.position.distanceTo(lamp.position);
      view.fov = 2 * T.MathUtils.radToDeg(Math.asin(Math.min(0.84, reach / away)));
      // Skip what hangs right in front of the lamps: the edge of a roof, a wall.
      view.near = Math.max(0.4 * away, away - 1.1 * reach);
      view.far = away + 1.1 * reach;
      view.updateProjectionMatrix();
    },
  };
}
/** Half the width, in metres, of the finer map for the sun's shadows: around a low
 * camera, and for a view of a third of the pitch or more. */
export const NEAR_SHADOWS = 13;
const WIDE_SHADOWS = 32;
/** How far off the sun's cameras stand, and how far they see. */
const AWAY = 170,
  FAR = 360;
/** Both spectator meshes use the same shadow map and sun direction.
 * The fourth component of sunWay is zero when there is no direct sun. */
export interface Sunlight {
  sunMap: T.IUniform<T.Texture | null>;
  sunMatrix: T.IUniform<T.Matrix4>;
  sunWay: T.IUniform<T.Vector4>;
}
type Point = [x: number, y: number, z: number];

export function lights(
  scene: T.Scene,
  L: number,
  W: number,
  day: Daylight,
  weather: string,
  q: Budget,
  renderer: T.WebGLRenderer,
  floodlights?: Point[],
  masts?: Point[],
) {
  const { floodlit, kickoff } = day;
  const cloudy = ["overcast", "rain", "snow"].includes(weather);
  // How the light starts and ends. Without lamps it is day from end to end.
  const lightAt = (clock: number) => (floodlit ? eveningOf(day.above(clock)?.altitude ?? -40) : { air: 1, sun: 1, amber: 0 });
  const sunny = lightAt(kickoff).sun > 0;
  const blend = (night: T.ColorRepresentation, light: T.ColorRepresentation) => {
    const [dark, bright] = [new T.Color(night), new T.Color(light)];
    return (into: T.Color, air: number) => into.copy(dark).lerp(bright, air);
  };
  const { lerp } = T.MathUtils;
  scene.background = new T.Color(cloudy ? 0xb5c7d4 : 0x90c5ed);
  const fog = new T.Fog(0, cloudy ? 34 : 48, cloudy ? 228 : 330);
  const fogged = blend(cloudy ? 0x45535e : 0x334452, cloudy ? 0xa5b2bf : 0x8da5bf);
  scene.fog = fog;
  const centre = new T.Vector3(L / 2, 0, W / 2);
  const limit = Math.min(q.shadow, renderer.capabilities.maxTextureSize);
  // High and Ultra light a night from all four corners. The others keep one strong side.
  const corners = floodlit && q.detail >= 2;
  /** A sun, or the lamps where one light stands for all of them. */
  function parallel(colour: T.ColorRepresentation, power: number) {
    const key = new T.DirectionalLight(colour, power);
    key.target.position.copy(centre);
    key.castShadow = q.shadow > 0;
    const d = Math.hypot(L, W) * 0.525;
    Object.assign(key.shadow.camera, { left: -d, right: d, top: d, bottom: -d, near: 1, far: 240 });
    key.shadow.camera.updateProjectionMatrix();
    key.shadow.mapSize.set(limit, limit);
    key.shadow.normalBias = 0.008;
    key.shadow.bias = -0.00004;
    key.shadow.radius = cloudy ? 3 : 1.4;
    scene.add(key, key.target);
    return key;
  }
  // Low has no light from the sky picture and no film curve, so its sun is softer.
  const plain = q.detail === 0;
  const power = cloudy ? 1.05 : plain ? 3.34 : 5.2;
  const key = sunny ? parallel(cloudy ? 0xf1f6ff : 0xfff0d6, power) : null;
  // High and Ultra draw the shadows near the camera from a second, finer map,
  // and blur each one by how far away the thing that throws it is.
  const local = key && q.detail >= 2 && !floodlit ? new T.DirectionalLight(key.color, 0) : null;
  const sunlight: Sunlight = { sunMap: { value: null }, sunMatrix: { value: new T.Matrix4() }, sunWay: { value: new T.Vector4(0, 1, 0, 0) } };
  scene.userData.sunlight = sunlight;
  let reach = 0;
  function sharpen(half: number) {
    if (!key || !local || half === reach) return;
    reach = half;
    Object.assign(local.shadow.camera, { left: -half, right: half, bottom: -half, top: half, near: 1, far: FAR });
    local.shadow.camera.updateProjectionMatrix();
    softSun(key, local, cloudy ? 0.11 : 0.0075);
  }
  if (key && local) {
    // The coarse map takes in the stands, so that the roofs shade the fans as well.
    Object.assign(key.shadow.camera, { left: -106, right: 106, top: 106, bottom: -106, far: FAR });
    key.shadow.camera.updateProjectionMatrix();
    local.castShadow = true;
    const size = Math.min(limit, 2048);
    local.shadow.mapSize.set(size, size);
    local.shadow.bias = -0.00002;
    local.shadow.normalBias = 0.011;
    sharpen(NEAR_SHADOWS);
    scene.add(local, local.target);
  }
  const side = floodlit && !corners ? parallel(0xfffdf9, 2.05) : null;
  side?.position.set(-0.82, 0.85, 0.68).setLength(112).add(centre);
  const spots: Point[] = [
    [-7, 32, -7],
    [-7, 32, W + 7],
    [L + 7, 32, -7],
    [L + 7, 32, W + 7],
  ];
  // An uploaded ground says where its lamps hang. Take the closest to each corner, if they stand all around.
  const fixtures = (floodlights ?? masts)?.filter((at) => at.every(Number.isFinite) && at[1] > 0);
  const hung = spots.map(([x, , z]) => {
    const away = (at: Point) => Math.hypot(at[0] - x, at[2] - z);
    return fixtures?.length ? fixtures.reduce((best, at) => (away(at) < away(best) ? at : best)) : undefined;
  });
  const places = hung.every((at, i): at is Point => !!at && at[1] >= 18 && hung.indexOf(at) === i) ? hung : spots;
  const lamps = corners ? places.map((at) => floodlight(at, centre, Math.min(2048, limit * 0.75))) : [];
  lamps.forEach(({ lamp }) => scene.add(lamp, lamp.target));
  const mist = { value: 0 };
  const dark = { value: 0 };
  let setBanks: ReturnType<typeof lightBowl> | undefined;
  if (corners)
    for (const from of masts ?? places) {
      // The visible beam always starts at the physical fixture.
      const source = new T.Vector3(...from);
      const axis = centre.clone().sub(source);
      const beam = new T.Mesh(
        new T.CylinderGeometry(1.4, 18, axis.length(), 28, 1, true),
        new T.ShaderMaterial({
          transparent: true,
          depthWrite: false,
          side: T.BackSide,
          blending: T.AdditiveBlending,
          uniforms: { density: mist },
          // Evaluate the view angle per pixel. Interpolating brightness
          // across long triangles makes a fan of bright stripes in wide shots.
          vertexShader: `varying vec3 ray,wall;
          varying float along;
          void main(){
            vec4 v=modelViewMatrix*vec4(position,1.);
            ray=v.xyz;
            wall=normalMatrix*normal;
            along=uv.y;
            gl_Position=projectionMatrix*v;
          }`,
          fragmentShader: `varying vec3 ray,wall;
          varying float along;
          uniform float density;
          void main(){
            float facing=max(0.,dot(normalize(wall),normalize(ray)));
            float scatter=facing*facing*along*along*along;
            // Feather the ends near both the housing and the grass.
            scatter*=smoothstep(.1,.48,along)*(1.-smoothstep(.94,1.,along));
            gl_FragColor=vec4(.61,.81,1.,scatter*density);
          }`,
        }),
      );
      beam.position.lerpVectors(source, centre, 0.5);
      beam.quaternion.setFromUnitVectors(new T.Vector3(0, -1, 0), axis.normalize());
      scene.add(beam);
    }
  const env = q.detail > 0 && (renderer.extensions.has("EXT_color_buffer_float") || renderer.extensions.has("EXT_color_buffer_half_float"));
  // Keep the sky fill well below the sun. An even, bright fill removes the
  // shape from bodies and stands and reads as a lit model. The ground colour
  // is bounce light off the turf, cooler sky against a warmer sun.
  const hemisphere = new T.HemisphereLight();
  const skies = blend(0xd2e1ee, 0xdce9ff),
    turf = blend(0xa2ae81, cloudy || plain ? 0xa19d83 : 0x7a7a5e);
  // Broad, low-angle light reflected from the open side of the dugout.
  // Grazes the grass and reaches the eyes even under a canopy.
  const bounce = new T.DirectionalLight();
  const bounced = blend(0xfff3e3, 0xffebd5);
  bounce.position.set(0.36, 0.12, floodlit ? 1 : -1);
  // Keep the back light on all settings.
  const fill = new T.DirectionalLight(0xc7dbf9);
  fill.position.set(25, 25, floodlit ? -48 : 48);
  scene.add(hemisphere, bounce, fill);
  const dome = floodlit ? eveningSky(cloudy, q.detail) : null;
  if (dome) scene.add(dome);
  const daylight = !floodlit && q.detail > 0 ? daySky(cloudy, q.detail) : null;
  if (daylight) scene.add(daylight);

  const original = key?.color.clone(),
    amber = new T.Color(0xffbe8f),
    red = new T.Color(0xff8f52);
  const sun = new T.Vector3();
  /** Light the ground for a time on the clock. The sharpest shadow of the sun goes to `x`, `z`,
   * and those of the lamps to the middle of the `view` and half its width around it. */
  function position(clock: number, x = L / 2, z = W / 2, view = { x, z, half: 68 }) {
    const above = floodlit ? day.above(clock) : undefined;
    const light = lightAt(clock);
    // Advance the bearing with match time, including seeks and half-time.
    const angle = ((clock - 720) / 720) * Math.PI;
    if (above) {
      // Stands hide a very low sun. Lift it a little, so that it still reaches the pitch.
      sun.set(above.sun[0], 0, above.sun[2]).normalize().setY(Math.tan(T.MathUtils.degToRad(Math.max(15, above.altitude))));
    } else sun.set(-Math.sin(angle), 0.53 + 0.75 * Math.max(0, Math.cos(angle)), -0.5);
    sun.normalize();
    if (key) {
      key.position.copy(centre).addScaledVector(sun, local ? AWAY : 112);
      if (floodlit) {
        key.intensity = power * light.sun;
        // Nothing to draw in it once the sun is down. The light stays in the scene, as another count of lights means new shaders.
        key.shadow.autoUpdate = light.sun > 0;
        if (!cloudy) key.color.copy(original!).lerp(red, light.amber);
      } else if (!cloudy) key.color.copy(original!).lerp(amber, T.MathUtils.smoothstep(clock, 970, 1110));
    }
    if (key && local) {
      sharpen(view.half > 24 ? WIDE_SHADOWS : NEAR_SHADOWS);
      const grid = (2 * reach) / local.shadow.mapSize.x;
      local.target.position.set(Math.round(x / grid) * grid, 0, Math.round(z / grid) * grid);
      local.position.copy(local.target.position).addScaledVector(sun, AWAY);
      sunlight.sunMap.value = key.shadow.map?.texture ?? null;
      sunlight.sunMatrix.value.copy(key.shadow.matrix);
      sunlight.sunWay.value.set(sun.x, sun.y, sun.z, sunlight.sunMap.value && !cloudy ? 1 : 0);
    }
    // The camera opens up as the day fades, so the lamps seem to grow.
    const { air } = light,
      lit = floodlit ? 1 - 0.59 * air - 0.29 * light.sun : 0;
    lamps.forEach(({ lamp, aim, power }) => {
      lamp.intensity = power * lit;
      aim(view.x, view.z, shadowReach(view.half));
    });
    if (side) side.intensity = 2.25 * lit;
    mist.value = (cloudy ? 0.16 : 0.082) * lit * lit;
    dark.value = 1 - air;
    setBanks?.(lit);
    fogged(fog.color, air);
    skies(hemisphere.color, air);
    turf(hemisphere.groundColor, air);
    hemisphere.intensity = lerp(corners ? 0.83 : 1.38, cloudy ? 2 : plain ? 1.22 : 0.78, air) - (env ? 0.34 : 0);
    bounced(bounce.color, air);
    bounce.intensity = lerp(corners ? 0.23 : 0.36, cloudy ? 0.49 : plain ? 0.51 : 0.3, air);
    fill.intensity = lerp(corners ? 0.29 : 1.28, cloudy || plain ? 0.4 : 0.22, air);
    scene.environmentIntensity = lerp(0.64, cloudy ? 0.85 : 1.5, air);
    dome?.show(clock, above);
    daylight?.show(clock, sun);
    state.sun = floodlit ? light.sun : 1;
    state.lamps = lit;
    state.air = air;
  }
  // The direction towards the sun, and how strong it and the lamps are, for
  // the painted shadows that stand in when the shadow map is off.
  const state = { direction: sun, sun: 1, lamps: 0, air: 1, places };
  position(kickoff);
  if (env) {
    // The four HDR lobes in the night map are reflection sources only.
    // Visible floodlights belong on the stadium structure, never in the sky.
    const directions = places.map((at) => new T.Vector3(...at).sub(centre).normalize());
    const sky = skyMap(1 - lightAt(kickoff + 55).air, cloudy, sun, directions);
    scene.environment = sky;
  }
  if (dome || daylight) scene.background = null;
  function stands(roots: T.Object3D[]) {
    if (!floodlit) return;
    setBanks = lightBowl(roots, L, W, dark);
    setBanks(state.lamps);
  }
  return Object.assign(position, { state, stands });
}
