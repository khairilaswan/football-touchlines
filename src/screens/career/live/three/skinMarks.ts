import { rng } from "../../../../components/art";
import type { Identity } from "./identity";

// Tattoos, scars, freckles, moles, blemishes and wrinkles for the MakeHuman
// body. Each player gets one small picture, painted when they are dressed.
// It holds amounts rather than colours: red is ink, green is darker pigment
// and blue is scar tissue or a blemish. The shader applies them to the skin
// below, so the same picture works on every skin tone.

/** Picture size in pixels. Patch edges are multiples of 8, so three mip levels stay clean. */
export const MARKS = 256;
const LEVELS = 3;

export type Place = "face" | "neck" | "left_arm" | "right_arm" | "left_hand" | "right_hand" | "left_leg" | "right_leg";
interface Patch {
  /** Where the patch sits in the picture: x, y, width, height from the top left. */
  at: [x: number, y: number, w: number, h: number];
  /** The part of the body it covers, in bind space: bottom and top. */
  from: number;
  to: number;
  /** Limbs wrap once around this axis; flat patches span x or z instead. */
  axis?: [x: number, z: number];
  /** Pixels a metre up the body over pixels a metre across it. */
  tall: number;
}
const arm = { from: -0.09, to: 0.38, axis: [0.197, 0.024] as [number, number], tall: 1.32 };
const hand = { from: -0.26, to: -0.09, tall: 1.06 };
const leg = { from: -0.56, to: -0.28, axis: [0.108, 0.008] as [number, number], tall: 1.85 };
export const patches: Record<Place, Patch> = {
  face: { at: [0, 0, 112, 160], from: 0.572, to: 0.796, tall: 1 },
  left_arm: { at: [112, 0, 72, 160], ...arm },
  right_arm: { at: [184, 0, 72, 160], ...arm },
  neck: { at: [0, 160, 112, 24], from: 0.49, to: 0.572, axis: [0, 0.03], tall: 1.15 },
  left_hand: { at: [0, 184, 56, 72], ...hand },
  right_hand: { at: [56, 184, 56, 72], ...hand },
  left_leg: { at: [112, 160, 72, 96], ...leg },
  right_leg: { at: [184, 160, 72, 96], ...leg },
};

const vec = (...n: number[]) => `vec${n.length}(${n.map((v) => v.toFixed(5)).join(",")})`;
const area = (place: Place) => vec(...patches[place].at);
const sides = (left: Place, right: Place) => `b.x>0.?${area(left)}:${area(right)}`;
const height = ({ from, to }: Patch) => `(b.y-(${from.toFixed(5)}))/${(to - from).toFixed(5)}`;
/**
 * `skinMarks(b, hand, texel)`: ink, pigment and scar at a point of bare skin
 * in bind space. `hand` is the model's hand mask and `texel` the metres a
 * screen pixel covers. Marks average out with distance and then fade.
 */
export const markShader = `
  uniform sampler2D marks;
  uniform float marked;
  vec3 skinMarks(vec3 b, float hand, float texel){
    if(marked<.5)return vec3(0.);
    float ax=abs(b.x), on=1.;
    vec4 area;
    vec2 at;
    if(b.y>${patches.face.from.toFixed(5)}){
      area=${area("face")};
      at=vec2(b.x/.16+.5,${height(patches.face)});
      on=smoothstep(.035,.085,b.z);
    }else if(ax<.105&&b.y>${patches.neck.from.toFixed(5)}){
      area=${area("neck")};
      at=vec2(atan(b.x,b.z-${patches.neck.axis![1].toFixed(5)})/6.28319+.5,${height(patches.neck)});
    }else if(ax>.12&&b.y>${hand.from.toFixed(5)}&&b.y<${arm.to.toFixed(5)}&&(hand>.5||b.y>-.13)){
      if(hand>.5||b.y<${arm.from.toFixed(5)}){
        // The back of the hand faces out from the body in the bind pose.
        area=${sides("left_hand", "right_hand")};
        at=vec2((b.z-.018)/.14+.5,${height(patches.left_hand)});
        on=smoothstep(.0,.008,ax-.198-.236*(b.y+.1));
      }else{
        area=${sides("left_arm", "right_arm")};
        at=vec2(atan(b.z-${arm.axis[1].toFixed(5)},ax-${arm.axis[0].toFixed(5)})/6.28319+.5,${height(patches.left_arm)});
      }
    }else if(b.y<${leg.to.toFixed(5)}){
      area=${sides("left_leg", "right_leg")};
      at=vec2(atan(ax-${leg.axis[0].toFixed(5)},b.z-${leg.axis[1].toFixed(5)})/6.28319+.5,${height(patches.left_leg)});
    }else return vec3(0.);
    // Choose the level here: the wrap behind a limb would confuse the
    // automatic one. Stay half a texel inside the patch at that level.
    float level=clamp(log2(max(texel*380.,1.)),0.,${LEVELS.toFixed(1)});
    vec2 inset=.5*exp2(ceil(level))/area.zw;
    at=clamp(at,inset,1.-inset);
    vec2 uv=vec2(area.x+at.x*area.z,${MARKS.toFixed(1)}-area.y-(1.-at.y)*area.w)/${MARKS.toFixed(1)};
    return textureLod(marks,uv,level).rgb*on*(1.-smoothstep(.045,.09,texel));
  }
  // Ink sits under the skin, so a little of its tone still shows.
  vec3 markedSkin(vec3 col, vec3 m){
    col*=mix(vec3(1.),vec3(.50,.36,.27),m.g);
    // A scar reads darker and redder on light skin, paler on dark skin.
    col=mix(col,.5*vec3(.30,.11,.085)+col*vec3(.45,.30,.27),m.b);
    return mix(col,col*.12+vec3(.009,.017,.026),m.r*.86);
  }
`;

