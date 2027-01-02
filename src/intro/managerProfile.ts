import { BEARDS, OUTFITS } from "../components/looks";
import type { MatchLook } from "../types";
import type { Background, Gender, Profile } from "./types";

export type ManagerGender = "male" | "female";

export type QualificationId = "none" | "grassroots" | "national" | "continental" | "pro";
export type PedigreeId = "outsider" | "semi_pro" | "domestic_pro" | "top_flight" | "international";
export type ArchetypeId = "balanced" | "tactician" | "man_manager" | "youth_builder" | "disciplinarian" | "pragmatist" | "custom";

export type PillarKey =
  | "tactics"
  | "training"
  | "youth"
  | "man_management"
  | "discipline"
  | "media";

export type ManagerialPillars = Record<PillarKey, number>;

export interface ManagerialDna {
  qualification: QualificationId;
  pedigree: PedigreeId;
  archetype: ArchetypeId;
  pillars: ManagerialPillars;
}

/** The whole look from the appearance editor, and a photo that can take the place of the drawn face. */
export type ManagerAppearance = MatchLook & { face_seed: number; photo_data_url: string | null };

export interface SavedManagerProfile {
  id: string;
  label: string;
  updatedAt: number;
  first_name: string;
  last_name: string;
  address_as: string;
  birth_date: string;
  gender: ManagerGender;
  birth_city: string;
  birth_country: string;
  nationality: string;
  favourite_club_id: number | null;
  favourite_club_name: string;
  appearance: ManagerAppearance;
  dna: ManagerialDna;
}

export const DEFAULT_MANAGER_DOB = "1985-01-01";
export const DEFAULT_MANAGER_GENDER: ManagerGender = "male";
export const PILLAR_MIN = 1;
export const PILLAR_MAX = 20;
export const PROFILES_STORAGE_KEY = "fsw_saved_manager_profiles_v1";

export const ADDRESS_SUGGESTIONS = ["Boss", "Gaffer", "Coach", "Mister"] as const;

export const QUALIFICATIONS: readonly { id: QualificationId; label: string; short: string; techPoints: number }[] = [
  { id: "none", label: "No coaching badge", short: "Unlicensed", techPoints: 18 },
  { id: "grassroots", label: "Grassroots License", short: "Grassroots", techPoints: 26 },
  { id: "national", label: "National License", short: "National", techPoints: 34 },
  { id: "continental", label: "Continental License", short: "Continental", techPoints: 42 },
  { id: "pro", label: "Pro License", short: "Pro License", techPoints: 50 },
];

export const PEDIGREES: readonly { id: PedigreeId; label: string; short: string; mentalPoints: number; mappedBackground: Background }[] = [
  { id: "outsider", label: "Football Outsider", short: "Outsider", mentalPoints: 18, mappedBackground: "newcomer" },
  { id: "semi_pro", label: "Semi-Pro Player", short: "Semi-Pro", mentalPoints: 26, mappedBackground: "coach" },
  { id: "domestic_pro", label: "Domestic Pro", short: "Domestic Pro", mentalPoints: 34, mappedBackground: "coach" },
  { id: "top_flight", label: "Top-Flight Veteran", short: "Top-Flight", mentalPoints: 42, mappedBackground: "ex_pro" },
  { id: "international", label: "International Legend", short: "International", mentalPoints: 50, mappedBackground: "ex_pro" },
];

export const PILLARS_META: readonly {
  key: PillarKey;
  label: string;
  group: "technical" | "leadership";
  hint: string;
}[] = [
  { key: "tactics", label: "Tactics & Matchday", group: "technical", hint: "Shape familiarity, in-game tweaks and set pieces" },
  { key: "training", label: "Training & Fitness", group: "technical", hint: "Weekly pitch sessions and player conditioning" },
  { key: "youth", label: "Youth & Scouting", group: "technical", hint: "Academy pathway and judging potential talent" },
  { key: "man_management", label: "Man-Management", group: "leadership", hint: "Dressing-room morale, talks and keeping promises" },
  { key: "discipline", label: "Authority & Discipline", group: "leadership", hint: "Handling big egos and commanding board respect" },
  { key: "media", label: "Media & Composure", group: "leadership", hint: "Press conferences and calm under pressure" },
];

