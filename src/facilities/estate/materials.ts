import * as T from "three";
import type { EstateBudget } from "./budget";
import { farm } from "./field";
import { layers, mapped, surfaces, type Layer, type Mapped, type Surface } from "./layers";

// One shader for every solid surface of the estate. Colour comes from the box
// or vertex, and the maps only vary it, so club colours work on any material.
// Positions are in metres: a brick keeps its size on any wall.

const vertexHead = `
attribute vec2 finish;
varying vec4 vPlace;
varying vec4 vCoat;
flat varying vec4 vFinish;
#ifdef BOX
  uniform vec4 coatLayers[LAYERS];
  flat varying vec3 vAlong;
  flat varying vec3 vAcross;
  #ifdef INDOORS
    flat varying vec2 vShift;
  #endif
#endif
#ifdef PRINT
  attribute vec3 print;
  varying vec2 vPrint;
  flat varying float vCell;
#endif
`;
// The blades of grass find their root and wear themselves. They look like the lawn at that point.
const lawnIndex = surfaces.indexOf("lawn");
// Boxes get their mapping here: the world position measured along the axes of
// the face. Neighbours that line up share one pattern and need no offsets.
const vertexBody = `
#ifdef BOX
  mat4 place = modelMatrix*instanceMatrix;
  vec3 size = vec3(length(place[0].xyz),length(place[1].xyz),length(place[2].xyz));
  mat3 axes = mat3(place[0].xyz/size.x,place[1].xyz/size.y,place[2].xyz/size.z);
  size /= SCALE;
  bool lid = abs(normal.y)>.5;
  vec3 across = lid ? vec3(1.,0.,0.) : vec3(normal.z,0.,-normal.x);
  vec3 upward = lid ? vec3(0.,0.,-normal.y) : vec3(0.,1.,0.);
  vec2 span = vec2(dot(abs(across),size),dot(abs(upward),size));
  vec2 spot = vec2(dot(position,across),dot(position,upward));
  vec3 along = axes*across, rise = axes*upward;
  vAcross = mat3(viewMatrix)*along;
  vec4 layer = coatLayers[int(finish.x+.5)];
  vPlace = vec4((place*vec4(position,1.)).xyz/SCALE, axes[1].y>.9 ? (.5-position.y)*size.y : 99.);
  if(layer.w>1.5 && abs((axes*normal).y)>.999){
    // Neighbouring slabs share one world grid, whatever way their plot faces.
    along = vec3(1.,0.,0.);
    rise = vec3(0.,0.,-1.);
  } else if(rise.y<-.01){
    // Tiles overlap and stains run down the slope.
    along = -along;
    rise = -rise;
  }
  if(layer.w>.5 && layer.w<1.5 && span.x>span.y){
    vec3 turn = along;
    along = rise;
    rise = -turn;
  }
  // Slabs of asphalt meet at one height. Slivers of their sides show there, so they take the light of the top.
  if(int(finish.x+.5)==${surfaces.indexOf("asphalt")}) vNormal = mat3(viewMatrix)[1];
  vFinish = vec4(finish,span);
  vCoat = vec4(dot(vPlace.xyz,along),dot(vPlace.xyz,rise),(spot+.5)*span);
  vAlong = mat3(viewMatrix)*along;
  #ifdef INDOORS
    vShift = fract(sin(dot(place[3].xyz+axes*normal,vec3(12.9898,78.233,37.719)))*vec2(4375.85,2719.34));
  #endif
#elif defined(BLADES)
  vPlace = vec4(rootPlace,99.);
  vFinish = vec4(${lawnIndex}.,rootWear,0.,0.);
  vCoat = vec4(rootPlace.x,-rootPlace.z,0.,0.);
#else
  vec4 place = vec4(transformed,1.);
  #ifdef USE_INSTANCING
    place = instanceMatrix*place;
  #endif
  vPlace = vec4((modelMatrix*place).xyz/SCALE,99.);
  vFinish = vec4(finish,0.,0.);
  vCoat = vec4(uv,0.,0.);
#endif
#ifdef PRINT
  vPrint = print.xy;
  vCell = print.z;
#endif
`;

/** Beyond the estate lie fields, each with its crop, with hedges between them and a few woods. `field.ts` has the same map for the trees. */
const farmland = `
uniform vec4 coatFields; // metres from the middle to the first of them, the share of bare sand, and the middle
void farmland(inout vec3 colour, vec2 p, float grain){
  float away = smoothstep(coatFields.x,coatFields.x+70.,length(p-coatFields.zw)+(haze(p*.03)-.5)*50.);
  if(away<=0.) return;
  vec2 q = p/${farm.size}., cell = floor(q), mine = vec2(0.), next = vec2(0.), id = vec2(0.);
  float a = 9., b = 9.;
  for(int j=-1;j<=1;j++) for(int i=-1;i<=1;i++){
    vec2 c = cell+vec2(i,j), way = c+.12+.76*vec2(speck(c+3.),speck(c.yx+17.))-q;
    float d = dot(way,way);
    if(d<a){
      b = a;
      next = mine;
      a = d;
      mine = way;
      id = c;
    } else if(d<b){
      b = d;
      next = way;
    }
  }
  float rim = (b-a)/(2.*max(.05,length(next-mine)))*${farm.size}., crop = speck(id+29.), tilt = speck(id+51.)*3.14;
  vec3 field = crop<.55 ? mix(vec3(.062,.098,.026),vec3(.088,.118,.034),speck(id+7.))
    : crop<.72 ? vec3(.042,.076,.022) : crop<.83 ? vec3(.165,.142,.058) : crop<.9 ? vec3(.105,.076,.046) : vec3(.026,.044,.016);
  bool wood = crop>=.9;
  float lane = dot(p,vec2(cos(tilt),sin(tilt)));
  field *= wood ? .55+.95*haze(p*.17)*haze(p*.43+3.)*1.6 : (.84+.32*cloud(p*.021))*(1.+(crop<.55 ? .05 : .16)*sin(lane*.7)*(1.-smoothstep(.8,4.,grain)));
  float hedge = 1.-smoothstep(1.6,3.4+grain,rim+(haze(p*.35)-.5)*3.);
  field = mix(field,vec3(.026,.043,.015)*(.7+.6*haze(p*.6)),hedge);
  field = mix(field,vec3(.47,.34,.2)*(.72+.4*haze(p*.012)+.16*haze(p*.09)),coatFields.y);
  colour = mix(colour,field,away);
}`;

