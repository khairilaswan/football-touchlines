import * as T from "three";
import type { Budget } from "./quality";

/** Extinction per metre at pitch level, height scale and lamp scattering. */
export function airProfile(weather: string) {
  switch (weather) {
    case "snow": return { extinction: 0.0046, height: 28, scatter: 0.94 };
    case "rain": return { extinction: 0.0034, height: 22, scatter: 0.78 };
    case "overcast": return { extinction: 0.0021, height: 31, scatter: 0.51 };
    case "hot": return { extinction: 0.0018, height: 12, scatter: 0.35 };
    case "wind": return { extinction: 0.0009, height: 34, scatter: 0.22 };
    default: return { extinction: 0.0013, height: 25, scatter: 0.4 };
  }
}

type Point = [number, number, number];

/** Match-only uniforms for the existing linear-light resolve. The camera
 * rendering that quad is orthographic, so pass the actual observer here. */
export function matchAir(L: number, W: number, weather: string, night: boolean, q: Budget, camera: T.PerspectiveCamera) {
  if (!q.taps) return undefined;
  const profile = airProfile(weather);
  const cloudy = ["overcast", "rain", "snow"].includes(weather);
  const dark = new T.Color(cloudy ? 0x506074 : 0x41536a);
  const bright = new T.Color(cloudy ? 0xabbaca : 0x95afcc);
  const banks = Array.from({ length: 4 }, () => new T.Vector3());
  const axes = banks.map(() => new T.Vector4());
  const centre = new T.Vector3(L / 2, 0, W / 2);
  const uniforms = {
    observer: { value: camera.position },
    airColour: { value: dark.clone() },
    sunlight: { value: new T.Vector4() },
    airDensity: { value: new T.Vector3(profile.extinction, 1 / profile.height, 0) },
    lampOrigins: { value: banks },
    lampAxes: { value: axes },
  };
  return {
    uniforms,
    shader: airShader(night ? q.detail : 0),
    fixtures(places: Point[]) {
      const direction = new T.Vector3();
      for (let i = 0; i < banks.length; i++) {
        const at = places[i];
        axes[i].set(0, 0, 0, 0);
        if (!at || !at.every(Number.isFinite) || at[1] <= 0) continue;
        banks[i].set(...at);
        direction.subVectors(centre, banks[i]);
        const length = direction.length();
        direction.normalize();
        axes[i].set(direction.x, direction.y, direction.z, length);
      }
    },
    update(sun: T.Vector3, direct: number, daylight: number, lamps: number) {
      uniforms.airColour.value.copy(dark).lerp(bright, daylight);
      uniforms.sunlight.value.set(sun.x, sun.y, sun.z, direct * (cloudy ? 0.08 : 1));
      uniforms.airDensity.value.z = night ? profile.scatter * lamps * lamps : 0;
    },
  };
}

export type MatchAir = ReturnType<typeof matchAir>;

// Integrate a soft ellipsoidal light volume over the visible ray segment.
// In unit-sphere coordinates the density is (1 - r²)². Its antiderivative
// gives a continuous result even when the camera enters a beam. No sampled
// slices, history buffer or transparent cone wall crossing a moving player.
const banksGLSL = `
  uniform vec3 lampOrigins[4];
  uniform vec4 lampAxes[4];
  float column(vec3 from, vec3 ray, float limit, vec3 axis, float reach, float width){
    float stretch=width/reach-1.;
    vec3 p=(from+axis*(stretch*dot(from,axis)-width))/width;
    vec3 v=ray+axis*(stretch*dot(ray,axis));
    float speed=length(v);
    v/=speed;
    float mid=-dot(p,v);
    vec3 nearest=p+v*mid;
    float h2=1.-dot(nearest,nearest);
    if(h2<=0.)return 0.;
    float h=sqrt(h2);
    vec2 t=clamp(vec2(-mid,limit*speed/width-mid),-h,h);
    vec2 f=t*(h2*h2+t*t*(.2*t*t-(2./3.)*h2));
    return (f.y-f.x)*width/speed;
  }
`;

function airShader(detail: number) {
  return `
  uniform vec3 observer,airColour,airDensity;
  uniform vec4 sunlight;
  ${detail ? banksGLSL : ""}
  vec3 throughAir(vec3 radiance, vec3 travel, bool sky){
    float distanceToHit=max(length(travel),.001);
    vec3 ray=travel/distanceToHit;
    // Integrate the exponential vertical density between the two heights.
    // The sky already has a horizon gradient. Only nearby beams cross it.
    float endHeight=max(observer.y+travel.y,0.);
    float bottom=max(0.,min(observer.y,endHeight));
    float dh=abs(max(observer.y,0.)-endHeight)*airDensity.y;
    float density=exp(-bottom*airDensity.y)*(dh<.001?1.-dh*.5:(1.-exp(-dh))/dh);
    float depth=airDensity.x*density*distanceToHit*smoothstep(0.,20.,distanceToHit);
    float veil=sky?0.:1.-exp(-depth);
    float forward=max(dot(ray,sunlight.xyz),0.);
    vec3 haze=airColour+vec3(.65,.48,.30)*sunlight.w*pow(forward,8.);
    radiance=mix(radiance,haze,veil);
    ${detail ? `
    float scattered=0.;
    for(int i=0;i<4;i++){
      vec4 bank=lampAxes[i];
      if(bank.w<=0.)continue;
      vec3 origin=observer-lampOrigins[i];
      float toward=max(-dot(ray,bank.xyz),0.);
      float phase=.28+.72*toward*toward;
      // A broad wash over the ground and a brighter core at the housing.
      float path=column(origin,ray,distanceToHit,bank.xyz,bank.w*.36,8.5)*.007;
      ${detail >= 2 ? "path+=column(origin,ray,distanceToHit,bank.xyz,bank.w*.14,3.2)*.049;" : ""}
      scattered+=phase*path;
    }
    radiance+=vec3(.79,.88,1.)*airDensity.z*scattered;` : ""}
    return radiance;
  }`;
}
