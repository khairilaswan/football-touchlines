import type {
  Catalogue,
  Id,
  Instructions,
  LivePlayer,
  LiveSnapshot,
  LiveStart,
  MatchCommand,
  MatchPlayer,
  PlayerInstructions,
  Position,
  Slot,
  TacticalRole,
} from "../../../types";
import { V4_PREVIEW_CATALOGUE } from "../tactics/v4TacticsPreviewFixture";

const NEUTRAL_PI: PlayerInstructions = {
  shooting: 0,
  dribbling: 0,
  passing: 0,
  crossing: 0,
  forward_runs: 0,
  width: 0,
  channels: false,
  hold_position: false,
  roam: false,
  dribble_direction: "standard",
  hold_up: false,
  cross_from: "standard",
  cross_target: "any",
  pressing: 0,
  tackling: 0,
  mark_tightly: false,
  mark_position: null,
  mark_player: null,
  stay_back: false,
  attack_space: "auto",
  through_balls: 0,
  cutbacks: false,
  weak_side: false,
  third_man: false,
  stay_forward: false,
  drop_deeper: false,
  press_player: null,
  protect: null,
  shadow_playmaker: false,
  cover_full_back: false,
  zone: null,
  effort: 0,
};

const BASE_INSTR: Instructions = {
  mentality: 42,
  tempo: 78,
  directness: 76,
  width: 50,
  line_height: 46,
  engagement: 50,
  pressing: 54,
  creative_freedom: 42,
  time_wasting: false,
  build_up: "bypass",
  reception: "space",
  focus: "mixed",
  support_runs: "balanced",
  patience: "standard",
  dribbling: "standard",
  cross_style: "mixed",
  shots: "standard",
  on_loss: "regroup",
  trap: "none",
  prevent_short_gk: false,
  line_behaviour: "balanced",
  tackling: "normal",
  cross_engagement: "balanced",
  on_win: "counter",
  distribution: "mixed",
  gk_speed: "quickly",
  gk_target: "any",
} as unknown as Instructions;

function mkMatchPlayer(id: Id, name: string, number: number, pos: Position, condition = 0.96): MatchPlayer {
  return {
    id,
    name,
    number,
    natural_position: pos,
    attributes: {},
    condition,
    injury_proneness: 0.15,
    height_cm: 183,
  };
}

// Matches exact real-engine 3-5-2 coordinates (crates/fsw-core/src/tactics.rs) so preview tests worst-case DM/CB vertical spacing
const HOME_SLOTS: Slot[] = [
  { position: "GK", x: 0.06, y: 0.5 },
  { position: "CB", x: 0.2, y: 0.28 },
  { position: "CB", x: 0.19, y: 0.5 },
  { position: "CB", x: 0.2, y: 0.72 },
  { position: "LB", x: 0.4, y: 0.08 },
  { position: "DM", x: 0.34, y: 0.5 },
  { position: "RB", x: 0.4, y: 0.92 },
  { position: "CM", x: 0.43, y: 0.33 },
  { position: "CM", x: 0.43, y: 0.67 },
  { position: "ST", x: 0.66, y: 0.4 },
  { position: "ST", x: 0.66, y: 0.6 },
];

const AWAY_SLOTS: Slot[] =
  V4_PREVIEW_CATALOGUE.layouts.find(([f]) => f === "4-4-2")?.[1] ?? V4_PREVIEW_CATALOGUE.layouts[0][1];

export const MATCHDAY_PREVIEW_HOME_STARTERS: MatchPlayer[] = [
  mkMatchPlayer(101, "Emiliano Martínez", 1, "GK", 1.0),
  mkMatchPlayer(102, "Wesley Fofana", 3, "CB", 0.89),
  mkMatchPlayer(103, "Maxence Lacroix", 5, "CB", 0.91),
  mkMatchPlayer(104, "Levi Colwill", 6, "CB", 0.92),
  mkMatchPlayer(105, "Pep Chavarría", 29, "LB", 0.86),
  mkMatchPlayer(106, "Moisés Caicedo", 25, "DM", 0.88),
  mkMatchPlayer(109, "Reece James", 24, "RB", 0.9),
  mkMatchPlayer(107, "Jordan Henderson", 14, "CM", 0.72),
  mkMatchPlayer(108, "Valentín Barco", 4, "CM", 0.84),
  mkMatchPlayer(110, "João Pedro", 9, "ST", 1.0),
  mkMatchPlayer(111, "Danny Welbeck", 18, "ST", 0.69),
];

