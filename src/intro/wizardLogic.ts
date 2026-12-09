import type { Id } from "../types";
import type { ClubChoice, LeagueChoice, Profile } from "./types";

export type ChallengePreset = "all" | "contenders" | "midtable" | "underdogs" | "wealthy";
export type ClubSort = "reputation" | "strength" | "budget" | "name";
export type LeaguePreset = "recommended" | "top_tiers" | "all";
export type SimSpeedLabel = "Fast" | "Balanced" | "Deep" | "Heavy";

export interface ChallengeOption {
  key: ChallengePreset;
  label: string;
  hint: string;
}

export const CHALLENGE_PRESETS: readonly ChallengeOption[] = [
  { key: "all", label: "All clubs", hint: "Every manageable club in your active leagues" },
  { key: "contenders", label: "Title contenders", hint: "Clubs expected to fight near the top of the table" },
  { key: "midtable", label: "Mid-table builders", hint: "Room to grow without immediate title pressure" },
  { key: "underdogs", label: "Underdogs", hint: "Lower-tier clubs or survival battles" },
  { key: "wealthy", label: "Big budgets", hint: "Highest transfer budgets ready to reshape the squad" },
];

export interface ClubFilterParams {
  league: Id | "all";
  query: string;
  challenge: ChallengePreset;
  sort: ClubSort;
}

export const RECOMMENDED_NATION_CODES = new Set(["ENG", "ESP", "ITA", "GER", "DEU", "FRA"]);
export const RECOMMENDED_NATION_NAMES = new Set(["england", "spain", "italy", "germany", "france"]);

export function isRecommendedNation(league: Pick<LeagueChoice, "nation" | "nation_name">): boolean {
  return (
    RECOMMENDED_NATION_CODES.has(league.nation.toUpperCase()) ||
    RECOMMENDED_NATION_NAMES.has(league.nation_name.trim().toLowerCase())
  );
}

export function matchesChallenge(
  club: ClubChoice,
  challenge: ChallengePreset,
  budgetThreshold: number,
  leagueScoped = false,
): boolean {
  if (challenge === "all") return true;
  const size = Math.max(club.league_size || 20, 4);
  const topCut = Math.max(4, Math.ceil(size * 0.22));
  const midCut = Math.ceil(size * 0.65);

  if (challenge === "contenders") {
    return leagueScoped ? club.expected_position <= topCut : club.tier <= 1 && club.expected_position <= topCut;
  }
  if (challenge === "midtable") {
    return club.expected_position > topCut && club.expected_position <= midCut;
  }
  if (challenge === "underdogs") {
    return leagueScoped ? club.expected_position > midCut : club.tier >= 2 || club.expected_position > midCut;
  }
  if (challenge === "wealthy") {
    return club.transfer_budget >= budgetThreshold;
  }
  return true;
}

export function filterAndSortClubs(clubs: readonly ClubChoice[], params: ClubFilterParams): ClubChoice[] {
  const leagueScoped = params.league !== "all";
  const inLeague = clubs.filter((c) => !leagueScoped || c.competition_id === params.league);
  const sortedBudgets = inLeague.map((c) => c.transfer_budget).sort((a, b) => b - a);
  const topQuartileIdx = Math.max(0, Math.floor(sortedBudgets.length * 0.25) - 1);
  const budgetThreshold = sortedBudgets[topQuartileIdx] ?? 0;

  const q = params.query.trim().toLowerCase();

  return inLeague
    .filter((c) => matchesChallenge(c, params.challenge, budgetThreshold, leagueScoped))
    .filter((c) => !q || `${c.name} ${c.town} ${c.competition}`.toLowerCase().includes(q))
    .sort((a, b) => {
      if (params.sort === "name") return a.name.localeCompare(b.name);
      if (params.sort === "strength") return b.squad_strength - a.squad_strength || b.reputation - a.reputation;
      if (params.sort === "budget") return b.transfer_budget - a.transfer_budget || b.reputation - a.reputation;
      return b.reputation - a.reputation || b.squad_strength - a.squad_strength;
    });
}

