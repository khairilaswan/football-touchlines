import type { Id, LivePlayer, MatchEvent, Note, TeamStats } from "../../../types";

/** What kind of moment a line is about, for the key-moment filter. */
export type MomentKind =
  | "goal"
  | "chance"
  | "save"
  | "woodwork"
  | "foul"
  | "card"
  | "corner"
  | "free_kick"
  | "penalty"
  | "offside"
  | "injury"
  | "sub"
  | "tactical"
  | "whistle"
  | "play"
  | "analysis"
  | "colour";

/** One line of live text commentary. */
export interface Line {
  frame: number;
  minute: string;
  text: string;
  /** For styling. */
  tone: "goal" | "red" | "yellow" | "chance" | "save" | "set_piece" | "info" | "whistle" | "build" | "play" | "analysis" | "colour";
  kind: MomentKind;
  /** Who said it, for colour lines from the commentary team. */
  speaker?: string;
  /** For an offside: where the line was when the ball was played. */
  offside?: OffsideMark;
}

/** An offside call, for drawing the line in a replay. */
export interface OffsideMark {
  player: Id;
  /** The line, in metres along the pitch in the engine's frame. */
  line: number;
  /** The frame the ball was played. */
  pass: number;
}

export interface Who {
  name: (id: Id) => string;
  short: (id: Id) => string;
  team: (t: number) => string;
  /** Which side a player is on (0 home, 1 away). */
  sideOf: (id: Id) => number | undefined;
}

/** What the picture shows at one moment, sampled through the match. */
export interface Sample {
  frame: number;
  minute: number;
  stoppage: number;
  /** Ball position in metres, along the pitch and across it, and height. */
  ball: [number, number];
  height?: number;
  phase?: "held" | "free" | "dead" | "unknown";
  /** Recorded ball carrier, or null during loose balls and stoppages. */
  holder: Id | null;
  /** Replay slot of the holder (0 and 11 are the keepers). */
  holderSlot?: number;
  /** Possession so far, home and away, from the latest snapshot. */
  possession: [number, number] | null;
  /** Stats and players as of this moment, when known. */
  stats?: [TeamStats, TeamStats] | null;
  players?: LivePlayer[] | null;
}

/** Things the commentator knows before kick-off. */
export interface Setting {
  stadium: string;
  weather: string;
  competition: string;
  formations: [string, string];
  referee?: string;
  attendance?: number;
  managers?: [string | null, string | null];
  positions?: [number | null, number | null];
  playerMeta?: Record<number, { goals?: number; assists?: number; apps?: number; age?: number; position?: string }>;
}

const minuteOf = (m: number, s: number) => (s > 0 ? `${m}+${s}'` : `${m}'`);

/** Picks a phrasing that stays the same every time the line is drawn. */
function pick(frame: number, options: string[], salt = 0) {
  const h = Math.imul((frame + salt * 7919) ^ 0x9e3779b9, 2654435761) >>> 0;
  return options[h % options.length];
}

/** How far a team has got towards the goal it is attacking, as a zone name. */
export function zoneFor(team: number, ball: [number, number], length: number, width: number): "own" | "middle" | "final" | "box" {
  const along = team === 0 ? ball[0] : length - ball[0];
  if (along > length - 16.5 && Math.abs(ball[1] - width / 2) < 20) return "box";
  if (along > (2 * length) / 3) return "final";
  if (along > length / 3) return "middle";
  return "own";
}

/** The flank, from the attacking team's point of view. */
function flank(team: number, y: number, width: number): "left" | "right" | "centre" {
  // Home attack towards +x, so their left is the low-y touchline... from the
  // camera; turn it round for the away side.
  const f = y / width;
  const left = team === 0 ? f < 0.3 : f > 0.7;
  const right = team === 0 ? f > 0.7 : f < 0.3;
  return left ? "left" : right ? "right" : "centre";
}

const yards = (m: number) => Math.round(m * 1.094);

function distToGoal(team: number, ball: [number, number], length: number, width: number) {
  const gx = team === 0 ? length : 0;
  return Math.hypot(ball[0] - gx, ball[1] - width / 2);
}

function ordinal(n: number) {
  return n === 2 ? "second" : n === 3 ? "third" : n === 4 ? "fourth" : `${n}th`;
}

/**
 * Builds the commentary from events, notes and the sampled picture. The
 * commentator calls the play as it happens: passes, switches, crosses,
 * tackles, runs and saves, with the flank and the danger, plus set pieces,
 * cards, the score's story and a word on how the game is going every few
 * minutes. Every line is drawn from the match itself; nothing is invented.
 */
