import type { Instructions, PlayerInstructions, RoleEntry, SlotPlan, TacticView } from "../../../types";
import { getActiveIpDuty, getActiveOopDuty, getDutyInstructions } from "./roleDuties";

export interface TeamWarning {
  id: string;
  phase: "in" | "transition" | "out";
  text: string;
}

export interface ActiveInstructionItem {
  id: string;
  label: string;
  kind: "selected" | "role";
  /** Patch that clears this custom instruction back to role default. */
  resetPatch?: Partial<PlayerInstructions>;
}

/**
 * Resolve hard-conflicting team instructions with auto-replace semantics:
 * whichever setting changed between `prev` and `candidate` wins, and any
 * directly contradictory directive is automatically reset to neutral.
 */
export function applyTeamInstructionChange(
  prev: Instructions,
  candidate: Instructions,
): { next: Instructions; cleared: string[] } {
  const next: Instructions = {
    ...candidate,
    advanced: { ...candidate.advanced },
  };
  const cleared: string[] = [];

  // 1. Work Ball Into Box <-> Shoot on Sight
  if (next.patience === "work_into_box" && prev.patience !== "work_into_box") {
    if (next.shots === "more") {
      next.shots = "standard";
      cleared.push("Shoot on Sight");
    }
  } else if (next.shots === "more" && prev.shots !== "more") {
    if (next.patience === "work_into_box") {
      next.patience = "standard";
      cleared.push("Work Ball Into Box");
    }
  }

  // 2. Hit Early Crosses <-> Look for Cutbacks
  if (next.patience === "early_crosses" && prev.patience !== "early_crosses") {
    if (next.advanced.cutbacks) {
      next.advanced.cutbacks = false;
      cleared.push("Look for Cutbacks");
    }
  } else if (next.advanced.cutbacks && !prev.advanced.cutbacks) {
    if (next.patience === "early_crosses") {
      next.patience = "standard";
      cleared.push("Hit Early Crosses");
    }
  }

  // 3. Play Through Press <-> Clear It (Own Box)
  if (next.build_up === "play_through" && prev.build_up !== "play_through") {
    if (next.advanced.own_box === "clear") {
      next.advanced.own_box = "balanced";
      cleared.push("Clear It");
    }
  } else if (next.advanced.own_box === "clear" && prev.advanced.own_box !== "clear") {
    if (next.build_up === "play_through") {
      next.build_up = "balanced";
      cleared.push("Play Through Press");
    }
    if (next.advanced.keeper_in_build_up) {
      next.advanced.keeper_in_build_up = false;
      cleared.push("Keeper Joins Build-Up");
    }
  }

  // 4. Keeper Joins Build-Up <-> Clear It / Take Long Kicks
  if (next.advanced.keeper_in_build_up && !prev.advanced.keeper_in_build_up) {
    if (next.advanced.own_box === "clear") {
      next.advanced.own_box = "balanced";
      cleared.push("Clear It");
    }
    if (next.distribution === "long") {
      next.distribution = "mixed";
      cleared.push("Long Goal Kicks");
    }
  } else if (next.distribution === "long" && prev.distribution !== "long") {
    if (next.advanced.keeper_in_build_up) {
      next.advanced.keeper_in_build_up = false;
      cleared.push("Keeper Joins Build-Up");
    }
  }

  // 5. Regroup (on loss) <-> Counter-Press Duration
  if (next.on_loss === "regroup" && prev.on_loss !== "regroup") {
    if (next.advanced.counter_press_secs > 0) {
      next.advanced.counter_press_secs = 0;
      cleared.push("Counter-Press Duration");
    }
  } else if (next.advanced.counter_press_secs > 0 && prev.advanced.counter_press_secs === 0) {
    if (next.on_loss === "regroup") {
      next.on_loss = "counter_press";
      cleared.push("Regroup");
    }
  }

  // 6. Waste Time <-> Distribute Quickly
  if (next.time_wasting && !prev.time_wasting) {
    if (next.gk_speed === "quickly") {
      next.gk_speed = "balanced";
      cleared.push("Distribute Quickly");
    }
  } else if (next.gk_speed === "quickly" && prev.gk_speed !== "quickly") {
    if (next.time_wasting) {
      next.time_wasting = false;
      cleared.push("Waste Time");
    }
  }

  // 7. Low Block <-> Prevent Short GK Distribution
  if (next.engagement < 42 && prev.engagement >= 42) {
    if (next.prevent_short_gk) {
      next.prevent_short_gk = false;
      cleared.push("Prevent Short GK Distribution");
    }
  } else if (next.prevent_short_gk && !prev.prevent_short_gk) {
    if (next.engagement < 42) {
      next.engagement = 50;
      cleared.push("Low Block");
    }
  }

  // 8. Much Deeper Line <-> Step Up More
  if (next.line_height < 20 && prev.line_height >= 20) {
    if (next.line_behaviour === "step_up") {
      next.line_behaviour = "balanced";
      cleared.push("Step Up More");
    }
  } else if (next.line_behaviour === "step_up" && prev.line_behaviour !== "step_up") {
    if (next.line_height < 20) {
      next.line_height = 35;
      cleared.push("Much Deeper Line");
    }
  }

  return { next, cleared };
}