/** A line, a filled shape or a dot (a single point), in pixels from the patch's top left. */
export interface Stroke {
  place: Place;
  tone: "ink" | "pigment" | "scar";
  alpha: number;
  width: number;
  points: number[];
  fill?: boolean;
}

const FACE = { x: 56, eye: 81, brow: 68, nose: 109, mouth: 131, hair: 43 };
// Spots stay off the eyes and lips, which have their own colours.
const clear = (x: number, y: number) =>
  Math.hypot((Math.abs(x - FACE.x) - 21.7) / 13, (y - FACE.eye) / 8) > 1 && Math.hypot((x - FACE.x) / 22, (y - FACE.mouth) / 9) > 1;

/** Every mark a player has. The same player always gets the same list. */
export function planMarks(p: Pick<Identity, "a" | "seed">): Stroke[] {
  const { a, seed } = p;
  const strokes: Stroke[] = [];
  // One stream for each kind of mark, so a new tattoo never moves a freckle.
  const stream = (key: number) => rng((seed ^ Math.imul(key + 1, 0x9e3779b1)) >>> 0);
  const add: Add = (place, tone, alpha, width, points, fill) => void strokes.push({ place, tone, alpha, width, points, fill });

  let random = stream(0);
  const bell = () => (random() + random() + random()) / 1.5 - 1;
  for (let n = Math.round((a.freckles ?? 0) * 1.6); n > 0; n--) {
    const x = FACE.x + 50 * bell(),
      y = 101 + 25 * bell();
    if (clear(x, y)) add("face", "pigment", 0.24 + 0.34 * random(), 1.2 + 1.3 * random(), [x, y]);
  }
  // Only a heavily freckled player has them down the arms as well.
  if ((a.freckles ?? 0) >= 40) {
    for (const place of ["left_arm", "right_arm"] as const) {
      for (let n = Math.round(a.freckles! * 0.7); n > 0; n--)
        add(place, "pigment", 0.16 + 0.24 * random(), 0.8 + 0.7 * random(), [random() * 72, random() * 160]);
    }
  }
  const speckle = (key: number, count: number, tone: Stroke["tone"], alpha: number, width: number) => {
    random = stream(key);
    for (let n = Math.round(count); n > 0; n--) {
      const x = 16 + 80 * random(),
        y = 50 + 104 * random();
      const size = width * (0.7 + 0.6 * random());
      if (clear(x, y)) add("face", tone, alpha, size, [x, y]);
    }
  };
  speckle(1, a.moles ?? 0, "pigment", 0.8, 2.4);
  speckle(2, (a.blemishes ?? 0) * 0.4, "scar", 0.3, 2.6);
  speckle(3, (a.age_spots ?? 0) * 0.5, "pigment", 0.22, 4);

  random = stream(4);
  const lined = Math.min(7, Math.floor((a.wrinkles ?? 0) / 14));
  if (lined) {
    const alpha = 0.12 + 0.04 * lined;
    for (let j = 0; j < Math.min(4, lined); j++) {
      const y = 62 - 4.6 * j,
        reach = 17 + 5 * random();
      add("face", "pigment", alpha, 0.9, [FACE.x - reach, y + 1.4, FACE.x - reach / 2, y, FACE.x, y + 0.7, FACE.x + reach / 2, y, FACE.x + reach, y + 1.4]);
    }
    for (const s of [-1, 1]) {
      for (let j = -1; j < Math.min(2, lined - 1); j++)
        add("face", "pigment", alpha, 0.8, [FACE.x + 34 * s, FACE.eye + 2.6 * j, FACE.x + (38 + lined * 0.6) * s, FACE.eye + 5 * j]);
      if (lined > 1) add("face", "pigment", alpha, 1.1, [FACE.x + 11 * s, 112, FACE.x + 16 * s, 119, FACE.x + 19.5 * s, 128]);
    }
  }

  // A hand or a leg carries its marks on one side only.
  const sided = (place: string, left: boolean): Place | undefined => {
    if (place === "hand" || place === "leg") return `${left ? "left" : "right"}_${place}`;
    return place in patches ? (place as Place) : undefined; // chest and back stay under the shirt
  };
  (a.scars ?? []).forEach((mark, i) => {
    random = stream(40 + i);
    const place = sided(mark.place, random() < 0.5);
    if (!place) return;
    const [, , w, h] = patches[place].at;
    const s = random() < 0.5 ? -1 : 1;
    // On the face: through an eyebrow, across a cheek or on the chin.
    const [x, y] =
      place === "face"
        ? [[FACE.x + 25 * s, FACE.brow], [FACE.x + 27 * s, 104], [FACE.x + 7 * s, 148]][Math.floor(random() * 3)]
        : [w * (0.3 + 0.4 * random()), h * (0.3 + 0.4 * random())];
    const length = 6 + 4 * mark.size,
      lean = (random() - 0.5) * 1.4;
    const dx = (Math.sin(lean) * length) / 2,
      dy = (Math.cos(lean) * length * patches[place].tall) / 2;
    add(place, "scar", 0.85, 1.7, [x - dx, y - dy, x + 0.12 * dy, y - 0.12 * dx, x + dx, y + dy]);
  });
  (a.tattoos ?? []).forEach((mark, i) => {
    random = stream(80 + i);
    const place = sided(mark.place, random() < 0.5);
    if (place && place !== "face") tattoo(random, place, Math.min(3, Math.max(1, mark.size)), add);
  });
  return strokes;
}

