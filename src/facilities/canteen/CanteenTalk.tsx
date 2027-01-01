import { useEffect, useRef, useState, type CSSProperties } from "react";
import type { Seated } from "../../office/visitors";
import type { Quality } from "../../screens/career/live/three/quality";
import { useSpeakers, type Speakers } from "../../talk/press3d/useSpeakers";
import type { Turn, Who } from "../../types";
import { motionReduced } from "../../ui/prefs";
import { facilitiesApi } from "../api";
import { spread } from "./canteen";
import type { CanteenView, Eater } from "./room";
import "../../talk/press3d/press3d.css";

/** Pixels that a name needs above its foot. */
const TAG = 40;

const eater = ({ who }: Seated): Eater => ({ staff: who.kind === "staff", id: who.id });

/** A chat over lunch, from the chair at the end of the table. The words stay in the chat beside it. */
export default function CanteenTalk({
  people,
  busy,
  quality,
  onLost,
  onSlow,
  ...words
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
  const [scene, setScene] = useState<{ view: CanteenView; guests: Speakers }>(),
    [colour, setColour] = useState<string>();
  const now = useRef({ people, onLost, onSlow });
  now.current = { people, onLost, onSlow };

  useEffect(() => {
    const canvas = document.createElement("canvas"),
      stop = new AbortController(),
      { signal } = stop;
    const lost = (e?: unknown) => {
      if (signal.aborted) return;
      if (e) console.warn("No lunch in 3D", e);
      now.current.onLost();
    };
    void (async () => {
      const [canteen, { forget, loadCanteen, mountCanteen }] = await Promise.all([facilitiesApi.canteen(), import("./room")]);
      const first = eater(now.current.people[0]),
        joined = canteen.tables.findIndex((t) => t.staff === first.staff && t.seats.includes(first.id));
      if (joined < 0) throw new Error("Nobody of this talk sits in the canteen");
      if (signal.aborted) return;
      setColour(canteen.kit_primary);
      const art = await loadCanteen(canteen, signal);
      if (signal.aborted) return forget(art);
      host.current!.replaceChildren(canvas);
      const view = await mountCanteen(
        canvas,
        canteen,
        art,
        { quality, still: motionReduced(), joined },
        {
          pick() {},
          hover() {},
          drawn: ({ person }) =>
            spread(now.current.people.map((p) => person(eater(p))), tags.current, TAG).forEach((at, i) => {
              const tag = tags.current[i];
              if (!tag) return;
              tag.style.visibility = at ? "visible" : "hidden";
              if (at) tag.style.transform = `translate(${at[0].toFixed(1)}px, ${Math.max(TAG, at[1]).toFixed(1)}px) translate(-50%, -100%)`;
            }),
          slow: () => now.current.onSlow(),
          lost,
        },
        signal,
      );
      if (!view) return;
      const who = (i: number) => eater(now.current.people[i]);
      setScene({
        view,
        guests: {
          feel: (moods) => moods.forEach((mood, i) => view.feel(who(i), mood ?? -1)),
          react: (i, kind, after, strength) => view.react(who(i), kind, after, strength),
          speak: (i, seconds) => view.speak(who(i), seconds),
          hush: view.hush,
        },
      });
    })().catch(lost);
    return () => {
      // The room goes with the signal.
      stop.abort();
      canvas.remove();
      setScene(undefined);
    };
  }, [quality]);

  useEffect(() => scene?.view.thinking(busy), [scene, busy]);
  const speaker = useSpeakers(scene?.guests, { people, ...words });

  return (
    <>
      <section className="press3d" aria-label="The canteen" style={{ "--kit": colour, visibility: scene ? undefined : "hidden" } as CSSProperties}>
        <div ref={host} className="press3d-canvas" role="img" aria-label={`Lunch in the canteen, seen from your chair. At your table: ${people.map((p) => p.name).join(", ")}.`} />
        <div className="press3d-tags" aria-hidden="true">
          {people.map((p, i) => (
            <span key={`${p.who.kind}-${p.who.id}`} ref={(el) => void (tags.current[i] = el)} className={`press3d-tag${i === speaker ? " is-speaking" : ""}`} style={{ visibility: "hidden" }}>
              <b>{p.name}</b>
              <small>{p.role}</small>
            </span>
          ))}
        </div>
      </section>
      <div className={`press-loading${scene ? " is-done" : ""}`} role="status" aria-hidden={!!scene || undefined}>
        <p>You take your tray to the table…</p>
        <span className="bar" aria-hidden="true">
          <i />
        </span>
      </div>
    </>
  );
}
