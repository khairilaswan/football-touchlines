import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { money } from "../api";
import { MODE_WORD, duration, type Who } from "../agenda/types";
import type { Sky } from "../facilities/estate/cameras";
import "../facilities/estate/estate.css";
import { savedQuality } from "../screens/career/live/three/quality";
import ChatFace from "../ui/ChatFace";
import Modal from "../ui/Modal";
import { cityApi } from "./api";
import "./city.css";
import { planCity } from "./layout";
import type { CityView, Errand, Offer, TownRow, Venue, VenueView } from "./types";
import type { CityViewer } from "./viewer";

interface Props {
  /** Anything that is new after the clock moved. The city is read again. */
  stamp: unknown;
  /** The town the player is in. The page follows them there. */
  town: string;
  notice: string | null;
  error: string | null;
  /** Go into this town, with the usual questions. */
  travel: (city: CityView) => void;
  /** Travel back from another town. */
  goHome: (() => void) | null;
  /** Start a conversation with somebody in town. `null` when they cannot be talked to. */
  talk: (who: Who) => (() => void) | null;
  /** Do something here that takes `minutes`, with the usual questions. */
  run: (label: string, minutes: number, errand: Errand) => void;
  /** Open the player's own home. */
  seeHome: () => void;
  onClose: () => void;
}

const signs: Record<Venue, string> = {
  restaurant: "M7 3v8M4.5 3v5a2.5 2.5 0 0 0 5 0V3M7 11v10M17 21v-7M17 3c-3 2-3.5 7-1 11h1z",
  hotel: "M3 19V6M3 15h18v4M21 15v-2a3 3 0 0 0-3-3h-7v5M7 12a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",
  estate_agent: "M14 10a4 4 0 1 0-4 4l8 8h3v-3l-7-7zM9 9.500h.01",
  car_dealer: "M3 16v-4l2-5h12l3 5v4zM5 16v2.500M18 16v2.500M3.500 12h16M7 14h.01M16 14h.01",
  pub: "M6 7h10v13H6zM16 10h3v7h-3M9 11v5M13 11v5M6 7a3 3 0 0 1 3-4 4 4 0 0 1 7 4",
  hospital: "M4 21V5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v16M2 21h20M9 7v7M15 7v7M9 10.500h6M10 21v-3h4v3",
  golf_club: "M9 18V3l9 4-9 4M5 19c0-1 2-2 4-2s4 1 4 2-2 2-4 2-4-1-4-2zM18 19h.01",
};
const sheet = "M9 4 3 6v14l6-2 6 2 6-2V4l-6 2zM9 4v14M15 6v14";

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

