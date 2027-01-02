import * as T from "three";
import type { Sunlight } from "./lighting";
import { walkFrames } from "./crowdExits";

// Both levels of detail use the same portrait, light and joint palette.
// The atlas is a source of fabric as well as faces. Sample just the fronts
// of a quilted jacket and a jersey, without the hands from the photographs.
const vertex = /* glsl */ `
#include <packing>
attribute vec2 part;
attribute vec4 seat, portrait;
attribute vec3 skin;
uniform highp sampler2D joints;
uniform vec4 crowdBall;
attribute vec4 travel;
attribute vec3 stride;
uniform sampler2D sunMap;
uniform mat4 sunMatrix;
uniform vec4 sunWay;
varying vec3 vLight;
varying vec3 vPigment;
varying vec2 vPanel;
flat varying vec3 vCloth;
flat varying float vExpression;

mat3x4 poseAt(int slot, int row) {
  ivec2 p = ivec2(3 * slot, row);
  return mat3x4(texelFetch(joints,p,0), texelFetch(joints,p+ivec2(1,0),0), texelFetch(joints,p+ivec2(2,0),0));
}

mat3x4 boneAt(int slot) {
  mat3x4 base = poseAt(slot, int(seat.x));
  if (stride.x <= 0.) return base;
  const int frames = ${walkFrames};
  int first = textureSize(joints,0).y - frames;
  float t = fract(stride.y) * float(frames);
  mat3x4 walk = poseAt(slot, first + int(t)) * (1. - fract(t)) +
                poseAt(slot, first + (int(t) + 1) % frames) * fract(t);
  return base * (1. - stride.x) + walk * stride.x;
}

float sunSeat(mat4 place) {
  if (sunWay.w <= 0.) return 0.;
  vec3 at = (sunMatrix * (place * vec4(0.,.62,.1,1.))).xyz;
  if (max(abs(at.x-.5),abs(at.y-.5)) >= .498) return 1.;
  return step(at.z-.0022,unpackRGBAToDepth(textureLod(sunMap,at.xy,0.)));
}
`;