export function buildCommentary(
  events: MatchEvent[],
  notes: Note[],
  samples: Sample[],
  fps: number,
  w: Who,
  length: number,
  width: number,
  setting?: Setting,
): Line[] {
  const lines: Line[] = [];
  const sorted = [...events].sort((a, b) => a.frame - b.frame);
  const sec = (f: number) => f / fps;
  const ballAt = (f: number): [number, number] | null => {
    if (!samples.length) return null;
    let best = samples[0];
    for (const s of samples) {
      if (s.frame > f) break;
      best = s;
    }
    return best.ball;
  };

  // ----- events --------------------------------------------------------
  const goalEvents = sorted.filter((e) => e.kind.type === "goal");
  const penaltyNotes = notes.filter((n) => n.kind.type === "penalty").sort((a, b) => a.frame - b.frame);
  const penaltyFrames = new Set<number>(penaltyNotes.map((n) => n.frame));
  const penaltyCardNoteFrames = new Set<number>(
    notes
      .filter(
        (n) =>
          n.kind.type === "tactical" &&
          (n.kind.text.startsWith("PENALTY & RED CARD!") || n.kind.text.startsWith("Penalty and a yellow card")),
      )
      .map((n) => n.frame),
  );
  const consumedPenaltyNotes = new Set<number>();
  const isPenaltyShot = (e: MatchEvent): boolean => {
    const window = Math.max(10, Math.round(fps * 90));
    let matchIdx = -1;
    for (let i = 0; i < penaltyNotes.length; i++) {
      const pn = penaltyNotes[i];
      if (pn.frame > e.frame) break;
      if (pn.team === e.team && e.frame - pn.frame <= window && !consumedPenaltyNotes.has(i)) {
        matchIdx = i;
      }
    }
    if (matchIdx >= 0) {
      consumedPenaltyNotes.add(matchIdx);
      return true;
    }
    return false;
  };
  const shotGoalWindow = Math.max(2, Math.round(fps * 3));
  const saveGoalWindow = Math.max(2, Math.round(fps * 1.2));
  const partOfGoal = (e: MatchEvent) => {
    if (e.kind.type === "shot") {
      return goalEvents.some((g) => g.team === e.team && g.frame >= e.frame - 1 && g.frame - e.frame <= shotGoalWindow);
    }
    if (e.kind.type === "save") {
      return goalEvents.some((g) => Math.abs(g.frame - e.frame) <= saveGoalWindow);
    }
    return false;
  };
  const score: [number, number] = [0, 0];
  const goalsBy = new Map<Id, number>();
  const yellows = new Map<Id, number>();
  let lastShot: { frame: number; xg: number; player: Id; team: number } | null = null;
  const lastFoul = (team: number, before: number) => {
    let found: Note | null = null;
    for (const n of notes) {
      if (n.frame > before) break;
      if (n.kind.type === "foul" && n.team === team && before - n.frame < fps * 30) found = n;
    }
    return found;
  };
  for (const e of sorted) {
    const k = e.kind;
    const at = { frame: e.frame, minute: minuteOf(e.minute, e.stoppage) };
    const side = w.team(e.team);
    const other = w.team(1 - e.team);
    switch (k.type) {
      case "kickoff": {
        const s = setting;
        const intro = s
          ? pick(e.frame, [
              `Welcome to ${s.stadium}, where ${w.team(0)} take on ${w.team(1)}${s.competition ? ` in the ${s.competition}` : ""}. ${weatherLine(s.weather)}`,
              `${s.stadium} is ready. ${w.team(0)} against ${w.team(1)}${s.competition ? `, ${s.competition}` : ""}. ${weatherLine(s.weather)}`,
            ])
          : `${w.team(0)} against ${w.team(1)}.`;
        lines.push({ ...at, minute: "", text: intro, tone: "info", kind: "whistle" });
        if (s) lines.push({ ...at, minute: "", text: `${w.team(0)} line up in a ${s.formations[0]}, ${w.team(1)} go with a ${s.formations[1]}.`, tone: "info", kind: "analysis" });
        lines.push({ ...at, text: pick(e.frame, ["And we are off! The referee gets the match under way.", "Peep! We're under way.", "The whistle goes and the ball is rolling."]), tone: "whistle", kind: "whistle" });
        break;
      }
      case "goal": {
        if (e.team < 2) score[e.team]++;
        const who = w.name(k.scorer);
        const n = (goalsBy.get(k.scorer) ?? 0) + 1;
        goalsBy.set(k.scorer, n);
        const [a, b] = e.team === 0 ? [score[0], score[1]] : [score[1], score[0]];
        const story =
          a === b
            ? pick(e.frame, [`${side} are level!`, "All square!", `${side} draw level!`])
            : a === b + 1 && a === 1
              ? pick(e.frame, [`${side} lead!`, `${side} are in front!`])
              : a === b + 1
                ? e.minute >= 80
                  ? `${side} have surely won it!`
                  : `${side} back in front!`
                : a < b
                  ? pick(e.frame, [`${side} pull one back. Game on?`, `A lifeline for ${side}!`])
                  : pick(e.frame, [`${side} extend the lead.`, `That's ${a} for ${side}, and ${other} are reeling.`]);
        let text: string;
        if (k.own_goal) text = pick(e.frame, [`OWN GOAL! Calamity! ${who} turns it past his own keeper! ${story}`, `Oh no! ${who} slices it into his own net! ${story}`]);
        else if (k.penalty) text = pick(e.frame, [`GOAL! ${who} sends the keeper the wrong way from the spot! ${story}`, `GOAL! ${who} buries the penalty, high into the corner! ${story}`, `GOAL! Ice cold from ${who}. The keeper goes one way, the ball the other. ${story}`]);
        else {
          const ball = ballAt(e.frame - fps);
          const d = ball ? distToGoal(e.team, ball, length, width) : 12;
          const range = d > 22 ? pick(e.frame, [`from fully ${yards(d)} yards`, `from way out`], 2) : d < 9 ? pick(e.frame, ["from close range", "from six yards"], 3) : `from ${yards(d)} yards`;
          text = pick(e.frame, [
            `GOAL! ${who} scores ${range}! ${story}`,
            `GOAL! ${who} finds the net ${range}! ${story}`,
            `GOAL! What a finish from ${who}, ${range}! ${story}`,
            `GOAL! ${who} makes no mistake ${range}! ${story}`,
          ]);
        }
        if (k.assist !== null && !k.own_goal) text += " " + pick(e.frame, [`Lovely work from ${w.short(k.assist)} to set it up.`, `${w.short(k.assist)} with the assist.`, `The ball from ${w.short(k.assist)} was perfect.`], 5);
        if (n === 2 && !k.own_goal) text += ` That's his second of the game!`;
        if (n === 3 && !k.own_goal) text += ` HAT-TRICK for ${who}! The match ball is his!`;
        if (n > 3 && !k.own_goal) text += ` His ${ordinal(n)} of the day!`;
        text += ` ${w.team(0)} ${score[0]}–${score[1]} ${w.team(1)}.`;
        lines.push({ ...at, text, tone: "goal", kind: "goal" });
        break;
      }
      case "shot": {
        const penaltyKick = isPenaltyShot(e);
        lastShot = { frame: e.frame, xg: k.xg, player: k.player, team: e.team };
        if (partOfGoal(e)) break;
        const who = w.name(k.player);
        if (penaltyKick) {
          const text = k.on_target
            ? pick(e.frame, [`${who} steps up from the spot and strikes it towards goal...`, `${who} drives the penalty low towards the corner...`])
            : pick(e.frame, [`PENALTY MISSED! ${who} drags it wide of the post!`, `OFF TARGET! ${who} blazes the penalty over the bar!`]);
          lines.push({ ...at, text, tone: "chance", kind: "chance" });
          break;
        }
        const ball = ballAt(e.frame);
        const d = ball ? distToGoal(e.team, ball, length, width) : 18;
        const where = d > 22 ? `from ${yards(d)} yards` : d < 10 ? "from close in" : `from the edge of the box`;
        let text: string;
        if (k.xg >= 0.3)
          text = k.on_target
            ? pick(e.frame, [`HUGE chance! ${who} is clean through and shoots ${where}...`, `${who} has the goal at his mercy ${where}...`, `Big chance for ${side}! ${who} lets fly ${where}...`])
            : pick(e.frame, [`What a miss! ${who} had to score ${where}, but it's wide!`, `Oh, how has he missed that? ${who} ${where}, and it flies past the post!`, `${who} somehow puts it wide ${where}. He holds his head in his hands.`]);
        else if (k.xg >= 0.12)
          text = k.on_target
            ? pick(e.frame, [`${who} gets a sight of goal and hits it ${where}...`, `Good opening for ${side}. ${who} shoots ${where}...`, `${who} creates a yard and fires ${where}...`])
            : pick(e.frame, [`${who} shoots ${where} but drags it wide.`, `Decent chance, but ${who} skies it ${where}.`, `${who} curls one ${where}, just past the far post.`]);
        else
          text = k.on_target
            ? pick(e.frame, [`${who} tries his luck ${where}. On target.`, `A speculative effort from ${who} ${where}, straight at the keeper.`, `${who} hits it ${where}, a comfortable one to deal with.`])
            : pick(e.frame, [`${who} tries his luck ${where}. Well over.`, `Ambitious from ${who}, ${where}, and it's high and wide.`, `${who} shoots ${where}. Row Z.`]);
        lines.push({ ...at, text, tone: "chance", kind: "chance" });
        break;
      }
      case "save": {
        if (partOfGoal(e)) break;
        const who = w.name(k.keeper);
        const big = lastShot && e.frame - lastShot.frame < fps * 3 && lastShot.xg >= 0.25;
        const text = big
          ? pick(e.frame, [`WHAT A SAVE! ${who} flies across to keep it out!`, `Brilliant from ${who}! A fingertip, and it's out!`, `${who} spreads himself and blocks with his legs! Superb!`])
          : pick(e.frame, [`Saved by ${who}, who gathers comfortably.`, `${who} gets down well and holds on.`, `Good hands from ${who}.`, `${who} parries it away.`]);
        lines.push({ ...at, text, tone: "chance", kind: "save" });
        break;
      }
      case "yellow": {
        const n = (yellows.get(k.player) ?? 0) + 1;
        yellows.set(k.player, n);
        const foul = lastFoul(e.team, e.frame);
        const why = foul && foul.kind.type === "foul" ? ` for that challenge on ${w.short(foul.kind.victim)}` : "";
        lines.push({
          ...at,
          text: pick(e.frame, [`The referee reaches for his pocket. Yellow card for ${w.name(k.player)}${why}.`, `${w.name(k.player)} is booked${why}. He'll have to be careful now.`, `Yellow card, ${w.name(k.player)} (${side})${why}. No complaints.`]),
          tone: "yellow",
          kind: "card",
        });
        break;
      }
      case "red": {
        const second = (yellows.get(k.player) ?? 0) >= 1;
        lines.push({
          ...at,
          text: second
            ? `SECOND YELLOW! ${w.name(k.player)} has to go! ${side} are down to ten, and he's let his team-mates down.`
            : pick(e.frame, [`RED CARD! Straight red for ${w.name(k.player)}! ${side} are down to ten men!`, `OFF! ${w.name(k.player)} is sent off! That changes everything for ${side}.`]),
          tone: "red",
          kind: "card",
        });
        break;
      }
      case "injury":
        lines.push({ ...at, text: pick(e.frame, [`${w.name(k.player)} is down and holding his leg. The physio is on.`, `Concern for ${side}: ${w.name(k.player)} stays down after that one.`, `${w.name(k.player)} pulls up. That doesn't look good.`]), tone: "info", kind: "injury" });
        break;
      case "substitution":
        lines.push({ ...at, text: pick(e.frame, [`${side} make a change: ${w.name(k.on)} replaces ${w.name(k.off)}.`, `Change for ${side}. Off comes ${w.name(k.off)}, on goes ${w.name(k.on)}.`, `${w.name(k.off)} makes way for ${w.name(k.on)}. Fresh legs for ${side}.`]), tone: "info", kind: "sub" });
        break;
      case "half_time":
        lines.push({ ...at, text: `The referee blows for half-time. ${w.team(0)} ${score[0]}–${score[1]} ${w.team(1)}. The teams will change ends for the second half.`, tone: "whistle", kind: "whistle" });
        break;
      case "full_time": {
        const res = score[0] === score[1] ? "Honours even." : `${w.team(score[0] > score[1] ? 0 : 1)} take the win.`;
        lines.push({ ...at, text: `FULL TIME! ${w.team(0)} ${score[0]}–${score[1]} ${w.team(1)}. ${res}`, tone: "whistle", kind: "whistle" });
        break;
      }
      case "extra_time":
        lines.push({ ...at, text: "Level after ninety minutes: we go to extra time. Legs are heavy out there.", tone: "whistle", kind: "whistle" });
        break;
      case "penalties":
        lines.push({ ...at, minute: "", text: `The shoot-out ends ${k.home}–${k.away}.`, tone: "whistle", kind: "whistle" });
        break;
    }
  }

  // ----- notes ---------------------------------------------------------
  for (const n of notes) {
    const at = { frame: n.frame, minute: minuteOf(n.minute, n.stoppage) };
    const k = n.kind;
    const side = w.team(n.team);
    switch (k.type) {
      case "foul": {
        if (penaltyCardNoteFrames.has(n.frame)) break;
        if (penaltyFrames.has(n.frame)) {
          lines.push({
            ...at,
            text: pick(n.frame, [
              `Foul in the box by ${w.name(k.offender)} on ${w.short(k.victim)}!`,
              `${w.short(k.victim)} is brought down inside the area by ${w.name(k.offender)}!`,
            ]),
            tone: "info",
            kind: "foul",
          });
          break;
        }
        const ball = ballAt(n.frame);
        const victimSide = 1 - n.team;
        const zone = ball ? zoneFor(victimSide, ball, length, width) : "middle";
        const where = zone === "final" || zone === "box" ? " in a dangerous area" : zone === "own" ? " deep in his own half" : "";
        lines.push({
          ...at,
          text: pick(n.frame, [`Foul by ${w.name(k.offender)} on ${w.short(k.victim)}${where}.`, `${w.name(k.offender)} clips ${w.short(k.victim)}${where}. Free kick.`, `${w.short(k.victim)} goes down under a challenge from ${w.name(k.offender)}${where}.`, `Late from ${w.name(k.offender)}, and ${w.short(k.victim)} is left in a heap${where}.`]),
          tone: "info",
          kind: "foul",
        });
        break;
      }
      case "advantage":
        lines.push({
          ...at,
          text: pick(n.frame, [`${w.name(k.offender)} catches ${w.short(k.victim)}, but the referee waves play on. Advantage ${w.team(1 - n.team)}.`, `Foul by ${w.name(k.offender)}, and the referee lets it go: good advantage played.`, `${w.short(k.victim)} is clipped, but the referee's arms are out. Play on!`]),
          tone: "info",
          kind: "foul",
        });
        break;
      case "penalty_waved":
        lines.push({
          ...at,
          text: pick(n.frame, [`${w.short(k.victim)} goes down in the box! ${side} scream for a penalty... the referee says no!`, `Penalty shout for ${side}! ${w.short(k.victim)} is on the floor, but the referee waves it away.`, `Was that a penalty? ${w.short(k.victim)} certainly thinks so. The referee does not.`]),
          tone: "chance",
          kind: "foul",
        });
        break;
      case "free_kick":
        lines.push({ ...at, text: pick(n.frame, [`Free kick to ${side} within shooting range. ${w.name(k.taker)} stands over it, the wall lines up.`, `${w.name(k.taker)} places the ball. This is in his range.`]), tone: "set_piece", kind: "free_kick" });
        break;
      case "penalty":
        lines.push({ ...at, text: pick(n.frame, [`PENALTY to ${side}! ${w.name(k.taker)} grabs the ball. Can he hold his nerve?`, `The referee points to the spot! Penalty, ${side}! ${w.name(k.taker)} to take.`]), tone: "set_piece", kind: "penalty" });
        break;
      case "corner":
        lines.push({ ...at, text: pick(n.frame, [`Corner to ${side}. ${w.name(k.taker)} jogs over to take it.`, `${w.name(k.taker)} swings in a corner for ${side}...`, `${side} win a corner. Bodies in the box.`]), tone: "set_piece", kind: "corner" });
        break;
      case "tactical":
        if (k.text.startsWith("RED CARD ON THE TOUCHLINE!")) {
          lines.push({ ...at, text: k.text, tone: "red", kind: "card" });
        } else if (k.text.startsWith("Manager booked:")) {
          lines.push({ ...at, text: k.text, tone: "yellow", kind: "card" });
        } else {
          lines.push({ ...at, text: `${side}: ${k.text}`, tone: "info", kind: "tactical" });
        }
        break;
      case "offside":
        lines.push({
          ...at,
          text: k.chance
            ? pick(n.frame, [`${w.name(k.player)} is through on goal... but the flag is up! Offside, and a big chance goes begging for ${side}.`, `The linesman's flag kills it! ${w.name(k.player)} had a clear run at goal, but he was offside.`])
            : pick(n.frame, [`Offside. ${w.name(k.player)} went too early.`, `The flag goes up against ${w.name(k.player)}.`, `${w.name(k.player)} is caught offside.`]),
          tone: k.chance ? "chance" : "info",
          kind: "offside",
          offside: k.line && k.pass_frame ? { player: k.player, line: k.line, pass: k.pass_frame } : undefined,
        });
        break;
      case "woodwork":
        lines.push({
          ...at,
          text: k.bar
            ? pick(n.frame, [`OFF THE BAR! ${w.name(k.player)} rattles the crossbar!`, `CROSSBAR! ${w.name(k.player)} so nearly scores! The whole stand gasps.`])
            : pick(n.frame, [`OFF THE POST! ${w.name(k.player)} hits the woodwork!`, `${w.name(k.player)} strikes the post! Inches away!`, `POST! ${w.name(k.player)} can't believe it!`]),
          tone: "chance",
          kind: "woodwork",
        });
        break;
      case "var_disallowed":
        lines.push({
          ...at,
          text: `NO GOAL! VAR rules out ${w.name(k.scorer)}'s strike — ${k.reason}! Huge drama!`,
          tone: "red",
          kind: "goal",
        });
        break;
      case "tactical_foul":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `CYNICAL FOUL! ${w.name(k.offender)} drags down ${w.short(k.victim)} to kill the counter-attack — taking one for the team.`,
            `Professional foul by ${w.name(k.offender)} on ${w.short(k.victim)} to stop the breakaway!`,
          ]),
          tone: "yellow",
          kind: "card",
        });
        break;
      case "keeper_up":
        lines.push({
          ...at,
          text: `THE GOALKEEPER IS UP! ${w.name(k.keeper)} sprints into the opposition penalty area for the late corner!`,
          tone: "chance",
          kind: "corner",
        });
        break;
      case "throw_in":
        lines.push({
          ...at,
          text: k.long
            ? pick(n.frame, [
                `Long throw coming from ${w.name(k.taker)}! ${side} pack the penalty box.`,
                `${w.name(k.taker)} wipes the ball down and winds up for a huge throw into the area!`,
                `Dangerous long throw for ${side} — ${w.name(k.taker)} launches it towards the box!`,
              ])
            : pick(n.frame, [
                `Throw-in to ${side}. ${w.name(k.taker)} looks for an option down the line.`,
                `${w.name(k.taker)} takes the throw-in for ${side}.`,
                `Out off the touchline. ${side} restart with a throw from ${w.name(k.taker)}.`,
              ]),
          tone: k.long ? "set_piece" : "play",
          kind: "play",
        });
        break;
      case "goal_kick":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Goal kick to ${side}. ${w.name(k.taker)} sets the ball down and surveys his options.`,
            `${w.name(k.taker)} takes the goal kick for ${side}.`,
            `Restart from the six-yard box — ${w.name(k.taker)} plays it out for ${side}.`,
          ]),
          tone: "play",
          kind: "play",
        });
        break;
      case "one_two":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Lovely one-two between ${w.name(k.passer)} and ${w.short(k.partner)}! That slices right through the defence.`,
            `Crisp give-and-go! ${w.name(k.passer)} plays it into ${w.short(k.partner)} and sprints onto the return ball.`,
          ]),
          tone: "chance",
          kind: "play",
        });
        break;
      case "hospital_pass":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Oh, that's a hospital pass from ${w.name(k.passer)} — ${w.short(k.victim)} is immediately clattered!`,
            `${w.name(k.passer)} leaves ${w.short(k.victim)} completely exposed with a short ball into heavy pressure.`,
          ]),
          tone: "yellow",
          kind: "play",
        });
        break;
      case "nutmeg":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `MEGS! ${w.name(k.attacker)} slips it right through ${w.short(k.defender)}'s legs — the crowd loves it!`,
            `Audacious nutmeg by ${w.name(k.attacker)} on ${w.short(k.defender)}! Pure street football.`,
          ]),
          tone: "chance",
          kind: "play",
        });
        break;
      case "shepherding":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Textbook shepherding from ${w.name(k.defender)}, showing ${w.short(k.attacker)} down the line with nowhere to go.`,
            `Smart defending by ${w.name(k.defender)} — angles his body well and forces ${w.short(k.attacker)} wide.`,
          ]),
          tone: "play",
          kind: "play",
        });
        break;
      case "near_post_flick":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Glancing near-post flick from ${w.name(k.flicker)} across the face of goal towards ${w.short(k.target)}!`,
            `${w.name(k.flicker)} wins the near-post header and flicks it on for ${w.short(k.target)}!`,
          ]),
          tone: "chance",
          kind: "chance",
        });
        break;
      case "panenka":
        lines.push({
          ...at,
          text: k.scored
            ? `A PANENKA! ${w.name(k.taker)} ice-cold chips it straight down the middle as the keeper dives out of the way!`
            : `OH NO! ${w.name(k.taker)} tries a Panenka down the middle — and the keeper reads it and catches it standing still!`,
          tone: k.scored ? "goal" : "save",
          kind: "goal",
        });
        break;
      case "olympic_goal":
        lines.push({
          ...at,
          text: `AN OLYMPIC GOAL!! ${w.name(k.taker)} has curled that straight into the net directly from the corner flag! Unbelievable!`,
          tone: "goal",
          kind: "goal",
        });
        break;
      case "third_man_run":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Brilliant third-man combination! ${w.short(k.passer)} into ${w.short(k.layoff)}, first-time lay-off to release ${w.name(k.runner)}!`,
            `Modern positional play at its best — ${w.short(k.layoff)} cushions the lay-off and sends ${w.name(k.runner)} streaming through!`,
          ]),
          tone: "chance",
          kind: "play",
        });
        break;
      case "dummy_leave":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Clever dummy by ${w.name(k.dummy)}! Lets it run right through his legs to ${w.short(k.receiver)}!`,
            `Smart step-over leave from ${w.name(k.dummy)} — freezes the marker and opens space for ${w.short(k.receiver)}.`,
          ]),
          tone: "chance",
          kind: "play",
        });
        break;
      case "trivela":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Gorgeous trivela from ${w.name(k.passer)}! Bends it with the outside of the boot toward ${w.short(k.target)}.`,
            `Outside of the boot from ${w.name(k.passer)} — sublime technique to pick out ${w.short(k.target)}!`,
          ]),
          tone: "chance",
          kind: "play",
        });
        break;
      case "switch_of_play":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Hollywood diagonal from ${w.name(k.passer)}! Switches the play all the way across to ${w.short(k.target)}.`,
            `Crisp cross-field switch by ${w.name(k.passer)} to find ${w.short(k.target)} in acres of space.`,
          ]),
          tone: "play",
          kind: "play",
        });
        break;
      case "backheel":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Cheeky backheel from ${w.name(k.passer)} to tee up ${w.short(k.target)}!`,
            `Flair in the final third — ${w.name(k.passer)} flicks a backheel into ${w.short(k.target)}'s path!`,
          ]),
          tone: "chance",
          kind: "play",
        });
        break;
      case "cruyff_turn":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Cruyff turn by ${w.name(k.attacker)}! Sends ${w.short(k.defender)} sliding past into thin air!`,
            `Sharp chop-back from ${w.name(k.attacker)} — leaves ${w.short(k.defender)} completely wrong-footed!`,
          ]),
          tone: "chance",
          kind: "play",
        });
        break;
      case "corner_shielding":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Game management from ${w.name(k.player)}, shielding the ball by the corner flag to eat up precious seconds.`,
            `${w.name(k.player)} backs into his marker near the corner flag — textbook late-game clock management.`,
          ]),
          tone: "play",
          kind: "play",
        });
        break;
      case "cut_back":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Dangerous cut-back from the byline by ${w.name(k.passer)} towards ${w.short(k.target)} at the penalty spot!`,
            `${w.name(k.passer)} gets to the byline and pulls it back cleanly for ${w.short(k.target)}!`,
          ]),
          tone: "chance",
          kind: "chance",
        });
        break;
      case "chip_shot":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Delicate chip from ${w.name(k.shooter)} over the rushing goalkeeper!`,
            `${w.name(k.shooter)} spots the keeper off his line and tries an audacious lob!`,
          ]),
          tone: "chance",
          kind: "chance",
        });
        break;
      case "bicycle_kick":
        lines.push({
          ...at,
          text: `ACROBATIC BICYCLE KICK BY ${w.name(k.shooter)}!! Overhead effort — the stadium holds its breath!`,
          tone: "chance",
          kind: "chance",
        });
        break;
      case "scorpion_kick":
        lines.push({
          ...at,
          text: `A SCORPION KICK!! ${w.name(k.shooter)} throws himself forward with an outrageous backheel volley!`,
          tone: "chance",
          kind: "chance",
        });
        break;
      case "quick_free_kick":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Quick free kick taken by ${w.name(k.taker)}! Catches the defence napping and finds ${w.short(k.target)}!`,
            `Smart awareness from ${w.name(k.taker)} — plays the free kick early to ${w.short(k.target)} before the wall can set.`,
          ]),
          tone: "set_piece",
          kind: "play",
        });
        break;
      case "under_wall_free_kick":
        lines.push({
          ...at,
          text: k.blocked_by_excluder
            ? `${w.name(k.taker)} tries to slip the free kick under the jumping wall — but the draft excluder lying behind blocks it cleanly!`
            : `CLEVER! ${w.name(k.taker)} drills a low daisy-cutter straight underneath the jumping wall!`,
          tone: k.blocked_by_excluder ? "save" : "chance",
          kind: "chance",
        });
        break;
      case "goal_line_clearance":
        lines.push({
          ...at,
          text: `HEROIC GOAL-LINE CLEARANCE!! ${w.name(k.defender)} throws himself back to hook it off the very line!`,
          tone: "save",
          kind: "chance",
        });
        break;
      case "offside_trap":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Textbook offside trap! ${w.name(k.line_leader)} marshals the back line to step up in unison and catch ${w.short(k.caught)}.`,
            `Synchronised step-up led by ${w.name(k.line_leader)} — ${w.short(k.caught)} is left stranded offside.`,
          ]),
          tone: "play",
          kind: "play",
        });
        break;
      case "sweeper_clearance":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Brave sweeper-keeping from ${w.name(k.keeper)}, racing well outside his box to clear the danger!`,
            `${w.name(k.keeper)} reads the ball over the top and sprints out like an extra centre-back to clear!`,
          ]),
          tone: "save",
          kind: "play",
        });
        break;
      case "double_save":
        lines.push({
          ...at,
          text: `SENSATIONAL DOUBLE SAVE BY ${w.name(k.keeper)}!! Springs right back up to deny the rebound too!`,
          tone: "save",
          kind: "chance",
        });
        break;
      case "quick_counter_dist":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Rapid counter-attack distribution from ${w.name(k.keeper)} — launches it straight out to ${w.short(k.target)}!`,
            `${w.name(k.keeper)} wastes no time and fires a quick side-volley forward to spring ${w.short(k.target)}!`,
          ]),
          tone: "chance",
          kind: "play",
        });
        break;
      case "simulation":
        lines.push({
          ...at,
          text: k.booked
            ? `DIVE! The referee isn't buying it — ${w.name(k.player)} goes into the book for simulation!`
            : `Controversial tumble in the box by ${w.name(k.player)}!`,
          tone: "yellow",
          kind: "card",
        });
        break;
      case "shirt_pull":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Blatant shirt pull by ${w.name(k.offender)} on ${w.short(k.victim)} to halt the break!`,
            `${w.name(k.offender)} grabs a fistful of ${w.short(k.victim)}'s jersey — cynical tactical foul!`,
          ]),
          tone: "yellow",
          kind: "card",
        });
        break;
      case "keeper_mind_games":
        lines.push({
          ...at,
          text: pick(n.frame, [
            `Mind games on the line! ${w.name(k.keeper)} points and dances along the goal line to unsettle ${w.short(k.taker)}.`,
            `${w.name(k.keeper)} tries to get inside ${w.short(k.taker)}'s head before the spot kick.`,
          ]),
          tone: "set_piece",
          kind: "chance",
        });
        break;
    }
  }
  lines.sort((a, b) => a.frame - b.frame);

  // ----- play by play from the picture ---------------------------------
  const fill: Line[] = [];
  const keyAt = lines.filter((l) => l.kind !== "analysis").map((l) => l.frame);
  let ki = 0;
  let lastLine = -Infinity;
  let lastSummary = 0;
  const now: [number, number] = [0, 0];
  const goals = sorted.filter((e) => e.kind.type === "goal" && e.team < 2);
  let gi = 0;
  let prev: Sample | null = null;
  let carrierSince: Sample | null = null;
  let lastTeam: number | undefined;
  let spell = 0; // passes in this spell of possession
  let lastOut = -Infinity;
  let stoppageSaid = new Set<number>();
  let saidLate = false;
  const usedFacts = new Set<string>();
  let lastFactAt = -Infinity;
  // Dead-ball windows (goal kicks, throw-ins, corners, free kicks) are ideal moments
  // for broadcast-style stats and background nuggets about the game, teams, players & staff.
  const deadBallNotes = notes
    .filter((n) => n.kind.type === "goal_kick" || n.kind.type === "throw_in" || n.kind.type === "corner" || n.kind.type === "free_kick")
    .sort((a, b) => a.frame - b.frame);
  let di = 0;
  // Share of time each side has had the ball in the opponent's half lately.
  const territory: number[] = [];
  for (const s of samples) {
    if (s.frame === 0) {
      prev = s;
      continue;
    }
    while (ki < keyAt.length && keyAt[ki] <= s.frame) ki++;
    while (gi < goals.length && goals[gi].frame <= s.frame) now[goals[gi++].team]++;
    while (di < deadBallNotes.length && deadBallNotes[di].frame < s.frame - fps * 2) di++;
    const recentDead = di < deadBallNotes.length && Math.abs(deadBallNotes[di].frame - s.frame) <= fps * 2.5 ? deadBallNotes[di] : null;
    const sinceEvent = ki > 0 ? sec(s.frame) - sec(keyAt[ki - 1]) : Infinity;
    const untilEvent = ki < keyAt.length ? sec(keyAt[ki]) - sec(s.frame) : Infinity;
    const sinceLine = sec(s.frame) - sec(lastLine);
    const at = { frame: s.frame, minute: minuteOf(s.minute, s.stoppage) };
    const team = s.holder === null ? undefined : w.sideOf(s.holder);
    if (team !== undefined) territory.push(zoneFor(team, s.ball, length, width) === "own" ? -1 : team === 0 ? 1 : 0);
    const push = (text: string, kind: MomentKind = "play", tone: Line["tone"] = "play") => {
      fill.push({ ...at, text, tone, kind });
      lastLine = s.frame;
    };

    // Added time and the closing stages.
    if (s.stoppage === 1 && !stoppageSaid.has(s.minute)) {
      stoppageSaid.add(s.minute);
      push(pick(s.frame, [`The board goes up: we're into added time.`, `Into stoppage time now.`, `The fourth official signals added time.`]), "analysis", "analysis");
      continue;
    }
    if (!saidLate && s.minute === 85 && s.stoppage === 0 && sinceEvent > 4) {
      saidLate = true;
      const d = now[0] - now[1];
      push(
        d === 0
          ? `Five minutes left, and it's ${now[0]}–${now[1]}. Who wants it more?`
          : `Five minutes to go. ${w.team(d > 0 ? 0 : 1)} are hanging on to their lead; ${w.team(d > 0 ? 1 : 0)} need something special.`,
        "analysis",
        "analysis",
      );
      continue;
    }

    // Dead-ball broadcast nugget: during a goal kick, throw-in, corner or free kick,
    // drop a suitable stat/info line about the match, teams, players, manager or referee.
    if (recentDead && s.minute >= 5 && sec(s.frame) - lastFactAt >= 210 && untilEvent > 2) {
      const nugget = deadBallNugget(recentDead.kind.type, s, w, now, setting, usedFacts);
      if (nugget) {
        lastFactAt = sec(s.frame);
        push(nugget, "analysis", "analysis");
        prev = s;
        continue;
      }
    }

    // A word on how it is going, about every eight minutes.
    if (s.stoppage === 0 && s.minute >= 8 && s.minute >= lastSummary + 8 && sinceEvent > 8 && untilEvent > 4) {
      lastSummary = s.minute;
      const text = summary(s, w, now, territory.slice(-90), setting, usedFacts);
      if (text) {
        push(text, "analysis", "analysis");
        continue;
      }
    }

    // Ball out of play (fallback for legacy replays without throw_in notes).
    if (prev && (s.ball[1] < 0 || s.ball[1] > width) && !(prev.ball[1] < 0 || prev.ball[1] > width) && sec(s.frame) - lastOut > 25 && sinceEvent > 3 && untilEvent > 3) {
      lastOut = sec(s.frame);
      const t = lastTeam !== undefined ? w.team(1 - lastTeam) : "";
      if (t) push(pick(s.frame, [`Out for a throw-in. ${t} to take it.`, `It runs out of play. Throw to ${t}.`, `Over the touchline. ${t} throw.`]));
      prev = s;
      continue;
    }

    // Possession changes and passes.
    const before = prev?.holder ?? null;
    if (s.holder !== null && before !== null && s.holder !== before && team !== undefined && prev) {
      const beforeTeam = w.sideOf(before);
      const moved = Math.hypot(s.ball[0] - prev.ball[0], s.ball[1] - prev.ball[1]);
      const who = w.name(s.holder);
      const from = w.short(before);
      const zone = zoneFor(team, s.ball, length, width);
      const fromZone = zoneFor(team, prev.ball, length, width);
      const side = w.team(team);
      const keeper = s.holderSlot === 0 || s.holderSlot === 11;
      if (beforeTeam === team) {
        spell++;
        const gain = team === 0 ? s.ball[0] - prev.ball[0] : prev.ball[0] - s.ball[0];
        const switched = Math.abs(s.ball[1] - prev.ball[1]) > 28;
        const wide = flank(team, prev.ball[1], width) !== "centre";
        let text: string | null = null;
        if (zone === "box" && fromZone !== "box" && wide && fromZone === "final")
          text = pick(s.frame, [`${from} whips a cross in from the ${flank(team, prev.ball[1], width)}... ${who} is there!`, `Cross from ${from}, and ${who} gets on the end of it in the box!`, `${from} delivers from wide, ${who} waiting in the area!`]);
        else if (zone === "box" && fromZone !== "box")
          text = pick(s.frame, [`${from} threads it through to ${who} in the box!`, `Lovely ball from ${from}. ${who} is in!`, `${from} slips ${who} in behind! Danger!`]);
        else if (switched && moved > 28)
          text = pick(s.frame, [`${from} switches play to ${who} on the ${flank(team, s.ball[1], width)}.`, `A raking cross-field ball from ${from} finds ${who}.`, `${from} changes the angle, out to ${who}.`]);
        else if (moved > 32 && gain > 20)
          text = pick(s.frame, [`${from} goes long, and ${who} brings it down.`, `Long ball from ${from}, ${who} wins it.`, `${from} launches it forward towards ${who}.`]);
        else if (zone === "final" && fromZone !== "final" && fromZone !== "box")
          text = pick(s.frame, [`${side} break into the final third, ${from} to ${who}.`, `${from} finds ${who} between the lines.`, `Nice pass from ${from}, ${who} turns towards goal.`]);
        else if (keeper && gain < 0) text = pick(s.frame, [`${from} plays it back to the keeper, ${who}.`, `Back to ${who} in goal. ${side} reset.`]);
        else if (spell >= 6 && sinceLine > 6) text = pick(s.frame, [`${side} are stringing the passes together now. ${from} to ${who}.`, `Patient from ${side}. ${spell} passes in this move, ${who} has it.`, `${side} keep it ticking. ${from}, ${who}...`]);
        else if (sinceLine >= 7) text = pick(s.frame, [`${from} to ${who}.`, `${from} finds ${who}.`, `${who} takes it from ${from}.`, `Simple ball from ${from} to ${who}.`]);
        if (text && sinceEvent > 2 && (sinceLine > 2.5 || zone === "box")) push(text);
      } else if (beforeTeam !== undefined) {
        spell = 0;
        const close = moved < 4;
        const danger = zoneFor(beforeTeam, prev.ball, length, width);
        let text: string;
        if (keeper)
          text = pick(s.frame, [`${who} comes off his line and claims it.`, `Comfortable for ${who} in goal.`, `${who} gathers. ${side}'s ball.`]);
        else if (close && (danger === "box" || danger === "final"))
          text = pick(s.frame, [`Superb tackle from ${who}! He dispossesses ${from} just when it mattered.`, `${who} with a vital block on ${from}!`, `Great defending! ${who} gets a foot in on ${from}.`]);
        else if (close) text = pick(s.frame, [`${who} wins it back from ${from}.`, `${who} nicks it off ${from}.`, `Strong in the challenge, ${who}. ${side} have it.`]);
        else text = pick(s.frame, [`${who} reads it and intercepts.`, `Cut out by ${who}.`, `Loose pass, and ${who} picks it up for ${side}.`]);
        if (sinceEvent > 2 && (sinceLine > 3 || danger === "box")) push(text);
      }
      lastTeam = team;
      carrierSince = s;
    } else if (s.holder !== null && s.holder === before && carrierSince && team !== undefined) {
      // A run with the ball.
      const gain = team === 0 ? s.ball[0] - carrierSince.ball[0] : carrierSince.ball[0] - s.ball[0];
      const zone = zoneFor(team, s.ball, length, width);
      if (gain > 14 && sinceLine > 4 && sinceEvent > 2) {
        const who = w.name(s.holder);
        const side = flank(team, s.ball[1], width);
        push(
          zone === "final" || zone === "box"
            ? pick(s.frame, [`${who} drives at the defence down the ${side === "centre" ? "middle" : side}!`, `${who} is running at them now, into the final third!`, `${who} goes past one, and keeps going!`])
            : pick(s.frame, [`${who} carries it forward, eating up the ground.`, `${who} runs with the ball through midfield.`, `Good surge from ${who}, out of defence.`]),
        );
        carrierSince = s;
      }
      lastTeam = team;
    } else if (s.phase !== "dead" && prev?.phase !== "dead" && (s.height ?? 0) < 0.6 && s.holder === null && before === null && sinceLine > 14 && sinceEvent > 6 && untilEvent > 3) {
      push(pick(s.frame, ["A scramble in midfield, and the ball is loose.", "Nobody can control it. Both sides scrapping for it.", "Second ball up for grabs..."]));
    } else if (s.holder !== null && before === null) {
      carrierSince = s;
      if (team !== undefined && team !== lastTeam) spell = 0;
      lastTeam = team;
    }
    // Nothing said for a while: set the scene.
    if (sec(s.frame) - sec(lastLine) > 16 && sinceEvent > 8 && untilEvent > 4 && team !== undefined && s.holder !== null) {
      push(quietLine(s, w, team, now, length, width));
    }
    prev = s;
  }
  return [...lines, ...fill].sort((a, b) => a.frame - b.frame);
}