/**
 * Returns the conflicting active instruction label that clicking this team
 * option would automatically replace (or `null` if there is no conflict).
 */
export function teamOptionConflict(current: Instructions, key: string, value: unknown): string | null {
  switch (key) {
    case "work_into_box":
    case "patience": {
      if (value === "work_into_box" || (key === "work_into_box" && value === true)) {
        const items: string[] = [];
        if (current.shots === "more") items.push("Shoot on Sight");
        if (current.patience === "early_crosses") items.push("Hit Early Crosses");
        return items.length ? `Replaces ${items.join(" & ")}` : null;
      }
      if (value === "early_crosses") {
        const items: string[] = [];
        if (current.patience === "work_into_box") items.push("Work Ball Into Box");
        if (current.advanced.cutbacks) items.push("Look for Cutbacks");
        return items.length ? `Replaces ${items.join(" & ")}` : null;
      }
      return null;
    }
    case "early_crosses": {
      if (value === true) {
        const items: string[] = [];
        if (current.patience === "work_into_box") items.push("Work Ball Into Box");
        if (current.advanced.cutbacks) items.push("Look for Cutbacks");
        return items.length ? `Replaces ${items.join(" & ")}` : null;
      }
      return null;
    }
    case "shots":
      if (value === "more" && current.patience === "work_into_box") return "Replaces Work Ball Into Box";
      return null;
    case "cutbacks":
      if (value === true && current.patience === "early_crosses") return "Replaces Hit Early Crosses";
      return null;
    case "build_up":
      if (value === "play_through" && current.advanced.own_box === "clear") return "Replaces Clear It";
      return null;
    case "own_box":
      if (value === "clear") {
        const items: string[] = [];
        if (current.build_up === "play_through") items.push("Play Through Press");
        if (current.advanced.keeper_in_build_up) items.push("Keeper Joins Build-Up");
        return items.length ? `Replaces ${items.join(" & ")}` : null;
      }
      return null;
    case "keeper_in_build_up":
      if (value === true) {
        const items: string[] = [];
        if (current.advanced.own_box === "clear") items.push("Clear It");
        if (current.distribution === "long") items.push("Long Goal Kicks");
        return items.length ? `Replaces ${items.join(" & ")}` : null;
      }
      return null;
    case "distribution":
      if (value === "long" && current.advanced.keeper_in_build_up) return "Replaces Keeper Joins Build-Up";
      return null;
    case "on_loss":
      if (value === "regroup" && current.advanced.counter_press_secs > 0) return "Clears Counter-Press Duration";
      return null;
    case "counter_press_secs":
      if (typeof value === "number" && value > 0 && current.on_loss === "regroup") return "Replaces Regroup";
      return null;
    case "time_wasting":
      if (value === true && current.gk_speed === "quickly") return "Replaces Distribute Quickly";
      return null;
    case "gk_speed":
      if (value === "quickly" && current.time_wasting) return "Replaces Waste Time";
      return null;
    case "prevent_short_gk":
      if (value === true && current.engagement < 42) return "Raises Low Block to Mid Block";
      return null;
    case "engagement":
      if (typeof value === "number" && value < 42 && current.prevent_short_gk) return "Clears Prevent Short GK Dist.";
      return null;
    case "line_behaviour":
      if (value === "step_up" && current.line_height < 20) return "Raises Much Deeper Line";
      return null;
    case "line_height":
      if (typeof value === "number" && value < 20 && current.line_behaviour === "step_up") return "Clears Step Up More";
      return null;
    default:
      return null;
  }
}

