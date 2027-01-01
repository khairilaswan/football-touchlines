import { useEffect, useRef, useState, type CSSProperties } from "react";
import { facilitiesApi } from "../facilities/api";
import { tidy } from "../home/looks";
import { planOf } from "../home/plans";
import type { HomeViewer } from "../home/viewer";
import type { Quality } from "../screens/career/live/three/quality";
import { crest, faceOf } from "../talk/press3d/faces";
import { spoken } from "../talk/press3d/plan";
import type { Turn, Who } from "../types";
import { motionReduced } from "../ui/prefs";
import { useVoice } from "../voice/player";
import type { Reception } from "./company";
import { loadOffice } from "./office";
import { isDark } from "./OfficeStage";
import type { Seated } from "./visitors";
import "../talk/press3d/press3d.css";
import "./office.css";

/** Pictures a second, while the AI writes, and for those who want no movement. */
const PACE = 30,
  THINKING = 22,
  STILL = 12;
/** Pixels that a name needs above its foot. */
const TAG = 40;

/** A meeting in the office. Whoever came sits across the desk, and the words stay in the chat beside it. */
export default function OfficeMeeting({
  talk,
  people,
  turns,
  speakers,
  saying,
  busy,
  aloud,
  quality,
  onLost,
  onSlow,
}: {
  /** Number of the conversation. */
  talk: number;
  people: Seated[];
  turns: Turn[];
  /** Who said each line. */
  speakers: (Who | null)[];
  /** What the manager is saying, until the game has taken it in. */
  saying: string | null;
  /** An answer is on its way. */
  busy: boolean;
  /** A voice reads the lines. */
  aloud: boolean;
  quality: Quality;
  onLost: () => void;
  onSlow: () => void;
}) {
  const host = useRef<HTMLDivElement>(null),
    tags = useRef<(HTMLSpanElement | null)[]>([]);
  const [scene, setScene] = useState<{ viewer: HomeViewer; guests: Reception } | null>(null),
    [colour, setColour] = useState<string>(),
    [speaker, setSpeaker] = useState<number | null>(null);
  const now = useRef({ people, onLost, onSlow });
  now.current = { people, onLost, onSlow };
  /** Somebody new needs a chair, and so another picture. */
  const list = people.map(({ who }) => `${who.kind}-${who.id}`).join();

  useEffect(() => {
    const canvas = document.createElement("canvas"),
      stop = new AbortController(),
      { signal } = stop,
      { people } = now.current;
    let viewer: HomeViewer | undefined;
    const lost = (e?: unknown) => {
      if (signal.aborted) return;
      if (e) console.warn("No meeting in 3D", e);
      now.current.onLost();
    };
    void (async () => {
      const [home, board, { mountHome }, { receive }, { loadPress, forget }, visitors] = await Promise.all([
        loadOffice(),
        facilitiesApi.pressBoard(),
        import("../home/viewer"),
        import("./company"),
        import("../talk/press3d/room"),
        Promise.all(people.map(async ({ who, name }) => ({ kind: who.kind, id: who.id, ...(await faceOf(who, name)) }))),
      ]);
      if (!board) throw new Error("No club, no office");
      if (signal.aborted) return;
      setColour(board.kit_primary);
      const [wardrobe, brand] = await Promise.all([loadPress(signal), crest(board, signal)]);
      if (signal.aborted) return forget(wardrobe);
      const plan = planOf(home),
        look = tidy(plan, home.look),
        still = motionReduced();
      host.current!.replaceChildren(canvas);
      try {
        viewer = mountHome(canvas, home, plan, look, quality, { evening: isDark(home.minute), mode: "seat", visitors: people.length }, { select() {}, moved() {}, entered() {}, lost, slow: () => now.current.onSlow() });
      } catch (e) {
        forget(wardrobe);
        throw e;
      }
      const guests = receive(wardrobe, { name: board.name, primary: board.kit_primary, secondary: board.kit_secondary, brand }, visitors, look.pieces.find((p) => p.kind === "office_desk")!, quality, still, (i, x, y) => {
        const tag = tags.current[i];
        if (!tag) return;
        const { clientWidth: w, clientHeight: h } = canvas;
        tag.style.visibility = Math.abs(x) < 1 && y > -1 && y < 1.5 ? "visible" : "hidden";
        tag.style.transform = `translate(${((x * 0.5 + 0.5) * w).toFixed(1)}px, ${Math.max(TAG, (0.5 - y * 0.5) * h).toFixed(1)}px) translate(-50%, -100%)`;
      });
      viewer.receive(guests.company);
      viewer.pace(still ? STILL : PACE);
      setScene({ viewer, guests });
    })().catch(lost);
    return () => {
      stop.abort();
      viewer?.dispose();
      canvas.remove();
      setScene(null);
    };
  }, [list, quality]);

  useEffect(() => {
    if (!motionReduced()) scene?.viewer.pace(busy ? THINKING : PACE);
  }, [scene, busy]);

  // Somebody who goes gets angry first.
  const moods = people.map(({ warmth, left }) => (left ? null : warmth)),
    before = useRef<(number | null)[]>([]);
  useEffect(() => {
    if (!scene) return;
    const going = moods.map((m, i) => m === null && typeof before.current[i] === "number");
    before.current = moods;
    scene.guests.feel(moods.map((m, i) => (going[i] ? -1 : m)));
    if (!going.includes(true)) return;
    going.forEach((g, i) => g && scene.guests.react(i, "shake", 0));
    const timer = window.setTimeout(() => scene.guests.feel(moods), 1900);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scene, moods.join()]);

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
    scene?.guests.speak(i, seconds);
  }
  function hush() {
    quiet();
    setSpeaker(null);
    scene?.guests.hush();
  }
  // While the manager speaks, they listen.
  useEffect(() => {
    if (saying) hush();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [saying]);

  /** Lines that the people at the desk have taken in already. */
  const heard = useRef<number | null>(null);
  useEffect(() => {
    if (!scene) return;
    const from = heard.current ?? Math.max(0, turns.length - 1),
      first = heard.current === null;
    heard.current = turns.length;
    if (turns.length <= from) return;
    quiet();
    let at = 0;
    turns.slice(from).forEach(({ user, mood, text }, k) => {
      const i = user ? -1 : seatOf(speakers[from + k]);
      if (i < 0) return;
      if (mood && !first) scene.guests.react(i, mood > 0 ? "nod" : mood < -1 ? "jolt" : "shake", at, Math.min(1, 0.55 + Math.abs(mood) * 0.25));
      if (aloud) return;
      const seconds = spoken(text);
      timers.current.push(
        window.setTimeout(() => says(i, seconds), at * 1000),
        window.setTimeout(() => setSpeaker((s) => (s === i ? null : s)), (at + seconds) * 1000),
      );
      at += seconds + 0.5;
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scene, turns.length]);

  // With a voice, whoever is heard moves.
  const voice = useVoice(),
    voiced = aloud && voice.speaking && voice.conv === talk && voice.turn !== null ? seatOf(speakers[voice.turn]) : -1;
  useEffect(() => {
    if (!aloud || !scene) return;
    if (voiced < 0) hush();
    else says(voiced, spoken(voice.text ?? ""));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scene, aloud, voiced, voice.text]);

  const here = people.filter((p) => !p.left);
  return (
    <>
      <section className="press3d office-meeting" aria-label="Your office" style={{ "--kit": colour, visibility: scene ? undefined : "hidden" } as CSSProperties}>
        <div
          ref={host}
          className="press3d-canvas"
          role="img"
          aria-label={here.length ? `Your office, seen from your chair. Across the desk: ${here.map((p) => p.name).join(" and ")}.` : "Your office, seen from your chair. The chairs across the desk are empty."}
        />
        <div className="press3d-tags" aria-hidden="true">
          {people.map((p, i) =>
            p.left ? null : (
              <span key={`${p.who.kind}-${p.who.id}`} ref={(el) => void (tags.current[i] = el)} className={`press3d-tag${i === speaker ? " is-speaking" : ""}`} style={{ visibility: "hidden" }}>
                <b>{p.name}</b>
                <small>{p.role}</small>
              </span>
            ),
          )}
        </div>
      </section>
      <div className={`press-loading${scene ? " is-done" : ""}`} role="status" aria-hidden={!!scene || undefined}>
        <p>{people.length > 1 ? "They come in and sit down…" : `${people[0].name} comes in and sits down…`}</p>
        <span className="bar" aria-hidden="true">
          <i />
        </span>
      </div>
    </>
  );
}