/** What years and wheels do to asphalt, paving and turf. All of it fades before it gets smaller than a pixel. */
const pavedCode = `
void asphalt(inout vec3 colour, inout float rough, vec2 p, float grain){
  float near = 1.-smoothstep(.05,.3,grain);
  // Mixed and laid in loads: some are darker, and the finer parts have worn off here and there.
  colour *= 1.+(haze(p*.42)*.6+haze(p*1.9+7.)*.4-.5)*.24;
  if(near>0.) colour *= 1.+(haze(p*6.1)-.5)*.16*near;
  #ifdef PLAIN
    colour *= 1.+(haze(p*41.)*.4+haze(p.yx*97.)*.6-.5)*.55*(1.-smoothstep(.004,.016,grain));
  #endif
  #ifdef MARK
    // A repair: tar seals its edge. Where a car stands, oil has dripped.
    vec2 rim = min(vCoat.zw,vFinish.zw-vCoat.zw), way = (vCoat.zw-.5*vFinish.zw)/vec2(.42,.6);
    float oil = vFinish.y;
    if(oil>0.){
      float spill = dot(way,way)*.5+(haze(p*3.7)-.5)*1.1+(haze(p*13.)-.5)*.5;
      float drop = smoothstep(.75,.1,spill)*.75+smoothstep(.72,.8,haze(p*9.+3.)-dot(way,way)*.06)*.5;
      colour *= 1.-min(.72,oil*drop);
      rough -= .25*min(1.,oil*drop);
      return;
    }
    float seal = stroke(min(rim.x,rim.y)-.012+(haze(p*7.)-.5)*.02,.022,grain);
    colour = mix(colour,vec3(.028),seal*.85);
    rough -= .3*seal;
  #else
    #ifdef BOX
    float seen = 1.-smoothstep(.2,.6,grain);
    if(vFinish.y>2.5 && seen>0. && vFinish.w>1.){
      // Two lanes along the longer side. Wheels polish two tracks in each, engines drip between them, and dirt gathers at the kerb.
      bool over = vFinish.z<vFinish.w;
      vec2 spot = over ? vCoat.wz : vCoat.zw, size = over ? vFinish.wz : vFinish.zw;
      float side = spot.y-.5*size.y, turn = size.x-spot.x, ends = smoothstep(2.,6.,min(spot.x,turn));
      float line = over ? p.y : p.x;
      float lane = abs(side)-.25*size.y+(haze(vec2(line*.05,sign(side)*4.))-.5)*.5, track = abs(lane)-.76, some = (.5+haze(vec2(line*.031,7.)))*seen;
      float wheel = exp(-9.*track*track), drip = exp(-7.*lane*lane)*haze(p*.9);
      colour *= 1.-.13*wheel*some-.16*drip*some;
      rough -= .12*wheel*seen;
      float kerb = .5*size.y-abs(side), grit = kerb+(haze(p*1.3)-.5)*.35;
      colour *= mix(vec3(1.),vec3(.66,.62,.55),smoothstep(.45,.05,grit)*ends*seen);
      colour *= 1.-.6*stroke(kerb,.018,grain)*ends;
      // The lanes were laid one after the other, with a joint that opens over the years. Some of it is sealed.
      float bend = side+.17+(haze(vec2(line*.7,3.))-.5)*.05+(haze(vec2(line*7.,5.))-.5)*.02, sealed = smoothstep(.5,.56,haze(vec2(line*.045,21.)));
      float joint = max(stroke(abs(bend),.004,grain)*.7,sealed*stroke(abs(bend),.03,grain)*.8);
      colour = mix(colour,vec3(.03),joint);
      rough -= .3*joint*sealed;
    }
    #endif
    float old = grain<.05 ? smoothstep(.5,.72,cloud(p*.061+60.)) : 0.;
    if(old>0.){
      // Old asphalt breaks into plates.
      vec2 q = p*.62+(vec2(haze(p*1.7),haze(p*1.7+9.))-.5)*.5+(vec2(haze(p*8.),haze(p*8.+9.))-.5)*.09, cell = floor(q);
      float a = 9., b = 9.;
      for(int j=-1;j<=1;j++) for(int i=-1;i<=1;i++){
        vec2 c = cell+vec2(i,j), way = c+vec2(speck(c+3.),speck(c.yx+17.))-q;
        float d = dot(way,way);
        b = min(b,max(a,d));
        a = min(a,d);
      }
      float crack = stroke((sqrt(b)-sqrt(a))*.8,.0035,grain)*smoothstep(.35,.6,haze(p*.9+13.));
      colour *= 1.-.75*old*crack;
    }
  #endif
}
/** Clumps, clover, daisies, dry places and the lanes of the mower. \`p\` lies off the axes of the plots, \`q\` on them. */
void turf(inout vec3 colour, vec2 p, vec2 q, float grain){
  float fine = 1.-smoothstep(.015,.06,grain), clumps = 1.-smoothstep(.05,.2,grain), wide = 1.-smoothstep(.2,.6,grain);
  // From the air only the drift of the ground is left.
  if(wide<=0.) return;
  // Clumps stand up into the light and shade the gaps between them. Patches have ragged edges.
  float tuft = 0., ragged = 0.;
  if(clumps>0.){
    tuft = (haze(p*4.3)*.55+haze(p.yx*9.7+3.)*.45-.5)*clumps;
    ragged = (haze(p*7.)-.5)*.3*clumps;
  }
  if(fine>0.){
    tuft += (haze(p*27.)*.5+haze(p.yx*61.)*.5-.5)*.9*fine;
    ragged += (haze(p*31.)-.5)*.3*fine;
  }
  float mood = haze(p*.9+11.)*.6+haze(p*2.3)*.4-.5;
  colour *= 1.+tuft*.62+mood*.2*wide;
  // Yellower where it is tall and lit, bluer in the gaps.
  colour.rb *= 1.+vec2(.16,-.12)*tuft;
  // Clover, and small bare or dry places.
  float clover = smoothstep(.6,.68,cloud(p*.5+40.)+ragged*.6), dry = smoothstep(.62,.74,cloud(p.yx*.36+70.)+ragged*.7);
  colour *= mix(vec3(1.),vec3(.7,.88,1.),clover*.6*wide)*mix(vec3(1.),vec3(1.4,1.14,1.12),dry*.5*wide);
  if(grain<.02){
    // Daisies.
    vec2 spot = p*7., id = floor(spot), at = fract(spot)-.2-.6*vec2(speck(id+5.),speck(id.yx+23.));
    float some = step(.86,speck(id+71.))*smoothstep(.5,.6,haze(p*.7+90.));
    colour = mix(colour,vec3(.62,.62,.56),some*stroke(length(at)/7.,.0075,grain));
    colour = mix(colour,vec3(.6,.4,.03),some*stroke(length(at)/7.,.0028,grain));
  }
  // The mower lays the grass over, there and back.
  float lane = sin(q.y*2.2+(haze(q*.11)-.5)*.5);
  colour *= 1.+.055*clamp(lane*3.,-1.,1.)*wide;
}
`;

