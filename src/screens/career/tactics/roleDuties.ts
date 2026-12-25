import type {
  Catalogue,
  IpDuty,
  OopDuty,
  Position,
  RoleEntry,
  Slot,
  SlotPlan,
  TacticalRole,
} from "../../../types";

export type AnyDuty = IpDuty | OopDuty;
export type DutyTone = "de" | "su" | "at" | "au" | "st" | "co";

export interface DutyDisplay {
  duty: AnyDuty;
  code: "DE" | "SU" | "AT" | "AU" | "ST" | "CO";
  short: string;
  full: string;
  tone: DutyTone;
  /** Present when duty is "automatic" so tooltips show the active mentality resolution. */
  resolved?: Exclude<IpDuty, "automatic">;
}

export interface DutyBalanceSummary {
  defend: number;
  support: number;
  attack: number;
  automatic: number;
  label: string;
  tone: "good" | "mid" | "warn";
}

interface RoleDutyRule {
  ip: IpDuty[];
  defaultIp: IpDuty;
  oop?: OopDuty[];
  defaultOop?: OopDuty;
}

const IP_ONLY_DEFEND: IpDuty[] = ["defend"];
const IP_DEF_SUP: IpDuty[] = ["defend", "support"];
const IP_SUP_ONLY: IpDuty[] = ["support"];
const IP_SUP_ATK: IpDuty[] = ["support", "attack"];
const IP_ATK_ONLY: IpDuty[] = ["attack"];
const IP_DEF_SUP_ATK: IpDuty[] = ["defend", "support", "attack"];
const IP_ALL_AUTO: IpDuty[] = ["defend", "support", "attack", "automatic"];

const OOP_CB_DUTIES: OopDuty[] = ["defend", "stopper", "cover"];
const OOP_SK_DUTIES: OopDuty[] = ["defend", "support", "attack"];

/**
 * Canonical Option A (Minimalist Hybrid) duty rules for every role ID in both
 * the Rust core catalogue and browser preview fixtures.
 * - In-Possession roles expose curated Defend / Support / Attack / Automatic duties.
 * - Out-of-Possession roles stay clean and duty-free EXCEPT where defensive posture
 *   naturally splits inside a role: Centre-Backs (Defend / Stopper / Cover) and
 *   Sweeper Keeper (Defend / Support / Attack).
 */
