import * as T from "three";
import type { Heaven } from "./daylight";

/** How the picture changes with the height of the sun, for matches under lamps. */
export function eveningOf(altitude: number) {
  const { smoothstep } = T.MathUtils;
  return {
    /** Light of the air: 1 by day, 0 at night. */
    air: smoothstep(altitude, -8, 10),
    /** The sun itself, which the stands hide well before it sets. */
    sun: smoothstep(altitude, -0.5, 12),
    /** Red in the light of a low sun. */
    amber: 1 - smoothstep(altitude, 2, 15),
  };
}

/** The sky and the town behind a match under lamps: dusk, stars, the moon,
 * clouds and street lights. It is one sheet at the far end of the depth range,
 * drawn last, so what the stands cover costs nothing. */
export function eveningSky(cloudy: boolean, detail: number) {
  const uniforms = {
    sun: { value: new T.Vector3(0, -1, 0) },
    moon: { value: new T.Vector3(0, -1, 0) },
    // Air, sunset, stars and cloud cover.
    mood: { value: new T.Vector4(0, 0, 1, cloudy ? 1 : 0) },
    // How much of the last light is left overhead, and minutes for the clouds.
    dusk: { value: 0 },
    drift: { value: 0 },
  };
  const dome = new T.Mesh(
    new T.PlaneGeometry(2, 2),
    new T.ShaderMaterial({
      uniforms,
      defines: { OCTAVES: [2, 3, 5, 6][detail] },
      depthWrite: false,
      vertexShader: `
      varying vec3 vWay;
      void main(){
        vWay=(inverse(projectionMatrix)*vec4(position.xy,1.,1.)).xyz*mat3(viewMatrix);
        gl_Position=vec4(position.xy,1.,1.);
      }`,
      fragmentShader: `
      uniform vec3 sun,moon;
      uniform vec4 mood;
      uniform float drift,dusk;
      varying vec3 vWay;
      float hash(vec2 p){
        vec3 q=fract(p.xyx*.1031);
        q+=dot(q,q.yzx+33.33);
        return fract((q.x+q.y)*q.z);
      }
      float noise(vec2 p){
        vec2 i=floor(p),f=fract(p);
        f*=f*(3.-2.*f);
        return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);
      }
      void main(){
        vec3 way=normalize(vWay);
        float air=mood.x,sunset=mood.y,cover=mood.w,up=max(way.y,0.);
        vec2 flat_=way.xz/max(length(way.xz),1e-4);
        float toward=.5+.5*dot(flat_,sun.xz/max(length(sun.xz),1e-4));
        // From the horizon up: blue air, thinner overhead.
        vec3 low=mix(vec3(.018,.028,.066),mix(vec3(.62,.76,.95),vec3(.70,.76,.84),cover),air);
        vec3 high=mix(vec3(.0025,.0052,.018),mix(vec3(.055,.21,.56),vec3(.30,.36,.44),cover),air*air);
        // Overhead, the last blue outlives the red by the horizon.
        high+=vec3(.006,.021,.085)*dusk*(1.-air);
        vec3 light=mix(low,high,pow(up,.45));
        // The belt of a sunset, widest over the sun, with pink above it.
        float open=1.-.86*cover,belt=sunset*open*(.12+.88*toward*toward*toward);
        light=mix(light,vec3(1.,.40,.13)*(.3+.7*air),.9*belt*exp(-up*(16.-8.*toward-4.*air)));
        light+=vec3(.26,.10,.13)*belt*exp(-pow((up-.2)/.13,2.))*(.12+.88*air);
        // A town never gets fully dark. Its haze hides the lowest stars.
        float town=(1.-air)*(.65+.35*noise(flat_*2.3+7.));
        vec3 lamps=vec3(1.,.60,.31);
        light+=lamps*town*(.034+.05*cover)*exp(-up*6.);
        float pixel=length(fwidth(way));
        if(way.y>0.){
          #if OCTAVES > 2
          // One star in some cells of a fine grid, never smaller than a pixel.
          vec3 grid=way*70.,cell=floor(grid);
          vec2 seed=cell.xy+cell.z*vec2(37.,59.);
          float chance=hash(seed);
          if(chance>.9 && mood.z>0.){
            vec3 at=normalize(cell+.3+.4*vec3(hash(seed+3.1),hash(seed+5.7),hash(seed+9.2)));
            float size=max(pixel*.6,.0008),bright=pow(hash(seed+1.3),6.);
            float star=smoothstep(size,.25*size,length(way-at))*(.035+.9*bright)*min(1.,.0011/size);
            light+=mix(vec3(1.,.82,.62),vec3(.70,.83,1.),hash(seed+7.9))*star*mood.z*(1.-cover)*smoothstep(.05,.4,up);
          }
          #endif
          float off=length(way-moon);
          float full=.5-.5*dot(moon,sun),shine=(1.-cover)*step(0.,moon.y)*full*(1.-.8*air);
          light+=vec3(.55,.62,.75)*shine*(.085*exp(-off*17.)+.012*exp(-off*3.5));
          const float disc=.0088;
          if(off<disc*1.2){
            // A ball, lit from where the sun really is, so that its phase fits the date.
            vec3 across=(way-moon)/disc;
            float rim=dot(across,across);
            vec3 normal=across-moon*sqrt(max(0.,1.-rim));
            float lit=smoothstep(-.08,.16,dot(normal,sun));
            float seas=.72+.28*smoothstep(.32,.62,noise(across.xy*1.7+vec2(3.,8.)+across.z));
            vec3 ball=vec3(1.45,1.36,1.2)*seas*(.012+lit)*(1.-.45*air)+light*air;
            light=mix(light,ball,smoothstep(1.+2.*pixel/disc,1.-2.*pixel/disc,rim)*(1.-cover)*smoothstep(-.01,.03,moon.y));
          }
          // Cloud: a few thin banks on a clear evening, a closed deck in rain.
          vec2 p=way.xz/(.2+way.y)*vec2(2.4,3.5)+vec2(23.7+drift,19.2),shift=vec2(0.);
          float field=0.,share=.5;
          for(int i=0;i<OCTAVES;i++){
            field+=(noise(p+shift)-.5)*share;
            p*=2.07;
            shift+=11.3;
            share*=.55;
          }
          float thick=smoothstep(mix(.07,-.34,cover),mix(.34,.12,cover),field);
          vec3 cloud=mix(vec3(.013,.018,.036),vec3(.72,.78,.86)*(1.-.3*cover),air);
          cloud+=lamps*town*mix(.035,.11,cover)*exp(-up*2.4);
          cloud+=vec3(1.,.42,.20)*belt*exp(-up*2.6)*(.12+.6*air);
          cloud+=vec3(.55,.62,.75)*shine*.10*exp(-off*5.);
          cloud*=1.-.55*field*(.4+cover);
          light=mix(light,cloud,thick*mix(.62,.94,cover)*smoothstep(0.,.07,way.y));
        }else{
          // The ground of the town, with lamps along its streets.
          float far=max(cameraPosition.y,2.)/max(-way.y,.002);
          vec2 at=cameraPosition.xz+way.xz*far;
          float haze=exp(-far/780.);
          vec3 ground=mix(vec3(.007,.010,.015),vec3(.10,.13,.085),air);
          float lived=smoothstep(.36,.6,noise(at/170.+4.));
          vec2 plot=vec2(27.,58.),street=at/plot,block=floor(street);
          vec2 off=(fract(street)-.5)*plot-(vec2(hash(block+.7),hash(block+4.9))-.5)*vec2(10.,30.);
          float foot=far*pixel*.5,size=max(.5,foot),d=length(off),on=step(.24,hash(block+8.8));
          // A lamp, the pool of light under it, and beyond the last single lamp only their sum.
          float point=smoothstep(size*1.5,size*.4,d)*min(1.,1.1/size)*1.6+.05*exp(-d*d/60.);
          vec3 kind=mix(lamps,vec3(.8,.9,1.),step(.78,hash(block+2.2)));
          ground+=kind*lived*(1.-air)*mix(point*on,.011,smoothstep(3.,12.,foot));
          light=mix(light,ground,haze);
        }
        // Hide the steps between eight-bit shades in a dark sky.
        light+=(hash(gl_FragCoord.xy)-.5)*.0011*(1.-air);
        gl_FragColor=vec4(max(light,0.),1.);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }`,
    }),
  );
  dome.frustumCulled = false;
  dome.renderOrder = 2;
  dome.name = "evening sky";
  return Object.assign(dome, {
    /** `clock` in minutes moves the clouds, so that a seek finds the same sky again. */
    show(clock: number, above?: Heaven) {
      const { smoothstep } = T.MathUtils;
      const altitude = above?.altitude ?? -40;
      uniforms.sun.value.set(...(above?.sun ?? [0, -1, 0]));
      uniforms.moon.value.set(...(above?.moon ?? [0, -1, 0]));
      uniforms.mood.value.x = eveningOf(altitude).air;
      uniforms.mood.value.y = smoothstep(altitude, -11, -1) * (1 - smoothstep(altitude, 3, 14));
      uniforms.mood.value.z = 1 - smoothstep(altitude, -13, -6);
      uniforms.dusk.value = smoothstep(altitude, -13, -3);
      uniforms.drift.value = clock * 0.011;
    },
  });
}
