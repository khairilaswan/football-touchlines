import { useEffect, useMemo, useRef, useState } from "react";
import { anApi } from "../../../analytics/api";
import type {
  CompChoice,
  CompetitionAnalysisView,
  PlayerStatRow,
  StatsCategory,
  StatsEntity,
  TeamStatRow,
} from "../../../analytics/types";
import type { CareerHeader } from "../../../types";
import Crest from "../../../components/Crest";
import Flag from "../../../intl/Flag";
import { NationLink } from "../../../intl/NationLink";
import EuroBadge from "../../../ui/EuroBadge";
import { ClubLink, PlayerLink } from "../../../ui/GameNav";
import "./competitionAnalysis.css";

// ---------------------------------------------------------------------------
// Category & column definitions
// ---------------------------------------------------------------------------

const CATEGORIES: { id: StatsCategory; label: string }[] = [
  { id: "attacking", label: "Attacking" },
  { id: "passing", label: "Passing" },
  { id: "defending", label: "Defending" },
  { id: "carrying", label: "Carrying" },
  { id: "goalkeeping", label: "Goalkeeping" },
];

type SubMode = string;

interface SubModeDef {
  id: SubMode;
  label: string;
}

function subModesFor(category: StatsCategory, isTeamMatchMode: boolean): SubModeDef[] {
  switch (category) {
    case "attacking":
      return isTeamMatchMode
        ? [
            { id: "for", label: "Overall" },
            { id: "np", label: "Non-Penalty" },
            { id: "against", label: "Conceded" },
          ]
        : [
            { id: "overall", label: "Overall" },
            { id: "np", label: "Non-Penalty" },
          ];
    case "passing":
      return isTeamMatchMode
        ? [
            { id: "overall", label: "Overall" },
            { id: "progression", label: "Creation & Prog." },
          ]
        : [
            { id: "overall", label: "Overall" },
            { id: "creation", label: "Chance Creation" },
          ];
    case "defending":
      return isTeamMatchMode
        ? [
            { id: "overall", label: "Overall" },
            { id: "discipline", label: "Discipline" },
          ]
        : [
            { id: "overall", label: "Overall" },
            { id: "duels", label: "Duels & Discipline" },
          ];
    case "carrying":
      return isTeamMatchMode
        ? [
            { id: "overall", label: "Overall" },
            { id: "directness", label: "Take-Ons" },
          ]
        : [
            { id: "overall", label: "Overall" },
            { id: "takeons", label: "Take-Ons" },
          ];
    case "goalkeeping":
      return [
        { id: "overall", label: "Overall" },
        { id: "stopping", label: "Shot Stopping" },
      ];
  }
}

function footnoteFor(category: StatsCategory, sub: SubMode): string {
  switch (category) {
    case "attacking":
      if (sub === "np") return "Excludes penalty goals, shots and xG · Conv % includes blocked shots";
      if (sub === "against") return "GA vs xGA negative means fewer goals conceded than expected";
      return "Conv % includes blocked shots";
    case "passing":
      if (sub === "creation" || sub === "progression") return "A vs xA measures assist over/under-performance vs expected assists";
      return "Pass % = Completed / Attempted · Prog. Passes advance play toward goal";
    case "defending":
      if (sub === "duels" || sub === "discipline") return "Aerial % = Aerial Duels Won / Total Aerial Duels";
      return "Def. Actions = Tackles Won + Interceptions + Clearances";
    case "carrying":
      return "Dribble % = Take-ons Completed / Attempted · Box Touches in opp. penalty area";
    case "goalkeeping":
      return "Goals Prev. = xG Faced − Goals Conceded (positive = above expected)";
  }
}

type ColFmt = "int" | "dec1" | "dec2" | "pct1" | "pct2" | "signed2";

interface ColDef<T> {
  key: string;
  label: string;
  tip: string;
  /** Value returned for sorting & display (after optional Per 90 / Per Match scaling). */
  value: (row: T, perUnit: boolean) => number;
  /** Format in totals mode. */
  fmt: ColFmt;
  /** Optional alternate format when Per 90 / Per Match is active. */
  perFmt?: ColFmt;
  /** Highlight positive / negative differential tint. */
  diff?: boolean;
  /** Lower values are better (e.g. Goals Conceded / xGA). */
  invertDiff?: boolean;
  defaultAsc?: boolean;
}

const p90 = (v: number, mins: number, on: boolean) => (on ? (mins > 0 ? (v * 90) / mins : 0) : v);
const perM = (v: number, pld: number, on: boolean) => (on ? (pld > 0 ? v / pld : 0) : v);
const safePct = (num: number, den: number) => (den > 0 ? (num / den) * 100 : 0);
const safeDiv = (num: number, den: number) => (den > 0 ? num / den : 0);