const ROLE_DUTY_RULES: Record<string, RoleDutyRule> = {
  // Goalkeepers
  goalkeeper: { ip: IP_ONLY_DEFEND, defaultIp: "defend" },
  no_nonsense_keeper: { ip: IP_ONLY_DEFEND, defaultIp: "defend" },
  playmaking_keeper: { ip: IP_DEF_SUP, defaultIp: "defend" },
  sweeper_keeper: { ip: IP_DEF_SUP_ATK, defaultIp: "support", oop: OOP_SK_DUTIES, defaultOop: "support" },
  line_holding_keeper: { ip: [], defaultIp: "defend" },

  // Centre-backs
  centre_back: { ip: IP_ONLY_DEFEND, defaultIp: "defend", oop: OOP_CB_DUTIES, defaultOop: "defend" },
  central_defender: { ip: IP_ONLY_DEFEND, defaultIp: "defend", oop: OOP_CB_DUTIES, defaultOop: "defend" },
  ball_playing_defender: { ip: IP_DEF_SUP, defaultIp: "defend", oop: OOP_CB_DUTIES, defaultOop: "defend" },
  no_nonsense_defender: { ip: IP_ONLY_DEFEND, defaultIp: "defend", oop: OOP_CB_DUTIES, defaultOop: "defend" },
  wide_centre_back: { ip: IP_DEF_SUP_ATK, defaultIp: "defend", oop: OOP_CB_DUTIES, defaultOop: "defend" },
  overlapping_centre_back: { ip: IP_DEF_SUP_ATK, defaultIp: "attack" },
  libero: { ip: IP_DEF_SUP, defaultIp: "defend", oop: OOP_CB_DUTIES, defaultOop: "defend" },

  // Full-backs & Wing-backs
  full_back: { ip: IP_ALL_AUTO, defaultIp: "support" },
  wing_back: { ip: IP_ALL_AUTO, defaultIp: "support" },
  inverted_full_back: { ip: IP_ALL_AUTO, defaultIp: "support" },
  inverted_wing_back: { ip: IP_ALL_AUTO, defaultIp: "support" },
  inside_full_back: { ip: IP_ONLY_DEFEND, defaultIp: "defend" },
  advanced_wing_back: { ip: IP_SUP_ATK, defaultIp: "attack" },
  complete_wing_back: { ip: IP_SUP_ATK, defaultIp: "attack" },
  playmaking_wing_back: { ip: IP_SUP_ATK, defaultIp: "support" },
  fluidificante: { ip: IP_SUP_ATK, defaultIp: "attack" },

  // Defensive midfield
  defensive_midfielder: { ip: IP_DEF_SUP, defaultIp: "defend" },
  deep_playmaker: { ip: IP_DEF_SUP, defaultIp: "defend" },
  deep_lying_playmaker: { ip: IP_DEF_SUP, defaultIp: "defend" },
  ball_winner: { ip: IP_DEF_SUP, defaultIp: "defend" },
  ball_winning_midfielder: { ip: IP_DEF_SUP, defaultIp: "defend" },
  dropping_pivot: { ip: IP_ONLY_DEFEND, defaultIp: "defend" },
  half_back: { ip: IP_ONLY_DEFEND, defaultIp: "defend" },
  regista: { ip: IP_SUP_ONLY, defaultIp: "support" },
  segundo_volante: { ip: IP_SUP_ATK, defaultIp: "support" },

  // Central midfield
  central_midfielder: { ip: IP_ALL_AUTO, defaultIp: "support" },
  box_to_box: { ip: IP_SUP_ONLY, defaultIp: "support" },
  playmaker: { ip: IP_SUP_ATK, defaultIp: "support" },
  midfield_playmaker: { ip: IP_SUP_ATK, defaultIp: "support" },
  carrier: { ip: IP_SUP_ATK, defaultIp: "support" },
  channel_runner: { ip: IP_SUP_ATK, defaultIp: "support" },
  mezzala: { ip: IP_SUP_ATK, defaultIp: "support" },
  carrilero: { ip: IP_SUP_ONLY, defaultIp: "support" },
  box_midfielder: { ip: IP_SUP_ATK, defaultIp: "attack" },

  // Attacking midfield
  attacking_midfielder: { ip: IP_SUP_ATK, defaultIp: "support" },
  creator: { ip: IP_SUP_ATK, defaultIp: "support" },
  second_striker: { ip: IP_ATK_ONLY, defaultIp: "attack" },
  roamer: { ip: IP_ATK_ONLY, defaultIp: "attack" },
  enganche: { ip: IP_SUP_ONLY, defaultIp: "support" },
  trequartista: { ip: IP_ATK_ONLY, defaultIp: "attack" },

  // Wide attackers
  winger: { ip: IP_SUP_ATK, defaultIp: "support" },
  inverted_winger: { ip: IP_SUP_ATK, defaultIp: "support" },
  inside_forward: { ip: IP_SUP_ATK, defaultIp: "attack" },
  wide_forward: { ip: IP_SUP_ATK, defaultIp: "attack" },
  wide_playmaker: { ip: IP_SUP_ATK, defaultIp: "support" },
  drifting_winger: { ip: IP_SUP_ATK, defaultIp: "support" },
  wide_target_forward: { ip: IP_SUP_ATK, defaultIp: "support" },
  raumdeuter: { ip: IP_ATK_ONLY, defaultIp: "attack" },

  // Forwards
  striker: { ip: IP_SUP_ATK, defaultIp: "attack" },
  advanced_forward: { ip: IP_ATK_ONLY, defaultIp: "attack" },
  poacher: { ip: IP_ATK_ONLY, defaultIp: "attack" },
  ponta_de_lanca: { ip: IP_ATK_ONLY, defaultIp: "attack" },
  deep_lying_forward: { ip: IP_SUP_ATK, defaultIp: "support" },
  target_forward: { ip: IP_SUP_ATK, defaultIp: "support" },
  false_nine: { ip: IP_SUP_ONLY, defaultIp: "support" },
  pressing_forward: { ip: IP_DEF_SUP_ATK, defaultIp: "support" },
  channel_forward: { ip: IP_SUP_ATK, defaultIp: "attack" },
  all_round_forward: { ip: IP_SUP_ATK, defaultIp: "support" },
  complete_forward: { ip: IP_SUP_ATK, defaultIp: "attack" },
};

