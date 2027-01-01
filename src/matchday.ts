import type { LeagueRace, LiveStart, MatchEvent, MatchdayFacts, PeriodMark, PlayedMatch } from "./types";
import { goalReaction, type GoalReaction } from "./goalReaction";
import { anticipation, shotEnd, type PlayView } from "./anticipation";
import { playerReactions, protest, terrace, type Departure } from "./terrace";

type Pair<T> = [T, T];
const unit = (x: number) => Math.max(0, Math.min(1, x));
const sides = [0, 1] as const;

/** Read only the fixture information that was public at kickoff. */
export function matchOccasion(match?: LiveStart | PlayedMatch) {
  const facts = match?.visuals?.matchday;
  const fixture = match && "fixture" in match ? match.fixture : undefined;
  const friendly = match && "competition" in match && match.competition === "Friendly";
  return occasion(facts, !!match?.visuals?.derby, fixture?.round_name, fixture?.neutral, friendly);
}

/** Importance is personal to each end. Expectation is a supporter bias, never a prediction. */
export function occasion(facts?: MatchdayFacts, derby = false, round = "", neutral = false, friendly = false) {
  const kind = facts?.kind ?? (friendly ? "friendly" : "league");
  const stage = (facts?.round ?? round).toLowerCase();
  const semi = stage.includes("semi");
  const quarter = stage.includes("quarter");
  const final = !semi && !quarter && /\bfinal\b/.test(stage);
  const leg = facts?.leg ?? 0;
  const base = kind === "friendly" ? 0.12 : final ? 0.96 : semi ? 0.8 : kind === "playoff" ? 0.76 :
    quarter ? 0.68 : facts?.knockout || leg ? 0.59 : 0.42;
  const stakes = (race?: LeagueRace | null) => {
    const runIn = race ? 0.67 + (6 - race.remaining) * 0.042 + (6 - Math.abs(race.gap)) * 0.015 : 0;
    return unit(Math.max(base, runIn) + (derby ? 0.26 : 0) + (facts?.continental ? 0.1 : 0) + (leg === 2 ? 0.08 : 0));
  };
  const [home, away] = facts?.reputation ?? [50, 50];
  const advantage = (facts?.neutral ?? neutral) ? 0 : 0.18;
  const expected = 0.5 + 0.43 * Math.tanh((home - away) / 26 + advantage);
  const importance: Pair<number> = [stakes(facts?.races[0]), stakes(facts?.races[1])];
  const expectation: Pair<number> = [expected, 1 - expected];
  const carried: Pair<number> = facts?.leg === 2 ? facts.carried : [0, 0];
  const terraces = sides.map(i => terrace(facts?.terraces?.[i]));
  return { importance, expectation, carried, leg, derby, terraces };
}
export type Occasion = ReturnType<typeof occasion>;

function history() {
  return {
    goals: 0, reds: 0, peakDeficit: 0, lostLead: 0,
    pressure: 0, waste: 0, escapes: 0, grievance: 0, jubilation: 0, shock: 0,
  };
}

// Keep a longer memory of a wasted chance than of a cheer. All times are
// match minutes, so a jump into a highlight gives the same state as live play.
function decay(h: ReturnType<typeof history>, minutes: number) {
  h.pressure *= Math.exp(-minutes / 5);
  h.waste *= Math.exp(-minutes / 12);
  h.escapes *= Math.exp(-minutes / 2);
  h.grievance *= Math.exp(-minutes / 16);
  h.jubilation *= Math.exp(-minutes / 3);
  h.shock *= Math.exp(-minutes / 4);
}

/** A measure of belief, not odds or an input to match simulation. */
function belief(deficit: number, left: number, momentum: number, expectation: number, manpower: number) {
  if (deficit <= 0) return 1;
  const time = left / (left + 7 * deficit);
  const evidence = 0.92 * momentum + 0.6 * (expectation - 0.5) + 0.35 * manpower;
  const baseline = Math.pow(time, deficit);
  return unit(baseline + baseline * (1 - baseline) * Math.tanh(evidence) * 1.6);
}

/** One frame-local reconstruction for the stadium, audio, bench and team talk.
 * The clock may be a simple minute for viewers without period markers. Never
 * inspect a future period, final score, event or live simulation snapshot. */
