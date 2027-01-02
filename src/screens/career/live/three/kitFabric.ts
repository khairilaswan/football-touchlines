// Garment construction is shared by the colour and shadow passes. All distances
// use the original cut of the kit in metres, before the skeleton bends it.
export const kitParameters = `
      uniform vec4 fit;
      uniform vec2 over;
      uniform float tracksuit, longSleeves, armband;
      // Height of the bench that he sits on, or far below him.
      uniform float benchTop;
      // Per side: arm swing, elevation, thigh swing and knee flex.
      // Lag stores the response of the shirt, sleeve and shorts respectively.
      uniform vec4 rightPull, leftPull, rightLag, leftLag, torsoPull;
      // Cover on the skin: 1 on the forearms in long sleeves or a tracksuit,
      // 2 on the legs in a tracksuit.
      float suitOn(vec3 b, float part, float hand){
        if(max(tracksuit,longSleeves)<.5||part>.5||hand>.5)return 0.;
        if(abs(b.x)>.13&&b.y<.42&&b.y>-.067)return 1.;
        return tracksuit>.5&&b.y<-.02&&abs(b.x)<.19?2.:0.;
      }
      // The captain's armband, on the left sleeve below the badge.
      float bandOn(vec3 b, float part, float sleeve){
        return armband*step(.5,part)*step(part,1.5)*step(.5,sleeve)*step(.13,b.x);
      }
`;