const fragmentHead = `
uniform highp sampler2DArray coatColour;
uniform highp sampler2DArray coatRelief;
uniform vec4 coatLayers[LAYERS];
uniform vec4 coatAverage[LAYERS];
uniform vec4 coatRepeat[LAYERS]; // z: radius of the edges, w: layer of the maps or -1
uniform vec4 coatPieces[LAYERS];
uniform vec3 coatRooms;
varying vec4 vPlace;
varying vec4 vCoat;
flat varying vec4 vFinish;
#ifdef BOX
  flat varying vec3 vAlong;
  flat varying vec3 vAcross;
  #ifdef INDOORS
    flat varying vec2 vShift;
  #endif
#endif
#ifdef PRINT
  uniform sampler2D printMap; // eight by four cells
  uniform vec3 printTone;
  varying vec2 vPrint;
  flat varying float vCell;
#endif
float speck(vec2 p){
  vec3 q = fract(p.xyx*.1031);
  q += dot(q,q.yzx+33.33);
  return fract((q.x+q.y)*q.z);
}
float haze(vec2 p){
  vec2 i = floor(p), f = fract(p);
  f *= f*(3.-2.*f);
  return mix(mix(speck(i),speck(i+vec2(1.,0.)),f.x),mix(speck(i+vec2(0.,1.)),speck(i+1.),f.x),f.y);
}
float cloud(vec2 p){
  return haze(p)*.5+haze(p.yx*2.3+5.)*.3+haze(p*5.7+9.)*.2;
}
/** Share of a pixel that a line covers: \`d\` metres to its middle, \`w\` half its width. A thin line far away gets faint, not broken. */
float stroke(float d, float w, float grain){
  float soft = max(grain,.001);
  return clamp((w-d)/soft+.5,0.,1.)*min(1.,2.*w/soft);
}
#ifdef LAND
${farmland}
#endif
#ifndef INDOORS
float folds(vec2 p){
  return .027*(abs(haze(mat2(.94,.34,-.34,.94)*p*vec2(14.,4.))-.5)+abs(haze(mat2(.87,-.5,.5,.87)*p*vec2(5.,16.)+9.)-.5));
}
${pavedCode}
#endif
#ifdef ROOMS
// Interior mapping: follow the view ray into a box behind the pane. ray.z
// points inwards. Lamps and daylight come from coatRooms.
vec3 lookInside(vec2 spot, vec2 span, vec3 ray, vec2 building, float pixel){
  vec2 count = max(vec2(1.),floor(span/vec2(3.7,3.4)+.5)), cell = span/count, id = floor(spot/cell);
  vec2 p = spot-id*cell;
  float luck = speck(id*7.+building), other = speck(id*3.+building.yx+11.);
  float lamp = coatRooms.x*(luck>.3 ? 1. : .06);
  // The floor lies below the sill and the ceiling just above the head.
  float sill = count.y>1.5 ? .02 : min(.8,cell.y*.4), depth = 4.2+other*2.6;
  vec3 top = vec3(cell.x,cell.y+(count.y>1.5 ? -.3 : .3),depth);
  vec3 start = vec3(p,0.);
  ray += vec3(equal(ray,vec3(0.)))*1e-4;
  vec3 far = (mix(vec3(0.,-sill,0.),top,step(0.,ray))-start)/ray;
  float t = min(min(far.x,far.y),far.z);
  vec3 hit = start+ray*t;
  float above = hit.y+sill;
  vec3 wall = mix(vec3(.62,.58,.5),vec3(.5,.55,.57),other), seen;
  float glow = 0.;
  if(t==far.z){
    seen = wall;
    float door = step(abs(hit.x-cell.x*(.2+.6*luck)),.46)*step(above,2.05);
    seen = mix(seen,vec3(.24,.15,.09),door);
    float board = step(abs(hit.x-cell.x*(.75-.5*luck)),.62)*step(abs(above-1.55),.42)*(1.-door);
    seen = mix(seen,mix(vec3(.75),vec3(.12,.2,.28),step(.5,other)),board);
  } else if(t==far.x){
    seen = wall*.82;
  } else if(ray.y>0.){
    // Panels in an office, one round lamp in a home.
    vec2 grid = abs(fract(vec2(hit.x/cell.x*2.,hit.z/1.9))-.5);
    float panel = span.y<1.8 ? step(length(hit.xz-vec2(cell.x*.5,1.8)),.24) : step(grid.x,.24)*step(grid.y,.13);
    seen = vec3(.7);
    glow = panel*5.;
  } else seen = mix(vec3(.16,.17,.19),vec3(.25,.2,.15),step(.6,luck));
  // Desks, chairs and screens stand part of the way back.
  float row = 1.1+other*1.3, back = row/ray.z;
  vec2 cut = vec2(start.x+ray.x*back,start.y+ray.y*back+sill);
  float seat = floor(cut.x/.62), tall = speck(vec2(seat,luck*91.));
  if(back<t && cut.y<(tall>.62 ? 1.18 : tall>.2 ? .76 : .5) && abs(fract(cut.x/.62)-.5)<(tall>.62 ? .32 : .5)){
    hit.z = row;
    glow = 0.;
    seen = tall>.62 ? vec3(.05,.055,.06) : vec3(.3,.21,.13)*(.7+tall);
  }
  float day = coatRooms.y*exp(-hit.z*.42);
  vec3 light = seen*(lamp*mix(vec3(1.,.74,.44),vec3(1.,.9,.76),other)*(1.-.35*abs(hit.z/depth-.5))+day*vec3(.85,.95,1.))+glow*lamp;
  // Fade the furniture out before it is smaller than a pixel.
  light = mix(light,vec3(.62,.46,.29)*lamp+vec3(.14,.133,.12)*coatRooms.y,smoothstep(.12,.5,pixel));
  float blind = fract(luck*13.7)>.62 ? cell.y*(.25+.65*fract(luck*31.)) : 0.;
  float slat = mix(.72+.28*sin(p.y*126.),.72,smoothstep(.006,.02,pixel));
  light = mix(light,vec3(.72,.7,.64)*slat*(coatRooms.y*.9+lamp*.5),step(cell.y-p.y,blind));
  return light*mix(1.,.1,step(1.5,count.y)*step(cell.y-.32,p.y));
}
#endif
`;
/** Wear in a room where no rain falls. */
const indoorWear = `
  // Shoes and bags mark the foot of the walls, hands rub the paint, and the floor loses its shine.
  vec3 sky = mat3(viewMatrix)[1];
  float runs = 0., foot = upright*exp(-max(0.,vPlace.y)*3.6), level = 1.-upright;
  float kicks = smoothstep(.66,.78,haze(vec2(vCoat.x*4.,vPlace.y*31.))*.5+haze(vec2(vCoat.x*11.+7.,vPlace.y*67.))*.5+foot*.14)*smoothstep(.02,.3,foot);
  grime = clamp(wear*(foot*(.25+patchy*.8)+kicks*.55+smoothstep(.45,.85,patchy)*.3+hollow*.4),0.,.75);
  diffuseColor.rgb *= mix(vec3(1.),vec3(.44,.4,.34),grime);
  coatRough = mix(coatRough,.92,min(1.,grime+wear*level*smoothstep(.3,.6,patchy)*.7));
  #ifdef BOX
    if(coat==${surfaces.indexOf("paint")} && grain<.03){
      // Paint chips off the edges first.
      vec2 rim = min(vCoat.zw,vFinish.zw-vCoat.zw);
      float chip = smoothstep(.0,.03,.62*wear-.35-min(rim.x,rim.y)*6.+(haze(field*47.)*.6+haze(field*113.)*.4)*.36);
      diffuseColor.rgb = mix(diffuseColor.rgb,vec3(.3,.27,.23),chip*.8);
      coatRough = mix(coatRough,.95,chip);
    }
  #endif
  if(vPlace.y>3.3 && dot(normalize(vNormal),sky)<-.9){
    // Water from above has dried on the ceiling, and each time it left a rim.
    float damp = cloud(field*.62+13.)+wear*.2-.2;
    float rim = smoothstep(.56,.585,damp)*(.3+.7*(1.-smoothstep(.585,.63,damp)));
    diffuseColor.rgb *= mix(vec3(1.),vec3(.72,.56,.34),rim*min(1.,wear*1.6));
  }
`;
const fragmentColour = `
int coat = int(vFinish.x+.5);
bool glazed = coat==LAYERS-1;
// Car paint under a clear coat: wear has no other use for a 2.
bool lacquer = vFinish.y>1.5 && vFinish.y<2.5;
float wear = lacquer ? 0. : vFinish.y>2.5 ? .2 : max(0.,vFinish.y);
#ifndef INDOORS
  // Rain and dust leave their marks on the best kept building.
  if(coat>=${surfaces.indexOf("brick")} && coat<=${surfaces.indexOf("cladding")} && !lacquer && vFinish.y>=0.) wear = max(wear,.13);
#endif
vec4 entry = coatLayers[coat];
vec2 st = vCoat.xy*entry.x, stx = dFdx(st), sty = dFdy(st);
#if defined(INDOORS) && defined(BOX)
  // Every board and panel is cut from another place of the material.
  st += floor(vShift*coatRepeat[coat].xy)/coatRepeat[coat].xy;
#endif
// Metres in one pixel across the line of sight, and how far the maps have shrunk.
float grain = min(length(dFdx(vCoat.xy)),length(dFdy(vCoat.xy)));
#ifdef BLADES
  // One blade has the colour of the few centimetres around its root.
  grain = .02;
  stx = vec2(grain*entry.x,0.);
  sty = stx.yx;
#endif
float blur = smoothstep(.12,.5,grain*entry.x);
float upright = 1.-smoothstep(.3,.8,abs(dot(normalize(vNormal),mat3(viewMatrix)[1])));
// From the air only the average is left. The last mipmaps would show the grid.
vec4 skin = coatAverage[coat], relief = vec4(.5,.5,glazed ? 1. : .85,.5);
float slot = coatRepeat[coat].w;
if(slot>=0. && blur<1.){
  vec4 farSkin = skin, farRelief = relief;
  #ifdef BLEND
    // Change over between shifted copies along the contours of a slow noise.
    // The shifts are whole bricks or flags, so the joints stay in line.
    float zone = haze(st*.45+float(coat)*17.)*7., turn = floor(zone);
    vec2 repeat = coatRepeat[coat].xy;
    vec2 one = floor(vec2(speck(vec2(turn,3.)),speck(vec2(turn,5.)))*repeat)/repeat;
    vec2 two = floor(vec2(speck(vec2(turn+1.,3.)),speck(vec2(turn+1.,5.)))*repeat)/repeat;
    vec4 a = textureGrad(coatColour,vec3(st+one,slot),stx,sty), b = textureGrad(coatColour,vec3(st+two,slot),stx,sty);
    float over = smoothstep(.3,.7,fract(zone)-dot(a.rgb-b.rgb,vec3(.4)));
    skin = mix(a,b,over);
    relief = mix(textureGrad(coatRelief,vec3(st+one,slot),stx,sty),textureGrad(coatRelief,vec3(st+two,slot),stx,sty),over);
  #else
    skin = textureGrad(coatColour,vec3(st,slot),stx,sty);
    relief = textureGrad(coatRelief,vec3(st,slot),stx,sty);
  #endif
  skin = mix(skin,farSkin,blur);
  relief = mix(relief,farRelief,blur);
}
// Slow drift over metres, off the axes of the walls and roads.
vec2 field = mat2(.79,.61,-.61,.79)*vCoat.xy;
float drift = (cloud(field*.17)-.5)*.8*(1.-smoothstep(.4,1.6,grain))+(haze(field*.063+9.)-.5)*.45;
if(entry.w>1.5) drift += (haze(field.yx*.017)-.5)*.7;
diffuseColor.rgb *= skin.rgb/coatAverage[coat].rgb*(1.+drift*(entry.w>1.5 ? .22 : .16));
// Small shapes that a pixel no longer resolves scatter light like roughness.
float coatRough = max(skin.a+drift*.1,glazed ? 0. : .6*smoothstep(.02,.12,grain)), coatMetal = 0.;
vec4 pieces = coatPieces[coat];
if(pieces.w>0.){
  // No two bricks, flags or tiles came out of the kiln or the quarry alike.
  vec2 at = st*pieces.xy;
  at.x += pieces.z*mod(floor(at.y),2.);
  vec2 id = floor(at), size = 1./(entry.x*pieces.xy);
  float seen = 1.-smoothstep(.25,.8,grain/min(size.x,size.y)), odd = speck(id+31.);
  vec3 luck = vec3(speck(id),speck(id.yx+57.),speck(id+113.))-.5;
  diffuseColor.rgb *= 1.+pieces.w*seen*(luck.x*1.3+(odd>.93 ? -.6 : odd<.06 ? .5 : 0.)+luck.yxz*vec3(.2,.06,-.26));
  #ifdef PLAIN
    // Without maps at least the joints show.
    vec2 rim = (.5-abs(fract(at)-.5))*size;
    diffuseColor.rgb *= 1.+(coat==${surfaces.indexOf("brick")} ? .7 : -.5)*max(stroke(rim.x,.006,grain),stroke(rim.y,.006,grain));
  #endif
}
#ifndef INDOORS
  if(coat==${surfaces.indexOf("asphalt")}) asphalt(diffuseColor.rgb,coatRough,vCoat.xy,grain);
  if(entry.w>2.5) turf(diffuseColor.rgb,field,vCoat.xy,grain);
  #if defined(BOX) && !defined(MARK)
    if((entry.w>2.5 || coat==${surfaces.indexOf("paving")}) && vFinish.w<.35 && upright>.5){
      // Grass stands against the cut edge of turf and paving, with some soil above it.
      float reed = haze(vec2(vCoat.x*90.,3.)), top = vFinish.w-vCoat.w-.012-.03*reed-.03*haze(vec2(vCoat.x*9.,7.));
      diffuseColor.rgb = mix(mix(diffuseColor.rgb,vec3(.09,.08,.055),.6),vec3(.13,.19,.058)*(.75+.5*reed),clamp(.5+top/max(grain,.004),0.,1.));
    } else if(coat==${surfaces.indexOf("paving")}){
      // Moss, soil and grass creep over the border of the flags.
      vec2 rim = min(vCoat.zw,vFinish.zw-vCoat.zw);
      // With several samples in a pixel, its middle can lie outside the slab. There the shade would grow without end.
      float border = max(0.,min(rim.x,rim.y)), creep = border-.002-.03*pow(haze(field*2.3),3.)-(haze(field*37.)-.35)*.014-(haze(field*131.)-.5)*.008;
      diffuseColor.rgb *= 1.-.35*exp(-border*26.)*min(1.,.05/grain);
      diffuseColor.rgb = mix(diffuseColor.rgb,vec3(.07,.075,.036)*(.7+.6*haze(field*83.)),.8*clamp(.5-creep/max(grain,.006),0.,1.)*min(1.,.03/grain));
    }
  #endif
#endif
#ifdef MARK
  if(coat==0){
    // Tyres rub the paint off the high grains of the road first. It gets thin before it is gone.
    float fine = 1.-smoothstep(.01,.05,grain), left = cloud(field*1.3+3.)*.5+.25+((haze(field*21.)-.5)*.34+(haze(field*67.)-.5)*.3)*fine-wear*.72;
    if(left<0.) discard;
    diffuseColor.rgb = mix(vec3(.13,.13,.125),diffuseColor.rgb,.35+.65*smoothstep(0.,.14,left));
  }
  wear *= .35;
#endif
#ifdef LAND
  farmland(diffuseColor.rgb,vPlace.xz,grain);
#endif
#ifdef USE_ENVMAP
  coatMetal = entry.z;
#endif
if(lacquer) coatRough = .07+.35*smoothstep(.02,.2,grain);
#ifdef INDOORS
  // The floor is sealed, and somebody mops it.
  if(coat==${surfaces.indexOf("rubber")}) coatRough = .2+.2*skin.a*smoothstep(.25,.75,cloud(field*1.1+4.));
#endif

// Weather: splashed dirt near the ground, stains below the top edge, rust on
// metal and bare patches in grass.
float grime = 0.;
if(wear>0.){
  float patchy = cloud(field*1.7), hollow = 1.-relief.a;
  #ifdef INDOORS
${indoorWear}
  #else
  float splash = upright*smoothstep(1.1,0.,vPlace.y+(patchy-.5)*1.8);
  float runs = upright*smoothstep(.5,.95,haze(vec2(vCoat.x*7.,vPlace.y*.3))*.55+haze(vec2(vCoat.x*19.,vPlace.y*.5))*.45)*exp(-max(0.,vPlace.w)*.6);
  grime = clamp(wear*(splash+runs*1.7+smoothstep(.45,.8,patchy)*.55+hollow*.35),0.,.85);
  if(glazed) grime *= .3;
  diffuseColor.rgb *= mix(vec3(1.),vec3(.36,.31,.23),grime);
  coatRough = mix(coatRough,glazed ? .3 : .95,grime);
  #endif
  if(entry.w>2.5) diffuseColor.rgb = mix(diffuseColor.rgb,vec3(.17,.16,.065)*(.7+hollow*.6),wear*smoothstep(.2,.8,cloud(field*.35)+(patchy-.5)*.5));
  if(entry.z>.1 && vFinish.y>0.){
    // Rust gathers in some places, first along the edges.
    float flakes = cloud(field.yx*4.3)+(cloud(field*.5+30.)-.5)*1.1+runs*.12+.1*exp(-max(0.,vPlace.w)*5.), from = .94-wear*.46;
    // From the air the flakes are smaller than a pixel and melt into a stain.
    float rust = smoothstep(from,from+.16+grain*2.,flakes);
    diffuseColor.rgb = mix(diffuseColor.rgb,mix(vec3(.15,.055,.02),vec3(.06,.028,.016),patchy),rust*.9);
    coatRough = mix(coatRough,.92,rust);
    coatMetal *= 1.-max(rust,grime);
  }
}
#ifdef PRINT
  // Letters stay sharp up close although their map is small. The weave under them still shows.
  vec2 cell = vec2(mod(vCell,8.),3.-floor(vCell/8.)), inCell = vPrint*vec2(.125,.25), ix = dFdx(inCell), iy = dFdy(inCell);
  float ink = textureGrad(printMap,cell*vec2(.125,.25)+inCell,ix,iy).r;
  ink = clamp((ink-.5)/max(fwidth(ink),.02)+.5,0.,1.)*step(max(abs(vPrint.x-.5),abs(vPrint.y-.5)),.5);
  diffuseColor.rgb = mix(diffuseColor.rgb,printTone,ink);
  coatRough = mix(coatRough,.5,ink);
#endif
diffuseColor.rgb = min(diffuseColor.rgb,vec3(.92));
`;
const fragmentNormal = `
// What is left of the relief far away would show as patches in a low sun.
vec2 slope = (relief.rg*2.-1.)*entry.y*(1.-smoothstep(.04,.16,grain));
// No two panes stand quite in one plane, and none is quite flat.
if(glazed) slope = (vec2(speck(floor((vCoat.xy-vCoat.zw)*1.371+.213)),speck(floor((vCoat.yx-vCoat.wz)*1.371+7.213)))-.5)*.022
  +(vec2(haze(vCoat.xy*.8),haze(vCoat.yx*.8+31.))-.5)*.012;
if(lacquer) slope *= .06;
#if !defined(INDOORS) && !defined(BOX) && !defined(BLADES) && !defined(LAND)
  // Cloth hangs in soft folds. The room has cloth with folds of its own.
  if(coat==${surfaces.indexOf("fabric")} && grain<.02)
    slope += (folds(vCoat.xy)-vec2(folds(vCoat.xy+vec2(.006,0.)),folds(vCoat.xy+vec2(0.,.006))))/.006*(1.-smoothstep(.006,.02,grain));
#endif
#ifdef BOX
  // No real edge is sharp: the last millimetres of a face turn to the next one and catch the light.
  float edge = min(coatRepeat[coat].z,.2*min(vFinish.z,vFinish.w));
  if(edge>0. && grain<edge*2.5){
    vec2 turn = (smoothstep(-edge,0.,vCoat.zw-vFinish.zw)+smoothstep(0.,edge,vCoat.zw)-1.)*.8*(1.-smoothstep(edge*.7,edge*2.5,grain));
    normal = normalize(normal+vAcross*turn.x+cross(normal,vAcross)*turn.y);
  }
  vec3 along = normalize(vAlong-normal*dot(vAlong,normal)), rise = cross(normal,along);
#elif defined(BLADES)
  // The light on the ground is right for the grass that grows there.
  slope = vec2(0.);
  vec3 along = vec3(0.), rise = along;
#else
  vec3 px = dFdx(-vViewPosition), py = dFdy(-vViewPosition), ax = cross(py,normal), ay = cross(normal,px);
  vec2 ux = dFdx(vCoat.xy), uy = dFdy(vCoat.xy);
  vec3 along = ax*ux.x+ay*uy.x, rise = ax*ux.y+ay*uy.y;
  float unit = inversesqrt(max(max(dot(along,along),dot(rise,rise)),1e-20));
  along *= unit;
  rise *= unit;
#endif
normal = normalize(along*slope.x+rise*slope.y+normal*sqrt(max(.04,1.-dot(slope,slope))));
`;
const fragmentGlass = `
// A lamp carries its strength as negative wear.
totalEmissiveRadiance += diffuseColor.rgb*max(0.,-vFinish.y)*coatRooms.z;
#if defined(INDOORS) && defined(BOX)
  // The plate in front of a lamp has fine prisms and gets darker towards its frame.
  vec2 plate = min(vCoat.zw,vFinish.zw-vCoat.zw), prism = sin(vCoat.xy*420.);
  totalEmissiveRadiance *= (.7+.3*smoothstep(0.,.07,min(plate.x,plate.y)))*(1.+.09*prism.x*prism.y*smoothstep(.012,.003,grain));
#endif
if(glazed){
  vec3 eye = normalize(vViewPosition);
  float mirror = .14+.86*pow(1.-saturate(dot(normal,eye)),5.);
  vec3 tint = diffuseColor.rgb, inside = vec3(0.);
  diffuseColor.rgb *= .6;
  #ifdef ROOMS
    if(upright>.5 && min(vFinish.z,vFinish.w)>1.2){
      vec3 ray = vec3(-dot(eye,along),-dot(eye,rise),dot(eye,normal));
      vec2 rim = min(vCoat.zw,vFinish.zw-vCoat.zw);
      float pixel = max(length(fwidth(vCoat.zw)),1e-4);
      inside = lookInside(vCoat.zw,vFinish.zw,ray,floor((vCoat.xy-vCoat.zw)*1.371+.213),pixel)*mix(vec3(.8),tint/max(.02,max(tint.r,max(tint.g,tint.b))),.3);
      inside *= smoothstep(.02,.02+max(pixel,.01),min(rim.x,rim.y));
      diffuseColor.rgb = vec3(.012);
    }
  #else
    // Plain light in some of the rooms is enough to tell that somebody is in.
    if(upright>.5 && min(vFinish.z,vFinish.w)>1.2){
      vec2 room = vCoat.zw/vec2(3.7,3.4);
      inside = vec3(.3,.2,.1)*coatRooms.x*step(.38,speck(floor(room)*7.+floor((vCoat.xy-vCoat.zw)*1.371+.213)))*(.45+.55*fract(room.y));
    }
  #endif
  #if !defined(USE_ENVMAP) && NUM_HEMI_LIGHTS>0
    // Without a sky map the pane still mirrors the sky over a darker horizon.
    float height = dot(reflect(-eye,normal),mat3(viewMatrix)[1]);
    inside += mix(hemisphereLights[0].groundColor*.1,hemisphereLights[0].skyColor*.45,smoothstep(-.05,.3,height))*mirror;
  #endif
  totalEmissiveRadiance += inside*(1.-mirror)*(1.-grime);
}
`;