/** Soft tactical warnings (amber caution badges — valid setups, not blocked). */
export function getTeamWarnings(i: Instructions, view?: TacticView): TeamWarning[] {
  const out: TeamWarning[] = [];
  if (i.width < 25 && i.focus === "flanks") {
    out.push({ id: "narrow-flanks", phase: "in", text: "Very narrow attacking width while focusing play down both flanks." });
  }
  if (i.directness < 25 && i.tempo > 75) {
    out.push({ id: "short-fast", phase: "in", text: "Much shorter passing at very high tempo demands elite first touch and composure." });
  }
  if (i.on_loss === "counter_press" && (i.pressing < 30 || i.engagement < 25)) {
    out.push({ id: "cp-passive", phase: "transition", text: "Counter-pressing paired with a very passive/deep block creates mixed defensive cues." });
  }
  if (i.advanced.marking === "zonal" && i.tight_marking) {
    out.push({ id: "zonal-tight", phase: "out", text: "Zonal marking with Mark Tightly pulls defenders out of their zones." });
  }
  if (view) {
    const hasTargetForward = view.tactic.plans.some((p) => p.role === "target_forward" || p.role === "wide_target_forward");
    if (hasTargetForward && i.cross_style === "low") {
      out.push({ id: "low-tf", phase: "in", text: "Low crosses under-use your Target Forward's aerial strength." });
    }
  }
  return out;
}

/** Default neutral PlayerInstructions object (used by Clear / initialization). */
export function defaultPlayerInstructions(): PlayerInstructions {
  return {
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
    run: null,
    effort: 0,
  };
}

/**
 * Apply a player instruction patch with auto-replace conflict resolution.
 */
export function applyPlayerInstructionChange(
  current: PlayerInstructions,
  patch: Partial<PlayerInstructions>,
): { next: PlayerInstructions; cleared: string[] } {
  const next: PlayerInstructions = { ...current, ...patch };
  const cleared: string[] = [];

  if (patch.hold_position === true && current.roam) {
    next.roam = false;
    cleared.push("Roam From Position");
  }
  if (patch.roam === true && current.hold_position) {
    next.hold_position = false;
    cleared.push("Hold Position");
  }
  if (patch.stay_back === true) {
    if (next.forward_runs > 0) {
      next.forward_runs = 0;
      cleared.push("Get Further Forward");
    }
    if (next.stay_forward) {
      next.stay_forward = false;
      cleared.push("Stay Forward");
    }
    if (next.attack_space === "box") {
      next.attack_space = "auto";
      cleared.push("Attack Space: Box");
    }
  }
  if ((patch.forward_runs !== undefined && patch.forward_runs > 0) || patch.attack_space === "box") {
    if (current.stay_back) {
      next.stay_back = false;
      cleared.push("Stay Back");
    }
  }
  if (patch.stay_forward === true) {
    if (current.stay_back) {
      next.stay_back = false;
      cleared.push("Stay Back");
    }
    if (current.drop_deeper) {
      next.drop_deeper = false;
      cleared.push("Drop Deeper");
    }
    if (current.cover_full_back) {
      next.cover_full_back = false;
      cleared.push("Cover Full-Back");
    }
    if (current.shadow_playmaker) {
      next.shadow_playmaker = false;
      cleared.push("Shadow Playmaker");
    }
  }
  if (patch.drop_deeper === true || patch.cover_full_back === true || patch.shadow_playmaker === true) {
    if (current.stay_forward) {
      next.stay_forward = false;
      cleared.push("Stay Forward");
    }
  }
  if (patch.cross_from === "deep" && current.cutbacks) {
    next.cutbacks = false;
    cleared.push("Look for Cutbacks");
  }
  if (patch.cutbacks === true && current.cross_from === "deep") {
    next.cross_from = "standard";
    cleared.push("Hit Early Crosses");
  }

  return { next, cleared };
}

/**
 * Returns the conflicting instruction label that clicking this player option
 * would automatically replace (or `null` if no conflict).
 */
