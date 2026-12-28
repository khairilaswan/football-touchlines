// The photo sheet `crowd.webp` holds 24 people with one picture each. A far
// fan borrows the pictures of lookalikes to watch, clap, celebrate and
// despair, and a dye keeps their clothes the same colour throughout.

/** Dyes, added to a picture's number. Without one, red clothes take the club's colour and others stay as they are. */
const CLUB = 32,
  DARK = 64,
  WHITE = 96;

/** For each of the 24 people: their picture when they watch, clap, celebrate and despair. */
export const LOOKS: readonly (readonly [number, number, number, number])[] = [
  [7, 0, 9, 7],
  [6, 20, 1, 12 + DARK],
  [19, 2, 2, 19],
  [3, 11, 18, 3],
  [13, 4, 4, 13],
  [10, 5, 15 + WHITE, 10],
  [6, 20, 1 + DARK, 12 + DARK],
  [7, 0, 9, 7],
  [8, 8, 15, 8],
  [7, 21, 9, 7],
  [10, 5, 1 + WHITE, 10],
  [3, 11, 18, 3],
  [16, 16, 1 + CLUB, 12],
  [13, 22, 4 + DARK, 13],
  [14, 14, 14, 19],
  [17, 8, 15, 17],
  [16, 16, 1 + CLUB, 16],
  [17, 8, 18 + DARK, 17],
  [6, 20, 18, 6],
  [19, 2, 2, 19],
  [20, 20, 1, 20],
  [16, 21, 15 + CLUB, 16],
  [22, 22, 4 + DARK, 22],
  [3, 23, 18 + CLUB, 3],
];

/** `fan`, or somebody else when they would look like a twin of `neighbour` in either sheet (-1: nobody there). */
export function unlike(fan: number, neighbour: number, noise: () => number) {
  const twins = (a: number, b: number) => a % 12 === b % 12 || LOOKS[a].some((look, pose) => look === LOOKS[b][pose]);
  while (neighbour >= 0 && twins(fan, neighbour)) fan = (fan + 1 + Math.floor(noise() * 10)) % LOOKS.length;
  return fan;
}

// Both kinds of seat card and the 3D fans share timing, reaction seeds and exit thresholds.
export const sectionMotion = `
 uniform vec2 departures;
 uniform float welcome;
 vec3 response(float team,float seed){
   float section=dot(instanceMatrix[3].xz,vec2(.13,.07));
   float chant=smoothstep(.66,1.,sin(clock*.37-section+team*3.14));
   float wave=sin(clock*5.3-section*.2+seed*.65);
   float support=1.-step(.5,abs(cheer-team));
   float intensity=energy*smoothstep(seed*.24,seed*.24+.35,energy);
   float lift=chant*(.16+.13*wave)+intensity*support;
   float slump=intensity*(1.-support);
   float gone=step(fract(seed*83.23)+.0001,mix(departures.x,departures.y,team));
   // Both ends greet the teams: most clap and sing, the keenest are on their feet.
   lift=max(lift,welcome*(.1+.8*fract(seed*29.7)));
   return vec3(min(1.,lift),slump,gone);
 }
`;

/** What a fan does now, by the same rules in every row. x is the pose (0
 * watch, 1 clap, 2 sing, 3 celebrate, 4 despair), y how far they are on their
 * feet. Each fan has their own timing, so rows react together but not in step. */
export const fanAct = `
 vec2 act(float team,float seed,vec3 mood){
   float phase=seed*79.,habit=fract(seed*13.7);
   float beat=sin(clock*(2.2+seed*.8)+phase);
   float pose=habit>.82&&sin(clock*.23+phase)>.6?1.:0.;
   float up=smoothstep(.92,1.,seed+.1*sin(clock*1.74+phase)+mood.x*.98);
   if(mood.x>.12+.18*habit)pose=beat>0.?1.:2.;
   if(mood.x>.55+.3*habit)pose=3.;
   if(mood.y>.3+.3*habit)pose=4.;
   // A goal: the scorers' fans are up for several seconds, then sing;
   // most of the other end hold their heads, then sit back down.
   float since=goal.x-.25-.6*habit;
   if(since>0.){
     if(abs(goal.y-team)<.5){
       if(since<5.+6.*habit)pose=3.;
       else if(since<16.+6.*habit)pose=beat>0.?1.:2.;
       up=max(up,smoothstep(0.,.3,since)*(1.-smoothstep(16.,17.5,since-6.*habit)));
     }else if(since<3.+4.*habit&&habit>.25)pose=4.;
   }
   return vec2(pose,up);
 }
`;
