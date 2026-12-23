import type {
  Catalogue,
  Id,
  Instructions,
  KitView,
  PlayerInstructions,
  Position,
  RoleEntry,
  Slot,
  SlotPlan,
  SquadRow,
  Tactic,
  TacticView,
} from "../../../types";
import { computeBestLineupAndBench } from "./tacticsV4Helpers";

export const V4_PREVIEW_KIT: KitView = {
  primary: "#034694",
  secondary: "#ffffff",
  pattern: "plain",
  crest: 1,
  code: "CHE",
};

const DEFAULT_PLAYER_INSTR: PlayerInstructions = {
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
};

function makeInstructions(overrides: Partial<Instructions> = {}): Instructions {
  return {
    mentality: 35,
    line_height: 44,
    pressing: 54,
    tempo: 88,
    width: 50,
    directness: 90,
    focus: "mixed",
    reception: "space",
    dribbling: "standard",
    support_runs: "balanced",
    patience: "standard",
    shots: "standard",
    cross_style: "mixed",
    creative_freedom: 46,
    time_wasting: false,
    build_up: "bypass",
    distribution: "long",
    gk_target: "target_forward",
    gk_speed: "quickly",
    on_loss: "regroup",
    on_win: "counter",
    engagement: 48,
    line_behaviour: "balanced",
    trap: "none",
    tackling: "normal",
    cross_engagement: "balanced",
    prevent_short_gk: false,
    tight_marking: false,
    advanced: {
      switch_play: "standard",
      half_spaces: false,
      third_man_runs: false,
      overload: "none",
      cutbacks: false,
      late_runs: false,
      box_presence: "standard",
      post_focus: "any",
      play_for_set_pieces: false,
      waste_level: "standard",
      keeper_in_build_up: false,
      drop_midfielder: false,
      compactness: 55,
      vertical_compactness: 58,
      defensive_width: 48,
      rest_defence: 3,
      press_zone: "central",
      trigger_back_pass: false,
      trigger_touchline: true,
      trigger_poor_touch: true,
      partnerships: [{ a: 7, b: 9, kind: "one_two" }],
      counter_press_secs: 0,
      marking: "zonal",
      double_wide: false,
      track_runners: true,
      defend_zone: "centre",
    } as Instructions["advanced"],
    ...overrides,
  };
}