type Add = (place: Place, tone: Stroke["tone"], alpha: number, width: number, points: number[], fill?: boolean) => void;
function tattoo(random: () => number, place: Place, size: number, add: Add) {
  const { at, tall, axis } = patches[place];
  const [, , w, h] = at;
  const isArm = place.endsWith("arm");
  const alpha = 0.74 + 0.2 * random();
  // A tapered hook that winds inwards: the building block of every design.
  const hook = (x: number, y: number, r: number, turn: number, sweep: number, width: number) => {
    const outer: number[] = [],
      inner: number[] = [];
    for (let k = 0; k <= 12; k++) {
      const t = k / 12,
        angle = turn + sweep * t,
        out = r * (1 - 0.68 * t),
        half = (width / 2) * Math.sin(Math.PI * t ** 0.7) + 0.25;
      const c = Math.cos(angle),
        d = Math.sin(angle) * tall;
      outer.push(x + c * (out + half), y + d * (out + half));
      inner.unshift(x + c * (out - half), y + d * (out - half));
    }
    add(place, "ink", alpha, 0, [...outer, ...inner], true);
  };
  const shade = (x: number, y: number, r: number) => add(place, "ink", 0.27, 2 * r, [x, y]);
  // Rings close on themselves, because the patch wraps once round the limb.
  const ring = (y: number, width: number, teeth = 0) => {
    const points: number[] = [];
    const steps = Math.max(1, teeth * 2);
    for (let k = 0; k <= steps; k++) points.push((w * k) / steps, y + (teeth && k % 2 ? 4 * tall : 0));
    add(place, "ink", alpha, width, points);
  };
  const emblem = (x: number, y: number, r: number) => {
    shade(x, y, r * 0.7);
    if (random() < 0.5) {
      // Mirrored, like a pair of wings.
      const rows = 2 + size;
      for (let k = 0; k < rows; k++) {
        const reach = r * (1 - 0.17 * k),
          level = y + r * tall * (0.75 * (k / (rows - 1)) - 0.45);
        for (const s of [-1, 1]) hook(x + s * r * 0.12, level, reach * 0.8, s > 0 ? -0.25 : Math.PI + 0.25, s * -1.9, r * 0.24);
      }
    } else {
      const arms = 3 + Math.floor(random() * 3),
        turn = random() * 6.28;
      for (let k = 0; k < arms; k++) {
        hook(x, y, r, turn + (k * 6.283) / arms, 2.3, r * 0.3);
        hook(x, y, r * 0.62, turn + ((k + 0.5) * 6.283) / arms, 1.7, r * 0.16);
      }
    }
  };
  const words = (x: number, y: number, length: number) => {
    for (let from = x - length / 2; from < x + length / 2 - 4; ) {
      const letters = 6 + Math.floor(random() * 7);
      const points: number[] = [];
      for (let k = 0; k < letters; k++) points.push(from + k * 1.15, y + (k % 2 ? -(random() < 0.25 ? 3.4 : 1.7) : 0.4) * tall);
      add(place, "ink", alpha, 0.9, points);
      from += letters * 1.15 + 2.6;
    }
  };
  // The forearm and the skin above a sock are what a football kit leaves bare.
  const y = isArm ? 70 + 48 * random() : h * (0.38 + 0.24 * random());
  const x = w * (0.5 + 0.3 * (random() - 0.5));
  if (isArm && size === 3) {
    // A full sleeve from the wrist to under the shirt.
    for (let row = 0; row < 8; row++) {
      const level = 138 - row * 18;
      for (let k = 0; k < 3; k++) {
        const column = (w * (k + (row % 2) * 0.5 + 0.25 * random())) / 3;
        shade(column, level, 10 + 4 * random());
        const turn = random() * 6.28,
          way = random() < 0.5 ? -1 : 1;
        hook(column, level, 10 + 3 * random(), turn, 2.7 * way, 4.2);
        hook(column, level, 8 + 3 * random(), turn + 2.5, 2.2 * way, 3);
        if (random() < 0.6) hook(column + 7, level - 8, 6, turn + 4, 2.4 * -way, 2.4);
      }
    }
    ring(155, 2.4);
    ring(150, 1);
    return;
  }
  const style = random();
  if (axis && place !== "neck" && size > 1 && style < 0.36) {
    ring(y, 3.6);
    ring(y + 5.5 * tall, 1.3, style < 0.18 ? 9 : 0);
    if (size === 3) emblem(x, y - 16 * tall, 11);
  } else if (style > 0.76 && !place.endsWith("hand")) {
    for (let k = 0; k < size; k++) words(x, y + (k - size / 2) * 6.5 * tall, Math.min(w * 0.6, 18 + 6 * size));
  } else emblem(x, y, Math.min(w, h / tall) * (0.1 + 0.11 * size));
}

