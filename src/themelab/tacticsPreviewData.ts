export type TacticalPhase = "ip" | "oop" | "transition";
export type Duty = "At" | "Su" | "De";
export type Foot = "L" | "R" | "B";
export type FormationId = "3-5-2" | "4-2-3-1" | "4-3-3" | "3-4-2-1";
export type MentalityId =
  | "Very Defensive"
  | "Defensive"
  | "Cautious"
  | "Balanced"
  | "Positive"
  | "Attacking";
export type StylePresetId =
  | "Direct Counter"
  | "Gegenpress"
  | "Control Possession"
  | "Wing Play"
  | "Vertical Tiki-Taka";

export type PositionCode =
  | "GK"
  | "CB"
  | "LB"
  | "RB"
  | "LWB"
  | "RWB"
  | "DM"
  | "CM"
  | "AM"
  | "LW"
  | "RW"
  | "ST";

export interface RoleDefinition {
  id: string;
  short: string;
  name: string;
  line: "gk" | "def" | "mid" | "att";
  compatiblePositions: PositionCode[];
  duties: Duty[];
  defaultDuty: Duty;
  keyAttributes: string[];
  summary: string;
  movementDelta: { dx: number; dy: number };
}

export interface PlayerRecord {
  id: string;
  number: number;
  name: string;
  shortName: string;
  naturalPositions: PositionCode[];
  accomplishedPositions: PositionCode[];
  ability: number; // 0.5 increments up to 5.0
  condition: number; // 0-100
  sharpness: number; // 0-100
  foot: Foot;
  form: number; // 5.5 - 9.0
  morale: "Superb" | "Good" | "Okay";
  roleScores: Partial<Record<string, number>>; // explicit overrides 0-100
  attributes: Record<string, number>; // 1-20 scale
}

export interface TacticalSlot {
  slotIndex: number;
  label: string; // e.g. "LCF", "RCF", "LCM", "LWB"
  basePosition: PositionCode;
  roleId: string;
  duty: Duty;
  playerId: string | null;
  ip: { x: number; y: number }; // 0-100 percentage (x: left->right, y: top(opp goal)->bottom(own goal))
  oop: { x: number; y: number };
  playerInstructions: string[];
}

export interface InstructionState {
  // In Possession
  directness: number; // 1..5 (3 = Mixed)
  tempo: number; // 1..5 (3 = Standard)
  width: number; // 1..5 (3 = Standard)
  creativeFreedom: number; // 1..5 (3 = Balanced)
  timeWasting: "Less Often" | "Standard" | "More Often";
  buildUp: "Play Through Press" | "Balanced" | "Bypass Press";
  passReception: "Into Feet" | "Balanced" | "Pass Into Space";
  progressThrough: "Left Flank" | "Middle" | "Right Flank" | "Balanced";
  supportingRuns: "Overlap" | "Underlap" | "Balanced";
  finalThirdPatience: "Work Into Box" | "Standard" | "Hit Early Crosses";
  dribbling: "Dribble Less" | "Balanced" | "Run At Defense";
  crossingStyle: "Low" | "Mixed" | "Whipped" | "Floated";
  shotsFromDistance: "Be Selective" | "Balanced" | "Shoot On Sight";

  // Out of Possession
  lineOfEngagement: number; // 1..5 (3 = Mid Block)
  defensiveLine: number; // 1..5 (3 = Standard)
  triggerPress: number; // 1..5 (3 = Standard)
  pressingTrap: "Trap Inside" | "Balanced" | "Trap Outside";
  tackling: "Stay On Feet" | "Standard" | "Get Stuck In";
  preventShortGk: boolean;
  crossEngagement: "Invite Crosses" | "Balanced" | "Stop Crosses";

  // In Transition
  onWin: "Hold Shape" | "Balanced" | "Counter-Attack";
  onLoss: "Regroup" | "Balanced" | "Counter-Press";
  gkSpeed: "Slow Pace Down" | "Standard" | "Distribute Quickly";
  gkDistribution: "Roll Out" | "Short Kicks" | "Mixed" | "Long Kicks";
  gkTarget: "Centre-Backs" | "Full-Backs" | "Target Forward" | "Anyone";
}

export interface TacticSlotSnapshot {
  id: number;
  name: string;
  formation: FormationId;
  style: StylePresetId;
  mentality: MentalityId;
  slots: TacticalSlot[];
  instructions: InstructionState;
  familiarityBase: number;
}

export interface SuitabilityResult {
  score: number; // 0-100
  tier: "natural" | "accomplished" | "makeshift" | "mismatch";
  label: string;
  reason: string;
}

export interface SynergyLink {
  id: string;
  fromSlot: number;
  toSlot: number;
  strength: "strong" | "developing" | "strained";
  title: string;
  detail: string;
  matchesTogether: number;
}

export interface ZoneCell {
  id: string;
  row: 0 | 1 | 2; // 0 = Attacking, 1 = Midfield, 2 = Defensive
  col: 0 | 1 | 2; // 0 = Left, 1 = Center, 2 = Right
  label: string;
  score: number; // 0-100
  status: "strong" | "contested" | "exposed";
  note: string;
}

export interface OpponentPlayer {
  number: number;
  name: string;
  pos: string;
  x: number;
  y: number;
  threat?: string;
}

