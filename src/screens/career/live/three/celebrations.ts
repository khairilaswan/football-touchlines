import { periodIndexAt } from "../../../../talk/filmHelpers";
import { ease } from "./motion";
import { randomStream } from "./surfaces";
import type { MatchFrame } from "../matchFrame";
import type { GoalReaction } from "../../../../goalReaction";
import type { Id, MatchdayFacts, MatchEvent, MatchPlayer } from "../../../../types";

/** Personal favourites. The match situation can override them. */
export const FAVOURITES = [
  "slide", "leap", "roar", "point", "sky", "ear", "badge", "wings", "salute", "applause", "pumps", "rally",
  "bow", "boxing",
] as const;
export type Celebration = (typeof FAVOURITES)[number] | "quiet" | "hurry" | "resigned";

export interface GoalContext {
  /** Goals ahead once this one counts; negative while still behind. */
  lead: number;
  minute: number;
  away: boolean;
  derby: boolean;
  /** Scored against a club the player used to play for. */
  oldClub: boolean;
  assisted: boolean;
  /** 1 for the player's first goal of the match. */
  nth: number;
}

// A stable favourite per player from their character, nudged by the goal.
// Their second and third goals of a match bring out the next ones.
export function celebrationFor(player: Pick<MatchPlayer, "id" | "attributes"> | undefined, goal: GoalContext): Celebration {
  if (goal.oldClub) return "quiet";
  if (goal.lead < 0) return "hurry";
  const n = (key: string) => ((player?.attributes[key] || 50) - 50) / 50;
  const late = Number(goal.minute >= 80 && goal.lead <= 1);
  const taste: Record<(typeof FAVOURITES)[number], number> = {
    slide: 0.2 + 0.4 * n("flair") + 0.3 * n("pace") + 0.4 * late,
    leap: 0.15 + 0.4 * n("jumping") + 0.2 * n("determination"),
    roar: 0.1 + 0.7 * n("aggression") + 0.4 * late,
    point: goal.assisted ? 0.15 + 0.7 * n("teamwork") : -9,
    sky: 0.05 + 0.5 * n("composure"),
    ear: 0.4 * n("flair") + 0.4 * n("aggression") + (goal.away ? (goal.derby ? 0.8 : 0.2) : -0.8),
    badge: 0.05 + 0.5 * n("leadership") + (goal.derby ? 0.4 : 0) + (goal.away ? 0 : 0.15),
    wings: 0.05 + 0.5 * n("flair") + 0.3 * n("agility"),
    salute: 0.06 + 0.35 * n("composure") + 0.25 * n("flair"),
    applause: 0.04 + 0.35 * n("teamwork") + 0.22 * n("leadership"),
    pumps: 0.09 + 0.48 * n("determination") + 0.22 * late,
    rally: 0.05 + 0.45 * n("leadership") + 0.18 * late,
    bow: 0.04 + 0.45 * n("composure") + 0.16 * n("teamwork"),
    boxing: 0.07 + 0.38 * n("agility") + 0.18 * n("flair"),
  };
  const random = randomStream(Math.imul(player?.id ?? 1, 48271) ^ 0x2f6b);
  const ranked = FAVOURITES.map((style) => ({ style, score: taste[style] + 1.2 * random() })).sort((a, b) => b.score - a.score);
  return ranked[(Math.max(1, goal.nth) - 1) % 3].style;
}

/** One arm. `out` lifts it sideways (0 hanging, 3.1 overhead), negative `pitch` brings it forward. */
export interface ArmPose {
  weight: number;
  pitch: number;
  out: number;
  bend: number;
  palm: number;
  /** A place on the body for the hand, and how firmly it is there. */
  hold?: "ear" | "crest" | "clap" | "highClap" | "brow" | "crown" | "hip";
  fingers?: number;
  /** Turn the elbow crease upwards for a beckon or an open-handed appeal. */
  swivel?: number;
  palmUp?: number;
  grip: number;
  beat: number;
  /** A point in the world for the hand, in metres. */
  reach: number;
  x: number;
  y: number;
  z: number;
}

