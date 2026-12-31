import * as T from "three";
import type { Identity } from "./identity";
import type { Budget } from "./quality";
import { roundJoints } from "./skinning";

// Short hair for players near the camera. A modelled cap of hair has one
// smooth skin and a hard rim, so it looks like a helmet. Here the scalp itself
// is drawn some twenty times, each time a little further out, and each time
// only where a strand passes through. That gives real depth, a soft outline and
// a hairline that thins out. Long, tied and braided hair keeps its model.

/** Lengths in metres: on top, at the sides and at the nape. */
interface Cut {
  top: number;
  side: number;
  nape: number;
  /** 0 straight to 1 tight curls. */
  curl: number;
  /** How far the top lies over, and where to: 1 to the forehead, -1 swept back. */
  lie: number;
  forward: number;
  /** Strands that gather into locks: 0 for clippers, 1 for wet or waxed hair. */
  clump: number;
}

/** The cut a player wears, or null for hair that needs its own model, or none at all. */
export function furCut(p: Pick<Identity, "a" | "shaved" | "buzz" | "curl" | "long">): Cut | null {
  const style = (p.a.hair_style ?? "").toLowerCase();
  if (p.shaved || /cornrow|braid|dread|locs|plait|twist|pony|bun|tied|long/.test(style) || p.a.hair_accessory === "hair_tie" || p.long >= 0.76) return null;
  const tight = p.curl >= 0.8;
  const cut = (top: number, side: number, nape: number, lie = 0.5, forward = 1, clump = 0.5): Cut => ({ top, side, nape, lie, forward, clump, curl: p.curl });
  if (p.buzz) return cut(0.0045, 0.0035, 0.003, 0.2, 1, 0);
  if (/afro/.test(style) || (p.curl >= 1 && p.long <= 0.3 && !/fade|undercut|crew|crop/.test(style))) return cut(0.026, 0.02, 0.012, 0, 1, 0.75);
  if (/fade|undercut|crew/.test(style)) return cut(tight ? 0.016 : 0.013, 0.0035, 0.0028, 0.55, 1, 0.45);
  if (/quiff|pompadour/.test(style)) return cut(0.026, 0.0075, 0.006, 0.6, -0.75, 0.7);
  if (/slick|comb|parting/.test(style)) return cut(0.021, 0.01, 0.009, 0.95, -1, 0.8);
  if (/curtain|mullet|headband|bowl|mop|shaggy|fringe/.test(style) || p.long >= 0.3) return cut(0.026, 0.017, 0.018, 0.85, 0.9, 0.75);
  if (/spiky|mohawk/.test(style)) return cut(0.024, 0.006, 0.005, 0.1, 1, 0.95);
  if (/curl|messy|textured|tousled/.test(style) || tight) return cut(0.021, 0.009, 0.007, 0.4, 1, 0.8);
  return cut(0.0145, 0.0065, 0.005, 0.65, 1, 0.5);
}