function weatherLine(weather: string) {
  const w = weather.toLowerCase();
  if (w.includes("rain")) return "The rain is lashing down, so expect the ball to skid.";
  if (w.includes("snow")) return "Snow in the air and an orange ball in play. Proper winter football.";
  if (w.includes("wind")) return "A swirling wind tonight. Long balls will be a lottery.";
  if (w.includes("hot")) return "It's sweltering out there; legs will tire.";
  if (w.includes("overcast")) return "Grey skies, a heavy pitch, a big crowd.";
  return "Perfect conditions for football.";
}

function quietLine(s: Sample, w: Who, team: number, score: [number, number], length: number, width: number) {
  const who = w.name(s.holder!);
  const side = w.team(team);
  const z = zoneFor(team, s.ball, length, width);
  const f = flank(team, s.ball[1], width);
  const lane = f === "centre" ? "through the middle" : `down the ${f}`;
  const options: Record<string, string[]> = {
    own: [`${side} play it around at the back. ${who} on the ball, looking for an opening.`, `${who} takes a touch deep in his own half. No rush from ${side}.`, `${side} are patient, recycling it. ${who} has it.`],
    middle: [`${who} has it in midfield ${lane}, looking for a runner.`, `${side} probing ${lane}. ${who} in possession.`, `${who} on the ball. Nobody closes him down.`],
    final: [`${side} are camped in the final third now, ${who} with the ball ${lane}.`, `${who} looks up ${lane}. Options in the box?`, `${side} pushing on. ${who} is looking for a way through.`],
    box: [`${who} is in the box! Danger for the defence!`, `${side} knocking on the door, ${who} in the area.`, `${who} right on the edge of the area, shaping to shoot...`],
  };
  const trailing = score[team] < score[1 - team];
  const tail = trailing && s.minute >= 60 && z !== "box" ? ` ${side} need a goal, and time is running out.` : "";
  return pick(s.frame, options[z]) + tail;
}