const cut = `
      // Tracksuit sleeves and trousers sit a little off the skin and socks.
      // Trousers hang loose from the shorts hem and narrow to the ankle;
      // a long sleeve carries on from inside the shirt's own short one.
      float suitPart=suitOn(position,part,detail.y);
      float loose=mix(.012,.024,smoothstep(-.83,-.34,position.y));
      float socks=step(2.5,part)*step(part,3.5);
      // Socks already sit about 7 mm proud of the skin.
      float suit=suitPart<.5?tracksuit*socks*max(loose-.0075,.003):
        suitPart<1.5?mix(.005,.012,smoothstep(-.03,.10,position.y))*(1.-smoothstep(.292,.318,position.y)):loose;
      transformed+=normal*suit;
      // No cuff above the elbow: draw the short sleeve in, until the long one comes out of it.
      float hem=max(tracksuit,longSleeves)*step(.5,part)*step(part,1.5)*smoothstep(.45,.55,detail.y)*(1.-smoothstep(.272,.312,position.y));
      transformed-=normal*.010*hem;
      if(part>.5&&part<2.5){
        // A tight fit is shorter, but skin must not come through at its hems.
        // A loose short sleeve has to fit inside the long one too.
        float shorts=step(1.5,part);
        vec2 middle=mix(vec2(.197,.022),vec2(.112,.012),shorts)*vec2(sign(position.x),1.);
        float room=mix(.007*max(0.,-fit.x)*detail.y*(1.-smoothstep(.29,.35,position.y))-.013*max(0.,fit.x)*hem,.007*max(0.,-fit.y)*(1.-smoothstep(-.20,-.12,position.y)),shorts);
        transformed.xz+=normalize(position.xz-middle)*room;
        // The waistband stays inside the shirt when a player lunges or bends.
        transformed.xz-=(transformed.xz-vec2(0.,.02))*.19*shorts*(1.-tracksuit)*smoothstep(.024,.068,position.y);
      }
      // Whatever lies underneath is drawn in, or it would come through the
      // coarser cloth of a distant player.
      if(tracksuit<.5&&position.y<-.15&&abs(position.x)<.25){
        float hemline=-.306-.032*fit.y;
        // A bent knee pushes the shin through the front of a sock that ends below it.
        float covered=part<.5?.006*(1.-detail.y)*max(max(smoothstep(hemline+.004,hemline+.022,position.y),
            over.x*smoothstep(-.368,-.378,position.y)),2.3*(1.-abs(over.x))*smoothstep(-.472,-.490,position.y)):
          part>2.5&&part<3.5?.004*over.y*(1.-detail.y)*smoothstep(-.822,-.830,position.y):0.;
        transformed-=normal*covered;
      }
      // So is the upper arm inside a sleeve that lies on it when the arm is raised.
      if(part<.5&&detail.y<.5&&abs(position.x)>.13)transformed-=normal*.007*smoothstep(.292,.314,position.y)*(1.-smoothstep(.44,.48,position.y));
      // And the slope of the neck under the shirt, beside the collar.
      if(part<.5&&position.y>.44&&position.y<.565)transformed-=normal*.009*smoothstep(.058,.078,abs(position.x))*(1.-smoothstep(.13,.17,abs(position.x)));
      transformed+=normal*.004*bandOn(position,part,detail.y)*step(abs(position.y-.335),.024);
      // Trousers are the shorts, the thighs and the socks in one: draw all three
      // to one round leg, and let each go under the next where they meet.
      if(tracksuit>.5&&(suitPart>1.5||socks>.5||(part>1.5&&part<2.5))){
        float calf=1.-smoothstep(-.78,-.46,position.y);
        float seat=smoothstep(-.45,-.29,position.y); // as wide as the shorts at the top
        vec2 centre=vec2(sign(position.x)*(.11+.01*calf-.018*seat),.014*seat-.022*calf);
        vec2 dir=normalize(transformed.xz-centre+vec2(.0001));
        float ankle=1.-smoothstep(-.87,-.64,position.y);
        vec2 radius=mix(vec2(.084,.096)+.010*seat,vec2(.053,.056),ankle);
        float under=part>1.5&&part<2.5?smoothstep(-.268,-.298,position.y):
          socks>.5?smoothstep(-.505,-.480,position.y):max(smoothstep(-.505,-.525,position.y),smoothstep(-.285,-.262,position.y));
        float amount=socks>.5||suitPart>1.5?.80*smoothstep(-.91,-.84,position.y):smoothstep(-.20,-.29,position.y);
        transformed.xz=mix(transformed.xz,centre+dir*radius,amount)-dir*.007*under;
      }
      // A rolled binding stands off the fabric. Pin it where the long sleeve
      // continues through the short sleeve and where the joggers join.
      if(part>.5&&part<2.5){
        float bound=part<1.5?1.-max(tracksuit,longSleeves)*detail.y:1.-tracksuit;
        float rim=(1.-smoothstep(.06,.30,detail.x))*bound;
        transformed+=normal*rim*.0024;
        // Work radially from the underlying body, so split vertices along
        // UV seams move together. Anchor the neck, armpit and hip openings.
        float x=position.x, y=position.y, ax=abs(x);
        float side=smoothstep(-.083,.083,x);
        vec4 pull=mix(rightPull,leftPull,side);
        vec3 lag=mix(rightLag,leftLag,side).xyz;
        if(part<1.5){
          float sleeve=smoothstep(.12,.88,detail.y);
          float scapula=smoothstep(.06,.175,ax)*(1.-smoothstep(.38,.49,y));
          float elbow=sleeve*(1.-smoothstep(.27,.407,y))*(1.-max(longSleeves,tracksuit));
          float shoulder=(1.-sleeve)*scapula*smoothstep(.18,.36,y);
          float looseBody=(1.-sleeve)*(1.-smoothstep(.077,.31,y));
          float gather=clamp(.49+.48*torsoPull.y-.32*pull.y+.22*pull.z,0.,1.);
          float slack=fit.z*(1.-.20*tracksuit);
          float drape=y+x*(.31*torsoPull.z+.19*torsoPull.x)-.024*lag.x;
          // An elastic waist cinches the shirt, leaving a roll of spare
          // cloth above it. Under tension this roll is pulled up the ribs.
          float roll=1.-smoothstep(.0,.048,abs(drape-.105-.023*pull.y));
          float waist=1.-smoothstep(.048,.071,y);
          vec2 radial=normalize(vec2(x,position.z-.018)+vec2(.00001));
          float billow=.003+.014*gather*roll+.006*lag.x*radial.y-.003*waist;
          transformed.xz+=radial*slack*looseBody*billow;
          transformed.y+=looseBody*slack*(.018*pull.y+.008*lag.x+.006*max(0.,pull.z));
          transformed.y+=shoulder*pull.y*.009;
          transformed.z+=shoulder*pull.x*.007;
          // Short sleeves slide and flare at their free ends. Longer
          // sleeves remain joined to the forearm instead.
          vec2 cuff=normalize(position.xz-vec2(sign(x)*.197,.022)+vec2(.00001));
          transformed.xz+=slack*elbow*(cuff*(.002+.005*abs(lag.y))+vec2(0.,.009*lag.y));
          transformed.y+=elbow*(.009*pull.y+.007*lag.y*cuff.y);
        }else{
          float freeLeg=(1.-smoothstep(-.282,-.085,y))*(1.-tracksuit);
          vec2 radial=normalize(position.xz-vec2(sign(x)*.112,.012)+vec2(.00001));
          float bend=max(0.,pull.z)*.57+pull.w*.43;
          transformed.xz+=freeLeg*fit.w*(radial*(.002+.006*bend+.006*abs(lag.z))+vec2(0.,.012*lag.z));
          transformed.y+=freeLeg*(.014*bend+.009*lag.z*radial.y);
        }
      }else if(suitPart==1.){
        float freeArm=smoothstep(-.058,.066,position.y)*(1.-smoothstep(.174,.27,position.y));
        transformed.z+=freeArm*(position.x<0.?rightLag.y:leftLag.y)*.005;
      }
`;

