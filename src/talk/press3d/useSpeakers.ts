import { useEffect, useRef, useState } from "react";
import type { Seated } from "../../office/visitors";
import type { Turn, Who } from "../../types";
import { useVoice } from "../../voice/player";
import type { Reaction } from "./guest";
import { spoken } from "./plan";

/** The people in a picture of a talk, in the order of `people`. */
export interface Speakers {
  /** From -1 (cannot stand the manager) to 1 (a friend). `null` is somebody who has left. */
  feel(moods: (number | null)[]): void;
  react(i: number, kind: Reaction, after: number, strength?: number): void;
  speak(i: number, seconds: number): void;
  hush(): void;
}

/** The words of a talk move the people in its picture. Returns who speaks now. */
export function useSpeakers(
  guests: Speakers | undefined,
  {
    talk,
    people,
    turns,
    speakers,
    saying,
    aloud,
  }: {
    /** Number of the conversation. */
    talk: number;
    people: Seated[];
    turns: Turn[];
    /** Who said each line. */
    speakers: (Who | null)[];
    /** What the manager is saying, until the game has taken it in. */
    saying: string | null;
    /** A voice reads the lines. */
    aloud: boolean;
  },
) {
  const [speaker, setSpeaker] = useState<number | null>(null);
  // Somebody who goes gets angry first.
  const moods = people.map(({ warmth, left }) => (left ? null : warmth)),
    before = useRef<(number | null)[]>([]);
  useEffect(() => {
    if (!guests) return;
    const going = moods.map((m, i) => m === null && typeof before.current[i] === "number");
    before.current = moods;
    guests.feel(moods.map((m, i) => (going[i] ? -1 : m)));
    if (!going.includes(true)) return;
    going.forEach((g, i) => g && guests.react(i, "shake", 0));
    const timer = window.setTimeout(() => guests.feel(moods), 1900);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [guests, moods.join()]);

  // ------------------------------------------------------------- who speaks
  const timers = useRef<number[]>([]);
  const quiet = () => {
    timers.current.forEach(clearTimeout);
    timers.current = [];
  };
  useEffect(() => quiet, []);
  const seatOf = (who: Who | null | undefined) => people.findIndex((p) => who && who.kind === p.who.kind && who.id === p.who.id);
  function says(i: number, seconds: number) {
    setSpeaker(i);
    guests?.speak(i, seconds);
  }
  function hush() {
    quiet();
    setSpeaker(null);
    guests?.hush();
  }
  // While the manager speaks, they listen.
  useEffect(() => {
    if (saying) hush();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [saying]);

  /** Lines that the people at the desk have taken in already. */
  const heard = useRef<number | null>(null);
  useEffect(() => {
    if (!guests) return;
    const from = heard.current ?? Math.max(0, turns.length - 1),
      first = heard.current === null;
    heard.current = turns.length;
    if (turns.length <= from) return;
    quiet();
    let at = 0;
    turns.slice(from).forEach(({ user, mood, text }, k) => {
      const i = user ? -1 : seatOf(speakers[from + k]);
      if (i < 0) return;
      if (mood && !first) guests.react(i, mood > 0 ? "nod" : mood < -1 ? "jolt" : "shake", at, Math.min(1, 0.55 + Math.abs(mood) * 0.25));
      if (aloud) return;
      const seconds = spoken(text);
      timers.current.push(
        window.setTimeout(() => says(i, seconds), at * 1000),
        window.setTimeout(() => setSpeaker((s) => (s === i ? null : s)), (at + seconds) * 1000),
      );
      at += seconds + 0.5;
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [guests, turns.length]);

  // With a voice, whoever is heard moves.
  const voice = useVoice(),
    voiced = aloud && voice.speaking && voice.conv === talk && voice.turn !== null ? seatOf(speakers[voice.turn]) : -1;
  useEffect(() => {
    if (!aloud || !guests) return;
    if (voiced < 0) hush();
    else says(voiced, spoken(voice.text ?? ""));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [guests, aloud, voiced, voice.text]);
  return speaker;
}