const transform = /* glsl */ `
  float seed = seat.z, fabric = abs(part.y);
  mat3x4 frame = boneAt(int(part.x));
  vec3 local = position;
  vec3 facingNormal = normal;
  // Turn about the neck, using the seat's right axis, even in curved rows.
  // The lag varies by spectator. Do not steer a walker or a paired gesture.
  if (part.x == 1. && stride.x == 0. && crowdBall.z > -1000.) {
    float attention = max(0.,-texelFetch(joints,ivec2(textureSize(joints,0).x-1,int(seat.x)),0).w);
    vec2 ball = mix(crowdBall.xy,crowdBall.zw,.28+.64*fract(seed*41.9));
    vec2 delta = ball - instanceMatrix[3].xz;
    vec2 right = instanceMatrix[0].xz;
    float lateral = dot(delta,right) * inversesqrt(max(.01,dot(right,right))*(dot(delta,delta)+16.));
    float s = lateral * attention * (.62+.22*fract(seed*7.3));
    float c = sqrt(max(0.,1.-s*s));
    mat2 follow = mat2(c,-s,s,c);
    local.xz = follow * local.xz;
    facingNormal.xz = follow * facingNormal.xz;
  }
  bool bare = fract(seed*29.71) > .78;
  if (bare && (fabric == 11. || fabric == 4.)) local.xz *= .79;
  if (fabric == 1. || fabric == 9.) {
    // The additional faces were rendered looking straight ahead. The
    // photos were taken from below, looking up at the fans.
    float pitch = portrait.w < 0. ? -.13 : .12;
    local.yz = mat2(cos(pitch),sin(pitch),-sin(pitch),cos(pitch)) * local.yz;
  }
  vec3 transformed = vec4(local,1.) * frame;
  vec3 n = vec4(facingNormal,0.) * frame;
  if (fabric == 12.) {
    // Anchor the knitted strip at the two grips. Leave a shallow sag and
    // short loose ends outside the fists as the fan stretches it out.
    float extension = max(0.,texelFetch(joints,ivec2(textureSize(joints,0).x-1,int(seat.x)),0).w);
    vec3 a = vec4(0.,.047,.018,1.) * boneAt(4);
    vec3 b = vec4(0.,.047,.018,1.) * boneAt(10);
    float along = (uv.x-.08)/.84;
    float fold = sin(uv.x*39.+seed*17.);
    transformed = mix(a,b,along);
    transformed.y += (uv.y-.58)*.128 - .046*sin(3.14159*clamp(along,0.,1.)) - .065*smoothstep(.5,.60,abs(along-.5));
    transformed.z += .014*fold;
    transformed = mix(.5*(a+b),transformed,extension);
    n = normalize(vec3(.29*fold,.04,1.));
  }
  vExpression = -1.;
  if (fabric == 10. || (fabric == 1. && portrait.w < 0.)) {
    vec4 faceAndGrip = texelFetch(joints,ivec2(textureSize(joints,0).x-1,int(seat.x)),0);
    if (fabric == 1.) vExpression = faceAndGrip.x;
    else {
      float grip = part.x < 5. ? faceAndGrip.y : faceAndGrip.z;
      float curl = max(0.,position.y-.074);
      vec3 closed = position * vec3(1.+.31*grip,1.,1.);
      closed.x += (part.x < 5. ? 1. : -1.) * grip * min(.037,curl);
      closed.y -= grip * (curl*.55+1.36*max(0.,curl-.031));
      transformed = vec4(closed,1.) * frame;
    }
  }
  if (part.y < 0.) {
    // Make the distant strips face the lens even when a forearm points
    // straight at it. Their centreline follows the very same joints.
    vec3 axis = vec4(0.,1.,0.,0.) * frame;
    vec3 eye = normalize((cameraPosition-instanceMatrix[3].xyz) * mat3(instanceMatrix));
    vec3 across = cross(axis,eye);
    vec3 centre = vec4(0.,0.,0.,1.) * frame;
    transformed = centre + axis * dot(axis,transformed-centre) + local.x * across * inversesqrt(max(.005,dot(across,across)));
    n = eye;
  }
  // Seat matrices were sized for a 60 cm picture. Preserve the small
  // differences in build while keeping the skeleton in metre units.
  if (stride.x > 0.) {
    float a = travel.w;
    mat2 turn = mat2(cos(a),-sin(a),sin(a),cos(a));
    transformed.xz = turn * (transformed.xz - vec2(0.,.26)) + vec2(0.,.26);
    n.xz = turn * n.xz;
    transformed *= stride.z;
  }
  transformed.x /= .60;
  if (stride.x > 0.) transformed += travel.xyz;
  if (stride.x < 0.) transformed = vec3(0.);
  float scarf = 1. - step(.24,fract(seed * 37.13));
  if (fabric == 8. && scarf == 0.) transformed = vec3(0.);

  float lit = sunSeat(modelMatrix * instanceMatrix);
  vec3 worldNormal = normalize(mat3(instanceMatrix) * vec3(n.x/.60,n.yz));
  float facing = max(0.,dot(worldNormal,sunWay.xyz));
  float sky = .63 + .27 * worldNormal.y + .07 * n.z + .42*max(0.,dot(n,vec3(.58,.66,.48)));
  float occlusion = mix(.36,1.,smoothstep(-.15,.66,transformed.y));
  if (fabric == 0.) {
    // Soften contact with the scarf, the chin and the inside of the arms.
    occlusion *= .97-.31*smoothstep(.12,.207,abs(position.x));
    occlusion *= 1.-(.38+.32*scarf)*smoothstep(.386,.55,position.y)*(1.-smoothstep(.06,.19,abs(position.x)));
    vec3 left = vec4(0.,.14,0.,1.) * boneAt(3);
    vec3 right = vec4(0.,.14,0.,1.) * boneAt(9);
    vec3 chest = transformed * vec3(.60,1.,1.);
    occlusion *= .54+.46*smoothstep(.07,.26,min(distance(left,chest),distance(right,chest)));
  }
  if (fabric == 5.) occlusion *= .77+.23*uv.y;
  vLight = (vec3(.97,.99,1.04)*sky + lit*facing*vec3(2.25,2.06,1.79)) * seat.w * occlusion;

  float choice = fract(seed * 29.71);
  float flip = step(.5,fract(seed * 11.1));
  vec2 pattern = vec2(mix(uv.x,1.-uv.x,flip),uv.y);
  // A jacket fastens at the centre. Knit and jersey use fabric without a zip.
  vec2 pixel = choice < .47 ? vec2(1205.+86.*uv.x,315.-181.*uv.y)
                            : vec2(841.+49.*uv.x,306.-171.*uv.y);
  if (fabric == 1.) vMapUv = portrait.xy + pattern * abs(portrait.zw);
  else vMapUv = vec2(pixel.x/1536.,1.-pixel.y/1024.);
  vPanel = uv;
  vCloth = vec3(part.y, seed, seat.y);
  vPigment = skin;
`;