export function matchdayAt(
  context: Occasion, events: readonly MatchEvent[], frame: number, fps: number, clock: readonly PeriodMark[] | number, lastFrame?: number,
  play?: PlayView,
) {
  const rate = Math.max(1, fps) * 60;
  const periods = typeof clock === "number" ? [] : clock;
  let period = 0, offset = typeof clock === "number" ? frame / rate - clock : 0;
  const h = [history(), history()];
  const departures: Pair<number> = [0, 0];
  const { carried, leg, importance, expectation, terraces } = context;
  const seconds = frame / Math.max(1, fps);
  const journeys: Pair<Departure[]> = [[], []];
  const reactions = playerReactions(terraces, seconds);
  const unrest = terraces.some(end => end.pressure > 0.55);
  let extraTime = false, finished = false, penalties = 0, last = 0;
  let goal: GoalReaction | undefined;
  let reset = 0;
  const margin = (i: number) => carried[i] - carried[1 - i] + h[i].goals - h[1 - i].goals;
  for (const i of sides) h[i].peakDeficit = Math.max(0, -margin(i));
  const momentum = (i: number) => Math.tanh(h[i].pressure - h[1 - i].pressure);
  const recovery = (i: number, left: number) =>
    belief(-margin(i), left + (leg === 1 ? 90 : 0), momentum(i), expectation[i], h[1 - i].reds - h[i].reds);
  // Until the whistle there is still a little hope in stoppage time.
  const timeLeft = (minute: number) => {
    const regular = (extraTime ? 120 : 90) - minute;
    return Math.max(0, regular) + 3 * Math.exp(Math.min(0, regular) / 3);
  };
  function interval(to: number) {
    while (last < to) {
      // Integrate late departures against the score and pressure *at the time*.
      // Retain each interval so an aisle position can be recovered on seek.
      const from = (extraTime ? 110 : 80) + offset;
      const campaign = unrest && last >= 60;
      const next = Math.min(to, unrest && last < 60 ? 60 : Infinity, last < from ? from : last + 1,
        campaign ? last + 1 / 6 : Infinity);
      for (const i of sides) {
        if ((last >= from || campaign) && !finished) {
          const deficit = -margin(i);
          const hope = recovery(i, timeLeft(last - offset));
          const perMinute = last < from ? 0 : deficit >= 3 ? 0.032 : deficit === 2 ? 0.017 : 0;
          const end = terraces[i];
          const demo = campaign && protest(end, last * 60, -deficit, hope, last * 60 - (goal?.second ?? -Infinity));
          const leaving = perMinute * (1 - hope) ** 2 * (1 - end.loyalty * 0.22);
          const walkout = demo && demo.kind === "walkout" ? 0.055 * demo.strength : 0;
          const before = departures[i];
          departures[i] = Math.min(0.35, before + (next - last) * (leaving + walkout));
          if (departures[i] > before) journeys[i].push({ from: before, to: departures[i], start: last * 60, end: next * 60 });
        }
      }
      for (const side of h) decay(side, next - last);
      last = next;
    }
  }
  // Apply period offsets only when reached. Earlier departures must not be
  // recalculated using the stoppage time of a later half.
  function advance(until: number) {
    while (period < periods.length && periods[period].frame <= until) {
      const p = periods[period++];
      interval(p.frame / rate);
      offset = p.frame / rate - p.start_minute;
      if (p.start_minute >= 90) extraTime = true;
    }
    interval(until / rate);
  }
  for (const e of events) {
    const k = e.kind, i = e.team;
    // The engine can write the whistle and penalty verdict one frame
    // beyond the picture. Never pull a regular play event forward.
    const atEnd = lastFrame !== undefined && frame >= lastFrame && e.frame === lastFrame + 1;
    if (e.frame > frame && !(atEnd && (k.type === "full_time" || k.type === "penalties"))) break;
    advance(Math.min(e.frame, frame));
    if (k.type === "goal" || k.type === "kickoff" || k.type === "half_time" || k.type === "extra_time" || k.type === "save") reset = e.frame;
    if (k.type === "extra_time") extraTime = true;
    if (k.type === "full_time") finished = true;
    if (k.type === "penalties") {
      penalties = Math.sign(k.home - k.away);
      finished = true;
    }
    if (i !== 0 && i !== 1) continue;
    const us = h[i], them = h[1 - i];
    let responseAt = e.frame / fps;
    switch (k.type) {
      case "shot": {
        if (play?.ball_state?.length) {
          const end = shotEnd(play, e.frame, frame, fps);
          if (!end && frame < e.frame + fps * 3) {
            us.pressure += unit(k.xg);
            continue;
          }
          responseAt = end ? end.frame / fps : responseAt + 3;
        }
        const danger = unit(k.xg) + (k.on_target ? 0.18 : 0.05);
        us.pressure += danger;
        us.waste += danger;
        if (!k.on_target) them.escapes += danger;
        break;
      }
      case "save": us.escapes += 0.42; break;
      case "yellow": us.grievance += 0.12; break;
      case "red": us.reds++; us.grievance += 0.7; break;
      case "goal": {
        us.goals++;
        us.pressure += 0.68;
        us.waste *= 0.25;
        them.jubilation = us.shock = 0;
        const lead = margin(i);
        const left = timeLeft(e.minute + e.stoppage);
        goal = goalReaction(context, i, e.frame / fps, lead, us.peakDeficit, left, recovery(i, left));
        if (lead === -1 || lead === 0) {
          for (const trip of journeys[i]) {
            if (trip.end >= goal.second - 45) trip.recall ??= goal.second;
          }
        }
        us.jubilation = unit(0.5 * goal.intensity);
        them.shock = unit(goal.intensity * (0.41 + 0.24 * importance[1 - i]));
        them.peakDeficit = Math.max(them.peakDeficit, lead);
        if (lead === 0) them.lostLead++;
        break;
      }
    }
    reactions.event(e, responseAt, margin(i), goal);
  }
  advance(frame);
  const start = Math.max(reset, periods[period - 1]?.frame ?? 0);
  const danger = play && !finished ? anticipation(play, frame, fps, start) : [0, 0];
  const remaining = finished ? 0 : timeLeft(frame / rate - offset);
  const side = (i: number) => {
    const us = h[i], lead = margin(i), stakes = importance[i], expected = expectation[i];
    const result = lead !== 0 ? Math.sign(lead) : penalties && (i === 0 ? penalties : -penalties);
    const behind = result < 0, won = finished && result > 0;
    const push = momentum(i), late = unit(1 - remaining / 35);
    const comeback = behind ? (finished && leg !== 1 ? 0 : recovery(i, remaining)) : null;
    const hope = comeback ?? (result > 0 ? 1 : unit(0.45 + 0.28 * expected + 0.22 * push));
    const urgency = (0.4 + 0.6 * late) * (0.5 + 0.5 * stakes);
    const close = 1 / Math.max(1, Math.abs(lead));
    // A possible equaliser stirs both ends. The same move in a decided game
    // carries less weight. Defenders watch anxiously without joining the roar.
    const edge = close * urgency;
    const build = unit(danger[i] * (0.65 + 0.58 * edge) * (0.42 + 0.58 * (comeback ?? 1)));
    const dread = unit(danger[1 - i] * (0.55 + 0.72 * edge));
    const draw = result === 0 ? late * (0.5 - expected) : 0;
    const disappointment = behind ? 0.25 + 0.75 * (1 - hope) : Math.max(0, -draw);
    const frustration = unit(disappointment * (0.45 + 0.65 * expected) + 0.3 * us.waste + 0.15 * us.lostLead + 0.25 * us.shock);
    const anger = unit(0.55 * us.grievance + frustration * (0.2 + 0.51 * expected) + 0.15 * us.reds);
    const anxiety = finished ? 0 : unit(edge * (0.7 + 0.25 * expected - 0.48 * push) + 0.16 * us.shock + 0.52 * dread);
    const lost = finished && behind && leg !== 1;
    const relief = lost ? 0 : unit(0.52 * us.escapes + (won ? 0.4 * close : Math.max(0, draw)) + (result >= 0 ? 0.21 * us.peakDeficit : 0));
    const euphoria = lost ? 0 : unit(Math.max(us.jubilation, won ? stakes * (1.07 - 0.5 * expected + 0.13 * us.peakDeficit) : 0));
    const excitement = unit(0.2 * stakes + 0.48 * Math.max(0, push) + 0.34 * edge + 0.55 * euphoria + 0.61 * build);
    const terrace = terraces[i];
    const campaign = finished ? undefined : protest(terrace, seconds, lead, hope, seconds - (goal?.second ?? -Infinity));
    return { terrace, campaign, response: reactions.active[i], seconds, lead, result, importance: stakes, expectation: expected, momentum: push, comeback, goal: goal?.team === i ? goal : undefined,
      hope, excitement, anxiety, frustration, anger, relief, euphoria, anticipation: build, dread };
  };
  const teams: Pair<ReturnType<typeof side>> = [side(0), side(1)];
  const score: Pair<number> = [h[0].goals, h[1].goals];
  const aggregate: Pair<number> = [score[0] + carried[0], score[1] + carried[1]];
  return { score, aggregate, teams, remaining, finished, extraTime, departures, journeys, goal };
}

export type Matchday = ReturnType<typeof matchdayAt>;
export type TeamEmotion = Matchday["teams"][number];
