import { useEffect, useImperativeHandle, useRef, useState, type CSSProperties, type Ref } from "react";
import { lookFromSeed } from "../../components/Face";
import { facilitiesApi } from "../../facilities/api";
import type { PressBoard } from "../../facilities/types";
import { introApi } from "../../intro/api";
import { loadEntityCard } from "../../ui/EntityCard";
import { loadBrands } from "../../screens/career/live/three/brandArt";
import type { Quality } from "../../screens/career/live/three/quality";
import type { Presser, PressGuest, Turn } from "../../types";
import { motionReduced } from "../../ui/prefs";
import { useVoice } from "../../voice/player";
import { ANGLE, OnRecord, STYLE } from "../PressRoom";
import { aboutRoom, beats, isWoman, spoken, takes, whoSays, type Seat, type Voice } from "./plan";
import type { PressRoomView, PressSetup } from "./room";
import "./press3d.css";

/** Pixels that a name needs above its foot. */
const TAG = 44;

export interface PressRoomHandle {
  /** The manager gets up and goes. Resolves at the door. */
  leave(): Promise<void>;
}

const feeling = (warmth: number) => (warmth >= 3 ? ["🙂", "warm"] : warmth <= -3 ? ["😠", "cold"] : ["😐", "neutral"]);

async function crest({ club_id, kit, brand }: PressBoard, signal: AbortSignal) {
  if (!brand) return undefined;
  const side = { club_id, kit } as Parameters<typeof loadBrands>[0]["home"];
  return (await loadBrands({ home: side, away: side, visuals: { brands: [brand, brand] } }, signal).catch(() => undefined))?.[0];
}

/** The manager as the player made him or her, and one that stays the same when there is no such picture. */
async function manager(): Promise<PressSetup["manager"]> {
  const mine = await introApi.myProfile().catch(() => null);
  return { name: mine?.name ?? "", sex: mine?.profile.gender === "female" ? "woman" : "man", look: mine?.profile.look ?? lookFromSeed("manager"), glasses: false };
}

/** Whoever sits beside the manager, with the face from the rest of the game. */
async function beside(guest: PressGuest | null | undefined): Promise<PressSetup["guest"]> {
  if (!guest || !("id" in guest.who)) return undefined;
  const { kind, id } = guest.who,
    player = kind === "player",
    card = player || kind === "staff" ? await loadEntityCard(kind, id).catch(() => null) : null;
  return { name: guest.name, role: guest.role, seed: id, sex: !player && isWoman(guest.name) ? "woman" : "man", look: card?.look ?? lookFromSeed(`${kind}-${id}`) };
}

