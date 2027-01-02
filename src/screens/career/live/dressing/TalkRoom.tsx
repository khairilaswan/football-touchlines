import { useEffect, useImperativeHandle, useRef, useState, type CSSProperties, type Ref } from "react";
import { api } from "../../../../api";
import { facilitiesApi } from "../../../../facilities/api";
import type { Id, LiveSnapshot, LiveStart, Shout, TalkPhase } from "../../../../types";
import { motionReduced } from "../../../../ui/prefs";
import { useVoice } from "../../../../voice/player";
import { useVoiceConfig } from "../../../../voice/say";
import type { Quality } from "../three/quality";
import type { TeamEmotion } from "../../../../matchday";
import { changes, heard, landed, manner, posture, seconds, spirits } from "./mood";
import type { TalkRoomView } from "./room";
import { roomFor } from "./talkView";
import "./dressing.css";

/** Pixels that a name needs above its foot. */
const TAG = 44;

/** What the talk tells the room. */
export interface TalkRoomHandle {
  /** The manager has spoken: to one man or to all, and he may have `named` some of them. */
  hear(tone: Shout, to: Id | null, named: Id[]): void;
  /** What it did, by the game: how everybody feels now, and what they say. */
  answer(feelings: [Id, number][] | undefined, said: { speaker: string | null; text: string }[]): void;
  /** Nothing came of it. */
  silence(): void;
}

