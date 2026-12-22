import type { Pulse } from "./atmosphere";
import * as T from "three";
import type { Budget } from "./quality";

export type Seats = { matrices: T.Matrix4[]; data: number[] };
export const seats = (): Seats => ({ matrices: [], data: [] });

export function spectatorGeometry() {
  const position: number[] = [],
    parts: number[] = [],
    indices: number[] = [];
  // Local origin at cushion height. A single indexed mesh carries the
  // seated legs, coat, head, hair, sleeves and hands. +/- marks arm side.
  function body(part: number, x: number, z: number, sides: number, rings: number[][]) {
    let base = position.length / 3;
    for (let row = 0; row < rings.length; row++) {
      const [y, rx, rz, forward = 0] = rings[row];
      for (let j = 0; j < sides; j++) {
        const a = ((j + 0.5) * Math.PI * 2) / sides;
        position.push(x + rx * Math.sin(a), y, z + forward + rz * Math.cos(a));
        parts.push(part);
        const b = base + j,
          c = base + ((j + 1) % sides);
        if (row) indices.push(b - sides, c - sides, b, b, c - sides, c);
        if (row === rings.length - 1 && j > 0 && j < sides - 1) indices.push(base, b, c);
      }
      base += sides;
    }
  }
  body(0, 0, 0, 7, [
    [0, 0.25, 0.13],
    [0.46, 0.34, 0.165, 0.03],
    [0.57, 0.26, 0.125, 0.04],
    [0.61, 0.14, 0.09, 0.045],
  ]);
  body(1, 0, 0.05, 10, [
    [0.57, 0.09, 0.08],
    [0.614, 0.107, 0.097, 0.013],
    [0.67, 0.15, 0.119],
    [0.71, 0.163, 0.121],
    [0.8, 0.16, 0.116],
    [0.86, 0.09, 0.055],
  ]);
  body(2, 0, 0.028, 10, [
    [0.74, 0.168, 0.12],
    [0.835, 0.17, 0.117],
    [0.885, 0.084, 0.068],
  ]);
  for (const side of [-1, 1]) {
    body(3, side * 0.151, 0.22, 4, [
      [-0.36, 0.114, 0.094, 0.04],
      [0.02, 0.15, 0.14, 0.03],
      [0.115, 0.146, 0.25, -0.08],
    ]);
    body(side * 4, side * 0.326, 0.063, 5, [
      [0.075, 0.07, 0.061, 0.176],
      [0.3, 0.11, 0.087, 0.025],
      [0.53, 0.11, 0.085],
      [0.565, 0.07, 0.072],
    ]);
    body(side * 5, side * 0.326, 0.26, 4, [
      [0.01, 0.071, 0.049],
      [0.115, 0.081, 0.052],
    ]);
  }
  const geo = new T.BufferGeometry();
  geo.setAttribute("position", new T.Float32BufferAttribute(position, 3));
  geo.setAttribute("part", new T.Int8BufferAttribute(parts, 1));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

// Both geometry tiers share timing, reaction seeds and exit thresholds.
const sectionMotion = `
 uniform vec2 departures;
 vec3 response(float team,float seed){
   float section=dot(instanceMatrix[3].xz,vec2(.13,.07));
   float chant=smoothstep(.66,1.,sin(clock*.37-section+team*3.14));
   float wave=sin(clock*5.3-section*.2+seed*.65);
   float support=1.-step(.5,abs(cheer-team));
   float intensity=energy*smoothstep(seed*.24,seed*.24+.35,energy);
   float lift=chant*(.16+.13*wave)+intensity*support;
   float slump=intensity*(1.-support);
   float gone=step(fract(seed*83.23)+.0001,mix(departures.x,departures.y,team));
   return vec3(min(1.,lift),slump,gone);
 }
`;
type Chants = {
  departures: { value: T.Vector2 };
  clock: { value: number };
  cheer: { value: number };
  energy: { value: number };
  home: { value: T.Color };
  away: { value: T.Color };
  /** Seconds since the last goal still on show, and the scoring side. */
  goal: { value: T.Vector2 };
};
function supporters(chant: Chants) {
  const mat = new T.MeshLambertMaterial();
  mat.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, chant);
    s.vertexShader =
      `attribute float part;
      uniform float clock,cheer,energy;
      varying vec4 supporterFace;
      uniform vec3 home,away;
      ${sectionMotion}
      ` +
      s.vertexShader
        .replace(
          "#include <beginnormal_vertex>",
          `
      #include <beginnormal_vertex>
      float seed=instanceColor.g,phase=seed*79.;
      float wave=sin(clock*1.74+phase);
      vec3 mood=response(instanceColor.r,seed);
      float goal=mood.x;
      float stand=smoothstep(.92,1.,seed+.10*wave+goal*.98);
      float lift=stand*(.21+.085*abs(sin(clock*5.+phase)));
      float side=sign(part);
      float angle=side*(.09+goal*(2.14+seed*.64+.24*sin(clock*6.+side+phase))+.18*stand);
      mat2 swing=mat2(cos(angle),sin(angle),-sin(angle),cos(angle));
      if(abs(part)>3.5)objectNormal.xy=swing*objectNormal.xy;
    `,
        )
        .replace(
          "#include <begin_vertex>",
          `
      #include <begin_vertex>
      if(abs(part)>3.5){
        vec2 pivot=vec2(side*.324,.506);
        transformed.xy=pivot+swing*(position.xy-pivot);
      }
      if(part==3.){transformed.z-=.13*stand;transformed.y+=lift*smoothstep(-.36,.02,position.y);}
      else{
        transformed.x+=.043*wave*position.y;
        transformed.y+=lift+.014*wave;
        transformed.z+=.039*sin(phase+clock*.91)*position.y;
      }
      transformed.y-=mood.y*.09*smoothstep(0.,.7,position.y)+mood.z*100.;
      transformed.z+=mood.y*.075*position.y;
      vec3 skin=mix(vec3(.113,.045,.022),vec3(.79,.47,.31),fract(seed*47.));
      vec3 kit=mix(home,away,instanceColor.r);
      vec3 coat=mix(vec3(.012,.022,.035),kit,step(.55,fract(seed*29.)));
      if(fract(seed*31.)>.86)coat=vec3(.57,.59,.60);
      supporterFace=vec4(position,part==1.?1.:0.);
      vec3 colour=coat;
      if(part==0.&&position.y>.51&&fract(seed*7.5)>.6)colour=mix(kit,vec3(.79),.18);
      if(part==1.||abs(part)==5.)colour=skin;
      if(part==2.)colour=mix(vec3(.014,.009,.008),vec3(.31,.189,.06),pow(fract(seed*11.),4.));
      if(part==3.)colour=vec3(.026,.043,.077);
      vColor.xyz=colour*(.54+.53*instanceColor.b);
    `,
        );
    s.fragmentShader =
      "varying vec4 supporterFace;\n" +
      s.fragmentShader.replace(
        "#include <color_fragment>",
        `
      #include <color_fragment>
      if(supporterFace.w>.5&&supporterFace.z>.115){
        vec2 face=supporterFace.xy;
        face.x=abs(face.x);
        vec2 eyes=(face-vec2(.057,.705))/vec2(.032,.013);
        vec2 lips=(face-vec2(.0,.652))/vec2(.046,.009);
        float shade=smoothstep(.35,1.4,min(dot(eyes,eyes),dot(lips,lips)));
        diffuseColor.rgb*=.29+.71*shade;
        diffuseColor.rgb+=vec3(.033)*(1.-smoothstep(.01,.03,abs(face.x)));
      }`,
      );
  };
  return mat;
}