export function playerOptionConflict(current: PlayerInstructions, key: string, value: unknown): string | null {
  switch (key) {
    case "hold_position":
      return value === true && current.roam ? "Replaces Roam From Position" : null;
    case "roam":
      return value === true && current.hold_position ? "Replaces Hold Position" : null;
    case "stay_back": {
      if (value !== true) return null;
      const items: string[] = [];
      if (current.forward_runs > 0) items.push("Get Further Forward");
      if (current.stay_forward) items.push("Stay Forward");
      if (current.attack_space === "box") items.push("Attack Space: Box");
      return items.length ? `Replaces ${items.join(" & ")}` : null;
    }
    case "forward_runs":
      if (value === 1 && current.stay_back) return "Replaces Stay Back";
      if (value === 1 && current.forward_runs === -1) return "Replaces Fewer Forward Runs";
      if (value === -1 && current.forward_runs === 1) return "Replaces Get Further Forward";
      return null;
    case "attack_space":
      return value === "box" && current.stay_back ? "Replaces Stay Back" : null;
    case "stay_forward": {
      if (value !== true) return null;
      const items: string[] = [];
      if (current.stay_back) items.push("Stay Back");
      if (current.drop_deeper) items.push("Drop Deeper");
      if (current.cover_full_back) items.push("Cover Full-Back");
      if (current.shadow_playmaker) items.push("Shadow Playmaker");
      return items.length ? `Replaces ${items.join(" & ")}` : null;
    }
    case "drop_deeper":
    case "cover_full_back":
    case "shadow_playmaker":
      return value === true && current.stay_forward ? "Replaces Stay Forward" : null;
    case "cross_from":
      if (value === "deep" && current.cutbacks) return "Replaces Look for Cutbacks";
      if (value === "deep" && current.cross_from === "byline") return "Replaces Cross From Byline";
      if (value === "byline" && current.cross_from === "deep") return "Replaces Hit Early Crosses";
      return null;
    case "cutbacks":
      return value === true && current.cross_from === "deep" ? "Replaces Hit Early Crosses" : null;
    case "shooting":
      if (value === 1 && current.shooting === -1) return "Replaces Shoot Less Often";
      if (value === -1 && current.shooting === 1) return "Replaces Shoot More Often";
      return null;
    case "dribbling":
      if (value === 1 && current.dribbling === -1) return "Replaces Dribble Less";
      if (value === -1 && current.dribbling === 1) return "Replaces Dribble More";
      return null;
    case "passing":
      if (value === 1 && current.passing === -1) return "Replaces Take Fewer Risks";
      if (value === -1 && current.passing === 1) return "Replaces Take More Risks";
      return null;
    case "crossing":
      if (value === 1 && current.crossing === -1) return "Replaces Cross Less Often";
      if (value === -1 && current.crossing === 1) return "Replaces Cross More Often";
      return null;
    case "tackling":
      if (value === 1 && current.tackling === -1) return "Replaces Ease Off Tackles";
      if (value === -1 && current.tackling === 1) return "Replaces Tackle Harder";
      return null;
    case "width":
      if (value === 1 && current.width === -1) return "Replaces Sit Narrower";
      if (value === -1 && current.width === 1) return "Replaces Stay Wider";
      return null;
    case "dribble_direction":
      if (value === "cut_inside" && current.dribble_direction === "run_wide") return "Replaces Run Wide";
      if (value === "run_wide" && current.dribble_direction === "cut_inside") return "Replaces Cut Inside";
      return null;
    case "through_balls":
      if (value === 1 && current.through_balls === -1) return "Replaces Fewer Through Balls";
      if (value === -1 && current.through_balls === 1) return "Replaces More Through Balls";
      return null;
    default:
      return null;
  }
}

/**
 * Build the structured list of active custom ("Selected") and built-in
 * ("Part of Role") instructions for the FM-style Roles & Fit view.
 */
