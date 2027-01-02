import { mostVisitors } from "../home/desk";
import type { Person } from "../talk/press3d/person";
import type { TalkView, Who } from "../types";

// Who sits across the desk in a conversation. No drawing in here.

export type Somebody = Exclude<Who, { kind: "user" }>;
/** Somebody at the desk, as the picture needs them. */
export interface Visitor extends Pick<Person, "sex" | "look"> {
  kind: Somebody["kind"];
  id: number;
}
export interface Seated {
  who: Somebody;
  name: string;
  role: string;
  /** From -1 (cannot stand the manager) to 1 (a friend). */
  warmth: number;
  left: boolean;
}

const clamp = (v: number) => Math.max(-1, Math.min(1, v));
/** `mood` is how they took the last words (-2 to 2), `tension` goes from -5 (warm) to 5, and `strain` counts what they sit through without patience. */
export const warmthOf = (mood = 0, tension = 0, strain = 0) => clamp(mood * 0.38 - tension * 0.1 - Math.min(0.6, strain * 0.3));

type Talk = Pick<TalkView, "method" | "place" | "room" | "with" | "with_name" | "with_role" | "tension" | "strain" | "walked_out">;
/** Everybody in a talk but the manager. */
export function everybody(view: Talk, moodOf: (who: Who) => number | undefined): Seated[] {
  const all = view.room?.members ?? [{ who: view.with, name: view.with_name, role: view.with_role, tension: view.tension, strain: view.strain, left: view.walked_out }];
  return all.flatMap(({ who, name, role, tension, strain, left }) => (who.kind === "user" ? [] : [{ who, name, role, left, warmth: warmthOf(moodOf(who), tension, strain) }]));
}

/** Nobody unless people sit in the office, face to face, and have a chair each. */
export function whoSits(view: Talk, moodOf: (who: Who) => number | undefined): Seated[] {
  if (view.method !== "face_to_face" || view.place !== "office") return [];
  const seated = everybody(view, moodOf);
  return seated.length <= mostVisitors ? seated : [];
}
