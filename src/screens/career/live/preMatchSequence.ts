import type { LivePlayer, LiveStart, MatchDetails, MatchPlayer, TeamSheet } from "../../../types";
import type { MatchdayOverview } from "../../../pds/types";
import { teamCodes } from "./three/television";
import { WALKOUT_LINEUP_END, WALKOUT_PROCESSION_END, walkoutBeatAt, type WalkoutBeat } from "./walkoutBeats";

export * from "./walkoutBeats";

/**
 * Ordered pre-match opening sequence inside LiveMatchScreen.
 * Briefing reaction is intentionally skipped: flow runs
 * team_news -> dressing_room -> broadcast_lineups -> walkout -> live.
 */
export type PreMatchStage = "team_news" | "dressing_room" | "broadcast_lineups" | "walkout" | "live";

export const PREMATCH_STEPS: readonly { id: Exclude<PreMatchStage, "live">; label: string; step: number }[] = [
  { id: "team_news", label: "Team News", step: 1 },
  { id: "dressing_room", label: "Dressing Room", step: 2 },
  { id: "broadcast_lineups", label: "Lineups", step: 3 },
  { id: "walkout", label: "Walkout", step: 4 },
];

/**
 * Full-screen pre-match cinema mode: covers all 4 pre-match stages
 * (Team News, Dressing Room, Broadcast Lineups, and Walkout) until actual kick-off.
 */
export function isPreMatchCinema(stage: PreMatchStage, ended: boolean): boolean {
  return stage !== "live" && !ended;
}

/**
 * Live match chrome (top scoreboard, sidebars, bottom playback controls, touchline dock)
 * appears only once the match has kicked off (`stage === "live"`) or ended.
 */
export function shouldShowLiveChrome(stage: PreMatchStage, ended: boolean): boolean {
  return !isPreMatchCinema(stage, ended);
}

/**
 * Commentary ticker ("Waiting for kick-off." / live commentary) must stay hidden
 * across all pre-match cinema stages so it never overlaps Team News or Broadcast overlays.
 */
export function shouldShowCommentaryTicker(stage: PreMatchStage, ended: boolean): boolean {
  return shouldShowLiveChrome(stage, ended);
}

export const BROADCAST_HOME_START = 1.0;
export const BROADCAST_HOME_END = 6.2;
export const BROADCAST_AWAY_START = 6.8;
export const BROADCAST_AWAY_END = 12.2;
export const BROADCAST_AUTO_DURATION = 12.6;

export type BroadcastCardState =
  | { kind: "establishing" }
  | { kind: "lineup"; team: 0 | 1; progress: number }
  | { kind: "wipe" };

export function broadcastLineupState(elapsedSec: number, manualTeam: 0 | 1 | null): BroadcastCardState {
  if (manualTeam !== null) {
    return { kind: "lineup", team: manualTeam, progress: 1 };
  }
  if (elapsedSec < BROADCAST_HOME_START) {
    return { kind: "establishing" };
  }
  if (elapsedSec < BROADCAST_HOME_END) {
    const progress = Math.min(1, Math.max(0, (elapsedSec - BROADCAST_HOME_START) / (BROADCAST_HOME_END - BROADCAST_HOME_START)));
    return { kind: "lineup", team: 0, progress };
  }
  if (elapsedSec < BROADCAST_AWAY_START) {
    return { kind: "wipe" };
  }
  const progress = Math.min(1, Math.max(0, (elapsedSec - BROADCAST_AWAY_START) / (BROADCAST_AWAY_END - BROADCAST_AWAY_START)));
  return { kind: "lineup", team: 1, progress };
}

export function surname(full: string): string {
  const parts = full.trim().split(/\s+/);
  return parts.length > 1 ? parts[parts.length - 1] : full;
}

