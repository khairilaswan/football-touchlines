import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { money } from "../api";
import { duration } from "../agenda/types";
import type { Sky } from "../facilities/estate/cameras";
import "../facilities/estate/estate.css";
import { savedQuality } from "../screens/career/live/three/quality";
import ChatFace from "../ui/ChatFace";
import { cityApi } from "./api";
import type { Target } from "./build";
import "./city.css";
import { planCity } from "./layout";
import type { CityClub, CityView, Errand, Offer, Venue, VenueView } from "./types";
import type { CityViewer } from "./viewer";

interface Props {
  /** Anything that is new after the clock moved. The city is read again. */
  stamp: unknown;
  notice: string | null;
  error: string | null;
  /** Go into town, with the usual questions. */
  travel: () => void;
  /** Do something here that takes `minutes`, with the usual questions. */
  run: (label: string, minutes: number, errand: Errand) => void;
  onClose: () => void;
}

const signs: Record<Venue, string> = {
  restaurant: "M7 3v8M4.5 3v5a2.5 2.5 0 0 0 5 0V3M7 11v10M17 21v-7M17 3c-3 2-3.5 7-1 11h1z",
  hotel: "M3 19V6M3 15h18v4M21 15v-2a3 3 0 0 0-3-3h-7v5M7 12a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",
  estate_agent: "M14 10a4 4 0 1 0-4 4l8 8h3v-3l-7-7zM9 9.500h.01",
  car_dealer: "M3 16v-4l2-5h12l3 5v4zM5 16v2.500M18 16v2.500M3.500 12h16M7 14h.01M16 14h.01",
  pub: "M6 7h10v13H6zM16 10h3v7h-3M9 11v5M13 11v5M6 7a3 3 0 0 1 3-4 4 4 0 0 1 7 4",
};
const house = "M3 11 12 4l9 7v9h-6v-6H9v6H3z",
  sheet = "M9 4 3 6v14l6-2 6 2 6-2V4l-6 2zM9 4v14M15 6v14",
  ground = "M3 8c0-5 18-5 18 0v8c0 5-18 5-18 0zM7 10c0-3 10-3 10 0v4c0 3-10 3-10 0zM12 8v8";

function Sign({ path, size = 14 }: { path: string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={path} />
    </svg>
  );
}

/** On the button of an offer without a pick. */
const agree = (v: number) => (v < 0 ? "Take " + money(-v) : v ? "Pay " + money(v) : "Go ahead");
const price = (v: number) => (v < 0 ? "You get " + money(-v) : v ? money(v) : "Free");

/** One thing to do. A pick such as "Who with?" opens below it. */
function OfferRow({ offer, venue, city, run }: { offer: Offer; venue: VenueView; city: CityView; run: Props["run"] }) {
  const [picking, setPicking] = useState(false),
    [filter, setFilter] = useState("");
  const blocked = city.here ? (venue.open ? offer.blocked : "Closed at this hour.") : null;
  const start = (errand: Errand) => {
    setPicking(false);
    run(offer.title, offer.minutes, errand);
  };
  const text = filter.trim().toLowerCase(),
    shown = offer.choices.filter((c) => !text || (c.label + " " + c.note).toLowerCase().includes(text));
  return (
    <li className="city-offer">
      <div className="city-offer-head">
        <strong>{offer.title}</strong>
        <span>
          {price(offer.price)} · {duration(offer.minutes)}
        </span>
      </div>
      <p>{offer.note}</p>
      {blocked && <p className="city-blocked">{blocked}</p>}
      {city.here && !blocked && offer.choices.length > 0 && (
        <button
          type="button"
          className="small"
          aria-expanded={offer.ask ? picking : undefined}
          onClick={() => (offer.ask ? setPicking(!picking) : start(offer.choices[0].errand))}
        >
          {offer.ask || agree(offer.price)}
        </button>
      )}
      {picking && !blocked && (
        <div className="city-picks">
          {offer.choices.length > 8 && (
            <input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter by name…" aria-label="Filter by name" />
          )}
          <ul>
            {shown.map((c) => (
              <li key={JSON.stringify(c.errand)}>
                <button type="button" onClick={() => start(c.errand)}>
                  <span>{c.label}</span>
                  <small>
                    {c.here && <em>In town now</em>}
                    {c.note}
                  </small>
                </button>
              </li>
            ))}
            {!shown.length && <li className="muted small">Nobody by that name.</li>}
          </ul>
        </div>
      )}
    </li>
  );
}

