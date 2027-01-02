import { kitCut, KIT_PATTERNS, type KitDetails, type KitPattern } from "../../../../components/kitDesign";

// The club's design on a 3D player. Patterns are drawn in the bind pose, in
// metres from the pelvis, as the distance to the edge of a shape: that keeps
// them sharp from close by, and gives room for a thin line around them.

/** Places in `kitColours`. The first eight are older than the details of a kit. */
export const INK = {
  shirt: 0, pattern: 1, trim: 2, shorts: 3, socks: 4, boot: 5, sole: 6, glove: 7,
  sleeves: 8, cuffs: 9, sides: 10, piping: 11, shortsTrim: 12, socksTrim: 13, collar: 14, edge: 15,
} as const;
export const INKS = 16;

const COLLARS = ["crew", "v_neck", "v_insert", "polo", "stand"];
const SHORTS = ["piping", "plain", "panel", "hem"];
const SOCKS = ["bands", "plain", "hoops", "top", "calf"];

/** What the shader has to know of a kit, beside its two colours. */
export function kitUniforms(shirt: string, trim: string, pattern: KitPattern, details?: KitDetails) {
  const cut = kitCut(shirt, trim, pattern, details);
  return {
    cut,
    pattern: KIT_PATTERNS.indexOf(cut.pattern),
    colours: {
      [INK.pattern]: cut.patternColour, [INK.sleeves]: cut.sleeves ?? shirt, [INK.cuffs]: cut.cuffs ?? shirt, [INK.sides]: cut.sides ?? shirt,
      [INK.piping]: cut.piping ?? shirt, [INK.shortsTrim]: cut.shortsTrim, [INK.socksTrim]: cut.socksTrim, [INK.collar]: cut.collarColour,
      [INK.edge]: cut.edge ?? shirt,
    } as Record<number, string>,
    /** 1 where the sleeves, the sides and the edge of the pattern have a colour of their own, and where the back has no pattern. */
    own: [Number(!!cut.sleeves), Number(!!cut.sides), Number(!!cut.edge), Number(cut.plainBack)] as const,
    /** Whether there are cuffs, how clear the piping is, and the kinds of shorts and socks. */
    sewn: [
      Number(!!cut.cuffs),
      // The usual line along the seams is a hint of colour, a chosen one is meant to be seen.
      cut.piping ? (details?.piping ? 0.9 : 0.36) : 0,
      SHORTS.indexOf(cut.shortsStyle),
      SOCKS.indexOf(cut.socksStyle),
    ] as const,
    collar: COLLARS.indexOf(cut.collar),
  };
}

