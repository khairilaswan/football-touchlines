import { useEffect, useRef, useState } from "react";
import { spread } from "../../facilities/canteen/canteen";
import type { Quality } from "../../screens/career/live/three/quality";
import "../../talk/press3d/press3d.css";
import type { Who } from "../../types";
import { motionReduced } from "../../ui/prefs";
import type { Dining } from "../types";
import { keyOf, roomKey } from "./dining";
import type { Course } from "./people";
import "./restaurant.css";
import type { RestaurantRoom, Spot } from "./room";
import { setupOf } from "./setup";

/** Pixels that a name needs above its foot. */
const TAG = 40;

interface Props {
  dining: Dining;
  quality: Quality;
  /** Where the player is when the picture comes, or where they go now. */
  spot: Spot;
  course: Course;
  /** Whose names are shown. */
  named: Who[];
  /** Who has the word. */
  speaker?: Who;
  warmth?: (who: Who) => number;
  label: string;
  /** What the player reads until they are in. */
  loading: string;
  onView?: (room: RestaurantRoom | undefined) => void;
  /** A click on somebody of the game, or beside everybody. */
  onPick?: (key: string | null) => void;
  onLost: () => void;
  onSlow: () => void;
}

/** The restaurant around the player, with the names of those they know. */
export default function RestaurantScene({ dining, quality, spot, course, named, speaker, warmth, label, loading, ...events }: Props) {
  const host = useRef<HTMLDivElement>(null),
    tags = useRef<(HTMLSpanElement | null)[]>([]);
  const [room, setRoom] = useState<RestaurantRoom>();
  const shown = dining.people.filter((p) => named.some((w) => keyOf(w) === keyOf(p.who)));
  const now = useRef({ dining, spot, course, shown, warmth, events });
  now.current = { dining, spot, course, shown, warmth, events };
  const key = roomKey(dining);

  useEffect(() => {
    const canvas = document.createElement("canvas"),
      stop = new AbortController(),
      { signal } = stop;
    canvas.tabIndex = -1;
    const lost = (e?: unknown) => {
      if (signal.aborted) return;
      if (e) console.warn("No restaurant in 3D", e);
      now.current.events.onLost();
    };
    void (async () => {
      const { dining, course, warmth } = now.current;
      const [{ forget, loadWardrobe, mountRestaurant }, setup] = await Promise.all([import("./room"), setupOf(dining, course, warmth ?? (() => 0.4))]);
      if (signal.aborted) return;
      const art = await loadWardrobe(signal);
      if (signal.aborted) return forget(art);
      host.current!.replaceChildren(canvas);
      const view = await mountRestaurant(
        canvas,
        setup,
        art,
        { quality, still: motionReduced(), from: now.current.spot },
        {
          pick: (who) => now.current.events.onPick?.(who),
          hover() {},
          drawn: (person) =>
            spread(now.current.shown.map((p) => person(keyOf(p.who))), tags.current, TAG).forEach((at, i) => {
              const tag = tags.current[i];
              if (!tag) return;
              tag.style.visibility = at ? "visible" : "hidden";
              if (at) tag.style.transform = `translate(${at[0].toFixed(1)}px, ${Math.max(TAG, at[1]).toFixed(1)}px) translate(-50%, -100%)`;
            }),
          arrived() {},
          slow: () => now.current.events.onSlow(),
          lost,
        },
        signal,
      );
      if (!view) return;
      // The player may have gone on while the room was on its way.
      view.goTo(now.current.spot);
      setRoom(view);
      now.current.events.onView?.(view);
    })().catch(lost);
    return () => {
      // The room goes with the signal.
      stop.abort();
      canvas.remove();
      setRoom(undefined);
      now.current.events.onView?.(undefined);
    };
  }, [key, quality]);

  const at = JSON.stringify(spot);
  useEffect(() => room?.goTo(JSON.parse(at)), [room, at]);
  useEffect(() => room?.serve(course), [room, course]);

  return (
    <>
      <section className="press3d" aria-label={dining.name} style={{ visibility: room ? undefined : "hidden" }}>
        <div ref={host} className="press3d-canvas" role="img" aria-label={label} />
        <div className="press3d-tags" aria-hidden="true">
          {shown.map((p, i) => (
            <span
              key={keyOf(p.who)}
              ref={(el) => void (tags.current[i] = el)}
              className={`press3d-tag${speaker && keyOf(speaker) === keyOf(p.who) ? " is-speaking" : ""}${p.press ? " is-press" : ""}`}
              style={{ visibility: "hidden" }}
            >
              <b>{p.name}</b>
              <small>{p.role}</small>
            </span>
          ))}
        </div>
      </section>
      <div className={`press-loading${room ? " is-done" : ""}`} role="status" aria-hidden={!!room || undefined}>
        <p>{loading}</p>
        <span className="bar" aria-hidden="true">
          <i />
        </span>
      </div>
    </>
  );
}