function VenueCard({ venue, city, run }: { venue: VenueView; city: CityView; run: Props["run"] }) {
  return (
    <article className="city-card">
      <header>
        <span className="fac-eyebrow">{venue.title}</span>
        <h3>{venue.name}</h3>
        <span className={venue.open ? "city-hours" : "city-hours city-shut"}>
          {venue.open ? "Open now" : "Closed now"} · {venue.hours}
        </span>
      </header>
      <p>{venue.blurb}</p>
      {venue.people.length > 0 && (
        <ul className="city-faces" aria-label="People here now">
          {venue.people.map((p) => (
            <li key={p.name}>
              <ChatFace who={p.who} name={p.name} size={30} reaction={null} link={false} />
              <span>
                <strong>{p.name}</strong>
                <small>
                  {p.role} · {p.doing}
                </small>
              </span>
            </li>
          ))}
        </ul>
      )}
      <ul className="city-offers">
        {venue.offers.map((o) => (
          <OfferRow key={o.title} offer={o} venue={venue} city={city} run={run} />
        ))}
      </ul>
    </article>
  );
}

function HomeCard({ city }: { city: CityView }) {
  return (
    <article className="city-card">
      <header>
        <span className="fac-eyebrow">Your home</span>
        <h3>{city.home.title}</h3>
      </header>
      <p>{city.home.note}</p>
      <p>{city.car ? "You drive a " + city.car + "." : "You have no car of your own."}</p>
    </article>
  );
}

function GroundCard({ club }: { club: CityClub }) {
  return (
    <article className="city-card">
      <header>
        <span className="fac-eyebrow">{club.mine ? "Your club" : "Neighbours"}</span>
        <h3>{club.stadium || club.name}</h3>
      </header>
      <p>
        {club.name} · {club.capacity.toLocaleString("en-GB")} seats
      </p>
    </article>
  );
}