// x: maps per metre, y: relief, z: metalness, w: 1 grain, 2 ground, 3 turf.
const layerInfo = surfaces.map((name) => {
  const { metres, relief, metalness, lie }: Layer = layers[name];
  return new T.Vector4(1 / metres, relief, metalness, lie ? ["grain", "ground", "turf"].indexOf(lie) + 1 : 0);
});
const averages = surfaces.map((name) => new T.Vector4(...layers[name].albedo, layers[name].roughness));
const pieces = surfaces.map((name) => {
  const { pieces = [1, 1, 0, 0] }: Layer = layers[name];
  return new T.Vector4(...pieces);
});
const repeats = (kinds: readonly Mapped[]) =>
  surfaces.map((name) => {
    const { repeat, edge = 0 }: Layer = layers[name];
    return new T.Vector4(...repeat, edge, kinds.indexOf(name as Mapped));
  });

function arrayTexture(data: Uint8Array, size: number, srgb: boolean, anisotropy: number) {
  const map = new T.DataArrayTexture(data, size, size, data.length / (size * size * 4));
  map.wrapS = map.wrapT = T.RepeatWrapping;
  map.magFilter = T.LinearFilter;
  map.minFilter = T.LinearMipmapLinearFilter;
  map.generateMipmaps = true;
  map.anisotropy = anisotropy;
  if (srgb) map.colorSpace = T.SRGBColorSpace;
  map.needsUpdate = true;
  return map;
}