export const MATCHDAY_PREVIEW_HOME_BENCH: MatchPlayer[] = [
  mkMatchPlayer(201, "Mike Penders", 39, "GK", 1.0),
  mkMatchPlayer(202, "Cole Palmer", 10, "AM", 0.97),
  mkMatchPlayer(203, "Morgan Rogers", 17, "LW", 0.96),
  mkMatchPlayer(204, "Pedro Neto", 7, "RW", 0.95),
  mkMatchPlayer(205, "Jorrel Hato", 21, "CB", 0.98),
  mkMatchPlayer(206, "Malo Gusto", 27, "RB", 0.94),
  mkMatchPlayer(207, "Emmanuel Emegha", 19, "ST", 0.96),
];

const AWAY_STARTERS: MatchPlayer[] = [
  mkMatchPlayer(301, "Max Weiß", 1, "GK", 0.98),
  mkMatchPlayer(302, "Bashir Humphreys", 6, "LB", 0.92),
  mkMatchPlayer(303, "Kyle Walker", 2, "CB", 0.89),
  mkMatchPlayer(304, "Anel Ahmedhodžić", 15, "CB", 0.93),
  mkMatchPlayer(305, "Hjalmar Ekdal", 18, "RB", 0.91),
  mkMatchPlayer(306, "Jamie Vardy", 9, "LW", 0.85),
  mkMatchPlayer(307, "Zian Flemming", 8, "CM", 0.88),
  mkMatchPlayer(308, "Hannibal Mejbri", 28, "CM", 0.87),
  mkMatchPlayer(309, "Jacob Bruun Larsen", 7, "RW", 0.89),
  mkMatchPlayer(310, "Aaron Ramsey", 21, "ST", 0.86),
  mkMatchPlayer(311, "Lyle Foster", 11, "ST", 0.9),
];

const HOME_ROLES: TacticalRole[] = [
  "goalkeeper",
  "centre_back",
  "centre_back",
  "centre_back",
  "full_back",
  "defensive_midfielder",
  "full_back",
  "ball_winning_midfielder",
  "box_to_box",
  "advanced_forward",
  "target_forward",
] as TacticalRole[];