/** The scalp of the closest detail level on its own, with a layer number per instance. */
export function scalpGeometry(attributes: Record<string, T.BufferAttribute>, morphs: T.BufferAttribute[], index: ArrayLike<number>, layers: number) {
  const part = attributes.part,
    detail = attributes.detail,
    position = attributes.position;
  const place = new Map<number, number>(),
    order: number[] = [],
    triangles: number[] = [];
  for (let t = 0; t < index.length; t += 3) {
    const corners = [index[t], index[t + 1], index[t + 2]];
    if (!corners.every((i) => part.getX(i) === 0 && position.getY(i) > 0.55) || !corners.some((i) => detail.getW(i) > 0.02)) continue;
    for (const i of corners) {
      if (!place.has(i)) {
        place.set(i, order.length);
        order.push(i);
      }
      triangles.push(place.get(i)!);
    }
  }
  // A pair of tapered segments per lock breaks up the silhouette. Instance
  // the same roots as the scalp layers, only for the closest camera.
  const shellCount = order.length;
  const corners: number[] = [];
  if (layers >= 18) {
    for (let k = 0; k < shellCount; k += 2) {
      const root = order[k];
      if (detail.getW(root) < .18) continue;
      const i = order.length;
      order.push(root, root, root, root, root);
      corners.push(-1, 0, 1, 0, -.67, .54, .67, .54, 0, 1);
      triangles.push(i, i + 1, i + 2, i + 2, i + 1, i + 3, i + 2, i + 3, i + 4);
    }
  }
  const take = (from: T.BufferAttribute) => {
    const { itemSize, array, normalized } = from;
    const Kind = array.constructor as new (n: number) => Float32Array;
    const into = new Kind(order.length * itemSize);
    order.forEach((i, k) => {
      for (let c = 0; c < itemSize; c++) into[k * itemSize + c] = array[i * itemSize + c];
    });
    const attribute = new T.BufferAttribute(into, itemSize, normalized);
    attribute.name = from.name;
    return attribute;
  };
  const geometry = new T.InstancedBufferGeometry();
  for (const name of ["position", "normal", "uv", "skinIndex", "skinWeight", "detail", "centre"]) geometry.setAttribute(name, take(attributes[name]));
  geometry.morphAttributes.position = morphs.map(take);
  geometry.morphTargetsRelative = true;
  geometry.setIndex(triangles);
  const tuft = new Float32Array(order.length * 2).fill(-2);
  tuft.set(corners, shellCount * 2);
  geometry.setAttribute("tuft", new T.BufferAttribute(tuft, 2));
  // The outer layers go last, over the ones they hide.
  geometry.setAttribute("layer", new T.InstancedBufferAttribute(Float32Array.from({ length: layers }, (_, k) => (k + 1) / layers), 1));
  geometry.instanceCount = layers;
  geometry.boundingSphere = new T.Sphere(new T.Vector3(), 1.2);
  return geometry;
}

const LAMBERT = "reflectedLight.directDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );";
const GLOSS = "reflectedLight.directSpecular += irradiance * BRDF_GGX( directLight.direction, geometryViewDir, geometryNormal, material );";