function VenueCard({ venue, city, run, talk, seeHome }: { venue: VenueView; city: CityView } & Pick<Props, "run" | "talk" | "seeHome">) {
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
      {venue.yours && <p className="city-yours">{venue.yours}</p>}
      {venue.yours && venue.venue === "estate_agent" && (
        <button type="button" className="secondary small city-home" onClick={seeHome}>
          See your home
        </button>
      )}
      {venue.people.length > 0 && (
        <ul className="city-faces" aria-label="People here now">
          {venue.people.map((p) => {
            const start = city.here ? talk(p.who) : null;
            return (
              <li key={p.who.kind + p.name}>
                <ChatFace who={p.who} name={p.name} size={30} reaction={null} link={false} />
                <span>
                  <strong>
                    {p.name}
                    {p.friend ? <em>Friend</em> : p.other && <em className="city-other">Other club</em>}
                  </strong>
                  <small>
                    {p.role} · {p.doing}
                  </small>
                </span>
                {start && (
                  <button type="button" className="small" onClick={start} aria-label={`Talk to ${p.name}`}>
                    Talk
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {!venue.offers.length && <p>{city.here ? "Nothing to do here for a visitor today." : "Nothing here for a visitor."}</p>}
      <ul className="city-offers">
        {venue.offers.map((o) => (
          <OfferRow key={o.title} offer={o} venue={venue} city={city} run={run} />
        ))}
      </ul>
    </article>
  );
}

/** Every town with a club: yours first, then the nearest. */
function TownPicker({ onPick, onClose }: { onPick: (town: TownRow) => void; onClose: () => void }) {
  const [rows, setRows] = useState<TownRow[]>(),
    [failed, setFailed] = useState<string>(),
    [filter, setFilter] = useState("");
  useEffect(() => {
    cityApi
      .towns()
      .then(setRows)
      .catch((e) => setFailed(String(e)));
  }, []);
  const text = filter.trim().toLowerCase();
  const found = rows?.filter((r) => [r.name, r.nation, ...r.clubs, ...r.friends].some((w) => w.toLowerCase().includes(text)));
  return (
    <Modal title="Other towns" onClose={onClose}>
      <p className="small muted">Look at a town first. You travel there from its map.</p>
      <input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter by town, club, country or friend" aria-label="Filter towns" />
      {failed && <p className="error">{failed}</p>}
      <div className="travel-list city-towns">
        {found?.slice(0, 80).map((r) => (
          <button type="button" className={"travel-row" + (r.here ? " active" : "")} key={r.club} onClick={() => onPick(r)}>
            <span>
              <strong>{r.name}</strong> <span className="small muted">{r.nation}</span>
              <small>
                {r.clubs.slice(0, 3).join(", ")}
                {r.clubs.length > 3 && ` and ${r.clubs.length - 3} more`}
              </small>
              {r.friends.length > 0 && <small className="city-here">Friends here: {r.friends.join(", ")}</small>}
            </span>
            <span className="small muted">{r.here ? "You are here" : `${duration(r.minutes)} ${MODE_WORD[r.mode]}`}</span>
          </button>
        ))}
        {!rows && !failed && <p className="small muted">Loading…</p>}
        {found?.length === 0 && <p className="small muted">No town matches.</p>}
      </div>
    </Modal>
  );
}

/** The city as somewhere to go: a model to look at, or a list with the same places. */
export default function CityPage({ stamp, town, notice, error, travel, goHome, talk, run, seeHome, onClose }: Props) {
  const [look, setLook] = useState<number>(),
    [browsing, setBrowsing] = useState(false);
  const [city, setCity] = useState<CityView>(),
    [failed, setFailed] = useState<string>(),
    [target, setTarget] = useState<Venue>();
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
      .view(look)
      .then((v) => {
        if (!live) return;
        setFailed(undefined);
        setCity(v);
      })
      .catch((e) => live && setFailed(String(e)));
    return () => {
      live = false;
    };
  }, [stamp, look]);
  useEffect(() => setLook(undefined), [town]);

  // Only another city changes the model. The clock and the people do not.
  const shape = city && city.key + city.seed;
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

  const choose = (t: Venue) => (t === target ? viewer.current?.focus(t) : setTarget(t));
  const move = (zoom: number, yaw = 0) => viewer.current?.move(zoom, yaw);
  const overview = () => {
    setTarget(undefined);
    viewer.current?.focus();
  };
  const venue = city?.venues.find((v) => v.venue === target);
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
            {city.here && <span className="city-here">{city.home ? "You are in town" : "You are here on a visit"}</span>}
            {!city.here && (
              <button type="button" onClick={() => travel(city)}>
                {city.away ? (city.home ? "Travel home" : "Travel here") : "Go into town"} · {duration(city.minutes)}
                {city.mode && " " + MODE_WORD[city.mode]}
              </button>
            )}
            {goHome && !city.home && !city.away && (
              <button type="button" className="secondary" onClick={goHome}>
                Travel home
              </button>
            )}
            <button type="button" className="secondary" onClick={() => setBrowsing(true)}>
              Other towns
            </button>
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
      {browsing && (
        <TownPicker
          onClose={() => setBrowsing(false)}
          onPick={(r) => {
            setBrowsing(false);
            setTarget(undefined);
            setLook(r.here ? undefined : r.club);
          }}
        />
      )}
      {listed ? (
        <div className="city-list">
          {city?.venues.map((v) => <VenueCard key={v.venue} venue={v} city={city} run={run} talk={talk} seeHome={seeHome} />)}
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
            {city && venue ? (
              <>
                <div className="estate-nav">
                  <button type="button" onClick={overview}>
                    ‹ All places
                  </button>
                </div>
                <VenueCard key={venue.venue} venue={venue} city={city} run={run} talk={talk} seeHome={seeHome} />
              </>
            ) : (
              city && (
                <>
                  <p className="city-about">
                    {city.name} is a {city.word} of {(city.population_k * 1000).toLocaleString("en-GB")} people.{" "}
                    {people > 0 && (people === 1 ? "One person from football is out in town." : `${people} people from football are out in town.`)}
                  </p>
                  {city.clubs.length > (city.home ? 1 : 0) && (
                    <p className="city-about">
                      {city.home ? "Clubs here: " : city.clubs.length > 1 ? "Their clubs: " : "Their club: "}
                      {city.clubs.slice(0, 6).join(", ")}
                      {city.clubs.length > 6 && ` and ${city.clubs.length - 6} more`}.
                    </p>
                  )}
                  {city.friends.length > 0 && <p className="city-about city-here">Friends who live here: {city.friends.join(", ")}.</p>}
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