const OOP_ONLY_NO_DUTY_ROLES = new Set([
  "stopper",
  "covering_defender",
  "holding_full_back",
  "pressing_full_back",
  "anchor",
  "pressing_midfielder",
  "dropping_midfielder",
  "holding_midfielder",
  "tracking_attacking_midfielder",
  "central_outlet",
  "wide_worker",
  "wide_outlet",
  "tracking_forward",
  "line_holding_keeper",
]);

function normRole(roleId: string | null | undefined): string {
  return (roleId ?? "").trim().toLowerCase();
}

export function resolveAutomaticIpDuty(mentality: number | undefined): Exclude<IpDuty, "automatic"> {
  const m = mentality ?? 50;
  if (m < 40) return "defend";
  if (m > 60) return "attack";
  return "support";
}

export function getAllowedIpDuties(role: RoleEntry | TacticalRole | null | undefined): IpDuty[] {
  if (!role) return [];
  if (typeof role !== "string") {
    if (role.phase === "out_of_possession") return [];
    if (role.ip_duties && role.ip_duties.length > 0) return role.ip_duties;
    return getAllowedIpDuties(role.role);
  }
  const key = normRole(role);
  if (!key || OOP_ONLY_NO_DUTY_ROLES.has(key)) return [];
  const rule = ROLE_DUTY_RULES[key];
  if (rule) return [...rule.ip];
  return [...IP_SUP_ATK];
}

export function getDefaultIpDuty(role: RoleEntry | TacticalRole | null | undefined, pos?: Position): IpDuty {
  if (role && typeof role !== "string") {
    if (role.default_ip_duty) return role.default_ip_duty;
    const byId = ROLE_DUTY_RULES[normRole(role.role)];
    if (byId) return byId.defaultIp;
    if (role.ip_duties && role.ip_duties.length > 0) return role.ip_duties[0];
  } else if (typeof role === "string") {
    const byId = ROLE_DUTY_RULES[normRole(role)];
    if (byId) return byId.defaultIp;
  }
  if (pos === "GK" || pos === "CB" || pos === "DM") return "defend";
  if (pos === "ST") return "attack";
  return "support";
}

export function getAllowedOopDuties(role: RoleEntry | TacticalRole | null | undefined): OopDuty[] {
  if (!role) return [];
  if (typeof role !== "string") {
    if (role.phase === "in_possession") return [];
    if (role.oop_duties) return role.oop_duties;
    return getAllowedOopDuties(role.role);
  }
  const key = normRole(role);
  if (!key || OOP_ONLY_NO_DUTY_ROLES.has(key)) return [];
  const rule = ROLE_DUTY_RULES[key];
  return rule?.oop ? [...rule.oop] : [];
}

export function getDefaultOopDuty(role: RoleEntry | TacticalRole | null | undefined): OopDuty | null {
  if (!role) return null;
  if (typeof role !== "string") {
    if (role.phase === "in_possession") return null;
    if (role.default_oop_duty !== undefined) return role.default_oop_duty;
    return getDefaultOopDuty(role.role);
  }
  const rule = ROLE_DUTY_RULES[normRole(role)];
  return rule?.defaultOop ?? null;
}

export function getActiveIpDuty(
  plan: SlotPlan | undefined,
  role: RoleEntry | TacticalRole | null | undefined,
  pos?: Position,
): IpDuty {
  const allowed = getAllowedIpDuties(role);
  if (plan?.ip_duty && allowed.includes(plan.ip_duty)) {
    return plan.ip_duty;
  }
  const def = getDefaultIpDuty(role, pos);
  if (allowed.length > 0 && !allowed.includes(def)) {
    return allowed[0];
  }
  return def;
}