const PREVIEW_ROLES: RoleEntry[] = [
  { role: "goalkeeper", name: "Goalkeeper", description: "Traditional shot-stopper focused on clean saves and simple distribution.", phase: "both", key: ["reflexes", "handling", "positioning"], allows: [], movement: "Holds goal line and claims crosses.", arrows: [], positions: ["GK"], ip_duties: ["defend"], default_ip_duty: "defend", oop_duties: [], default_oop_duty: null },
  { role: "sweeper_keeper", name: "Sweeper Keeper", description: "Starts higher to sweep behind the back line and initiate counters.", phase: "both", key: ["rushing_out", "passing", "reflexes"], allows: [], movement: "Steps outside the box when possession is high.", arrows: [[0.08, 0, "ball"]], positions: ["GK"], ip_duties: ["defend", "support", "attack"], default_ip_duty: "support", oop_duties: ["defend", "support", "attack"], default_oop_duty: "support" },
  { role: "central_defender", name: "Central Defender", description: "Holds the defensive line and wins aerial duels cleanly.", phase: "both", key: ["tackling", "marking", "heading"], allows: [], movement: "Holds defensive channel.", arrows: [[-0.04, 0, "def"]], positions: ["CB"], ip_duties: ["defend"], default_ip_duty: "defend", oop_duties: ["defend", "stopper", "cover"], default_oop_duty: "defend" },
  { role: "ball_playing_defender", name: "Ball-Playing Defender", description: "Steps into midfield with line-breaking passes.", phase: "both", key: ["passing", "composure", "tackling"], allows: [], movement: "Carries forward into space.", arrows: [[0.1, 0, "ball"]], positions: ["CB"], ip_duties: ["defend", "support"], default_ip_duty: "defend", oop_duties: ["defend", "stopper", "cover"], default_oop_duty: "defend" },
  { role: "wide_centre_back", name: "Wide Centre-Back", description: "Splits wide in a back three to carry into channels and support overlaps.", phase: "both", key: ["pace", "passing", "tackling"], allows: [], movement: "Steps wide into the half-space channel.", arrows: [[0.14, 0.08, "ball"]], positions: ["CB"], ip_duties: ["defend", "support", "attack"], default_ip_duty: "defend", oop_duties: ["defend", "stopper", "cover"], default_oop_duty: "defend" },
  { role: "libero", name: "Libero", description: "Steps out of the central defensive line into midfield during build-up.", phase: "both", key: ["passing", "vision", "positioning"], allows: [], movement: "Steps into defensive midfield with the ball.", arrows: [[0.15, 0, "ball"]], positions: ["CB"], ip_duties: ["defend", "support"], default_ip_duty: "defend", oop_duties: ["defend", "stopper", "cover"], default_oop_duty: "defend" },
  { role: "full_back", name: "Full-Back", description: "Balances flank security with supportive overlaps.", phase: "both", key: ["stamina", "tackling", "crossing"], allows: [], movement: "Supports wide progressions and tracks back.", arrows: [[0.14, 0.04, "ball"], [-0.1, 0, "def"]], positions: ["LB", "RB"], ip_duties: ["defend", "support", "attack", "automatic"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "wing_back", name: "Wing-Back", description: "Provides full-length width in possession and recovery runs without it.", phase: "both", key: ["pace", "stamina", "crossing"], allows: [], movement: "Surges into the attacking third wide.", arrows: [[0.22, 0.05, "ball"], [-0.14, 0, "def"]], positions: ["LB", "RB"], ip_duties: ["defend", "support", "attack", "automatic"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "inverted_wing_back", name: "Inverted Wing-Back", description: "Tucks inside into central midfield to create an extra pivot in build-up.", phase: "in_possession", key: ["passing", "decisions", "stamina"], allows: [], movement: "Moves inside into midfield channels.", arrows: [[0.14, -0.1, "ball"]], positions: ["LB", "RB"], ip_duties: ["defend", "support", "attack", "automatic"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "holding_full_back", name: "Holding Full-Back", description: "Tucks in conservatively without the ball to protect the back post and half-space.", phase: "out_of_possession", key: ["positioning", "marking", "tackling"], allows: [], movement: "Holds narrow defensive line.", arrows: [[-0.08, -0.04, "def"]], positions: ["LB", "RB"], ip_duties: [], default_ip_duty: null, oop_duties: [], default_oop_duty: null },
  { role: "pressing_full_back", name: "Pressing Full-Back", description: "Jumps out aggressively onto opposing wingers to cut off wide outlets.", phase: "out_of_possession", key: ["work_rate", "aggression", "pace"], allows: [], movement: "Jumps high onto the opposing wide receiver.", arrows: [[0.14, 0.03, "def"]], positions: ["LB", "RB"], ip_duties: [], default_ip_duty: null, oop_duties: [], default_oop_duty: null },
  { role: "defensive_midfielder", name: "Defensive Midfielder", description: "Screens the back line and recycles possession cleanly.", phase: "both", key: ["positioning", "tackling", "passing"], allows: [], movement: "Anchors central lane ahead of the defence.", arrows: [[-0.06, 0, "def"]], positions: ["DM"], ip_duties: ["defend", "support"], default_ip_duty: "defend", oop_duties: [], default_oop_duty: null },
  { role: "deep_lying_playmaker", name: "Deep-Lying Playmaker", description: "Dictates tempo from deep with vertical switches.", phase: "both", key: ["passing", "vision", "first_touch"], allows: [], movement: "Drops to collect from centre-backs.", arrows: [[0.06, 0, "ball"]], positions: ["DM", "CM"], ip_duties: ["defend", "support"], default_ip_duty: "defend", oop_duties: [], default_oop_duty: null },
  { role: "ball_winning_midfielder", name: "Ball-Winning Midfielder", description: "Hunts turnovers aggressively and breaks up counters.", phase: "both", key: ["work_rate", "tackling", "stamina"], allows: [], movement: "Steps onto the ball carrier.", arrows: [[0.08, 0, "def"]], positions: ["DM", "CM"], ip_duties: ["defend", "support"], default_ip_duty: "defend", oop_duties: [], default_oop_duty: null },
  { role: "anchor", name: "Anchor", description: "Holds the zone strictly in front of the centre-backs without chasing wide.", phase: "out_of_possession", key: ["positioning", "concentration", "tackling"], allows: [], movement: "Screens the Zone 14 pocket.", arrows: [[-0.05, 0, "def"]], positions: ["DM"], ip_duties: [], default_ip_duty: null, oop_duties: [], default_oop_duty: null },
  { role: "central_midfielder", name: "Central Midfielder", description: "Versatile midfield hub whose forward bursts adapt to your tactical duty.", phase: "both", key: ["passing", "decisions", "stamina"], allows: [], movement: "Balances midfield linking and vertical runs.", arrows: [[0.12, 0, "ball"]], positions: ["CM"], ip_duties: ["defend", "support", "attack", "automatic"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "box_to_box", name: "Box-to-Box Midfielder", description: "Contributes in both penalty boxes with tireless running.", phase: "both", key: ["stamina", "work_rate", "passing"], allows: [], movement: "Makes late runs into the box and recovers deep.", arrows: [[0.18, 0, "ball"], [-0.12, 0, "def"]], positions: ["CM"], ip_duties: ["support"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "mezzala", name: "Mezzala", description: "Drifts into half-spaces to create overloads with wide players.", phase: "both", key: ["dribbling", "passing", "off_the_ball"], allows: [], movement: "Attacks the half-space channel.", arrows: [[0.16, 0.07, "ball"]], positions: ["CM", "AM"], ip_duties: ["support", "attack"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "pressing_midfielder", name: "Pressing Midfielder", description: "Steps out of the midfield block to hound ball carriers immediately.", phase: "out_of_possession", key: ["work_rate", "stamina", "aggression"], allows: [], movement: "Jumps forward to press the opposing pivot.", arrows: [[0.14, 0, "def"]], positions: ["CM", "DM"], ip_duties: [], default_ip_duty: null, oop_duties: [], default_oop_duty: null },
  { role: "attacking_midfielder", name: "Attacking Midfielder", description: "Links midfield to attack between the lines.", phase: "both", key: ["vision", "passing", "technique"], allows: [], movement: "Finds pockets behind opposing midfield.", arrows: [[0.1, 0, "ball"]], positions: ["AM"], ip_duties: ["support", "attack"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "inside_forward", name: "Inside Forward", description: "Cuts inside from the wing onto the stronger foot to shoot.", phase: "both", key: ["dribbling", "finishing", "acceleration"], allows: [], movement: "Diagonally attacks the box from wide.", arrows: [[0.16, -0.1, "ball"]], positions: ["LW", "RW"], ip_duties: ["support", "attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "winger", name: "Winger", description: "Hugs the touchline to beat full-backs and deliver crosses.", phase: "both", key: ["pace", "crossing", "dribbling"], allows: [], movement: "Drives to the byline.", arrows: [[0.18, 0.06, "ball"]], positions: ["LW", "RW"], ip_duties: ["support", "attack"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "wide_worker", name: "Wide Worker", description: "Tracks opposing full-backs all the way back to form a compact midfield bank.", phase: "out_of_possession", key: ["work_rate", "stamina", "tackling"], allows: [], movement: "Drops deep along the touchline without the ball.", arrows: [[-0.16, 0.02, "def"]], positions: ["LW", "RW"], ip_duties: [], default_ip_duty: null, oop_duties: [], default_oop_duty: null },
  { role: "wide_outlet", name: "Wide Outlet", description: "Stays high near the halfway line ready to spring immediate counter-attacks.", phase: "out_of_possession", key: ["pace", "off_the_ball", "dribbling"], allows: [], movement: "Holds high wide channel on turnover.", arrows: [[0.1, 0.04, "def"]], positions: ["LW", "RW"], ip_duties: [], default_ip_duty: null, oop_duties: [], default_oop_duty: null },
  { role: "second_striker", name: "Shadow Striker", description: "Surges past the centre-forward from deep to finish chances in the box.", phase: "in_possession", key: ["off_the_ball", "finishing", "acceleration"], allows: [], movement: "Crashes into the penalty area from behind.", arrows: [[0.18, 0, "ball"]], positions: ["ST", "AM"], ip_duties: ["attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "striker", name: "Centre Forward", description: "Balances leading the line with link-up play depending on duty.", phase: "both", key: ["finishing", "off_the_ball", "first_touch"], allows: [], movement: "Leads the central attacking lane.", arrows: [[0.12, 0, "ball"]], positions: ["ST"], ip_duties: ["support", "attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "poacher", name: "Poacher", description: "Plays strictly on the shoulder of the last defender to finish inside the box.", phase: "in_possession", key: ["finishing", "anticipation", "off_the_ball"], allows: [], movement: "Hunts space inside the penalty area.", arrows: [[0.12, 0, "ball"]], positions: ["ST"], ip_duties: ["attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "target_forward", name: "Target Forward", description: "Holds up direct passes and brings runners into play.", phase: "both", key: ["strength", "heading", "first_touch"], allows: [], movement: "Pins centre-backs and lays off passes.", arrows: [[0.06, -0.03, "ball"]], positions: ["ST"], ip_duties: ["support", "attack"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "false_nine", name: "False Nine", description: "Drops into the pocket between midfield and defence to pull centre-backs out.", phase: "in_possession", key: ["passing", "dribbling", "vision"], allows: [], movement: "Drops deep toward midfield to combine.", arrows: [[-0.12, 0, "ball"]], positions: ["ST"], ip_duties: ["support"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "pressing_forward", name: "Pressing Forward", description: "Harries defenders relentlessly and adapts his attacking posture by duty.", phase: "both", key: ["work_rate", "stamina", "aggression"], allows: [], movement: "Presses the back line and attacks space.", arrows: [[0.12, 0.04, "ball"]], positions: ["ST"], ip_duties: ["defend", "support", "attack"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "all_round_forward", name: "All-Round Forward", description: "Combines hold-up play, channel running, and penalty-box finishing.", phase: "both", key: ["finishing", "strength", "off_the_ball"], allows: [], movement: "Adapts movement to open passing lanes.", arrows: [[0.12, 0, "ball"]], positions: ["ST"], ip_duties: ["support", "attack"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "advanced_forward", name: "Advanced Forward", description: "Leads the line, stretches defences, and attacks balls in behind.", phase: "both", key: ["finishing", "off_the_ball", "pace"], allows: [], movement: "Sprints into channels behind centre-backs.", arrows: [[0.14, 0.04, "ball"]], positions: ["ST"], ip_duties: ["attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "deep_lying_forward", name: "Deep-Lying Forward", description: "Drops off the defensive line to link midfield and bring runners into play.", phase: "in_possession", key: ["first_touch", "passing", "strength"], allows: [], movement: "Drops into pocket to receive and lay off.", arrows: [[-0.08, 0, "ball"]], positions: ["ST"], ip_duties: ["support", "attack"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "channel_forward", name: "Channel Forward", description: "Peels into the wide channels between full-back and centre-back.", phase: "in_possession", key: ["pace", "off_the_ball", "dribbling"], allows: [], movement: "Attacks the outside channel at pace.", arrows: [[0.14, 0.1, "ball"]], positions: ["ST"], ip_duties: ["support", "attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "enganche", name: "Enganche", description: "The classic hook: stays in the middle between the lines and picks the final pass.", phase: "in_possession", key: ["vision", "passing", "technique"], allows: [], movement: "Holds central pocket between the lines.", arrows: [[-0.06, 0, "ball"]], positions: ["ST", "AM"], ip_duties: ["support"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "trequartista", name: "Trequartista", description: "Roams freely to find pockets of space and unlock tight defences.", phase: "in_possession", key: ["vision", "dribbling", "flair"], allows: [], movement: "Drifts across the attacking third.", arrows: [[0.06, 0.08, "ball"]], positions: ["ST", "AM"], ip_duties: ["attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "raumdeuter", name: "Raumdeuter", description: "Interprets space relentlessly, arriving unmarked at the back post.", phase: "in_possession", key: ["off_the_ball", "anticipation", "finishing"], allows: [], movement: "Hunts blind-side pockets in the box.", arrows: [[0.16, -0.06, "ball"]], positions: ["ST", "LW", "RW"], ip_duties: ["attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "wide_target_forward", name: "Wide Target Forward", description: "Provides a physical aerial outlet pulling onto the opposing full-back.", phase: "in_possession", key: ["heading", "strength", "jumping"], allows: [], movement: "Drifts wide to win direct aerial balls.", arrows: [[0.08, 0.12, "ball"]], positions: ["ST", "LW", "RW"], ip_duties: ["support", "attack"], default_ip_duty: "support", oop_duties: [], default_oop_duty: null },
  { role: "ponta_de_lanca", name: "Ponta de Lança", description: "Pure spearhead finisher living on the offside shoulder.", phase: "in_possession", key: ["finishing", "composure", "off_the_ball"], allows: [], movement: "Attacks the six-yard box directly.", arrows: [[0.16, 0, "ball"]], positions: ["ST"], ip_duties: ["attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "complete_forward", name: "Complete Forward", description: "Combines link-up play, movement, and lethal finishing.", phase: "both", key: ["finishing", "off_the_ball", "technique"], allows: [], movement: "Drops or runs in behind as space opens.", arrows: [[0.12, 0, "ball"]], positions: ["ST"], ip_duties: ["support", "attack"], default_ip_duty: "attack", oop_duties: [], default_oop_duty: null },
  { role: "tracking_forward", name: "Tracking Forward", description: "Drops onto the opposing holding midfielder to block central progression.", phase: "out_of_possession", key: ["work_rate", "stamina", "positioning"], allows: [], movement: "Screens the opposition deep pivot.", arrows: [[-0.14, 0, "def"]], positions: ["ST"], ip_duties: [], default_ip_duty: null, oop_duties: [], default_oop_duty: null },
];

const FORMATION_LAYOUTS: Record<string, { ip: Slot[]; oop: Slot[]; roles: string[] }> = {
  "3-5-2": {
    ip: [
      { position: "GK", x: 0.08, y: 0.5 },
      { position: "CB", x: 0.24, y: 0.28 },
      { position: "CB", x: 0.23, y: 0.5 },
      { position: "CB", x: 0.24, y: 0.72 },
      { position: "LB", x: 0.44, y: 0.14 },
      { position: "DM", x: 0.40, y: 0.5 },
      { position: "RB", x: 0.44, y: 0.86 },
      { position: "CM", x: 0.55, y: 0.34 },
      { position: "CM", x: 0.55, y: 0.66 },
      { position: "ST", x: 0.80, y: 0.36 },
      { position: "ST", x: 0.80, y: 0.64 },
    ],
    oop: [
      { position: "GK", x: 0.08, y: 0.5 },
      { position: "CB", x: 0.20, y: 0.30 },
      { position: "CB", x: 0.19, y: 0.5 },
      { position: "CB", x: 0.20, y: 0.70 },
      { position: "LB", x: 0.27, y: 0.12 },
      { position: "DM", x: 0.34, y: 0.5 },
      { position: "RB", x: 0.27, y: 0.88 },
      { position: "CM", x: 0.44, y: 0.33 },
      { position: "CM", x: 0.44, y: 0.67 },
      { position: "ST", x: 0.66, y: 0.38 },
      { position: "ST", x: 0.66, y: 0.62 },
    ],
    roles: [
      "goalkeeper",
      "central_defender",
      "central_defender",
      "central_defender",
      "full_back",
      "defensive_midfielder",
      "full_back",
      "ball_winning_midfielder",
      "box_to_box",
      "advanced_forward",
      "target_forward",
    ],
  },
  "4-2-3-1": {
    ip: [
      { position: "GK", x: 0.08, y: 0.5 },
      { position: "LB", x: 0.28, y: 0.15 },
      { position: "CB", x: 0.24, y: 0.38 },
      { position: "CB", x: 0.24, y: 0.62 },
      { position: "RB", x: 0.28, y: 0.85 },
      { position: "DM", x: 0.44, y: 0.38 },
      { position: "DM", x: 0.44, y: 0.62 },
      { position: "LW", x: 0.68, y: 0.18 },
      { position: "AM", x: 0.66, y: 0.5 },
      { position: "RW", x: 0.68, y: 0.82 },
      { position: "ST", x: 0.84, y: 0.5 },
    ],
    oop: [
      { position: "GK", x: 0.08, y: 0.5 },
      { position: "LB", x: 0.22, y: 0.15 },
      { position: "CB", x: 0.21, y: 0.38 },
      { position: "CB", x: 0.21, y: 0.62 },
      { position: "RB", x: 0.22, y: 0.85 },
      { position: "DM", x: 0.39, y: 0.38 },
      { position: "DM", x: 0.39, y: 0.62 },
      { position: "LW", x: 0.48, y: 0.18 },
      { position: "AM", x: 0.58, y: 0.5 },
      { position: "RW", x: 0.48, y: 0.82 },
      { position: "ST", x: 0.70, y: 0.5 },
    ],
    roles: [
      "sweeper_keeper",
      "wing_back",
      "ball_playing_defender",
      "central_defender",
      "wing_back",
      "defensive_midfielder",
      "deep_lying_playmaker",
      "inside_forward",
      "attacking_midfielder",
      "inside_forward",
      "advanced_forward",
    ],
  },
  "4-3-3": {
    ip: [
      { position: "GK", x: 0.08, y: 0.5 },
      { position: "LB", x: 0.30, y: 0.15 },
      { position: "CB", x: 0.24, y: 0.38 },
      { position: "CB", x: 0.24, y: 0.62 },
      { position: "RB", x: 0.30, y: 0.85 },
      { position: "DM", x: 0.42, y: 0.5 },
      { position: "CM", x: 0.58, y: 0.32 },
      { position: "CM", x: 0.58, y: 0.68 },
      { position: "LW", x: 0.76, y: 0.18 },
      { position: "ST", x: 0.84, y: 0.5 },
      { position: "RW", x: 0.76, y: 0.82 },
    ],
    oop: [
      { position: "GK", x: 0.08, y: 0.5 },
      { position: "LB", x: 0.22, y: 0.16 },
      { position: "CB", x: 0.21, y: 0.38 },
      { position: "CB", x: 0.21, y: 0.62 },
      { position: "RB", x: 0.22, y: 0.84 },
      { position: "DM", x: 0.36, y: 0.5 },
      { position: "CM", x: 0.44, y: 0.32 },
      { position: "CM", x: 0.44, y: 0.68 },
      { position: "LW", x: 0.50, y: 0.18 },
      { position: "ST", x: 0.68, y: 0.5 },
      { position: "RW", x: 0.50, y: 0.82 },
    ],
    roles: [
      "sweeper_keeper",
      "full_back",
      "ball_playing_defender",
      "central_defender",
      "full_back",
      "defensive_midfielder",
      "box_to_box",
      "mezzala",
      "inside_forward",
      "complete_forward",
      "winger",
    ],
  },
  "3-4-2-1": {
    ip: [
      { position: "GK", x: 0.08, y: 0.5 },
      { position: "CB", x: 0.24, y: 0.28 },
      { position: "CB", x: 0.23, y: 0.5 },
      { position: "CB", x: 0.24, y: 0.72 },
      { position: "LB", x: 0.48, y: 0.14 },
      { position: "CM", x: 0.46, y: 0.39 },
      { position: "CM", x: 0.46, y: 0.61 },
      { position: "RB", x: 0.48, y: 0.86 },
      { position: "AM", x: 0.68, y: 0.34 },
      { position: "AM", x: 0.68, y: 0.66 },
      { position: "ST", x: 0.84, y: 0.5 },
    ],
    oop: [
      { position: "GK", x: 0.08, y: 0.5 },
      { position: "CB", x: 0.20, y: 0.29 },
      { position: "CB", x: 0.19, y: 0.5 },
      { position: "CB", x: 0.20, y: 0.71 },
      { position: "LB", x: 0.27, y: 0.12 },
      { position: "CM", x: 0.39, y: 0.39 },
      { position: "CM", x: 0.39, y: 0.61 },
      { position: "RB", x: 0.27, y: 0.88 },
      { position: "AM", x: 0.54, y: 0.34 },
      { position: "AM", x: 0.54, y: 0.66 },
      { position: "ST", x: 0.68, y: 0.5 },
    ],
    roles: [
      "goalkeeper",
      "central_defender",
      "ball_playing_defender",
      "central_defender",
      "wing_back",
      "defensive_midfielder",
      "box_to_box",
      "wing_back",
      "attacking_midfielder",
      "attacking_midfielder",
      "advanced_forward",
    ],
  },
};

function makeSquadPlayer(
  id: number,
  number: number,
  name: string,
  position: Position,
  other_positions: Position[],
  ability: number,
  condition: number,
  freshness: "fresh" | "tiring" | "jaded" = "fresh",
): SquadRow {
  return {
    id,
    name,
    number,
    position,
    other_positions,
    age: 23,
    ability,
    potential_hint: "First Team",
    freshness,
    condition,
    injury_days: 0,
    suspended: 0,
    yellows: 1,
    apps: 14,
    goals: position === "ST" || position === "AM" ? 7 : 1,
    assists: position === "AM" || position === "CM" ? 6 : 2,
    average_rating: 7.35,
    wage: 145_000,
    contract_expires: "2029-06-30",
    youth: false,
    value: 52_000_000,
    listed: false,
    loan_listed: false,
    loan_from: null,
    loaned_to: null,
    release_clause: null,
    leaving: false,
  };
}

export const V4_PREVIEW_SQUAD: SquadRow[] = [
  makeSquadPlayer(1, 1, "Emiliano Martínez", "GK", [], 86, 0.96, "fresh"),
  makeSquadPlayer(2, 6, "Levi Colwill", "CB", ["LB"], 84, 0.94, "fresh"),
  makeSquadPlayer(3, 5, "Maxence Lacroix", "CB", ["RB"], 83, 0.92, "fresh"),
  makeSquadPlayer(4, 30, "Aarón Anselmino", "CB", ["RB", "DM"], 79, 0.95, "fresh"),
  makeSquadPlayer(5, 25, "Moisés Caicedo", "DM", ["RB", "CM"], 87, 0.93, "fresh"),
  makeSquadPlayer(6, 45, "Roméo Lavia", "DM", ["CM", "AM"], 82, 0.89, "fresh"),
  makeSquadPlayer(7, 27, "Malo Gusto", "RB", ["LB"], 83, 0.94, "fresh"),
  makeSquadPlayer(8, 24, "Reece James", "RB", ["CB", "DM", "CM"], 86, 0.81, "tiring"),
  makeSquadPlayer(9, 3, "Wesley Fofana", "CB", ["RB"], 83, 0.84, "fresh"),
  makeSquadPlayer(10, 18, "Danny Welbeck", "ST", ["LW", "AM", "RW"], 80, 0.87, "fresh"),
  makeSquadPlayer(11, 10, "Cole Palmer", "AM", ["LW", "RW", "ST"], 91, 0.95, "fresh"),
  // Substitutes
  makeSquadPlayer(12, 39, "Mike Penders", "GK", [], 75, 0.98, "fresh"),
  makeSquadPlayer(13, 17, "Morgan Rogers", "LW", ["AM", "RW", "ST"], 82, 0.94, "fresh"),
  makeSquadPlayer(14, 7, "Pedro Neto", "LW", ["LB", "AM", "RW"], 83, 0.91, "fresh"),
  makeSquadPlayer(15, 4, "Valentín Barco", "LB", ["CM", "DM", "LW"], 80, 0.96, "fresh"),
  makeSquadPlayer(16, 21, "Jorrel Hato", "CB", ["LB", "DM", "LW"], 82, 0.93, "fresh"),
  makeSquadPlayer(17, 8, "Enzo Fernández", "CM", ["DM", "AM"], 86, 0.88, "fresh"),
  makeSquadPlayer(18, 9, "Liam Delap", "ST", ["RW"], 81, 0.92, "fresh"),
  // Reserves
  makeSquadPlayer(19, 11, "Noni Madueke", "RW", ["LW", "AM"], 81, 0.95, "fresh"),
  makeSquadPlayer(20, 19, "Andrey Santos", "CM", ["DM"], 79, 0.97, "fresh"),
  makeSquadPlayer(21, 29, "Marc Cucurella", "LB", ["CB"], 83, 0.74, "tiring"),
];

function buildRoleRatings(squad: SquadRow[]): Record<Id, Record<string, number>> {
  const map: Record<Id, Record<string, number>> = {};
  for (const p of squad) {
    const rec: Record<string, number> = {};
    for (const r of PREVIEW_ROLES) {
      const nat = r.positions.includes(p.position);
      const sec = !nat && p.other_positions.some((op) => r.positions.includes(op));
      rec[r.role] = nat ? p.ability : sec ? Math.max(55, p.ability - 6) : Math.max(38, p.ability - 21);
    }
    map[p.id] = rec;
  }
  return map;
}

function makePlans(roles: string[]): SlotPlan[] {
  return roles.map((role) => ({
    role,
    oop_role: null,
    instructions: { ...DEFAULT_PLAYER_INSTR },
  }));
}

function makeBaseTactic(formation: string, style: string | null, instructions: Instructions): Tactic {
  const layout = FORMATION_LAYOUTS[formation] ?? FORMATION_LAYOUTS["3-5-2"];
  return {
    formation,
    instructions,
    lineup: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    bench: [12, 13, 14, 15, 16, 17, 18],
    auto_select: false,
    plans: makePlans(layout.roles),
    takers: {
      captain: 8,
      penalties: 11,
      free_kicks: 11,
      corners: 11,
      corners_left: 11,
      corners_right: 8,
      free_kicks_left: 11,
      free_kicks_right: 8,
      free_kicks_indirect: 17,
      throws_left: 15,
      throws_right: 7,
      long_throws: 8,
      penalty_order: [11, 10, 17, 8, 5],
    },
    shape: [],
    oop_formation: null,
    oop_shape: [],
    set_pieces: {
      routines: [],
      corner_left: null,
      corner_right: null,
      free_kick_left: null,
      free_kick_right: null,
      throw_left: null,
      throw_right: null,
      corner_marking: "mixed",
      corner_forwards: 2,
      free_kick_marking: "zonal",
      defensive_throws: "auto",
      wall: 0,
      assignments: [],
    },
    opposition: [],
    style,
    match_plan: { rules: [], subs: [], delegate: false },
  };
}

export const V4_PREVIEW_CATALOGUE: Catalogue = {
  roles: PREVIEW_ROLES,
  defaults: [
    ["GK", "goalkeeper"],
    ["CB", "central_defender"],
    ["LB", "full_back"],
    ["RB", "full_back"],
    ["DM", "defensive_midfielder"],
    ["CM", "box_to_box"],
    ["AM", "attacking_midfielder"],
    ["LW", "inside_forward"],
    ["RW", "winger"],
    ["ST", "advanced_forward"],
  ],
  presets: [],
  styles: [
    {
      name: "Direct Counter",
      description: "Absorb pressure in a compact block and break vertically into space.",
      tactic: makeBaseTactic("3-5-2", "Direct Counter", makeInstructions()),
    },
    {
      name: "Gegenpress",
      description: "Relentless high counter-pressing with aggressive front-foot recovery.",
      tactic: makeBaseTactic(
        "4-2-3-1",
        "Gegenpress",
        makeInstructions({
          mentality: 78,
          directness: 58,
          tempo: 85,
          pressing: 90,
          engagement: 90,
          line_height: 82,
          build_up: "play_through",
          reception: "space",
          on_loss: "counter_press",
          on_win: "counter",
          tackling: "get_stuck_in",
          prevent_short_gk: true,
        }),
      ),
    },
    {
      name: "Control Possession",
      description: "Short progressive passing triangles with patient box entries.",
      tactic: makeBaseTactic(
        "4-3-3",
        "Control Possession",
        makeInstructions({
          mentality: 64,
          directness: 24,
          tempo: 40,
          width: 68,
          pressing: 68,
          engagement: 72,
          line_height: 70,
          build_up: "play_through",
          reception: "feet",
          patience: "work_into_box",
          on_loss: "counter_press",
          on_win: "hold_shape",
          gk_speed: "slow_down",
          distribution: "short",
        }),
      ),
    },
    {
      name: "Compact Mid-Block",
      description: "Structured 3-4-2-1 trapping wide and countering through dual tens.",
      tactic: makeBaseTactic(
        "3-4-2-1",
        "Compact Mid-Block",
        makeInstructions({
          mentality: 48,
          directness: 66,
          tempo: 66,
          pressing: 52,
          engagement: 50,
          line_height: 48,
          trap: "outside",
          on_loss: "regroup",
          on_win: "counter",
        }),
      ),
    },
  ],
  mentalities: [
    ["Very Defensive", 12],
    ["Defensive", 24],
    ["Cautious", 35],
    ["Balanced", 50],
    ["Positive", 64],
    ["Attacking", 78],
    ["Very Attacking", 92],
  ],
  formations: ["3-5-2", "4-2-3-1", "4-3-3", "3-4-2-1"],
  shapes: Object.entries(FORMATION_LAYOUTS).map(([name, l]) => [name, l.ip.map((s) => s.position)]),
  layouts: Object.entries(FORMATION_LAYOUTS).map(([name, l]) => [name, l.ip]),
  max_saved: 3,
};

export interface V4TacticsPreviewState {
  view: TacticView;
  savedMap: Record<string, Tactic>;
}

export function createInitialV4TacticsPreviewState(): V4TacticsPreviewState {
  const roleRatings = buildRoleRatings(V4_PREVIEW_SQUAD);
  const baseTactic = makeBaseTactic("3-5-2", "Direct Counter", makeInstructions());
  const layout = FORMATION_LAYOUTS["3-5-2"];

  const view: TacticView = {
    tactic: baseTactic,
    role_ratings: roleRatings,
    formations: V4_PREVIEW_CATALOGUE.formations,
    slots: layout.ip,
    oop_slots: layout.oop,
    lineup: baseTactic.lineup,
    bench: baseTactic.bench,
    editable: true,
    familiarity: 0.78,
    role_familiarity: layout.ip.map((_, idx) => (idx === 4 || idx === 8 ? [0.46, 0.5] : [0.88, 0.85])),
    saved: ["3-5-2 Direct Counter", "4-2-3-1 Gegenpress"],
    opponent: {
      club_id: 22,
      name: "Aston Villa",
      formation: "4-4-2",
      players: [
        { id: 901, name: "Ollie Watkins", position: "ST", ability: 84, foot: "right" },
        { id: 902, name: "Morgan Rogers", position: "AM", ability: 81, foot: "right" },
      ],
    },
    chemistry: [
      { a: 1, b: 2, good: true, text: "Colwill & Lacroix cover each other cleanly on direct counters." },
      { a: 7, b: 9, good: true, text: "James' early diagonals match Welbeck's channel runs." },
    ],
    objections: [],
    fit: [],
    likes: {},
    dislikes: {},
  };

  return {
    view,
    savedMap: {
      "3-5-2 Direct Counter": baseTactic,
      "4-2-3-1 Gegenpress": V4_PREVIEW_CATALOGUE.styles[1].tactic,
    },
  };
}

export function applyPreviewTacticCommit(
  state: V4TacticsPreviewState,
  nextTactic: Tactic,
): V4TacticsPreviewState {
  const layout = FORMATION_LAYOUTS[nextTactic.formation] ?? FORMATION_LAYOUTS["3-5-2"];
  const oopLayout = nextTactic.oop_formation
    ? (FORMATION_LAYOUTS[nextTactic.oop_formation] ?? layout)
    : layout;

  const slots = nextTactic.shape.length === 11 ? nextTactic.shape : layout.ip;
  const oopSlots = nextTactic.oop_shape.length === 11 ? nextTactic.oop_shape : oopLayout.oop;
  const plans = nextTactic.plans.length === 11 ? nextTactic.plans : makePlans(layout.roles);

  let lineup = nextTactic.lineup;
  let bench = nextTactic.bench;
  if (lineup.length === 0 && nextTactic.auto_select) {
    const picked = computeBestLineupAndBench(slots, plans, V4_PREVIEW_SQUAD, state.view.role_ratings, 7);
    lineup = picked.lineup;
    bench = picked.bench;
  } else if (lineup.length !== 11) {
    lineup = state.view.lineup;
  }

  const normalized: Tactic = {
    ...nextTactic,
    plans,
    lineup,
    bench,
  };

  return {
    ...state,
    view: {
      ...state.view,
      tactic: normalized,
      slots,
      oop_slots: oopSlots,
      lineup,
      bench,
    },
  };
}