/** What one player does on top of the recorded run. Every weight is 0 to 1. */
export interface Act {
  yaw: number;
  turn: number;
  /** Drawn this far from the recorded spot, so that a hug closes the gap. */
  dx: number;
  dz: number;
  kneel: number;
  lift: number;
  lean: number;
  nod: number;
  roll: number;
  joy: number;
  upset?: number;
  shake?: number;
  twist?: number;
  dip?: number;
  /** Signed knee drive in the celebration leap. Positive lifts the left knee. */
  knee?: number;
  /** Look towards an official without turning the running stride. */
  look?: number;
  /** How firmly he looks there. Without it, as much as he is upset. */
  watch?: number;
  /** Right, then left. */
  arms: [ArmPose, ArmPose];
}

export interface Party {
  team: number;
  scorer: number;
  style: Celebration;
  /** Seconds since the goal, and since the scorer reached the corner (-1 before). */
  age: number;
  since: number;
  /** Which way to film him from: ahead of his run, not wherever he turns. */
  view: number;
  acts: Map<number, Act>;
}

const { sin, cos, hypot, atan2, max, min, abs } = Math;
const wrap = (a: number) => atan2(sin(a), cos(a));
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const arm = (): ArmPose => ({ weight: 0, pitch: 0, out: 0, bend: 0, palm: 0, grip: 0, beat: 0, reach: 0, x: 0, y: 0, z: 0 });
export const act = (): Act => ({ yaw: 0, turn: 0, dx: 0, dz: 0, kneel: 0, lift: 0, lean: 0, nod: 0, roll: 0, joy: 0, arms: [arm(), arm()] });

// Lay a pose over whatever is there already, as paint over paint.
export function pose(a: ArmPose, weight: number, pitch: number, out: number, bend: number, palm = 0) {
  if (weight <= 0) return;
  const total = a.weight + weight - a.weight * weight;
  const k = weight / total;
  a.pitch = lerp(a.pitch, pitch, k);
  a.out = lerp(a.out, out, k);
  a.bend = lerp(a.bend, bend, k);
  a.palm = lerp(a.palm, palm, k);
  a.weight = total;
}
export function hold(a: ArmPose, place: ArmPose["hold"], grip: number, beat = 0) {
  if (grip <= 0) return;
  // Two phases can meet at the same contact, e.g. arriving with a
  // hand already on the crest. Don't drop the hand in between them.
  a.grip = a.hold === place ? min(1, grip + a.grip) : grip;
  a.hold = place;
  a.beat = beat;
}
function reach(a: ArmPose, weight: number, x: number, y: number, z: number) {
  if (weight <= 0) return;
  a.reach = weight;
  a.x = x;
  a.y = y;
  a.z = z;
}
function face(a: Act, yaw: number, weight: number) {
  if (weight <= 0) return;
  const total = a.turn + weight - a.turn * weight;
  a.yaw += wrap(yaw - a.yaw) * (weight / total);
  a.turn = total;
}
/** 0 before `from`, up over `rise`, held, and back down over `fall` at `to`. */
export const span = (t: number, from: number, rise: number, to: number, fall: number) => ease((t - from) / rise) * (1 - ease((t - to) / fall));

// Seconds each signature lasts once the scorer has arrived.
const HOLD: Record<Celebration, number> = {
  slide: 2.7,
  leap: 1.9,
  roar: 2.4,
  point: 2.2,
  sky: 2.4,
  ear: 2.5,
  badge: 2.3,
  wings: 2.1,
  salute: 2.35,
  applause: 2.55,
  pumps: 2.15,
  rally: 2.6,
  bow: 2.35,
  boxing: 2.25,
  quiet: 2.6,
  hurry: 2.9,
  resigned: 1.6,
};

/** As long as the match engine lets the scorer stay (`celebration_for` in play.rs). */
export function celebrationSeconds(lead: number, minute: number) {
  if (lead >= 3) return 4.8;
  return 8 + (lead === 0 || lead === 1 ? 2 : 0) + (minute >= 80 ? 1 : 0);
}

export interface PartyGuests {
  people: Map<Id, MatchPlayer>;
  matchday?: MatchdayFacts;
  derby?: boolean;
  returning?: readonly Id[];
}

