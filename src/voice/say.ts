import { createElement, useEffect, useState } from "react";
import { noteSettings, speak } from "./player";
import { voiceApi, type SayLine, type VoiceArea, type VoiceConfig } from "./api";
import type { Shout, Who } from "../types";

/**
 * Reads the lines of a scene aloud, in order: a team talk and the answers,
 * a touchline shout and who shouts back, the bench, the officials, the
 * assistant, a Kickfeed post. The words are already on screen; this only
 * adds the voice, and does nothing when that part is switched off in
 * Options > Voice and sound. Never throws.
 */
export async function sayLines(area: VoiceArea, lines: SayLine[], room?: string | null) {
  const real = lines.filter((l) => l.text && l.text.trim() && (l.who || l.name || l.persona));
  if (real.length === 0) return;
  try {
    const utts = await voiceApi.say(area, real, room ?? null);
    for (const u of utts) {
      noteSettings(u);
      speak(u);
    }
  } catch {
    /* the words are on screen either way */
  }
}

/** Lines of a scene that several people answer at once: the first answer in
 * full, the rest only their first sentence (so a team talk is not ten speeches). */
export function answers(said: { speaker: string | null | undefined; text: string }[], firstFull = 1): SayLine[] {
  return said
    .filter((s) => s.speaker)
    .map((s, i) => ({ name: s.speaker ?? null, text: s.text, short: i >= firstFull }));
}

/** How a manager's tone sounds when read aloud. */
export function shoutTone(t: Shout | null | undefined): string | null {
  switch (t) {
    case "fire_up":
      return "excited";
    case "demand_more":
      return "annoyed";
    case "rage":
      return "angry";
    case "praise":
    case "encourage":
      return "warm";
    case "calm_down":
      return "calm";
    case "focus":
      return "firm";
    default:
      return null;
  }
}

/** The voice settings, shared by every screen; refreshed when Options saves them. */
let cached: VoiceConfig | null = null;
let loading: Promise<VoiceConfig | null> | null = null;
const watchers = new Set<(c: VoiceConfig | null) => void>();

function loadConfig(): Promise<VoiceConfig | null> {
  loading ??= voiceApi
    .config()
    .then((c) => {
      cached = c;
      watchers.forEach((w) => w(c));
      return c;
    })
    .catch(() => null)
    .finally(() => {
      loading = null;
    });
  return loading;
}

/** Options > Voice and sound saved new settings. */
export function voiceConfigChanged(c: VoiceConfig) {
  cached = c;
  watchers.forEach((w) => w(c));
}

export function useVoiceConfig(): VoiceConfig | null {
  const [c, setC] = useState(cached);
  useEffect(() => {
    watchers.add(setC);
    if (!cached) loadConfig();
    return () => {
      watchers.delete(setC);
    };
  }, []);
  return c;
}

/** Reads one Kickfeed post or comment in its author's voice. */
export function readAloud(by: { who: Who | null; name: string }, text: string) {
  sayLines("kickfeed", [by.who && by.who.kind !== "user" ? { who: by.who, text } : { name: by.name, text }], "none");
}

/** A small ♪ button that reads a post or comment aloud (only shown when Kickfeed's voice is on). */
export function ReadAloud({ by, text }: { by: { who: Who | null; name: string }; text: string }) {
  const c = useVoiceConfig();
  if (!c || c.engine === "off" || !c.kickfeed) return null;
  return createElement(
    "button",
    { type: "button", className: "kf-link kf-read", "data-tip": "Read it aloud", "aria-label": "Read it aloud", onClick: () => readAloud(by, text) },
    "♪",
  );
}
