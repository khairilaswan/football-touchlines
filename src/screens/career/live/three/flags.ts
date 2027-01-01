import * as T from "three";
import type { Pulse } from "./atmosphere";
import type { Angle } from "./cameras";
import { stamp, type TeamBrand } from "./brand";
import { randomStream, texture } from "./surfaces";
import type { Seats } from "./supporters";

// Flags that supporters wave as the teams come out and after a goal. One
// draw holds them all, and the graphics card does the waving.

type Club = { short_name: string; kit_primary: string; kit_secondary: string };
/** How warmly the crowd greets the teams in each scene before kick-off. */
export const greeting = (angle?: Angle) =>
  angle === "procession" ? 1 : angle === "photo" || angle === "huddle" ? 0.8 : angle === "stadium_pan" ? 0.35 : 0;
/** How many fans bring a flag, by detail level. */
const FLAGS = [0, 44, 96, 140];

/** Halves, quarters, stripes and the crest: a row for each side. */
function designs(clubs: [Club, Club], brands?: [TeamBrand, TeamBrand]) {
  return texture(1024, 384, (g) => {
    clubs.forEach(({ kit_primary: main, kit_secondary: trim, short_name }, row) => {
      const cell = (i: number, paint: () => void) => {
        g.save();
        g.translate(i * 256, row * 192);
        g.fillStyle = main;
        g.fillRect(0, 0, 256, 192);
        g.fillStyle = trim;
        paint();
        g.restore();
      };
      cell(0, () => g.fillRect(0, 0, 128, 192));
      cell(1, () => {
        g.fillRect(0, 0, 128, 96);
        g.fillRect(128, 96, 128, 96);
      });
      cell(2, () => {
        for (let y = 0; y < 192; y += 64) g.fillRect(0, y, 256, 32);
      });
      cell(3, () => {
        g.fillRect(0, 0, 256, 18);
        g.fillRect(0, 174, 256, 18);
        const crest = brands?.[row].crest;
        if (crest) return stamp(g, crest, 128, 96, 130, 130, [main]);
        g.textAlign = "center";
        g.textBaseline = "middle";
        g.font = "900 84px sans-serif";
        g.fillText(short_name.toUpperCase(), 128, 100, 220);
      });
    });
  });
}

