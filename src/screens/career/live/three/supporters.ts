import type { Pulse } from "./atmosphere";
import * as T from "three";
import type { Sunlight } from "./lighting";
import type { Budget } from "./quality";
import { fanAct, LOOKS, sectionMotion } from "./crowdPoses";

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

type Chants = {
  departures: { value: T.Vector2 };
  clock: { value: number };
  cheer: { value: number };
  energy: { value: number };
  home: { value: T.Color };
  away: { value: T.Color };
  /** Seconds since the last goal still on show, and the scoring side. */
  goal: { value: T.Vector2 };
  /** How warmly both ends greet the teams as they come out, 0 to 1. */
  welcome: { value: number };
} & Sunlight;
// Sun on a flat picture of a person. The shadow map tells whether the sun gets to
// their seat, and the picture is lit as if it went round: bright on the side
// towards the sun, dark on the other.
const sunVertex = /* glsl */ `
#include <packing>
  uniform sampler2D sunMap; uniform mat4 sunMatrix; uniform vec4 sunWay;
  varying vec4 sunny;
  void sunSeat(mat4 seated){
    sunny=vec4(0.);
    if(sunWay.w<=0.)return;
    vec3 at=(sunMatrix*(seated*vec4(0.,.62,.1,1.))).xyz;
    float lit=1.;
    if(max(abs(at.x-.5),abs(at.y-.5))<.498){
      lit=0.;
      for(int i=0;i<4;i++)lit+=.25*step(at.z-.0022,unpackRGBAToDepth(textureLod(sunMap,at.xy+(vec2(float(i-2*(i/2)),float(i/2))-.5)*.0009,0.)));
    }
    vec3 ahead=normalize((seated*vec4(0.,0.,1.,0.)).xyz),right=normalize((seated*vec4(1.,0.,0.,0.)).xyz);
    sunny=vec4(dot(ahead,sunWay.xyz),dot(right,sunWay.xyz),sunWay.y,1.+lit);
  }`;
const sunFragment = /* glsl */ `
  varying vec4 sunny;
  // The sheets were cut out against magenta, which still tints the edges.
  vec3 clean(vec3 c){float spill=max(0.,min(c.r,c.b)-c.g*1.04);return c-vec3(spill,0.,spill);}
  // No two people wear quite the same: their own clothes, hair and complexion differ a little.
  vec3 own(vec3 c,float seed,float high){
    float most=max(c.r,max(c.g,c.b)),grey=1.-smoothstep(.18,.5,(most-min(c.r,min(c.g,c.b)))/(most+.003));
    float a=fract(seed*61.7),b=fract(seed*173.3);
    vec3 dye=a<.3?vec3(.62,.80,1.30):a<.45?vec3(1.25,.86,.70):a<.58?vec3(.80,1.04,.78):a<.68?vec3(1.32,.70,.72):vec3(1.);
    c*=mix(vec3(1.),dye*mix(.65,1.9,b*b),grey*(1.-smoothstep(.60,.70,high)));
    return c*mix(vec3(1.),mix(vec3(.72,.66,.60),vec3(1.1,1.06,1.02),b),smoothstep(.62,.70,high));
  }
  vec3 sunOn(vec2 across){
    if(sunny.w<.5)return vec3(1.);
    float turn=clamp((across.x-.5)*2.7,-1.3,1.3);
    float facing=max(0.,.86*(sunny.x*cos(turn)+sunny.y*sin(turn))+.5*sunny.z*smoothstep(.1,.9,across.y));
    return mix(vec3(.80,.86,.98),vec3(.86,.88,.94)+vec3(2.7,2.45,2.05)*facing,sunny.w-1.);
  }`;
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
// (watch, clap, chant, cheer, despair). Magenta clothes become the fan's club
// colour.
function frontRow(chant: Chants, sheet: T.Texture) {
  const mat = new T.MeshBasicMaterial({ map: sheet, alphaTest: 0.44, side: T.DoubleSide });
  mat.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, chant);
    s.vertexShader =
      "attribute vec4 seat; uniform float clock, cheer, energy; uniform vec2 goal; varying vec3 fan; varying float across, person;\n" +
      sunVertex +
      sectionMotion +
      fanAct +
      s.vertexShader
        .replace(
          "#include <uv_vertex>",
          `#include <uv_vertex>
      float phase=seat.z*79.;
      float wave=sin(clock*1.74+phase);
      vec3 mood=response(seat.y,seat.z);
      float pose=act(seat.y,seat.z,mood).x;
      float standing=step(2.5,pose);
      vec2 cell=vec2(mod(seat.x,12.),4.-pose);
      vec2 localUV=vec2(mix(uv.x,1.-uv.x,step(.5,fract(seat.z*11.))),uv.y);
      vMapUv=(cell+localUV*vec2(.99,.995)+vec2(.005,.0025))/vec2(12.,5.);
      fan=vec3(seat.y,seat.w,uv.y);
      across=uv.x;
      person=seat.z;
      sunSeat(modelMatrix*instanceMatrix);`,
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
      "varying vec3 fan; varying float across, person; uniform vec3 home,away;\n" +
      sunFragment +
      s.fragmentShader.replace(
        "#include <map_fragment>",
        `
      #include <map_fragment>
      vec3 fabric=diffuseColor.rgb;
      float peak=max(fabric.r,fabric.b);
      float club=smoothstep(.004,.04,min(fabric.r,fabric.b)-1.3*fabric.g)*(1.-smoothstep(.18,.4,abs(fabric.r-fabric.b)/max(peak,.01)));
      vec3 colour=mix(home,away,fan.x);
      diffuseColor.rgb=mix(own(clean(fabric),person,fan.z),mix(colour,vec3(.065,.078,.105),.14)*(peak*1.55+.01),club);
      diffuseColor.rgb*=vec3(.96,.98,1.04)*fan.y*(.36+.64*smoothstep(.04,.49,fan.z))*sunOn(vec2(across,fan.z));
      diffuseColor.a*=smoothstep(.0,.1,fan.z);`,
      );
  };
  return mat;
}