// Front-row fans from the MakeHuman sheet: column = fan, row = pose
// (watch, clap, chant, cheer, despair). Each card picks its pose from the
// same section mood as the far cards, so the rows react together but not in
// lock step. Magenta clothes become the fan's club colour.
function frontRow(chant: Chants, sheet: T.Texture) {
  const mat = new T.MeshBasicMaterial({ map: sheet, alphaTest: 0.44, side: T.DoubleSide });
  mat.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, chant);
    s.vertexShader =
      "attribute vec4 seat; uniform float clock, cheer, energy; uniform vec2 goal; varying vec3 fan;\n" +
      sectionMotion +
      s.vertexShader
        .replace(
          "#include <uv_vertex>",
          `#include <uv_vertex>
      float phase=seat.z*79.;
      float wave=sin(clock*1.74+phase);
      vec3 mood=response(seat.y,seat.z);
      float habit=fract(seat.z*13.7);
      float beat=sin(clock*(2.2+seat.z*.8)+phase);
      float pose=habit>.82&&sin(clock*.23+phase)>.6?1.:0.;
      if(mood.x>.12+.18*habit)pose=beat>0.?1.:2.;
      if(mood.x>.55+.3*habit)pose=3.;
      if(mood.y>.3+.3*habit)pose=4.;
      // A goal: the scorers' fans are up for several seconds, then sing;
      // most of the other end hold their heads, then sit back down.
      float since=goal.x-.25-.6*habit;
      if(since>0.){
        if(abs(goal.y-seat.y)<.5){
          if(since<5.+6.*habit)pose=3.;
          else if(since<16.+6.*habit)pose=beat>0.?1.:2.;
        }else if(since<3.+4.*habit&&habit>.25)pose=4.;
      }
      float standing=step(2.5,pose);
      vec2 cell=vec2(mod(seat.x,12.),4.-pose);
      vec2 localUV=vec2(mix(uv.x,1.-uv.x,step(.5,fract(seat.z*11.))),uv.y);
      vMapUv=(cell+localUV*vec2(.99,.995)+vec2(.005,.0025))/vec2(12.,5.);
      fan=vec3(seat.y,seat.w,uv.y);`,
        )
        .replace(
          "#include <begin_vertex>",
          `#include <begin_vertex>
      // The photo cards behind draw people a little larger than life; match them.
      transformed.xy*=1.14;
      transformed.y+=.017*sin(clock*1.14+phase)*uv.y;
      transformed.x+=.044*sin(clock*.74+phase)*uv.y;
      transformed.x+=.02*wave*(1.-standing);
      transformed.y+=.012*wave-100.*mood.z+standing*(.26+step(3.5,pose)*-.03+(1.-step(3.5,pose))*.07*abs(sin(clock*6.+phase)));`,
        );
    s.fragmentShader =
      "varying vec3 fan; uniform vec3 home,away;\n" +
      s.fragmentShader.replace(
        "#include <map_fragment>",
        `
      #include <map_fragment>
      vec3 fabric=diffuseColor.rgb;
      float peak=max(fabric.r,fabric.b);
      float club=smoothstep(.012,.05,min(fabric.r,fabric.b)-2.*fabric.g)*(1.-smoothstep(.18,.4,abs(fabric.r-fabric.b)/max(peak,.01)));
      vec3 colour=mix(home,away,fan.x);
      diffuseColor.rgb=mix(fabric,mix(colour,vec3(.065,.078,.105),.14)*(peak*1.55+.01),club);
      diffuseColor.rgb*=vec3(.96,.98,1.04)*fan.y*(.36+.64*smoothstep(.04,.49,fan.z));
      diffuseColor.a*=smoothstep(.0,.1,fan.z);`,
      );
  };
  return mat;
}