/**
 * Picks a fresh, contextually appropriate stat or background nugget during a
 * dead ball (goal kick, throw-in, corner, free kick) — never repeating a fact key.
 */
function deadBallNugget(
  kind: string,
  s: Sample,
  w: Who,
  score: [number, number],
  setting: Setting | undefined,
  used: Set<string>,
): string | null {
  const candidates: [string, string][] = [];
  const add = (key: string, text: string) => {
    if (!used.has(key)) candidates.push([key, text]);
  };
  const ps = (s.players ?? []).filter((p) => p.on_pitch);

  // Context-specific facts first (matched to the dead-ball type)
  if (kind === "goal_kick") {
    if (score[0] === 0 || score[1] === 0) {
      const cleanTeam = score[1] === 0 ? 0 : 1;
      const gk = ps.find((p) => p.team === cleanTeam && p.position === "GK");
      if (gk && s.minute >= 35) {
        add(
          `gk_clean_${cleanTeam}`,
          `${w.name(gk.id)} is still on for a clean sheet here — ${w.team(cleanTeam)} have kept ${w.team(1 - cleanTeam)} quiet so far.`,
        );
      }
    }
    if (s.stats) {
      const [h, a] = s.stats;
      const hAcc = h.passes > 0 ? Math.round((h.passes_completed / h.passes) * 100) : 0;
      const aAcc = a.passes > 0 ? Math.round((a.passes_completed / a.passes) * 100) : 0;
      if (h.passes >= 60 && a.passes >= 60) {
        add(
          "pass_acc",
          `Pass completion so far: ${w.team(0)} at ${hAcc}% (${h.passes_completed}/${h.passes}), ${w.team(1)} at ${aAcc}% (${a.passes_completed}/${a.passes}).`,
        );
      }
    }
  } else if (kind === "corner" && s.stats) {
    const [h, a] = s.stats;
    if (h.corners + a.corners >= 4) {
      add("corners_tally", `Corner count now ${w.team(0)} ${h.corners}, ${w.team(1)} ${a.corners} — plenty of set-piece pressure.`);
    }
  } else if (kind === "free_kick" && s.stats) {
    const [h, a] = s.stats;
    if (setting?.referee && h.fouls + a.fouls >= 6) {
      add(
        "ref_fouls",
        `Referee ${setting.referee} has blown for ${h.fouls + a.fouls} fouls already (${w.team(0)} ${h.fouls}, ${w.team(1)} ${a.fouls}).`,
      );
    }
  }

  // General match / player / manager / venue / table nuggets suitable for any stoppage
  if (setting?.attendance && setting.attendance > 0) {
    add(
      "attendance",
      `Official crowd at ${setting.stadium}: ${setting.attendance.toLocaleString()} in attendance for this ${setting.competition} clash.`,
    );
  }
  if (setting?.managers) {
    const [hm, am] = setting.managers;
    if (hm && am) {
      add(
        "managers_duel",
        `Tactical battle on the touchline: ${hm}'s ${setting.formations[0]} up against ${am}'s ${setting.formations[1]}.`,
      );
    }
  }
  if (setting?.positions) {
    const [hp, ap] = setting.positions;
    if (hp && ap) {
      add(
        "table_positions",
        `${w.team(0)} came into today sitting ${ordinal(hp)} in the table, with ${w.team(1)} in ${ordinal(ap)}.`,
      );
    }
  }
  if (setting?.playerMeta && ps.length > 0) {
    // Highlight a player on the pitch with notable season goals or youth/experience
    const scorer = ps
      .map((p) => ({ p, m: setting.playerMeta?.[p.id] }))
      .filter((x) => (x.m?.goals ?? 0) >= 4)
      .sort((a, b) => (b.m?.goals ?? 0) - (a.m?.goals ?? 0))[0];
    if (scorer) {
      add(
        `season_goals_${scorer.p.id}`,
        `${w.name(scorer.p.id)} came into this match with ${scorer.m!.goals} goals already this season — always a danger man.`,
      );
    }
    const creator = ps
      .map((p) => ({ p, m: setting.playerMeta?.[p.id] }))
      .filter((x) => (x.m?.assists ?? 0) >= 3)
      .sort((a, b) => (b.m?.assists ?? 0) - (a.m?.assists ?? 0))[0];
    if (creator) {
      add(
        `season_assists_${creator.p.id}`,
        `${w.name(creator.p.id)} has been a key supply line this campaign with ${creator.m!.assists} assists to his name.`,
      );
    }
    const youngster = ps
      .map((p) => ({ p, m: setting.playerMeta?.[p.id] }))
      .filter((x) => x.m?.age !== undefined && x.m.age <= 19)
      .sort((a, b) => (a.m?.age ?? 99) - (b.m?.age ?? 99))[0];
    if (youngster) {
      add(
        `youngster_${youngster.p.id}`,
        `Still only ${youngster.m!.age}, ${w.name(youngster.p.id)} is getting valuable minutes out there for ${w.team(youngster.p.team)}.`,
      );
    }
  }
  if (s.stats) {
    const [h, a] = s.stats;
    if (h.tackles + a.tackles >= 14 && s.minute >= 25) {
      add("tackles_tally", `Committed stuff in the duels: ${w.team(0)} have won ${h.tackles} tackles to ${w.team(1)}'s ${a.tackles}.`);
    }
    if (h.xg + a.xg >= 1.2 && s.minute >= 30) {
      add("xg_check", `On expected goals it stands at ${w.team(0)} ${h.xg.toFixed(2)} – ${a.xg.toFixed(2)} ${w.team(1)}.`);
    }
  }
  if (ps.length > 0 && s.minute >= 35) {
    const best = [...ps].sort((a, b) => b.rating - a.rating)[0];
    if (best && best.rating >= 7.2) {
      add(`top_rated_${Math.floor(s.minute / 25)}`, `${w.name(best.id)} has been the pick of the bunch so far (rated ${best.rating.toFixed(1)}).`);
    }
    const freshest = [...ps].filter((p) => p.position !== "GK").sort((a, b) => a.fitness - b.fitness)[0];
    if (freshest && freshest.fitness < 0.72 && s.minute >= 55) {
      add(`fatigue_watch_${freshest.id}`, `${w.name(freshest.id)} has put in a real shift — fitness down to ${Math.round(freshest.fitness * 100)}%.`);
    }
  }

  if (candidates.length === 0) return null;
  const chosen = candidates[Math.imul((s.frame + 131) ^ 0x9e3779b9, 2654435761) >>> 0 % candidates.length] ?? candidates[0];
  const idx = ((Math.imul((s.frame + 131) ^ 0x9e3779b9, 2654435761) >>> 0) % candidates.length);
  const [key, text] = candidates[idx] ?? chosen;
  used.add(key);
  return text;
}