export const ROLES: Record<string, RoleDefinition> = {
  AF: {
    id: "AF",
    short: "AF",
    name: "Advanced Forward",
    line: "att",
    compatiblePositions: ["ST", "LW", "RW"],
    duties: ["At"],
    defaultDuty: "At",
    keyAttributes: ["Finishing", "Off The Ball", "Pace", "Composure"],
    summary: "Leads the line, stretches centre-backs and attacks balls into space.",
    movementDelta: { dx: 0, dy: -8 },
  },
  TF: {
    id: "TF",
    short: "TF",
    name: "Target Forward",
    line: "att",
    compatiblePositions: ["ST"],
    duties: ["Su", "At"],
    defaultDuty: "At",
    keyAttributes: ["Strength", "Jumping Reach", "Heading", "Bravery"],
    summary: "Pins defenders physically, wins aerial duels and brings runners into play.",
    movementDelta: { dx: 0, dy: -3 },
  },
  DLF: {
    id: "DLF",
    short: "DLF",
    name: "Deep-Lying Forward",
    line: "att",
    compatiblePositions: ["ST", "AM"],
    duties: ["Su", "At"],
    defaultDuty: "Su",
    keyAttributes: ["First Touch", "Passing", "Vision", "Decisions"],
    summary: "Drops between lines to link midfield and thread passes to the strike partner.",
    movementDelta: { dx: -2, dy: 7 },
  },
  SS: {
    id: "SS",
    short: "SS",
    name: "Shadow Striker",
    line: "att",
    compatiblePositions: ["AM", "ST", "RW", "LW"],
    duties: ["At"],
    defaultDuty: "At",
    keyAttributes: ["Off The Ball", "Finishing", "Technique", "Dribbling"],
    summary: "Operates in pockets behind the striker and surges into the box late.",
    movementDelta: { dx: 0, dy: -7 },
  },
  AP: {
    id: "AP",
    short: "AP",
    name: "Advanced Playmaker",
    line: "mid",
    compatiblePositions: ["AM", "CM", "RW", "LW"],
    duties: ["Su", "At"],
    defaultDuty: "At",
    keyAttributes: ["Vision", "Passing", "Technique", "Flair"],
    summary: "Drifts into pockets to dictate tempo and unlock low blocks.",
    movementDelta: { dx: 0, dy: -4 },
  },
  IF: {
    id: "IF",
    short: "IF",
    name: "Inside Forward",
    line: "att",
    compatiblePositions: ["LW", "RW", "AM", "ST"],
    duties: ["Su", "At"],
    defaultDuty: "At",
    keyAttributes: ["Dribbling", "Finishing", "Acceleration", "Agility"],
    summary: "Cuts inside onto their stronger foot to shoot or combine centrally.",
    movementDelta: { dx: 6, dy: -6 },
  },
  W: {
    id: "W",
    short: "W",
    name: "Winger",
    line: "att",
    compatiblePositions: ["LW", "RW"],
    duties: ["Su", "At"],
    defaultDuty: "Su",
    keyAttributes: ["Crossing", "Pace", "Dribbling", "Agility"],
    summary: "Hugs the touchline to stretch the back line and whip crosses in.",
    movementDelta: { dx: 0, dy: -7 },
  },
  BWM: {
    id: "BWM",
    short: "BWM",
    name: "Ball-Winning Midfielder",
    line: "mid",
    compatiblePositions: ["CM", "DM"],
    duties: ["De", "Su"],
    defaultDuty: "Su",
    keyAttributes: ["Tackling", "Work Rate", "Aggression", "Stamina"],
    summary: "Hunts possession aggressively and recycles the ball simply.",
    movementDelta: { dx: 0, dy: 2 },
  },
  BTBM: {
    id: "BTBM",
    short: "BTBM",
    name: "Box-to-Box Midfielder",
    line: "mid",
    compatiblePositions: ["CM"],
    duties: ["Su"],
    defaultDuty: "Su",
    keyAttributes: ["Stamina", "Work Rate", "Passing", "Off The Ball"],
    summary: "Supports both boxes dynamically with relentless vertical running.",
    movementDelta: { dx: 0, dy: -6 },
  },
  MEZ: {
    id: "MEZ",
    short: "MEZ",
    name: "Mezzala",
    line: "mid",
    compatiblePositions: ["CM", "AM"],
    duties: ["Su", "At"],
    defaultDuty: "Su",
    keyAttributes: ["Dribbling", "Passing", "Off The Ball", "Work Rate"],
    summary: "Drifts into the half-space to overload flanks and create angles.",
    movementDelta: { dx: 5, dy: -6 },
  },
  DLP: {
    id: "DLP",
    short: "DLP",
    name: "Deep-Lying Playmaker",
    line: "mid",
    compatiblePositions: ["DM", "CM"],
    duties: ["De", "Su"],
    defaultDuty: "De",
    keyAttributes: ["Passing", "Vision", "Composure", "Positioning"],
    summary: "Anchors build-up and launches switches and through balls from deep.",
    movementDelta: { dx: 0, dy: 2 },
  },
  DM: {
    id: "DM",
    short: "DM",
    name: "Defensive Midfielder",
    line: "mid",
    compatiblePositions: ["DM"],
    duties: ["De", "Su"],
    defaultDuty: "De",
    keyAttributes: ["Positioning", "Tackling", "Anticipation", "Work Rate"],
    summary: "Protects Zone 14 in front of the centre-backs and breaks up counters.",
    movementDelta: { dx: 0, dy: 3 },
  },
  WB: {
    id: "WB",
    short: "WB",
    name: "Wing-Back",
    line: "def",
    compatiblePositions: ["LWB", "RWB", "LB", "RB"],
    duties: ["De", "Su", "At"],
    defaultDuty: "Su",
    keyAttributes: ["Stamina", "Crossing", "Pace", "Work Rate"],
    summary: "Provides the entire flank's width in attack and recovers into a back five.",
    movementDelta: { dx: 0, dy: -9 },
  },
  FB: {
    id: "FB",
    short: "FB",
    name: "Full-Back",
    line: "def",
    compatiblePositions: ["LB", "RB", "LWB", "RWB"],
    duties: ["De", "Su", "At"],
    defaultDuty: "Su",
    keyAttributes: ["Tackling", "Positioning", "Crossing", "Stamina"],
    summary: "Balances defensive flank security with selective overlapping support.",
    movementDelta: { dx: 0, dy: -5 },
  },
  IWB: {
    id: "IWB",
    short: "IWB",
    name: "Inverted Wing-Back",
    line: "def",
    compatiblePositions: ["LB", "RB", "LWB", "RWB", "DM"],
    duties: ["De", "Su", "At"],
    defaultDuty: "Su",
    keyAttributes: ["Passing", "Decisions", "Positioning", "Work Rate"],
    summary: "Tucks inside alongside the DM in possession to create a midfield box.",
    movementDelta: { dx: 8, dy: -5 },
  },
  CB: {
    id: "CB",
    short: "CB",
    name: "Central Defender",
    line: "def",
    compatiblePositions: ["CB"],
    duties: ["De"],
    defaultDuty: "De",
    keyAttributes: ["Marking", "Tackling", "Heading", "Positioning"],
    summary: "Holds the defensive line, clears danger and dominates aerial duels.",
    movementDelta: { dx: 0, dy: 2 },
  },
  BPD: {
    id: "BPD",
    short: "BPD",
    name: "Ball-Playing Defender",
    line: "def",
    compatiblePositions: ["CB"],
    duties: ["De"],
    defaultDuty: "De",
    keyAttributes: ["Passing", "Composure", "Marking", "Vision"],
    summary: "Steps out with the ball to break the first pressing line with vertical passes.",
    movementDelta: { dx: 0, dy: -3 },
  },
  WCB: {
    id: "WCB",
    short: "WCB",
    name: "Wide Centre-Back",
    line: "def",
    compatiblePositions: ["CB", "LB", "RB"],
    duties: ["De", "Su"],
    defaultDuty: "Su",
    keyAttributes: ["Tackling", "Dribbling", "Pace", "Positioning"],
    summary: "Covers wide channels in a back three and steps forward to underlap.",
    movementDelta: { dx: 4, dy: -4 },
  },
  G: {
    id: "G",
    short: "G",
    name: "Goalkeeper",
    line: "gk",
    compatiblePositions: ["GK"],
    duties: ["De"],
    defaultDuty: "De",
    keyAttributes: ["Reflexes", "Handling", "Positioning", "Command"],
    summary: "Commands the penalty area and prioritizes safe, reliable distribution.",
    movementDelta: { dx: 0, dy: 0 },
  },
  SK: {
    id: "SK",
    short: "SK",
    name: "Sweeper Keeper",
    line: "gk",
    compatiblePositions: ["GK"],
    duties: ["De", "Su"],
    defaultDuty: "Su",
    keyAttributes: ["Rushing Out", "Passing", "Reflexes", "Composure"],
    summary: "Sweeps balls behind a high line and acts as an extra build-up option.",
    movementDelta: { dx: 0, dy: -4 },
  },
};

