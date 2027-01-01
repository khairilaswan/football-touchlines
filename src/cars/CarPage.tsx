import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import "../facilities/estate/estate.css";
import { savedQuality } from "../screens/career/live/three/quality";
import { wheelOnRight, type CarModel } from "./cars";
import "./cars.css";
import type { CarViewer, Mode } from "./viewer";

/** The sides to walk to. Their places are in viewer.ts, which only loads with the car. */
const around = [
  { id: "front", name: "Front" },
  { id: "side", name: "Side" },
  { id: "back", name: "Back" },
] as const;

interface Props {
  car: CarModel;
  /** Who shows it. */
  dealer: string;
  /** Where the car is sold, which decides the side of its wheel. */
  nation: string;
  onClose: () => void;
  /** What the dealer says about the car. */
  children?: ReactNode;
}

/** A car in the hall of the dealer: to walk around and to sit in. */
export default function CarPage({ car, dealer, nation, onClose, children }: Props) {
  const [mode, setMode] = useState<Mode>("outside"),
    [seat, setSeat] = useState(car.seats[0].id),
    [ready, setReady] = useState(false),
    [flat, setFlat] = useState(false);
  const surface = useRef<HTMLDivElement>(null),
    page = useRef<HTMLElement>(null),
    viewer = useRef<CarViewer>();
  const [quality] = useState(() => savedQuality(localStorage.getItem("fsw.match.quality"), navigator.hardwareConcurrency));
  const right = wheelOnRight(nation);
  const latest = useRef({ mode, seat });
  latest.current = { mode, seat };

  useEffect(() => page.current?.focus(), []);
  useEffect(() => {
    const stop = new AbortController();
    let frame = 0;
    setReady(false);
    const lost = () => {
      if (stop.signal.aborted) return;
      viewer.current = undefined;
      setFlat(true);
    };
    import("./viewer")
      .then(async ({ mountCar }) => {
        if (stop.signal.aborted || !surface.current) return;
        const canvas = document.createElement("canvas");
        canvas.tabIndex = 0;
        canvas.setAttribute("aria-label", `3D view of the ${car.name}. Drag or use the arrow keys to look around, and zoom with plus and minus.`);
        surface.current.replaceChildren(canvas);
        viewer.current = await mountCar(canvas, car, quality, right, stop.signal, { lost });
        // Somebody may have got in while the car was on its way.
        if (latest.current.mode === "inside") viewer.current.enter("inside", latest.current.seat);
        if (!page.current?.querySelector(":focus-visible")) canvas.focus({ preventScroll: true });
        frame = requestAnimationFrame(() => setReady(true));
      })
      .catch((e) => {
        if (stop.signal.aborted) return;
        console.warn("The car can't be drawn", e);
        lost();
      });
    return () => {
      stop.abort();
      cancelAnimationFrame(frame);
      viewer.current = undefined;
    };
  }, [car, quality, right]);

  const ends = useRef(onClose);
  ends.current = onClose;
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || document.querySelector(".modal-backdrop")) return;
      e.stopImmediatePropagation();
      ends.current();
    };
    window.addEventListener("keydown", keys, { capture: true });
    return () => window.removeEventListener("keydown", keys, { capture: true });
  }, []);

  const go = (next: Mode, where?: string) => {
    setMode(next);
    if (next === "inside" && where) setSeat(where);
    viewer.current?.enter(next, where);
  };
  return createPortal(
    <section className="estate estate-wide car-page" aria-label={car.name} ref={page} tabIndex={-1}>
      <div className="estate-bar">
        <div className="estate-title">
          <span className="fac-eyebrow">{dealer}</span>
          <h2>{car.name}</h2>
        </div>
        {!flat && (
          <div className="estate-switch" role="group" aria-label="View">
            <button type="button" aria-pressed={mode === "outside"} onClick={() => go("outside")}>
              Outside
            </button>
            <button type="button" aria-pressed={mode === "inside"} onClick={() => go("inside", seat)}>
              Inside
            </button>
          </div>
        )}
        <button type="button" className="estate-expand" onClick={onClose}>
          Close
        </button>
      </div>
      <div className="estate-body">
        <div className="estate-stage">
          {flat ? (
            <p className="car-flat" role="status">
              3D is unavailable here, so this car can't be shown.
            </p>
          ) : (
            <div className="estate-orbit">
              <div className="estate-surface" ref={surface} />
            </div>
          )}
          {!ready && !flat && (
            <div className="estate-loading" role="status" aria-live="polite">
              <span className="estate-spinner" aria-hidden="true" />
              <strong>Opening the showroom…</strong>
            </div>
          )}
          {ready && !flat && (
            <>
              <p className="car-hint">{mode === "inside" ? "Drag to look around. Scroll to look closer" : "Drag to walk around the car. Scroll to get closer"}</p>
              <div className="estate-tools car-places" role="group" aria-label={mode === "inside" ? "Seats" : "Sides of the car"}>
                {mode === "inside"
                  ? car.seats.map((s) => (
                      <button type="button" key={s.id} aria-pressed={s.id === seat} onClick={() => go("inside", s.id)}>
                        {s.name}
                      </button>
                    ))
                  : around.map((s) => (
                      <button type="button" key={s.id} onClick={() => go("outside", s.id)}>
                        {s.name}
                      </button>
                    ))}
              </div>
            </>
          )}
        </div>
        {children}
      </div>
    </section>,
    document.body,
  );
}