/** How the game is going: possession, shots, who is on top lately, who stands out, who is tiring. */
function summary(
  s: Sample,
  w: Who,
  score: [number, number],
  recent: number[],
  setting?: Setting,
  used?: Set<string>,
): string | null {
  const parts: string[] = [];
  const opts: string[] = [];
  if (s.possession) {
    const [h, a] = s.possession;
    if (Math.abs(h - a) >= 12) opts.push(`${w.team(h > a ? 0 : 1)} are dominating the ball: ${Math.round(Math.max(h, a))}% possession so far.`);
    else opts.push(`Possession is shared: ${w.team(0)} ${Math.round(h)}%, ${w.team(1)} ${Math.round(a)}%.`);
  }
  if (s.stats) {
    const [x, y] = s.stats;
    if (x.shots + y.shots > 0) opts.push(`Shots so far: ${w.team(0)} ${x.shots} (${x.on_target} on target), ${w.team(1)} ${y.shots} (${y.on_target}).`);
    if (Math.abs(x.xg - y.xg) > 0.6) opts.push(`${w.team(x.xg > y.xg ? 0 : 1)} have created the better chances, ${Math.max(x.xg, y.xg).toFixed(1)} expected goals to ${Math.min(x.xg, y.xg).toFixed(1)}.`);
    if (x.fouls + y.fouls >= 10 && s.minute < 60) opts.push(`A scrappy one: ${x.fouls + y.fouls} fouls already.`);
  }
  if (recent.length > 30) {
    const home = recent.filter((v) => v === 1).length;
    const away = recent.filter((v) => v === 0).length;
    if (home > away * 1.8) opts.push(`${w.team(0)} are on top now, pinning ${w.team(1)} back.`);
    else if (away > home * 1.8) opts.push(`${w.team(1)} have taken control of this spell.`);
  }
  const ps = (s.players ?? []).filter((p) => p.on_pitch);
  const best = [...ps].sort((a, b) => b.rating - a.rating)[0];
  if (best && best.rating >= 7.4) opts.push(`${w.name(best.id)} has been the standout player so far.`);
  const tired = ps.filter((p) => p.fitness < 0.45).sort((a, b) => a.fitness - b.fitness)[0];
  if (tired && s.minute >= 55) opts.push(`${w.name(tired.id)} is blowing hard. He could do with a breather.`);
  const redlining = ps.find((p) => p.overdrafting);
  if (redlining && s.minute >= 25) opts.push(`${w.name(redlining.id)} is digging deep on empty energy — pushing through the red.`);
  const booked = ps.filter((p) => p.yellow > 0);
  if (booked.length && s.minute >= 30) opts.push(`${w.name(booked[0].id)} is walking a tightrope on a yellow card.`);
  if (score[0] === score[1] && s.minute >= 30) opts.push(`Still ${score[0]}–${score[1]}. This needs a moment of quality.`);
  if (setting && used) {
    const extra = deadBallNugget("lull", s, w, score, setting, used);
    if (extra) opts.push(extra);
  }
  if (!opts.length) return null;
  parts.push(pick(s.frame, opts));
  if (opts.length > 2) parts.push(pick(s.frame, opts.filter((o) => o !== parts[0]), 3));
  return parts.join(" ");
}