// The painted pixels outlive a viewer. Reopening the estate only uploads them.
type Pixels = { colour: Uint8Array; relief: Uint8Array };
const painted = new Map<string, Promise<Pixels>>();
async function paint(size: number, kinds: readonly Mapped[]): Promise<Pixels> {
  const layer = size * size * 4,
    colour = new Uint8Array(layer * kinds.length),
    relief = new Uint8Array(layer * kinds.length);
  const queue = kinds.map((surface, index) => ({ surface, index }));
  const crew: Worker[] = [];
  try {
    for (let i = Math.min(4, Math.max(1, navigator.hardwareConcurrency - 1)); i > 0; i--)
      crew.push(new Worker(new URL("./generator.worker.ts", import.meta.url), { type: "module" }));
    const ask = (worker: Worker, surface: Mapped) =>
      new Promise<Pixels>((resolve, reject) => {
        worker.onmessage = (e: MessageEvent<Pixels>) => resolve(e.data);
        worker.onerror = () => reject(new Error("Surface maps unavailable"));
        worker.postMessage({ surface, size });
      });
    await Promise.all(
      crew.map(async (worker) => {
        for (let job = queue.shift(); job; job = queue.shift()) {
          const maps = await ask(worker, job.surface);
          colour.set(maps.colour, layer * job.index);
          relief.set(maps.relief, layer * job.index);
        }
      }),
    );
  } finally {
    crew.forEach((worker) => worker.terminate());
  }
  return { colour, relief };
}