/** The city around the club: a model to look at, or a list with the same places. */
export default function CityPage({ stamp, notice, error, travel, run, onClose }: Props) {
  const [city, setCity] = useState<CityView>(),
    [failed, setFailed] = useState<string>(),
    [target, setTarget] = useState<Target>();
  const [listed, setListed] = useState(false),
    [ready, setReady] = useState(false),
    [flat, setFlat] = useState(false);
  const surface = useRef<HTMLDivElement>(null),
    markers = useRef<HTMLDivElement>(null),
    page = useRef<HTMLElement>(null),
    viewer = useRef<CityViewer>();
  const [quality] = useState(() => savedQuality(localStorage.getItem("fsw.match.quality"), navigator.hardwareConcurrency));
  useEffect(() => {
    let live = true;
    cityApi
      .view()
      .then((v) => live && setCity(v))
      .catch((e) => live && setFailed(String(e)));
    return () => {
      live = false;
    };
  }, [stamp]);

  // Only a new home, a new car or another club changes the model. The clock and the people do not.
  const shape = city && JSON.stringify([city.seed, city.clubs, city.home.kind, city.car]);
  const latest = useRef({ city, target });
  latest.current = { city, target };
  const plan = useMemo(() => shape && planCity(latest.current.city!), [shape]);
  const sky: Sky = city && (city.minute < 7 * 60 || city.minute >= 18 * 60) ? "Dusk" : "Day",
    light = useRef<Sky>(sky);
  light.current = sky;
  useEffect(() => viewer.current?.sky(sky), [sky]);
  useEffect(() => viewer.current?.focus(target), [target]);
  useEffect(() => {
    if (!plan || listed) return;
    let live = true,
      frame = 0;
    setReady(false);
    const fallback = () => {
      if (!live) return;
      setFlat(true);
      setListed(true);
    };
    import("./viewer")
      .then(({ mountCity }) => {
        // The page draws its loading note before the city takes the thread.
        frame = requestAnimationFrame(() => {
          if (!live || !surface.current || !markers.current) return;
          try {
            const canvas = document.createElement("canvas");
            canvas.setAttribute("aria-label", "3D city map. Drag to turn, right-drag to move, scroll to zoom or choose a place.");
            surface.current.replaceChildren(canvas);
            const { city, target } = latest.current;
            viewer.current = mountCity(canvas, markers.current, plan, city!, quality, light.current, setTarget, fallback);
            viewer.current.focus(target, false);
            frame = requestAnimationFrame(() => live && setReady(true));
          } catch (e) {
            console.warn("The city is shown as a list", e);
            fallback();
          }
        });
      })
      .catch(fallback);
    return () => {
      live = false;
      cancelAnimationFrame(frame);
      viewer.current?.dispose();
      viewer.current = undefined;
    };
  }, [plan, listed, quality]);

  useEffect(() => {
    page.current?.focus();
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !document.querySelector(".modal-backdrop")) onClose();
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [onClose]);

  const choose = (t: Target) => (t === target ? viewer.current?.focus(t) : setTarget(t));
  const move = (zoom: number, yaw = 0) => viewer.current?.move(zoom, yaw);
  const overview = () => {
    setTarget(undefined);
    viewer.current?.focus();
  };
  const venue = city?.venues.find((v) => v.venue === target),
    club = city?.clubs.find((c) => target === `club:${c.id}`),
    grounds = city?.clubs.filter((c) => plan && plan.grounds.some((g) => city.clubs[g.club].id === c.id)) ?? [];
  const people = city?.venues.reduce((n, v) => n + v.people.length, 0) ?? 0;

  return createPortal(
    <section className="estate estate-wide city" aria-label="City map" ref={page} tabIndex={-1}>
      <div className="estate-bar">
        <div className="estate-title">
          <span className="fac-eyebrow">{city ? [city.region !== city.name && city.region, city.nation].filter(Boolean).join(" · ") : "City map"}</span>
          <h2>{city?.name ?? "City map"}</h2>
        </div>
        {city && (
          <p className="city-status">
            <strong>{city.clock}</strong>
            <span>{money(city.money)} of your own</span>
            {city.here ? (
              <span className="city-here">You are in town</span>
            ) : city.away ? (
              <span>You are in {city.away} today</span>
            ) : (
              <button type="button" onClick={travel}>
                Go into town · {duration(city.minutes)}
              </button>
            )}
          </p>
        )}
        <div className="estate-switch">
          <button
            type="button"
            aria-pressed={!listed}
            onClick={() => {
              setFlat(false);
              setListed(false);
            }}
          >
            3D map
          </button>
          <button type="button" aria-pressed={listed} onClick={() => setListed(true)}>
            List
          </button>
        </div>
        <button type="button" className="estate-expand" onClick={onClose}>
          Close
        </button>
      </div>
      <div className="city-notes" role="status">
        {(failed || error) && <p className="error">{failed || error}</p>}
        {notice && <p className="notice">{notice}</p>}
        {flat && <p className="fac-note">3D is unavailable here. The list has the same places.</p>}
      </div>
      {listed ? (
        <div className="city-list">
          {city?.venues.map((v) => <VenueCard key={v.venue} venue={v} city={city} run={run} />)}
          {city && <HomeCard city={city} />}
        </div>
      ) : (
        <div className="estate-body">
          <div className="estate-stage">
            <div className="estate-orbit">
              <div className="estate-surface" ref={surface} />
              <div ref={markers} className={"estate-markers" + (ready ? "" : " estate-hide")}>
                {city?.venues.map((v) => (
                  <button
                    type="button"
                    key={v.venue}
                    data-pin={v.venue}
                    className={"city-pin" + (v.venue === target ? " chosen" : "") + (v.open ? "" : " city-shut")}
                    aria-label={`${v.name}, ${v.title}`}
                    onClick={() => choose(v.venue)}
                  >
                    <Sign path={signs[v.venue]} />
                    <span>{v.name}</span>
                    {v.people.length > 0 && <b>{v.people.length}</b>}
                  </button>
                ))}
                {city && (
                  <button type="button" data-pin="home" className={"city-pin city-minor" + (target === "home" ? " chosen" : "")} onClick={() => choose("home")}>
                    <Sign path={house} />
                    <span>Your home</span>
                  </button>
                )}
                {grounds.map((c) => (
                  <button
                    type="button"
                    key={c.id}
                    data-pin={`club:${c.id}`}
                    className={"city-pin city-minor" + (club === c ? " chosen" : "")}
                    onClick={() => choose(`club:${c.id}`)}
                  >
                    <Sign path={ground} />
                    <span>{c.stadium || c.name}</span>
                  </button>
                ))}
              </div>
            </div>
            {!ready && !failed && (
              <div className="estate-loading" role="status" aria-live="polite">
                <span className="estate-spinner" aria-hidden="true" />
                <strong>Loading {city?.name ?? "the city"}…</strong>
              </div>
            )}
            <div className="estate-tools">
              <button type="button" onClick={overview} aria-label="See the whole city">
                <Sign path={sheet} size={16} />
              </button>
              <button type="button" onClick={() => move(1, -0.42)} aria-label="Turn left">
                ↶
              </button>
              <button type="button" onClick={() => move(1, 0.42)} aria-label="Turn right">
                ↷
              </button>
              <button type="button" onClick={() => move(0.79)} aria-label="Zoom in">
                +
              </button>
              <button type="button" onClick={() => move(1.26)} aria-label="Zoom out">
                −
              </button>
            </div>
          </div>
          <aside className="estate-rail" aria-label="Places">
            {city && target && (venue || club || target === "home") ? (
              <>
                <div className="estate-nav">
                  <button type="button" onClick={overview}>
                    ‹ All places
                  </button>
                </div>
                {venue && <VenueCard key={venue.venue} venue={venue} city={city} run={run} />}
                {club && <GroundCard club={club} />}
                {target === "home" && <HomeCard city={city} />}
              </>
            ) : (
              city && (
                <>
                  <p className="city-about">
                    {city.name} is a {city.word} of {(city.population_k * 1000).toLocaleString("en-GB")} people.{" "}
                    {people > 0 && (people === 1 ? "One person you know is out in town." : `${people} people you know are out in town.`)}
                  </p>
                  {city.venues.map((v) => (
                    <button type="button" className="estate-row" key={v.venue} onClick={() => choose(v.venue)}>
                      <Sign path={signs[v.venue]} size={18} />
                      <span>
                        {v.name}
                        <small>{v.title}</small>
                      </span>
                      <small>{v.open ? (v.people.length ? `${v.people.length} here` : "Open") : "Closed"}</small>
                    </button>
                  ))}
                  <button type="button" className="estate-row" onClick={() => choose("home")}>
                    <Sign path={house} size={18} />
                    <span>
                      Your home
                      <small>{city.home.title}</small>
                    </span>
                  </button>
                  {grounds.map((c) => (
                    <button type="button" className="estate-row" key={c.id} onClick={() => choose(`club:${c.id}`)}>
                      <Sign path={ground} size={18} />
                      <span>
                        {c.stadium || c.name}
                        <small>{c.name}</small>
                      </span>
                    </button>
                  ))}
                </>
              )
            )}
          </aside>
        </div>
      )}
    </section>,
    document.body,
  );
}
