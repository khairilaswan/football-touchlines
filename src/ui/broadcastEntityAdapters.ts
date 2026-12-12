import type {
  ClubDetail,
  CompetitionDetail,
  Id,
  LeaguePlayerLine,
  LeagueStats,
  PlayerProfile,
  Position,
  TableRowView,
} from "../types";
import type { ClubPage, ClubPlayer } from "../recruitment/types";
import { money, ordinal } from "../api";
import { positionGroupTone, reputationLabel, scoreToHalfStars } from "./broadcastHeaderHelpers";

const SHORT_MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** Formats an ISO date ("2029-06-30") as "30 Jun 2029" without weekday clutter. */
export function formatShortDate(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso.trim());
  if (!m) return iso;
  const year = Number(m[1]);
  const month = Number(m[2]);
  const day = Number(m[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31) return iso;
  return `${day} ${SHORT_MONTHS[month - 1]} ${year}`;
}

export interface ClubHeaderComputed {
  managerName: string;
  captainName: string;
  captainId: Id | null;
  reputationScore: number;
  reputationWord: string;
  reputationStars: number;
  transferBudgetText: string;
  transferSubtext: string;
  wageBudgetText: string;
  wageSubtext: string;
  predictedFinishText: string;
  predictedSubtext: string;
  formPips: ("W" | "D" | "L")[];
  kickerItems: string[];
  compCode: string;
  fedCode: string;
}

export interface CompetitionLeaderSlot {
  name: string;
  playerId: Id | null;
  subtext: string;
}

export interface CompetitionBestTeamSlot {
  name: string;
  clubId: Id | null;
  nationCode: string | null;
  subtext: string;
}

export interface CompetitionHeaderComputed {
  plateLabel: string;
  plateTone: "accent" | "cyan" | "gold";
  trophyVariant: "league" | "continental" | "cup";
  kickerItems: string[];
  code: string;
  fedCode: string;
  teamsText: string | null;
  bestGk: CompetitionLeaderSlot;
  bestDef: CompetitionLeaderSlot;
  bestMid: CompetitionLeaderSlot;
  bestFwd: CompetitionLeaderSlot;
  bestTeam: CompetitionBestTeamSlot;
  reputationScore: number;
  reputationStars: number;
}

export interface PlayerHeaderComputed {
  plateLabel: string;
  plateTone: ReturnType<typeof positionGroupTone>;
  kickerItems: string[];
  fullName: string;
  shirtNumber: number | null;
  appearanceValue: string;
  appearanceSubtext: string;
  goalAssistValue: string;
  goalAssistSubtext: string;
  estCostValue: string;
  estCostSubtext: string;
  contractValue: string;
  contractSubtext: string;
  reputationLabelText: string;
  reputationStars: number;
  statusTag: string | null;
}

