import * as T from "three";

// The sun is not a point: a boot throws a crisp shadow, a head a softer one
// and the edge of a roof a band as wide as an arm. For that, the shadow looks
// for what blocks the light first and blurs by how far away it is. A second,
// finer map around the camera takes over from the one of the whole pitch, as
// a pair of cascades. three.js has neither, so this extends its shader once,
// and only lights that ask for it with `softSun` are drawn that way.

const MARK = -64; // a shadow radius no other light has

const CODE = /* glsl */ `
#if defined( USE_SHADOWMAP ) && NUM_DIR_LIGHT_SHADOWS > 0
  float sunNoise(){return fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715))));}
  // How much sun gets to a point: 'spread' is the width of the sun seen from
  // there, as a share of the distance, in units of the map per unit of depth.
  float sunThrough(sampler2D map,vec2 size,vec3 at,float spread){
    float turn=6.2831853*sunNoise(),texel=1./size.x;
    // Close by, then further out: thin things and big ones both count.
    float widest=min(spread*.11,34.*texel),blocked=0.,depth=0.;
    for(int i=0;i<8;i++){
      float a=turn+float(i)*2.39996,r=widest*sqrt((float(i)+.35)/8.);
      float d=unpackRGBAToDepth(textureLod(map,at.xy+vec2(cos(a),sin(a))*max(r,texel),0.));
      if(d<at.z){depth+=d;blocked+=1.;}
    }
    if(blocked<.5)return 1.;
    float blur=clamp(spread*(at.z-depth/blocked),1.5*texel,widest);
    float lit=0.;
    for(int i=0;i<14;i++){
      float a=turn+float(i)*2.39996,r=blur*sqrt((float(i)+.5)/14.);
      lit+=step(at.z,unpackRGBAToDepth(textureLod(map,at.xy+vec2(cos(a),sin(a))*r,0.)));
    }
    return lit/14.;
  }
#endif
`;

const LINE =
  "directLight.color *= ( directLight.visible && receiveShadow ) ? getShadow( directionalShadowMap[ i ], directionalLightShadow.shadowMapSize, directionalLightShadow.shadowIntensity, directionalLightShadow.shadowBias, directionalLightShadow.shadowRadius, vDirectionalShadowCoord[ i ] ) : 1.0;";
const CHOICE = /* glsl */ `
  #if NUM_DIR_LIGHT_SHADOWS > 1 && UNROLLED_LOOP_INDEX == 0
  if(directionalLightShadows[1].shadowRadius<${(MARK / 2).toFixed(1)}){
    // The fine map near the camera, and the one of the whole pitch beyond its edge.
    if(receiveShadow){
      vec3 far=vDirectionalShadowCoord[0].xyz,near=vDirectionalShadowCoord[1].xyz;
      vec2 rim=abs(near.xy-.5);
      float fine=near.z<1.?1.-smoothstep(.44,.49,max(rim.x,rim.y)):0.,lit=1.;
      if(fine<1.&&max(abs(far.x-.5),abs(far.y-.5))<.5&&far.z<1.)
        lit=sunThrough(directionalShadowMap[0],directionalLightShadows[0].shadowMapSize,vec3(far.xy,far.z+directionalLightShadows[0].shadowBias),-directionalLightShadows[0].shadowRadius);
      if(fine>0.)
        lit=mix(lit,sunThrough(directionalShadowMap[1],directionalLightShadows[1].shadowMapSize,vec3(near.xy,near.z+directionalLightShadows[1].shadowBias),-directionalLightShadows[1].shadowRadius-${(-MARK).toFixed(1)}),fine);
      directLight.color*=lit;
    }
  }else
  #endif
  ${LINE}`;

let extended = false;
function extend() {
  if (extended) return;
  extended = true;
  const chunk = T.ShaderChunk as Record<string, string>;
  const { lights_fragment_begin: begin, shadowmap_pars_fragment: pars } = chunk;
  // Another version of three.js: keep the plain shadows.
  if (!begin.includes(LINE)) return;
  chunk.lights_fragment_begin = begin.replace(LINE, CHOICE);
  chunk.shadowmap_pars_fragment = pars + CODE;
}

/** Draw the shadows of `far` softly, and those within reach of `near` from its finer
 * map. `near` gives no light itself. `width` is how wide the sun is, in radians. */
export function softSun(far: T.DirectionalLight, near: T.DirectionalLight, width: number) {
  extend();
  near.intensity = 0;
  for (const [{ shadow }, mark] of [[far, 0], [near, MARK]] as const) {
    const { left, right, near: from, far: to } = shadow.camera;
    shadow.radius = mark - (width * (to - from)) / (right - left);
  }
}