export const INITIAL_SQUAD: PlayerRecord[] = [
  {
    id: "welbeck",
    number: 18,
    name: "Danny Welbeck",
    shortName: "Welbeck",
    naturalPositions: ["ST"],
    accomplishedPositions: ["LW", "AM", "RW"],
    ability: 3.5,
    condition: 94,
    sharpness: 91,
    foot: "R",
    form: 7.3,
    morale: "Good",
    roleScores: { AF: 88, DLF: 85, TF: 74 },
    attributes: { Finishing: 15, "Off The Ball": 16, Pace: 14, Composure: 15, Strength: 13, Heading: 13, Passing: 13, Vision: 13 },
  },
  {
    id: "palmer",
    number: 10,
    name: "Cole Palmer",
    shortName: "Palmer",
    naturalPositions: ["AM", "RW"],
    accomplishedPositions: ["LW", "ST"],
    ability: 4.5,
    condition: 96,
    sharpness: 94,
    foot: "L",
    form: 8.1,
    morale: "Superb",
    roleScores: { AP: 96, SS: 95, IF: 93, DLF: 89, AF: 76, TF: 42 },
    attributes: { Finishing: 16, Vision: 18, Passing: 17, Technique: 18, Composure: 18, Dribbling: 16, Strength: 9, "Jumping Reach": 8, Heading: 7, "Off The Ball": 16 },
  },
  {
    id: "james",
    number: 24,
    name: "Reece James",
    shortName: "James",
    naturalPositions: ["RB", "RWB"],
    accomplishedPositions: ["CB", "DM", "CM"],
    ability: 4.0,
    condition: 82,
    sharpness: 78,
    foot: "R",
    form: 7.4,
    morale: "Good",
    roleScores: { WB: 94, FB: 93, IWB: 91, WCB: 86, BWM: 76, DM: 78, BTBM: 74 },
    attributes: { Crossing: 17, Tackling: 15, Strength: 16, Passing: 15, Stamina: 13, Positioning: 14, "Work Rate": 15, Pace: 15 },
  },
  {
    id: "fofana",
    number: 3,
    name: "Wesley Fofana",
    shortName: "Fofana",
    naturalPositions: ["CB"],
    accomplishedPositions: ["RB"],
    ability: 3.5,
    condition: 86,
    sharpness: 84,
    foot: "R",
    form: 7.1,
    morale: "Good",
    roleScores: { CB: 91, BPD: 87, WCB: 89, FB: 75, BTBM: 46, BWM: 52, CM: 45 },
    attributes: { Marking: 15, Tackling: 16, Pace: 16, Heading: 14, Positioning: 15, Passing: 12, "Off The Ball": 9, Stamina: 13, "Work Rate": 13 },
  },
  {
    id: "caicedo",
    number: 25,
    name: "Moisés Caicedo",
    shortName: "Caicedo",
    naturalPositions: ["DM", "CM"],
    accomplishedPositions: ["RB"],
    ability: 4.0,
    condition: 95,
    sharpness: 93,
    foot: "R",
    form: 7.7,
    morale: "Superb",
    roleScores: { BWM: 95, DM: 94, BTBM: 92, DLP: 86, IWB: 74, FB: 61, WB: 56 },
    attributes: { Tackling: 17, "Work Rate": 18, Stamina: 18, Aggression: 16, Positioning: 16, Passing: 15, Crossing: 10, Pace: 14 },
  },
  {
    id: "gusto",
    number: 27,
    name: "Malo Gusto",
    shortName: "Gusto",
    naturalPositions: ["RB", "RWB"],
    accomplishedPositions: ["LB", "LWB"],
    ability: 3.5,
    condition: 91,
    sharpness: 89,
    foot: "R",
    form: 7.2,
    morale: "Good",
    roleScores: { WB: 90, FB: 89, IWB: 80 },
    attributes: { Pace: 17, Stamina: 16, Crossing: 14, Tackling: 14, "Work Rate": 16, Positioning: 13 },
  },
  {
    id: "lavia",
    number: 45,
    name: "Roméo Lavia",
    shortName: "Lavia",
    naturalPositions: ["DM", "CM"],
    accomplishedPositions: ["AM"],
    ability: 3.5,
    condition: 79,
    sharpness: 81,
    foot: "R",
    form: 7.3,
    morale: "Good",
    roleScores: { DM: 90, DLP: 91, BWM: 86, BTBM: 84 },
    attributes: { Passing: 15, Composure: 16, Tackling: 15, Positioning: 15, Anticipation: 15, Vision: 14, "Work Rate": 15 },
  },
  {
    id: "colwill",
    number: 6,
    name: "Levi Colwill",
    shortName: "Colwill",
    naturalPositions: ["CB"],
    accomplishedPositions: ["LB"],
    ability: 4.0,
    condition: 97,
    sharpness: 95,
    foot: "L",
    form: 7.5,
    morale: "Superb",
    roleScores: { CB: 92, BPD: 94, WCB: 91, FB: 78 },
    attributes: { Marking: 15, Tackling: 15, Passing: 15, Composure: 16, Heading: 15, Positioning: 15, Vision: 14 },
  },
  {
    id: "lacroix",
    number: 5,
    name: "Maxence Lacroix",
    shortName: "Lacroix",
    naturalPositions: ["CB"],
    accomplishedPositions: ["RB"],
    ability: 3.5,
    condition: 93,
    sharpness: 90,
    foot: "R",
    form: 7.2,
    morale: "Good",
    roleScores: { CB: 90, BPD: 83, WCB: 86 },
    attributes: { Pace: 17, Marking: 15, Tackling: 15, Heading: 15, Positioning: 14, Passing: 12 },
  },
  {
    id: "anselmino",
    number: 30,
    name: "Aarón Anselmino",
    shortName: "Anselmino",
    naturalPositions: ["CB"],
    accomplishedPositions: ["RB", "DM"],
    ability: 3.0,
    condition: 92,
    sharpness: 85,
    foot: "R",
    form: 6.9,
    morale: "Good",
    roleScores: { CB: 84, BPD: 82, WCB: 83, DM: 72 },
    attributes: { Marking: 14, Tackling: 14, Heading: 14, Positioning: 14, Passing: 13, Composure: 13 },
  },
  {
    id: "martinez",
    number: 1,
    name: "Emiliano Martínez",
    shortName: "Martínez",
    naturalPositions: ["GK"],
    accomplishedPositions: [],
    ability: 4.5,
    condition: 99,
    sharpness: 97,
    foot: "R",
    form: 7.6,
    morale: "Superb",
    roleScores: { G: 95, SK: 90 },
    attributes: { Reflexes: 17, Handling: 16, Positioning: 16, Command: 17, "Rushing Out": 15, Passing: 13, Composure: 16 },
  },
  // Bench (S1-S5 from screenshot + extra tactical bench depth)
  {
    id: "penders",
    number: 39,
    name: "Mike Penders",
    shortName: "Penders",
    naturalPositions: ["GK"],
    accomplishedPositions: [],
    ability: 3.0,
    condition: 100,
    sharpness: 86,
    foot: "R",
    form: 7.0,
    morale: "Good",
    roleScores: { G: 84, SK: 82 },
    attributes: { Reflexes: 14, Handling: 14, Positioning: 13, Command: 14, Passing: 13 },
  },
  {
    id: "rogers",
    number: 17,
    name: "Morgan Rogers",
    shortName: "Rogers",
    naturalPositions: ["AM", "LW"],
    accomplishedPositions: ["RW", "ST", "CM"],
    ability: 3.5,
    condition: 96,
    sharpness: 92,
    foot: "R",
    form: 7.5,
    morale: "Superb",
    roleScores: { SS: 89, IF: 88, AP: 84, MEZ: 85, DLF: 84, AF: 81, BTBM: 78 },
    attributes: { Dribbling: 16, Strength: 15, Acceleration: 15, Finishing: 14, "Off The Ball": 15, Passing: 14, Stamina: 15 },
  },
  {
    id: "neto",
    number: 7,
    name: "Pedro Neto",
    shortName: "Neto",
    naturalPositions: ["RW", "LW"],
    accomplishedPositions: ["AM", "ST"],
    ability: 4.0,
    condition: 88,
    sharpness: 90,
    foot: "L",
    form: 7.4,
    morale: "Good",
    roleScores: { W: 93, IF: 91, AF: 82, AP: 80 },
    attributes: { Pace: 18, Acceleration: 18, Crossing: 16, Dribbling: 16, Finishing: 13, Agility: 17 },
  },
  {
    id: "barco",
    number: 4,
    name: "Valentín Barco",
    shortName: "Barco",
    naturalPositions: ["LB", "LWB"],
    accomplishedPositions: ["CM", "DM", "LW"],
    ability: 3.5,
    condition: 95,
    sharpness: 91,
    foot: "L",
    form: 7.3,
    morale: "Good",
    roleScores: { WB: 90, IWB: 91, FB: 85, MEZ: 83, BTBM: 81, DLP: 82 },
    attributes: { Crossing: 15, Passing: 15, Technique: 16, Stamina: 15, "Work Rate": 16, Dribbling: 15, Pace: 15 },
  },
  {
    id: "hato",
    number: 21,
    name: "Jorrel Hato",
    shortName: "Hato",
    naturalPositions: ["LB", "CB"],
    accomplishedPositions: ["LWB", "DM"],
    ability: 3.5,
    condition: 94,
    sharpness: 88,
    foot: "L",
    form: 7.2,
    morale: "Good",
    roleScores: { FB: 88, WB: 84, CB: 87, BPD: 88, WCB: 89, IWB: 86 },
    attributes: { Tackling: 15, Positioning: 15, Passing: 14, Pace: 15, Composure: 15, Marking: 14 },
  },
  // Reserves
  {
    id: "fernandez",
    number: 8,
    name: "Enzo Fernández",
    shortName: "Enzo",
    naturalPositions: ["CM", "DM"],
    accomplishedPositions: ["AM"],
    ability: 4.0,
    condition: 84,
    sharpness: 87,
    foot: "R",
    form: 7.5,
    morale: "Good",
    roleScores: { DLP: 93, BTBM: 91, MEZ: 89, AP: 88, BWM: 80 },
    attributes: { Passing: 17, Vision: 17, Stamina: 16, "Work Rate": 16, Composure: 16, Tackling: 14, "Off The Ball": 15 },
  },
  {
    id: "delap",
    number: 9,
    name: "Liam Delap",
    shortName: "Delap",
    naturalPositions: ["ST"],
    accomplishedPositions: [],
    ability: 3.5,
    condition: 98,
    sharpness: 93,
    foot: "R",
    form: 7.4,
    morale: "Superb",
    roleScores: { TF: 91, AF: 88, DLF: 80 },
    attributes: { Strength: 17, "Jumping Reach": 15, Heading: 15, Finishing: 15, Bravery: 16, Pace: 15, "Off The Ball": 15 },
  },
  {
    id: "cucurella",
    number: 3,
    name: "Marc Cucurella",
    shortName: "Cucurella",
    naturalPositions: ["LB", "LWB"],
    accomplishedPositions: ["CB"],
    ability: 4.0,
    condition: 90,
    sharpness: 92,
    foot: "L",
    form: 7.6,
    morale: "Superb",
    roleScores: { FB: 92, WB: 91, IWB: 90, WCB: 82 },
    attributes: { Tackling: 16, Stamina: 17, "Work Rate": 17, Positioning: 15, Crossing: 14, Pace: 15 },
  },
];