/** The two texture arrays for one renderer. */
async function loadMaps({ maps: size, anisotropy }: Spend, kinds: readonly Mapped[]) {
  const key = size + " " + kinds;
  if (!painted.has(key)) painted.set(key, paint(size, kinds));
  try {
    const { colour, relief } = await painted.get(key)!;
    return { colour: arrayTexture(colour, size, true, anisotropy), relief: arrayTexture(relief, size, false, anisotropy) };
  } catch (error) {
    painted.delete(key);
    throw error;
  }
}

/** One texel per layer: the shader then shows exactly the colour that the box asks for. */
function plainMaps(kinds: readonly Mapped[]) {
  const srgb = new T.Color();
  const colour = kinds.flatMap((name) => {
    const [r, g, b] = srgb
      .setRGB(...layers[name].albedo)
      .convertLinearToSRGB()
      .toArray();
    return [r * 255, g * 255, b * 255, layers[name].roughness * 255].map(Math.round);
  });
  return {
    colour: arrayTexture(Uint8Array.from(colour), 1, true, 1),
    relief: arrayTexture(Uint8Array.from(kinds.flatMap(() => [128, 128, 255, 128])), 1, false, 1),
  };
}

export type Palette = ReturnType<typeof palette>;

/** What the materials need to know of a budget. `maps` is the side of a surface map in pixels, 0 for plain colours. */
type Spend = Pick<EstateBudget, "blend" | "rooms" | "near"> & { maps: number; anisotropy: number };

