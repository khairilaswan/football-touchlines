import { Suspense, lazy, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { money } from "../api";
import { MODE_WORD, duration, type AgendaView, type Who } from "../agenda/types";
import { carModels, type CarKind } from "../cars/cars";
import type { Sky } from "../facilities/estate/cameras";
import "../facilities/estate/estate.css";
import type { HomeKind } from "../home/types";
import { isSoftwareRenderer } from "../screens/career/live/softwareGl";
import { savedQuality } from "../screens/career/live/three/quality";
import { openingPressView, savedPressView, savePressView } from "../talk/press3d/plan";
import ChatFace from "../ui/ChatFace";
import Modal from "../ui/Modal";
import { cityApi } from "./api";
import "./city.css";
import InviteDialog from "./InviteDialog";
import { planCity } from "./layout";
import { keyOf, RESTAURANT_VIEW } from "./restaurant/dining";
import type { Served } from "./restaurant/RestaurantPage";
import { Sign, signs } from "./signs";
import type { CityView, Dining, Errand, Offer, TownRow, Venue, VenueView } from "./types";
import type { CityViewer } from "./viewer";

const HomePage = lazy(() => import("../home/HomePage"));
const CarPage = lazy(() => import("../cars/CarPage"));
const RestaurantPage = lazy(() => import("./restaurant/RestaurantPage"));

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
  /** A conversation is going on, on top of this page. */
  talking: boolean;
  /** Do something here that takes `minutes`, with the usual questions. `done` hears what came of it, if it went well. */
  run: (label: string, minutes: number, errand: Errand, done?: (message: string) => void) => void;
  /** Call off an appointment in the diary. */
  callOff: (entry: number) => void;
  /** Say yes or no to somebody who wants to meet. */
  answer: (id: number, yes: boolean) => void;
  /** The diary changed after an invitation. */
  onView: (view: AgendaView) => void;
  /** Start with the question whom to invite. */
  inviteFirst?: boolean;
  /** Open the player's own home, with something to read there. */
  seeHome: (notice?: string) => void;
  onClose: () => void;
}

const sheet = "M9 4 3 6v14l6-2 6 2 6-2V4l-6 2zM9 4v14M15 6v14";

/** On the button of an offer without a pick. */
const agree = (v: number) => (v < 0 ? "Take " + money(-v) : v ? "Pay " + money(v) : "Go ahead");
const price = (v: number) => (v < 0 ? "You get " + money(-v) : v ? money(v) : "Free");

interface OfferProps {
  offer: Offer;
  venue: VenueView;
  city: CityView;
  run: Props["run"];
  /** Look at the home or the car. The page that shows it leaves this out. */
  view?: (offer: Offer) => void;
}

