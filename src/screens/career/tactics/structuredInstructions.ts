import type { Instructions } from "../../../types";

export interface RailItem {
  label: string;
  value: string;
  active: boolean;
}

export interface RailGroup {
  title: string;
  items: RailItem[];
}

function stepWord(v: number, labels: [string, string, string, string, string]): string {
  if (v < 20) return labels[0];
  if (v < 42) return labels[1];
  if (v < 58) return labels[2];
  if (v < 78) return labels[3];
  return labels[4];
}

function titleWords(s: string): string {
  return s.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
}

export function structuredInPossession(i: Instructions): RailGroup[] {
  const dir = stepWord(i.directness, ["Much Shorter", "Shorter", "Mixed", "More Direct", "Much Direct"]);
  const tmp = stepWord(i.tempo, ["Much Lower", "Lower", "Standard", "Higher", "Much Higher"]);
  const wid = stepWord(i.width, ["Very Narrow", "Narrower", "Standard", "Wider", "Very Wide"]);
  const cre = stepWord(i.creative_freedom, ["Very Disciplined", "Disciplined", "Balanced", "Expressive", "Very Expressive"]);
  return [
    {
      title: "PACE & SHAPE",
      items: [
        { label: "Passing Directness", value: dir, active: i.directness < 42 || i.directness > 58 },
        { label: "Tempo", value: tmp, active: i.tempo < 42 || i.tempo > 58 },
        { label: "Attacking Width", value: wid, active: i.width < 42 || i.width > 58 },
        { label: "Creative Freedom", value: cre, active: i.creative_freedom < 42 || i.creative_freedom > 58 },
        { label: "Time Wasting", value: i.time_wasting ? "Waste Time" : "Less Often", active: i.time_wasting },
      ],
    },
    {
      title: "BUILD-UP",
      items: [
        {
          label: "Build-Up Strategy",
          value: i.build_up === "play_through" ? "Play Through Press" : i.build_up === "bypass" ? "Bypass Press" : "Balanced",
          active: i.build_up !== "balanced",
        },
        {
          label: "Pass Reception",
          value: i.reception === "space" ? "Pass Into Space" : i.reception === "feet" ? "Into Feet" : "Balanced",
          active: i.reception !== "balanced",
        },
        {
          label: "Progress Through",
          value: i.focus === "mixed" ? "Balanced" : titleWords(i.focus),
          active: i.focus !== "mixed",
        },
        {
          label: "Supporting Runs",
          value: i.support_runs === "balanced" ? "Balanced" : titleWords(i.support_runs),
          active: i.support_runs !== "balanced",
        },
      ],
    },
    {
      title: "FINAL THIRD",
      items: [
        {
          label: "Work Ball Into Box",
          value: i.patience === "work_into_box" ? "Work Into Box" : "Standard",
          active: i.patience === "work_into_box",
        },
        {
          label: "Hit Early Crosses",
          value: i.patience === "early_crosses" ? "Hit Early Crosses" : "Standard",
          active: i.patience === "early_crosses",
        },
        {
          label: "Dribbling",
          value: i.dribbling === "more" ? "Run At Defense" : i.dribbling === "less" ? "Dribble Less" : "Balanced",
          active: i.dribbling !== "standard",
        },
        {
          label: "Crossing Style",
          value: i.cross_style === "mixed" ? "Mixed" : `${titleWords(i.cross_style)} Crosses`,
          active: i.cross_style !== "mixed",
        },
        {
          label: "Shots From Distance",
          value: i.shots === "more" ? "Shoot On Sight" : i.shots === "less" ? "Be Selective" : "Balanced",
          active: i.shots !== "standard",
        },
        {
          label: "Play For Set Pieces",
          value: i.advanced.play_for_set_pieces ? "Play for Set Pieces" : "Keep Ball in Play",
          active: i.advanced.play_for_set_pieces,
        },
      ],
    },
  ];
}

export function structuredOutOfPossession(i: Instructions): RailGroup[] {
  const eng = stepWord(i.engagement, ["Very Low Block", "Low Block", "Mid Block", "High Press", "Very High"]);
  const lin = stepWord(i.line_height, ["Much Deeper", "Lower", "Standard", "Higher", "Much Higher"]);
  const prs = stepWord(i.pressing, ["Rarely", "Less Often", "Standard", "More Often", "Relentless"]);
  return [
    {
      title: "PRESSING",
      items: [
        { label: "Line of Engagement", value: eng, active: i.engagement < 42 || i.engagement > 58 },
        { label: "Trigger Press", value: prs, active: i.pressing < 42 || i.pressing > 58 },
        {
          label: "Defensive Transition",
          value: i.on_loss === "counter_press" ? "Counter-Press" : i.on_loss === "regroup" ? "Regroup" : "Standard",
          active: i.on_loss !== "balanced",
        },
        {
          label: "Pressing Trap",
          value: i.trap === "inside" ? "Trap Inside" : i.trap === "outside" ? "Trap Outside" : "Balanced",
          active: i.trap !== "none",
        },
        {
          label: "Short GK Dist.",
          value: i.prevent_short_gk ? "Prevent Short" : "No",
          active: i.prevent_short_gk,
        },
      ],
    },
    {
      title: "DEFENSIVE LINE & BOX",
      items: [
        { label: "Defensive Line", value: lin, active: i.line_height < 42 || i.line_height > 58 },
        {
          label: "Line Behaviour",
          value: i.line_behaviour === "step_up" ? "Step Up More" : i.line_behaviour === "drop_off" ? "Drop Off More" : "Balanced",
          active: i.line_behaviour !== "balanced",
        },
        {
          label: "Tackling",
          value: i.tackling === "get_stuck_in" ? "Get Stuck In" : i.tackling === "stay_on_feet" ? "Stay On Feet" : "Standard",
          active: i.tackling !== "normal",
        },
        {
          label: "Cross Engagement",
          value: i.cross_engagement === "stop" ? "Stop Crosses" : i.cross_engagement === "invite" ? "Invite Crosses" : "Balanced",
          active: i.cross_engagement !== "balanced",
        },
      ],
    },
  ];
}

export function structuredTransition(i: Instructions): RailGroup[] {
  return [
    {
      title: "ON TURNOVER",
      items: [
        {
          label: "Attacking Transition",
          value: i.on_win === "counter" ? "Counter-Attack" : i.on_win === "hold_shape" ? "Hold Shape" : "Balanced",
          active: i.on_win !== "balanced",
        },
        {
          label: "Defensive Transition",
          value: i.on_loss === "counter_press" ? "Counter-Press" : i.on_loss === "regroup" ? "Regroup" : "Balanced",
          active: i.on_loss !== "balanced",
        },
      ],
    },
    {
      title: "GK DISTRIBUTION",
      items: [
        {
          label: "Goal Kicks",
          value: titleWords(i.distribution),
          active: i.distribution !== "mixed",
        },
        {
          label: "GK Dist. Speed",
          value: i.gk_speed === "quickly" ? "Distribute Quickly" : i.gk_speed === "slow_down" ? "Slow Pace Down" : "Standard",
          active: i.gk_speed !== "balanced",
        },
        {
          label: "GK Distribution",
          value: i.gk_target === "any" ? "Anyone" : titleWords(i.gk_target),
          active: i.gk_target !== "any",
        },
      ],
    },
  ];
}

export function countActiveRailItems(groups: RailGroup[]): number {
  let n = 0;
  for (const g of groups) {
    for (const item of g.items) {
      if (item.active) n++;
    }
  }
  return n;
}
