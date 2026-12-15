import type {
  CareerHeader,
  FinanceView,
  FixtureRow,
  MarketView,
  TableRowView,
  TableView,
  TrainingView,
} from "../../types";

export type BroadcastKpiTone = "volt" | "cyan" | "gold" | "crimson";

export interface BroadcastKpiCard {
  id: string;
  label: string;
  value: string;
  sub: string;
  tone: BroadcastKpiTone;
  targetTab: "club" | "transfers" | "tables" | "training" | "board";
}

export interface BroadcastMatchHero {
  competition: string;
  roundLabel: string;
  venue: string;
  dateIso: string;
  kickoff: string;
  badgeText: string;
  isMatchToday: boolean;
  homeName: string;
  awayName: string;
  homeSub: string;
  awaySub: string;
  homeForm: string[];
  awayForm: string[];
  fixture: FixtureRow | null;
}

export interface TrainingReadinessSummary {
  familiarityPct: number;
  cohesionPct: number;
  avgSharpnessPct: number;
  avgConditionPct: number;
  atRiskCount: number;
  injuredCount: number;
  statusLabel: string;
  statusTone: BroadcastKpiTone;
}

export interface TransfersPulseSummary {
  windowLabel: string;
  windowOpen: boolean;
  liveDealsCount: number;
  finishedDealsCount: number;
  wageUsedPct: number;
  netInstallments: number;
}

/**
 * Maps any Career screen tab to its authentic stadium/club photo backdrop
 * rendered behind the translucent frosted-glass V4 Broadcast shell.
 */
export function backdropForTab(tab: string): string {
  const key = tab.toLowerCase();
  if (
    key === "location" ||
    key === "team_overview" ||
    key === "academy_overview" ||
    key === "tactics" ||
    key === "training" ||
    key === "squad" ||
    key === "squad_depth" ||
    key === "youth" ||
    key === "academy" ||
    key === "pds"
  ) {
    return "/v2/training.jpg";
  }
  if (
    key === "transfers_overview" ||
    key === "club_overview" ||
    key === "transfers" ||
    key === "recruitment" ||
    key === "club" ||
    key === "board" ||
    key === "companies" ||
    key === "commercial" ||
    key === "duties" ||
    key === "staff" ||
    key === "job"
  ) {
    return "/v2/boardroom.jpg";
  }
  if (
    key === "data_overview" ||
    key.startsWith("an:") ||
    key === "stats" ||
    key === "social_overview" ||
    key === "world_overview" ||
    key === "news" ||
    key === "competitions" ||
    key === "cups" ||
    key === "tables" ||
    key === "comp_analysis" ||
    key === "kickfeed" ||
    key === "history" ||
    key === "page:grapevine"
  ) {
    return "/v2/press.jpg";
  }
  if (
    key === "inbox" ||
    key === "contacts" ||
    key === "schedule" ||
    key === "calendar" ||
    key === "profile" ||
    key === "people"
  ) {
    return "/v2/office.jpg";
  }
  return "/v2/stadium.jpg";
}

function clampPct(value: number): number {
  if (!Number.isFinite(value)) return 0;
  const normalized = value <= 1.05 ? value * 100 : value;
  return Math.max(0, Math.min(100, Math.round(normalized)));
}

function formatCompactMoney(amount: number): string {
  const sign = amount < 0 ? "-" : "";
  const abs = Math.abs(amount);
  if (abs >= 1_000_000_000) return `${sign}£${(abs / 1_000_000_000).toFixed(2)}B`;
  if (abs >= 1_000_000) return `${sign}£${(abs / 1_000_000).toFixed(1)}M`;
  if (abs >= 1_000) return `${sign}£${Math.round(abs / 1_000)}K`;
  return `${sign}£${Math.round(abs)}`;
}

function ordinalLabel(n: number): string {
  const mod100 = n % 100;
  if (mod100 >= 11 && mod100 <= 13) return `${n}th`;
  switch (n % 10) {
    case 1:
      return `${n}st`;
    case 2:
      return `${n}nd`;
    case 3:
      return `${n}rd`;
    default:
      return `${n}th`;
  }
}

function parseFormLetters(form: string | undefined): string[] {
  if (!form) return [];
  return form
    .toUpperCase()
    .replace(/[^WDL]/g, "")
    .slice(-5)
    .split("");
}

function dayDiffIso(fromIso: string, toIso: string): number {
  const a = Date.parse(`${fromIso}T00:00:00Z`);
  const b = Date.parse(`${toIso}T00:00:00Z`);
  if (!Number.isFinite(a) || !Number.isFinite(b)) return 0;
  return Math.round((b - a) / 86_400_000);
}