function joinNames(names: string[]): string {
  if (names.length === 0) return "";
  if (names.length === 1) return names[0];
  if (names.length === 2) return `${names[0]} and ${names[1]}`;
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

export function summarizeLineupChanges(teamName: string, sheet: TeamSheet): string {
  const incoming = sheet.changes_in ?? [];
  const outgoing = sheet.changes_out ?? [];
  if (incoming.length === 0 && outgoing.length === 0) {
    return `${teamName} name an unchanged starting eleven from their last outing.`;
  }
  const shown = incoming.slice(0, 3).map(surname);
  const countWord =
    incoming.length === 1
      ? "one change"
      : incoming.length === 2
        ? "two changes"
        : incoming.length === 3
          ? "three changes"
          : `${incoming.length} changes`;
  const suffix = incoming.length > 3 ? ` among ${incoming.length} fresh faces` : "";
  return `${teamName} make ${countWord} to their starting XI, as ${joinNames(shown)}${suffix} come into the side.`;
}

export interface StaffTeamNewsReport {
  advisorName: string;
  opponentName: string;
  opponentFormation: string;
  changesIn: string[];
  changesOut: string[];
  summary: string;
  absentees: { name: string; reason: string }[];
  intel: { id: number; name: string; label: string }[];
}

export function buildStaffReaction(
  start: LiveStart,
  details: MatchDetails | null,
  pds: MatchdayOverview | null,
): StaffTeamNewsReport {
  const oppSide: 0 | 1 = start.side === 0 ? 1 : 0;
  const opp = oppSide === 0 ? start.home : start.away;
  const changesIn = opp.changes_in ?? [];
  const changesOut = opp.changes_out ?? [];
  const absentees = (details?.absent[oppSide] ?? []).slice(0, 4).map((a) => ({
    name: a.name,
    reason: a.reason,
  }));
  const intel = (pds?.opponent_intel ?? []).slice(0, 3).map((p) => ({
    id: p.id,
    name: p.name,
    label: p.states[0]?.name ?? "In focus",
  }));

  let summary = summarizeLineupChanges(opp.short_name || opp.name, opp);
  if (changesIn.length === 0 && changesOut.length === 0 && absentees.length > 0) {
    summary = `${opp.short_name} line up in a ${opp.formation} without ${surname(absentees[0].name)} (${absentees[0].reason.toLowerCase()}).`;
  } else if (changesIn.length === 0 && changesOut.length === 0) {
    summary = `${opp.short_name} stick with their familiar ${opp.formation} setup for today's ${start.competition} clash.`;
  }

  return {
    advisorName: start.assistant_name || "Assistant Manager",
    opponentName: opp.name,
    opponentFormation: opp.formation,
    changesIn,
    changesOut,
    summary,
    absentees,
    intel,
  };
}

export interface SocialReactionPost {
  id: string;
  initials: string;
  author: string;
  handle: string;
  tone: "hype" | "concern" | "tactical";
  text: string;
  likes: number;
}

function deterministicHash(seed: string): number {
  let h = 2166136261;
  for (let i = 0; i < seed.length; i++) {
    h ^= seed.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return Math.abs(h);
}

export function buildSocialRoundup(
  start: LiveStart,
  details: MatchDetails | null,
  pds: MatchdayOverview | null,
): SocialReactionPost[] {
  const mine = start.side === 0 ? start.home : start.away;
  const opp = start.side === 0 ? start.away : start.home;
  const tag = `#${mine.short_name.replace(/[^A-Za-z0-9]/g, "") || "Matchday"}`;
  const [hCode, aCode] = teamCodes(start.home.short_name, start.away.short_name);
  const matchTag = `#${hCode}${aCode}`;
  const seedBase = `${start.fixture_id}-${mine.club_id}-${opp.club_id}`;

  const posts: SocialReactionPost[] = [];

  // 1. Reaction to a fatigued starter or a fresh recall
  const tired = [...mine.starters].sort((a, b) => a.condition - b.condition)[0];
  const freshIn = mine.changes_in?.[0];
  if (tired && tired.condition < 0.78) {
    const h = deterministicHash(`${seedBase}-tired`);
    posts.push({
      id: "tired-starter",
      initials: "EB",
      author: "Eze Bamber",
      handle: "@MatchdayDesk",
      tone: "concern",
      text: `${surname(tired.name)} looks heavy-legged at ${Math.round(tired.condition * 100)}% condition — big call starting him today. ${tag} ${matchTag}`,
      likes: 180 + (h % 940),
    });
  } else if (freshIn) {
    const h = deterministicHash(`${seedBase}-fresh`);
    const freshPlayer = mine.starters.find((p) => p.name === freshIn);
    const freshText =
      freshPlayer?.natural_position === "GK"
        ? `Big call bringing ${surname(freshIn)} straight back between the sticks for this one. ${tag} ${matchTag}`
        : `Big opportunity for ${surname(freshIn)} coming straight into the ${mine.formation}. Let's see how he links up early. ${tag} ${matchTag}`;
    posts.push({
      id: "fresh-recall",
      initials: "MK",
      author: "Maya K.",
      handle: "@TouchlineWire",
      tone: "tactical",
      text: freshText,
      likes: 220 + (h % 880),
    });
  }

  // 2. Reaction to our star / captain / flying player (position-aware so GKs never get outfield playmaker lines)
  const starterIds = new Set(mine.starters.map((p) => p.id));
  const flying = pds?.players.find((p) => p.net > 0 && starterIds.has(p.id));
  const flyingStarter = flying ? mine.starters.find((p) => p.id === flying.id) : undefined;
  const captain = mine.captain_id ? mine.starters.find((p) => p.id === mine.captain_id) : undefined;
  const keyPlayer: MatchPlayer | undefined =
    flyingStarter ??
    captain ??
    [...mine.starters].sort((a, b) => (b.attributes.finishing ?? 0) + (b.attributes.passing ?? 0) - ((a.attributes.finishing ?? 0) + (a.attributes.passing ?? 0)))[0];
  if (keyPlayer) {
    const h = deterministicHash(`${seedBase}-star`);
    const pos = keyPlayer.natural_position;
    let keyText: string;
    if (flyingStarter) {
      keyText =
        pos === "GK"
          ? `${surname(keyPlayer.name)} has been in commanding form all week — huge boost having him between the sticks today. ${tag} ${matchTag}`
          : `${surname(keyPlayer.name)} has been flying all week — no chance we leave him out for this one. ${tag} ${matchTag}`;
    } else if (pos === "GK") {
      keyText = `Big night ahead for ${surname(keyPlayer.name)} between the sticks — his command of the box will be huge today. ${tag} ${matchTag}`;
    } else if (pos === "CB" || pos === "LB" || pos === "RB") {
      keyText = `Massive having ${surname(keyPlayer.name)} anchoring the back line in that ${mine.formation}. He sets the tone defensively. ${tag} ${matchTag}`;
    } else if (pos === "LW" || pos === "RW" || pos === "ST") {
      keyText = `Of course ${surname(keyPlayer.name)} leads the attack in that ${mine.formation}. He's the one they'll have to stop today. ${tag} ${matchTag}`;
    } else {
      keyText = `Of course ${surname(keyPlayer.name)} starts in that ${mine.formation}. Everything runs through him today. ${tag} ${matchTag}`;
    }
    posts.push({
      id: "key-starter",
      initials: "JA",
      author: "Júnior Adighibe",
      handle: "@TerracePulse",
      tone: "hype",
      text: keyText,
      likes: 340 + (h % 1120),
    });
  }

  // 3. Opponent / atmosphere / H2H pundit take
  const h2hMeetings = details?.meetings ?? [];
  const oppChanges = opp.changes_in ?? [];
  const h3 = deterministicHash(`${seedBase}-pundit`);
  if (oppChanges.length >= 2) {
    posts.push({
      id: "opp-changes",
      initials: "RT",
      author: "Rory Travers",
      handle: "@SundayStudioTV",
      tone: "tactical",
      text: `${opp.short_name} have shaken things up with ${oppChanges.length} changes — ${surname(oppChanges[0])} and ${surname(oppChanges[1])} both start. Expect a fast opening 15. ${matchTag}`,
      likes: 290 + (h3 % 760),
    });
  } else if (start.atmosphere_note) {
    posts.push({
      id: "atmosphere",
      initials: "RT",
      author: "Rory Travers",
      handle: "@SundayStudioTV",
      tone: "hype",
      text: `${start.atmosphere_note}. Huge 90 minutes ahead at ${start.stadium}! ${matchTag}`,
      likes: 410 + (h3 % 980),
    });
  } else if (h2hMeetings.length > 0) {
    posts.push({
      id: "h2h-buzz",
      initials: "LC",
      author: "Liam Croft",
      handle: "@PitchsideStat",
      tone: "tactical",
      text: `Always fireworks between ${start.home.short_name} and ${start.away.short_name}. ${start.home.formation} vs ${start.away.formation} sets up an intriguing midfield battle. ${matchTag}`,
      likes: 195 + (h3 % 690),
    });
  }

  return posts.slice(0, 3);
}

export function buildBroadcastTicker(
  start: LiveStart,
  details: MatchDetails | null,
): string[] {
  const lines: string[] = [];
  lines.push(`Welcome to ${start.stadium}, where ${start.home.name} take on ${start.away.name} in the ${start.competition}.`);

  const meetings = details?.meetings ?? [];
  if (meetings.length > 0) {
    let homeW = 0;
    let awayW = 0;
    let draws = 0;
    for (const m of meetings) {
      if (m.home_goals === m.away_goals) {
        draws += 1;
      } else {
        const winner = m.home_goals > m.away_goals ? m.home : m.away;
        if (winner === start.home.name) homeW += 1;
        else if (winner === start.away.name) awayW += 1;
      }
    }
    if (homeW > awayW) {
      lines.push(`${start.home.short_name} have historically held the edge over ${start.away.short_name} with ${homeW} wins to ${awayW}${draws > 0 ? ` (${draws} draws)` : ""} in head-to-head meetings.`);
    } else if (awayW > homeW) {
      lines.push(`${start.away.short_name} have historically held the advantage over ${start.home.short_name} with ${awayW} wins to ${homeW}${draws > 0 ? ` (${draws} draws)` : ""} in head-to-head meetings.`);
    } else {
      lines.push(`Nothing separates these two historically — ${homeW} wins apiece${draws > 0 ? ` and ${draws} draws` : ""} across recent meetings.`);
    }
  }

  const homeChanges = start.home.changes_in ?? [];
  const awayChanges = start.away.changes_in ?? [];
  if (homeChanges.length > 0) {
    lines.push(summarizeLineupChanges(start.home.short_name, start.home));
  } else if (awayChanges.length > 0) {
    lines.push(summarizeLineupChanges(start.away.short_name, start.away));
  }

  const topHome = details?.scorers[0]?.[0];
  const topAway = details?.scorers[1]?.[0];
  const top = topHome && (!topAway || topHome.goals >= topAway.goals) ? { ...topHome, club: start.home.short_name } : topAway ? { ...topAway, club: start.away.short_name } : null;
  if (top && top.goals > 0) {
    lines.push(`${top.name} leads the line for ${top.club} with ${top.goals} ${top.goals === 1 ? "goal" : "goals"} this campaign.`);
  } else if ((start.attendance ?? 0) > 0) {
    lines.push(`A crowd of ${start.attendance!.toLocaleString()} is packed into ${start.stadium} ahead of kick-off.`);
  }

  if (start.atmosphere_note) {
    lines.push(start.atmosphere_note);
  }

  return lines;
}

export interface SquadMoodSummary {
  inspired: number;
  focused: number;
  motivated: number;
  composed: number;
  tense: number;
}

export interface SquadMoodContext {
  teamMood?: number;
  teamFire?: number;
  teamFocus?: number;
  pds?: MatchdayOverview | null;
}

const INSPIRED_STATE = /fired|inspired|zone|adrenaline|legend|hat_trick|leaders_shout|crowd_surge|comeback|second_wind/;
const MOTIVATED_STATE = /confidence|boost|determined|prove|motivated|buzzing|on_song|big_game_buzz|faith_restored|mentors_word/;
const TENSE_STATE = /rattled|deflated|seeing_red|contagious_fear|angry|frustrated|nerv|anxious|pressure_cooker|burnout|unsettled|fear_of_injury|distracted/;

export function summarizeSquadMood(players: LivePlayer[], ctx?: SquadMoodContext): SquadMoodSummary {
  const out: SquadMoodSummary = { inspired: 0, focused: 0, motivated: 0, composed: 0, tense: 0 };
  const teamMood = ctx?.teamMood ?? 0;
  const teamFire = ctx?.teamFire ?? 0;
  const teamFocus = ctx?.teamFocus ?? 0;
  const preStatesByPlayer = new Map<number, string[]>();
  for (const row of ctx?.pds?.players ?? []) {
    const keys: string[] = [];
    for (const s of row.states ?? []) {
      if (s.kind) keys.push(s.kind.toLowerCase());
      if (s.name) keys.push(s.name.toLowerCase());
    }
    if (keys.length > 0) preStatesByPlayer.set(row.id, keys);
  }

  for (const p of players) {
    const liveSt = (p.states ?? []).map((s) => s.toLowerCase());
    const preSt = preStatesByPlayer.get(p.id) ?? [];
    const effMood = teamMood + (p.mood ?? 0);

    if (liveSt.some((s) => TENSE_STATE.test(s)) || effMood <= -0.15) {
      out.tense += 1;
    } else if (
      liveSt.some((s) => INSPIRED_STATE.test(s)) ||
      preSt.some((s) => INSPIRED_STATE.test(s)) ||
      effMood >= 0.4 ||
      (effMood >= 0.2 && teamFire >= 0.25)
    ) {
      out.inspired += 1;
    } else if (teamFocus >= 0.18 && effMood >= -0.05) {
      out.focused += 1;
    } else if (
      liveSt.some((s) => MOTIVATED_STATE.test(s)) ||
      preSt.some((s) => MOTIVATED_STATE.test(s)) ||
      effMood >= 0.12 ||
      teamFire >= 0.2
    ) {
      out.motivated += 1;
    } else if (preSt.some((s) => TENSE_STATE.test(s))) {
      out.tense += 1;
    } else {
      out.composed += 1;
    }
  }
  return out;
}

/**
 * Perspective-checked subtitle for the manager's dressing room before Turn 1.
 * Keeps `start.atmosphere_note` neutral for TV/KickFeed while adapting home-crowd
 * notes to the away team's point of view when `start.side === 1`.
 */
export function dressingRoomSubtitle(start: LiveStart): string {
  const fallback = "Deliver your pre-match team talk or speak to individuals before heading down the tunnel.";
  const note = start.atmosphere_note?.trim();
  if (!note) return fallback;
  if (start.side === 1 && /home support|home crowd|lively .+ support|stands are rocking|supporters/i.test(note)) {
    return `Packed ${start.stadium} — loud home crowd to silence`;
  }
  return note;
}

export interface Walkout2DActor {
  /** Pitch coordinate in metres (0..L). */
  xm: number;
  /** Pitch coordinate in metres (0..W). */
  ym: number;
  /** Facing angle in radians. */
  facing: number;
  /** Subtle stride/bob animation phase. */
  stride: number;
}

export interface Walkout2DFrame {
  beat: WalkoutBeat;
  /** 22 starters: 0..10 home, 11..21 away. */
  players: Walkout2DActor[];
  /** 3 match officials: referee + 2 assistants. */
  officials: Walkout2DActor[];
}

function smoothstep(t: number): number {
  const c = Math.max(0, Math.min(1, t));
  return c * c * (3 - 2 * c);
}

function lerpNum(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

/**
 * Deterministic 2D pitch coordinates (metres) for tunnel walkout -> halfway line-up -> team huddles.
 * Tunnel sits at the bottom-centre touchline (x = L/2, y = W + 2.6).
 */
export function compute2DWalkoutFrame(L: number, W: number, elapsedSec: number): Walkout2DFrame {
  const beat = walkoutBeatAt(elapsedSec);
  const cx = L / 2;
  const lineY = W * 0.50;
  const tunnelY = W + 2.8;

  // Target spots along the halfway line (facing up toward the main stand / top touchline)
  const linePos = (team: 0 | 1, idx: number) => {
    const dir = team === 0 ? -1 : 1;
    // Spread 11 players evenly outward from centre (3.4m .. 19.4m from halfway line)
    const dist = 3.4 + idx * 1.55;
    return { xm: cx + dir * dist, ym: lineY };
  };

  // Target spots in tight pre-match team huddles in each team's own half
  const huddlePos = (team: 0 | 1, idx: number) => {
    const hx = team === 0 ? L * 0.34 : L * 0.66;
    const hy = W * 0.50;
    const rad = 2.75;
    const angle = (idx / 11) * Math.PI * 2 + (team === 0 ? 0.2 : Math.PI + 0.2);
    return {
      xm: hx + Math.cos(angle) * rad,
      ym: hy + Math.sin(angle) * rad,
      facing: angle + Math.PI, // facing inward toward huddle center
    };
  };

  const players: Walkout2DActor[] = [];
  for (let i = 0; i < 22; i++) {
    const team: 0 | 1 = i < 11 ? 0 : 1;
    const idx = i % 11;
    const dir = team === 0 ? -1 : 1;
    const lp = linePos(team, idx);
    const hp = huddlePos(team, idx);

    if (elapsedSec < WALKOUT_PROCESSION_END) {
      // Staggered emergence from bottom tunnel, walking north then fanning out into the line
      const stagger = idx * 0.3;
      const localT = Math.max(0, Math.min(1, (elapsedSec - stagger) / (WALKOUT_PROCESSION_END - stagger)));
      const walkUp = smoothstep(Math.min(1, localT * 1.45));
      const fanOut = smoothstep(Math.max(0, (localT - 0.38) / 0.62));
      const startX = cx + dir * 1.1;
      const xm = lerpNum(startX, lp.xm, fanOut);
      const ym = lerpNum(tunnelY + idx * 0.45, lp.ym, walkUp);
      const facing = fanOut > 0.08 && fanOut < 0.96 ? (dir < 0 ? Math.PI : 0) : -Math.PI / 2;
      players.push({ xm, ym, facing, stride: elapsedSec * 5.2 + idx * 0.7 });
    } else if (elapsedSec < WALKOUT_LINEUP_END) {
      // Standing tall in line facing the main stand with gentle idle sway
      const breathe = Math.sin(elapsedSec * 2.1 + i * 0.6) * 0.08;
      players.push({
        xm: lp.xm,
        ym: lp.ym + breathe,
        facing: -Math.PI / 2,
        stride: 0,
      });
    } else {
      // Jogging into two pre-match huddles, then pulsing softly in the circle
      const huddleT = smoothstep((elapsedSec - WALKOUT_LINEUP_END) / 1.45);
      const pulse = huddleT >= 0.98 ? Math.sin(elapsedSec * 4.5 + idx) * 0.12 : 0;
      const hx = team === 0 ? L * 0.34 : L * 0.66;
      const hy = W * 0.50;
      const xm = lerpNum(lp.xm, hp.xm, huddleT) + (pulse * (hp.xm - hx)) / 3;
      const ym = lerpNum(lp.ym, hp.ym, huddleT) + (pulse * (hp.ym - hy)) / 3;
      const moveAngle = Math.atan2(hp.ym - lp.ym, hp.xm - lp.xm);
      const facing = huddleT < 0.85 ? moveAngle : hp.facing;
      players.push({
        xm,
        ym,
        facing,
        stride: huddleT < 0.95 ? elapsedSec * 7.5 + idx : 0,
      });
    }
  }

  const officials: Walkout2DActor[] = [-1.25, 0, 1.25].map((offset, k) => {
    if (elapsedSec < WALKOUT_PROCESSION_END) {
      const localT = smoothstep(Math.min(1, elapsedSec / (WALKOUT_PROCESSION_END * 0.65)));
      return {
        xm: cx + offset * smoothstep(Math.max(0, (localT - 0.5) * 2)),
        ym: lerpNum(tunnelY, lineY, localT),
        facing: -Math.PI / 2,
        stride: elapsedSec * 4.8 + k,
      };
    }
    if (elapsedSec < WALKOUT_LINEUP_END) {
      return { xm: cx + offset, ym: lineY, facing: -Math.PI / 2, stride: 0 };
    }
    // During huddles, referee walks to centre spot and assistants head to touchlines
    const t = smoothstep((elapsedSec - WALKOUT_LINEUP_END) / 1.6);
    const targetX = k === 1 ? cx : k === 0 ? cx - 6 : cx + 6;
    const targetY = k === 1 ? W * 0.50 : k === 0 ? 1.2 : W - 1.2;
    return {
      xm: lerpNum(cx + offset, targetX, t),
      ym: lerpNum(lineY, targetY, t),
      facing: Math.atan2(targetY - lineY, targetX - (cx + offset)),
      stride: t < 0.95 ? elapsedSec * 5.2 : 0,
    };
  });

  return { beat, players, officials };
}