export function createMatchdayPreviewData(): {
  catalogue: Catalogue;
  start: LiveStart;
  snapshot: LiveSnapshot;
} {
  const players: LivePlayer[] = [
    ...MATCHDAY_PREVIEW_HOME_STARTERS.map((mp, idx) => ({
      id: mp.id,
      team: 0,
      number: mp.number,
      slot: idx,
      position: HOME_SLOTS[idx]?.position ?? mp.natural_position,
      role: HOME_ROLES[idx] ?? ("central_midfielder" as TacticalRole),
      oop_role: HOME_ROLES[idx] ?? ("central_midfielder" as TacticalRole),
      instructions: NEUTRAL_PI,
      ip_slot: HOME_SLOTS[idx] ?? { position: mp.natural_position, x: 0.5, y: 0.5 },
      oop_slot: HOME_SLOTS[idx] ?? { position: mp.natural_position, x: 0.5, y: 0.5 },
      on_pitch: true,
      fitness: mp.condition,
      energy: mp.condition * 0.92,
      energy_cap: mp.condition,
      overdrafting: mp.id === 111,
      rating: idx === 10 ? 6.4 : idx === 6 ? 6.8 : idx === 9 ? 7.5 : 7.0,
      goals: idx === 9 ? 1 : 0,
      assists: idx === 8 ? 1 : 0,
      yellow: idx === 6 ? 1 : 0,
      red: false,
      injured: false,
      minutes: 58,
      states: idx === 9 ? ["confidence_boost"] : idx === 10 ? ["jaded"] : [],
    })),
    ...AWAY_STARTERS.map((mp, idx) => ({
      id: mp.id,
      team: 1,
      number: mp.number,
      slot: idx,
      position: AWAY_SLOTS[idx]?.position ?? mp.natural_position,
      role: "central_midfielder" as TacticalRole,
      oop_role: "central_midfielder" as TacticalRole,
      instructions: NEUTRAL_PI,
      ip_slot: AWAY_SLOTS[idx] ?? { position: mp.natural_position, x: 0.5, y: 0.5 },
      oop_slot: AWAY_SLOTS[idx] ?? { position: mp.natural_position, x: 0.5, y: 0.5 },
      on_pitch: true,
      fitness: mp.condition,
      energy: mp.condition * 0.9,
      energy_cap: mp.condition,
      rating: 6.7,
      goals: 0,
      assists: 0,
      yellow: 0,
      red: false,
      injured: false,
      minutes: 58,
      states: [],
    })),
  ];

  const zeroStats = {
    possession: 54,
    shots: 8,
    on_target: 4,
    xg: 1.24,
    passes: 280,
    passes_completed: 244,
    tackles: 11,
    fouls: 6,
    corners: 4,
    yellow: 1,
    red: 0,
  };

  const snapshot: LiveSnapshot = {
    minute: 58,
    stoppage: 0,
    period: 2,
    score: [1, 0],
    stats: [zeroStats, { ...zeroStats, possession: 46, shots: 4, on_target: 1, xg: 0.41 }],
    players,
    subs_used: [0, 1],
    max_subs: 5,
    formation: ["3-5-2", "4-4-1-1"],
    instructions: [BASE_INSTR, BASE_INSTR],
    mood: [68, 52],
    shout_power: [1, 1],
    shout_ready_in: [0, 0],
    holder: null,
    frame: 0,
    bench_prep: [{ team: 0, player: 202, warming: 45, ready: true, briefed: null }],
  };

  const start = {
    fixture_id: 901,
    competition_id: 1,
    competition: "Friendly",
    league: false,
    home: {
      club_id: 1,
      name: "Chelsea",
      short_name: "Chelsea",
      kit_primary: "#034694",
      kit_secondary: "#ffffff",
      formation: "3-5-2",
      instructions: BASE_INSTR,
      slots: HOME_SLOTS,
      starters: MATCHDAY_PREVIEW_HOME_STARTERS,
      bench: MATCHDAY_PREVIEW_HOME_BENCH,
      plans: [],
      takers: {} as never,
      manager_name: "Khairil Aswan",
      captain_id: 109,
      changes_in: ["João Pedro", "Valentín Barco"],
      changes_out: ["Cole Palmer", "Pedro Neto"],
    },
    away: {
      club_id: 2,
      name: "Burnley",
      short_name: "Burnley",
      kit_primary: "#6c1d45",
      kit_secondary: "#99d6ea",
      formation: "4-4-1-1",
      instructions: BASE_INSTR,
      slots: AWAY_SLOTS,
      starters: AWAY_STARTERS,
      bench: [],
      plans: [],
      takers: {} as never,
      manager_name: "Scott Parker",
      captain_id: 303,
      changes_in: ["Jamie Vardy", "Hannibal Mejbri", "Lyle Foster"],
      changes_out: ["Josh Brownhill", "Luca Koleosho", "Jay Rodriguez"],
    },
    side: 0,
    controls: true,
    stadium: "Stamford Bridge",
    attendance: 11364,
    away_attendance: 1002,
    weather: "clear",
    conditions: {
      weather: "clear",
      weather_label: "Clear",
      temperature: 26,
      pitch: 84,
      pitch_label: "Very good",
      referee: 1,
      referee_name: "Reece Sharples",
      referee_type: "Card-happy disciplinarian",
      referee_style: "strict",
      referee_strictness: 75,
      advice: [],
    },
    fps: 10,
    frame_len: 50,
    pitch_length: 105,
    pitch_width: 68,
    slot_players: [...MATCHDAY_PREVIEW_HOME_STARTERS, ...AWAY_STARTERS].map((p) => p.id),
    others: [],
    snapshot,
    touchline_ban: false,
    atmosphere: "normal",
    atmosphere_note: "Relaxed pre-season friendly atmosphere",
    assistant_name: "Alberto Aquilani",
  } as unknown as LiveStart;

  return { catalogue: V4_PREVIEW_CATALOGUE, start, snapshot };
}