/** A moment worth slowing down for. */
export interface KeyMoment {
  frame: number;
  before: number;
  after: number;
  kind: MomentKind;
}

/** The moments a player can choose to slow down for, with labels. */
export const MOMENT_CHOICES: [MomentKind, string, string][] = [
  ["goal", "Goals", "Every goal, with the build-up"],
  ["chance", "Chances", "Shots, on target or not"],
  ["save", "Saves", "The keeper keeps it out"],
  ["woodwork", "Woodwork", "Shots off the post or bar"],
  ["penalty", "Penalties", "Penalties given"],
  ["free_kick", "Free kicks", "Free kicks in shooting range"],
  ["corner", "Corners", "Every corner"],
  ["card", "Cards", "Bookings and sendings-off"],
  ["foul", "Fouls", "Every foul (a quick glimpse)"],
  ["offside", "Offsides", "Flags, including chances ruled out"],
  ["injury", "Injuries", "A player goes down injured"],
  ["sub", "Substitutions", "Changes by either side"],
];

export const DEFAULT_MOMENTS: MomentKind[] = ["goal", "chance", "save", "woodwork", "penalty", "free_kick", "corner", "card", "injury"];

/**
 * Moments worth slowing down for, of the kinds chosen. Goals, red cards,
 * penalties and free kicks in shooting range get the longest build-up;
 * chances, corners and bookings a shorter one; fouls only a glimpse, so a
 * fast match stays fast.
 */