/** Hand flags to some of the fans in these seats, most of them near the tunnel. */
export function wavedFlags(
  scene: T.Scene,
  groups: Seats[],
  clubs: [Club, Club],
  brands: [TeamBrand, TeamBrand] | undefined,
  L: number,
  W: number,
  detail: number,
  night: boolean,
) {
  const wanted = FLAGS[detail];
  /** How likely a fan is to bring one. */
  const keen = (group: Seats, i: number) => {
    const [x, , z] = group.matrices[i].elements.slice(12);
    const near = z > W ? 1 + 9 * Math.exp(-(((x - L / 2) / 15) ** 2)) : 1;
    return near * (group.data[i * 4 + 1] ? 0.7 : 1);
  };
  let total = 0;
  for (const group of groups) for (let i = 0; i < group.matrices.length; i++) total += keen(group, i);
  const none = () => {};
  if (!wanted || !total) return none;
  const random = randomStream(7919),
    places: T.Matrix4[] = [],
    data: number[] = [];
  const turn = new T.Matrix4();
  for (const group of groups)
    group.matrices.forEach((m, i) => {
      if (random() > (wanted * keen(group, i)) / total) return;
      const e = m.elements;
      // Mostly small ones, and here and there one as wide as a man is tall.
      const size = random() < 0.24 ? 1.05 + 0.5 * random() : 0.5 + 0.25 * random();
      places.push(turn.clone().makeRotationY(Math.atan2(e[8], e[10])).setPosition(e[12], e[13] + 0.95, e[14]));
      data.push(random(), size, Math.floor(random() * 4), group.data[i * 4 + 1]);
    });
  if (!places.length) return none;
  const cloth = new T.PlaneGeometry(1.35, 1, 9, 4).translate(0.675, 0.9, 0),
    n = cloth.attributes.position.count;
  const position = [...cloth.attributes.position.array, -0.02, -0.45, 0, 0.02, -0.45, 0, 0.02, 1.42, 0, -0.02, 1.42, 0],
    uv = [...cloth.attributes.uv.array, -1, 0, -1, 0, -1, 0, -1, 0];
  const g = new T.BufferGeometry();
  g.setAttribute("position", new T.Float32BufferAttribute(position, 3));
  g.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
  g.setIndex([...cloth.index!.array, n, n + 1, n + 2, n, n + 2, n + 3]);
  g.setAttribute("flag", new T.InstancedBufferAttribute(new Float32Array(data), 4));
  cloth.dispose();
  const live = { clock: { value: 0 }, raised: { value: new T.Vector2() } };
  const material = new T.MeshBasicMaterial({ map: designs(clubs, brands), side: T.DoubleSide });
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, live);
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nattribute vec4 flag; uniform float clock; uniform vec2 raised; varying float fold;")
      .replace("#include <uv_vertex>", "vMapUv=vec2((flag.z+clamp(uv.x,.01,.99))/4.,(1.-flag.w+clamp(uv.y,.01,.99))/2.);")
      .replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>
        float up=mix(raised.x,raised.y,flag.w);
        float lift=smoothstep(.02+.48*flag.x,.47+.52*flag.x,up);
        float beat=clock*(2.4+1.5*flag.x-.7*flag.y)+flag.x*61.;
        float pull=cos(beat), along=transformed.x*step(0.,uv.x);
        float ripple=along*4.6-clock*(7.+2.*flag.x)+flag.x*17.;
        // The cloth streams out as the pole sweeps across and drops at each end.
        float spread=sqrt(pull*pull+.023);
        transformed.x-=along*.34*(1.-spread);
        transformed.y-=along*along*.3*(1.-spread);
        transformed.y+=.06*along*sin(ripple*.7);
        transformed.z+=.2*along*sin(ripple);
        // The cloth unfurls as the pole comes up from behind the seat.
        transformed.x*=mix(.12,1.,lift);
        transformed*=flag.y*smoothstep(0.,.35,lift);
        float tilt=-.62*sin(beat)*lift, turn=.5*sin(beat*.5+flag.x*9.);
        transformed.xy=mat2(cos(tilt),sin(tilt),-sin(tilt),cos(tilt))*transformed.xy;
        transformed.xz=mat2(cos(turn),sin(turn),-sin(turn),cos(turn))*transformed.xz;
        transformed.y-=.96*(1.-lift);
        fold=uv.x<-.5?-1.:${night ? ".7" : ".92"}+.24*cos(ripple)*min(1.,along*2.);`,
      );
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying float fold;")
      .replace("#include <map_fragment>", "#include <map_fragment>\ndiffuseColor.rgb=fold<0.?vec3(.35,.36,.38):diffuseColor.rgb*fold;");
  };
  const mesh = new T.InstancedMesh(g, material, places.length);
  places.forEach((m, i) => mesh.setMatrixAt(i, m));
  mesh.visible = false;
  // The fans stand all round the pitch, so there is nothing to gain from a test against the view.
  mesh.frustumCulled = false;
  scene.add(mesh);
  return (time: number, welcome: number, pulse: Pulse) => {
    // After a goal the scorers' end waves for as long as the party lasts.
    const up = live.raised.value.set(welcome, welcome);
    const ease = T.MathUtils.smoothstep;
    for (const { type, team, age, release } of pulse.crowd) {
      if (type !== "goal") continue;
      const goal = pulse.matchday.goal;
      if (!goal || goal.kind === "consolation") continue;
      const party = ease(age, 0.3, 1.55 - 0.58 * goal.surge) *
        (1 - ease(age, goal.peak, goal.duration)) * release * goal.participation;
      up.setComponent(team, Math.max(up.getComponent(team), party));
    }
    mesh.visible = Math.max(up.x, up.y) > 0.02;
    live.clock.value = time;
  };
}