export function hybridCrowd(
  scene: T.Scene,
  far: Seats,
  sections: Seats[],
  map: T.Texture,
  home: string,
  away: string,
  budget: Budget,
  sheet?: T.Texture,
) {
  const chant: Chants = {
    departures: { value: new T.Vector2() },
    clock: { value: 0 },
    cheer: { value: -1 },
    energy: { value: 0 },
    home: { value: new T.Color(home) },
    away: { value: new T.Color(away) },
    goal: { value: new T.Vector2(1e4, -1) },
  };
  const cards = new T.MeshBasicMaterial({ map, alphaTest: 0.44, side: T.DoubleSide });
  cards.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, chant);
    s.vertexShader =
      "attribute vec4 seat; uniform float clock, cheer, energy; varying vec3 fan;\n" +
      sectionMotion +
      s.vertexShader
        .replace(
          "#include <uv_vertex>",
          `#include <uv_vertex>
      float phase=seat.z*79.;
      float wave=sin(clock*1.74+phase);
      vec3 mood=response(seat.y,seat.z);
      float goal=mood.x;
      float stand = smoothstep(.92,1.,seat.z + .10*wave + goal*.98);
      vec2 cell=vec2(mod(seat.x,8.),2.-floor(seat.x/8.));
      vec2 localUV=vec2(mix(uv.x,1.-uv.x,step(.5,fract(seat.z*11.))),uv.y);
      vMapUv=(cell+localUV*vec2(.942,.96)+vec2(.029,.02))/vec2(8.,3.);
      fan=vec3(seat.y,seat.w,uv.y);`,
        )
        .replace(
          "#include <begin_vertex>",
          `#include <begin_vertex>
      transformed.x+=.032*wave;
      transformed.y+=.017*wave-.08*mood.y-100.*mood.z+stand*(.12+.11*abs(sin(clock*5.+phase)));`,
        );
    s.fragmentShader =
      "varying vec3 fan; uniform vec3 home,away;\n" +
      s.fragmentShader.replace(
        "#include <map_fragment>",
        `
      #include <map_fragment>
      vec3 fabric=diffuseColor.rgb;
      float red=smoothstep(.02,.1,fabric.r-2.25*fabric.g)*smoothstep(.01,.06,fabric.r-fabric.b);
      red*=1.-smoothstep(.64,.79,fan.z);
      vec3 colour=mix(home,away,fan.x);
      diffuseColor.rgb=mix(fabric,mix(colour,vec3(.054,.067,.095),.16)*(fabric.r*1.53+.012),red);
      diffuseColor.rgb*=vec3(.92,.97,1.1)*fan.y*(.24+.76*smoothstep(.08,.72,fan.z));
      diffuseColor.a*=smoothstep(.0,.16,fan.z);`,
      );
  };
  function impostors(group: Seats) {
    const geo = new T.PlaneGeometry(1, 1).translate(0, 0.5, 0);
    geo.setAttribute("seat", new T.InstancedBufferAttribute(new Float32Array(group.data), 4));
    const mesh = new T.InstancedMesh(geo, cards, group.matrices.length);
    group.matrices.forEach((m, i) => mesh.setMatrixAt(i, m));
    mesh.computeBoundingSphere();
    mesh.boundingSphere!.radius += 0.45;
    scene.add(mesh);
    return mesh;
  }
  if (far.matrices.length) impostors(far);
  const near = sections.filter((group) => group.matrices.length);
  if (sheet && near.length) {
    const front = frontRow(chant, sheet);
    const rows = near.map((group) => {
      const mesh = impostors(group);
      mesh.material = front;
      return mesh;
    });
    const view = new T.Matrix4(),
      sight = new T.Frustum();
    return (time: number, team: number, age: number, camera: T.PerspectiveCamera, _height: number, pulse?: Pulse) => {
      chant.clock.value = time;
      chant.cheer.value = pulse?.reaction ?? team;
      chant.departures.value.set(pulse?.departures[0] ?? 0, pulse?.departures[1] ?? 0);
      chant.energy.value = pulse?.energy ?? T.MathUtils.smoothstep(age, 0, 0.45) * (1 - T.MathUtils.smoothstep(age, 3, 6));
      chant.goal.value.set(pulse?.goal ? pulse.goalAge : 1e4, pulse?.goal?.team ?? -1);
      sight.setFromProjectionMatrix(view.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
      // The count of front-row fans in view, for the metrics overlay.
      return rows.reduce((sum, mesh) => sum + (sight.intersectsSphere(mesh.boundingSphere!) ? mesh.count : 0), 0);
    };
  }
  if (!near.length && !far.matrices.length) cards.dispose();
  const geometry = near.length ? spectatorGeometry() : null;
  const material = near.length ? supporters(chant) : null;
  const colour = new T.Color();
  const zones = near.map((group) => {
    const flat = impostors(group);
    const model = new T.InstancedMesh(geometry!, material!, group.matrices.length);
    group.matrices.forEach((m, i) => {
      model.setMatrixAt(i, m);
      model.setColorAt(i, colour.fromArray(group.data, i * 4 + 1));
    });
    model.boundingSphere = flat.boundingSphere;
    model.visible = false;
    scene.add(model);
    return { flat, model, priority: 0 };
  });
  const matrix = new T.Matrix4(),
    frustum = new T.Frustum();
  return (time: number, team: number, age: number, camera: T.PerspectiveCamera, height: number, pulse?: Pulse) => {
    chant.clock.value = time;
    chant.cheer.value = pulse?.reaction ?? team;
    chant.departures.value.set(pulse?.departures[0] ?? 0, pulse?.departures[1] ?? 0);
    chant.energy.value = pulse?.energy ?? T.MathUtils.smoothstep(age, 0, 0.45) * (1 - T.MathUtils.smoothstep(age, 3, 6));
    frustum.setFromProjectionMatrix(matrix.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    const focal = 0.5 * height * camera.projectionMatrix.elements[5];
    for (const zone of zones) {
      const sphere = zone.flat.boundingSphere!;
      const pixels = focal / Math.max(1, sphere.center.distanceTo(camera.position));
      zone.priority = frustum.intersectsSphere(sphere) ? pixels * (zone.model.visible ? 1.13 : 1) : 0;
    }
    zones.sort((a, b) => b.priority - a.priority);
    let remaining: number = budget.spectators;
    for (const { model, flat, priority } of zones) {
      model.visible = priority >= [Infinity, 20, 14, 10][budget.detail] && model.count <= remaining;
      flat.visible = !model.visible;
      if (model.visible) remaining -= model.count;
    }
    return budget.spectators - remaining;
  };
}