/** One thing to do. A pick such as "Who with?" opens below it. */
function OfferRow({ offer, venue, city, run, view }: OfferProps) {
  const [picking, setPicking] = useState(false),
    [filter, setFilter] = useState("");
  const blocked = city.here ? (venue.open ? offer.blocked : "Closed at this hour.") : null;
  const start = (errand: Errand) => {
    setPicking(false);
    run(offer.title, offer.minutes, errand);
  };
  const ready = city.here && !blocked && offer.choices.length > 0,
    { home, car } = offer,
    seen = view && (home || (car && carModels[car])),
    far = view && home && `${home.commute[0]} min to town, ${home.commute[1]} to the ground, ${home.commute[2]} to training.`,
    note = [offer.note, far].filter(Boolean).join(" ");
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
      {note && <p>{note}</p>}
      {blocked && <p className="city-blocked">{blocked}</p>}
      {(ready || seen) && (
        <div className="city-acts">
          {ready && (
            <button
              type="button"
              className="small"
              aria-expanded={offer.ask ? picking : undefined}
              onClick={() => (offer.ask ? setPicking(!picking) : start(offer.choices[0].errand))}
            >
              {offer.ask || agree(offer.price)}
            </button>
          )}
          {seen && (
            <button type="button" className="secondary small" onClick={() => view(offer)} aria-label={`View in 3D, ${offer.title}`}>
              View
            </button>
          )}
        </div>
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
                  <small>{c.note}</small>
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

/** What the page can do, for the parts of it. */
type Acts = Pick<Props, "run" | "talk" | "seeHome" | "callOff" | "answer"> & {
  invite: (venue?: Venue) => void;
  view: (offer: Offer) => void;
  /** Look round in the restaurant that the player is in. The page that shows it leaves this out. */
  enter?: () => void;
};

interface CardProps {
  venue: VenueView;
  city: CityView;
  acts: Acts;
  /** Walk over to somebody in the room that the card is about. */
  see?: (key: string) => void;
  seen?: string;
}

function VenueCard({ venue, city, acts, see, seen }: CardProps) {
  const { run, talk } = acts;
  const inside = venue.name !== null,
    guest = city.plans.some((p) => p.together);
  return (
    <article className="city-card">
      <header>
        {inside && <span className="fac-eyebrow">You are in this {venue.title.toLowerCase()}</span>}
        <h3>{venue.name ?? venue.title}</h3>
        <span className={venue.open ? "city-hours" : "city-hours city-shut"}>
          {venue.open ? "Open now" : "Closed now"} · {venue.hours}
        </span>
      </header>
      {!inside && <p>{venue.blurb}</p>}
      {venue.yours && <p className="city-yours">{venue.yours}</p>}
      {inside && !venue.people.length && <p className="city-quiet">Nobody you know is in {city.minute >= 17 * 60 ? "tonight" : "at the moment"}.</p>}
      {venue.people.length > 0 && (
        <ul className="city-faces" aria-label="People here now">
          {venue.people.map((p) => {
            const start = talk(p.who);
            return (
              <li key={p.who.kind + p.name}>
                <ChatFace who={p.who} name={p.name} size={30} reaction={null} link={false} />
                <span>
                  <strong>
                    {see ? (
                      <button type="button" className="city-see" aria-pressed={seen === keyOf(p.who)} onClick={() => see(keyOf(p.who))} title="Walk over">
                        {p.name}
                      </button>
                    ) : (
                      p.name
                    )}
                    {p.friend && <em>Friend</em>}
                  </strong>
                  <small>
                    {p.role} · {p.doing}
                  </small>
                </span>
                {p.hello && (
                  <button type="button" className="small" onClick={() => (see?.(keyOf(p.who)), run("Saying hello", 20, p.hello!))} aria-label={`Say hello to ${p.name}, 20 minutes`}>
                    Say hello
                  </button>
                )}
                {start && !p.hello && (
                  <button type="button" className="small" onClick={start} aria-label={`Talk to ${p.name}`}>
                    Talk
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {(venue.enter || (inside && acts.enter && venue.venue === "restaurant") || (venue.meet && !guest) || (venue.yours && venue.venue === "estate_agent")) && (
        <div className="city-acts">
          {inside && acts.enter && venue.venue === "restaurant" && (
            <button type="button" className="small" onClick={acts.enter}>
              See the room in 3D
            </button>
          )}
          {venue.enter && (
            <button type="button" className={inside ? "secondary small" : "small"} onClick={() => run(inside ? "Trying another place" : "Going in", 10, venue.enter!)}>
              {inside ? "Try another place" : "Go in and look round"} · 10 min
            </button>
          )}
          {venue.meet && !guest && (
            <button type="button" className="secondary small" onClick={() => acts.invite(venue.venue)}>
              Invite someone here
            </button>
          )}
          {venue.yours && venue.venue === "estate_agent" && (
            <button type="button" className="secondary small" onClick={() => acts.seeHome()}>
              See your home
            </button>
          )}
        </div>
      )}
      {!venue.offers.length && <p>Nothing to do here for a visitor.</p>}
      <ul className="city-offers">
        {venue.offers.map((o) => (
          <OfferRow key={o.title} offer={o} venue={venue} city={city} run={run} view={acts.view} />
        ))}
      </ul>
    </article>
  );
}

const goals = ["Town", "The ground", "Training"];

/** Beside a home that the agent has: how far it is from everything, what it costs and the way to the next one. */
function Viewing({ kind, venue, city, run, error, view }: Omit<OfferProps, "offer" | "view"> & { kind: HomeKind; error: string | null; view: (home: HomeKind) => void }) {
  // An error from before the player asked for this home is about something else.
  const [asked, setAsked] = useState<HomeKind>();
  const homes = [...new Map(venue.offers.flatMap((o) => (o.home ? [[o.home.kind, o.home.commute] as const] : [])))],
    offers = venue.offers.filter((o) => o.home?.kind === kind),
    at = homes.findIndex(([k]) => k === kind),
    next = (by: number) => view(homes[(at + by + homes.length) % homes.length][0]);
  return (
    <aside className="estate-rail city-viewing" aria-label="About this home">
      <div className="city-viewing-steps">
        <button type="button" className="secondary small" onClick={() => next(-1)} aria-label="The home before">
          ‹
        </button>
        <span>
          Home {at + 1} of {homes.length}
        </span>
        <button type="button" className="secondary small" onClick={() => next(1)} aria-label="The next home">
          ›
        </button>
      </div>
      <table>
        <thead>
          <tr>
            <th scope="col">Minutes to</th>
            <th scope="col">This home</th>
            <th scope="col">Yours now</th>
          </tr>
        </thead>
        <tbody>
          {goals.map((goal, i) => (
            <tr key={goal}>
              <th scope="row">{goal}</th>
              <td className={homes[at][1][i] < city.commute[i] ? "city-here" : undefined}>{homes[at][1][i]}</td>
              <td>{city.commute[i]}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <ul className="city-offers">
        {offers.map((o) => (
          <OfferRow
            key={o.title}
            offer={o}
            venue={venue}
            city={city}
            run={(label, minutes, errand) => {
              setAsked(kind);
              run(label, minutes, errand);
            }}
          />
        ))}
      </ul>
      {asked === kind && error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {!city.here && <p>Go into town to rent or to buy a home.</p>}
      {offers.some((o) => !o.blocked) && <p>You have {money(city.money)} of your own.</p>}
      <p>Looking round is free and takes no time. Once a home is yours, you can decorate it.</p>
    </aside>
  );
}

/** Beside a car that the dealer shows: what it costs, and what the player's own is worth. */
function CarRail({ kind, venue, city, run, error }: Omit<OfferProps, "offer" | "view"> & { kind: CarKind; error: string | null }) {
  // An error from before the player looked at this car is about something else.
  const [asked, setAsked] = useState(false);
  const offers = venue.offers.filter((o) => o.car === kind);
  return (
    <aside className="estate-rail city-viewing" aria-label="About this car">
      <ul className="city-offers">
        {offers.map((o) => (
          <OfferRow
            key={o.title}
            offer={o}
            venue={venue}
            city={city}
            run={(label, minutes, errand) => {
              setAsked(true);
              run(label, minutes, errand);
            }}
          />
        ))}
      </ul>
      {asked && error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {!city.here && <p>Go into town to buy a car.</p>}
      {offers.some((o) => !o.blocked) && <p>You have {money(city.money)} of your own.</p>}
      <p>Looking at a car is free and takes no time.</p>
    </aside>
  );
}

/** What is planned, who waits for an answer and what the player has heard today. Empty parts are left out. */
function Agenda({ city, acts, choose }: { city: CityView; acts: Acts; choose: (venue: Venue) => void }) {
  return (
    <div className="city-agenda">
      {city.invitations.length > 0 && (
        <section aria-label="Invitations">
          <h4>They would like to meet you</h4>
          {city.invitations.map((i) => (
            <div className="city-note" key={i.id}>
              <Sign path={signs[i.venue]} size={18} />
              <div>
                <strong>{i.title}</strong>
                <span>{i.when}</span>
                <small>
                  {i.place} · {i.role}
                </small>
                <div className="city-acts">
                  <button type="button" className="small" onClick={() => acts.answer(i.id, true)}>
                    Accept
                  </button>
                  <button type="button" className="secondary small" onClick={() => acts.answer(i.id, false)}>
                    Decline
                  </button>
                </div>
              </div>
            </div>
          ))}
        </section>
      )}
      {city.plans.length > 0 && (
        <section aria-label="Your plans">
          <h4>Your plans</h4>
          {city.plans.map((p) => (
            <div className="city-note" key={p.entry}>
              <Sign path={signs[p.venue]} size={18} />
              <div>
                <strong>{p.title}</strong>
                <span>{p.together ? "They are here with you now" : p.when}</span>
                <small>{p.place}</small>
                <div className="city-acts">
                  {p.together && (
                    <button type="button" className="small" onClick={() => choose(p.venue)}>
                      What would you like to do?
                    </button>
                  )}
                  {p.go && (
                    <button type="button" className="small" onClick={() => acts.run("Going to meet them", 10, p.go!)}>
                      Go there
                    </button>
                  )}
                  {!p.together && (
                    <button type="button" className="secondary small" onClick={() => acts.callOff(p.entry)}>
                      Call it off
                    </button>
                  )}
                </div>
              </div>
            </div>
          ))}
        </section>
      )}
      {city.tips.length > 0 && (
        <section aria-label="Heard today">
          <h4>Heard today</h4>
          {city.tips.map((t) => (
            <button type="button" className="city-note" key={t.name + t.venue} onClick={() => choose(t.venue)}>
              <Sign path={signs[t.venue]} size={18} />
              <div>
                <strong>{t.name}</strong>
                <span>
                  {t.place}, {t.when}
                </span>
                <small>
                  {t.role} · {t.friend ? "a friend, told you so" : "heard from " + t.by}
                </small>
              </div>
            </button>
          ))}
        </section>
      )}
    </div>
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
export default function CityPage({ stamp, town, notice, error, travel, goHome, talk, talking, run, callOff, answer, onView, inviteFirst, seeHome, onClose }: Props) {
  const [inviting, setInviting] = useState<{ venue?: Venue } | null>(inviteFirst ? {} : null);
  const [look, setLook] = useState<number>(),
    [browsing, setBrowsing] = useState(false),
    [viewing, setViewing] = useState<HomeKind>(),
    [car, setCar] = useState<CarKind>();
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

  // Somebody is here for the player, or the player has walked in somewhere: show that place.
  const place = city?.plans.find((p) => p.together)?.venue ?? city?.venues.find((v) => v.name !== null)?.venue;
  useEffect(() => {
    if (place) setTarget(place);
  }, [place]);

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

  // ------------------------------------------------------------ the restaurant that the player is in
  const [dining, setDining] = useState<Dining | null>(null),
    [dinesIn, setDinesIn] = useState(false),
    [served, setServed] = useState<Served | null>(null);
  const restaurant = city?.venues.find((v) => v.venue === "restaurant"),
    eating = !!restaurant && restaurant.name !== null;
  /** Unless the player chose the list. */
  const walkIn = () => openingPressView(savedPressView(localStorage.getItem(RESTAURANT_VIEW)), isSoftwareRenderer(), false) === "room" && setDinesIn(true);
  useEffect(() => {
    if (!eating) return setDining(null);
    let live = true;
    cityApi
      .dining()
      .then((d) => live && setDining(d))
      .catch((e) => console.warn("The restaurant can't be shown", e));
    return () => {
      live = false;
    };
  }, [city, eating]);
  // The room closes behind the player.
  useEffect(() => (eating ? () => setDinesIn(false) : undefined), [eating]);
  // Somebody waits there for the player.
  const awaited = city?.plans.some((p) => p.together && p.venue === "restaurant") ?? false;
  useEffect(() => {
    if (awaited) walkIn();
  }, [awaited]);
  const act: Props["run"] = (label, minutes, errand, done) =>
    run(label, minutes, errand, (message) => {
      done?.(message);
      const { kind, venue, entry, table } = errand,
        goes = venue === "restaurant" || kind === "meal" || (kind === "keep" && city?.plans.some((p) => p.entry === entry && p.venue === "restaurant")),
        eats = kind === "meal" || (kind === "alone" && goes);
      // What happens in the rest of the town is told on the map.
      setServed(goes || dinesIn ? { text: message, course: eats ? (table === "coffee" ? "coffee" : "meal") : undefined } : null);
      if (goes && (!eating || kind === "go_in" || kind === "keep")) walkIn();
    });

  const choose = (t: Venue) => (t === target ? viewer.current?.focus(t) : setTarget(t));
  const move = (zoom: number, yaw = 0) => viewer.current?.move(zoom, yaw);
  const overview = () => {
    setTarget(undefined);
    viewer.current?.focus();
  };
  const venue = city?.venues.find((v) => v.venue === target);
  const acts: Acts = {
    ...{ run: act, talk, seeHome, callOff, answer },
    invite: (venue) => setInviting({ venue }),
    view: ({ home, car }) => (home ? setViewing(home.kind) : car && setCar(car)),
    enter: () => {
      savePressView("room", RESTAURANT_VIEW);
      setServed(null);
      setDinesIn(true);
    },
  };
  const agent = city?.venues.find((v) => v.venue === "estate_agent"),
    dealer = city?.venues.find((v) => v.venue === "car_dealer"),
    shown = car && carModels[car];
  /** Why a place matters today: somebody waits there, or the player has heard something. */
  const mark = (v: Venue) =>
    city?.plans.some((p) => p.venue === v && (p.go || p.together)) ? "Your appointment" : city?.tips.some((t) => t.venue === v) ? "Heard today" : null;
  const invite = (
    <button type="button" className="city-invite" onClick={() => setInviting({})}>
      Invite someone
    </button>
  );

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
      {inviting && <InviteDialog venue={inviting.venue} onView={onView} onClose={() => setInviting(null)} />}
      {viewing && city && agent && (
        <Suspense fallback={null}>
          <HomePage listed={viewing} onClose={() => setViewing(undefined)}>
            <Viewing
              kind={viewing}
              venue={agent}
              city={city}
              error={error}
              view={setViewing}
              run={(label, minutes, errand) =>
                run(label, minutes, errand, (message) => {
                  setViewing(undefined);
                  seeHome(message);
                })
              }
            />
          </HomePage>
        </Suspense>
      )}
      {car && shown && city && dealer && (
        <Suspense fallback={null}>
          <CarPage car={shown} dealer={[dealer.name ?? dealer.title, city.name].join(" · ")} nation={city.nation} onClose={() => setCar(undefined)}>
            <CarRail kind={car} venue={dealer} city={city} error={error} run={(label, minutes, errand) => run(label, minutes, errand, () => setCar(undefined))} />
          </CarPage>
        </Suspense>
      )}
      {dinesIn && dining && city && restaurant && (
        <Suspense fallback={null}>
          <RestaurantPage city={city} dining={dining} away={talking} served={served} onRead={() => setServed(null)} onClose={() => setDinesIn(false)}>
            {(see, seen) => (
              <>
                {error && (
                  <p className="error" role="alert">
                    {error}
                  </p>
                )}
                <VenueCard venue={restaurant} city={city} acts={{ ...acts, enter: undefined }} see={see} seen={seen} />
              </>
            )}
          </RestaurantPage>
        </Suspense>
      )}
      {listed ? (
        <div className="city-list">
          {city && (
            <div className="city-card">
              {invite}
              <Agenda city={city} acts={acts} choose={(v) => document.getElementById("city-" + v)?.scrollIntoView({ block: "nearest" })} />
            </div>
          )}
          {city?.venues.map((v) => (
            <div key={v.venue} id={"city-" + v.venue}>
              <VenueCard venue={v} city={city} acts={acts} />
            </div>
          ))}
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
                    aria-label={[v.title, mark(v.venue)].filter(Boolean).join(", ")}
                    onClick={() => choose(v.venue)}
                  >
                    <Sign path={signs[v.venue]} />
                    <span>{v.title}</span>
                    {mark(v.venue) && <b title={mark(v.venue)!} />}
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
                <VenueCard key={venue.venue} venue={venue} city={city} acts={acts} />
              </>
            ) : (
              city && (
                <>
                  {invite}
                  <Agenda city={city} acts={acts} choose={choose} />
                  <h4 className="city-head">Places</h4>
                  {city.venues.map((v) => (
                    <button type="button" className="estate-row" key={v.venue} onClick={() => choose(v.venue)}>
                      <Sign path={signs[v.venue]} size={18} />
                      <span>
                        {v.title}
                        {mark(v.venue) && <small className="city-here">{mark(v.venue)}</small>}
                      </span>
                      <small>{v.open ? "Open" : "Closed"}</small>
                    </button>
                  ))}
                  <h4 className="city-head">About {city.name}</h4>
                  <p className="city-about">
                    A {city.word} of {(city.population_k * 1000).toLocaleString("en-GB")} people.
                    {city.clubs.length > (city.home ? 1 : 0) && ` Clubs here: ${city.clubs.slice(0, 6).join(", ")}${city.clubs.length > 6 ? ` and ${city.clubs.length - 6} more` : ""}.`}
                    {city.friends.length > 0 && ` Friends who live here: ${city.friends.join(", ")}.`}
                  </p>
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