export const kitPattern = /* glsl */ `
      uniform vec4 kitOwn, kitSewn;
      uniform float collarKind;
      // How far x is from the nearest multiple of a length.
      float wave(float x, float every){return abs(fract(x/every+.5)-.5)*every;}
      // The seam between the front and the back of the shirt, or between either and the panel at the side.
      float flankAt(vec3 b){return abs(b.z-.015)-(.036+.038*smoothstep(.21,.36,b.y));}
      // Cloth with the club's pattern on it.
      vec3 patterned(vec3 ground, vec3 b, float sleeve){
        float p=kitStyle.x;
        if(p<.5)return ground;
        float ax=abs(b.x), none=1.;
        bool arm=sleeve>.5;
        vec3 pixel=fwidth(b);
        float w=.0002+.5*length(vec2(arm?pixel.z:pixel.x,pixel.y));
        // Round an arm the cloth runs from front to back.
        vec2 at=vec2(arm?b.z-.018:b.x,b.y);
        float d=none, fine=1.;
        if(p<1.5)d=arm?none:wave(b.x,.12)-.03;
        else if(p<2.5)d=wave(b.y-.095,.14)-.0316;
        else if(p<3.5)d=arm?b.x:-b.x;
        else if(p<4.5)d=arm?none:(abs(b.y-.47+(b.x+.2)*1.05)-.05)*.69;
        else if(p<5.5)d=arm?none:max((abs(b.y-.34+ax*.7)-.026)*.82,ax-.2);
        else if(p<6.5){d=arm?none:wave(b.x,.055)-.0035;fine=min(1.,.0045/w);}
        else if(p<8.5)d=arm?none:wave(b.x-.1,.2)-.05;
        else if(p<9.5)d=arm?none:ax-.075;
        else if(p<10.5)d=arm?none:abs(b.y-.258)-.064;
        else if(p<11.5)d=arm?b.x:min(ax,abs(b.y-.25))*(b.x*(b.y-.25)>0.?-1.:1.);
        else if(p<12.5){
          vec2 c=vec2(wave(at.x-.0325,.13),wave(at.y-.02,.13))-.0325;
          d=min(abs(c.x),abs(c.y))*(c.x*c.y>0.?1.:-1.);
        }else if(p<13.5)d=(wave(at.x,.1)/.05+wave(at.y-.018,.16)/.08-1.)*.0424;
        else if(p<14.5)d=wave(at.x*.64+at.y*.77,.11)-.026;
        else if(p<15.5)d=(wave(at.y+wave(at.x,.09)*.9-.02,.115)-.026)*.74;
        else if(p<16.5)d=.318-b.y;
        else return mix(ground,kitColours[1],smoothstep(.37,.03,b.y));
        // A plain back begins halfway round the side, and a little behind the top of the shoulder.
        float behind=arm?0.:smoothstep(-w,w,.015-b.z-.03*smoothstep(.38,.5,b.y));
        float shown=fine*(1.-kitOwn.w*behind);
        float line=kitOwn.z*(1.-smoothstep(.0045-w,.0045+w,d))*min(1.,.0045/w);
        vec3 col=mix(ground,kitColours[${INK.edge}],line*shown);
        return mix(col,kitColours[1],(1.-smoothstep(-w,w,d))*shown);
      }
      // The shirt without what is printed on it.
      vec3 shirtCloth(vec3 b, float sleeve){
        vec3 col=patterned(kitColours[0],b,sleeve);
        float w=.0002+.5*length(fwidth(b));
        // The panels below the arms, between the seams that run down from there.
        float panel=kitOwn.y*(1.-sleeve)*(1.-smoothstep(-w,w,flankAt(b)))*(1.-smoothstep(-w,w,b.y-.352))*step(.09,abs(b.x));
        col=mix(col,kitColours[${INK.sides}],panel);
        return mix(col,kitColours[${INK.sleeves}],kitOwn.x*sleeve);
      }
      // What is sewn into the front of the neck: an inserted V, or the buttons of a polo shirt.
      vec3 placket(vec3 col, vec3 b){
        float w=.0002+.5*length(fwidth(b)), ax=abs(b.x);
        if(collarKind>1.5&&collarKind<2.5){
          float d=(ax-(b.y-.402)/2.05)*.9;
          col=mix(col,kitColours[${INK.collar}],1.-smoothstep(-w,w,d));
          col*=1.-.30*stripe(d,.0009)*step(.39,b.y);
        }else if(collarKind>2.5&&collarKind<3.5&&b.y>.398&&b.y<.462&&ax<.016){
          float line=max(stripe(ax-.0115,.0006)*step(.404,b.y),stripe(b.y-.404,.0006)*step(ax,.0115));
          col*=1.-.34*line;
          float button=length(vec2(b.x,b.y-.421));
          col=mix(col,vec3(.80,.79,.76),1.-smoothstep(.0044-w,.0044+w,button));
          col*=1.-.45*stripe(button-.0046,.0006)-.6*(1.-smoothstep(.0006-w,.0006+w,abs(length(vec2(ax,b.y-.421))-.0012)));
        }
        return col;
      }
      // The line down the side of the shorts, or what they have instead.
      vec3 shortsCloth(vec3 b, float edge, float ax){
        vec3 col=kitColours[3], trim=kitColours[${INK.shortsTrim}];
        float kind=kitSewn.z, seam=b.z-.016-.024*sin(b.y*8.), side=smoothstep(.135,.168,ax);
        float w=.0002+.5*length(fwidth(b));
        if(kind<.5){
          col=mix(col,trim,side*max(stripe(seam,.006),stripe(seam+.014,.0018)));
          col=mix(col,trim,stripe(edge-.36,.05)*smoothstep(.067,.156,ax));
        }else if(kind>1.5&&kind<2.5){
          float wide=.020+.017*smoothstep(.0,-.27,b.y);
          col=mix(col,trim,step(.1,ax)*(1.-smoothstep(-w,w,abs(seam)-wide)));
        }else if(kind>2.5)col=mix(col,trim,1.-smoothstep(.62-20.*w,.62+20.*w,edge));
        return col;
      }
      vec3 sockCloth(vec3 b, float down){
        vec3 col=kitColours[4], trim=kitColours[${INK.socksTrim}];
        float kind=kitSewn.w, w=.0002+.5*length(fwidth(b));
        float much=0.;
        if(kind<.5)much=max(stripe(down-.016,.0055),stripe(down-.035,.0055));
        else if(kind<1.5)much=0.;
        else if(kind<2.5)much=1.-smoothstep(-w,w,wave(b.y+.52,.076)-.019);
        else if(kind<3.5)much=1.-smoothstep(.042-w,.042+w,down);
        else much=1.-smoothstep(-w,w,abs(b.y+.622)-.036);
        return mix(col,trim,much);
      }
`;