/**
 * The estate's materials, shared by every mesh of one viewer. They live until the viewer closes, so a scene must not dispose them.
 */
export function palette(
  budget: Spend,
  changed: () => void,
  {
    kinds = mapped,
    fields = farm.start,
    sand = 0,
    scale = 1,
  }: {
    /** The surfaces that get maps. Any other surface keeps its average colour. */
    kinds?: readonly Mapped[];
    /** Distance from the middle at which the farmland begins. */
    fields?: number;
    /** Share of the farmland that is bare sand. */
    sand?: number;
    /** Metres of the scene for one metre of what is built, so that a model has bricks of its own size. */
    scale?: number;
  } = {},
) {
  let maps = plainMaps(kinds),
    disposed = false;
  const uniforms = {
    coatColour: { value: maps.colour },
    coatRelief: { value: maps.relief },
    coatLayers: { value: layerInfo },
    coatAverage: { value: averages },
    coatRepeat: { value: repeats(kinds) },
    coatPieces: { value: pieces },
    /** Strength of the lamps and of the daylight in the rooms behind windows, and of the lamps outside. */
    coatRooms: { value: new T.Vector3(0.15, 0.13, 0) },
    coatFields: { value: new T.Vector4(fields, sand, 0, 0) },
  };
  type Own = NonNullable<T.ShaderMaterialParameters["uniforms"]>;
  /** `head` and `body` place the vertices of the blades of grass, and `own` are their uniforms. */
  function material(
    kind: "BOX" | "MARK" | "SOLID" | "LAND" | "BLADES" | "PRINT",
    head = "",
    body = "#include <begin_vertex>",
    own: Own = {},
    indoors = false,
  ) {
    const m = new T.MeshStandardMaterial({
      vertexColors: kind !== "BOX" && kind !== "MARK",
      side: kind === "BLADES" ? T.DoubleSide : T.FrontSide,
    });
    const defines = {
      STANDARD: "",
      LAYERS: surfaces.length,
      SCALE: (kind === "LAND" || kind === "BLADES" ? 1 : scale).toFixed(3),
      GLAZED: "",
      [kind]: "",
      ...(kind === "MARK" && { BOX: "" }),
      ...(indoors && { INDOORS: "" }),
      ...(!budget.maps && { PLAIN: "" }),
      ...(budget.blend && !indoors && { BLEND: "" }),
      ...(budget.rooms && !indoors && kind !== "BLADES" && { ROOMS: "" }),
    };
    Object.assign(m, { defines });
    m.userData.shared = true;
    m.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, uniforms, own);
      shader.vertexShader =
        head +
        vertexHead +
        shader.vertexShader
          .replace("#include <begin_vertex>", body)
          .replace("#include <project_vertex>", "#include <project_vertex>\n" + vertexBody);
      if (kind === "BLADES")
        shader.fragmentShader = shader.fragmentShader.replace(
          "#include <normal_fragment_begin>",
          "vec3 normal = normalize(vNormal), nonPerturbedNormal = normal;",
        );
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", "#include <common>\n" + fragmentHead)
        .replace("#include <color_fragment>", "#include <color_fragment>\n" + fragmentColour)
        .replace("#include <roughnessmap_fragment>", "float roughnessFactor = clamp(coatRough,.04,1.);")
        .replace("#include <metalnessmap_fragment>", "float metalnessFactor = coatMetal;")
        .replace("#include <normal_fragment_maps>", fragmentNormal)
        .replace("#include <emissivemap_fragment>", fragmentGlass)
        .replace(
          "#include <lights_physical_fragment>",
          "#include <lights_physical_fragment>\nif(glazed) material.specularColor = vec3(.14);",
        )
        .replace(
          "#include <aomap_fragment>",
          `reflectedLight.directDiffuse *= mix(1.,relief.b,.45);
          reflectedLight.indirectDiffuse *= relief.b;
          reflectedLight.indirectSpecular *= computeSpecularOcclusion(saturate(dot(geometryNormal,geometryViewDir)),relief.b,material.roughness);`,
        );
    };
    return m;
  }
  const box = material("BOX"),
    solid = material("SOLID"),
    land = material("LAND"),
    marks = material("MARK");
  // Paint lies on the road, however far away the eye is.
  Object.assign(marks, { polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -8 });
  function swap(next: typeof maps) {
    maps.colour.dispose();
    maps.relief.dispose();
    maps = next;
    uniforms.coatColour.value = maps.colour;
    uniforms.coatRelief.value = maps.relief;
  }
  if (budget.maps)
    loadMaps(budget, kinds).then(
      (next) => {
        if (disposed) return;
        swap(next);
        changed();
      },
      (error) => console.warn("Using plain estate surfaces", error),
    );
  return {
    /** Instanced boxes of a `Structure`. */
    box,
    /** The same for paint on a road, see `Structure.mark`. */
    marks,
    /** Metres to which small parts are drawn. */
    near: budget.near,
    /** Any other geometry that went through `coat`. */
    solid,
    /** The ground of the whole country, prepared like any `solid`. */
    land,
    /** Grass that stands on the lawns. The caller disposes it. */
    blades: (head: string, body: string, own: Own) => material("BLADES", head, body, own),
    /**
     * The same surfaces for a room that brings its own light. No rain falls in there, and the strength of its lamps is `coatRooms.z` of `own`.
     * `print` is a `solid` with letters on it: `own.printMap` has eight by four cells, and the attribute `print` holds place and number of a cell.
     * The caller disposes them.
     */
    indoors(own: Own) {
      const [box, solid, print] = (["BOX", "SOLID", "PRINT"] as const).map((kind) => {
        const m = material(kind, "", undefined, own, true);
        m.userData.shared = false;
        return m;
      });
      return { box, solid, print };
    },
    rooms: uniforms.coatRooms.value,
    fields: uniforms.coatFields.value,
    dispose() {
      disposed = true;
      box.dispose();
      solid.dispose();
      land.dispose();
      marks.dispose();
      maps.colour.dispose();
      maps.relief.dispose();
    },
  };
}

/** Give this as `wear` to paint that has a clear coat, like that of a car. */
export const lacquer = 2;
/** Give this as `wear` to an asphalt box that is a road. It has two lanes along its longer side. */
export const traffic = 3;

/** Prepare a mesh for `palette.solid`. Its `uv` must be in metres, with `v` up the wall or along the grain. */
export function coat(geometry: T.BufferGeometry, surface: Surface, colour: T.ColorRepresentation, wear = 0) {
  const { count } = geometry.attributes.position,
    { r, g, b } = new T.Color(colour),
    kind = surfaces.indexOf(surface),
    tones = new Float32Array(count * 3),
    finishes = new Float32Array(count * 2);
  for (let i = 0; i < count; i++) {
    tones[i * 3] = r;
    tones[i * 3 + 1] = g;
    tones[i * 3 + 2] = b;
    finishes[i * 2] = kind;
    finishes[i * 2 + 1] = wear;
  }
  geometry.setAttribute("color", new T.BufferAttribute(tones, 3));
  geometry.setAttribute("finish", new T.BufferAttribute(finishes, 2));
  return geometry;
}