export const DEFAULT_INSTRUCTIONS: InstructionState = {
  directness: 5, // Much Direct (active)
  tempo: 5, // Much Higher (active)
  width: 3,
  creativeFreedom: 3,
  timeWasting: "Less Often",
  buildUp: "Bypass Press", // active
  passReception: "Pass Into Space", // active
  progressThrough: "Balanced",
  supportingRuns: "Balanced",
  finalThirdPatience: "Standard",
  dribbling: "Balanced",
  crossingStyle: "Mixed",
  shotsFromDistance: "Balanced",

  lineOfEngagement: 2, // Low Block (active)
  defensiveLine: 2, // Lower (active)
  triggerPress: 3,
  pressingTrap: "Trap Outside", // active
  tackling: "Standard",
  preventShortGk: false,
  crossEngagement: "Stop Crosses", // active

  onWin: "Counter-Attack", // active
  onLoss: "Regroup", // active
  gkSpeed: "Distribute Quickly", // active
  gkDistribution: "Long Kicks", // active
  gkTarget: "Anyone",
};

export const HIGH_PRESS_INSTRUCTIONS: InstructionState = {
  directness: 2,
  tempo: 4,
  width: 4,
  creativeFreedom: 4,
  timeWasting: "Less Often",
  buildUp: "Play Through Press",
  passReception: "Into Feet",
  progressThrough: "Balanced",
  supportingRuns: "Overlap",
  finalThirdPatience: "Work Into Box",
  dribbling: "Run At Defense",
  crossingStyle: "Low",
  shotsFromDistance: "Be Selective",

  lineOfEngagement: 5,
  defensiveLine: 4,
  triggerPress: 5,
  pressingTrap: "Trap Inside",
  tackling: "Get Stuck In",
  preventShortGk: true,
  crossEngagement: "Stop Crosses",

  onWin: "Counter-Attack",
  onLoss: "Counter-Press",
  gkSpeed: "Distribute Quickly",
  gkDistribution: "Roll Out",
  gkTarget: "Centre-Backs",
};

export const CONTROL_INSTRUCTIONS: InstructionState = {
  directness: 2,
  tempo: 2,
  width: 3,
  creativeFreedom: 4,
  timeWasting: "Standard",
  buildUp: "Play Through Press",
  passReception: "Into Feet",
  progressThrough: "Middle",
  supportingRuns: "Underlap",
  finalThirdPatience: "Work Into Box",
  dribbling: "Balanced",
  crossingStyle: "Low",
  shotsFromDistance: "Be Selective",

  lineOfEngagement: 4,
  defensiveLine: 4,
  triggerPress: 4,
  pressingTrap: "Trap Inside",
  tackling: "Standard",
  preventShortGk: true,
  crossEngagement: "Balanced",

  onWin: "Hold Shape",
  onLoss: "Counter-Press",
  gkSpeed: "Slow Pace Down",
  gkDistribution: "Short Kicks",
  gkTarget: "Centre-Backs",
};

export const STYLE_PRESETS: Record<
  StylePresetId,
  { mentality: MentalityId; instructions: InstructionState; blurb: string }
> = {
  "Direct Counter": {
    mentality: "Cautious",
    instructions: DEFAULT_INSTRUCTIONS,
    blurb: "Absorb pressure in a compact block and spring vertical balls into space.",
  },
  Gegenpress: {
    mentality: "Positive",
    instructions: HIGH_PRESS_INSTRUCTIONS,
    blurb: "Win the ball high immediately after losing it and attack unsettled defences.",
  },
  "Control Possession": {
    mentality: "Positive",
    instructions: CONTROL_INSTRUCTIONS,
    blurb: "Dominate territory with patient short passing and controlled rest defence.",
  },
  "Wing Play": {
    mentality: "Balanced",
    instructions: {
      ...DEFAULT_INSTRUCTIONS,
      directness: 4,
      tempo: 4,
      width: 5,
      supportingRuns: "Overlap",
      finalThirdPatience: "Hit Early Crosses",
      crossingStyle: "Whipped",
      lineOfEngagement: 3,
      defensiveLine: 3,
    },
    blurb: "Stretch the pitch wide and feed overlapping runners for early deliveries.",
  },
  "Vertical Tiki-Taka": {
    mentality: "Positive",
    instructions: {
      ...CONTROL_INSTRUCTIONS,
      tempo: 4,
      width: 2,
      passReception: "Pass Into Space",
      progressThrough: "Middle",
    },
    blurb: "Narrow central triangles with crisp vertical combinations through Zone 14.",
  },
};

export const FORMATION_TEMPLATES: Record<
  FormationId,
  Omit<TacticalSlot, "playerId" | "playerInstructions">[]