export function getActiveOopDuty(
  plan: SlotPlan | undefined,
  oopRole: RoleEntry | TacticalRole | null | undefined,
): OopDuty | null {
  const allowed = getAllowedOopDuties(oopRole);
  if (allowed.length === 0) return null;
  if (plan?.oop_duty && allowed.includes(plan.oop_duty)) {
    return plan.oop_duty;
  }
  return getDefaultOopDuty(oopRole) ?? allowed[0];
}

export function getDutyDisplay(duty: AnyDuty, mentality?: number): DutyDisplay {
  switch (duty) {
    case "defend":
      return { duty, code: "DE", short: "De", full: "Defend", tone: "de" };
    case "support":
      return { duty, code: "SU", short: "Su", full: "Support", tone: "su" };
    case "attack":
      return { duty, code: "AT", short: "At", full: "Attack", tone: "at" };
    case "automatic": {
      const resolved = resolveAutomaticIpDuty(mentality);
      const resLabel = resolved === "defend" ? "Defend" : resolved === "attack" ? "Attack" : "Support";
      return {
        duty,
        code: "AU",
        short: "Au",
        full: `Automatic (${resLabel})`,
        tone: "au",
        resolved,
      };
    }
    case "stopper":
      return { duty, code: "ST", short: "St", full: "Stopper", tone: "st" };
    case "cover":
      return { duty, code: "CO", short: "Co", full: "Cover", tone: "co" };
  }
}

export function dutyLabel(duty: AnyDuty): string {
  switch (duty) {
    case "defend":
      return "Defend";
    case "support":
      return "Support";
    case "attack":
      return "Attack";
    case "automatic":
      return "Automatic";
    case "stopper":
      return "Stopper";
    case "cover":
      return "Cover";
  }
}

/**
 * Built-in FM-style instruction tags implied by a specific (Role, Phase, Duty).
 * Displayed live in the Role Popover INSTRUCTIONS strip and merged into Player Instructions.
 */