export function keyFrames(events: MatchEvent[], notes: Note[], chosen: MomentKind[] = DEFAULT_MOMENTS): KeyMoment[] {
  const big = { before: 5, after: 2 },
    normal = { before: 3, after: 1 },
    minor = { before: 1.5, after: 0.5 };
  const on = new Set(chosen);
  const out: KeyMoment[] = [];
  const add = (frame: number, kind: MomentKind, span: { before: number; after: number }) => {
    if (on.has(kind)) out.push({ frame, kind, ...span });
  };
  for (const e of events) {
    const t = e.kind.type;
    if (t === "goal") add(e.frame, "goal", big);
    else if (t === "red") add(e.frame, "card", big);
    else if (t === "yellow") add(e.frame, "card", normal);
    else if (t === "shot") add(e.frame, "chance", normal);
    else if (t === "save") add(e.frame, "save", normal);
    else if (t === "injury") add(e.frame, "injury", normal);
    else if (t === "substitution") add(e.frame, "sub", minor);
  }
  for (const n of notes) {
    const t = n.kind.type;
    if (t === "penalty") add(n.frame, "penalty", big);
    else if (t === "free_kick") add(n.frame, "free_kick", big);
    else if (t === "corner") add(n.frame, "corner", normal);
    else if (t === "woodwork") add(n.frame, "woodwork", normal);
    else if (t === "offside") add(n.frame, "offside", n.kind.type === "offside" && n.kind.chance ? normal : minor);
    else if (t === "foul") add(n.frame, "foul", minor);
  }
  return out.sort((a, b) => a.frame - b.frame);
}