> = {
  "3-5-2": [
    { slotIndex: 0, label: "LCF", basePosition: "ST", roleId: "AF", duty: "At", ip: { x: 38, y: 17 }, oop: { x: 40, y: 27 } },
    { slotIndex: 1, label: "RCF", basePosition: "ST", roleId: "TF", duty: "At", ip: { x: 62, y: 17 }, oop: { x: 60, y: 27 } },
    { slotIndex: 2, label: "LCM", basePosition: "CM", roleId: "BWM", duty: "Su", ip: { x: 32, y: 46 }, oop: { x: 35, y: 53 } },
    { slotIndex: 3, label: "RCM", basePosition: "CM", roleId: "BTBM", duty: "Su", ip: { x: 68, y: 46 }, oop: { x: 65, y: 53 } },
    { slotIndex: 4, label: "LWB", basePosition: "LWB", roleId: "FB", duty: "Su", ip: { x: 14, y: 51 }, oop: { x: 13, y: 71 } },
    { slotIndex: 5, label: "RWB", basePosition: "RWB", roleId: "FB", duty: "Su", ip: { x: 86, y: 51 }, oop: { x: 87, y: 71 } },
    { slotIndex: 6, label: "CDM", basePosition: "DM", roleId: "DM", duty: "De", ip: { x: 50, y: 59 }, oop: { x: 50, y: 61 } },
    { slotIndex: 7, label: "LCB", basePosition: "CB", roleId: "CB", duty: "De", ip: { x: 30, y: 76 }, oop: { x: 32, y: 78 } },
    { slotIndex: 8, label: "CB", basePosition: "CB", roleId: "CB", duty: "De", ip: { x: 50, y: 78 }, oop: { x: 50, y: 80 } },
    { slotIndex: 9, label: "RCB", basePosition: "CB", roleId: "CB", duty: "De", ip: { x: 70, y: 76 }, oop: { x: 68, y: 78 } },
    { slotIndex: 10, label: "GK", basePosition: "GK", roleId: "G", duty: "De", ip: { x: 50, y: 92 }, oop: { x: 50, y: 93 } },
  ],
  "4-2-3-1": [
    { slotIndex: 0, label: "ST", basePosition: "ST", roleId: "AF", duty: "At", ip: { x: 50, y: 15 }, oop: { x: 50, y: 24 } },
    { slotIndex: 1, label: "AML", basePosition: "LW", roleId: "IF", duty: "At", ip: { x: 22, y: 31 }, oop: { x: 18, y: 45 } },
    { slotIndex: 2, label: "AMC", basePosition: "AM", roleId: "AP", duty: "At", ip: { x: 50, y: 33 }, oop: { x: 50, y: 35 } },
    { slotIndex: 3, label: "AMR", basePosition: "RW", roleId: "W", duty: "Su", ip: { x: 78, y: 31 }, oop: { x: 82, y: 45 } },
    { slotIndex: 4, label: "LDM", basePosition: "DM", roleId: "BWM", duty: "De", ip: { x: 38, y: 55 }, oop: { x: 39, y: 58 } },
    { slotIndex: 5, label: "RDM", basePosition: "DM", roleId: "DLP", duty: "Su", ip: { x: 62, y: 55 }, oop: { x: 61, y: 58 } },
    { slotIndex: 6, label: "LB", basePosition: "LB", roleId: "WB", duty: "Su", ip: { x: 15, y: 66 }, oop: { x: 16, y: 76 } },
    { slotIndex: 7, label: "LCB", basePosition: "CB", roleId: "BPD", duty: "De", ip: { x: 38, y: 77 }, oop: { x: 39, y: 79 } },
    { slotIndex: 8, label: "RCB", basePosition: "CB", roleId: "CB", duty: "De", ip: { x: 62, y: 77 }, oop: { x: 61, y: 79 } },
    { slotIndex: 9, label: "RB", basePosition: "RB", roleId: "IWB", duty: "Su", ip: { x: 85, y: 66 }, oop: { x: 84, y: 76 } },
    { slotIndex: 10, label: "GK", basePosition: "GK", roleId: "SK", duty: "Su", ip: { x: 50, y: 92 }, oop: { x: 50, y: 93 } },
  ],
  "4-3-3": [
    { slotIndex: 0, label: "LW", basePosition: "LW", roleId: "IF", duty: "At", ip: { x: 22, y: 22 }, oop: { x: 19, y: 42 } },
    { slotIndex: 1, label: "ST", basePosition: "ST", roleId: "AF", duty: "At", ip: { x: 50, y: 16 }, oop: { x: 50, y: 26 } },
    { slotIndex: 2, label: "RW", basePosition: "RW", roleId: "IF", duty: "At", ip: { x: 78, y: 22 }, oop: { x: 81, y: 42 } },
    { slotIndex: 3, label: "LCM", basePosition: "CM", roleId: "MEZ", duty: "Su", ip: { x: 33, y: 45 }, oop: { x: 34, y: 54 } },
    { slotIndex: 4, label: "CDM", basePosition: "DM", roleId: "DM", duty: "De", ip: { x: 50, y: 58 }, oop: { x: 50, y: 60 } },
    { slotIndex: 5, label: "RCM", basePosition: "CM", roleId: "BTBM", duty: "Su", ip: { x: 67, y: 45 }, oop: { x: 66, y: 54 } },
    { slotIndex: 6, label: "LB", basePosition: "LB", roleId: "WB", duty: "Su", ip: { x: 15, y: 67 }, oop: { x: 16, y: 76 } },
    { slotIndex: 7, label: "LCB", basePosition: "CB", roleId: "BPD", duty: "De", ip: { x: 38, y: 78 }, oop: { x: 39, y: 79 } },
    { slotIndex: 8, label: "RCB", basePosition: "CB", roleId: "CB", duty: "De", ip: { x: 62, y: 78 }, oop: { x: 61, y: 79 } },
    { slotIndex: 9, label: "RB", basePosition: "RB", roleId: "FB", duty: "Su", ip: { x: 85, y: 67 }, oop: { x: 84, y: 76 } },
    { slotIndex: 10, label: "GK", basePosition: "GK", roleId: "SK", duty: "De", ip: { x: 50, y: 92 }, oop: { x: 50, y: 93 } },
  ],
  "3-4-2-1": [
    { slotIndex: 0, label: "ST", basePosition: "ST", roleId: "AF", duty: "At", ip: { x: 50, y: 15 }, oop: { x: 50, y: 25 } },
    { slotIndex: 1, label: "LAM", basePosition: "AM", roleId: "SS", duty: "At", ip: { x: 34, y: 31 }, oop: { x: 34, y: 44 } },
    { slotIndex: 2, label: "RAM", basePosition: "AM", roleId: "AP", duty: "At", ip: { x: 66, y: 31 }, oop: { x: 66, y: 44 } },
    { slotIndex: 3, label: "LWB", basePosition: "LWB", roleId: "WB", duty: "At", ip: { x: 14, y: 47 }, oop: { x: 13, y: 72 } },
    { slotIndex: 4, label: "LCM", basePosition: "CM", roleId: "BWM", duty: "De", ip: { x: 38, y: 54 }, oop: { x: 39, y: 58 } },
    { slotIndex: 5, label: "RCM", basePosition: "CM", roleId: "DLP", duty: "Su", ip: { x: 62, y: 54 }, oop: { x: 61, y: 58 } },
    { slotIndex: 6, label: "RWB", basePosition: "RWB", roleId: "WB", duty: "At", ip: { x: 86, y: 47 }, oop: { x: 87, y: 72 } },
    { slotIndex: 7, label: "LCB", basePosition: "CB", roleId: "WCB", duty: "Su", ip: { x: 28, y: 76 }, oop: { x: 31, y: 78 } },
    { slotIndex: 8, label: "CB", basePosition: "CB", roleId: "CB", duty: "De", ip: { x: 50, y: 78 }, oop: { x: 50, y: 80 } },
    { slotIndex: 9, label: "RCB", basePosition: "CB", roleId: "WCB", duty: "Su", ip: { x: 72, y: 76 }, oop: { x: 69, y: 78 } },
    { slotIndex: 10, label: "GK", basePosition: "GK", roleId: "SK", duty: "De", ip: { x: 50, y: 92 }, oop: { x: 50, y: 93 } },
  ],
};