export const ARCHETYPES: readonly {
  id: Exclude<ArchetypeId, "custom">;
  label: string;
  weights: Record<PillarKey, number>;
}[] = [
  {
    id: "balanced",
    label: "Balanced",
    weights: { tactics: 1, training: 1, youth: 1, man_management: 1, discipline: 1, media: 1 },
  },
  {
    id: "tactician",
    label: "Tactician",
    weights: { tactics: 2.2, training: 1.2, youth: 0.7, man_management: 0.8, discipline: 1.0, media: 1.1 },
  },
  {
    id: "man_manager",
    label: "Man-Manager",
    weights: { tactics: 0.9, training: 1.0, youth: 1.0, man_management: 2.2, discipline: 0.8, media: 1.3 },
  },
  {
    id: "youth_builder",
    label: "Youth Builder",
    weights: { tactics: 0.9, training: 1.6, youth: 2.2, man_management: 1.2, discipline: 0.9, media: 0.8 },
  },
  {
    id: "disciplinarian",
    label: "Disciplinarian",
    weights: { tactics: 1.3, training: 1.4, youth: 0.7, man_management: 0.8, discipline: 2.3, media: 0.9 },
  },
  {
    id: "pragmatist",
    label: "Pragmatist",
    weights: { tactics: 1.6, training: 1.0, youth: 0.8, man_management: 1.1, discipline: 1.4, media: 1.4 },
  },
];

export function totalPointBudget(qualification: QualificationId, pedigree: PedigreeId): number {
  const q = QUALIFICATIONS.find((x) => x.id === qualification)?.techPoints ?? 34;
  const p = PEDIGREES.find((x) => x.id === pedigree)?.mentalPoints ?? 26;
  return q + p;
}

export function usedPoints(pillars: ManagerialPillars): number {
  return (
    pillars.tactics +
    pillars.training +
    pillars.youth +
    pillars.man_management +
    pillars.discipline +
    pillars.media
  );
}

export function remainingPoints(dna: ManagerialDna): number {
  return Math.max(0, totalPointBudget(dna.qualification, dna.pedigree) - usedPoints(dna.pillars));
}

export function distributePillars(
  qualification: QualificationId,
  pedigree: PedigreeId,
  archetype: Exclude<ArchetypeId, "custom">,
): ManagerialPillars {
  const budget = totalPointBudget(qualification, pedigree);
  const spec = ARCHETYPES.find((a) => a.id === archetype) ?? ARCHETYPES[0];
  const keys = PILLARS_META.map((m) => m.key);
  const pillars: ManagerialPillars = {
    tactics: PILLAR_MIN,
    training: PILLAR_MIN,
    youth: PILLAR_MIN,
    man_management: PILLAR_MIN,
    discipline: PILLAR_MIN,
    media: PILLAR_MIN,
  };

  let pool = Math.max(0, budget - keys.length * PILLAR_MIN);
  const totalWeight = keys.reduce((s, k) => s + spec.weights[k], 0);

  // Proportional initial fill
  for (const k of keys) {
    const share = Math.floor((pool * spec.weights[k]) / totalWeight);
    const added = Math.min(PILLAR_MAX - pillars[k], share);
    pillars[k] += added;
  }

  // Distribute remainder by descending weight
  let left = budget - usedPoints(pillars);
  const ordered = [...keys].sort((a, b) => spec.weights[b] - spec.weights[a]);
  let guard = 0;
  while (left > 0 && guard < 200) {
    let progressed = false;
    for (const k of ordered) {
      if (left <= 0) break;
      if (pillars[k] < PILLAR_MAX) {
        pillars[k] += 1;
        left -= 1;
        progressed = true;
      }
    }
    if (!progressed) break;
    guard++;
  }

  return pillars;
}

export function clampPillarsToBudget(pillars: ManagerialPillars, budget: number): ManagerialPillars {
  const next: ManagerialPillars = { ...pillars };
  const keys = PILLARS_META.map((m) => m.key);
  for (const k of keys) {
    next[k] = Math.max(PILLAR_MIN, Math.min(PILLAR_MAX, Math.round(next[k])));
  }
  while (usedPoints(next) > budget) {
    const highest = keys.reduce((best, k) => (next[k] > next[best] ? k : best), keys[0]);
    if (next[highest] <= PILLAR_MIN) break;
    next[highest] -= 1;
  }
  return next;
}

export function adjustPillar(dna: ManagerialDna, key: PillarKey, delta: number): ManagerialDna {
  const budget = totalPointBudget(dna.qualification, dna.pedigree);
  const cur = dna.pillars[key];
  const free = budget - usedPoints(dna.pillars);
  const nextVal =
    delta > 0
      ? Math.min(PILLAR_MAX, cur + Math.min(delta, Math.max(0, free)))
      : Math.max(PILLAR_MIN, cur + delta);
  if (nextVal === cur) return dna;
  return {
    ...dna,
    archetype: "custom",
    pillars: { ...dna.pillars, [key]: nextVal },
  };
}