/** The dressing room in 3D behind a team talk. The words stay in the hands of the talk itself. */
export default function TalkRoom({
  start,
  emotion,
  side,
  phase,
  snapshot,
  quality,
  who,
  onWho,
  open,
  name,
  covered,
  onLost,
  onSlow,
  handle,
}: {
  start: LiveStart;
  emotion?: TeamEmotion;
  side: number;
  phase: TalkPhase;
  snapshot: LiveSnapshot;
  quality: Quality;
  who: Id | null;
  onWho: (id: Id | null) => void;
  /** Whom the manager can have a word with. */
  open: ReadonlySet<Id>;
  name: (id: Id) => string;
  /** Share of the picture that the words cover, from below. */
  covered: number;
  onLost: () => void;
  onSlow: () => void;
  handle: Ref<TalkRoomHandle>;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [view, setView] = useState<TalkRoomView | null>(null);
  const [walking, setWalking] = useState(false);
  const [hover, setHover] = useState<Id | null>(null);
  const [speaker, setSpeaker] = useState<Id | null>(null);
  /** How each man feels by the game, and his mood in the career. */
  const feelings = useRef(new Map<Id, number>());
  const morale = useRef(new Map<Id, number>());
  const [known, setKnown] = useState(0);
  const tags = useRef(new Map<Id, HTMLSpanElement>());
  const now = useRef({ onWho, open, onLost, onSlow, snapshot });
  now.current = { onWho, open, onLost, onSlow, snapshot };
  const sheet = side === 0 ? start.home : start.away;
  const squad = [...sheet.starters, ...sheet.bench];

  useEffect(() => {
    let gone = false;
    void Promise.all([api.talkFeelings().catch(() => null), api.squadMoods().catch(() => null)]).then(([felt, moods]) => {
      if (gone) return;
      // A talk may have been answered before this came.
      if (!feelings.current.size) feelings.current = new Map(felt ?? now.current.snapshot.players.map((p) => [p.id, p.mood ?? 0]));
      morale.current = new Map(moods ?? []);
      setKnown((n) => n + 1);
    });
    return () => {
      gone = true;
    };
  }, []);

  useEffect(() => {
    // A canvas whose picture was given back can not be drawn on again, so each room gets its own.
    const canvas = document.createElement("canvas"),
      stop = new AbortController();
    const lost = () => !stop.signal.aborted && now.current.onLost();
    void (async () => {
      const [room3d, estate, info] = await Promise.all([
        import("./room"),
        side === 0 ? facilitiesApi.view().catch(() => null) : null,
        side === 0 ? facilitiesApi.info().catch(() => null) : null,
      ]);
      const [team, rows] = await Promise.all([
        room3d.loadTeam({ start }, stop.signal),
        phase === "pre_match" ? api.squad(sheet.club_id).catch(() => []) : [],
      ]);
      if (stop.signal.aborted) return room3d.forget(team);
      host.current!.replaceChildren(canvas);
      const next = await room3d.mountTalk(
        canvas,
        {
          start,
          side,
          quality,
          phase,
          emotion,
          age: new Map(rows.map((p) => [p.id, p.age])),
          snapshot: now.current.snapshot,
          room: roomFor(start, side, estate, info),
          still: motionReduced(),
          state(id) {
            const p = now.current.snapshot.players.find((a) => a.id === id);
            return { played: phase === "pre_match" ? 0 : 60 * (p?.minutes ?? 0) };
          },
        },
        team,
        {
          pick(id) {
            if (id === null || now.current.open.has(id)) now.current.onWho(id);
          },
          hover: setHover,
          walking: setWalking,
          drawn(where) {
            for (const [id, tag] of tags.current) {
              const at = where(id);
              tag.style.visibility = at ? "visible" : "hidden";
              // A tall man close by has his head at the edge of the picture, and his name stays in it.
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
      console.warn("No dressing room", e);
      lost();
      stop.abort();
    });
    return () => {
      stop.abort();
      canvas.remove();
      setWalking(false);
      setView(null);
    };
    // The room is built once for a talk. What changes in it comes through the effects below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [start, side, phase, quality]);

  const lead = snapshot.score[side] - snapshot.score[1 - side];
  const players = new Map(snapshot.players.map((p) => [p.id, p]));
  const spirit = (id: Id) => spirits({ phase, lead, emotion }, feelings.current.get(id) ?? 0, morale.current.get(id) ?? 0, players.get(id));
  useEffect(() => {
    if (!view) return;
    for (const { id } of squad) {
      const s = spirit(id);
      view.feel(id, s, posture(s, view.own(id)));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, known, snapshot, emotion]);
  useEffect(() => view?.choose(who), [view, who]);
  useEffect(() => view?.cover(covered), [view, covered]);

  // Whoever answers, answers in turn: with the voice where there is one, or for as long as his words take to read.
  const timers = useRef<number[]>([]);
  const quiet = () => {
    timers.current.forEach(clearTimeout);
    timers.current = [];
  };
  useEffect(() => quiet, []);
  const config = useVoiceConfig(),
    aloud = !!config && config.engine !== "off" && config.team_talks;
  const voice = useVoice();
  useEffect(() => view?.listening(aloud && voice.speaking), [view, aloud, voice.speaking]);
  const voiced = aloud && voice.speaking ? (squad.find((p) => name(p.id) === voice.speaker)?.id ?? null) : null;
  useEffect(() => {
    if (!aloud) return;
    setSpeaker(voiced);
    if (voiced !== null) view?.speak(voiced, 0, seconds(voice.text ?? ""));
  }, [view, aloud, voiced, voice.text]);

  useImperativeHandle(
    handle,
    () => ({
      hear(tone, to, named) {
        if (!view) return;
        view.thinking(true);
        if (to !== null) {
          view.react(to, heard(tone, view.own(to)), 0.1);
          // A shout at one man makes the others look up.
          if (tone === "rage") for (const { id } of squad) if (id !== to) view.react(id, "start", 0.15 + 0.3 * view.own(id), 0.45);
          return;
        }
        for (const { id } of squad) view.react(id, named.includes(id) ? "attend" : heard(tone, view.own(id)), 0.1 + 0.7 * ((view.own(id) * 5.7) % 1));
      },
      answer(felt, said) {
        view?.thinking(false);
        const after = new Map(felt ?? feelings.current),
          moved = changes(feelings.current, after);
        feelings.current = after;
        setKnown((n) => n + 1);
        if (!view) return;
        quiet();
        for (const [id, change] of moved) {
          const own = view.own(id),
            kind = landed(change, own);
          if (kind) view.react(id, kind, 0.15 + 1.3 * ((own * 3.3) % 1), Math.min(1, 0.6 + 2 * Math.abs(change)));
        }
        if (aloud) return;
        let at = 0.7;
        for (const { speaker: by, text } of said) {
          const id = squad.find((p) => name(p.id) === by)?.id,
            long = seconds(text);
          if (id === undefined) continue;
          const [from, to] = [at * 1000, (at + long) * 1000];
          timers.current.push(
            window.setTimeout(() => (setSpeaker(id), view.speak(id, 0, long)), from),
            window.setTimeout(() => setSpeaker((s) => (s === id ? null : s)), to),
          );
          at += long + 0.5;
        }
      },
      silence: () => view?.thinking(false),
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [view, aloud, snapshot],
  );

  const shown = [...new Set([who, speaker, hover])].filter((id): id is Id => id !== null);
  return (
    <>
      <div
        ref={host}
        className="talk-canvas"
        role="img"
        aria-label={`${sheet.name} in the dressing room. Pick a player here or in the list to have a word with him.`}
      />
      {!view && <p className="talk-wait">The squad gathers in the dressing room…</p>}
      {walking && view && (
        <button type="button" className="secondary small talk-skip" onClick={view.enter}>Skip walk</button>
      )}
      <div className="talk-tags" aria-hidden="true" style={{ "--kit": sheet.kit_primary } as CSSProperties}>
        {view &&
          shown.map((id) => (
            <span
              key={id}
              ref={(el) => {
                if (el) tags.current.set(id, el);
                else tags.current.delete(id);
              }}
              className={`talk-tag${id === who ? " is-chosen" : ""}${id === speaker ? " is-speaking" : ""}`}
              // Until the next picture puts it in its place
              style={{ visibility: "hidden" }}
            >
              <b>{name(id)}</b>
              <small>{open.has(id) ? manner(spirit(id), phase) : "Not here for a word"}</small>
            </span>
          ))}
      </div>
    </>
  );
}