// Aston Villa expected 4-2-3-1 (positioned facing DOWN towards our goal!)
export const ASTON_VILLA_OPPONENT: {
  club: string;
  fixture: string;
  formation: string;
  style: string;
  keyThreats: string[];
  players: OpponentPlayer[];
} = {
  club: "Aston Villa",
  fixture: "Sun 16 Aug 2026 · Away · In 6d",
  formation: "4-2-3-1",
  style: "High-Line Vertical Transitions",
  keyThreats: [
    "Ollie Watkins attacks channels behind wide centre-backs on early diagonals.",
    "High defensive line leaves 28m space behind Konsa & Torres — suits Pass Into Space.",
    "Left-side overload via Digne & Bailey targets space behind RWB.",
  ],
  players: [
    { number: 11, name: "Watkins", pos: "ST", x: 50, y: 69, threat: "Channel runner" },
    { number: 31, name: "Bailey", pos: "LW", x: 20, y: 57, threat: "1v1 isolation" },
    { number: 7, name: "McGinn", pos: "AM", x: 50, y: 55, threat: "Zone 14 press" },
    { number: 9, name: "Malen", pos: "RW", x: 80, y: 57, threat: "Back-post runs" },
    { number: 8, name: "Tielemans", pos: "DM", x: 39, y: 41 },
    { number: 24, name: "Onana", pos: "DM", x: 61, y: 41 },
    { number: 12, name: "Digne", pos: "LB", x: 16, y: 30 },
    { number: 4, name: "Konsa", pos: "CB", x: 39, y: 24 },
    { number: 14, name: "Torres", pos: "CB", x: 61, y: 24 },
    { number: 2, name: "Cash", pos: "RB", x: 84, y: 30 },
    { number: 25, name: "Olsen", pos: "GK", x: 50, y: 10 },
  ],
};

export function createInitialTacticSlots(): TacticSlotSnapshot[] {
  // Slot 1 matches the exact screenshot XI (including the real mismatches to fix!)
  const screenshotLineupIds = [
    "welbeck", // LCF AF-At
    "palmer", // RCF TF-At (MISMATCH!)
    "james", // LCM BWM-Su (accomplished)
    "fofana", // RCM BTBM-Su (MISMATCH!)
    "caicedo", // LWB FB-Su (MISMATCH!)
    "gusto", // RWB FB-Su (natural)
    "lavia", // CDM DM-De (natural)
    "colwill", // LCB CB-De (natural)
    "lacroix", // CB CB-De (natural)
    "anselmino", // RCB CB-De (natural)
    "martinez", // GK G-De (natural)
  ];

  const slot1: TacticSlotSnapshot = {
    id: 1,
    name: "3-5-2 Direct Counter",
    formation: "3-5-2",
    style: "Direct Counter",
    mentality: "Cautious",
    familiarityBase: 72,
    instructions: { ...DEFAULT_INSTRUCTIONS },
    slots: FORMATION_TEMPLATES["3-5-2"].map((tpl, idx) => ({
      ...tpl,
      playerId: screenshotLineupIds[idx],
      playerInstructions:
        idx === 0 ? ["Move Into Channels"] : idx === 6 ? ["Hold Position"] : [],
    })),
  };

  const slot2LineupIds = [
    "delap", // ST
    "rogers", // AML
    "palmer", // AMC
    "neto", // AMR
    "caicedo", // LDM
    "fernandez", // RDM
    "cucurella", // LB
    "colwill", // LCB
    "fofana", // RCB
    "james", // RB
    "martinez", // GK
  ];

  const slot2: TacticSlotSnapshot = {
    id: 2,
    name: "4-2-3-1 Gegenpress",
    formation: "4-2-3-1",
    style: "Gegenpress",
    mentality: "Positive",
    familiarityBase: 86,
    instructions: { ...HIGH_PRESS_INSTRUCTIONS },
    slots: FORMATION_TEMPLATES["4-2-3-1"].map((tpl, idx) => ({
      ...tpl,
      playerId: slot2LineupIds[idx],
      playerInstructions:
        idx === 2 ? ["Roam From Position", "Take More Risks"] : [],
    })),
  };

  const slot3LineupIds = [
    "welbeck",
    "rogers",
    "palmer",
    "barco",
    "caicedo",
    "lavia",
    "gusto",
    "colwill",
    "lacroix",
    "fofana",
    "martinez",
  ];

  const slot3: TacticSlotSnapshot = {
    id: 3,
    name: "3-4-2-1 Control",
    formation: "3-4-2-1",
    style: "Control Possession",
    mentality: "Positive",
    familiarityBase: 64,
    instructions: { ...CONTROL_INSTRUCTIONS },
    slots: FORMATION_TEMPLATES["3-4-2-1"].map((tpl, idx) => ({
      ...tpl,
      playerId: slot3LineupIds[idx],
      playerInstructions: [],
    })),
  };

  return [slot1, slot2, slot3];
}

export function getInitialBenchIds(slots: TacticalSlot[]): string[] {
  const used = new Set(slots.map((s) => s.playerId).filter(Boolean) as string[]);
  const preferred = ["penders", "rogers", "neto", "barco", "hato"];
  const bench = preferred.filter((id) => !used.has(id));
  for (const p of INITIAL_SQUAD) {
    if (bench.length >= 5) break;
    if (!used.has(p.id) && !bench.includes(p.id)) {
      bench.push(p.id);
    }
  }
  return bench;
}

export function computeRoleSuitability(
  player: PlayerRecord | null | undefined,
  basePosition: PositionCode,
  roleId: string,
): SuitabilityResult {
  if (!player) {
    return {
      score: 0,
      tier: "mismatch",
      label: "Empty",
      reason: "No player assigned to this slot.",
    };
  }

  const isNaturalPos = player.naturalPositions.includes(basePosition);
  const isAccomplishedPos = player.accomplishedPositions.includes(basePosition);
  const explicitRoleScore = player.roleScores[roleId];

  // Position compatibility check (e.g., LWB <-> LB)
  const wingEquivalent =
    (basePosition === "LWB" && player.naturalPositions.includes("LB")) ||
    (basePosition === "RWB" && player.naturalPositions.includes("RB")) ||
    (basePosition === "LB" && player.naturalPositions.includes("LWB")) ||
    (basePosition === "RB" && player.naturalPositions.includes("RWB"));

  let score: number;
  if (explicitRoleScore !== undefined) {
    score = explicitRoleScore;
    // Penalize out-of-position even if role matches on another flank (e.g. RB playing LWB)
    if (!isNaturalPos && !isAccomplishedPos && !wingEquivalent) {
      score = Math.min(score, 58);
    }
  } else if (isNaturalPos || wingEquivalent) {
    score = 86;
  } else if (isAccomplishedPos) {
    score = 72;
  } else if (basePosition === "GK" || player.naturalPositions.includes("GK")) {
    score = 12;
  } else {
    score = 44;
  }

  // Footedness bonus/penalty for wide fullbacks/wingbacks
  if ((basePosition === "LWB" || basePosition === "LB") && player.foot === "R" && !isNaturalPos && !isAccomplishedPos) {
    score = Math.max(25, score - 8);
  }

  score = Math.max(10, Math.min(99, Math.round(score)));

  if (score >= 82) {
    return {
      score,
      tier: "natural",
      label: "Natural",
      reason: `${player.shortName} is a natural fit at ${basePosition} (${roleId}).`,
    };
  }
  if (score >= 68) {
    return {
      score,
      tier: "accomplished",
      label: "Accomplished",
      reason: `${player.shortName} is comfortable at ${basePosition} (${roleId}).`,
    };
  }
  if (score >= 54) {
    return {
      score,
      tier: "makeshift",
      label: "Makeshift",
      reason: `${player.shortName} (${player.naturalPositions.join("/")}) is playing out of preferred lane at ${basePosition}.`,
    };
  }
  return {
    score,
    tier: "mismatch",
    label: "Out of Role",
    reason: `${player.shortName} (${player.naturalPositions.join("/")}) is unsuited to ${roleId} at ${basePosition}.`,
  };
}