// Everybody behind, from the photo sheet: 8 by 3 people. The seat carries who
// sits there, their team, a seed and their light, `looks` the pictures of
// their poses (see crowdPoses.ts).
function farRows(chant: Chants, map: T.Texture) {
  const mat = new T.MeshBasicMaterial({ map, alphaTest: 0.44, side: T.DoubleSide });
  mat.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, chant);
    s.vertexShader =
      `attribute vec4 seat, looks;
      uniform float clock, cheer, energy;
      uniform vec2 goal;
      uniform vec3 home, away;
      varying vec4 fan;
      varying vec3 cloth, hands;
      varying float across, person;
      ` +
      sunVertex +
      sectionMotion +
      fanAct +
      s.vertexShader
        .replace(
          "#include <uv_vertex>",
          `#include <uv_vertex>
      float phase=seat.z*79.;
      float wave=sin(clock*1.74+phase);
      vec3 mood=response(seat.y,seat.z);
      vec2 now=act(seat.y,seat.z,mood);
      float look=now.x<.5?looks.x:now.x<2.5?looks.y:now.x<3.5?looks.z:looks.w;
      float dye=floor(look/32.),who=look-32.*dye;
      vec2 cell=vec2(mod(who,8.),2.-floor(who/8.));
      vec2 localUV=vec2(mix(uv.x,1.-uv.x,step(.5,fract(seat.z*11.))),uv.y);
      vMapUv=(cell+localUV*vec2(.942,.96)+vec2(.029,.02))/vec2(8.,3.);
      cloth=dye<1.5?mix(home,away,seat.y):dye<2.5?vec3(.022,.03,.05):vec3(.62,.6,.55);
      // Three people celebrate in dark plain tops, which only a dye recolours.
      float plain=dye<.5?0.:who==1.?58.:who==15.?21.:who==18.?33.:0.;
      fan=vec4(localUV,seat.w,plain);
      across=uv.x;
      person=seat.z;
      sunSeat(modelMatrix*instanceMatrix);
      float clapping=step(.5,now.x)*step(now.x,1.5);
      hands=vec3(.61,.45,clapping*.2*sin(clock*12.+seat.z*9.));`,
        )
        .replace(
          "#include <begin_vertex>",
          `#include <begin_vertex>
      float singing=step(1.5,now.x)*step(now.x,2.5),joy=step(2.5,now.x)*step(now.x,3.5);
      transformed.x+=.032*wave+.05*singing*sin(clock*2.6+seat.z*2.)*uv.y;
      transformed.y+=.017*wave-.08*max(mood.y,step(3.5,now.x))-100.*mood.z+now.y*(.12+.03*singing)+joy*.13*abs(sin(clock*5.+phase));`,
        );
    s.fragmentShader =
      "varying vec4 fan; varying vec3 cloth,hands; varying float across, person;\n" +
      sunFragment +
      s.fragmentShader.replace(
        "#include <map_fragment>",
        `
      // Clapping hands part and meet.
      vec2 reach=(fan.xy-hands.xy)/vec2(.2,.14);
      float near=max(0.,1.-dot(reach,reach));
      vec2 at=vMapUv+vec2(hands.z*near*(fan.x-hands.x)/8.,0.);
      diffuseColor*=texture2DGradEXT(map,at,dFdx(vMapUv),dFdy(vMapUv));
      vec3 fabric=diffuseColor.rgb;
      float red=smoothstep(.02,.1,fabric.r-2.25*fabric.g)*smoothstep(.01,.06,fabric.r-fabric.b);
      red*=1.-smoothstep(.64,.79,fan.y);
      vec3 worn=mix(cloth,vec3(.054,.067,.095),.16);
      diffuseColor.rgb=mix(own(fabric,person,fan.y),worn*(fabric.r*1.53+.012),red);
      if(fan.w>0.){
        float most=max(fabric.r,max(fabric.g,fabric.b)),least=min(fabric.r,min(fabric.g,fabric.b));
        vec2 head=(fan.xy-vec2(.575,.76))/vec2(.24,.17);
        float top=1.-smoothstep(.35,.5,(most-least)/(most+.004));
        top*=(1.-smoothstep(.07,.13,most))*smoothstep(.9,1.1,dot(head,head))*smoothstep(.06,.09,fan.y);
        diffuseColor.rgb=mix(diffuseColor.rgb,worn*min(1.5,.75*fan.w*most),top);
      }
      diffuseColor.rgb*=vec3(.92,.97,1.1)*fan.z*(.24+.76*smoothstep(.08,.72,fan.y))*sunOn(vec2(across,fan.y));
      diffuseColor.a*=smoothstep(.0,.16,fan.y);`,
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
    welcome: { value: 0 },
    ...((scene.userData.sunlight as Sunlight | undefined) ?? { sunMap: { value: null }, sunMatrix: { value: new T.Matrix4() }, sunWay: { value: new T.Vector4() } }),
  };
  function feel(time: number, team: number, age: number, pulse?: Pulse, welcome = 0) {
    chant.welcome.value = welcome;
    chant.clock.value = time;
    chant.cheer.value = pulse?.reaction ?? team;
    chant.departures.value.set(pulse?.departures[0] ?? 0, pulse?.departures[1] ?? 0);
    chant.energy.value = pulse?.energy ?? T.MathUtils.smoothstep(age, 0, 0.45) * (1 - T.MathUtils.smoothstep(age, 3, 6));
    chant.goal.value.set(pulse?.goal ? pulse.goalAge : 1e4, pulse?.goal?.team ?? -1);
  }
  const cards = farRows(chant, map);
  function impostors(group: Seats) {
    const geo = new T.PlaneGeometry(1, 1).translate(0, 0.5, 0);
    geo.setAttribute("seat", new T.InstancedBufferAttribute(new Float32Array(group.data), 4));
    const looks = group.matrices.flatMap((_, i) => LOOKS[group.data[i * 4] % LOOKS.length]);
    geo.setAttribute("looks", new T.InstancedBufferAttribute(new Uint8Array(looks), 4));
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
    return (time: number, team: number, age: number, camera: T.PerspectiveCamera, _height: number, pulse?: Pulse, welcome = 0) => {
      feel(time, team, age, pulse, welcome);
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
  return (time: number, team: number, age: number, camera: T.PerspectiveCamera, height: number, pulse?: Pulse, welcome = 0) => {
    feel(time, team, age, pulse, welcome);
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