export function applyLeaguePreset(leagues: readonly LeagueChoice[], preset: LeaguePreset, requiredLeagueId?: Id | null): Set<Id> {
  const next = new Set<Id>();
  const hasBigFive = leagues.some(isRecommendedNation);

  for (const l of leagues) {
    if (preset === "all") {
      next.add(l.id);
    } else if (preset === "recommended") {
      if (hasBigFive ? isRecommendedNation(l) : l.default_on) {
        next.add(l.id);
      }
    } else if (preset === "top_tiers") {
      if (l.tier === 1 || (l.tier === null && l.default_on)) next.add(l.id);
    }
  }
  if (requiredLeagueId !== null && requiredLeagueId !== undefined) {
    next.add(requiredLeagueId);
  }
  if (next.size === 0) {
    const firstPlayable = leagues.find((l) => l.playable);
    if (firstPlayable) next.add(firstPlayable.id);
  }
  return next;
}

export interface SimLoadSummary {
  activeCount: number;
  totalCount: number;
  activePlayers: number;
  totalPlayers: number;
  pct: number;
  speedLabel: SimSpeedLabel;
}

export function computeSimLoad(activeLeagues: readonly LeagueChoice[], allLeagues: readonly LeagueChoice[]): SimLoadSummary {
  const activePlayers = activeLeagues.reduce((sum, l) => sum + l.players, 0);
  const totalPlayers = allLeagues.reduce((sum, l) => sum + l.players, 0);
  const pct = totalPlayers > 0 ? Math.round((100 * activePlayers) / totalPlayers) : 0;

  let speedLabel: SimSpeedLabel = "Fast";
  if (activePlayers > 8000 || pct >= 80) speedLabel = "Heavy";
  else if (activePlayers > 4500 || pct >= 55) speedLabel = "Deep";
  else if (activePlayers > 2200 || pct >= 28) speedLabel = "Balanced";

  return {
    activeCount: activeLeagues.length,
    totalCount: allLeagues.length,
    activePlayers,
    totalPlayers,
    pct,
    speedLabel,
  };
}

export function calculateAge(birth: string | null, today: string | null): number | null {
  if (!birth || !today) return null;
  const [by, bm, bd] = birth.split("-").map(Number);
  const [ty, tm, td] = today.split("-").map(Number);
  if (!by || !bm || !bd || !ty || !tm || !td) return null;
  return ty - by - (tm < bm || (tm === bm && td < bd) ? 1 : 0);
}

export function validateProfile(profile: Pick<Profile, "first_name" | "last_name" | "birth_date">, today: string | null): string | null {
  if (!profile.first_name.trim() || !profile.last_name.trim()) {
    return "Enter your first and last name to sign the contract.";
  }
  const a = calculateAge(profile.birth_date, today);
  if (a !== null && (a < 18 || a > 90)) {
    return "Your manager age must be between 18 and 90 when the season begins.";
  }
  return null;
}

export interface StepValidationState {
  hasWorld: boolean;
  hasClub: boolean;
  profileError: string | null;
  hasPlayableLeague: boolean;
}

export function canAdvanceStep(step: number, state: StepValidationState): { valid: boolean; reason: string | null } {
  if (step === 0) {
    if (!state.hasWorld) return { valid: false, reason: "Load a world database first." };
    if (!state.hasClub) return { valid: false, reason: "Pick a club to manage before continuing." };
    return { valid: true, reason: null };
  }
  if (step === 1) {
    return state.profileError ? { valid: false, reason: state.profileError } : { valid: true, reason: null };
  }
  if (step === 2) {
    if (!state.hasPlayableLeague) return { valid: false, reason: "Keep at least one playable league active." };
    if (!state.hasClub) return { valid: false, reason: "Select a club before signing your contract." };
    if (state.profileError) return { valid: false, reason: state.profileError };
    return { valid: true, reason: null };
  }
  return { valid: false, reason: null };
}

/**
 * Option A contract sign gating: signing is only clickable once the user is on Step 3
 * (World & Leagues) and all 3 steps are valid.
 */
export function canSignContractNow(
  step: number,
  state: StepValidationState,
): { allowed: boolean; label: string } {
  if (!state.hasWorld || !state.hasClub) {
    return { allowed: false, label: "Select a club in Step 1" };
  }
  if (state.profileError) {
    return { allowed: false, label: "Complete Step 2 (Profile)" };
  }
  if (step < 2) {
    return { allowed: false, label: "Review Step 3 (Leagues) to sign" };
  }
  if (!state.hasPlayableLeague) {
    return { allowed: false, label: "Keep a playable league active" };
  }
  return { allowed: true, label: "Sign contract & start season →" };
}