export function getDutyInstructions(
  roleId: TacticalRole | null | undefined,
  phase: "ip" | "oop",
  duty: AnyDuty | null | undefined,
  mentality?: number,
): string[] {
  const key = normRole(roleId);
  if (!key) return [];

  if (phase === "oop") {
    if (key === "sweeper_keeper") {
      if (duty === "defend") return ["Hold Closer To Line", "Clear Danger Early", "Take Fewer Risks"];
      if (duty === "attack") return ["Rush Out Aggressively", "Sweep High Behind Line", "Launch Counter Passes"];
      return ["Sweep Behind Defence", "Start Quick Counters"];
    }
    if (duty === "stopper") return ["Step Out Early", "Close Down More", "Tackle Harder", "Mark Tighter"];
    if (duty === "cover") return ["Drop Deeper Behind Line", "Sweep Through Balls", "Ease Off Tackles"];
    if (duty === "defend") return ["Hold Defensive Line", "Stay Compact"];

    // Duty-free Out-of-Possession roles (Option A minimalist hybrid)
    if (key === "holding_full_back" || key === "inside_full_back") {
      return ["Tuck Narrower", "Protect Back Post", "Hold Defensive Line"];
    }
    if (key === "pressing_full_back") {
      return ["Jump Out To Press", "Close Down Wingers", "Tackle Harder"];
    }
    if (key.includes("full_back") || key.includes("wing_back")) {
      return ["Track Wide Runners", "Protect Flank Channel", "Hold Back-Line Shape"];
    }
    if (key === "anchor" || key === "dropping_pivot" || key === "half_back" || key === "holding_midfielder") {
      return ["Screen Zone 14", "Hold Position", "Protect Centre-Backs"];
    }
    if (key === "pressing_midfielder" || key === "ball_winning_midfielder" || key === "ball_winner") {
      return ["Trigger Press More Often", "Close Down Ball Carrier", "Tackle Harder"];
    }
    if (key === "wide_worker") {
      return ["Track Opposing Full-Back", "Drop Into Midfield Bank", "Protect Touchline"];
    }
    if (key === "wide_outlet" || key === "central_outlet") {
      return ["Stay Higher For Counter", "Stretch Transition Space", "Ease Defensive Tracking"];
    }
    if (key === "tracking_forward" || key === "tracking_attacking_midfielder") {
      return ["Screen Opposing Pivot", "Drop Into Midfield Block", "Cut Central Passing Lanes"];
    }
    if (key === "goalkeeper" || key === "no_nonsense_keeper" || key === "line_holding_keeper") {
      return ["Hold Goal Line", "Command Six-Yard Box"];
    }
    if (key.includes("midfield") || key === "box_to_box" || key === "mezzala" || key === "deep_lying_playmaker") {
      return ["Hold Midfield Compactness", "Shift With Ball", "Track Late Runners"];
    }
    return ["Hold Defensive Shape", "Press On Trigger"];
  }

  if (!duty) return [];

  const effective = duty === "automatic" ? resolveAutomaticIpDuty(mentality) : duty;

  // Goalkeepers
  if (key.includes("keeper")) {
    if (key === "playmaking_keeper" && effective === "support") {
      return ["Play Short From Back", "Step Out To Build", "Take More Risks"];
    }
    if (key === "sweeper_keeper") {
      if (effective === "attack") return ["Distribute Quickly", "Take More Risks", "Start High Counters"];
      if (effective === "support") return ["Offer Passing Option", "Launch Counters"];
      return ["Take Fewer Risks", "Protect Penalty Area"];
    }
    return ["Take Fewer Risks", "Keep Distribution Simple"];
  }

  // Centre-backs
  if (key === "centre_back" || key === "central_defender" || key === "no_nonsense_defender") {
    return key === "no_nonsense_defender"
      ? ["Hold Position", "Take Fewer Risks", "Dribble Less"]
      : ["Hold Position", "Protect Rest Defence"];
  }
  if (key === "ball_playing_defender") {
    return effective === "support"
      ? ["Step Into Midfield", "Take More Risks", "Play Line-Breaking Passes"]
      : ["Hold Position", "Take More Risks"];
  }
  if (key === "libero") {
    return effective === "support"
      ? ["Step Into Midfield", "Dribble More", "Take More Risks"]
      : ["Step Into Pivot", "Recycle Possession"];
  }
  if (key === "wide_centre_back" || key === "overlapping_centre_back") {
    if (effective === "attack") return ["Get Further Forward", "Overlap Wide", "Cross From Byline", "Dribble More"];
    if (effective === "support") return ["Stay Wider", "Carry Into Half-Space", "Support Flank"];
    return ["Stay Wider", "Hold Position", "Protect Wide Channel"];
  }

  // Full-backs / Wing-backs
  if (
    key.includes("full_back") ||
    key.includes("wing_back") ||
    key === "fluidificante"
  ) {
    if (key === "inverted_full_back" || key === "inverted_wing_back") {
      if (effective === "attack") return ["Sit Narrower", "Get Further Forward", "Take More Risks", "Arrive At Box Edge"];
      if (effective === "defend") return ["Sit Narrower", "Hold Position", "Protect Central Pivot"];
      return ["Sit Narrower", "Form Midfield Pivot", "Recycle Possession"];
    }
    if (key === "inside_full_back") {
      return ["Sit Narrower", "Hold Position", "Form Back Three"];
    }
    if (effective === "attack") return ["Get Further Forward", "Stay Wider", "Cross From Byline", "Dribble More"];
    if (effective === "defend") return ["Hold Position", "Cross From Deep", "Take Fewer Risks"];
    return ["Support Wide Progression", "Overlap When Safe", "Cross More Often"];
  }

  // Defensive midfield
  if (
    key === "defensive_midfielder" ||
    key === "deep_playmaker" ||
    key === "deep_lying_playmaker" ||
    key === "ball_winner" ||
    key === "ball_winning_midfielder" ||
    key === "dropping_pivot" ||
    key === "half_back" ||
    key === "regista" ||
    key === "segundo_volante"
  ) {
    if (key === "segundo_volante") {
      return effective === "attack"
        ? ["Get Further Forward", "Crash Penalty Box", "Shoot More Often", "Move Into Channels"]
        : ["Late Runs To Box Edge", "Support Midfield", "Shoot From Distance"];
    }
    if (key === "deep_playmaker" || key === "deep_lying_playmaker") {
      return effective === "support"
        ? ["Take More Risks", "Dictate From Midfield", "More Through Balls"]
        : ["Hold Position", "Take More Risks", "Protect Rest Defence"];
    }
    if (key === "dropping_pivot" || key === "half_back") {
      return ["Drop Between Centre-Backs", "Hold Position", "Take Fewer Risks"];
    }
    if (key === "regista") {
      return ["Roam From Position", "Take More Risks", "More Through Balls"];
    }
    if (effective === "support") return ["Step Up To Support", "Recycle Possession"];
    return ["Hold Position", "Screen Defence", "Take Fewer Risks"];
  }

  // Central & Attacking midfield
  if (
    key === "central_midfielder" ||
    key === "box_to_box" ||
    key === "playmaker" ||
    key === "midfield_playmaker" ||
    key === "carrier" ||
    key === "channel_runner" ||
    key === "mezzala" ||
    key === "carrilero" ||
    key === "box_midfielder" ||
    key === "attacking_midfielder" ||
    key === "creator" ||
    key === "second_striker" ||
    key === "roamer" ||
    key === "enganche" ||
    key === "trequartista"
  ) {
    if (key === "mezzala" || key === "channel_runner") {
      return effective === "attack"
        ? ["Move Into Channels", "Get Further Forward", "Roam From Position", "Dribble More"]
        : ["Move Into Channels", "Stay Wider", "Link Half-Space"];
    }
    if (key === "playmaker" || key === "midfield_playmaker" || key === "creator") {
      return effective === "attack"
        ? ["Take More Risks", "Dribble More", "Get Further Forward", "More Through Balls"]
        : ["Take More Risks", "Find Pockets Between Lines", "Dictate Tempo"];
    }
    if (effective === "attack") return ["Get Further Forward", "Arrive Late In Box", "Take More Risks"];
    if (effective === "defend") return ["Hold Position", "Protect Central Lanes", "Take Fewer Risks"];
    return ["Link Defence & Attack", "Support Ball Carrier"];
  }

  // Wide attackers
  if (
    key.includes("winger") ||
    key === "inside_forward" ||
    key === "wide_forward" ||
    key === "wide_playmaker" ||
    key === "wide_target_forward" ||
    key === "raumdeuter"
  ) {
    if (key === "inside_forward" || key === "wide_forward") {
      return effective === "attack"
        ? ["Cut Inside With Ball", "Get Further Forward", "Attack Far Post", "Shoot More Often"]
        : ["Cut Inside With Ball", "Link Between Lines", "More Through Balls"];
    }
    if (key === "inverted_winger" || key === "drifting_winger") {
      return effective === "attack"
        ? ["Cut Inside With Ball", "Get Further Forward", "Dribble More", "Shoot More Often"]
        : ["Cut Inside With Ball", "Take More Risks", "Create For Overlap"];
    }
    if (key === "wide_playmaker") {
      return effective === "attack"
        ? ["Sit Narrower", "Take More Risks", "Dribble More", "Get Further Forward"]
        : ["Sit Narrower", "Take More Risks", "Hold Up & Dictate"];
    }
    if (key === "raumdeuter") {
      return ["Roam From Position", "Move Into Channels", "Attack Far Post", "Shoot More Often"];
    }
    return effective === "attack"
      ? ["Stay Wider", "Get Further Forward", "Dribble More", "Cross From Byline"]
      : ["Stay Wider", "Cross More Often", "Support Full-Back"];
  }

  // Strikers / Forwards
  if (key === "pressing_forward") {
    if (effective === "defend") return ["Drop To Screen Pivot", "Hold Up Ball", "Link Midfield"];
    if (effective === "attack") return ["Run In Behind", "Move Into Channels", "Shoot More Often"];
    return ["Drop Short To Link", "Move Into Channels", "Press From Front"];
  }
  if (key === "target_forward" || key === "deep_lying_forward") {
    return effective === "attack"
      ? ["Hold Up Ball", "Attack Box Crosses", "Shoot More Often"]
      : ["Hold Up Ball", "Drop Deeper To Link", "Bring Runners Into Play"];
  }
  if (key === "false_nine") {
    return ["Drop Deeper", "Dribble More", "Take More Risks", "Move Into Channels"];
  }
  if (effective === "attack") {
    return ["Run In Behind", "Move Into Channels", "Shoot More Often"];
  }
  return ["Link Up Play", "Drop Into Space", "Take More Risks"];
}