function playerColumns(category: StatsCategory, sub: SubMode): { cols: ColDef<PlayerStatRow>[]; defaultSort: string; defaultAsc?: boolean } {
  const base: ColDef<PlayerStatRow>[] = [
    { key: "apps", label: "APPS", tip: "Appearances in this competition", value: (r) => r.apps, fmt: "int" },
    { key: "minutes", label: "MINS", tip: "Total minutes played", value: (r) => r.minutes, fmt: "int" },
  ];

  switch (category) {
    case "attacking":
      if (sub === "np") {
        return {
          defaultSort: "np_xg",
          cols: [
            ...base,
            { key: "np_goals", label: "NP GOALS", tip: "Non-penalty goals", value: (r, p) => p90(r.np_goals, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "np_xg", label: "NP XG", tip: "Non-penalty Expected Goals", value: (r, p) => p90(r.np_xg, r.minutes, p), fmt: "dec2" },
            {
              key: "np_diff",
              label: "NP G VS XG",
              tip: "Non-penalty Goals minus Non-penalty xG",
              value: (r, p) => p90(r.np_goals - r.np_xg, r.minutes, p),
              fmt: "signed2",
              diff: true,
            },
            { key: "np_shots", label: "NP SHOTS", tip: "Non-penalty shots attempted", value: (r, p) => p90(r.np_shots, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "sot", label: "SOT", tip: "Shots on target", value: (r, p) => p90(r.shots_on_target, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "np_conv", label: "CONV %", tip: "Non-penalty shot conversion %", value: (r) => safePct(r.np_goals, r.np_shots), fmt: "pct2" },
            { key: "np_xg_sh", label: "NP XG / SHOT", tip: "Average non-penalty xG per shot", value: (r) => safeDiv(r.np_xg, r.np_shots), fmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "xg",
        cols: [
          ...base,
          { key: "goals", label: "GOALS", tip: "Total goals scored", value: (r, p) => p90(r.goals, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "xg", label: "XG", tip: "Expected Goals", value: (r, p) => p90(r.xg, r.minutes, p), fmt: "dec2" },
          {
            key: "g_vs_xg",
            label: "GOALS VS XG",
            tip: "Goals scored minus Expected Goals",
            value: (r, p) => p90(r.goals - r.xg, r.minutes, p),
            fmt: "signed2",
            diff: true,
          },
          { key: "shots", label: "SHOTS", tip: "Total shots attempted", value: (r, p) => p90(r.shots, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "sot", label: "SOT", tip: "Shots on target", value: (r, p) => p90(r.shots_on_target, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "conv", label: "CONV %", tip: "Goal conversion rate (Goals / Shots)", value: (r) => safePct(r.goals, r.shots), fmt: "pct2" },
          { key: "xg_sh", label: "XG PER SHOT", tip: "Average shot quality (xG / Shot)", value: (r) => safeDiv(r.xg, r.shots), fmt: "dec2" },
        ],
      };

    case "passing":
      if (sub === "creation") {
        return {
          defaultSort: "xa",
          cols: [
            ...base,
            { key: "assists", label: "ASSISTS", tip: "Goal assists", value: (r, p) => p90(r.assists, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "xa", label: "XA", tip: "Expected Assists", value: (r, p) => p90(r.xa, r.minutes, p), fmt: "dec2" },
            { key: "a_vs_xa", label: "A VS XA", tip: "Assists minus Expected Assists", value: (r, p) => p90(r.assists - r.xa, r.minutes, p), fmt: "signed2", diff: true },
            { key: "kp", label: "CHANCES", tip: "Key passes / chances created", value: (r, p) => p90(r.key_passes, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "prog", label: "PROG. PASSES", tip: "Progressive passes advancing play", value: (r, p) => p90(r.progressive_passes, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "pass_pct", label: "PASS %", tip: "Pass completion percentage", value: (r) => safePct(r.passes_completed, r.passes), fmt: "pct1" },
            { key: "rating", label: "AVG RATING", tip: "Average match rating", value: (r) => r.avg_rating, fmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "passes",
        cols: [
          ...base,
          { key: "passes", label: "PASSES", tip: "Passes attempted", value: (r, p) => p90(r.passes, r.minutes, p), fmt: "int", perFmt: "dec1" },
          { key: "passes_comp", label: "COMPLETED", tip: "Passes completed", value: (r, p) => p90(r.passes_completed, r.minutes, p), fmt: "int", perFmt: "dec1" },
          { key: "pass_pct", label: "PASS %", tip: "Pass completion percentage", value: (r) => safePct(r.passes_completed, r.passes), fmt: "pct1" },
          { key: "prog", label: "PROG. PASSES", tip: "Progressive passes", value: (r, p) => p90(r.progressive_passes, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "kp", label: "KEY PASSES", tip: "Passes leading directly to a shot", value: (r, p) => p90(r.key_passes, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "assists", label: "ASSISTS", tip: "Goal assists", value: (r, p) => p90(r.assists, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "xa", label: "XA", tip: "Expected Assists", value: (r, p) => p90(r.xa, r.minutes, p), fmt: "dec2" },
        ],
      };

    case "defending":
      if (sub === "duels") {
        return {
          defaultSort: "aerials_won",
          cols: [
            ...base,
            { key: "aerials_won", label: "AERIALS WON", tip: "Aerial duels won", value: (r, p) => p90(r.aerials_won, r.minutes, p), fmt: "int", perFmt: "dec2" },
            {
              key: "aerial_pct",
              label: "AERIAL %",
              tip: "Aerial duel win percentage",
              value: (r) => safePct(r.aerials_won, r.aerials_won + r.aerials_lost),
              fmt: "pct1",
            },
            { key: "poss_won", label: "POSS. WON", tip: "Ball recoveries & possession won", value: (r, p) => p90(r.poss_won, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "fouls", label: "FOULS", tip: "Fouls committed", value: (r, p) => p90(r.fouls, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "yc", label: "YC", tip: "Yellow cards", value: (r, p) => p90(r.yellow, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "rc", label: "RC", tip: "Red cards", value: (r, p) => p90(r.red, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "rating", label: "AVG RATING", tip: "Average match rating", value: (r) => r.avg_rating, fmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "def_actions",
        cols: [
          ...base,
          { key: "tackles", label: "TACKLES", tip: "Tackles won", value: (r, p) => p90(r.tackles, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "tkl_pct", label: "TKL %", tip: "Tackle success percentage", value: (r) => safePct(r.tackles, r.tackles_attempted), fmt: "pct1" },
          { key: "interceptions", label: "INT", tip: "Interceptions", value: (r, p) => p90(r.interceptions, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "clearances", label: "CLR", tip: "Clearances", value: (r, p) => p90(r.clearances, r.minutes, p), fmt: "int", perFmt: "dec2" },
          {
            key: "def_actions",
            label: "DEF. ACTIONS",
            tip: "Tackles Won + Interceptions + Clearances",
            value: (r, p) => p90(r.tackles + r.interceptions + r.clearances, r.minutes, p),
            fmt: "int",
            perFmt: "dec2",
          },
          { key: "poss_won", label: "POSS. WON", tip: "Ball recoveries & possession won", value: (r, p) => p90(r.poss_won, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "aerials_won", label: "AERIALS", tip: "Aerial duels won", value: (r, p) => p90(r.aerials_won, r.minutes, p), fmt: "int", perFmt: "dec2" },
        ],
      };

    case "carrying":
      if (sub === "takeons") {
        return {
          defaultSort: "dribbles",
          cols: [
            ...base,
            { key: "dribbles", label: "DRIBBLES", tip: "Successful take-ons completed", value: (r, p) => p90(r.dribbles, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "drib_att", label: "DRIBBLE ATT.", tip: "Take-ons attempted", value: (r, p) => p90(r.dribbles_attempted, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "drib_pct", label: "DRIBBLE %", tip: "Take-on success percentage", value: (r) => safePct(r.dribbles, r.dribbles_attempted), fmt: "pct1" },
            { key: "tib", label: "BOX TOUCHES", tip: "Touches in opponent penalty area", value: (r, p) => p90(r.touches_in_box, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "touches", label: "TOUCHES", tip: "Total ball touches", value: (r, p) => p90(r.touches, r.minutes, p), fmt: "int", perFmt: "dec1" },
            { key: "sprints", label: "SPRINTS", tip: "High-speed sprints", value: (r, p) => p90(r.sprints, r.minutes, p), fmt: "int", perFmt: "dec1" },
            { key: "rating", label: "AVG RATING", tip: "Average match rating", value: (r) => r.avg_rating, fmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "touches",
        cols: [
          ...base,
          { key: "touches", label: "TOUCHES", tip: "Total ball touches", value: (r, p) => p90(r.touches, r.minutes, p), fmt: "int", perFmt: "dec1" },
          { key: "tib", label: "BOX TOUCHES", tip: "Touches in opponent penalty area", value: (r, p) => p90(r.touches_in_box, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "dribbles", label: "DRIBBLES", tip: "Successful take-ons", value: (r, p) => p90(r.dribbles, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "drib_att", label: "DRIBBLE ATT.", tip: "Take-ons attempted", value: (r, p) => p90(r.dribbles_attempted, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "drib_pct", label: "DRIBBLE %", tip: "Take-on success rate", value: (r) => safePct(r.dribbles, r.dribbles_attempted), fmt: "pct1" },
          { key: "dist", label: "DIST (KM)", tip: "Distance covered in kilometres", value: (r, p) => p90(r.distance_km, r.minutes, p), fmt: "dec1" },
          { key: "sprints", label: "SPRINTS", tip: "High-speed sprints", value: (r, p) => p90(r.sprints, r.minutes, p), fmt: "int", perFmt: "dec1" },
        ],
      };

    case "goalkeeping":
      if (sub === "stopping") {
        return {
          defaultSort: "saves",
          cols: [
            ...base,
            { key: "saves", label: "SAVES", tip: "Shots on target saved", value: (r, p) => p90(r.saves, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "shots_faced", label: "SHOTS FACED", tip: "Opponent shots on target faced", value: (r, p) => p90(r.shots_faced, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "save_pct", label: "SAVE %", tip: "Save percentage (Saves / Shots Faced)", value: (r) => safePct(r.saves, r.shots_faced), fmt: "pct1" },
            { key: "gc", label: "GOALS CONC.", tip: "Goals conceded", value: (r, p) => p90(r.goals_conceded, r.minutes, p), fmt: "int", perFmt: "dec2" },
            { key: "xg_faced", label: "XG FACED", tip: "Expected Goals faced", value: (r, p) => p90(r.xg_faced, r.minutes, p), fmt: "dec2" },
            {
              key: "goals_prev",
              label: "GOALS PREV.",
              tip: "Goals Prevented (xG Faced − Goals Conceded)",
              value: (r, p) => p90(r.xg_faced - r.goals_conceded, r.minutes, p),
              fmt: "signed2",
              diff: true,
            },
            { key: "rating", label: "AVG RATING", tip: "Average match rating", value: (r) => r.avg_rating, fmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "goals_prev",
        cols: [
          ...base,
          { key: "cs", label: "CLEAN SHEETS", tip: "Matches with 0 goals conceded (≥60 mins)", value: (r, p) => p90(r.clean_sheets, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "gc", label: "GOALS CONC.", tip: "Goals conceded", value: (r, p) => p90(r.goals_conceded, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "xg_faced", label: "XG FACED", tip: "Expected Goals faced", value: (r, p) => p90(r.xg_faced, r.minutes, p), fmt: "dec2" },
          {
            key: "goals_prev",
            label: "GOALS PREV.",
            tip: "Goals Prevented (xG Faced − Goals Conceded)",
            value: (r, p) => p90(r.xg_faced - r.goals_conceded, r.minutes, p),
            fmt: "signed2",
            diff: true,
          },
          { key: "saves", label: "SAVES", tip: "Saves made", value: (r, p) => p90(r.saves, r.minutes, p), fmt: "int", perFmt: "dec2" },
          { key: "save_pct", label: "SAVE %", tip: "Save percentage", value: (r) => safePct(r.saves, r.shots_faced), fmt: "pct1" },
          { key: "pass_pct", label: "PASS %", tip: "Distribution pass accuracy %", value: (r) => safePct(r.passes_completed, r.passes), fmt: "pct1" },
        ],
      };
  }
}

function teamColumns(
  category: StatsCategory,
  sub: SubMode,
  isMatchMode: boolean,
): { cols: ColDef<TeamStatRow>[]; defaultSort: string; defaultAsc?: boolean } {
  const scale = (v: number, r: TeamStatRow, on: boolean) => (isMatchMode ? perM(v, r.played, on) : p90(v, r.minutes, on));

  const leadCols: ColDef<TeamStatRow>[] = isMatchMode
    ? [{ key: "played", label: "PLD", tip: "Matches played", value: (r) => r.played, fmt: "int" }]
    : [
        { key: "players_count", label: "PLAYERS", tip: "Distinct players appearing", value: (r) => r.players_count, fmt: "int" },
        { key: "minutes", label: "MINS", tip: "Combined minutes played", value: (r) => r.minutes, fmt: "int" },
      ];

  switch (category) {
    case "attacking":
      if (isMatchMode && sub === "against") {
        return {
          defaultSort: "xga",
          defaultAsc: true,
          cols: [
            ...leadCols,
            { key: "ga", label: "GA", tip: "Goals conceded", value: (r, p) => scale(r.goals_against, r, p), fmt: "int", perFmt: "dec2" },
            { key: "xga", label: "XGA", tip: "Expected Goals Against", value: (r, p) => scale(r.xga, r, p), fmt: "dec2" },
            {
              key: "ga_diff",
              label: "GA VS XGA",
              tip: "Goals Conceded minus xG Against (negative = better)",
              value: (r, p) => scale(r.goals_against - r.xga, r, p),
              fmt: "signed2",
              diff: true,
              invertDiff: true,
            },
            { key: "sh_ag", label: "SHOTS AG.", tip: "Opponent shots allowed", value: (r, p) => scale(r.shots_against, r, p), fmt: "int", perFmt: "dec1" },
            { key: "sot_ag", label: "SOT AG.", tip: "Opponent shots on target allowed", value: (r, p) => scale(r.sot_against, r, p), fmt: "int", perFmt: "dec2" },
            { key: "opp_conv", label: "OPP CONV %", tip: "Opponent shot conversion %", value: (r) => safePct(r.goals_against, r.shots_against), fmt: "pct2" },
            { key: "xga_sh", label: "XGA / SHOT", tip: "Average xG allowed per opponent shot", value: (r) => safeDiv(r.xga, r.shots_against), fmt: "dec2" },
            { key: "cs", label: "CLEAN SHEETS", tip: "Clean sheets kept", value: (r, p) => scale(r.clean_sheets, r, p), fmt: "int", perFmt: "dec2" },
          ],
        };
      }
      if (sub === "np") {
        return {
          defaultSort: "np_xg",
          cols: [
            ...leadCols,
            { key: "np_goals", label: "NP GOALS", tip: "Non-penalty goals", value: (r, p) => scale(r.np_goals, r, p), fmt: "int", perFmt: "dec2" },
            { key: "np_xg", label: "NP XG", tip: "Non-penalty Expected Goals", value: (r, p) => scale(r.np_xg, r, p), fmt: "dec2" },
            {
              key: "np_diff",
              label: "NP G VS XG",
              tip: "Non-penalty Goals minus Non-penalty xG",
              value: (r, p) => scale(r.np_goals - r.np_xg, r, p),
              fmt: "signed2",
              diff: true,
            },
            { key: "pens", label: "PENS", tip: "Penalty goals scored", value: (r, p) => scale(r.pen_goals, r, p), fmt: "int", perFmt: "dec2" },
            { key: "np_shots", label: "NP SHOTS", tip: "Non-penalty shots", value: (r, p) => scale(r.np_shots, r, p), fmt: "int", perFmt: "dec1" },
            { key: "sot", label: "SOT", tip: "Shots on target", value: (r, p) => scale(r.shots_on_target, r, p), fmt: "int", perFmt: "dec2" },
            { key: "np_conv", label: "CONV %", tip: "Non-penalty shot conversion %", value: (r) => safePct(r.np_goals, r.np_shots), fmt: "pct2" },
            { key: "np_xg_sh", label: "NP XG / SHOT", tip: "Average non-penalty xG per shot", value: (r) => safeDiv(r.np_xg, r.np_shots), fmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "xg",
        cols: [
          ...leadCols,
          { key: "goals", label: "GOALS", tip: "Total goals scored", value: (r, p) => scale(r.goals, r, p), fmt: "int", perFmt: "dec2" },
          { key: "xg", label: "XG", tip: "Expected Goals", value: (r, p) => scale(r.xg, r, p), fmt: "dec2" },
          {
            key: "g_vs_xg",
            label: "GOALS VS XG",
            tip: "Goals minus Expected Goals",
            value: (r, p) => scale(r.goals - r.xg, r, p),
            fmt: "signed2",
            diff: true,
          },
          { key: "shots", label: "SHOTS", tip: "Total shots attempted", value: (r, p) => scale(r.shots, r, p), fmt: "int", perFmt: "dec1" },
          { key: "sot", label: "SOT", tip: "Shots on target", value: (r, p) => scale(r.shots_on_target, r, p), fmt: "int", perFmt: "dec2" },
          { key: "conv", label: "CONV %", tip: "Shot conversion rate (Goals / Shots)", value: (r) => safePct(r.goals, r.shots), fmt: "pct2" },
          { key: "xg_sh", label: "XG PER SHOT", tip: "Average xG per shot", value: (r) => safeDiv(r.xg, r.shots), fmt: "dec2" },
          ...(isMatchMode
            ? [{ key: "corners", label: "CORNERS", tip: "Corners won", value: (r: TeamStatRow, p: boolean) => scale(r.corners, r, p), fmt: "int" as ColFmt, perFmt: "dec1" as ColFmt }]
            : []),
        ],
      };

    case "passing":
      if (sub === "progression" || sub === "creation") {
        return {
          defaultSort: "xa",
          cols: [
            ...leadCols,
            ...(isMatchMode ? [{ key: "poss", label: "POSS %", tip: "Average possession %", value: (r: TeamStatRow) => r.possession, fmt: "pct1" as ColFmt }] : []),
            { key: "assists", label: "ASSISTS", tip: "Goal assists", value: (r, p) => scale(r.assists, r, p), fmt: "int", perFmt: "dec2" },
            { key: "xa", label: "XA", tip: "Expected Assists", value: (r, p) => scale(r.xa, r, p), fmt: "dec2" },
            { key: "a_vs_xa", label: "A VS XA", tip: "Assists minus xA", value: (r, p) => scale(r.assists - r.xa, r, p), fmt: "signed2", diff: true },
            { key: "kp", label: "CHANCES", tip: "Key passes / chances created", value: (r, p) => scale(r.key_passes, r, p), fmt: "int", perFmt: "dec1" },
            { key: "prog", label: "PROG. PASSES", tip: "Progressive passes", value: (r, p) => scale(r.progressive_passes, r, p), fmt: "int", perFmt: "dec1" },
            { key: "pass_pct", label: "PASS %", tip: "Pass accuracy %", value: (r) => safePct(r.passes_completed, r.passes), fmt: "pct1" },
          ],
        };
      }
      return {
        defaultSort: "passes",
        cols: [
          ...leadCols,
          ...(isMatchMode ? [{ key: "poss", label: "POSS %", tip: "Average ball possession %", value: (r: TeamStatRow) => r.possession, fmt: "pct1" as ColFmt }] : []),
          { key: "passes", label: "PASSES", tip: "Total passes attempted", value: (r, p) => scale(r.passes, r, p), fmt: "int", perFmt: "dec1" },
          { key: "passes_comp", label: "COMPLETED", tip: "Passes completed", value: (r, p) => scale(r.passes_completed, r, p), fmt: "int", perFmt: "dec1" },
          { key: "pass_pct", label: "PASS %", tip: "Pass completion percentage", value: (r) => safePct(r.passes_completed, r.passes), fmt: "pct1" },
          { key: "prog", label: "PROG. PASSES", tip: "Progressive passes", value: (r, p) => scale(r.progressive_passes, r, p), fmt: "int", perFmt: "dec1" },
          { key: "kp", label: "KEY PASSES", tip: "Chances created", value: (r, p) => scale(r.key_passes, r, p), fmt: "int", perFmt: "dec1" },
          { key: "xa", label: "XA", tip: "Expected Assists", value: (r, p) => scale(r.xa, r, p), fmt: "dec2" },
        ],
      };

    case "defending":
      if (sub === "discipline" || sub === "duels") {
        return {
          defaultSort: "fouls",
          cols: [
            ...leadCols,
            { key: "tackles", label: "TACKLES", tip: "Tackles won", value: (r, p) => scale(r.tackles, r, p), fmt: "int", perFmt: "dec1" },
            { key: "tkl_pct", label: "TKL %", tip: "Tackle win %", value: (r) => safePct(r.tackles, r.tackles_attempted), fmt: "pct1" },
            { key: "aerials_won", label: "AERIALS WON", tip: "Aerial duels won", value: (r, p) => scale(r.aerials_won, r, p), fmt: "int", perFmt: "dec1" },
            { key: "aerial_pct", label: "AERIAL %", tip: "Aerial duel win %", value: (r) => safePct(r.aerials_won, r.aerials_won + r.aerials_lost), fmt: "pct1" },
            { key: "fouls", label: "FOULS", tip: "Fouls committed", value: (r, p) => scale(r.fouls, r, p), fmt: "int", perFmt: "dec1" },
            { key: "yc", label: "YC", tip: "Yellow cards", value: (r, p) => scale(r.yellow, r, p), fmt: "int", perFmt: "dec2" },
            { key: "rc", label: "RC", tip: "Red cards", value: (r, p) => scale(r.red, r, p), fmt: "int", perFmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "def_actions",
        cols: [
          ...leadCols,
          ...(isMatchMode
            ? [
                { key: "ga", label: "GA", tip: "Goals conceded", value: (r: TeamStatRow, p: boolean) => scale(r.goals_against, r, p), fmt: "int" as ColFmt, perFmt: "dec2" as ColFmt },
                { key: "xga", label: "XGA", tip: "Expected Goals Against", value: (r: TeamStatRow, p: boolean) => scale(r.xga, r, p), fmt: "dec2" as ColFmt },
              ]
            : []),
          { key: "tackles", label: "TACKLES", tip: "Tackles won", value: (r, p) => scale(r.tackles, r, p), fmt: "int", perFmt: "dec1" },
          { key: "interceptions", label: "INT", tip: "Interceptions", value: (r, p) => scale(r.interceptions, r, p), fmt: "int", perFmt: "dec1" },
          { key: "clearances", label: "CLR", tip: "Clearances", value: (r, p) => scale(r.clearances, r, p), fmt: "int", perFmt: "dec1" },
          {
            key: "def_actions",
            label: "DEF. ACTIONS",
            tip: "Tackles Won + Interceptions + Clearances",
            value: (r, p) => scale(r.tackles + r.interceptions + r.clearances, r, p),
            fmt: "int",
            perFmt: "dec1",
          },
          { key: "poss_won", label: "POSS. WON", tip: "Possession recoveries", value: (r, p) => scale(r.poss_won, r, p), fmt: "int", perFmt: "dec1" },
          { key: "fouls", label: "FOULS", tip: "Fouls committed", value: (r, p) => scale(r.fouls, r, p), fmt: "int", perFmt: "dec1" },
        ],
      };

    case "carrying":
      if (sub === "directness" || sub === "takeons") {
        return {
          defaultSort: "dribbles",
          cols: [
            ...leadCols,
            { key: "dribbles", label: "DRIBBLES", tip: "Take-ons completed", value: (r, p) => scale(r.dribbles, r, p), fmt: "int", perFmt: "dec1" },
            { key: "drib_att", label: "DRIBBLE ATT.", tip: "Take-ons attempted", value: (r, p) => scale(r.dribbles_attempted, r, p), fmt: "int", perFmt: "dec1" },
            { key: "drib_pct", label: "DRIBBLE %", tip: "Take-on success percentage", value: (r) => safePct(r.dribbles, r.dribbles_attempted), fmt: "pct1" },
            { key: "tib", label: "BOX TOUCHES", tip: "Touches in opponent penalty box", value: (r, p) => scale(r.touches_in_box, r, p), fmt: "int", perFmt: "dec1" },
            { key: "touches", label: "TOUCHES", tip: "Total ball touches", value: (r, p) => scale(r.touches, r, p), fmt: "int", perFmt: "dec1" },
            { key: "xg", label: "XG", tip: "Expected Goals", value: (r, p) => scale(r.xg, r, p), fmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "touches",
        cols: [
          ...leadCols,
          ...(isMatchMode ? [{ key: "poss", label: "POSS %", tip: "Average possession %", value: (r: TeamStatRow) => r.possession, fmt: "pct1" as ColFmt }] : []),
          { key: "touches", label: "TOUCHES", tip: "Total ball touches", value: (r, p) => scale(r.touches, r, p), fmt: "int", perFmt: "dec1" },
          { key: "tib", label: "BOX TOUCHES", tip: "Touches in opponent box", value: (r, p) => scale(r.touches_in_box, r, p), fmt: "int", perFmt: "dec1" },
          { key: "dribbles", label: "DRIBBLES", tip: "Take-ons completed", value: (r, p) => scale(r.dribbles, r, p), fmt: "int", perFmt: "dec1" },
          { key: "drib_pct", label: "DRIBBLE %", tip: "Take-on success %", value: (r) => safePct(r.dribbles, r.dribbles_attempted), fmt: "pct1" },
          { key: "shots", label: "SHOTS", tip: "Total shots", value: (r, p) => scale(r.shots, r, p), fmt: "int", perFmt: "dec1" },
          { key: "xg", label: "XG", tip: "Expected Goals", value: (r, p) => scale(r.xg, r, p), fmt: "dec2" },
        ],
      };

    case "goalkeeping":
      if (sub === "stopping") {
        return {
          defaultSort: "saves",
          cols: [
            ...leadCols,
            { key: "saves", label: "SAVES", tip: "Goalkeeper saves", value: (r, p) => scale(r.saves, r, p), fmt: "int", perFmt: "dec2" },
            { key: "shots_faced", label: "SHOTS FACED", tip: "Shots on target faced", value: (r, p) => scale(r.shots_faced, r, p), fmt: "int", perFmt: "dec2" },
            { key: "save_pct", label: "SAVE %", tip: "Save percentage", value: (r) => safePct(r.saves, r.shots_faced), fmt: "pct1" },
            { key: "ga", label: "GOALS CONC.", tip: "Goals conceded", value: (r, p) => scale(r.goals_against, r, p), fmt: "int", perFmt: "dec2" },
            { key: "xg_faced", label: "XG FACED", tip: "Expected Goals faced", value: (r, p) => scale(r.xg_faced, r, p), fmt: "dec2" },
            {
              key: "goals_prev",
              label: "GOALS PREV.",
              tip: "Goals Prevented (xG Faced − Goals Conceded)",
              value: (r, p) => scale(r.xg_faced - r.goals_against, r, p),
              fmt: "signed2",
              diff: true,
            },
            { key: "cs", label: "CLEAN SHEETS", tip: "Clean sheets", value: (r, p) => scale(r.clean_sheets, r, p), fmt: "int", perFmt: "dec2" },
          ],
        };
      }
      return {
        defaultSort: "goals_prev",
        cols: [
          ...leadCols,
          { key: "cs", label: "CLEAN SHEETS", tip: "Clean sheets kept", value: (r, p) => scale(r.clean_sheets, r, p), fmt: "int", perFmt: "dec2" },
          ...(isMatchMode ? [{ key: "cs_pct", label: "CS %", tip: "Clean sheet percentage", value: (r: TeamStatRow) => safePct(r.clean_sheets, r.played), fmt: "pct1" as ColFmt }] : []),
          { key: "ga", label: "GOALS CONC.", tip: "Goals conceded", value: (r, p) => scale(r.goals_against, r, p), fmt: "int", perFmt: "dec2" },
          { key: "xg_faced", label: "XG FACED", tip: "Expected Goals faced", value: (r, p) => scale(r.xg_faced, r, p), fmt: "dec2" },
          {
            key: "goals_prev",
            label: "GOALS PREV.",
            tip: "Goals Prevented (xG Faced − Goals Conceded)",
            value: (r, p) => scale(r.xg_faced - r.goals_against, r, p),
            fmt: "signed2",
            diff: true,
          },
          { key: "saves", label: "SAVES", tip: "Goalkeeper saves", value: (r, p) => scale(r.saves, r, p), fmt: "int", perFmt: "dec2" },
          { key: "save_pct", label: "SAVE %", tip: "Save percentage", value: (r) => safePct(r.saves, r.shots_faced), fmt: "pct1" },
        ],
      };
  }
}

function formatVal(v: number, fmt: ColFmt): string {
  if (!Number.isFinite(v)) return "—";
  switch (fmt) {
    case "int":
      return Math.round(v).toLocaleString();
    case "dec1":
      return v.toFixed(1);
    case "dec2":
      return v.toFixed(2);
    case "pct1":
      return `${v.toFixed(1)}%`;
    case "pct2":
      return `${v.toFixed(2)}%`;
    case "signed2":
      return v > 0.004 ? `+${v.toFixed(2)}` : v < -0.004 ? v.toFixed(2) : "0.00";
  }
}

function CompEmblem({ comp, size = 18 }: { comp: { kind: string; nation: string; level: number } | null; size?: number }) {
  if (!comp) return <span className="ca-comp-emblem">🏆</span>;
  if (comp.kind === "continental" && comp.level > 0) {
    return (
      <span className="ca-comp-emblem">
        <EuroBadge level={comp.level} size={size} />
      </span>
    );
  }
  if (comp.nation && comp.nation !== "EUR" && comp.nation !== "INT") {
    return (
      <span className="ca-comp-emblem">
        <Flag code={comp.nation} size={size} />
      </span>
    );
  }
  return (
    <span className="ca-comp-emblem" aria-hidden>
      {comp.kind === "all_intl" || comp.kind === "international" || comp.nation === "INT" ? (
        <svg width={size - 2} height={size - 2} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8">
          <circle cx="12" cy="12" r="9" />
          <path d="M3 12h18M12 3c2.5 2.7 3.8 5.7 3.8 9s-1.3 6.3-3.8 9c-2.5-2.7-3.8-5.7-3.8-9S9.5 5.7 12 3z" />
        </svg>
      ) : (
        <svg width={size - 2} height={size - 2} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8">
          <path d="M7 4h10v5a5 5 0 0 1-10 0zM7 6H4a3 3 0 0 0 3 4m10-4h3a3 3 0 0 1-3 4M10 14h4v3h-4zM8 20h8" />
        </svg>
      )}
    </span>
  );
}

// ---------------------------------------------------------------------------
// Main Screen
// ---------------------------------------------------------------------------

const COMP_GROUP_ORDER: { key: string; label: string }[] = [
  { key: "overview", label: "All Competitions" },
  { key: "yours", label: "Your Competitions" },
  { key: "domestic_league", label: "Domestic Leagues" },
  { key: "domestic_cup", label: "Domestic Cups" },
  { key: "continental", label: "Continental Club" },
  { key: "international", label: "International Tournaments" },
  { key: "friendly", label: "Friendlies" },
];

const CONFED_OPTIONS = ["Europe", "South America", "North America", "Africa", "Asia", "Oceania"];

export default function CompetitionAnalysisScreen({
  refresh,
  header,
}: {
  refresh: number;
  header: CareerHeader;
}) {
  const [entity, setEntity] = useState<StatsEntity>("players");
  const [compKey, setCompKey] = useState<string | null>(null);
  const [category, setCategory] = useState<StatsCategory>("attacking");
  const [subMode, setSubMode] = useState<SubMode>("overall");
  const [per90, setPer90] = useState(false);
  const [search, setSearch] = useState("");
  const [sortKey, setSortKey] = useState<string>("xg");
  const [sortAsc, setSortAsc] = useState(false);

  // Dropdown open states
  const [compOpen, setCompOpen] = useState(false);
  const [compQuery, setCompQuery] = useState("");
  const [catOpen, setCatOpen] = useState(false);

  // Filter drawer states
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [posFilter, setPosFilter] = useState<string>("all");
  const [minMinutes, setMinMinutes] = useState<number>(0);
  const [clubFilter, setClubFilter] = useState<string>("all");
  const [nationFilter, setNationFilter] = useState<string>("all");
  const [ageFilter, setAgeFilter] = useState<string>("all");
  const [onlyMyClub, setOnlyMyClub] = useState(false);
  const [gkShowOutfield, setGkShowOutfield] = useState(false);
  const [minPlayed, setMinPlayed] = useState<number>(0);
  const [confedFilter, setConfedFilter] = useState<string>("all");

  // Pagination
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(25);

  // Data fetching + lightweight cache per (compKey, entity, refresh)
  const [data, setData] = useState<CompetitionAnalysisView | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const cacheRef = useRef<Map<string, CompetitionAnalysisView>>(new Map());
  const compWrapRef = useRef<HTMLDivElement>(null);
  const catWrapRef = useRef<HTMLDivElement>(null);
  const compSearchRef = useRef<HTMLInputElement>(null);

  // Reset cache when career advances
  useEffect(() => {
    cacheRef.current.clear();
  }, [refresh]);

  // Reset competition selection, filters, and cache when switching clubs
  useEffect(() => {
    cacheRef.current.clear();
    setCompKey(null);
    setClubFilter("all");
    setNationFilter("all");
    setOnlyMyClub(false);
    setConfedFilter("all");
    setPosFilter("all");
    setAgeFilter("all");
    setMinMinutes(0);
    setMinPlayed(0);
    setSearch("");
    setPage(1);
  }, [header.club_id]);

  // Fetch data for active (compKey, entity)
  useEffect(() => {
    let cancelled = false;
    const reqKey = `${header.club_id}|${compKey ?? "__default__"}|${entity}|${refresh}`;
    const cached = cacheRef.current.get(reqKey);
    if (cached) {
      setData(cached);
      setLoading(false);
      setError(null);
      return;
    }
    setLoading(true);
    setError(null);
    anApi
      .competitionAnalysis(compKey, entity)
      .then((view) => {
        if (cancelled) return;
        cacheRef.current.set(reqKey, view);
        cacheRef.current.set(`${header.club_id}|${view.selected_key}|${entity}|${refresh}`, view);
        setData(view);
        if (compKey === null) setCompKey(view.selected_key);
        setLoading(false);
      })
      .catch((e) => {
        if (cancelled) return;
        setError(String(e));
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [compKey, entity, refresh, header.club_id]);

  // Close dropdowns on outside click or Escape
  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (compWrapRef.current && !compWrapRef.current.contains(e.target as Node)) setCompOpen(false);
      if (catWrapRef.current && !catWrapRef.current.contains(e.target as Node)) setCatOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setCompOpen(false);
        setCatOpen(false);
      }
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, []);

  useEffect(() => {
    if (compOpen) {
      setCompQuery("");
      setTimeout(() => compSearchRef.current?.focus(), 0);
    }
  }, [compOpen]);

  const isTeamMatchMode =
    (entity === "clubs" && data?.clubs_mode === "club_teams") ||
    (entity === "nations" && data?.nations_mode === "national_teams");

  const availableSubModes = useMemo(() => subModesFor(category, isTeamMatchMode), [category, isTeamMatchMode]);

  // Ensure subMode & sortKey remain valid whenever entity/category/mode changes
  const activeSubMode = useMemo(() => {
    return availableSubModes.some((m) => m.id === subMode) ? subMode : availableSubModes[0].id;
  }, [availableSubModes, subMode]);

  const playerColSpec = useMemo(() => playerColumns(category, activeSubMode), [category, activeSubMode]);
  const teamColSpec = useMemo(() => teamColumns(category, activeSubMode, isTeamMatchMode), [category, activeSubMode, isTeamMatchMode]);

  const activeDefaultSort = entity === "players" ? playerColSpec.defaultSort : teamColSpec.defaultSort;
  const activeDefaultAsc = entity === "players" ? !!playerColSpec.defaultAsc : !!teamColSpec.defaultAsc;
  const activeColKeys = useMemo(
    () => new Set((entity === "players" ? playerColSpec.cols : teamColSpec.cols).map((c) => c.key)),
    [entity, playerColSpec, teamColSpec],
  );

  const effectiveSortKey = sortKey === "name" || activeColKeys.has(sortKey) ? sortKey : activeDefaultSort;

  const selectCategory = (cat: StatsCategory) => {
    setCategory(cat);
    const nextSubs = subModesFor(cat, isTeamMatchMode);
    const nextSub = nextSubs[0].id;
    setSubMode(nextSub);
    const spec = entity === "players" ? playerColumns(cat, nextSub) : teamColumns(cat, nextSub, isTeamMatchMode);
    setSortKey(spec.defaultSort);
    setSortAsc(!!spec.defaultAsc);
    setCatOpen(false);
    setPage(1);
  };

  const selectSubMode = (nextSub: SubMode) => {
    setSubMode(nextSub);
    const spec = entity === "players" ? playerColumns(category, nextSub) : teamColumns(category, nextSub, isTeamMatchMode);
    setSortKey(spec.defaultSort);
    setSortAsc(!!spec.defaultAsc);
    setPage(1);
  };

  const selectEntity = (next: StatsEntity) => {
    if (next === entity) return;
    setEntity(next);
    setSearch("");
    setPage(1);
    setClubFilter("all");
    setNationFilter("all");
    setConfedFilter("all");
    setMinPlayed(0);
    setMinMinutes(0);
    // Reset default sort cleanly for the newly selected entity mode
    const nextMatchMode =
      (next === "clubs" && !data?.is_international) || (next === "nations" && !!data?.is_international);
    const nextSubs = subModesFor(category, nextMatchMode);
    const nextSub = nextSubs.some((m) => m.id === subMode) ? subMode : nextSubs[0].id;
    setSubMode(nextSub);
    const spec = next === "players" ? playerColumns(category, nextSub) : teamColumns(category, nextSub, nextMatchMode);
    setSortKey(spec.defaultSort);
    setSortAsc(!!spec.defaultAsc);
  };

  const selectCompetition = (key: string) => {
    setCompKey(key);
    setCompOpen(false);
    setPage(1);
    setClubFilter("all");
    setNationFilter("all");
    setMinPlayed(0);
    setMinMinutes(0);
  };

  const toggleSort = (key: string) => {
    if (effectiveSortKey === key) {
      setSortAsc((a) => !a);
    } else {
      setSortKey(key);
      setSortAsc(key === "name" || (key === activeDefaultSort && activeDefaultAsc));
    }
    setPage(1);
  };

  // Grouped competitions for searchable dropdown
  const groupedComps = useMemo(() => {
    const list = data?.competitions ?? [];
    const q = compQuery.trim().toLowerCase();
    const filtered = list.filter(
      (c) =>
        !q ||
        c.name.toLowerCase().includes(q) ||
        c.short_name.toLowerCase().includes(q) ||
        c.nation_name.toLowerCase().includes(q) ||
        c.subtitle.toLowerCase().includes(q),
    );
    const buckets: Record<string, CompChoice[]> = {};
    for (const c of filtered) {
      if (c.group !== "overview" && c.group !== "friendly" && c.user_in) {
        (buckets.yours ??= []).push(c);
      }
      (buckets[c.group] ??= []).push(c);
    }
    return COMP_GROUP_ORDER.map((g) => ({ ...g, items: buckets[g.key] ?? [] })).filter((g) => g.items.length > 0);
  }, [data?.competitions, compQuery]);

  const selectedComp = useMemo(
    () => data?.competitions.find((c) => c.key === data.selected_key) ?? null,
    [data],
  );

  // Filter option lists derived from active dataset
  const playerClubOptions = useMemo(() => {
    const seen = new Map<string, string>();
    for (const p of data?.players ?? []) {
      if (p.club_id != null && !seen.has(String(p.club_id))) seen.set(String(p.club_id), p.club);
    }
    return Array.from(seen.entries()).sort((a, b) => a[1].localeCompare(b[1]));
  }, [data?.players]);

  const playerNationOptions = useMemo(() => {
    const seen = new Map<string, string>();
    for (const p of data?.players ?? []) {
      if (p.nation && !seen.has(p.nation)) seen.set(p.nation, p.nation_name || p.nation);
    }
    return Array.from(seen.entries()).sort((a, b) => a[1].localeCompare(b[1]));
  }, [data?.players]);

  const clubNationOptions = useMemo(() => {
    const seen = new Set<string>();
    for (const c of data?.clubs ?? []) {
      if (c.nation) seen.add(c.nation);
    }
    return Array.from(seen).sort();
  }, [data?.clubs]);

  // Active filter counter
  const activeFilterCount = useMemo(() => {
    if (entity === "players") {
      let n = 0;
      if (posFilter !== "all") n++;
      if (minMinutes > 0) n++;
      if (clubFilter !== "all") n++;
      if (nationFilter !== "all") n++;
      if (ageFilter !== "all") n++;
      if (onlyMyClub) n++;
      return n;
    }
    if (entity === "clubs") {
      let n = 0;
      if (nationFilter !== "all") n++;
      if (minPlayed > 0) n++;
      return n;
    }
    let n = 0;
    if (confedFilter !== "all") n++;
    if (minPlayed > 0) n++;
    return n;
  }, [entity, posFilter, minMinutes, clubFilter, nationFilter, ageFilter, onlyMyClub, minPlayed, confedFilter]);

  const resetFilters = () => {
    setPosFilter("all");
    setMinMinutes(0);
    setClubFilter("all");
    setNationFilter("all");
    setAgeFilter("all");
    setOnlyMyClub(false);
    setGkShowOutfield(false);
    setMinPlayed(0);
    setConfedFilter("all");
    setPage(1);
  };

  // Filtered + sorted rows
  const filteredPlayers = useMemo(() => {
    if (entity !== "players" || !data) return [];
    const q = search.trim().toLowerCase();
    const list = data.players.filter((p) => {
      if (category === "goalkeeping" && !gkShowOutfield && p.pos_group !== "GK" && p.shots_faced === 0) return false;
      if (posFilter !== "all" && p.pos_group !== posFilter) return false;
      if (minMinutes > 0 && p.minutes < minMinutes) return false;
      if (onlyMyClub && !p.is_user_club) return false;
      if (clubFilter !== "all" && String(p.club_id ?? "") !== clubFilter) return false;
      if (nationFilter !== "all" && p.nation !== nationFilter) return false;
      if (ageFilter === "u21" && p.age > 21) return false;
      if (ageFilter === "u23" && p.age > 23) return false;
      if (ageFilter === "prime" && (p.age < 24 || p.age > 29)) return false;
      if (ageFilter === "30plus" && p.age < 30) return false;
      if (q) {
        const match =
          p.name.toLowerCase().includes(q) ||
          p.club.toLowerCase().includes(q) ||
          p.club_code.toLowerCase().includes(q) ||
          p.nation_name.toLowerCase().includes(q) ||
          p.position.toLowerCase().includes(q);
        if (!match) return false;
      }
      return true;
    });

    const sortCol = playerColSpec.cols.find((c) => c.key === effectiveSortKey);
    return [...list].sort((a, b) => {
      if (effectiveSortKey === "name" || !sortCol) {
        const cmp = a.name.localeCompare(b.name);
        return sortAsc ? cmp : -cmp;
      }
      const va = sortCol.value(a, per90);
      const vb = sortCol.value(b, per90);
      const cmp = va === vb ? b.minutes - a.minutes || a.name.localeCompare(b.name) : va - vb;
      return sortAsc ? cmp : -cmp;
    });
  }, [
    entity,
    data,
    search,
    category,
    gkShowOutfield,
    posFilter,
    minMinutes,
    onlyMyClub,
    clubFilter,
    nationFilter,
    ageFilter,
    playerColSpec,
    effectiveSortKey,
    sortAsc,
    per90,
  ]);

  const filteredTeams = useMemo(() => {
    if (entity === "players" || !data) return [];
    const src = entity === "clubs" ? data.clubs : data.nations;
    const q = search.trim().toLowerCase();
    const list = src.filter((t) => {
      if (entity === "clubs" && nationFilter !== "all" && t.nation !== nationFilter) return false;
      if (entity === "nations" && confedFilter !== "all" && t.confed !== confedFilter) return false;
      if (minPlayed > 0) {
        const count = isTeamMatchMode ? t.played : t.players_count;
        if (count < minPlayed) return false;
      }
      if (q) {
        const match =
          t.name.toLowerCase().includes(q) ||
          t.code.toLowerCase().includes(q) ||
          t.subtitle.toLowerCase().includes(q) ||
          t.confed.toLowerCase().includes(q);
        if (!match) return false;
      }
      return true;
    });

    const sortCol = teamColSpec.cols.find((c) => c.key === effectiveSortKey);
    return [...list].sort((a, b) => {
      if (effectiveSortKey === "name" || !sortCol) {
        const cmp = a.name.localeCompare(b.name);
        return sortAsc ? cmp : -cmp;
      }
      const va = sortCol.value(a, per90);
      const vb = sortCol.value(b, per90);
      const cmp = va === vb ? a.name.localeCompare(b.name) : va - vb;
      return sortAsc ? cmp : -cmp;
    });
  }, [
    entity,
    data,
    search,
    nationFilter,
    confedFilter,
    minPlayed,
    isTeamMatchMode,
    teamColSpec,
    effectiveSortKey,
    sortAsc,
    per90,
  ]);

  const totalRows = entity === "players" ? filteredPlayers.length : filteredTeams.length;
  const totalPages = Math.max(1, Math.ceil(totalRows / pageSize));
  const safePage = Math.min(page, totalPages);
  const startIdx = (safePage - 1) * pageSize;
  const pagePlayers = entity === "players" ? filteredPlayers.slice(startIdx, startIdx + pageSize) : [];
  const pageTeams = entity !== "players" ? filteredTeams.slice(startIdx, startIdx + pageSize) : [];

  const perLabel = isTeamMatchMode ? "PER MATCH" : "PER 90";
  const searchPlaceholder =
    entity === "players"
      ? data?.is_international
        ? "Search by player or nation"
        : "Search by player or club"
      : entity === "clubs"
        ? "Search by club"
        : "Search by nation";

  const userLeagueKey = `comp:${header.competition_id}`;
  const activeCatLabel = CATEGORIES.find((c) => c.id === category)?.label ?? "Attacking";

  // Helper to build compact page number buttons
  const pageButtons = useMemo(() => {
    if (totalPages <= 7) return Array.from({ length: totalPages }, (_, i) => i + 1);
    const set = new Set<number>([1, totalPages, safePage, safePage - 1, safePage + 1]);
    return Array.from(set)
      .filter((n) => n >= 1 && n <= totalPages)
      .sort((a, b) => a - b);
  }, [totalPages, safePage]);

  const renderSortIcon = (key: string) => {
    const active = effectiveSortKey === key;
    return (
      <span className="ca-sort-ico" aria-hidden>
        {active ? (sortAsc ? "↑" : "↓") : "⇅"}
      </span>
    );
  };

  const diffClass = (val: number, col: { diff?: boolean; invertDiff?: boolean }) => {
    if (!col.diff || Math.abs(val) < 0.005) return "";
    const good = col.invertDiff ? val < 0 : val > 0;
    return good ? "ca-diff-pos" : "ca-diff-neg";
  };

  return (
    <div className="ca-root">
      <div className="ca-surface">
        {loading && <div className="ca-loading-bar" aria-hidden />}

        {/* Row 1: PLAYERS / CLUBS / NATIONS tabs + Competition Dropdown + Search */}
        <div className="ca-top-bar">
          <div className="ca-entity-tabs" role="tablist" aria-label="Statistics entity">
            {(
              [
                ["players", "Players"],
                ["clubs", "Clubs"],
                ["nations", "Nations"],
              ] as [StatsEntity, string][]
            ).map(([k, label]) => (
              <button
                key={k}
                type="button"
                role="tab"
                aria-selected={entity === k}
                className={`ca-entity-tab ${entity === k ? "active" : ""}`}
                onClick={() => selectEntity(k)}
              >
                <span>{label}</span>
                {entity === k && !loading && <span className="ca-entity-count">{totalRows}</span>}
              </button>
            ))}
          </div>

          <div className="ca-top-right">
            {/* Competition Selector Dropdown */}
            <div className="ca-comp-wrap" ref={compWrapRef}>
              <button
                type="button"
                className={`ca-comp-trigger ${compOpen ? "open" : ""}`}
                aria-haspopup="listbox"
                aria-expanded={compOpen}
                onClick={() => setCompOpen((o) => !o)}
                data-tip="Select any league, domestic cup, continental competition or international tournament"
              >
                <CompEmblem comp={selectedComp} size={18} />
                <span className="ca-comp-trigger-text">
                  <span className="ca-comp-trigger-name">{data?.selected_name ?? header.competition}</span>
                  <span className="ca-comp-trigger-sub">
                    {data
                      ? `${data.season_label} · ${data.matches_played} ${data.matches_played === 1 ? "match" : "matches"}`
                      : "Loading competitions…"}
                  </span>
                </span>
                <span className={`ca-chevron ${compOpen ? "open" : ""}`} aria-hidden>
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M6 9l6 6 6-6" />
                  </svg>
                </span>
              </button>

              {compOpen && (
                <div className="ca-comp-menu" role="listbox" aria-label="Select competition">
                  <div className="ca-comp-search-box">
                    <input
                      ref={compSearchRef}
                      type="search"
                      className="ca-comp-search"
                      placeholder="Filter leagues, cups & tournaments…"
                      value={compQuery}
                      onChange={(e) => setCompQuery(e.target.value)}
                    />
                  </div>
                  <div className="ca-comp-list">
                    {groupedComps.length === 0 ? (
                      <div className="ca-empty" style={{ padding: "20px 12px" }}>
                        <p>No competitions match "{compQuery}".</p>
                      </div>
                    ) : (
                      groupedComps.map((grp) => (
                        <div key={grp.key}>
                          <div className="ca-comp-group-label">{grp.label}</div>
                          {grp.items.map((c) => {
                            const active = data?.selected_key === c.key;
                            return (
                              <button
                                key={`${grp.key}-${c.key}`}
                                type="button"
                                role="option"
                                aria-selected={active}
                                className={`ca-comp-opt ${active ? "active" : ""}`}
                                onClick={() => selectCompetition(c.key)}
                              >
                                <CompEmblem comp={c} size={18} />
                                <span className="ca-comp-opt-main">
                                  <span className="ca-comp-opt-name">{c.name}</span>
                                  <span className="ca-comp-opt-sub">{c.subtitle}</span>
                                </span>
                                <span className="ca-comp-opt-meta">
                                  {c.user_in && grp.key !== "yours" && c.group !== "overview" && (
                                    <span className="ca-comp-tag-you">Active</span>
                                  )}
                                  <span>{c.matches_played > 0 ? `${c.matches_played}` : "—"}</span>
                                  {active && <span className="ca-comp-check">✓</span>}
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      ))
                    )}
                  </div>
                </div>
              )}
            </div>

            {/* Search Input */}
            <div className="ca-search-box">
              <input
                type="text"
                className="ca-search-input"
                placeholder={searchPlaceholder}
                aria-label={searchPlaceholder}
                value={search}
                onChange={(e) => {
                  setSearch(e.target.value);
                  setPage(1);
                }}
              />
              {search ? (
                <button
                  type="button"
                  className="ca-search-clear"
                  aria-label="Clear search"
                  onClick={() => {
                    setSearch("");
                    setPage(1);
                  }}
                >
                  ×
                </button>
              ) : (
                <span className="ca-search-ico" aria-hidden>
                  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <circle cx="11" cy="11" r="7" />
                    <path d="M20 20l-3.5-3.5" />
                  </svg>
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Row 2: Category Dropdown + Sub-mode Pills + Per 90 Toggle */}
        <div className="ca-controls-bar">
          <div className="ca-controls-left">
            {/* Stat Category Dropdown */}
            <div className="ca-cat-wrap" ref={catWrapRef}>
              <button
                type="button"
                className={`ca-cat-trigger ${catOpen ? "open" : ""}`}
                aria-haspopup="listbox"
                aria-expanded={catOpen}
                onClick={() => setCatOpen((o) => !o)}
              >
                <span className="ca-cat-trigger-label">{activeCatLabel}</span>
                <span className="ca-cat-trigger-chev" aria-hidden>
                  <span className={`ca-chevron ${catOpen ? "open" : ""}`}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
                      <path d="M6 9l6 6 6-6" />
                    </svg>
                  </span>
                </span>
              </button>

              {catOpen && (
                <div className="ca-cat-menu" role="listbox" aria-label="Statistics category">
                  {CATEGORIES.map((c) => {
                    const active = c.id === category;
                    return (
                      <button
                        key={c.id}
                        type="button"
                        role="option"
                        aria-selected={active}
                        className={`ca-cat-opt ${active ? "active" : ""}`}
                        onClick={() => selectCategory(c.id)}
                      >
                        <span>{c.label}</span>
                        {active && <span className="ca-comp-check">✓</span>}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Sub-Mode Pills */}
            <div className="ca-pills" role="group" aria-label="Metric split">
              {availableSubModes.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  className={`ca-pill ${activeSubMode === m.id ? "active" : ""}`}
                  aria-pressed={activeSubMode === m.id}
                  onClick={() => selectSubMode(m.id)}
                >
                  {m.label}
                </button>
              ))}
            </div>
          </div>

          <div className="ca-controls-right">
            <button
              type="button"
              role="switch"
              aria-checked={per90}
              className={`ca-switch-btn ${per90 ? "on" : ""}`}
              onClick={() => setPer90((v) => !v)}
              data-tip={isTeamMatchMode ? "Normalise totals per match played" : "Normalise totals per 90 minutes played"}
            >
              <span className="ca-switch-track" aria-hidden />
              <span className="ca-switch-label">{perLabel}</span>
            </button>
          </div>
        </div>

        {/* Row 3: Filter Button + Context Mode Pill + Footnote */}
        <div className="ca-meta-bar">
          <div className="ca-meta-left">
            <button
              type="button"
              className={`ca-filter-btn ${filtersOpen ? "open" : ""} ${activeFilterCount > 0 ? "has-filters" : ""}`}
              aria-expanded={filtersOpen}
              onClick={() => setFiltersOpen((o) => !o)}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" aria-hidden>
                <path d="M4 6h16M4 12h16M4 18h16" />
                <circle cx="9" cy="6" r="2" fill="currentColor" />
                <circle cx="15" cy="12" r="2" fill="currentColor" />
                <circle cx="11" cy="18" r="2" fill="currentColor" />
              </svg>
              <span>
                {entity === "players" ? "Filter Players" : entity === "clubs" ? "Filter Clubs" : "Filter Nations"}
              </span>
              {activeFilterCount > 0 && <span className="ca-filter-badge">{activeFilterCount}</span>}
            </button>

            {activeFilterCount > 0 && (
              <button type="button" className="ca-reset-link" onClick={resetFilters}>
                Reset
              </button>
            )}

            {/* Clear context & 1-click jump when viewing cross-scope breakdown */}
            {data && entity === "nations" && data.nations_mode === "nationality_breakdown" && (
              <span className="ca-mode-banner">
                <span>Player nationalities in {data.selected_name}</span>
                <button type="button" className="ca-mode-switch" onClick={() => selectCompetition("all_intl")}>
                  View National Teams →
                </button>
              </span>
            )}
            {data && entity === "clubs" && data.clubs_mode === "club_representation" && (
              <span className="ca-mode-banner">
                <span>Club representation in {data.selected_name}</span>
                <button type="button" className="ca-mode-switch" onClick={() => selectCompetition(userLeagueKey)}>
                  View Club League →
                </button>
              </span>
            )}
          </div>

          <span className="ca-footnote">{footnoteFor(category, activeSubMode)}</span>
        </div>

        {/* Collapsible Filter Drawer */}
        {filtersOpen && (
          <div className="ca-filter-drawer">
            {entity === "players" && (
              <>
                <div className="ca-filter-group">
                  <span className="ca-filter-lbl">Pos</span>
                  {["all", "GK", "DEF", "MID", "FWD"].map((p) => (
                    <button
                      key={p}
                      type="button"
                      className={`ca-fchip ${posFilter === p ? "active" : ""}`}
                      onClick={() => {
                        setPosFilter(p);
                        setPage(1);
                      }}
                    >
                      {p === "all" ? "All" : p}
                    </button>
                  ))}
                </div>

                <div className="ca-filter-group">
                  <span className="ca-filter-lbl">Min Mins</span>
                  {[0, 90, 270, 450, 900].map((m) => (
                    <button
                      key={m}
                      type="button"
                      className={`ca-fchip ${minMinutes === m ? "active" : ""}`}
                      onClick={() => {
                        setMinMinutes(m);
                        setPage(1);
                      }}
                    >
                      {m === 0 ? "Any" : `${m}'+`}
                    </button>
                  ))}
                </div>

                <div className="ca-filter-group">
                  <span className="ca-filter-lbl">Age</span>
                  {(
                    [
                      ["all", "All"],
                      ["u21", "U21"],
                      ["u23", "U23"],
                      ["prime", "24–29"],
                      ["30plus", "30+"],
                    ] as [string, string][]
                  ).map(([k, lbl]) => (
                    <button
                      key={k}
                      type="button"
                      className={`ca-fchip ${ageFilter === k ? "active" : ""}`}
                      onClick={() => {
                        setAgeFilter(k);
                        setPage(1);
                      }}
                    >
                      {lbl}
                    </button>
                  ))}
                </div>

                {playerClubOptions.length > 1 && (
                  <div className="ca-filter-group">
                    <span className="ca-filter-lbl">Club</span>
                    <select
                      className="ca-fselect"
                      aria-label="Filter by club"
                      value={clubFilter}
                      onChange={(e) => {
                        setClubFilter(e.target.value);
                        setOnlyMyClub(false);
                        setPage(1);
                      }}
                    >
                      <option value="all">All Clubs ({playerClubOptions.length})</option>
                      {playerClubOptions.map(([id, name]) => (
                        <option key={id} value={id}>
                          {name}
                        </option>
                      ))}
                    </select>
                  </div>
                )}

                {playerNationOptions.length > 1 && (
                  <div className="ca-filter-group">
                    <span className="ca-filter-lbl">Nation</span>
                    <select
                      className="ca-fselect"
                      aria-label="Filter by nationality"
                      value={nationFilter}
                      onChange={(e) => {
                        setNationFilter(e.target.value);
                        setPage(1);
                      }}
                    >
                      <option value="all">All Nations ({playerNationOptions.length})</option>
                      {playerNationOptions.map(([code, name]) => (
                        <option key={code} value={code}>
                          {name}
                        </option>
                      ))}
                    </select>
                  </div>
                )}

                <div className="ca-filter-group">
                  <button
                    type="button"
                    className={`ca-fchip ${onlyMyClub ? "active" : ""}`}
                    onClick={() => {
                      setOnlyMyClub((v) => !v);
                      setClubFilter("all");
                      setPage(1);
                    }}
                  >
                    My Club Only
                  </button>
                  {category === "goalkeeping" && (
                    <button
                      type="button"
                      className={`ca-fchip ${gkShowOutfield ? "active" : ""}`}
                      onClick={() => {
                        setGkShowOutfield((v) => !v);
                        setPage(1);
                      }}
                    >
                      Include Outfield
                    </button>
                  )}
                </div>
              </>
            )}

            {entity === "clubs" && (
              <>
                {clubNationOptions.length > 1 && (
                  <div className="ca-filter-group">
                    <span className="ca-filter-lbl">Nation</span>
                    <select
                      className="ca-fselect"
                      aria-label="Filter clubs by nation"
                      value={nationFilter}
                      onChange={(e) => {
                        setNationFilter(e.target.value);
                        setPage(1);
                      }}
                    >
                      <option value="all">All Nations ({clubNationOptions.length})</option>
                      {clubNationOptions.map((code) => (
                        <option key={code} value={code}>
                          {code}
                        </option>
                      ))}
                    </select>
                  </div>
                )}
                <div className="ca-filter-group">
                  <span className="ca-filter-lbl">{isTeamMatchMode ? "Min Played" : "Min Players"}</span>
                  {[0, 3, 5, 10].map((n) => (
                    <button
                      key={n}
                      type="button"
                      className={`ca-fchip ${minPlayed === n ? "active" : ""}`}
                      onClick={() => {
                        setMinPlayed(n);
                        setPage(1);
                      }}
                    >
                      {n === 0 ? "Any" : `${n}+`}
                    </button>
                  ))}
                </div>
              </>
            )}

            {entity === "nations" && (
              <>
                <div className="ca-filter-group">
                  <span className="ca-filter-lbl">Confed</span>
                  <button
                    type="button"
                    className={`ca-fchip ${confedFilter === "all" ? "active" : ""}`}
                    onClick={() => {
                      setConfedFilter("all");
                      setPage(1);
                    }}
                  >
                    All
                  </button>
                  {CONFED_OPTIONS.map((cf) => (
                    <button
                      key={cf}
                      type="button"
                      className={`ca-fchip ${confedFilter === cf ? "active" : ""}`}
                      onClick={() => {
                        setConfedFilter(cf);
                        setPage(1);
                      }}
                    >
                      {cf}
                    </button>
                  ))}
                </div>
                <div className="ca-filter-group">
                  <span className="ca-filter-lbl">{isTeamMatchMode ? "Min Played" : "Min Players"}</span>
                  {[0, 2, 5, 10].map((n) => (
                    <button
                      key={n}
                      type="button"
                      className={`ca-fchip ${minPlayed === n ? "active" : ""}`}
                      onClick={() => {
                        setMinPlayed(n);
                        setPage(1);
                      }}
                    >
                      {n === 0 ? "Any" : `${n}+`}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        )}

        {/* Row 4: Data Table / Empty / Error */}
        {error ? (
          <div className="ca-empty">
            <strong>Unable to load competition statistics</strong>
            <p className="error">{error}</p>
          </div>
        ) : !data && loading ? (
          <div className="ca-empty">
            <strong>Loading statistics…</strong>
            <p>Aggregating match telemetry across competitions.</p>
          </div>
        ) : totalRows === 0 ? (
          <div className="ca-empty">
            <strong>
              {data && data.matches_played === 0
                ? `No matches played yet in ${data.selected_name}`
                : "No matching records"}
            </strong>
            <p>
              {data && data.matches_played === 0
                ? "Advance through matchdays or choose another league, cup or international competition from the dropdown above."
                : "Try clearing your search query or adjusting the active filters."}
            </p>
            {(search || activeFilterCount > 0) && (
              <button
                type="button"
                className="ca-pill active"
                style={{ marginTop: 6 }}
                onClick={() => {
                  setSearch("");
                  resetFilters();
                }}
              >
                Clear search & filters
              </button>
            )}
          </div>
        ) : (
          <>
            <div className="ca-table-wrap">
              <table className="ca-table">
                <thead>
                  <tr>
                    <th
                      className={`ca-col-sticky ${effectiveSortKey === "name" ? "sorted" : ""}`}
                      onClick={() => toggleSort("name")}
                    >
                      <span className="ca-th-inner">
                        <span>{entity === "players" ? "NAME" : entity === "clubs" ? "CLUB" : "NATION"}</span>
                        {renderSortIcon("name")}
                      </span>
                    </th>
                    {(entity === "players" ? playerColSpec.cols : teamColSpec.cols).map((col) => (
                      <th
                        key={col.key}
                        className={`num ${effectiveSortKey === col.key ? "sorted" : ""}`}
                        data-tip={col.tip}
                        onClick={() => toggleSort(col.key)}
                      >
                        <span className="ca-th-inner">
                          {renderSortIcon(col.key)}
                          <span>{col.label}</span>
                        </span>
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {entity === "players"
                    ? pagePlayers.map((p, idx) => (
                        <tr key={p.player_id} className={p.is_user_club ? "mine" : undefined}>
                          <td className="ca-col-sticky">
                            <div className="ca-id-cell">
                              <span className="ca-rank-num">{startIdx + idx + 1}</span>
                              <span className="ca-id-emblem">
                                {data?.is_international ? (
                                  <Flag code={p.nation} size={18} />
                                ) : p.kit ? (
                                  <Crest
                                    club={p.club_id ?? undefined}
                                    seed={p.kit.crest}
                                    primary={p.kit.primary}
                                    secondary={p.kit.secondary}
                                    code={p.kit.code}
                                    size={20}
                                  />
                                ) : (
                                  <Flag code={p.nation} size={16} />
                                )}
                              </span>
                              <span className="ca-id-name-wrap">
                                <PlayerLink id={p.player_id} name={p.name} />
                                <span className="ca-pos-tag">{p.position}</span>
                                <span className="ca-id-sub">
                                  {data?.is_international ? p.nation : p.club_code}
                                </span>
                              </span>
                            </div>
                          </td>
                          {playerColSpec.cols.map((col) => {
                            const v = col.value(p, per90);
                            const fmt = per90 && col.perFmt ? col.perFmt : col.fmt;
                            return (
                              <td
                                key={col.key}
                                className={`num ${effectiveSortKey === col.key ? "sorted-cell" : ""} ${diffClass(v, col)}`}
                              >
                                {formatVal(v, fmt)}
                              </td>
                            );
                          })}
                        </tr>
                      ))
                    : pageTeams.map((t, idx) => (
                        <tr key={t.club_id ?? t.code} className={t.is_user ? "mine" : undefined}>
                          <td className="ca-col-sticky">
                            <div className="ca-id-cell">
                              <span className="ca-rank-num">{startIdx + idx + 1}</span>
                              <span className="ca-id-emblem">
                                {entity === "clubs" && t.kit ? (
                                  <Crest
                                    club={t.club_id ?? undefined}
                                    seed={t.kit.crest}
                                    primary={t.kit.primary}
                                    secondary={t.kit.secondary}
                                    code={t.kit.code}
                                    size={20}
                                  />
                                ) : (
                                  <Flag code={t.code} size={18} />
                                )}
                              </span>
                              <span className="ca-id-name-wrap">
                                {entity === "clubs" && t.club_id != null ? (
                                  <ClubLink id={t.club_id} name={t.name} />
                                ) : (
                                  <NationLink code={t.code} name={t.name} flag={false} />
                                )}
                                {entity === "nations" && t.rank != null && (
                                  <span className="ca-id-sub">#{t.rank}</span>
                                )}
                                {entity === "clubs" && t.nation && data?.selected_kind !== "league" && (
                                  <span className="ca-id-sub">{t.nation}</span>
                                )}
                              </span>
                            </div>
                          </td>
                          {teamColSpec.cols.map((col) => {
                            const v = col.value(t, per90);
                            const fmt = per90 && col.perFmt ? col.perFmt : col.fmt;
                            return (
                              <td
                                key={col.key}
                                className={`num ${effectiveSortKey === col.key ? "sorted-cell" : ""} ${diffClass(v, col)}`}
                              >
                                {formatVal(v, fmt)}
                              </td>
                            );
                          })}
                        </tr>
                      ))}
                </tbody>
              </table>
            </div>

            {/* Pagination Footer */}
            <div className="ca-footer">
              <span className="ca-footer-info">
                Showing {startIdx + 1}–{Math.min(startIdx + pageSize, totalRows)} of {totalRows}{" "}
                {entity === "players" ? "players" : entity === "clubs" ? "clubs" : "nations"}
                {per90 ? ` · ${perLabel}` : ""}
              </span>

              <div className="ca-footer-right">
                <select
                  className="ca-fselect"
                  aria-label="Rows per page"
                  value={pageSize}
                  onChange={(e) => {
                    setPageSize(Number(e.target.value));
                    setPage(1);
                  }}
                >
                  <option value={25}>25 / page</option>
                  <option value={50}>50 / page</option>
                  <option value={100}>100 / page</option>
                </select>

                {totalPages > 1 && (
                  <div className="ca-pager" role="navigation" aria-label="Pagination">
                    <button
                      type="button"
                      className="ca-page-btn"
                      disabled={safePage <= 1}
                      onClick={() => setPage((p) => Math.max(1, p - 1))}
                      aria-label="Previous page"
                    >
                      ‹
                    </button>
                    {pageButtons.map((n, i) => {
                      const prev = pageButtons[i - 1];
                      const gap = prev !== undefined && n - prev > 1;
                      return (
                        <span key={n} style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                          {gap && <span className="muted small">…</span>}
                          <button
                            type="button"
                            className={`ca-page-btn ${safePage === n ? "active" : ""}`}
                            onClick={() => setPage(n)}
                          >
                            {n}
                          </button>
                        </span>
                      );
                    })}
                    <button
                      type="button"
                      className="ca-page-btn"
                      disabled={safePage >= totalPages}
                      onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
                      aria-label="Next page"
                    >
                      ›
                    </button>
                  </div>
                )}
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
