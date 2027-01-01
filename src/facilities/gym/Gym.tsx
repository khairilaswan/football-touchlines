import { useEffect, useMemo, useRef, useState } from "react";
import type { Quality } from "../../screens/career/live/three/quality";
import type { FacilitiesView, GroundSession, TrainingGroundView } from "../types";
import { cast, gymPlan, sights } from "./plan";
import type { GymStage } from "./stage";
import "./gym.css";

interface Props {
  view: FacilitiesView;
  ground: TrainingGroundView;
  /** The session in the gym. Without one the gym is empty. */
  session?: GroundSession;
  quality: Quality;
  playing: boolean;
  chosen?: number;
  choose: (id: number | undefined) => void;
  lost: () => void;
}

/** The club gym in 3D, with the squad at work in it during a power session. */
export default function Gym({ view, ground, session, quality, playing, chosen, choose, lost }: Props) {
  const plan = useMemo(() => gymPlan(ground.gym), [ground.gym]),
    guests = useMemo(() => (session ? cast(plan, ground, session) : []), [plan, ground, session]),
    places = useMemo(() => sights(plan, guests), [plan, guests]);
  const [stage, setStage] = useState<GymStage>(),
    [sight, setSight] = useState(0),
    [over, setOver] = useState<number>();
  const host = useRef<HTMLDivElement>(null),
    tag = useRef<HTMLDivElement>(null);
  const latest = useRef({ view, ground, session, guests, sight: places[sight], chosen, over, choose, lost });
  latest.current = { view, ground, session, guests, sight: places[sight], chosen, over, choose, lost };

  const start = session?.start;
  useEffect(() => {
    const away = new AbortController(),
      { signal } = away;
    let free: (() => void) | undefined;
    const fail = (why?: unknown) => {
      if (signal.aborted) return;
      if (why) console.warn("The gym can't be drawn", why);
      latest.current.lost();
    };
    async function open() {
      const [{ mountGym }, { loadSquadArt }] = await Promise.all([import("./stage"), import("../estate/squad")]);
      const { ground, view, session, guests, sight } = latest.current,
        art = await loadSquadArt(ground, signal);
      free = art.dispose;
      if (signal.aborted || !host.current) return art.dispose();
      // A canvas whose picture was given back can not be drawn on again, so each gym gets its own.
      const canvas = document.createElement("canvas");
      canvas.setAttribute("aria-label", session ? "The squad in the gym. Drag to look around, scroll to zoom, click a player." : "The empty gym. Drag to look around, scroll to zoom.");
      host.current.replaceChildren(canvas);
      const readings = ground.players
        .filter((_, i) => session?.tasks[i][0] !== "away")
        .map(({ player }) => ({ name: player.name, fitness: player.condition }))
        .sort((a, b) => a.fitness - b.fitness);
      const condition = view.facilities.find((f) => f.kind === "gym")?.condition ?? 100;
      const mounted = await mountGym(
        canvas,
        {
          ...{ plan, ground, quality, sight },
          name: view.club,
          guests,
          look: { worn: Math.min(1, Math.max(0, (80 - condition) / 60)), readings },
        },
        art,
        {
          pick: (id) => latest.current.choose(id),
          hover: setOver,
          drawn(where) {
            const { over, chosen } = latest.current,
              id = over ?? chosen,
              at = id === undefined ? null : where(id);
            if (!tag.current) return;
            tag.current.hidden = !at;
            if (at) tag.current.style.transform = `translate(${at[0].toFixed(1)}px, ${at[1].toFixed(1)}px) translate(-50%, -100%)`;
          },
          lost: fail,
        },
        signal,
      );
      if (!signal.aborted) setStage(mounted);
    }
    open().catch(fail);
    return () => {
      away.abort();
      free?.();
      setStage(undefined);
      setOver(undefined);
    };
  }, [plan, quality, start, ground.club_id]);
  useEffect(() => stage?.play(playing), [stage, playing]);
  useEffect(() => stage?.choose(chosen), [stage, chosen]);

  const named = ground.players.find((p) => p.player.id === (over ?? chosen));
  return (
    <>
      <div className="gym-surface" ref={host} />
      <div className="gym-tag" ref={tag} hidden>
        {named?.player.name}
      </div>
      {!stage && (
        <div className="estate-loading" role="status" aria-live="polite">
          <span className="estate-spinner" aria-hidden="true" />
          <strong>Opening the gym…</strong>
        </div>
      )}
      {stage && (
        <div className="studio-overlay" role="group" aria-label="Where to look">
          {places.map((place, i) => (
            <button
              key={place.name}
              type="button"
              aria-pressed={chosen === undefined && i === sight}
              onClick={() => {
                setSight(i);
                choose(undefined);
                stage.see(place);
              }}
            >
              {place.name}
            </button>
          ))}
        </div>
      )}
    </>
  );
}