/**
 * FM24-style duty-specific description blurb rendered under the base role description.
 */
export function getDutyDescription(
  roleId: TacticalRole | null | undefined,
  phase: "ip" | "oop",
  duty: AnyDuty | null | undefined,
  mentality?: number,
): string {
  const key = normRole(roleId);
  if (!key || !duty) return "";

  if (phase === "oop") {
    if (key === "sweeper_keeper") {
      if (duty === "defend") {
        return "With a Defend duty, the Sweeper Keeper stays more cautious, protecting the six-yard box while still clearing obvious balls over the top.";
      }
      if (duty === "attack") {
        return "With an Attack duty, the Sweeper Keeper operates aggressively off the line, sweeping high behind a pushed-up defence and sparking immediate counters.";
      }
      return "With a Support duty, the Sweeper Keeper balances guarding the goal with stepping out to sweep loose passes behind the back line.";
    }
    if (duty === "stopper") {
      return "With a Stopper duty, this centre-back steps ahead of the defensive line to meet dropping forwards early and break up attacks before they turn.";
    }
    if (duty === "cover") {
      return "With a Cover duty, this centre-back drops slightly deeper behind the line to sweep up through balls and cover space behind a partner.";
    }
    if (duty === "defend") {
      return "With a Defend duty, this centre-back holds position squarely in the defensive line, staying compact and protecting the central channel.";
    }
    return "";
  }

  if (duty === "automatic") {
    const resolved = resolveAutomaticIpDuty(mentality);
    const resWord = resolved === "defend" ? "Defend" : resolved === "attack" ? "Attack" : "Support";
    return `With an Automatic duty, this player's in-possession posture adapts to your Team Mentality (currently operating on ${resWord}).`;
  }

  if (key.includes("full_back") || key.includes("wing_back") || key === "fluidificante") {
    if (duty === "defend") {
      return "With a Defend duty, this wide defender prioritises rest-defence security, holding deeper in build-up and crossing early only when safe.";
    }
    if (duty === "attack") {
      return "With an Attack duty, this wide defender bombs aggressively past the winger into the final third to stretch play and deliver from the byline.";
    }
    return "With a Support duty, this wide defender joins midfield build-up and overlaps selectively without vacating the flank prematurely.";
  }

  if (key.includes("centre_back") || key.includes("defender") || key === "libero") {
    if (duty === "attack") {
      return "With an Attack duty, this centre-back surges high down the outside channel to overlap and deliver crosses into the area.";
    }
    if (duty === "support") {
      return "With a Support duty, this centre-back steps forward with the ball to create an extra passing angle in midfield while keeping cover behind.";
    }
    return "With a Defend duty, this centre-back stays anchored in rest defence, recycling possession calmly and shutting down counter-attacking lanes.";
  }

  if (key === "pressing_forward") {
    if (duty === "defend") {
      return "With a Defend duty, the Pressing Forward drops deeper in possession to link play and shield transitions rather than pinning the last defender.";
    }
    if (duty === "attack") {
      return "With an Attack duty, the Pressing Forward stretches the back line, attacks spaces in behind, and looks to finish chances directly.";
    }
    return "With a Support duty, the Pressing Forward works the channels, links with midfield runners, and attacks the box once possession advances.";
  }

  if (duty === "defend") {
    return "With a Defend duty, this player holds position deeper in possession to protect against counter-attacks and keep circulation clean and low-risk.";
  }
  if (duty === "attack") {
    return "With an Attack duty, this player pushes aggressively into the final third, making sharper runs into scoring zones and taking more attacking risks.";
  }
  return "With a Support duty, this player links midfield and attack, offering reliable passing angles between the lines before arriving late.";
}