export function applyMatchdayPreviewCommand(
  snap: LiveSnapshot,
  cmd: MatchCommand,
  bench: MatchPlayer[],
): { snapshot: LiveSnapshot; line: string } {
  if (cmd.type === "instructions") {
    return {
      snapshot: { ...snap, instructions: [cmd.instructions, snap.instructions[1]] },
      line: "Team instructions updated on the touchline.",
    };
  }
  if (cmd.type === "formation") {
    const targetSlots =
      cmd.shape && cmd.shape.length === 11
        ? cmd.shape
        : (V4_PREVIEW_CATALOGUE.layouts.find(([n]) => n === cmd.formation)?.[1] ?? HOME_SLOTS);
    const targetOopSlots =
      cmd.oop_shape && cmd.oop_shape.length === 11
        ? cmd.oop_shape
        : cmd.oop_formation
          ? (V4_PREVIEW_CATALOGUE.layouts.find(([n]) => n === cmd.oop_formation)?.[1] ?? targetSlots)
          : targetSlots;
    const slotByPlayer = new Map<Id, number>();
    cmd.assignment.forEach((pid, k) => {
      if (pid != null) slotByPlayer.set(pid, k);
    });
    return {
      snapshot: {
        ...snap,
        formation: [cmd.formation, snap.formation[1]],
        players: snap.players.map((p) => {
          if (p.team !== 0 || !p.on_pitch) return p;
          const k = slotByPlayer.get(p.id);
          if (k === undefined) return p;
          const nextIp = targetSlots[k] ?? p.ip_slot;
          const nextOop = targetOopSlots[k] ?? nextIp;
          const nextPlan = cmd.plans[k];
          return {
            ...p,
            position: nextIp.position,
            ip_slot: nextIp,
            oop_slot: nextOop,
            ...(nextPlan
              ? {
                  role: nextPlan.role,
                  oop_role: nextPlan.oop_role ?? nextPlan.role,
                  ip_duty: nextPlan.ip_duty ?? null,
                  oop_duty: nextPlan.oop_duty ?? null,
                  instructions: nextPlan.instructions,
                  custom: nextPlan.custom ?? null,
                }
              : {}),
          };
        }),
      },
      line: `Shape switched to ${cmd.formation}.`,
    };
  }
  if (cmd.type === "plan") {
    return {
      snapshot: {
        ...snap,
        players: snap.players.map((p) =>
          p.id === cmd.player
            ? {
                ...p,
                role: cmd.plan.role,
                oop_role: cmd.plan.oop_role ?? cmd.plan.role,
                ip_duty: cmd.plan.ip_duty ?? null,
                oop_duty: cmd.plan.oop_duty ?? null,
                instructions: cmd.plan.instructions,
                custom: cmd.plan.custom ?? null,
              }
            : p,
        ),
      },
      line: "Player role & instructions updated.",
    };
  }
  if (cmd.type === "substitutions") {
    let nextPlayers = [...snap.players];
    let used = snap.subs_used[0];
    for (const [offId, onId] of cmd.pairs) {
      const offPlayer = nextPlayers.find((p) => p.id === offId && p.on_pitch);
      const benchPlayer = bench.find((b) => b.id === onId);
      if (!offPlayer || !benchPlayer) continue;
      nextPlayers = nextPlayers.map((p) => (p.id === offId ? { ...p, on_pitch: false } : p));
      nextPlayers.push({
        ...offPlayer,
        id: benchPlayer.id,
        number: benchPlayer.number,
        fitness: benchPlayer.condition,
        energy: benchPlayer.condition,
        energy_cap: benchPlayer.condition,
        overdrafting: false,
        rating: 6.5,
        goals: 0,
        assists: 0,
        yellow: 0,
        red: false,
        injured: false,
        minutes: 0,
        states: [],
        on_pitch: true,
      });
      used++;
    }
    return {
      snapshot: { ...snap, players: nextPlayers, subs_used: [used, snap.subs_used[1]] },
      line: `${cmd.pairs.length} substitution${cmd.pairs.length === 1 ? "" : "s"} made.`,
    };
  }
  return { snapshot: snap, line: "Applied." };
}