/** Shortens a long competition or club name into a 3-4 char emblem code. */
export function deriveCompCode(title: string, nation?: string): string {
  const words = title
    .replace(/[^a-zA-Z0-9\s]/g, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (words.length >= 2) {
    const initials = words.map((w) => w[0]).join("").toUpperCase();
    if (initials.length >= 2 && initials.length <= 4) return initials;
  }
  const cleanNation = (nation ?? "").replace(/[^a-zA-Z]/g, "").toUpperCase();
  if (cleanNation.length >= 3) return `${cleanNation.slice(0, 3)}1`;
  return (words[0] ?? "LGE").slice(0, 4).toUpperCase();
}

/** Formats a federation seal code (e.g. ENG -> FA, ESP -> RFEF, EUR -> UEF). */
export function deriveFederationCode(nation?: string | null): string {
  const code = (nation ?? "").trim().toUpperCase();
  const map: Record<string, string> = {
    ENG: "FA",
    ESP: "RFEF",
    GER: "DFB",
    ITA: "FIGC",
    FRA: "FFF",
    POR: "FPF",
    NED: "KNVB",
    SCO: "SFA",
    BEL: "RBFA",
    TUR: "TFF",
    BRA: "CBF",
    ARG: "AFA",
    EUR: "UEF",
    INT: "FIFA",
  };
  return map[code] ?? (code.slice(0, 4) || "FA");
}

/**
 * Picks the club captain from a squad list.
 * Prefers an explicit captainId (from tactics.takers.captain) if present;
 * otherwise deterministically chooses the most established senior leader.
 */
export function deriveClubCaptain(
  squad: ReadonlyArray<{
    id: Id;
    name: string;
    age: number;
    apps?: number;
    ability?: number;
  }>,
  preferredCaptainId?: Id | null,
): { id: Id | null; name: string } {
  if (squad.length === 0) return { id: null, name: "Unassigned" };
  if (preferredCaptainId != null) {
    const exact = squad.find((p) => p.id === preferredCaptainId);
    if (exact) return { id: exact.id, name: exact.name };
  }
  const ranked = [...squad].sort((a, b) => {
    const aSenior = a.age >= 24 ? 1 : 0;
    const bSenior = b.age >= 24 ? 1 : 0;
    if (bSenior !== aSenior) return bSenior - aSenior;
    const appsDiff = (b.apps ?? 0) - (a.apps ?? 0);
    if (appsDiff !== 0) return appsDiff;
    const abDiff = (b.ability ?? 0) - (a.ability ?? 0);
    if (abDiff !== 0) return abDiff;
    return b.age - a.age || a.id - b.id;
  });
  return { id: ranked[0].id, name: ranked[0].name };
}

/** Builds V4 Club Broadcast Header data from a live career ClubPage. */
export function buildClubHeaderData(
  page: ClubPage,
  preferredCaptainId?: Id | null,
): ClubHeaderComputed {
  const { club, standing } = page;
  const managerName = page.manager ? page.manager[1] : page.own ? "You" : "Vacant";
  const captain = deriveClubCaptain(page.squad as ClubPlayer[], preferredCaptainId);

  const formPips = (standing?.form ?? "")
    .toUpperCase()
    .split("")
    .filter((c): c is "W" | "D" | "L" => c === "W" || c === "D" || c === "L")
    .slice(-5);

  const transferBudgetText = page.finances
    ? money(page.finances.transfer_budget)
    : page.finance_word;
  const transferSubtext = page.finances
    ? `Balance ${money(page.finances.balance)}`
    : `Squad value ${money(page.squad_value)}`;

  const wageBudgetText = page.finances
    ? `${money(page.finances.wage_budget_weekly)} / wk`
    : `${money(page.wage_bill_weekly)} / wk`;
  const wageSubtext = `Average age ${page.average_age.toFixed(1)}`;

  const predictedFinishText = page.expected_position
    ? ordinal(page.expected_position)
    : standing
      ? ordinal(standing.position)
      : `Tier ${club.tier}`;
  const predictedSubtext = standing
    ? `of ${standing.of} clubs${standing.played > 0 ? ` · Now ${ordinal(standing.position)}` : ""}`
    : page.competition;

  const kickerItems = [
    club.nickname ? club.nickname.toUpperCase() : null,
    `FOUNDED ${club.founded}`,
  ].filter((x): x is string => Boolean(x));

  return {
    managerName,
    captainName: captain.name,
    captainId: captain.id,
    reputationScore: club.reputation,
    reputationWord: page.reputation_word || reputationLabel(club.reputation),
    reputationStars: scoreToHalfStars(club.reputation, 100),
    transferBudgetText,
    transferSubtext,
    wageBudgetText,
    wageSubtext,
    predictedFinishText,
    predictedSubtext,
    formPips,
    kickerItems,
    compCode: deriveCompCode(page.competition, club.nation),
    fedCode: deriveFederationCode(club.nation),
  };
}

/** Builds V4 Club Broadcast Header data from WorldScreen ClubDetail. */
export function buildClubViewHeaderData(detail: ClubDetail): ClubHeaderComputed {
  const { club } = detail;
  const mgr = detail.staff.find((s) => /manager/i.test(s.role) && !/assistant/i.test(s.role));
  const captain = deriveClubCaptain(detail.squad);
  const avgAge =
    detail.squad.length > 0
      ? detail.squad.reduce((sum, p) => sum + p.age, 0) / detail.squad.length
      : 0;

  return {
    managerName: mgr ? mgr.name : "Vacant",
    captainName: captain.name,
    captainId: captain.id,
    reputationScore: club.reputation,
    reputationWord: reputationLabel(club.reputation),
    reputationStars: scoreToHalfStars(club.reputation, 100),
    transferBudgetText: money(club.finances.transfer_budget),
    transferSubtext: `Balance ${money(club.finances.balance)}`,
    wageBudgetText: `${money(club.finances.wage_budget_weekly)} / wk`,
    wageSubtext: avgAge > 0 ? `Average age ${avgAge.toFixed(1)}` : `Wage bill ${money(detail.wage_bill_weekly)} / wk`,
    predictedFinishText: `Tier ${club.tier}`,
    predictedSubtext: detail.competition,
    formPips: [],
    kickerItems: [
      club.nickname ? club.nickname.toUpperCase() : null,
      `FOUNDED ${club.founded}`,
    ].filter((x): x is string => Boolean(x)),
    compCode: deriveCompCode(detail.competition, club.nation),
    fedCode: deriveFederationCode(club.nation),
  };
}

function positionBucket(pos: Position): "gk" | "def" | "mid" | "fwd" {
  if (pos === "GK") return "gk";
  if (pos === "LB" || pos === "CB" || pos === "RB") return "def";
  if (pos === "ST") return "fwd";
  return "mid";
}

function pickTopPlayer(
  players: LeaguePlayerLine[],
  bucket: "gk" | "def" | "mid" | "fwd",
): LeaguePlayerLine | null {
  const candidates = players.filter((p) => positionBucket(p.position) === bucket && p.apps > 0);
  if (candidates.length === 0) return null;
  const maxApps = Math.max(...candidates.map((p) => p.apps));
  const minApps = maxApps >= 6 ? Math.max(2, Math.floor(maxApps / 3)) : 1;
  const eligible = candidates.filter((p) => p.apps >= minApps);
  const pool = eligible.length > 0 ? eligible : candidates;

  return [...pool].sort((a, b) => {
    if (bucket === "fwd") {
      if (b.goals !== a.goals) return b.goals - a.goals;
      return (b.average_rating ?? 0) - (a.average_rating ?? 0) || b.assists - a.assists;
    }
    if (bucket === "gk") {
      const rDiff = (b.average_rating ?? 0) - (a.average_rating ?? 0);
      if (Math.abs(rDiff) >= 0.15) return rDiff;
      if (b.clean_sheets !== a.clean_sheets) return b.clean_sheets - a.clean_sheets;
      return rDiff || b.apps - a.apps;
    }
    const rDiff = (b.average_rating ?? 0) - (a.average_rating ?? 0);
    if (Math.abs(rDiff) > 0.005) return rDiff;
    return b.goals + b.assists - (a.goals + a.assists) || b.apps - a.apps;
  })[0];
}

/** Derives a 0..200 competition reputation score and 5-star count from CompetitionDetail. */
export function deriveCompetitionReputation(detail: CompetitionDetail): {
  score: number;
  stars: number;
} {
  for (const [k, v] of detail.rules) {
    if (/reputation/i.test(k)) {
      const n = Number(v.replace(/[^0-9.]/g, ""));
      if (Number.isFinite(n) && n > 0) {
        const scale = n <= 100 ? 100 : 200;
        const normalized200 = n <= 100 ? Math.round(n * 2) : Math.round(n);
        return { score: normalized200, stars: scoreToHalfStars(n, scale) };
      }
    }
  }
  if (detail.kind === "continental") {
    const level = detail.cup?.level ?? 1;
    const score = level === 1 ? 196 : level === 2 ? 178 : 162;
    return { score, stars: scoreToHalfStars(score, 200) };
  }
  if (detail.kind === "international") {
    const isGlobal = /globe|world/i.test(detail.title);
    const score = isGlobal ? 200 : 188;
    return { score, stars: scoreToHalfStars(score, 200) };
  }
  if (detail.kind === "cup") {
    const score = 166;
    return { score, stars: scoreToHalfStars(score, 200) };
  }
  const text = `${detail.title} ${detail.subtitle} ${detail.rules.map((r) => r.join(" ")).join(" ")}`;
  if (/tier\s*2|second|championship|2\./i.test(text)) {
    return { score: 152, stars: scoreToHalfStars(152, 200) };
  }
  if (/tier\s*3|third|league\s*one/i.test(text)) {
    return { score: 128, stars: scoreToHalfStars(128, 200) };
  }
  if (/tier\s*4|fourth|league\s*two/i.test(text)) {
    return { score: 108, stars: scoreToHalfStars(108, 200) };
  }
  const teamCount = detail.table?.rows.length ?? 20;
  const score = teamCount >= 18 ? 182 : 168;
  return { score, stars: scoreToHalfStars(score, 200) };
}

function formatBestTeamFromRow(row: TableRowView): CompetitionBestTeamSlot {
  const gd = row.goal_difference > 0 ? `+${row.goal_difference}` : String(row.goal_difference);
  return {
    name: row.club,
    clubId: row.club_id,
    nationCode: null,
    subtext: row.played > 0 ? `${row.points} pts · ${gd} GD` : `${row.played} played`,
  };
}

export type CompetitionLeaderMode = "ovr" | "form";

function pickTopByOvr(
  detail: CompetitionDetail,
  players: LeaguePlayerLine[],
  bucket: "gk" | "def" | "mid" | "fwd",
): CompetitionLeaderSlot | null {
  const fromDetail = detail.ovr_leaders?.find((l) => l.bucket === bucket);
  if (fromDetail && fromDetail.overall > 0) {
    return {
      name: fromDetail.name,
      playerId: fromDetail.player_id,
      subtext: `${fromDetail.overall} OVR · ${fromDetail.club}`,
    };
  }
  const candidates = players.filter(
    (p) => positionBucket(p.position) === bucket && typeof p.overall === "number" && p.overall > 0,
  );
  if (candidates.length === 0) return null;
  const top = [...candidates].sort(
    (a, b) =>
      (b.overall ?? 0) - (a.overall ?? 0) ||
      (b.average_rating ?? 0) - (a.average_rating ?? 0) ||
      b.apps - a.apps,
  )[0];
  return {
    name: top.name,
    playerId: top.player_id,
    subtext: `${top.overall} OVR · ${top.club}`,
  };
}

/**
 * Builds the exact 6-column League / Competition V4 Broadcast Header data:
 * Best Goalkeeper | Best Defender | Best Midfielder | Best Striker | Best Team | Reputation
 * Defaults to highest OVR (`mode = "ovr"`), with `"form"` for season match ratings/stats.
 */
export function buildCompetitionHeaderData(
  detail: CompetitionDetail,
  leagueStats?: LeagueStats | null,
  mode: CompetitionLeaderMode = "ovr",
): CompetitionHeaderComputed {
  const players = leagueStats?.players ?? [];
  const gk = pickTopPlayer(players, "gk");
  const def = pickTopPlayer(players, "def");
  const mid = pickTopPlayer(players, "mid");
  const fwd = pickTopPlayer(players, "fwd");

  const fallbackScorer = detail.top_scorers[0] ?? null;
  const fallbackAssist = detail.top_assists[0] ?? null;
  const fallbackRated = detail.top_rated[0] ?? null;

  const formGk: CompetitionLeaderSlot = gk
    ? {
        name: gk.name,
        playerId: gk.player_id,
        subtext: `${gk.clean_sheets} CS · ${(gk.average_rating ?? 0).toFixed(2)} Avg`,
      }
    : {
        name: "Awaiting stats",
        playerId: null,
        subtext: detail.kind === "league" ? "No matches played" : "Cup / knockouts",
      };

  const formDef: CompetitionLeaderSlot = def
    ? {
        name: def.name,
        playerId: def.player_id,
        subtext: `${(def.average_rating ?? 0).toFixed(2)} Avg · ${def.club}`,
      }
    : fallbackRated
      ? {
          name: fallbackRated.player,
          playerId: fallbackRated.player_id,
          subtext: `${fallbackRated.value.toFixed(2)} Avg · ${fallbackRated.club}`,
        }
      : {
          name: "Awaiting stats",
          playerId: null,
          subtext: "No ratings yet",
        };

  const formMid: CompetitionLeaderSlot = mid
    ? {
        name: mid.name,
        playerId: mid.player_id,
        subtext: `${mid.assists}A · ${(mid.average_rating ?? 0).toFixed(2)} Avg`,
      }
    : fallbackAssist
      ? {
          name: fallbackAssist.player,
          playerId: fallbackAssist.player_id,
          subtext: `${fallbackAssist.value} assists · ${fallbackAssist.club}`,
        }
      : {
          name: "Awaiting stats",
          playerId: null,
          subtext: "No assists yet",
        };

  const formFwd: CompetitionLeaderSlot = fwd
    ? {
        name: fwd.name,
        playerId: fwd.player_id,
        subtext: `${fwd.goals}G · ${(fwd.average_rating ?? 0).toFixed(2)} Avg`,
      }
    : fallbackScorer
      ? {
          name: fallbackScorer.player,
          playerId: fallbackScorer.player_id,
          subtext: `${fallbackScorer.value} goals · ${fallbackScorer.club}`,
        }
      : {
          name: "Awaiting stats",
          playerId: null,
          subtext: "No goals yet",
        };

  const bestGk = mode === "ovr" ? (pickTopByOvr(detail, players, "gk") ?? formGk) : formGk;
  const bestDef = mode === "ovr" ? (pickTopByOvr(detail, players, "def") ?? formDef) : formDef;
  const bestMid = mode === "ovr" ? (pickTopByOvr(detail, players, "mid") ?? formMid) : formMid;
  const bestFwd = mode === "ovr" ? (pickTopByOvr(detail, players, "fwd") ?? formFwd) : formFwd;

  let bestTeam: CompetitionBestTeamSlot;
  if (detail.table && detail.table.rows.length > 0) {
    bestTeam = formatBestTeamFromRow(detail.table.rows[0]);
  } else if (detail.cup && detail.cup.league.length > 0) {
    bestTeam = formatBestTeamFromRow(detail.cup.league[0]);
  } else if (detail.intl_groups.length > 0 && detail.intl_groups[0].rows.length > 0) {
    const topNation = detail.intl_groups[0].rows[0];
    const gd = topNation.goal_difference > 0 ? `+${topNation.goal_difference}` : String(topNation.goal_difference);
    bestTeam = {
      name: topNation.name,
      clubId: null,
      nationCode: topNation.code,
      subtext: `${topNation.points} pts · ${gd} GD`,
    };
  } else if (detail.past_winners.length > 0) {
    const holder = detail.past_winners[0];
    bestTeam = {
      name: holder.winner,
      clubId: holder.club_id,
      nationCode: holder.nation_code,
      subtext: `Holders (${holder.season})`,
    };
  } else {
    bestTeam = {
      name: "Season Pending",
      clubId: null,
      nationCode: null,
      subtext: "Standings not started",
    };
  }

  const rep = deriveCompetitionReputation(detail);
  const plateLabel =
    detail.kind === "continental"
      ? "CONTINENTAL"
      : detail.kind === "international"
        ? "INTERNATIONAL"
        : detail.kind === "cup"
          ? "CUP"
          : "LEAGUE";
  const plateTone: "accent" | "cyan" | "gold" =
    detail.kind === "continental" || detail.kind === "international"
      ? "gold"
      : detail.kind === "cup"
        ? "accent"
        : "cyan";
  const trophyVariant: "league" | "continental" | "cup" =
    detail.kind === "continental" || detail.kind === "international"
      ? "continental"
      : detail.kind === "cup"
        ? "cup"
        : "league";

  const teamCount =
    detail.table?.rows.length ||
    detail.cup?.league.length ||
    detail.intl_groups.reduce((sum, g) => sum + g.rows.length, 0) ||
    null;

  const kickerItems = detail.subtitle
    ? detail.subtitle
        .split("·")
        .map((s) => s.trim().toUpperCase())
        .filter(Boolean)
        .slice(0, 2)
    : [plateLabel];

  return {
    plateLabel,
    plateTone,
    trophyVariant,
    kickerItems,
    code: deriveCompCode(detail.title, detail.nation),
    fedCode: deriveFederationCode(detail.nation),
    teamsText: teamCount ? `${teamCount} ${detail.kind === "international" ? "nations" : "teams"}` : null,
    bestGk,
    bestDef,
    bestMid,
    bestFwd,
    bestTeam,
    reputationScore: rep.score,
    reputationStars: rep.stars,
  };
}

/**
 * Builds the exact 5-column Player V4 Broadcast Header data:
 * | Appearance | Goal & Assist | Est. Cost | Contract | Reputation |
 */
export function buildPlayerHeaderData(p: PlayerProfile): PlayerHeaderComputed {
  const d = p.detail;
  const pl = d.player;
  const fullName = `${pl.person.first_name} ${pl.person.last_name}`.trim();
  const shirtNumber = pl.contract?.squad_number ?? null;

  const totals = p.season.reduce(
    (t, l) => ({
      apps: t.apps + l.apps,
      starts: t.starts + l.starts,
      minutes: t.minutes + l.minutes,
      goals: t.goals + l.goals,
      assists: t.assists + l.assists,
      cleanSheets: t.cleanSheets + l.clean_sheets,
      ratingSum: t.ratingSum + (l.average_rating ?? 0) * l.apps,
      ratingApps: t.ratingApps + (l.average_rating != null ? l.apps : 0),
    }),
    {
      apps: 0,
      starts: 0,
      minutes: 0,
      goals: 0,
      assists: 0,
      cleanSheets: 0,
      ratingSum: 0,
      ratingApps: 0,
    },
  );

  const avgRating = totals.ratingApps > 0 ? totals.ratingSum / totals.ratingApps : null;
  const per90 = totals.minutes >= 90 ? ((totals.goals + totals.assists) * 90) / totals.minutes : null;

  const appearanceValue = String(totals.apps);
  const appearanceSubtext =
    totals.apps > 0
      ? `${totals.starts} starts · ${totals.minutes.toLocaleString()} min`
      : "No appearances yet";

  const goalAssistValue = `${totals.goals}G · ${totals.assists}A`;
  const goalAssistSubtext =
    pl.position === "GK" && totals.apps > 0
      ? `${totals.cleanSheets} CS${avgRating != null ? ` · ${avgRating.toFixed(2)} Avg` : ""}`
      : avgRating != null
        ? `${avgRating.toFixed(2)} Avg${per90 != null ? ` · ${per90.toFixed(2)} / 90` : ""}`
        : totals.apps > 0
          ? `${totals.goals + totals.assists} involvements`
          : "Season pending";

  const estCostValue = pl.value > 0 ? money(pl.value) : "Free";
  const estCostSubtext = pl.contract
    ? `Wage ${money(pl.contract.wage_weekly)} / wk`
    : "Free agent";

  const contractValue = pl.contract ? formatShortDate(pl.contract.expires) : "Uncontracted";
  const contractSubtext = pl.loan
    ? `On loan until ${formatShortDate(pl.loan.until)}`
    : p.listed
      ? "Transfer listed"
      : p.loan_listed
        ? "Available for loan"
        : pl.contract
          ? "Full Time"
          : "Available on free";

  const repRaw = pl.reputation?.current && pl.reputation.current > 0
    ? pl.reputation.current
    : pl.ability;
  const repScale = repRaw > 100 ? 200 : 100;
  const rep100 = repScale === 200 ? Math.round(repRaw / 2) : repRaw;

  const footText =
    pl.left_foot != null && pl.right_foot != null
      ? `L ${pl.left_foot} / R ${pl.right_foot}`
      : `${pl.foot.toUpperCase()} FOOTED`;

  const kickerItems = [
    pl.other_positions.length > 0 ? pl.other_positions.join(", ") : null,
    shirtNumber != null ? `#${shirtNumber}` : null,
    footText,
  ].filter((x): x is string => Boolean(x));

  const statusTag =
    p.injury_days > 0
      ? `INJ ${p.injury_days}D`
      : p.suspended > 0
        ? `SUSP ${p.suspended}M`
        : p.listed
          ? "LISTED"
          : p.loan_listed
            ? "LOAN"
            : null;

  return {
    plateLabel: pl.position,
    plateTone: positionGroupTone(pl.position),
    kickerItems,
    fullName,
    shirtNumber,
    appearanceValue,
    appearanceSubtext,
    goalAssistValue,
    goalAssistSubtext,
    estCostValue,
    estCostSubtext,
    contractValue,
    contractSubtext,
    reputationLabelText: reputationLabel(rep100),
    reputationStars: scoreToHalfStars(repRaw, repScale),
    statusTag,
  };
}