/**
 * Adjusts mini-pitch movement arrows dynamically based on the previewed or active duty.
 */
export function getDutyArrows(
  roleEntry: RoleEntry | undefined,
  phase: "ip" | "oop",
  duty: AnyDuty | null | undefined,
  mentality?: number,
): [number, number, "ball" | "def"][] {
  if (!roleEntry) return [];
  const base = roleEntry.arrows ?? [];

  if (phase === "oop") {
    if (duty === "stopper") return [[0.14, 0, "def"]];
    if (duty === "cover") return [[-0.12, 0, "def"]];
    if (roleEntry.role === "sweeper_keeper") {
      if (duty === "defend") return [[0.04, 0, "def"]];
      if (duty === "attack") return [[0.18, 0, "def"], [0.1, 0, "ball"]];
      return [[0.1, 0, "def"]];
    }
    if (duty === "defend") return [[-0.03, 0, "def"]];
    return base;
  }

  const effective = duty === "automatic" ? resolveAutomaticIpDuty(mentality) : duty;
  const ballArrows = base.filter((a) => a[2] === "ball");
  const scale = effective === "attack" ? 1.38 : effective === "defend" ? 0.45 : 1.0;

  if (ballArrows.length > 0) {
    return ballArrows.map(([fwd, out, kind]) => [
      Number((fwd * scale + (effective === "attack" ? 0.05 : effective === "defend" ? -0.04 : 0)).toFixed(3)),
      Number((out * (effective === "attack" ? 1.15 : 1.0)).toFixed(3)),
      kind,
    ]);
  }

  if (effective === "attack") return [[0.18, 0, "ball"]];
  if (effective === "support") return [[0.09, 0, "ball"]];
  if (effective === "defend") return [[-0.04, 0, "ball"]];
  return base;
}