/**
 * Computes the 4 broadcast KPI strip cards for PortalV4 directly from live career data.
 */
export function computePortalV4Kpis(
  header: Pick<CareerHeader, "club_id" | "board_confidence" | "balance" | "played" | "points" | "position" | "expected_position">,
  finances: Pick<FinanceView, "transfer_budget" | "wage_budget_weekly" | "player_wages_weekly" | "staff_wages_weekly"> | null,
  training: Pick<TrainingView, "cohesion" | "players"> | null,
  table: TableView | null,
): BroadcastKpiCard[] {
  const myRow = table?.rows.find((r) => r.club_id === header.club_id) ?? null;
  const cohesionPct = training
    ? clampPct(training.cohesion)
    : clampPct(header.board_confidence);
  const cohesionLabel = training ? "Squad Cohesion" : "Board Confidence";
  const cohesionSub = training
    ? cohesionPct >= 80
      ? "High tactical trust"
      : cohesionPct >= 62
        ? "Steady dressing room"
        : "Needs team bonding"
    : `Target ${ordinalLabel(header.expected_position)} · Board ${Math.round(header.board_confidence)}%`;

  const budgetVal = finances ? finances.transfer_budget : header.balance;
  const wageRoom = finances
    ? finances.wage_budget_weekly - (finances.player_wages_weekly + finances.staff_wages_weekly)
    : null;
  const budgetSub =
    wageRoom !== null
      ? `${formatCompactMoney(wageRoom)}/wk wage room`
      : "Club bank balance";

  const played = myRow?.played ?? header.played;
  const goalsPerGame = myRow && played > 0 ? (myRow.goals_for / played).toFixed(2) : null;
  const pointsPerGame = played > 0 ? (header.points / played).toFixed(2) : "0.00";
  const formValue = goalsPerGame ? `${goalsPerGame} GF/G` : `${pointsPerGame} PPG`;
  const formSub = myRow
    ? `${myRow.goals_for} scored · ${myRow.goals_against} conceded (${myRow.goal_difference >= 0 ? "+" : ""}${myRow.goal_difference} GD)`
    : header.position
      ? `${ordinalLabel(header.position)} · ${header.points} pts`
      : "Pre-season preparation";

  const fitPlayers = (training?.players ?? []).filter((p) => p.injury_days === 0);
  const injuredCount = (training?.players ?? []).filter((p) => p.injury_days > 0).length;
  const avgSharpness =
    fitPlayers.length > 0
      ? clampPct(fitPlayers.reduce((sum, p) => sum + p.sharpness, 0) / fitPlayers.length)
      : clampPct(header.board_confidence);
  const sharpnessSub =
    training && training.players.length > 0
      ? injuredCount === 0
        ? `All ${fitPlayers.length} fit · 0 injuries`
        : `${fitPlayers.length} fit · ${injuredCount} injured`
      : "Match readiness pulse";

  return [
    {
      id: "cohesion",
      label: cohesionLabel,
      value: `${cohesionPct}%`,
      sub: cohesionSub,
      tone: "volt",
      targetTab: training ? "training" : "board",
    },
    {
      id: "budget",
      label: finances ? "Transfer Budget" : "Club Balance",
      value: formatCompactMoney(budgetVal),
      sub: budgetSub,
      tone: "cyan",
      targetTab: "transfers",
    },
    {
      id: "attack",
      label: goalsPerGame ? "Goals Per Game" : "Points Per Game",
      value: formValue,
      sub: formSub,
      tone: "gold",
      targetTab: "tables",
    },
    {
      id: "sharpness",
      label: "Match Sharpness",
      value: `${avgSharpness}%`,
      sub: sharpnessSub,
      tone: "crimson",
      targetTab: "training",
    },
  ];
}

/**
 * Computes the Matchday Broadcast Hero banner model for PortalV4.
 */
