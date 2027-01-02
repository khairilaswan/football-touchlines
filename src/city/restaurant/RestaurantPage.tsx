import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import "../../cars/cars.css";
import "../../facilities/estate/estate.css";
import { usePressView } from "../../talk/press3d/usePressView";
import type { CityView, Dining } from "../types";
import { keyOf, RESTAURANT_VIEW } from "./dining";
import type { Course } from "./people";
import RestaurantScene from "./RestaurantScene";
import type { Spot } from "./room";

/** What came of the last thing the player did here, and what is on the table since. */
export interface Served {
  text: string;
  course?: Course;
}

interface Props {
  city: CityView;
  dining: Dining;
  /** A talk covers the page: its own picture needs the graphics card. */
  away: boolean;
  served: Served | null;
  onRead: () => void;
  onClose: () => void;
  /** What there is to do, beside the room. `see` walks over to somebody, and `seen` is whom the player stands beside. */
  children: (see: (key: string) => void, seen: string | undefined) => ReactNode;
}

/** The restaurant that the player is in: look round, sit down, or walk over to somebody. */
export default function RestaurantPage({ city, dining, away, served, onRead, onClose, children }: Props) {
  const page = useRef<HTMLElement>(null);
  const press = usePressView(true, RESTAURANT_VIEW);
  // The meal is over before the next guests come in.
  const [shown, setShown] = useState(dining);
  useEffect(() => {
    if (!served?.course) setShown(dining);
  }, [dining, served]);
  const guests = shown.people.filter((p) => p.mine),
    others = shown.people.filter((p) => !p.mine);
  const [spot, setSpot] = useState<Spot>(guests.length ? "table" : "door"),
    place = shown.name + shown.quiet;
  const before = useRef(place);
  useEffect(() => {
    if (before.current === place) return;
    before.current = place;
    setSpot(guests.length ? "table" : "door");
  }, [place, guests.length]);
  // A meal is at the player's own table.
  const course = served?.course ?? "drink";
  useEffect(() => {
    if (served?.course) setSpot("table");
  }, [served]);

  const ends = useRef(onClose);
  ends.current = onClose;
  useEffect(() => {
    page.current?.focus();
    const keys = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || document.querySelector(".modal-backdrop")) return;
      e.stopImmediatePropagation();
      ends.current();
    };
    window.addEventListener("keydown", keys, { capture: true });
    return () => window.removeEventListener("keydown", keys, { capture: true });
  }, []);
  // Too little memory for the room, or the player chose the list.
  useEffect(() => {
    if (press.view === "text" && !press.trouble) ends.current();
  }, [press.view, press.trouble]);

  const seen = typeof spot === "object" ? spot.key : undefined,
    known = (key: string) => shown.people.find((p) => keyOf(p.who) === key);
  const see = (key: string) => setSpot(known(key)?.mine ? "table" : { key });
  const where = seen ? `You stand beside the table of ${known(seen)?.name ?? "somebody"}` : spot === "table" ? "You sit at your table" : "You stand at the door";
  return createPortal(
    <section className="estate estate-wide car-page restaurant-page" aria-label={dining.name} ref={page} tabIndex={-1}>
      <div className="estate-bar">
        <div className="estate-title">
          <span className="fac-eyebrow">Restaurant · {city.name}</span>
          <h2>{dining.name}</h2>
        </div>
        <p className="city-status">
          <strong>{city.clock}</strong>
        </p>
        <div className="estate-switch" role="group" aria-label="How to show the restaurant">
          <button type="button" aria-pressed="true">
            3D restaurant
          </button>
          <button type="button" aria-pressed="false" onClick={() => press.show("text")} title="Only the list of people and things to do. Easier on a slower PC.">
            List
          </button>
        </div>
        <button type="button" className="estate-expand" onClick={onClose}>
          Close
        </button>
      </div>
      <div className="estate-body">
        <div className="estate-stage">
          <div className="restaurant-room">
            {press.view === "room" && !away && (
              <RestaurantScene
                dining={shown}
                quality={press.quality}
                spot={spot}
                course={course}
                named={shown.people.map((p) => p.who)}
                label={`${shown.name}. ${where}. People you know here: ${shown.people.map((p) => p.name).join(", ") || "nobody"}.`}
                loading={`You walk into ${shown.name}…`}
                onPick={(key) => key && see(key)}
                onLost={press.lost}
                onSlow={press.slow}
              />
            )}
            {press.trouble === "lost" && <p className="car-flat">The restaurant can't be shown in 3D right now. Everything you can do here is beside this.</p>}
          </div>
          {press.view === "room" && !served && <p className="car-hint">Drag to look around. Scroll to look closer. Click somebody you know to walk over</p>}
          {served && (
            <div className="restaurant-said" role="status">
              <p>{served.text}</p>
              <button type="button" className="small" onClick={onRead}>
                Carry on
              </button>
            </div>
          )}
          {press.view === "room" && !served && (
            <div className="estate-tools car-places" role="group" aria-label="Where to go in the room">
              <button type="button" aria-pressed={spot === "door"} onClick={() => setSpot("door")}>
                The door
              </button>
              <button type="button" aria-pressed={spot === "table"} onClick={() => setSpot("table")}>
                Your table
              </button>
              {others.slice(0, 4).map((p) => (
                <button type="button" key={keyOf(p.who)} aria-pressed={seen === keyOf(p.who)} onClick={() => see(keyOf(p.who))}>
                  {p.name}
                </button>
              ))}
            </div>
          )}
        </div>
        <aside className="estate-rail city-viewing" aria-label="In the restaurant">
          {press.trouble === "slow" && <p>The 3D restaurant runs slowly on this PC. The list is easier on it.</p>}
          {children(see, seen)}
        </aside>
      </div>
    </section>,
    document.body,
  );
}
