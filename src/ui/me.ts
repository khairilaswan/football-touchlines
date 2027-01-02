import { useEffect, useState } from "react";
import { introApi } from "../intro/api";
import type { MyProfile, Profile } from "../intro/types";
import type { MatchLook } from "../types";

// The manager as a person, for every screen and room that shows one. The
// game is asked once, and again after a change of look or of manager.

/** Decides what the look leaves open in 3D, as the number of a player or of staff does for them. */
export const MANAGER_SEED = 7;

let mine: Promise<MyProfile | null> | null = null;
const waiting = new Set<() => void>();
const load = () =>
  (mine ??= introApi.myProfile().catch(() => {
    mine = null;
    return null;
  }));
export function forgetMe() {
  mine = null;
  waiting.forEach((again) => again());
}
if (typeof window !== "undefined") window.addEventListener("fsw-career-header", forgetMe);

/** The look as everybody else has one. Null for a career that never asked for it. */
export const myLook = ({ look }: Pick<Profile, "look">): MatchLook | null => (look.hair_style ? { ...look, build: look.build ?? "athletic" } : null);

export function useMe(wanted = true): MyProfile | null {
  const [me, setMe] = useState<MyProfile | null>(null);
  useEffect(() => {
    if (!wanted) return setMe(null);
    let gone = false;
    const again = () => void load().then((next) => gone || setMe(next));
    again();
    waiting.add(again);
    return () => {
      gone = true;
      waiting.delete(again);
    };
  }, [wanted]);
  return me;
}