const fragment = /* glsl */ `
varying vec3 vLight;
varying vec3 vPigment;
varying vec2 vPanel;
flat varying vec3 vCloth;
flat varying float vExpression;
uniform sampler2D expressions;
uniform vec3 home, away;

vec3 sunOn(vec3 colour) {
  return colour * vLight;
}
vec3 own(float seed,vec3 team) {
  float a = fract(seed*29.71), b = fract(seed*173.3);
  vec3 coat = a < .15 ? vec3(.021,.036,.071) : a < .29 ? vec3(.023,.022,.024) :
              a < .38 ? vec3(.082,.096,.108) : a < .43 ? vec3(.107,.124,.088) :
              a < .47 ? vec3(.158,.096,.073) : a < .55 ? vec3(.57,.54,.49) :
              a < .62 ? vec3(.142,.161,.19) : team;
  return mix(coat,vec3(.022,.028,.042),.11) * (.55+.65*b);
}
`;

const shade = /* glsl */ `
  vec4 photo = texture2D(map,vMapUv);
  vec2 panel = vPanel;
  float fabric = abs(vCloth.x), seed = vCloth.y;
  vec3 team = mix(home,away,vCloth.z);
  vec3 dye = own(seed,team);
  float jacket = 1. - step(.47,fract(seed*29.71));
  vec3 trim = mix(vec3(.83,.81,.72),vec3(.02,.03,.051),step(.48,dot(team,vec3(.3,.55,.15))));
  if (fabric < .5) {
    float folds = mix(photo.r * 3.,photo.g * 41.,jacket);
    float clubShirt = step(.62,fract(seed*29.71));
    float band = abs(panel.y-.707);
    if (clubShirt > .5 && fract(seed*53.) > .70) {
      float edge = max(fwidth(panel.y),.006);
      dye = mix(dye,trim,.70*(1.-smoothstep(.04-edge,.04+edge,band)));
    }
    dye *= clamp(.19 + folds,.38,1.77);
    // Soft contact shade at the waist and below the collar.
    dye *= .7+.3*smoothstep(.02,.3,panel.y)-.21*smoothstep(.81,1.,panel.y);
  } else if (fabric < 1.5) {
    if (vExpression >= 0.) {
      vec4 quiet = texture2D(expressions, vMapUv);
      vec4 vocal = texture2D(expressions, vMapUv-vec2(0.,.2));
      photo = mix(quiet,vocal,vExpression);
    }
    vec3 hair = mix(vPigment*.63, vec3(.017,.012,.011),smoothstep(.3,.76,panel.y));
    dye = mix(hair,photo.rgb,smoothstep(.24,.78,photo.a)) * (1.08 + .26 * fract(seed*41.2));
    dye *= .67 + .33 * smoothstep(.0,.18,panel.y);
  } else if (fabric == 2. || fabric == 10.) {
    dye = vPigment * (fabric == 2. ? .53 : .93);
    if (fabric == 10. && vCloth.x < 0.) diffuseColor.a *= 1.-smoothstep(.44,.53,length(panel-.5));
  } else if (fabric == 3. || fabric == 11.) {
    float fold = sin(panel.y*33.+seed*12.)*.077 + sin(panel.y*18.)*.097;
    bool shortSleeve = fract(seed*29.71) > .78;
    if (shortSleeve && (fabric == 11. || panel.y > .74)) dye = vPigment*(.78+.12*panel.y);
    else {
      if (shortSleeve && panel.y > .66) dye = trim;
      else if (jacket > .5) dye *= clamp(.32+photo.g*35.,.55,1.38);
      dye *= .95 + fold - .27 * pow(abs(panel.x-.5)*2.,3.);
    }
  } else if (fabric == 4. || fabric == 7.) {
    dye *= .62;
    if (jacket < .5 && fract(seed*15.)>.42 && panel.y > .52) dye = trim;
    if (fabric == 4. && fract(seed*29.71) > .78) dye = vPigment*.74;
  } else if (fabric == 5.) {
    dye = mix(vec3(.016,.017,.021),vec3(.061,.102,.169),fract(seed*47.));
  } else if (fabric == 6.) {
    dye = panel.y < .23 ? vec3(.19,.18,.17) : vec3(.016,.019,.022);
  } else if (fabric == 8.) {
    float band = abs(fract((2.+floor(fract(seed*19.3)*3.))*panel.y)-.5);
    float edge = max(.025,fwidth(panel.y)*1.5);
    float width = .06+.16*fract(seed*44.7);
    dye = mix(team,trim,1.-smoothstep(width-edge,width+edge,band))*(.64+.21*panel.x);
  } else if (fabric == 12.) {
    float edge = max(.015, fwidth(panel.x));
    float weave = fract(89.4*seed);
    float band = abs(fract((weave < .5 ? 5. : 3.)*panel.x)-.5);
    float stripe = 1.-smoothstep(.088-edge,.088+edge,band);
    if (weave > .68) stripe = step(.29,abs(panel.y-.5));
    dye = mix(team,trim,max(stripe,step(.43,abs(panel.y-.5)))) * (.77+.12*sin(39.*panel.x+seed*17.));
  } else {
    dye = mix(vec3(.019,.013,.012),vPigment*.26,fract(seed*33.));
  }
  diffuseColor.rgb *= sunOn(dye);
`;

export function crowdMaterial(scene: T.Scene, map: T.Texture, joints: T.DataTexture, home: string, away: string, sheet?: T.Texture) {
  const material = new T.MeshBasicMaterial({ map, alphaTest: 0.39, side: T.DoubleSide });
  // A ball on the corner at (0, 0) is a valid target.
  const gaze = new T.Vector4(0, 0, -1000, 0);
  const sun: Sunlight = scene.userData.sunlight ?? {
    sunMap: { value: null }, sunMatrix: { value: new T.Matrix4() }, sunWay: { value: new T.Vector4() },
  };
  material.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, sun, {
      joints: { value: joints }, expressions: { value: sheet ?? map }, crowdBall: { value: gaze },
      home: { value: new T.Color(home) }, away: { value: new T.Color(away) },
    });
    s.vertexShader = vertex + s.vertexShader.replace("#include <begin_vertex>", transform);
    s.fragmentShader = fragment + s.fragmentShader.replace("#include <map_fragment>", shade);
  };
  material.addEventListener("dispose", () => joints.dispose());
  return { material, gaze };
}
