import * as T from "three";

// A blink closes faster than it opens. Slightly different intervals and the
// occasional second blink come from replay time, never a wall clock.
export function blinkAt(time: number, offset: number) {
  const { smoothstep } = T.MathUtils;
  const cycle = 3.65 + .73 * Math.sin(3.7 * offset);
  const t = time + offset * 1.91;
  const index = Math.floor(t / cycle);
  const phase = t - index * cycle - .55 - .46 * Math.sin(index * 7.94 + offset * 4.7);
  const lid = (s: number) => smoothstep(s, 0, .064) * (1 - smoothstep(s, .086, .195));
  return lid(phase) + (Math.cos(index * 17.3 + offset) > .81 ? .86 * lid(phase - .29) : 0);
}

// Eye offsets, in metres on an eyeball of radius 12 mm. The eyes lead a head
// turn, then settle on the same target. The bounds keep the iris under the lids.
export function fixate(out: T.Vector2, time: number, offset: number, lead = 0, elevation = 0) {
  const scan = Math.tanh(7 * Math.sin(time * 1.74 + offset * 4));
  const drift = .00024 * Math.sin(time * 2.35 + offset);
  out.set(.0044 * Math.tanh(lead * 2.6) + .00068 * scan * Math.cos(offset + time * .61),
    .00255 * Math.tanh(elevation * 2.3) + drift);
  return out;
}

export const eyeSurface = `
          // Project the iris on the curved eye. The eyelid's shadow stays
          // with the socket even as the iris turns to follow play.
          vec2 local=vec2(b.x-sign(b.x)*.0302,b.y-.6834);
          vec2 e=local-gaze;
          e+=gaze*clamp(dot(local,local)*2500.,0.,.34);
          float r=length(e), a=atan(e.y,e.x+.000001);
          float lid=1.-.55*smoothstep(-.0008,.005,local.y);
          float corner=smoothstep(.0058,.014,abs(local.x));
          vec3 sclera=vec3(.38,.348,.327)*lid*(1.-vec3(.39,.54,.56)*corner);
          float fib=.54*sin(41.*a+990.*r)+.32*sin(79.*a-1420.*r)+.14*sin(128.*a);
          float detail=1.-smoothstep(.00022,.00125,texel);
          float corona=1.-smoothstep(.0001,.0015,abs(r-.0032));
          vec3 iris=eyeColour*(1.08+.33*detail*fib+.16*noise)*lid;
          iris=mix(iris,vec3(.23,.113,.044),.27*corona);
          iris*=1.-.78*smoothstep(.0046,.00595,r);
          float aa=clamp(texel*.36,.0001,.00135);
          float pupil=smoothstep(.00248-aa,.00248+aa,r);
          float disk=1.-smoothstep(.00614-aa,.00614+aa,r);
          col=mix(sclera,mix(vec3(.003,.0025,.002),iris,pupil),disk);
          // View-dependent corneal reflections, with a broad upper sky
          // reflection and two small soft highlights under stadium lights.
          vec3 v=normalize(vViewPosition);
          vec3 n=normalize(vNormal);
          vec3 reflected=reflect(-v,n);
          float sky=smoothstep(.12,.67,reflected.y);
          vec2 at=reflected.xy;
          float footprint=clamp(texel*63.,.008,.13);
          float key=1.-smoothstep(.079-footprint,.090+footprint,length(at-vec2(-.26,.32)));
          float fill=1.-smoothstep(.037-footprint,.044+footprint,length(at-vec2(.35,.21)));
          vec2 light=e+vec2(-.00152,-.00114)+.00088*reflected.xy;
          float lamp=1.-smoothstep(.00056-aa,.00074+aa,length(light));
          float rim=1.-smoothstep(.00026-aa,.00039+aa,length(light+vec2(.0021,-.00023)));
          float reflectance=(.044*sky+(.48*key+.24*fill)*min(1.,.061/footprint))*smoothstep(.04,.46,reflected.z);
          glint=(reflectance+(.42*lamp+.12*rim)*min(1.,.00062/aa))*(1.-smoothstep(.002,.005,texel));
`;