/** A press conference in 3D. The words stay in the hands of the chat beside it. */
export default function PressRoom3D({
  talk,
  turns,
  presser,
  open,
  busy,
  saying,
  aloud,
  hands,
  quality,
  onPickReporter,
  onLook,
  onReady,
  onLost,
  onSlow,
  handle,
}: {
  /** Number of the conversation. */
  talk: number;
  turns: Turn[];
  presser: Presser;
  open: boolean;
  /** An answer is on its way. */
  busy: boolean;
  /** What the manager is saying, until the game has taken it in. */
  saying: string | null;
  /** A voice reads the lines. */
  aloud: boolean;
  /** Whose hands are up now. */
  hands: number[];
  quality: Quality;
  onPickReporter: (reporter: number) => void;
  /** The player looks at somebody who can be called on. */
  onLook: (at: boolean) => void;
  /** The room is there to be seen, or gone again. */
  onReady: (ready: boolean) => void;
  onLost: () => void;
  onSlow: () => void;
  handle: Ref<PressRoomHandle>;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [view, setView] = useState<PressRoomView | null>(null);
  const [colour, setColour] = useState<string>();
  const [seat, setSeat] = useState<Seat>("mine");
  const [hover, setHover] = useState<number | null>(null);
  const [speaker, setSpeaker] = useState<number | "guest" | null>(null);
  const [leaving, setLeaving] = useState(false);
  const tags = useRef(new Map<number | "guest", HTMLSpanElement>());
  const { reporters, guest } = presser;
  // Nobody asks anything before the manager sits down.
  const floor = open && !presser.seating ? (presser.current?.by ?? null) : null;
  const may = (i: number) => open && !busy && !leaving && !!presser.hands?.includes(i);
  function call(i: number) {
    if (may(i)) onPickReporter(i);
  }
  const now = useRef({ call, onLost, onSlow, onReady, seat });
  now.current = { call, onLost, onSlow, onReady, seat };

  useEffect(() => {
    // A canvas whose picture was given back can not be drawn on again, so each room gets its own.
    const canvas = document.createElement("canvas"),
      stop = new AbortController();
    const lost = () => !stop.signal.aborted && now.current.onLost();
    void (async () => {
      const [room, board, boss, mate] = await Promise.all([import("./room"), facilitiesApi.pressBoard(), manager(), beside(guest)]);
      if (!board) throw new Error("No club, no press room");
      if (stop.signal.aborted) return;
      setColour(board.kit_primary);
      const [people, brand] = await Promise.all([room.loadPress(stop.signal), crest(board, stop.signal)]);
      if (stop.signal.aborted) return room.forget(people);
      host.current!.replaceChildren(canvas);
      const next = await room.mountPress(
        canvas,
        {
          club: { name: board.name, primary: board.kit_primary, secondary: board.kit_secondary, brand },
          reputation: board.reputation,
          reporters,
          face: (id) => lookFromSeed(`journalist-${id}`),
          manager: boss,
          guest: mate,
          // The same strangers for as long as this conference lasts
          seed: (talk * 2654435761 + board.club_id) >>> 0,
          house: board.club_id,
          occasion: presser.occasion,
          seat: now.current.seat,
          quality,
          still: motionReduced(),
        },
        people,
        {
          pick: (i) => now.current.call(i),
          hover: setHover,
          drawn(where) {
            for (const [i, tag] of tags.current) {
              const at = where(i);
              tag.style.visibility = at ? "visible" : "hidden";
              if (at) tag.style.transform = `translate(${at[0].toFixed(1)}px, ${Math.max(TAG, at[1]).toFixed(1)}px) translate(-50%, -100%)`;
            }
          },
          slow: () => now.current.onSlow(),
          lost,
        },
        stop.signal,
      );
      if (next && !stop.signal.aborted) setView(next);
    })().catch((e) => {
      if (stop.signal.aborted) return;
      console.warn("No press room", e);
      lost();
      stop.abort();
    });
    return () => {
      stop.abort();
      canvas.remove();
      setView(null);
    };
    // The room is built once for a conference. What changes in it comes through the effects below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [talk, quality]);

  useEffect(() => {
    view?.feel({ heat: presser.heat, warmth: reporters.map((r) => r.warmth), asking: floor, hands: open ? hands : [] });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, presser, open, floor, hands.length]);
  useEffect(() => {
    if (!view) return;
    now.current.onReady(true);
    return () => now.current.onReady(false);
  }, [view]);
  const choosing = hover !== null && may(hover);
  useEffect(() => onLook(choosing), [onLook, choosing, hover]);
  useEffect(() => view?.sit(seat), [view, seat]);
  useEffect(() => view?.thinking(busy), [view, busy]);

  // ------------------------------------------------------------- who speaks
  const timers = useRef<number[]>([]);
  function quiet() {
    timers.current.forEach(clearTimeout);
    timers.current = [];
  }
  useEffect(() => quiet, []);
  function says(who: Voice, seconds: number) {
    setSpeaker(who === "manager" ? null : who);
    view?.speak(who, seconds);
  }
  /** The manager answers while the game still thinks about it. */
  const heard = useRef(false);
  useEffect(() => {
    if (!saying) return;
    heard.current = true;
    quiet();
    says("manager", spoken(saying));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [saying]);

  /** Lines and mood that the room has seen already. */
  const seen = useRef<{ turns: number; heat: number; warmth: number[] } | null>(null);
  useEffect(() => {
    if (!view) return;
    const before = seen.current;
    seen.current = { turns: turns.length, heat: presser.heat, warmth: reporters.map((r) => r.warmth) };
    const first = !before?.turns,
      // Somebody who opens the room sees the question that is on the table.
      from = first ? Math.max(0, turns.length - 1) : before!.turns;
    if (turns.length <= from) return;
    const fresh = turns.slice(from),
      { beats: order, landed } = beats(fresh, reporters, floor, heard.current, guest);
    heard.current = false;
    if (!first) {
      view.react(takes(aboutRoom(turns, from), presser.heat - before!.heat), landed);
      reporters.forEach((r, i) => {
        const change = r.warmth - (before!.warmth[i] ?? r.warmth);
        if (change) view.one(i, change > 0 ? "nod" : "shake", landed + 0.3, 1);
      });
    }
    if (aloud) return;
    quiet();
    for (const { who, at, seconds } of order) {
      timers.current.push(window.setTimeout(() => says(who, seconds), at * 1000));
      if (who !== "manager") timers.current.push(window.setTimeout(() => setSpeaker((s) => (s === who ? null : s)), (at + seconds) * 1000));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, turns.length]);

  // With a voice, whoever is heard moves.
  const voice = useVoice(),
    line = aloud && voice.speaking && voice.conv === talk && voice.turn !== null ? turns[voice.turn] : undefined,
    voiced = line ? whoSays(line, reporters, floor, guest) : null;
  useEffect(() => {
    if (!aloud) return;
    if (voiced === null) setSpeaker(null);
    else says(voiced, spoken(voice.text ?? ""));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, aloud, voiced, voice.text]);

  useImperativeHandle(
    handle,
    () => ({
      async leave() {
        if (!view) return;
        quiet();
        setSpeaker(null);
        setLeaving(true);
        await view.leave();
      },
    }),
    [view],
  );

  // From the seats of the press a name would hang in front of the manager.
  const shown = leaving ? [] : [...new Set(seat === "mine" ? [floor, speaker, hover] : [hover])].filter((i): i is number | "guest" => i !== null && (i === "guest" || i < reporters.length));
  return (
    <section className="press3d" aria-label="Press room" style={{ "--kit": colour, visibility: view ? undefined : "hidden" } as CSSProperties}>
      <div ref={host} className="press3d-canvas" role="img" aria-label={`The press room, seen from ${seat === "mine" ? "your chair" : "the seats of the press"}. Everybody in it is in the list below.`} />
      <div className="press3d-tags" aria-hidden="true">
        {view &&
          shown.map((i) => (
            <span
              key={i}
              ref={(el) => {
                if (el) tags.current.set(i, el);
                else tags.current.delete(i);
              }}
              className={`press3d-tag${i === floor ? " is-asking" : ""}${i === speaker ? " is-speaking" : ""}`}
              // Until the next picture puts it in its place
              style={{ visibility: "hidden" }}
            >
              <b>{i === "guest" ? guest?.name : reporters[i].name}</b>
              <small>{i === "guest" ? guest?.role : i === hover && may(i) ? "Click to call on" : reporters[i].outlet}</small>
            </span>
          ))}
      </div>
      <div className="press3d-top">
        <div className="press3d-seats" role="group" aria-label="Camera">
          {(
            [
              ["mine", "Your seat"],
              ["press", "Press seats"],
            ] as const
          ).map(([id, label]) => (
            <button key={id} type="button" aria-pressed={seat === id} disabled={!view || leaving} onClick={() => setSeat(id)}>
              {label}
            </button>
          ))}
        </div>
        {(presser.stances.length > 0 || presser.caught_out > 0) && (
          <details className="press3d-record press-room">
            <summary>On the record</summary>
            <OnRecord presser={presser} />
          </details>
        )}
      </div>
      <ul className="press3d-list plain" aria-label="Reporters">
        {reporters.map((r, i) => {
          const [face, word] = feeling(r.warmth),
            [style, about] = STYLE[r.style];
          return (
            <li key={r.id}>
              <button
                type="button"
                className={i === floor ? "is-asking" : hands.includes(i) ? "is-up" : ""}
                aria-disabled={!may(i)}
                aria-current={i === floor || undefined}
                aria-label={`${i === floor ? "Asking now: " : may(i) ? "Call on " : ""}${r.name}, ${r.outlet}. ${style}, ${word} towards you. Wants to talk about: ${ANGLE[r.angle] ?? r.angle}`}
                data-tip={`${style}. ${about} Wants to talk about: ${ANGLE[r.angle] ?? r.angle}.`}
                onClick={() => call(i)}
                onMouseEnter={() => setHover(i)}
                onMouseLeave={() => setHover(null)}
                // After a click the focus stays here, and that is nobody looking.
                onFocus={(e) => e.currentTarget.matches(":focus-visible") && setHover(i)}
                onBlur={() => setHover(null)}
              >
                <span className="face" aria-hidden="true">
                  {i === floor ? "🎤" : hands.includes(i) ? "✋" : face}
                </span>
                <span className="name">
                  <b>{r.name}</b>
                  <small>{r.outlet}</small>
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