const TONES = { ink: "255,0,0", pigment: "0,255,0", scar: "0,0,255" };
/** Paint a player's marks over whatever the picture held before. */
export function paintMarks(g: CanvasRenderingContext2D, strokes: Stroke[]) {
  g.globalCompositeOperation = "source-over";
  g.fillStyle = "#000";
  g.fillRect(0, 0, MARKS, MARKS);
  g.globalCompositeOperation = "lighter";
  g.lineCap = g.lineJoin = "round";
  for (const { place, tone, alpha, width, points, fill } of strokes) {
    const { at, axis } = patches[place];
    const [x, y, w, h] = at;
    g.save();
    g.beginPath();
    g.rect(x, y, w, h);
    g.clip();
    g.strokeStyle = g.fillStyle = `rgba(${TONES[tone]},${alpha.toFixed(3)})`;
    g.lineWidth = width;
    // Repeat a mark that crosses the seam at the back of a limb.
    for (const wrap of axis ? [-w, 0, w] : [0]) {
      g.beginPath();
      if (points.length === 2) {
        g.arc(x + wrap + points[0], y + points[1], width / 2, 0, Math.PI * 2);
        g.fill();
        continue;
      }
      for (let k = 0; k < points.length; k += 2) g.lineTo(x + wrap + points[k], y + points[k + 1]);
      if (fill) g.fill();
      else g.stroke();
    }
    g.restore();
  }
}

/** Headbands: half the band's width in metres and its style (0 round the head, 1 over the crown). */
export function headwear(a: Identity["a"]): [half: number, style: number] {
  const worn = a.hair_accessory ?? "";
  if (worn === "alice_band") return [0.0035, 1];
  if (worn === "bandana") return [0.017, 0];
  return worn.includes("band") || a.hair_style === "Headband" ? [0.008, 0] : [0, 0];
}