export function suggestDnaForClub(reputation: number): { qualification: QualificationId; pedigree: PedigreeId } {
  if (reputation >= 85) return { qualification: "pro", pedigree: "international" };
  if (reputation >= 72) return { qualification: "continental", pedigree: "top_flight" };
  if (reputation >= 58) return { qualification: "national", pedigree: "domestic_pro" };
  if (reputation >= 42) return { qualification: "grassroots", pedigree: "semi_pro" };
  return { qualification: "none", pedigree: "outsider" };
}

export function pedigreeToBackground(pedigree: PedigreeId): Background {
  return PEDIGREES.find((p) => p.id === pedigree)?.mappedBackground ?? "coach";
}

export function createDefaultDna(reputation?: number): ManagerialDna {
  const suggested = reputation !== undefined ? suggestDnaForClub(reputation) : { qualification: "national" as QualificationId, pedigree: "domestic_pro" as PedigreeId };
  return {
    qualification: suggested.qualification,
    pedigree: suggested.pedigree,
    archetype: "balanced",
    pillars: distributePillars(suggested.qualification, suggested.pedigree, "balanced"),
  };
}

export function buildBackendProfile(
  draft: Omit<SavedManagerProfile, "id" | "label" | "updatedAt">,
): Profile {
  const { photo_data_url: _, ...look } = draft.appearance;
  return {
    first_name: draft.first_name.trim(),
    last_name: draft.last_name.trim(),
    birth_date: draft.birth_date || DEFAULT_MANAGER_DOB,
    gender: draft.gender as Gender,
    birth_city: draft.birth_city.trim(),
    birth_country: draft.birth_country.trim(),
    nationality: draft.nationality.trim() || draft.birth_country.trim(),
    background: pedigreeToBackground(draft.dna.pedigree),
    look,
  };
}

/* ===== Local Storage CRUD for Saved Manager Profiles ===== */

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

function defaultStorage(): StorageLike | null {
  try {
    return typeof window !== "undefined" ? window.localStorage : null;
  } catch {
    return null;
  }
}

/** Profiles that were saved before the appearance editor had five beards, three kinds of clothes and one pair of glasses. */
function modern({ attire, glasses, ...look }: ManagerAppearance & { attire?: string; glasses?: boolean }): ManagerAppearance {
  const beard = BEARDS.find(([name]) => name === { none: "Clean-shaven", full: "Full beard" }[look.facial_hair ?? ""])?.[1],
    outfit = OUTFITS.find(([name]) => name === { suit: "Suit and tie", knit: "Jumper" }[attire ?? ""])?.[1];
  return { ...look, ...beard, ...(outfit && { outfit }), ...(glasses && { eyewear: "glasses" }) };
}

export function listSavedProfiles(storage: StorageLike | null = defaultStorage()): SavedManagerProfile[] {
  if (!storage) return [];
  try {
    const raw = storage.getItem(PROFILES_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((x): x is SavedManagerProfile => Boolean(x && typeof x.id === "string" && typeof x.label === "string"))
      .map((x) => (x.appearance ? { ...x, appearance: modern(x.appearance) } : x))
      .sort((a, b) => (b.updatedAt ?? 0) - (a.updatedAt ?? 0));
  } catch {
    return [];
  }
}

function writeSavedProfiles(list: SavedManagerProfile[], storage: StorageLike | null = defaultStorage()): void {
  if (!storage) return;
  storage.setItem(PROFILES_STORAGE_KEY, JSON.stringify(list));
}

export function saveProfileRecord(
  record: Omit<SavedManagerProfile, "id" | "updatedAt"> & { id?: string },
  storage: StorageLike | null = defaultStorage(),
): { saved: SavedManagerProfile; list: SavedManagerProfile[] } {
  const existing = listSavedProfiles(storage);
  const id = record.id && existing.some((p) => p.id === record.id) ? record.id : `mgr-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
  const cleanLabel = record.label.trim() || `${record.first_name} ${record.last_name}`.trim() || "Manager Profile";
  const saved: SavedManagerProfile = {
    ...record,
    id,
    label: cleanLabel,
    updatedAt: Date.now(),
  };
  const next = [saved, ...existing.filter((p) => p.id !== id)];
  writeSavedProfiles(next, storage);
  return { saved, list: next };
}

export function renameProfileRecord(
  id: string,
  newLabel: string,
  storage: StorageLike | null = defaultStorage(),
): SavedManagerProfile[] {
  const trimmed = newLabel.trim();
  const existing = listSavedProfiles(storage);
  if (!trimmed) return existing;
  const next = existing.map((p) => (p.id === id ? { ...p, label: trimmed, updatedAt: Date.now() } : p));
  writeSavedProfiles(next, storage);
  return next;
}

export function deleteProfileRecord(
  id: string,
  storage: StorageLike | null = defaultStorage(),
): SavedManagerProfile[] {
  const next = listSavedProfiles(storage).filter((p) => p.id !== id);
  writeSavedProfiles(next, storage);
  return next;
}