export function getActiveInstructionsCount(
  inst: InstructionState,
  phase: TacticalPhase,
): number {
  if (phase === "ip") {
    let n = 0;
    if (inst.directness !== 3) n++;
    if (inst.tempo !== 3) n++;
    if (inst.width !== 3) n++;
    if (inst.creativeFreedom !== 3) n++;
    if (inst.timeWasting !== "Less Often") n++;
    if (inst.buildUp !== "Balanced") n++;
    if (inst.passReception !== "Balanced") n++;
    if (inst.progressThrough !== "Balanced") n++;
    if (inst.supportingRuns !== "Balanced") n++;
    if (inst.finalThirdPatience !== "Standard") n++;
    if (inst.dribbling !== "Balanced") n++;
    if (inst.crossingStyle !== "Mixed") n++;
    if (inst.shotsFromDistance !== "Balanced") n++;
    return n;
  }
  if (phase === "oop") {
    let n = 0;
    if (inst.lineOfEngagement !== 3) n++;
    if (inst.defensiveLine !== 3) n++;
    if (inst.triggerPress !== 3) n++;
    if (inst.pressingTrap !== "Balanced") n++;
    if (inst.tackling !== "Standard") n++;
    if (inst.preventShortGk) n++;
    if (inst.crossEngagement !== "Balanced") n++;
    return n;
  }
  let n = 0;
  if (inst.onWin !== "Balanced") n++;
  if (inst.onLoss !== "Balanced") n++;
  if (inst.gkSpeed !== "Standard") n++;
  if (inst.gkDistribution !== "Mixed") n++;
  if (inst.gkTarget !== "Anyone") n++;
  return n;
}

export function computeTacticalMetrics(
  tactic: TacticSlotSnapshot,
  squad: PlayerRecord[],
): {
  familiarity: number;
  intensity: number;
  mismatchCount: number;
  avgFit: number;
  avgCondition: number;
  fluidity: "Structured" | "Flexible" | "Fluid";
} {
  const byId = new Map(squad.map((p) => [p.id, p]));
  let totalFit = 0;
  let totalCond = 0;
  let filled = 0;
  let mismatchCount = 0;

  for (const s of tactic.slots) {
    const p = s.playerId ? byId.get(s.playerId) : undefined;
    if (!p) continue;
    filled++;
    const fit = computeRoleSuitability(p, s.basePosition, s.roleId);
    totalFit += fit.score;
    totalCond += p.condition;
    if (fit.tier === "mismatch" || fit.tier === "makeshift") {
      mismatchCount++;
    }
  }

  const avgFit = filled > 0 ? Math.round(totalFit / filled) : 0;
  const avgCondition = filled > 0 ? Math.round(totalCond / filled) : 0;

  // Familiarity blends base familiarity with how well the selected XI fits its roles
  const familiarity = Math.max(
    25,
    Math.min(99, Math.round(tactic.familiarityBase * 0.55 + avgFit * 0.45 - mismatchCount * 2)),
  );

  // Intensity calibrated so Cautious Low Block sits ~55-60% and High Gegenpress hits ~85-92%
  const i = tactic.instructions;
  const mentalityFactor =
    tactic.mentality === "Attacking"
      ? 10
      : tactic.mentality === "Positive"
        ? 6
        : tactic.mentality === "Balanced"
          ? 2
          : tactic.mentality === "Cautious"
            ? -5
            : -10;
  let intensity =
    18 +
    i.tempo * 5 +
    i.triggerPress * 6 +
    i.lineOfEngagement * 6 +
    mentalityFactor;
  if (i.onLoss === "Counter-Press") intensity += 12;
  if (i.onLoss === "Regroup") intensity -= 6;
  if (i.onWin === "Counter-Attack") intensity += 4;
  if (i.tackling === "Get Stuck In") intensity += 7;
  if (i.preventShortGk) intensity += 4;
  intensity = Math.max(20, Math.min(98, Math.round(intensity)));

  const fluidity: "Structured" | "Flexible" | "Fluid" =
    i.creativeFreedom >= 4 ? "Fluid" : i.creativeFreedom <= 2 ? "Structured" : "Flexible";

  return {
    familiarity,
    intensity,
    mismatchCount,
    avgFit,
    avgCondition,
    fluidity,
  };
}

export function computeSynergies(
  slots: TacticalSlot[],
  squad: PlayerRecord[],
): SynergyLink[] {
  const byId = new Map(squad.map((p) => [p.id, p]));
  const links: SynergyLink[] = [];

  // Strike partnership (0 & 1 in 3-5-2)
  const s0 = slots[0];
  const s1 = slots[1];
  if (s0 && s1 && s0.playerId && s1.playerId && s0.basePosition === "ST" && s1.basePosition === "ST") {
    const p0 = byId.get(s0.playerId);
    const p1 = byId.get(s1.playerId);
    if (p0 && p1) {
      const fit0 = computeRoleSuitability(p0, s0.basePosition, s0.roleId);
      const fit1 = computeRoleSuitability(p1, s1.basePosition, s1.roleId);
      const complementary = s0.roleId !== s1.roleId;
      links.push({
        id: "strike-pair",
        fromSlot: s0.slotIndex,
        toSlot: s1.slotIndex,
        strength: fit0.score >= 80 && fit1.score >= 80 && complementary ? "strong" : fit1.score < 55 ? "strained" : "developing",
        title: `${p0.shortName} & ${p1.shortName} (${s0.roleId} + ${s1.roleId})`,
        detail:
          fit1.score < 55
            ? `${p1.shortName} struggles as a ${s1.roleId} — switch to DLF or SS to unlock their link-up.`
            : `Complementary ${s0.roleId}/${s1.roleId} movement creates space in behind and between the lines.`,
        matchesTogether: 11,
      });
    }
  }

  // Centre-back partnership
  const cbs = slots.filter((s) => s.basePosition === "CB" && s.playerId);
  if (cbs.length >= 2) {
    const first = cbs[0];
    const second = cbs[1];
    const pA = byId.get(first.playerId!);
    const pB = byId.get(second.playerId!);
    if (pA && pB) {
      const leftRightBalance = pA.foot === "L" && pB.foot === "R";
      links.push({
        id: "cb-pair",
        fromSlot: first.slotIndex,
        toSlot: second.slotIndex,
        strength: leftRightBalance ? "strong" : "developing",
        title: `${pA.shortName} & ${pB.shortName} (Back-Line Duo)`,
        detail: leftRightBalance
          ? "Natural left/right footed pairing speeds up clean build-up angles under pressure."
          : "Solid central pairing — add a left-footed LCB for cleaner diagonal exits.",
        matchesTogether: 19,
      });
    }
  }

  // Midfield pivot link
  const mids = slots.filter((s) => (s.basePosition === "CM" || s.basePosition === "DM") && s.playerId);
  if (mids.length >= 2) {
    const mA = mids[0];
    const mB = mids[mids.length - 1];
    const pA = byId.get(mA.playerId!);
    const pB = byId.get(mB.playerId!);
    if (pA && pB) {
      const fitA = computeRoleSuitability(pA, mA.basePosition, mA.roleId);
      const fitB = computeRoleSuitability(pB, mB.basePosition, mB.roleId);
      if (fitA.score >= 78 && fitB.score >= 78) {
        links.push({
          id: "mid-pivot",
          fromSlot: mA.slotIndex,
          toSlot: mB.slotIndex,
          strength: "strong",
          title: `${pA.shortName} & ${pB.shortName} (Engine Room)`,
          detail: "High combined work rate and defensive positioning stabilizes central transitions.",
          matchesTogether: 14,
        });
      }
    }
  }

  return links;
}

