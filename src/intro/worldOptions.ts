import type { WorldSummary } from "../types";

export type DbKind = "main" | "seed" | "pack";

export interface WorldChoiceOption {
  key: DbKind;
  title: string;
  description: string;
}

export const DEFAULT_WORLD_DB: DbKind = "main";

export const WORLD_STEP_SUBTITLE =
  "Start from the main 2026/27 game database, generate a fictional world from a seed, or load a custom world pack.";

export const WORLD_CHOICES: readonly WorldChoiceOption[] = [
  {
    key: "main",
    title: "A brand-new world",
    description: "Start a new save using the main 2026/27 game database with a fresh random seed.",
  },
  {
    key: "seed",
    title: "From a seed",
    description: "Generate a fictional world from a number. The same seed always builds the same world.",
  },
  {
    key: "pack",
    title: "Load a database",
    description: "A custom world pack (.json or .rar) exported from the database editor, yours or someone else's.",
  },
];

export function worldBusyLabel(db: DbKind): string {
  if (db === "main") return "Loading main database…";
  if (db === "pack") return "Importing world…";
  return "Building the world…";
}

export function worldActionLabel(db: DbKind, alreadyReady: boolean): string {
  if (db === "pack") return "Choose file…";
  if (alreadyReady) return "Next";
  return db === "main" ? "Load world" : "Build world";
}

export function worldReadyNote(db: DbKind, world: Pick<WorldSummary, "seed" | "clubs" | "players">): string {
  const counts = `${world.clubs.toLocaleString()} clubs, ${world.players.toLocaleString()} players.`;
  if (db === "main") return `Loaded: main 2026/27 database, ${counts}`;
  return `Built: seed ${world.seed}, ${counts}`;
}

export function worldSummaryHeadline(db: DbKind, seed: number, startDateLabel: string): string {
  if (db === "main") return `Main 2026/27 database · starts ${startDateLabel}`;
  if (db === "pack") return `Custom database · starts ${startDateLabel}`;
  return `Seed ${seed} · starts ${startDateLabel}`;
}