/** Subtle deterministic role+duty suitability estimate for inline duty stars. */
export function estimateDutyFit(
  baseRating: number | undefined,
  role: RoleEntry | TacticalRole | null | undefined,
  phase: "ip" | "oop",
  duty: AnyDuty,
): number | undefined {
  if (baseRating === undefined) return undefined;
  const def = phase === "ip" ? getDefaultIpDuty(role) : getDefaultOopDuty(role);
  if (duty === def || duty === "automatic") return baseRating;
  const delta = duty === "attack" || duty === "stopper" ? -2 : duty === "cover" ? -1 : -1;
  return Math.max(30, Math.min(99, baseRating + delta));
}

/**
 * Summarises the 10 outfielders' effective in-possession duty balance for the
 * pitch footer (Rest-Defence / Attack Balance readout).
 */
export function computeDutyBalance(
  plans: (SlotPlan | undefined)[],
  slots: Slot[],
  catalogue: Catalogue,
  mentality?: number,
): DutyBalanceSummary {
  let defend = 0;
  let support = 0;
  let attack = 0;
  let automatic = 0;

  slots.forEach((slot, idx) => {
    if (slot.position === "GK") return;
    const plan = plans[idx];
    const roleEntry = plan?.role ? catalogue.roles.find((r) => r.role === plan.role) : undefined;
    const raw = getActiveIpDuty(plan, roleEntry ?? plan?.role, slot.position);
    if (raw === "automatic") automatic += 1;
    const eff = raw === "automatic" ? resolveAutomaticIpDuty(mentality) : raw;
    if (eff === "defend") defend += 1;
    else if (eff === "attack") attack += 1;
    else support += 1;
  });

  if (defend <= 1 && attack >= 5) {
    return { defend, support, attack, automatic, label: "Exposed Rest-Defence", tone: "warn" };
  }
  if (attack >= 6) {
    return { defend, support, attack, automatic, label: "All-Out Attack", tone: "warn" };
  }
  if (defend >= 5) {
    return { defend, support, attack, automatic, label: "Conservative", tone: "mid" };
  }
  if (attack >= 4 && defend >= 2) {
    return { defend, support, attack, automatic, label: "Front-Foot", tone: "good" };
  }
  return { defend, support, attack, automatic, label: "Balanced", tone: "good" };
}