// Everything here follows from the recorded track and the clock, looking
// only backwards, so a pause, a seek and a live match all draw the same.
export function party(f: MatchFrame, events: MatchEvent[], { people, derby, returning, matchday }: PartyGuests, moment?: GoalReaction): Party | undefined {
  const { viewFrame, fps, slots, coords, at, f0 } = f;
  const score = matchday?.leg === 2 ? [...matchday.carried] : [0, 0];
  let goal: MatchEvent | undefined;
  let nth = 0;
  for (const e of events) {
    if (e.frame > viewFrame) break;
    if (e.kind.type !== "goal") continue;
    score[e.team]++;
    goal = e;
  }
  if (!goal || goal.kind.type !== "goal" || goal.kind.own_goal) return;
  const { scorer: id, assist } = goal.kind;
  const age = (viewFrame - goal.frame) / fps;
  const { team, minute } = goal;
  const reaction = moment?.second === goal.frame / fps && moment.team === team ? moment : undefined;
  const lead = reaction?.lead ?? score[team] - score[1 - team];
  const surge = reaction?.surge ?? 0;
  const secs = Math.min(celebrationSeconds(lead, minute), reaction?.duration ?? Infinity);
  // `stageMatch` keeps arms up for ten seconds. After a short party stay in
  // charge at no weight until then, or they would go up again.
  if (age > max(secs + 0.6, 10.1) || periodIndexAt(f.periods, goal.frame) !== periodIndexAt(f.periods, viewFrame)) return;
  const scorer = slots.indexOf(id);
  const him = coords[scorer];
  if (!him || him.team !== team) return;
  for (const e of events) if (e.frame <= goal.frame && e.kind.type === "goal" && e.kind.scorer === id && !e.kind.own_goal) nth++;
  const provider = assist == null ? -1 : slots.indexOf(assist);
  let style = celebrationFor(people.get(id) ?? { id, attributes: {} }, {
    lead,
    minute,
    away: team === 1,
    derby: !!derby,
    oldClub: !!returning?.includes(id),
    assisted: provider >= 0 && !!coords[provider],
    nth,
  });
  if (style !== "quiet") {
    if (reaction?.kind === "consolation") style = "resigned";
    else if (reaction?.kind === "rout") style = "applause";
    else if (surge > 0.55 && (style === "bow" || style === "applause")) style = "roar";
  }

  // Follow the recorded run to see when he slows down at the corner, and
  // who gets to him first.
  const px = (frame: number, slot: number) => at(frame, 3 + slot * 2) / 10;
  const py = (frame: number, slot: number) => at(frame, 4 + slot * 2) / 10;
  const joined = new Map<number, number>();
  let peak = 0,
    arrived = -1;
  for (let k = goal.frame + 3; k <= f0; k++) {
    const pace = (hypot(px(k, scorer) - px(k - 3, scorer), py(k, scorer) - py(k - 3, scorer)) * fps) / 3;
    const t = (k - goal.frame) / fps;
    peak = max(peak, pace);
    // Easing off after the run, or already at the corner and hardly moving.
    if (arrived < 0 && t > 1.2 && (peak > 4 ? pace < 0.8 * peak : pace < 2)) arrived = k;
    for (let i = team * 11 + 1; i < team * 11 + 11; i++) {
      if (i === scorer || !coords[i]) continue;
      const gap = hypot(px(k, i) - px(k, scorer), py(k, i) - py(k, scorer));
      if (gap > 4) joined.delete(i);
      else if (gap < 2.1 && !joined.has(i)) joined.set(i, k);
    }
  }
  const since = arrived < 0 ? -1 : (viewFrame - arrived) / fps;
  const runStyle = style;
  if (style === "slide" && arrived >= 0 && peak < 5) style = "leap";
  const out = 1 - ease((age - secs + 0.5) / 0.7);
  const run = ease((age - 0.2) / 0.35) * (since < 0 ? 1 : 1 - ease(since / 0.3)) * out;
  const length = HOLD[style];
  const sign = since < 0 ? 0 : span(since, 0, 0.3, length, 0.5) * out;
  const settled = since < 0 ? 0 : ease((since - length) / 0.55) * out;
  // His arms come down before they go round anybody.
  const embrace = since < 0 ? 0 : ease((since - length - 0.35) / 0.6) * out;

  const acts = new Map<number, Act>();
  const beat = viewFrame / fps;
  const hands = [seeded(id, 3) < 0.75 ? 0 : 1];
  hands.push(1 - hands[0]);
  const star = act();
  acts.set(scorer, star);
  const [strong, weak] = hands.map((h) => star.arms[h]);
  const both = (w: number, pitch: number, lift: number, bend: number, palm = 0) =>
    star.arms.forEach((a) => pose(a, w, pitch, lift, bend, palm));
  const subdued = style === "quiet" || style === "hurry" || style === "resigned";
  const vigour = min(1, reaction?.intensity ?? 1);
  star.joy = subdued ? 0 : vigour * ease(age / 0.38) * out;
  // Away from the middle of the pitch is where the crowd is.
  const crowd = atan2((him.xm - f.L / 2) / f.L, (him.ym - f.W / 2) / f.W);
  const upfield = atan2(f.L / 2 - him.xm, f.W / 2 - him.ym);

  // The camera runs backwards ahead of him and stays there while he turns to
  // the crowd or a team-mate. Only when he turns right round does it ease
  // along, by angles fixed on arrival so that it never swings back.
  const place = (frame: number, slot: number) => {
    const k = Math.floor(frame),
      next = min(k + 1, f0);
    return [f.fx(lerp(px(k, slot), px(next, slot), frame - k)), f.fy(lerp(py(k, slot), py(next, slot), frame - k))];
  };
  const bearing = ([ax, ay]: number[], [bx, by]: number[]) => atan2(bx - ax, by - ay);
  const last = arrived < 0 ? viewFrame : arrived;
  const before = place(max(goal.frame, last - fps), scorer),
    spot = place(last, scorer);
  const ran = ease((hypot(spot[0] - before[0], spot[1] - before[1]) - 0.5) / 2);
  const heading = crowd + wrap(bearing(before, spot) - crowd) * ran;
  const behind =
    style === "hurry" || style === "resigned"
      ? bearing(spot, [f.L / 2, f.W / 2])
      : style === "point" && coords[provider]
        ? bearing(spot, place(last, provider))
        : heading;
  const view = heading + 0.28 + 0.5 * wrap(behind - heading) * ease((since - 0.1) / 2.4);

  // The run to the corner.
  switch (runStyle) {
    case "resigned":
      star.nod = 0.22 * run;
      break;
    case "slide":
    case "wings":
      pose(strong, run, -0.27, 1.24 + 0.13 * sin(age * 3.6), -0.42);
      pose(weak, run, 0.06, 1.02 - 0.16 * sin(age * 3.6), -0.56);
      star.roll = runStyle === "wings" ? run * 0.2 * sin(age * 2.6) : 0;
      break;
    case "leap":
    case "boxing":
    case "pumps":
    case "roar": {
      const pump = sin(beat * 9);
      pose(strong, run, -0.4, 2.3 + 0.25 * pump, -1.05 + 0.45 * pump);
      strong.fingers = 0.96;
      break;
    }
    case "hurry":
      pose(strong, run * 0.9, -0.35 + 0.35 * sin(beat * 8), 0.38, -1.85);
      break;
    case "point":
    case "salute":
    case "sky":
    case "ear":
      pose(strong, run, -0.22, 2.72, -0.16);
      break;
    case "rally":
    case "applause":
      pose(strong, run, -0.32, 1.78 + 0.22 * sin(age * 4), -0.34);
      pose(weak, run, -0.26, 1.2, -0.23);
      break;
    case "bow":
    case "badge":
      hold(strong, "crest", run);
      pose(weak, run * 0.8, -0.3, 2.3, -0.4);
      break;
  }
  star.nod -= 0.1 * run;
  // Look where he runs, not back at the ball.
  face(star, atan2(him.vx, him.vy), run * ease((him.speed - 1.5) / 1.5));

  // The signature, once he gets there.
  const s = sign,
    t = max(0, since);
  switch (style) {
    case "resigned":
      // Let the recorded stride continue. A glance to halfway, no victory pose.
      face(star, upfield, s);
      star.nod += 0.18 * s;
      break;
    case "slide":
      star.kneel = span(t, 0, 0.32, length - 0.25, 0.7) * out;
      face(star, heading, max(s, star.kneel));
      star.lean = -0.44 * s;
      star.nod -= 0.26 * s;
      both(s, -0.1, lerp(1.5, 2.05, ease((t - 0.5) / 0.6)), -0.22);
      break;
    case "leap": {
      // Load the legs before driving up, then absorb the landing.
      const flight = max(0, t - 0.24);
      star.lift = max(0, 4.905 * flight * (0.56 - flight)) * out;
      star.knee = (hands[0] ? -1 : 1) * span(flight, 0, 0.22, 0.28, 0.28) * out;
      strong.fingers = 0.98;
      star.dip = (0.095 * span(t, 0, 0.14, 0.14, 0.1) + 0.12 * span(t, 0.8, 0.13, 0.93, 0.32)) * out;
      face(star, crowd, s);
      const punch = 1 - ease((t - 0.66) / 0.3);
      pose(strong, s, lerp(-0.3 + 0.4 * sin(t * 9), -0.2, punch), lerp(0.4, 2.8, punch), lerp(-1.85, -0.25, punch));
      pose(weak, s * 0.7, 0.2, 0.55, -0.9);
      star.lean = 1.25 * star.dip + 0.07 * s * (1 - punch);
      break;
    }
    case "roar": {
      weak.fingers = 0.94;
      const shake = 0.05 * sin(beat * 34) * (1 - ease((t - 0.6) / 1.2));
      const drop = 0.5 + 0.5 * sin(t * 6.4);
      face(star, crowd, s);
      both(s, -0.42 - 0.22 * drop + shake, 0.84 - 0.1 * drop, -1.94 + 0.2 * drop + shake);
      star.lean = s * (0.26 - 0.34 * ease((t - 1.1) / 0.5));
      star.nod -= 0.3 * s;
      break;
    }
    case "point": {
      const mate = coords[provider];
      face(star, mate ? atan2(mate.xm - him.xm, mate.ym - him.ym) : crowd, s);
      // Raise the arm first, then settle it on him.
      pose(strong, s, -1.42, 0.24, -0.08);
      pose(weak, s * 0.6, 0.05, 0.4, -0.5);
      star.nod -= 0.05 * s;
      break;
    }
    case "sky":
      face(star, crowd, s);
      both(s, -0.16, 2.86, -0.12);
      star.lean = -0.13 * s;
      star.nod -= 0.4 * s;
      break;
    case "ear":
      face(star, crowd, s);
      hold(strong, "ear", s);
      pose(weak, s, -0.25, 0.95 + 0.1 * sin(t * 4), -0.35);
      star.lean = 0.1 * s;
      star.roll = 0.09 * s * (hands[0] ? -1 : 1);
      break;
    case "badge":
      face(star, crowd, s);
      hold(strong, "crest", s, max(0, sin(t * 12)) * (1 - ease((t - 1.22) / 0.28)));
      pose(weak, s, -0.4, 2.35, -0.25);
      star.nod -= 0.12 * s;
      break;
    case "wings":
      face(star, crowd + 0.5 * sin(t * 1.7), s);
      pose(strong, s, -0.26, 1.42 + 0.27 * sin(t * 3), -0.4);
      pose(weak, s, 0.11, 1.26 - 0.26 * sin(t * 3), -0.49);
      star.roll += 0.17 * s * sin(t * 3.1);
      break;
    case "bow": {
      const dip = s * span(t, 0.38, 0.55, 1.18, 0.64);
      face(star, crowd, s);
      hold(strong, "crest", s);
      pose(weak, s, 0.18 + 0.26 * dip, 0.24, -0.4);
      star.lean = 0.48 * dip;
      star.dip = 0.046 * dip;
      star.nod += 0.22 * dip - 0.07 * s;
      break;
    }
    case "boxing": {
      // Two short punches into the air, each returning to guard.
      face(star, crowd, s);
      const jab = span(t, 0.52, 0.19, 0.71, 0.29);
      const cross = span(t, 1.06, 0.21, 1.27, 0.35);
      for (const [arm, hit] of [[weak, jab], [strong, cross]] as const) {
        pose(arm, s, -0.45 - 1.12 * hit, 0.23, -1.97 + 1.73 * hit);
        arm.fingers = 0.97;
      }
      star.twist = (hands[0] ? 1 : -1) * 0.3 * (jab - cross) * s;
      star.lean = 0.095 * s * (jab + cross);
      star.dip = 0.044 * s * (1 - jab - cross);
      break;
    }
    case "salute": {
      // Find the stand, bring the palm to the brow, then wave out to it.
      const wave = ease((t - 1.22) / 0.42);
      face(star, crowd, s);
      hold(strong, "brow", s * (1 - wave));
      pose(strong, s * wave, -0.34, 2.45 - 0.32 * ease((t - 1.76) / 0.46), -0.17);
      pose(weak, s, 0.12, 0.43, -0.53);
      star.nod -= s * (0.14 - 0.12 * span(t, 0.7, 0.16, 0.86, 0.23));
      break;
    }
    case "applause": {
      const beat = abs(sin(7.4 * t + 0.35 * sin(t * 3)));
      face(star, crowd, s);
      star.arms.forEach(a => hold(a, "highClap", s, beat));
      star.nod -= s * (0.21 + 0.035 * beat);
      star.twist = s * 0.24 * sin(2.1 * t);
      break;
    }
    case "pumps": {
      // A quick pull down across the ribs, a breath, then a shorter second one.
      const pull = span(t, 0.32, 0.22, 0.64, 0.36) + 0.84 * span(t, 1.02, 0.19, 1.37, 0.48);
      face(star, crowd, s);
      pose(strong, s, -0.64 + 0.96 * pull, 1.79 - 1.38 * pull, -1.18 - 0.65 * pull);
      pose(weak, s, 0.18 - 0.57 * pull, 0.42, -1.31);
      strong.swivel = s * (1.21 - 0.88 * pull);
      weak.swivel = s * 0.22;
      weak.fingers = 0.8;
      star.twist = s * (hands[0] ? 1 : -1) * (0.19 - 0.48 * pull);
      star.lean = s * (0.24 * pull - 0.1);
      star.nod += s * (0.14 * pull - 0.13);
      star.dip = 0.055 * s * pull;
      break;
    }
    case "rally": {
      face(star, crowd, s);
      // Scoop the crowd up twice. One arm leads the other by a fraction.
      star.arms.forEach((a, k) => {
        const u = t - (k === hands[0] ? 0 : 0.09);
        const up = span(u, 0.28, 0.37, 0.76, 0.45) + span(u, 1.28, 0.33, 1.77, 0.64);
        pose(a, s, -0.51, 0.73 + 1.32 * up, -0.54 - 0.53 * up, -0.12);
        a.swivel = 1.01 * s;
        a.palmUp = s;
      });
      star.lean = 0.13 * s * cos(6 * t - 1);
      star.nod -= 0.14 * s;
      break;
    }
    case "quiet":
      // Both palms up: no offence meant.
      face(star, crowd, s);
      both(s, -0.74, 0.44, -1.55, 0.75);
      star.nod += 0.2 * s;
      break;
    case "hurry":
      face(star, upfield, max(s, settled));
      star.arms.forEach((a, side) => {
        const wave = sin(t * 7 + side * 2.6);
        pose(a, s, -0.6 + 0.4 * wave, 0.5, -1.35 - 0.45 * wave);
        hold(a, "clap", settled, abs(sin(beat * 7)));
      });
      break;
  }

  // Team-mates run to him, crowd round and share the hug.
  const order = [...joined].sort((a, b) => a[1] - b[1] || a[0] - b[0]).map(([slot]) => slot);
  // Only the pair in the embrace share a rhythm. Others follow their own arrival.
  const bounce = subdued ? 0 : vigour * (0.075 + 0.025 * surge) * max(0, sin(t * 6.2)) ** 2;
  const hugger = style === "hurry" || style === "resigned" ? -1 : (order[0] ?? -1);
  for (let i = team * 11; i < team * 11 + 11; i++) {
    const pos = coords[i];
    if (i === scorer || !pos) continue;
    const a = act();
    acts.set(i, a);
    const mood = seeded(slots[i] ?? i, 11);
    if (style === "resigned" || (reaction?.kind === "rout" && mood > vigour)) continue;
    const rx = him.xm - pos.xm,
      rz = him.ym - pos.ym;
    const d = max(0.01, hypot(rx, rz));
    const late = (0.25 + 0.5 * mood) * (1 - 0.38 * surge);
    if (d > 35 || pos.gk) {
      // Too far away to join in: both arms up where they stand.
      const w = subdued ? 0 : span(age, late, 0.35, 2.4 + 1.6 * mood + 2.3 * surge, 0.6) * out;
      a.arms.forEach((side, k) => pose(side, mood < 0.5 && k ? 0 : w, -0.2, 2.5 + 0.12 * sin(beat * 5 + i), -0.35));
      a.joy = w;
      continue;
    }
    a.joy = subdued ? 0 : vigour * ease((age - late) / 0.38) * out;
    face(a, atan2(rx, rz), ease((age - 0.3) / 0.5) * out);
    const there = joined.get(i);
    const near = there === undefined ? 0 : ease((viewFrame - there) / fps / 0.9) * (1 - ease((d - 2.4) / 1.6)) * out;
    const chase = subdued ? 0 : ease((age - late) / 0.4) * (1 - near) * out;
    a.arms.forEach((side, k) => pose(side, mood < 0.3 ? chase : mood < 0.7 && !k ? chase : 0, -0.3, 2.3 + 0.12 * sin(beat * 6 + i), -0.5));
    if (!near || there === undefined) continue;
    const rank = order.indexOf(i);
    const hug = i === hugger ? settled * near : 0;
    const gap = lerp(i === hugger ? 1.05 : 1.15, i === hugger ? 0.46 : 0.86, settled);
    const pull = max(-0.4, min(0.9, d - gap)) * near;
    a.dx = (rx / d) * pull;
    a.dz = (rz / d) * pull;
    const joinedAge = (viewFrame - there) / fps;
    const hop = max(0, sin((joinedAge - 0.42) * (5.5 + mood))) ** 2;
    a.lift = (i === hugger ? bounce : subdued || mood < 0.45 ? 0 : 0.085 * hop) * near * (1 - star.kneel);
    const nx = rx / d,
      nz = rz / d;
    if (i === hugger) {
      if (!subdued) a.arms.forEach((side) => pose(side, near * (1 - settled), -0.3, 2.2, -0.45));
      a.arms.forEach((side, k) => {
        const w = (k ? 1 : -1) * 0.15;
        reach(side, hug, him.xm + nx * 0.1 + nz * w, k ? 1.36 : 1.14, him.ym + nz * 0.1 - nx * w);
      });
      a.lean = 0.08 * hug;
      continue;
    }
    // The next two get a hand on his shoulder or head; the rest clap or jump.
    const close = rank <= 2 && !subdued ? settled * near : 0;
    const side = rank % 2;
    reach(a.arms[side], close, him.xm - nx * 0.1, rank === 1 ? 1.44 : 1.62, him.ym - nz * 0.1);
    pose(a.arms[1 - side], close, -0.35, 2.35 + 0.15 * sin(beat * 7 + i), -0.7);
    const free = near * (1 - close);
    if (subdued || mood < 0.45) a.arms.forEach((one) => hold(one, "clap", free, abs(sin(beat * 6.5 + i))));
    else a.arms.forEach((one) => pose(one, free, -0.3, 2.35 + 0.15 * sin(beat * 6 + i), -0.45));
  }

  // He hugs the first one back.
  const first = hugger >= 0 ? coords[hugger] : null;
  const friend = hugger >= 0 ? acts.get(hugger) : undefined;
  if (first && friend) {
    const fx = first.xm + friend.dx - him.xm,
      fz = first.ym + friend.dz - him.ym;
    const d = max(0.01, hypot(fx, fz));
    const close = 1 - ease((d - 0.7) / 0.6);
    const w = embrace * close;
    face(star, atan2(fx, fz), settled * close);
    star.arms.forEach((a, k) => {
      const side = (k ? 1 : -1) * 0.15;
      reach(a, w, him.xm + fx + (fx / d) * 0.1 + (fz / d) * side, k ? 1.16 : 1.38, him.ym + fz + (fz / d) * 0.1 - (fx / d) * side);
    });
    star.lift += bounce * w;
  } else if (style !== "hurry" && style !== "resigned") {
    // No partner yet. Finish facing the stand, release one forearm
    // a little later and let the recorded idle or stride take over.
    const release = settled * (1 - ease((t - length - 0.43) / 0.85));
    face(star, style === "point" ? behind : crowd, release);
    pose(strong, release * 0.72, -0.24, 0.25, -0.95);
    star.nod += 0.09 * release;
  }
  return { team, scorer, style, age, since, view, acts };
}

const seeded = (id: number, salt: number) => randomStream(Math.imul(id + 1, 69621) ^ (salt * 7919))();
