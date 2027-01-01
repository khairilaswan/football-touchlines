import { useEffect, useRef, useState } from "react";
import type { Presser, Turn } from "../types";
import { useVoice } from "../voice/player";
import { beats } from "./press3d/plan";

/** Seconds to call on somebody, before the press officer does. */
export const CHOICE = 8;
const TICK = 0.25;

/** The gap between an answer and the next question: first the room takes the answer in, then the hands go up and the time runs. */
export function usePressFloor({
  talk,
  turns,
  presser,
  aloud,
  held,
  onTimeUp,
}: {
  talk: number | undefined;
  turns: Turn[];
  presser: Presser | null;
  /** A voice reads the lines. */
  aloud: boolean;
  /** Something else is in front, so the time does not run. */
  held: boolean;
  onTimeUp: () => void;
}) {
  const waiting = presser?.hands ?? [],
    gap = waiting.length > 0;
  const [raised, setRaised] = useState(false);
  const [left, setLeft] = useState(CHOICE);
  const [eyed, setEyed] = useState(false);
  const voice = useVoice(),
    speaking = aloud && voice.speaking && voice.conv === talk;

  const seen = useRef(turns.length);
  /** When the lines of this gap have been said, by the clock of the page. */
  const said = useRef(0);
  useEffect(() => {
    const fresh = turns.slice(seen.current);
    seen.current = turns.length;
    setRaised(false);
    setLeft(CHOICE);
    setEyed(false);
    const last = beats(fresh, presser?.reporters ?? [], null, true, presser?.guest).beats.pop();
    said.current = performance.now() + 1000 * (last ? last.at + last.seconds : 1);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [talk, turns.length]);
  useEffect(() => {
    if (!gap || raised || speaking) return;
    // A voice takes a breath between two lines.
    const t = setTimeout(() => setRaised(true), Math.max(aloud ? 1200 : 0, said.current - performance.now()));
    return () => clearTimeout(t);
  }, [gap, raised, speaking, aloud, turns.length]);

  const runs = gap && raised && !held && !eyed && left > 0;
  useEffect(() => {
    if (!runs) return;
    const t = setInterval(() => !document.hidden && setLeft((s) => Math.max(0, s - TICK)), TICK * 1000);
    return () => clearInterval(t);
  }, [runs]);
  const up = useRef(onTimeUp);
  up.current = onTimeUp;
  const over = gap && left <= 0;
  useEffect(() => {
    if (over) up.current();
  }, [over]);

  return {
    /** Nobody has the floor: somebody can be called on. */
    gap,
    /** The hands that are up, once the room has taken the answer in. */
    hands: gap && raised ? waiting : [],
    left,
    /** The player is looking at somebody, so the time stands still. */
    eyed,
    look: setEyed,
  };
}
export type PressFloor = ReturnType<typeof usePressFloor>;