export function computeMatchdayHeroModel(
  header: Pick<CareerHeader, "club" | "club_id" | "date" | "competition" | "position" | "points" | "match_today" | "next_fixture">,
  table: TableView | null,
): BroadcastMatchHero {
  const next = header.next_fixture;
  const findRow = (id: number): TableRowView | undefined =>
    table?.rows.find((r) => r.club_id === id);

  if (!next) {
    const myRow = findRow(header.club_id);
    return {
      competition: header.competition,
      roundLabel: "Between Fixtures",
      venue: "Club Training Ground",
      dateIso: header.date,
      kickoff: "TBD",
      badgeText: "STUDIO BRIEF",
      isMatchToday: false,
      homeName: header.club,
      awayName: "Awaiting Draw",
      homeSub: myRow
        ? `${ordinalLabel(myRow.position)} · ${myRow.points} pts`
        : header.position
          ? `${ordinalLabel(header.position)} · ${header.points} pts`
          : "Season ready",
      awaySub: "Next fixture pending",
      homeForm: parseFormLetters(myRow?.form),
      awayForm: [],
      fixture: null,
    };
  }

  const homeRow = findRow(next.home_id);
  const awayRow = findRow(next.away_id);
  const days = dayDiffIso(header.date, next.date);
  const badgeText =
    header.match_today || days <= 0
      ? "MATCHDAY LIVE"
      : days === 1
        ? "KICK-OFF TOMORROW"
        : `PRE-MATCH · ${days}D`;

  return {
    competition: next.competition,
    roundLabel: next.round_name || `Matchweek ${next.round}`,
    venue: next.venue,
    dateIso: next.date,
    kickoff: next.kickoff_set ? next.kickoff : "15:00",
    badgeText,
    isMatchToday: header.match_today || days <= 0,
    homeName: next.home,
    awayName: next.away,
    homeSub: homeRow
      ? `${ordinalLabel(homeRow.position)} · ${homeRow.points} pts`
      : next.home_id === header.club_id && header.position
        ? `${ordinalLabel(header.position)} · ${header.points} pts`
        : "Home side",
    awaySub: awayRow
      ? `${ordinalLabel(awayRow.position)} · ${awayRow.points} pts`
      : next.away_id === header.club_id && header.position
        ? `${ordinalLabel(header.position)} · ${header.points} pts`
        : "Away side",
    homeForm: parseFormLetters(homeRow?.form),
    awayForm: parseFormLetters(awayRow?.form),
    fixture: next,
  };
}

/**
 * Computes V4 Training Ground Broadcast readiness telemetry.
 */
export function computeTrainingReadiness(
  view: Pick<TrainingView, "familiarity" | "formation" | "cohesion" | "players">,
): TrainingReadinessSummary {
  const famRaw = view.familiarity.find(([f]) => f === view.formation)?.[1] ?? 0;
  const familiarityPct = clampPct(famRaw);
  const cohesionPct = clampPct(view.cohesion);
  const fit = view.players.filter((p) => p.injury_days === 0);
  const injuredCount = view.players.length - fit.length;
  const atRiskCount = view.players.filter((p) => p.risk === "High" || p.risk === "Raised").length;
  const avgSharpnessPct =
    fit.length > 0
      ? clampPct(fit.reduce((s, p) => s + p.sharpness, 0) / fit.length)
      : 0;
  const avgConditionPct =
    fit.length > 0
      ? clampPct(fit.reduce((s, p) => s + p.condition, 0) / fit.length)
      : 0;

  let statusLabel = "PEAK READINESS";
  let statusTone: BroadcastKpiTone = "volt";
  if (injuredCount >= 4 || atRiskCount >= 6) {
    statusLabel = "HIGH FATIGUE ALERT";
    statusTone = "crimson";
  } else if (avgSharpnessPct < 70 || familiarityPct < 65) {
    statusLabel = "BUILDING RHYTHM";
    statusTone = "gold";
  } else if (avgSharpnessPct >= 84 && atRiskCount <= 2) {
    statusLabel = "MATCHDAY SHARP";
    statusTone = "cyan";
  }

  return {
    familiarityPct,
    cohesionPct,
    avgSharpnessPct,
    avgConditionPct,
    atRiskCount,
    injuredCount,
    statusLabel,
    statusTone,
  };
}

/**
 * Computes V4 Transfer Room broadcast pulse metrics.
 */
export function computeTransfersPulse(
  view: Pick<MarketView, "window_open" | "deals" | "wage_budget" | "wage_room" | "installments_due_to_us" | "installments_owed">,
): TransfersPulseSummary {
  const liveDealsCount = view.deals.filter((d) => d.stage !== "done" && d.stage !== "collapsed").length;
  const finishedDealsCount = view.deals.length - liveDealsCount;
  const used = view.wage_budget - view.wage_room;
  const wageUsedPct = view.wage_budget > 0 ? Math.max(0, Math.min(100, Math.round((used / view.wage_budget) * 100))) : 0;
  return {
    windowLabel: view.window_open ? "TRANSFER WINDOW LIVE" : "SCOUTING & PRE-CONTRACTS",
    windowOpen: view.window_open,
    liveDealsCount,
    finishedDealsCount,
    wageUsedPct,
    netInstallments: view.installments_due_to_us - view.installments_owed,
  };
}