export function computeZoneCoverage(
  tactic: TacticSlotSnapshot,
  squad: PlayerRecord[],
  phase: TacticalPhase,
): ZoneCell[] {
  const byId = new Map(squad.map((p) => [p.id, p]));
  const gridLabels: [string, string, string][] = [
    ["Left Half-Space / Att", "Central Box Threat", "Right Half-Space / Att"],
    ["Left Flank Channel", "Central Engine (Zone 14)", "Right Flank Channel"],
    ["Left Defensive Flank", "Central Box Security", "Right Defensive Flank"],
  ];

  const cells: ZoneCell[] = [];
  for (let row = 0 as 0 | 1 | 2; row <= 2; row = (row + 1) as 0 | 1 | 2) {
    for (let col = 0 as 0 | 1 | 2; col <= 2; col = (col + 1) as 0 | 1 | 2) {
      const cx = col === 0 ? 18 : col === 1 ? 50 : 82;
      const cy = row === 0 ? 22 : row === 1 ? 50 : 78;

      let influence = 0;
      let mismatchPenalty = 0;
      let contributors = 0;

      for (const s of tactic.slots) {
        if (s.basePosition === "GK") continue;
        const pos = phase === "oop" ? s.oop : s.ip;
        const dist = Math.hypot(pos.x - cx, pos.y - cy);
        if (dist < 30) {
          const weight = (30 - dist) / 30;
          const p = s.playerId ? byId.get(s.playerId) : undefined;
          const fit = computeRoleSuitability(p, s.basePosition, s.roleId);
          influence += weight * (0.55 + fit.score / 180);
          if (fit.tier === "mismatch") mismatchPenalty += 16 * weight;
          if (fit.tier === "makeshift") mismatchPenalty += 8 * weight;
          contributors++;
        }
      }

      // Instruction adjustments
      let score = Math.round(35 + influence * 34 - mismatchPenalty);
      if (row === 2 && (col === 0 || col === 2) && tactic.instructions.width >= 4 && phase === "ip") {
        score -= 8;
      }
      if (row === 1 && col === 1 && tactic.instructions.pressingTrap === "Trap Outside") {
        score += 7;
      }
      score = Math.max(24, Math.min(96, score));

      const status: ZoneCell["status"] =
        score >= 72 ? "strong" : score >= 54 ? "contested" : "exposed";

      const note =
        status === "strong"
          ? `${contributors} players cover cleanly with strong role fit.`
          : status === "contested"
            ? `Moderate presence — watch turnovers against Aston Villa's ${col === 0 ? "right" : col === 2 ? "left" : "central"} runners.`
            : mismatchPenalty > 6
              ? "Role mismatch weakens control in this channel."
              : "Space opens behind advanced runners — consider deeper duty.";

      cells.push({
        id: `z-${row}-${col}`,
        row,
        col,
        label: gridLabels[row][col],
        score,
        status,
        note,
      });
    }
  }
  return cells;
}

export function quickPickBestXI(
  slots: TacticalSlot[],
  squad: PlayerRecord[],
): { slots: TacticalSlot[]; benchIds: string[] } {
  const remaining = new Set(squad.map((p) => p.id));
  const byId = new Map(squad.map((p) => [p.id, p]));

  // Sort slots so GK and rarest specialist spots pick first
  const order = [...slots].sort((a, b) => {
    if (a.basePosition === "GK") return -1;
    if (b.basePosition === "GK") return 1;
    if (a.basePosition === "LWB" || a.basePosition === "LB") return -1;
    if (b.basePosition === "LWB" || b.basePosition === "LB") return 1;
    return a.slotIndex - b.slotIndex;
  });

  const assigned = new Map<number, string>();
  const roleAdjusted = new Map<number, string>();

  for (const slot of order) {
    let bestId: string | null = null;
    let bestScore = -1;
    let bestRole = slot.roleId;

    for (const pid of remaining) {
      const player = byId.get(pid)!;
      // Pick the best role compatible with this slot's position
      const candidateRoles = Object.values(ROLES).filter((r) =>
        r.compatiblePositions.includes(slot.basePosition),
      );
      for (const r of candidateRoles.length ? candidateRoles : [ROLES[slot.roleId]]) {
        const fit = computeRoleSuitability(player, slot.basePosition, r.id).score;
        const composite = fit * 0.68 + player.ability * 6.5 + player.condition * 0.12;
        if (composite > bestScore) {
          bestScore = composite;
          bestId = pid;
          bestRole = r.id;
        }
      }
    }

    if (bestId) {
      remaining.delete(bestId);
      assigned.set(slot.slotIndex, bestId);
      roleAdjusted.set(slot.slotIndex, bestRole);
    }
  }

  const nextSlots = slots.map((s) => {
    const nextRole = roleAdjusted.get(s.slotIndex) ?? s.roleId;
    const roleDef = ROLES[nextRole] ?? ROLES[s.roleId];
    return {
      ...s,
      playerId: assigned.get(s.slotIndex) ?? null,
      roleId: nextRole,
      duty: roleDef.duties.includes(s.duty) ? s.duty : roleDef.defaultDuty,
    };
  });

  const rest = Array.from(remaining)
    .map((id) => byId.get(id)!)
    .sort((a, b) => {
      // Ensure backup GK is first on bench
      if (a.naturalPositions.includes("GK") && !b.naturalPositions.includes("GK")) return -1;
      if (!a.naturalPositions.includes("GK") && b.naturalPositions.includes("GK")) return 1;
      return b.ability - a.ability;
    });

  return {
    slots: nextSlots,
    benchIds: rest.slice(0, 7).map((p) => p.id),
  };
}

export function swapPlayerIntoSlot(
  slots: TacticalSlot[],
  benchIds: string[],
  targetSlotIndex: number,
  incomingPlayerId: string,
): { slots: TacticalSlot[]; benchIds: string[] } {
  const existingSlotIdx = slots.findIndex((s) => s.playerId === incomingPlayerId);
  const currentOccupant = slots[targetSlotIndex]?.playerId ?? null;

  if (existingSlotIdx === targetSlotIndex) {
    return { slots, benchIds };
  }

  const nextSlots = slots.map((s) => ({ ...s }));
  let nextBench = [...benchIds];

  if (existingSlotIdx !== -1) {
    // Swap two starters on the pitch
    nextSlots[existingSlotIdx].playerId = currentOccupant;
    nextSlots[targetSlotIndex].playerId = incomingPlayerId;
  } else {
    // Coming from bench or reserves
    const benchPos = nextBench.indexOf(incomingPlayerId);
    nextSlots[targetSlotIndex].playerId = incomingPlayerId;
    if (benchPos !== -1) {
      if (currentOccupant) {
        nextBench[benchPos] = currentOccupant;
      } else {
        nextBench.splice(benchPos, 1);
      }
    } else if (currentOccupant && !nextBench.includes(currentOccupant) && nextBench.length < 7) {
      nextBench.push(currentOccupant);
    }
  }

  return { slots: nextSlots, benchIds: nextBench };
}

export function applyFormationChange(
  tactic: TacticSlotSnapshot,
  nextFormation: FormationId,
): TacticSlotSnapshot {
  const tpl = FORMATION_TEMPLATES[nextFormation];
  const currentPlayers = tactic.slots.map((s) => s.playerId);
  const nextSlots: TacticalSlot[] = tpl.map((slotTpl, idx) => ({
    ...slotTpl,
    playerId: currentPlayers[idx] ?? null,
    playerInstructions: [],
  }));
  return {
    ...tactic,
    formation: nextFormation,
    name: `${nextFormation} ${tactic.style}`,
    slots: nextSlots,
  };
}

export const AVAILABLE_PLAYER_INSTRUCTIONS = [
  "Move Into Channels",
  "Hold Position",
  "Roam From Position",
  "Take More Risks",
  "Stay Wider",
  "Sit Narrower",
  "Tackle Harder",
  "Shoot Less Often",
  "Get Further Forward",
];