export function getPlayerInstructionItems(
  plan: SlotPlan,
  ipRole?: RoleEntry,
  oopRole?: RoleEntry,
  opponentName?: (id: number) => string,
  mentality?: number,
): ActiveInstructionItem[] {
  const pi = plan.instructions;
  const defs: Record<string, string> = { ...(ipRole?.defaults ?? {}), ...(oopRole?.defaults ?? {}) };
  const selected: ActiveInstructionItem[] = [];
  const roleItems: ActiveInstructionItem[] = [];
  const seenKeys = new Set<string>();

  const addSelected = (id: string, label: string, resetPatch: Partial<PlayerInstructions>) => {
    seenKeys.add(id);
    selected.push({ id, label, kind: "selected", resetPatch });
  };

  if (pi.passing > 0) addSelected("passing", "Take More Risks", { passing: 0 });
  else if (pi.passing < 0) addSelected("passing", "Take Fewer Risks", { passing: 0 });

  if (pi.dribbling > 0) addSelected("dribbling", "Dribble More", { dribbling: 0 });
  else if (pi.dribbling < 0) addSelected("dribbling", "Dribble Less", { dribbling: 0 });

  if (pi.shooting > 0) addSelected("shooting", "Shoot More Often", { shooting: 0 });
  else if (pi.shooting < 0) addSelected("shooting", "Shoot Less Often", { shooting: 0 });

  if (pi.crossing > 0) addSelected("crossing", "Cross More Often", { crossing: 0 });
  else if (pi.crossing < 0) addSelected("crossing", "Cross Less Often", { crossing: 0 });

  if (pi.cross_from === "deep") addSelected("cross_from", "Hit Early Crosses", { cross_from: "standard" });
  else if (pi.cross_from === "byline") addSelected("cross_from", "Cross From Byline", { cross_from: "standard" });

  if (pi.cross_target !== "any") {
    const lbl: Record<string, string> = {
      near_post: "Cross Aim Near Post",
      centre: "Cross Aim Centre",
      far_post: "Cross Aim Far Post",
      target_forward: "Cross Aim Target Forward",
    };
    addSelected("cross_target", lbl[pi.cross_target] ?? pi.cross_target, { cross_target: "any" });
  }

  if (pi.dribble_direction === "cut_inside") addSelected("dribble_direction", "Cut Inside With Ball", { dribble_direction: "standard" });
  else if (pi.dribble_direction === "run_wide") addSelected("dribble_direction", "Run Wide With Ball", { dribble_direction: "standard" });

  if (pi.forward_runs > 0) addSelected("forward_runs", "Get Further Forward", { forward_runs: 0 });
  else if (pi.forward_runs < 0) addSelected("forward_runs", "Fewer Forward Runs", { forward_runs: 0 });

  if (pi.width > 0) addSelected("width", "Stay Wider", { width: 0 });
  else if (pi.width < 0) addSelected("width", "Sit Narrower", { width: 0 });

  if (pi.through_balls > 0) addSelected("through_balls", "More Through Balls", { through_balls: 0 });
  else if (pi.through_balls < 0) addSelected("through_balls", "Fewer Through Balls", { through_balls: 0 });

  if (pi.pressing > 0) addSelected("pressing", "Trigger Press More Often", { pressing: 0 });
  else if (pi.pressing < 0) addSelected("pressing", "Trigger Press Less Often", { pressing: 0 });

  if (pi.tackling > 0) addSelected("tackling", "Tackle Harder", { tackling: 0 });
  else if (pi.tackling < 0) addSelected("tackling", "Ease Off Tackles", { tackling: 0 });

  if (pi.mark_tightly) addSelected("mark_tightly", "Mark Tighter", { mark_tightly: false });
  if (pi.hold_position) addSelected("hold_position", "Hold Position", { hold_position: false });
  if (pi.roam) addSelected("roam", "Roam From Position", { roam: false });
  if (pi.channels) addSelected("channels", "Move Into Channels", { channels: false });
  if (pi.hold_up) addSelected("hold_up", "Hold Up Ball", { hold_up: false });
  if (pi.stay_back) addSelected("stay_back", "Stay Back At All Times", { stay_back: false });
  if (pi.stay_forward) addSelected("stay_forward", "Stay Forward", { stay_forward: false });
  if (pi.drop_deeper) addSelected("drop_deeper", "Drop Deeper", { drop_deeper: false });
  if (pi.third_man) addSelected("third_man", "Third-Man Runs", { third_man: false });
  if (pi.weak_side) addSelected("weak_side", "Wait On Far Side", { weak_side: false });
  if (pi.cutbacks) addSelected("cutbacks", "Look For Cutbacks", { cutbacks: false });
  if (pi.shadow_playmaker) addSelected("shadow_playmaker", "Shadow Playmaker", { shadow_playmaker: false });
  if (pi.cover_full_back) addSelected("cover_full_back", "Cover Full-Back", { cover_full_back: false });
  if (pi.attack_space !== "auto") {
    const lbl: Record<string, string> = { half_space: "Attack Half-Space", wide: "Attack Wide Space", box: "Attack The Box" };
    addSelected("attack_space", lbl[pi.attack_space] ?? pi.attack_space, { attack_space: "auto" });
  }
  if (pi.mark_player !== null) {
    addSelected("mark_player", `Mark ${opponentName ? opponentName(pi.mark_player) : "Specific Player"}`, { mark_player: null });
  }
  if (pi.mark_position !== null) {
    addSelected("mark_position", `Mark Specific Position (${pi.mark_position})`, { mark_position: null });
  }
  if (pi.press_player !== null) {
    addSelected("press_player", `Press ${opponentName ? opponentName(pi.press_player) : "Specific Player"}`, { press_player: null });
  }
  if (pi.protect !== null) {
    addSelected("protect", `Protect Slot #${pi.protect + 1}`, { protect: null });
  }
  if (pi.zone !== null) {
    addSelected("zone", "Stay In Assigned Zone", { zone: null });
  }
  if ((pi.effort ?? 0) > 0) addSelected("effort", "Push Hard (Energy)", { effort: 0 });
  else if ((pi.effort ?? 0) < 0) addSelected("effort", "Conserve Energy", { effort: 0 });

  // Built-in "Part of Role" defaults (only shown if not overridden by Selected)
  const addRole = (id: string, label: string) => {
    if (!seenKeys.has(id)) roleItems.push({ id: `role_${id}`, label, kind: "role" });
  };
  if (defs.channels === "true") addRole("channels", "Move Into Channels");
  if (defs.hold_up === "true") addRole("hold_up", "Hold Up Ball");
  if (defs.roam === "true" && !seenKeys.has("hold_position")) addRole("roam", "Roam From Position");
  if (defs.stay_back === "true") addRole("stay_back", "Hold Defensive Position");
  if (defs.mark_tightly === "true") addRole("mark_tightly", "Mark Tighter");
  if (defs.stay_forward === "true") addRole("stay_forward", "Stay Forward");
  if (defs.passing === "1") addRole("passing", "Take More Risks");
  else if (defs.passing === "-1") addRole("passing", "Take Fewer Risks");
  if (defs.dribbling === "1") addRole("dribbling", "Dribble More");
  else if (defs.dribbling === "-1") addRole("dribbling", "Dribble Less");
  if (defs.shooting === "1") addRole("shooting", "Shoot More Often");
  else if (defs.shooting === "-1") addRole("shooting", "Shoot Less Often");
  if (defs.crossing === "1") addRole("crossing", "Cross More Often");
  else if (defs.crossing === "-1") addRole("crossing", "Cross Less Often");
  if (defs.forward_runs === "1") addRole("forward_runs", "Get Further Forward");
  else if (defs.forward_runs === "-1") addRole("forward_runs", "Hold Position Deeper");
  if (defs.width === "1") addRole("width", "Stay Wider");
  else if (defs.width === "-1") addRole("width", "Sit Narrower");
  if (defs.dribble_direction === "cut_inside") addRole("dribble_direction", "Cut Inside With Ball");
  else if (defs.dribble_direction === "run_wide") addRole("dribble_direction", "Run Wide With Ball");
  if (defs.cross_from === "deep") addRole("cross_from", "Hit Early Crosses");
  else if (defs.cross_from === "byline") addRole("cross_from", "Cross From Byline");
  if (defs.pressing === "1") addRole("pressing", "Trigger Press More Often");
  else if (defs.pressing === "-1") addRole("pressing", "Trigger Press Less Often");
  if (defs.tackling === "1") addRole("tackling", "Tackle Harder");
  else if (defs.tackling === "-1") addRole("tackling", "Ease Off Tackles");

  // Append active IP duty & targeted OOP duty built-in instructions (Option A hybrid)
  const existingLabels = new Set(
    [...selected, ...roleItems].map((item) => item.label.trim().toLowerCase()),
  );
  const addDutyTag = (prefix: string, label: string, idx: number) => {
    const key = label.trim().toLowerCase();
    if (!key || existingLabels.has(key)) return;
    existingLabels.add(key);
    roleItems.push({ id: `duty_${prefix}_${idx}`, label, kind: "role" });
  };

  const ipRoleId = ipRole?.role ?? plan.role;
  const activeIpDuty = getActiveIpDuty(plan, ipRole ?? ipRoleId);
  getDutyInstructions(ipRoleId, "ip", activeIpDuty, mentality).forEach((lbl, idx) =>
    addDutyTag("ip", lbl, idx),
  );

  const oopTarget = oopRole ?? (plan.oop_role ?? plan.role);
  const activeOopDuty = getActiveOopDuty(plan, oopTarget);
  if (activeOopDuty) {
    const oopRoleId = typeof oopTarget === "string" ? oopTarget : oopTarget.role;
    getDutyInstructions(oopRoleId, "oop", activeOopDuty, mentality).forEach((lbl, idx) =>
      addDutyTag("oop", lbl, idx),
    );
  }

  return [...selected, ...roleItems];
}