export function dressVertex(source: string) {
  return source.replace(
    "#include <skinning_vertex>",
    cut +
      `
      #include <skinning_vertex>
      // The wide legs of the shorts lie on the bench. Cut by it, their hems would show as rings before it.
      if(part>1.5&&part<2.5)transformed.y=max(transformed.y,benchTop);`,
  );
}

// A soft ridge followed by a narrower, darker valley. Unlike a repeating
// wave each fold has a local origin, length, width and direction of pull.
export const wrinkles = `
      float pleat(float d, float width){
        float t=d/width;
        return 1.-smoothstep(.0,1.7,abs(t))-.69*(1.-smoothstep(.0,.82,abs(t-1.18)));
      }
      float drape(vec3 b, float p, float sleeve, float extension){
        float x=b.x, y=b.y, ax=abs(x), side=smoothstep(-.078,.078,x);
        vec4 pull=mix(rightPull,leftPull,side);
        vec3 lag=mix(rightLag,leftLag,side).xyz;
        float twist=torsoPull.x, lean=torsoPull.y, bank=torsoPull.z;
        float front=smoothstep(-.05,.08,b.z);
        float viewSide=front*2.-1.;
        // Vary the cut between players without any time-varying noise.
        float phase=motionState.x*5.4+fit.z*2.3;
        float cut=.012*sin(phase+side*3.7);
        float bias=sin(phase+x*19.+y*9.);
        if(p==1.&&sleeve<.5){
          float shoulder=smoothstep(.016,.137,ax)*smoothstep(.182,.348,y)*(1.-smoothstep(.37,.46,y));
          float stretch=pull.x*viewSide+.73*pull.y+.33*lag.y;
          float armpit=y-.349+(.158-ax)*(.54+.39*stretch)+.021*stretch+.63*cut+.007*bias;
          float h=shoulder*(.0033*pleat(armpit,.016)+.0021*pleat(armpit+.054-.19*ax,.012));
          // Twist skews the waist folds. They stack on the compressed side
          // of the trunk and flatten along the raised arm.
          float slack=clamp(.68+lean*viewSide*.52+.47*pull.z-.62*pull.y+bank*x*4.,.18,1.22);
          float waist=y-.083-cut-.025*pull.y-.016*lag.x+x*(.38*twist+.39*bank+.12)+.008*bias;
          float hem=smoothstep(.041,.075,y)*(1.-smoothstep(.163,.287,y));
          float rake=waist-.14*ax-.027*front-.009+.012*sin(27.*x+2.*twist+phase);
          h+=slack*hem*(.0054*pleat(rake,.02)+.0037*pleat(waist-.007+ax*.18,.015));
          float hip=waist-.149+ax*(.34+.38*slack+.18*bias)-.024*pull.z;
          h+=.0042*slack*pleat(hip,.018)*smoothstep(.028,.117,ax);
          float tuck=ax-.104-.04*stretch-(y-.16)*(.34+.42*twist);
          h+=.0028*pleat(tuck+cut+.008*bias,.018)*smoothstep(.096,.191,y)*(1.-smoothstep(.212,.31,y));
          return h*fit.z;
        }
        if(p==1.||extension==1.){
          float arm=b.z-.022;
          float load=pull.y+.37*lag.y;
          float t=y-.314-.028*load+arm*(.42+.54*pull.x)+cut;
          if(extension==1.)t=y-.134-.031*load+arm*(.21+.6*pull.x);
          return (.0029+.002*pull.y)*(pleat(t,.012)+.69*pleat(t-.046+.64*arm,.013));
        }
        if(tracksuit>.5&&y<-.32){
          float knee=y+.46+.036*pull.w-.39*(b.z-.012);
          return (.0015+.004*pull.w)*(pleat(knee-.048,.021)+pleat(knee+.032,.017))
            +.003*pleat(y+.782+.24*ax,.016);
        }
        float seat=smoothstep(-.31,-.126,y)*(1.-smoothstep(-.104,-.032,y))*smoothstep(.022,.083,ax);
        float leg=ax-.104;
        float stride=(pull.z+.38*lag.z)*viewSide;
        float groin=y+.108+leg*(.57+.39*stride)+cut-.039*stride+.015*bias;
        float pinch=leg+.032+(.23+.42*stride)*(y+.214)+.012*lag.z+cut;
        float thigh=seat*(.0031*pleat(groin,.017)+.0024*pleat(groin+.046-.39*leg,.017));
        thigh+=.0033*pleat(pinch,.024)*(1.-smoothstep(-.15,-.019,y));
        thigh+=.0022*pleat(y+.24-.32*leg-.025*pull.w+cut,.015)*(.32+.74*pull.w);
        return thigh*fit.w;
      }
`;