export function hairFur(budget: Budget) {
  const colour = new T.Color(),
    lengths = new T.Vector3(),
    form = new T.Vector4(),
    line = new T.Vector3();
  const material = new T.MeshStandardMaterial({ roughness: 0.55, metalness: 0, side: T.DoubleSide });
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, { hairColour: { value: colour }, cutLength: { value: lengths }, cutForm: { value: form }, hairLine: { value: line } });
    const shared = "varying vec4 vRoot; varying vec3 vStrand; varying vec3 vGrow; varying vec3 vBlade; uniform vec3 hairLine;\n";
    shader.vertexShader =
      shared +
      "attribute float layer; attribute vec2 tuft; attribute vec4 detail; uniform vec3 cutLength; uniform vec4 cutForm;\n" +
      roundJoints(shader.vertexShader).replace(
        "#include <morphtarget_vertex>",
        /* glsl */ `
      #include <morphtarget_vertex>
      {
        float side=abs(position.x),front=smoothstep(.0,.12,position.z);
        float top=smoothstep(.712,.752,position.y+.012*front);
        float nape=smoothstep(.70,.655,position.y)*smoothstep(.02,-.03,position.z);
        float grow=mix(mix(cutLength.y,cutLength.z,nape),cutLength.x,top);
        float partAt=position.x-.038*sign(hairLine.y);
        float parting=smoothstep(.028,.101,position.z)*top*abs(hairLine.y);
        grow*=1.-.52*parting*(1.-smoothstep(.001,.008,abs(partAt)));
        float lock=sin(position.x*331.+sin(position.z*270.+hairLine.z)*1.7+position.y*147.);
        grow*=.94+.085*lock+.09*sin(88.*position.x+113.*position.z+hairLine.z);
        // The hairline runs over the forehead, in at the temples and round the ears.
        float temples=smoothstep(.022,.064,side);
        float edge=.737+hairLine.x+.012*temples-.074*(1.-smoothstep(.015,.14,position.z))+.002*lock;
        vec2 ear=vec2((position.z-.045)/.027,(position.y-.668)/.040);
        float dense=smoothstep(.1,.7,detail.w)*mix(1.,smoothstep(edge-.004,edge+.018,position.y),front);
        dense*=mix(1.,smoothstep(.85,1.25,length(ear)),smoothstep(.068,.0735,side));
        grow*=smoothstep(.08,.93,dense);
        // Combed over the top, and down at the sides.
        vec3 comb=mix(vec3(position.x*3.,-1.,-.25),vec3(position.x*2.,.15*(1.-cutForm.z),cutForm.z),top);
        comb.x+=top*(-.73*hairLine.y+.19*lock)+parting*.34*sign(partAt);
        vec3 lay=comb-normal*dot(comb,normal);
        lay/=max(.25,length(lay));
        float lie=min(1.,cutForm.y*mix(.9,1.,top));
        vec3 across=normalize(cross(normal,lay)+vec3(.0001));
        vBlade=vec3(tuft,0.);
        if(tuft.y>=0.){
          float seed=dot(position,vec3(824.3,458.9,687.1))+float(gl_InstanceID)*13.31;
          vec3 variation=fract(sin(seed*vec3(1.,1.52,3.23))*4375.);
          float h=tuft.y;
          float lengthScale=.78+.46*variation.z;
          vec3 root=(variation.x-.5)*across+(variation.y-.5)*lay;
          vec3 direction=normal*(1.-.49*lie)+lay*lie*(.54+.54*h);
          float bow=(variation.x-.5)*.35+cutForm.x*.23*sin(6.*h+variation.y*6.);
          transformed+=root*.006+grow*(direction+across*bow)*h*lengthScale;
          transformed+=across*tuft.x*min(.00089,.093*grow);
          vBlade.z=variation.z;
        }else{
          transformed+=grow*layer*(normal*(1.-.5*lie)+lay*lie*mix(.6,1.,layer));
        }
        vRoot=vec4(position,top);
        vGrow=vec3(layer,grow,dense);
        vStrand=(viewMatrix*modelMatrix*vec4(swing*(normal*(1.02-lie)+lay*lie*1.3),0.)).xyz;
      }`,
      );
    shader.fragmentShader =
      shared +
      `uniform vec3 hairColour; uniform vec4 cutForm;
      float hairLit=1.;
      vec2 scatter(vec2 c){return fract(sin(vec2(dot(c,vec2(127.1,311.7)),dot(c,vec2(269.5,183.3))))*43758.5453);}
      ` +
      shader.fragmentShader
        .replace(
          "#include <lights_physical_pars_fragment>",
          // Light runs along a strand, so its shine is a band across the hair (Kajiya and Kay).
          T.ShaderChunk.lights_physical_pars_fragment
            .replace(
              GLOSS,
              `{
        vec3 strand=normalize(vStrand),halfway=normalize(directLight.direction+geometryViewDir);
        float along=dot(strand,halfway),facing=smoothstep(-.25,.35,dot(geometryNormal,directLight.direction));
        float shine=pow(sqrt(max(0.,1.-along*along)),70.)*.10+pow(sqrt(max(0.,1.-(along+.12)*(along+.12))),16.)*.15;
        reflectedLight.directSpecular+=directLight.color*facing*hairLit*shine*(.12+material.diffuseColor*.9)*.55;
      }`,
            )
            .replace(
              LAMBERT,
              `{
        float along=dot(normalize(vStrand),directLight.direction);
        float round=clamp((dot(geometryNormal,directLight.direction)+.25)/1.25,0.,1.);
        reflectedLight.directDiffuse+=directLight.color*hairLit*round*(.55+.45*sqrt(max(0.,1.-along*along)))*BRDF_Lambert(material.diffuseColor);
      }`,
            ),
        )
        .replace(
          "#include <color_fragment>",
          /* glsl */ `
      #include <color_fragment>
      {
        float h=vGrow.x;
        if(vGrow.y<.0008)discard;
        if(vBlade.y>=0.){
          float along=vBlade.y;
          float fibre=sin(14.*vBlade.x+along*4.+7.*vBlade.z);
          float visible=1.-smoothstep(.12,.82,abs(vBlade.x)+along*.41);
          if(visible+.14*fibre<.39||vGrow.z<.31)discard;
          hairLit=.52+.44*along;
          diffuseColor.rgb=(hairColour+.002)*(.46+.72*vBlade.z+.12*fibre)*mix(.78,1.16,along);
        }else{
        // Where the strand grows: across the hair and along it, as it is combed.
        float over=step(.51,vRoot.w);
        vec2 place=over>.5?vRoot.xz:vec2(atan(vRoot.x,.05-vRoot.z)*.086,vRoot.y);
        place.x+=.0016*sin(place.y*190.+7.*sin(place.x*70.))+.003*sin(place.y*43.+place.x*31.);
        // Three quarters of a millimetre wide, and longer the straighter it lies.
        vec2 at=place*1330./vec2(1.,mix(4.6,1.,max(cutForm.x*cutForm.x,1.-cutForm.y)));
        float px=max(length(dFdx(at)),length(dFdy(at)));
        vec2 lock=floor(at/7.),middle=(lock+.5+(scatter(lock)-.5)*.6)*7.;
        float gather=cutForm.w*h*.5;
        vec2 root=(at-middle*gather)/(1.-gather);
        float wind=cutForm.x*h;
        root+=wind*2.2*vec2(cos(h*6.+scatter(lock).x*6.3),sin(h*6.+scatter(lock).x*6.3));
        vec2 cell=floor(root),chance=scatter(cell);
        if(chance.y>.10+vGrow.z*1.25)discard;
        float tall=.55+.45*chance.x,thick=mix(.60,.22,min(1.,h/tall));
        vec2 off=(root-cell-.5)*vec2(1.,.72)-(chance.yx-.5)*vec2(.3,.1);
        float soft=min(px,.5)*.7,seen=1.-smoothstep(thick-soft,thick+soft,length(off));
        // Too small to see one by one: as much as the strands cover together.
        seen=mix(seen,1.-h*h*.72,smoothstep(.6,1.8,px))*step(h,tall+.1);
        // The threshold belongs to a strand, never to a screen pixel.
        if(seen<mix(.30,.53,chance.x)||h>.86+.12*scatter(lock).y)discard;
        hairLit=mix(.34,1.,smoothstep(0.,.8,h));
        float tone=mix(.50+1.0*chance.x*chance.y+.35*scatter(lock+9.).x,.92,smoothstep(.8,2.5,px));
        diffuseColor.rgb=(hairColour+.002)*tone*mix(.61,1.12,h);
        }
      }`,
        )
        .replace(
          "#include <aomap_fragment>",
          `#include <aomap_fragment>
      reflectedLight.indirectDiffuse*=mix(.28,1.,vGrow.x);
      reflectedLight.indirectSpecular*=.30*vGrow.x;`,
        );
  };
  material.customProgramCacheKey = () => "hair-fur";
  return {
    material,
    /** Layers to draw at a level of detail; 0 where the modelled cap does as well. */
    layers: (level: number) => (level < 0 ? (budget.detail > 2 ? 26 : 18) : level === 0 ? (budget.detail > 2 ? 14 : 9) : 0),
    dress(profile: Identity) {
      const cut = furCut(profile);
      if (!cut) return false;
      colour.set(profile.hair);
      // Six crown lengths, six taper profiles and three directions of lay.
      const id = profile.head.hair;
      const crown = .78 + .071 * (id % 6);
      const taper = .64 + .116 * (Math.floor(id / 6) % 6);
      const part = profile.a.parting;
      const sweep = part === "left" ? -1 : part === "right" ? 1 : part ? 0 : .56 * (Math.floor(id / 36) - 1);
      lengths.set(cut.top * crown, cut.side * taper, cut.nape * taper);
      form.set(cut.curl, cut.lie, cut.forward, cut.clump);
      line.set(.011 * profile.morphs.recess, sweep, id * .71);
      return true;
    },
  };
}