// Keep the club design underneath these features. printInk and embroidery come
// from the alpha of the actual artwork, including procedurally drawn crests.
export const tailoring = `
      float trimHeight=0., meshPanel=0.;
      float ink=max(printInk,embroidery);
      float fineKit=1.-smoothstep(.001,.0038,texel);
      float nearKit=1.-smoothstep(.005,.019,texel);
      if(p==1.||p==2.){
        float edge=vDetail.x*.05;
        float seam,along;
        float tape=0.,binding=0.;
        if(p==1.){
          float sleeve=smoothstep(.2,.8,vDetail.y);
          float body=1.-sleeve;
          float arm=1.-max(longSleeves,tracksuit)*sleeve;
          binding=(1.-smoothstep(.010,.015,edge))*arm;
          // Curved raglan from the neck to the armpit. The underarm
          // ventilation panel narrows again on the flank.
          float yoke=ax-.084-(.54+.64*(.49-b.y))*(.49-b.y);
          float flank=flankAt(b);
          float side=smoothstep(.105,.144,ax)*body;
          float under=1.-smoothstep(.305,.341,b.y);
          meshPanel=side*under*(1.-smoothstep(-.005,.005,flank));
          seam=b.y>.341?yoke:flank;
          along=b.y;
          float shoulder=smoothstep(.341,.392,b.y)*(1.-smoothstep(.134,.167,ax));
          tape=max(shoulder,side*under)*smoothstep(.012,.027,edge);
          col*=1.-(1.-ink)*(.16*meshPanel+.065*sleeve);
          // A contrasting woven shoulder tape on warm-up jackets.
          if(tracksuit>.5){
            float bib=b.y-.302-.26*ax;
            float chest=body*smoothstep(.048,.085,abs(b.z-.02))*smoothstep(.012,.022,ax);
            col*=1.-.17*chest*smoothstep(.001,.008,bib)*(1.-ink);
            col=mix(col,kitColours[2],.76*chest*stripe(bib,.003)*(1.-ink));
            trimHeight+=.0010*chest*stripe(bib,.004);
          }
        }else{
          seam=b.z-.016-.024*sin(b.y*8.);
          along=b.y;
          tape=smoothstep(.136,.174,ax)*(1.-tracksuit);
          meshPanel=tape*(1.-smoothstep(.021,.033,abs(seam)));
          binding=(1.-smoothstep(.006,.011,edge))*(1.-tracksuit);
          col*=1.-.13*meshPanel*(1.-ink);
        }
        float accent=stripe(seam,.00155)*tape*(1.-ink);
        // In the colour of the piping on a shirt, and only on shorts that have a line there.
        vec3 cord=tracksuit>.5?kitColours[2]:kitColours[p==1.?11:12];
        col=mix(col,cord,accent*(tracksuit>.5?.85:p==1.?kitSewn.y:kitSewn.z<.5?.36:0.));
        // Bound edges have a rounded face with a shadow below it.
        float roll=stripe(edge-.006,.0045)*binding;
        col*=1.+.10*roll-.23*binding*stripe(edge,.0025);
        trimHeight+=.00082*roll;
        #ifdef FOLDS
        // Recess and paired rows of topstitching, with individual stitches
        // only visible when a pixel is smaller than the stitch pitch.
        float join=stripe(abs(seam)-.003,.0014)*tape;
        float needle=stripe(abs(seam)-.0054,.0008)*tape;
        float stitches=mix(.62,smoothstep(-.7,.03,sin(along*1510.)),fineKit);
        float hem=stripe(edge-.012,.0012)*(p==1.?1.-max(longSleeves,tracksuit)*vDetail.y:1.-tracksuit);
        float threadLight=needle*stitches;
        col*=1.+nearKit*(.24*threadLight-.27*join-.19*hem)*(1.-ink);
        trimHeight+=.00063*threadLight-.00075*join-.00072*hem+.00075*accent;
        if(nearKit>0.){
          // Tonal jacquard in the main panels, perforated knit on the
          // flanks and fine elastic ribbing around the bound edges.
          vec2 warp=vec2(ax+.48*abs(b.z-.02),b.y);
          float chevron=abs(fract(warp.x/.055)-.5)*.021;
          float twill=sin((warp.y+chevron)*387.);
          float pin=sin(warp.x*1930.)*sin(warp.y*1500.);
          float vents=smoothstep(.28,.94,pin);
          float rib=sin((ax+.69*b.z)*1560.);
          float weave=(1.-ink)*(1.-binding)*(1.-meshPanel);
          float patterning=weave*(p==1.?.073:.038)*(1.-smoothstep(.002,.008,texel));
          col*=1.+twill*patterning+fineKit*(.12*rib*binding-.34*vents*meshPanel+.06*pin*weave);
          trimHeight+=.0022*twill*patterning+fineKit*(.00018*rib*binding-.00028*vents*meshPanel);
          // Raised, cross-stitched embroidery vs thin heat transfers.
          float satin=sin((b.x+b.z*.6+b.y*.4)*2240.);
          col*=1.+embroidery*fineKit*.17*satin;
          trimHeight+=embroidery*(.00155+.00028*fineKit*satin)+.00026*printInk;
        }
        #endif
      }
      float filth=0.;
      if(p<4.5&&(cloth>.5||b.y<-.18)){
        // Moisture clings to the player's bind coordinates, never the camera.
        float neck=smoothstep(.378,.49,b.y)*(1.-smoothstep(.052,.125,ax));
        float pits=smoothstep(.094,.158,ax)*(1.-smoothstep(.026,.127,abs(b.y-.335)));
        float spine=(1.-smoothstep(.004,.075,ax))*smoothstep(.14,.34,b.y);
        float soak=p==1.?max(max(neck,pits),spine*(b.z<0.?.82:.51)):0.;
        float wear=motionState.w;
        float patchiness=0.;
        #ifdef FOLDS
        if(nearKit>0.&&(wear>0.||kitStyle.w>0.||soak>0.)){
          patchiness=(.66*mottle(b*27.)+.34*mottle(b*85.)-.5)*nearKit;
        }
        #endif
        if(cloth>.5){
          float sweat=motionState.z*soak*(1.-tracksuit*.77);
          wetness=clamp(kitStyle.w*(.72+.45*patchiness)+sweat*(1.32+patchiness),0.,1.);
          col*=1.-wetness*(.29-.13*ink);
        }
        // Grass at the hip and soil around the knee, shin and boot. Keep
        // the crest, eyes and bare hands clean even after a dive.
        float turf=max(smoothstep(.16,.43,-b.y),smoothstep(.106,.166,ax)*(1.-smoothstep(.04,.16,abs(b.y))));
        if(wear*turf>0.&&(p>=.5||vDetail.y<.5)){
          float dirt=patchiness+.17*sin(b.y*116.+b.z*67.+sin(b.x*149.));
          filth=turf*wear*mix(.12,smoothstep(-.04,.39,dirt),nearKit)*(1.-soft);
          col=mix(col,mix(vec3(.102,.136,.033),vec3(.105,.053,.022),clamp(kitStyle.w*.67+.33-b.y*.47,0.,1.)),filth);
        }
      }
`;
