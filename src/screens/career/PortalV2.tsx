import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { api, koText, money, niceDate, ordinal } from "../../api";
import { agendaApi } from "../../agenda/api";
import { useMoveGuard } from "../../agenda/MoveGuard";
import { evaluateMoveRisk } from "../../agenda/matchdayGuard";
import { PLACE_TITLE, duration, travelDetail, type AgendaView, type Place, type PlaceInfo } from "../../agenda/types";
import Crest from "../../components/Crest";
import Modal from "../../ui/Modal";
import { ClubLink, CompetitionLink, useGameNav } from "../../ui/GameNav";
import { MatchLink } from "../../ui/MatchLink";
import { motionReduced, usePrefs } from "../../ui/prefs";
import type { CareerHeader, Message, TableView, TalkKind } from "../../types";
import { talkKindFor } from "../../npc/talkKind";
import { OFFICE_VIEW, screenOf } from "../../office/office";
import type { SpotId } from "../../home/desk";
import { usePressView } from "../../talk/press3d/usePressView";
import type { Tab } from "./CareerScreen";
import ChatDialog from "./ChatDialog";

const OfficeStage = lazy(() => import("../../office/OfficeStage"));
const HomePage = lazy(() => import("../../home/HomePage"));

type SceneId = Place | "club_shop";

interface Hotspot {
  id: string;
  x: number;
  y: number;
  icon: string;
  kicker: string;
  title: string;
  sub?: string;
  badge?: string | number;
  buzz?: boolean;
  onClick: () => void;
}

const SCENE_META: Record<
  SceneId,
  { title: string; code: string; icon: string; img: string; blurb: string; outdoor?: boolean; realPlace?: Place }
> = {
  office: {
    title: "Manager's Office",
    code: "OFFICE // FL.02",
    icon: "💼",
    img: "/v2/office.jpg",
    blurb: "Desk, laptop inbox, buzzing Kickfeed phone, tactical whiteboard and door to club locations.",
    realPlace: "office",
  },
  training_ground: {
    title: "Training Ground",
    code: "PITCH 1 & 2",
    icon: "⚽",
    img: "/v2/training.jpg",
    blurb: "Floodlit first-team pitches, coaching shelter, drills and physio load monitoring.",
    outdoor: true,
    realPlace: "training_ground",
  },
  academy: {
    title: "Youth Academy",
    code: "ACADEMY DOME",
    icon: "🌱",
    img: "/v2/academy.jpg",
    blurb: "Indoor academy turf dome, youth prospects and performance analysis gallery.",
    realPlace: "academy",
  },
  boardroom: {
    title: "Boardroom",
    code: "EXEC SUITE // FL.03",
    icon: "🏛",
    img: "/v2/boardroom.jpg",
    blurb: "Chairman meetings, club objectives, transfer funds and the silverware cabinet.",
    realPlace: "boardroom",
  },
  stadium: {
    title: "Stadium",
    code: "MATCHDAY TUNNEL",
    icon: "🏟",
    img: "/v2/stadium.jpg",
    blurb: "Players' tunnel looking out to the floodlit pitch, dressing rooms and media suite.",
    outdoor: true,
    realPlace: "stadium",
  },
  press_room: {
    title: "Press Room",
    code: "MEDIA SUITE",
    icon: "🎙",
    img: "/v2/press.jpg",
    blurb: "Pre-match and post-match media conferences, broadcast cameras and press briefings.",
    realPlace: "press_room",
  },
  club_shop: {
    title: "Club Shop & Plaza",
    code: "COMMERCIAL // PLAZA",
    icon: "👕",
    img: "/v2/shop.jpg",
    blurb: "Flagship club store, replica kits, commercial partners and supporter buzz.",
  },
  town: {
    title: "In Town",
    code: "CAFÉS & RESTAURANTS",
    icon: "☕",
    img: "/v2/shop.jpg",
    blurb: "Cafés, restaurants and quiet pubs — informal talks, discreet agent meetings and evening run-ins.",
    realPlace: "town",
  },
  home: {
    title: "Manager's Home",
    code: "APARTMENT // QUIET",
    icon: "🏠",
    img: "/v2/home.jpg",
    blurb: "Quiet evening downtime, match video analysis on TV and Kickfeed on the tablet.",
    realPlace: "home",
  },
  hotel: {
    title: "Team Hotel",
    code: "AWAY BASE",
    icon: "🏨",
    img: "/v2/home.jpg",
    blurb: "Away-match team base, match video review and squad preparation.",
    realPlace: "hotel",
  },
};

const RAIL_SCENES: SceneId[] = [
  "office",
  "training_ground",
  "academy",
  "town",
  "boardroom",
  "stadium",
  "press_room",
  "club_shop",
  "home",
];

export default function PortalV2({
  header,
  refresh,
  bootstrapPortal,
  onTab,
  onChange,
}: {
  header: CareerHeader;
  refresh: number;
  bootstrapPortal?: import("../../types").PortalBootstrap | null;
  onTab: (t: Tab) => void;
  onChange: () => void;
  onResume: (c: { id: number; kind: TalkKind }) => void;
}) {
  const [prefs] = usePrefs();
  const person = !!header.seat.person;
  const nav = useGameNav();
  const moveGuard = useMoveGuard();
  const stageRef = useRef<HTMLDivElement>(null);

  const [agenda, setAgenda] = useState<AgendaView | null>(null);
  const [inbox, setInbox] = useState<Message[]>([]);
  const [table, setTable] = useState<TableView | null>(() => bootstrapPortal?.table ?? null);
  const [virtualScene, setVirtualScene] = useState<SceneId | null>(null);
  const [doorOpen, setDoorOpen] = useState(false);
  const [pressOpen, setPressOpen] = useState(false);
  const [personChat, setPersonChat] = useState<TalkKind | null>(null);
  const [parallax, setParallax] = useState<{ x: number; y: number }>({ x: 0, y: 0 });

  useEffect(() => {
    api.inbox().then(setInbox).catch(() => setInbox([]));
    if (!(refresh === 0 && bootstrapPortal)) {
      api.leagueTable(header.competition_id).then(setTable).catch(() => setTable(null));
    }
    if (!person) {
      agendaApi.view().then(setAgenda).catch(() => setAgenda(null));
    } else {
      setAgenda(null);
    }
  }, [refresh, header.competition_id, person, bootstrapPortal]);

  // Real place comes from agenda when available; virtualScene handles Club Shop or non-agenda preview.
  const activeScene: SceneId = virtualScene ?? (agenda?.active ? agenda.now.place : "office");
  const meta = SCENE_META[activeScene] ?? SCENE_META.office;
  // The office is a room in 3D, or the photo. It waits until it is known where the manager is.
  const inOffice = activeScene === "office" && !!agenda,
    officeView = usePressView(inOffice, OFFICE_VIEW),
    office3d = inOffice && officeView.view === "room",
    [decorating, setDecorating] = useState(false);
  const openFromDesk = (id: SpotId) => {
    setDecorating(false);
    if (id === "door") setDoorOpen(true);
    else onTab(screenOf(id, !!header.next_fixture));
  };
  useEffect(() => {
    window.dispatchEvent(new CustomEvent("fsw-place-changed", { detail: { place: activeScene, title: meta.title } }));
  }, [activeScene, meta.title]);
  const unreadCount = useMemo(() => inbox.filter((m) => !m.read).length, [inbox]);
  const next = header.next_fixture;
  const conf = Math.round(header.board_confidence);
  const herePeople = useMemo(() => {
    if (virtualScene && virtualScene !== agenda?.now.place) return [];
    return agenda?.here ?? [];
  }, [agenda, virtualScene]);

  const placeInfoByPlace = useMemo(() => {
    const map = new Map<Place, PlaceInfo>();
    for (const p of agenda?.places ?? []) {
      map.set(p.place, p);
    }
    return map;
  }, [agenda]);

  async function travelTo(target: SceneId) {
    setDoorOpen(false);
    const targetMeta = SCENE_META[target];
    // Virtual-only showroom (Club Shop) or non-agenda seat: switch POV immediately.
    if (!targetMeta.realPlace || !agenda?.active) {
      setVirtualScene(target);
      return;
    }
    // Already physically at that real place: clear any virtual override.
    if (targetMeta.realPlace === agenda.now.place) {
      setVirtualScene(null);
      return;
    }
    const info = placeInfoByPlace.get(targetMeta.realPlace);
    const mins = info?.minutes ?? 10;
    const matchRisk = info ? evaluateMoveRisk(agenda, info) : null;
    moveGuard.guard({
      question: `Travel to ${PLACE_TITLE[targetMeta.realPlace]}?`,
      detail: travelDetail(agenda.now.minute, mins),
      move: true,
      inPerson: agenda.in_person,
      matchRisk,
      onGoToMatch: nav?.proceedSchedule,
      run: async () => {
        const res = await agendaApi.go(targetMeta.realPlace!);
        setAgenda(res.view);
        setVirtualScene(null);
        if (res.message) nav?.notify?.(res.message);
        onChange();
      },
    });
  }

  const onMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    if (motionReduced() || !stageRef.current) return;
    const r = stageRef.current.getBoundingClientRect();
    const nx = (e.clientX - r.left) / r.width - 0.5;
    const ny = (e.clientY - r.top) / r.height - 0.5;
    setParallax({ x: -nx * 14, y: -ny * 8 });
  };

  // Build context-aware hotspots anchored over the photorealistic room elements.
  const hotspots = useMemo<Hotspot[]>(() => {
    const nextTitle = next ? `${next.home} v ${next.away}` : "No upcoming match";
    const nextSub = next ? `${niceDate(next.date)} · ${koText(next)}` : "Open full schedule";

    if (activeScene === "office") {
      return [
        {
          id: "door",
          x: 50,
          y: 38,
          icon: "🚪",
          kicker: "Office Door",
          title: "Go to Club Locations",
          sub: "Training · Academy · Board · Stadium",
          onClick: () => setDoorOpen(true),
        },
        {
          id: "whiteboard",
          x: 16,
          y: 36,
          icon: "📋",
          kicker: "Wall Whiteboard",
          title: "Tactics & Shape",
          sub: "Edit formation & instructions",
          onClick: () => onTab("tactics"),
        },
        {
          id: "tv",
          x: 84,
          y: 34,
          icon: "📺",
          kicker: "Wall Monitor",
          title: header.position && header.played > 0 ? `${ordinal(header.position)} in ${header.competition}` : header.competition,
          sub: "Open League Table",
          onClick: () => onTab("tables"),
        },
        {
          id: "fixture_notes",
          x: 20,
          y: 72,
          icon: "📝",
          kicker: "Desk Notes · Next Match",
          title: nextTitle,
          sub: nextSub,
          onClick: () => onTab(next ? "page:prep" : "fixtures"),
        },
        {
          id: "laptop",
          x: 50,
          y: 73,
          icon: "💻",
          kicker: "Manager's Laptop",
          title: "Priority Inbox",
          sub: header.inbox_decisions > 0 ? `${header.inbox_decisions} decision(s) waiting` : `${unreadCount} unread message(s)`,
          badge: unreadCount > 0 ? unreadCount : undefined,
          onClick: () => onTab("inbox"),
        },
        {
          id: "phone",
          x: 80,
          y: 72,
          icon: "📱",
          kicker: "Smartphone",
          title: "Kickfeed Social",
          sub: "Fan buzz & transfer rumors",
          buzz: true,
          onClick: () => onTab("kickfeed"),
        },
      ];
    }

    if (activeScene === "training_ground") {
      return [
        {
          id: "tg-shelter",
          x: 20,
          y: 52,
          icon: "⏱",
          kicker: "Coaching Shelter",
          title: "Training Schedule",
          sub: "Adjust sessions & intensity",
          onClick: () => onTab("training"),
        },
        {
          id: "tg-pitch",
          x: 68,
          y: 54,
          icon: "⚽",
          kicker: "First-Team Drills",
          title: "Tactics & Match Prep",
          sub: nextTitle,
          onClick: () => onTab("tactics"),
        },
        {
          id: "tg-med",
          x: 45,
          y: 38,
          icon: "✚",
          kicker: "Physio & Fitness",
          title: "Squad & Medical",
          sub: "Check sharpness & injuries",
          onClick: () => onTab("squad"),
        },
      ];
    }

    if (activeScene === "academy") {
      return [
        {
          id: "ac-pitch",
          x: 42,
          y: 58,
          icon: "🌱",
          kicker: "Academy Dome",
          title: "Youth Academy Hub",
          sub: "Inspect U18 / U21 prospects",
          onClick: () => onTab("academy"),
        },
        {
          id: "ac-gallery",
          x: 78,
          y: 44,
          icon: "📊",
          kicker: "Analysis Gallery",
          title: "Squad Depth & States",
          sub: "Compare youth pathways",
          onClick: () => onTab("squad"),
        },
      ];
    }

    if (activeScene === "boardroom") {
      return [
        {
          id: "bd-trophies",
          x: 18,
          y: 42,
          icon: "🏆",
          kicker: "Trophy Cabinet",
          title: "Club History & Honours",
          sub: "Past seasons & records",
          onClick: () => onTab("history"),
        },
        {
          id: "bd-screen",
          x: 56,
          y: 36,
          icon: "🏛",
          kicker: "Board Screen",
          title: `Board Trust · ${conf}%`,
          sub: "Targets, requests & confidence",
          onClick: () => onTab("board"),
        },
        {
          id: "bd-ledger",
          x: 54,
          y: 72,
          icon: "💷",
          kicker: "Finance Ledger",
          title: money(header.balance),
          sub: "Club finances & budgets",
          onClick: () => onTab("club"),
        },
      ];
    }

    if (activeScene === "stadium") {
      return [
        {
          id: "st-pitch",
          x: 50,
          y: 54,
          icon: "🏟",
          kicker: "Matchday Pitch",
          title: nextTitle,
          sub: nextSub,
          onClick: () => onTab("fixtures"),
        },
        {
          id: "st-fac",
          x: 20,
          y: 52,
          icon: "⚙",
          kicker: "Ground & Facilities",
          title: "Club Facilities",
          sub: "Stadium & training upgrades",
          onClick: () => onTab("facilities"),
        },
        {
          id: "st-press",
          x: 80,
          y: 52,
          icon: "🎙",
          kicker: "Media Entrance",
          title: header.press_due ? "Press Conference Due" : "Press & News",
          sub: header.press_due ? "Face journalists now" : "Latest media coverage",
          badge: header.press_due ? "DUE" : undefined,
          onClick: () => (header.press_due ? setPressOpen(true) : onTab("news")),
        },
      ];
    }

    if (activeScene === "press_room") {
      return [
        {
          id: "pr-mics",
          x: 50,
          y: 56,
          icon: "🎙",
          kicker: "Broadcast Desk",
          title: header.press_due ? "Start Press Conference" : "Media & Headlines",
          sub: header.press_due ? "Journalists are waiting" : "Read club news & coverage",
          badge: header.press_due ? "LIVE" : undefined,
          onClick: () => (header.press_due ? setPressOpen(true) : onTab("news")),
        },
      ];
    }

    if (activeScene === "club_shop") {
      return [
        {
          id: "sh-kits",
          x: 22,
          y: 48,
          icon: "👕",
          kicker: "Replica Kits",
          title: "Club Identity & Kits",
          sub: "View shirts & club info",
          onClick: () => onTab("club"),
        },
        {
          id: "sh-comm",
          x: 54,
          y: 56,
          icon: "💼",
          kicker: "Commercial Desk",
          title: "Sponsors & Deals",
          sub: "Manage commercial income",
          onClick: () => onTab("companies"),
        },
        {
          id: "sh-fans",
          x: 80,
          y: 48,
          icon: "🔥",
          kicker: "Supporters Plaza",
          title: "Fan Kickfeed",
          sub: "Read supporter sentiment",
          onClick: () => onTab("kickfeed"),
        },
      ];
    }

    if (activeScene === "town") {
      return [
        {
          id: "tn-meet",
          x: 34,
          y: 52,
          icon: "☕",
          kicker: "Quiet Table",
          title: "Who's in Town & Meetups",
          sub: "Chat face-to-face or invite someone here",
          onClick: () => onTab("schedule"),
        },
        {
          id: "tn-agents",
          x: 64,
          y: 54,
          icon: "🤝",
          kicker: "Discreet Talks",
          title: "Transfers & Recruitment",
          sub: "Shortlist, agents & negotiations",
          onClick: () => onTab("transfers"),
        },
        {
          id: "tn-buzz",
          x: 82,
          y: 44,
          icon: "📱",
          kicker: "Local Buzz",
          title: "Kickfeed & Press",
          sub: "Catch up on town & media gossip",
          onClick: () => onTab("kickfeed"),
        },
      ];
    }

    // Home / Hotel
    return [
      {
        id: "hm-tv",
        x: 53,
        y: 44,
        icon: "📺",
        kicker: "Match Tape TV",
        title: "Saved Matches & News",
        sub: "Review highlights & reports",
        onClick: () => onTab("saved"),
      },
      {
        id: "hm-tablet",
        x: 42,
        y: 74,
        icon: "📱",
        kicker: "Coffee Table",
        title: "Kickfeed & Rumors",
        sub: "Catch up on football buzz",
        onClick: () => onTab("kickfeed"),
      },
      {
        id: "hm-diary",
        x: 72,
        y: 72,
        icon: "📅",
        kicker: "Evening Planner",
        title: "Diary & Routine",
        sub: "Check tomorrow's schedule",
        onClick: () => onTab("schedule"),
      },
    ];
  }, [activeScene, header, next, unreadCount, conf, onTab]);

  const isBento =
    prefs.uiVersion === "v4"
      ? prefs.v4Layout === "bento"
      : prefs.uiVersion === "v3"
        ? prefs.v3Layout === "bento"
        : prefs.v2Layout === "bento";
  const topSlice = useMemo(() => {
    if (!table) return [];
    const idx = table.rows.findIndex((r) => r.club_id === header.club_id);
    const start = Math.max(0, Math.min(idx - 2, table.rows.length - 5));
    return table.rows.slice(start, start + 5);
  }, [table, header.club_id]);

  return (
    <div className={`v2-portal ${isBento ? "v2-portal-layout-bento" : ""}`}>
      {moveGuard.dialog}

      {pressOpen && (
        <ChatDialog
          kind={{ kind: "press", fixture: null }}
          onClose={(changed) => {
            setPressOpen(false);
            if (changed) onChange();
          }}
        />
      )}

      {/* Door / Location Travel Modal */}
      {doorOpen && (
        <Modal title="Club Locations — Where to go?" onClose={() => setDoorOpen(false)} size="wide">
          <p className="muted small" style={{ marginTop: 0 }}>
            Step through the door to visit any area of the club. Travel time updates your daily clock when moving between real club venues.
          </p>
          <div className="v2-door-grid">
            {RAIL_SCENES.map((sid) => {
              const m = SCENE_META[sid];
              const info = m.realPlace ? placeInfoByPlace.get(m.realPlace) : undefined;
              const isHere = sid === activeScene;
              return (
                <button
                  key={sid}
                  type="button"
                  className={`v2-door-card ${isHere ? "current" : ""}`}
                  onClick={() => void travelTo(sid)}
                >
                  <div className="spread">
                    <strong>
                      {m.icon} {m.title}
                    </strong>
                    {isHere ? (
                      <span className="badge">Here</span>
                    ) : info ? (
                      <span className="muted small">{duration(info.minutes)}</span>
                    ) : (
                      <span className="muted small">Visit</span>
                    )}
                  </div>
                  <span className="muted small">{m.blurb}</span>
                  {info && info.people > 0 && (
                    <span className="small" style={{ color: "var(--accent)", fontWeight: 600 }}>
                      ● {info.people} {info.people === 1 ? "person" : "people"} here
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </Modal>
      )}

      {/* Direct conversation window when clicking a person in "Who's Here" */}
      {personChat && (
        <ChatDialog
          kind={personChat}
          onClose={(changed) => {
            setPersonChat(null);
            if (changed) onChange();
          }}
        />
      )}

      {decorating && (
        <Suspense fallback={null}>
          <HomePage office={openFromDesk} onClose={() => setDecorating(false)} />
        </Suspense>
      )}

      {/* PRIMARY POV COLUMN */}
      <div style={{ display: "grid", gap: 12, minWidth: 0 }}>
        <section
          ref={stageRef}
          className="v2-stage"
          onMouseMove={onMouseMove}
          onMouseLeave={() => setParallax({ x: 0, y: 0 })}
          aria-label={`${meta.title} interactive point of view`}
        >
          {office3d ? (
            // A conversation in the office draws the same room, so this one makes way for it.
            !decorating &&
            !personChat && (
              <Suspense fallback={null}>
                <OfficeStage refresh={refresh} quality={officeView.quality} onOpen={openFromDesk} onLost={officeView.lost} />
              </Suspense>
            )
          ) : (
            <>
              {/* Photorealistic Backdrop with Subtle Parallax */}
              <div
                className="v2-backdrop-wrap"
                style={{ transform: `translate3d(${parallax.x}px, ${parallax.y}px, 0) scale(1.03)` }}
              >
                <img className="v2-backdrop-img" src={meta.img} alt={meta.title} />
              </div>
              <div className="v2-vignette" />
              <div className="v2-ambient-glow" />
            </>
          )}
          {meta.outdoor && <div className="v2-rain-fx" />}

          {/* Top Floating HUD inside POV */}
          <div className="v2-stage-top">
            <div className="v2-pill v2-pill-slant">
              <span className="v2-live-dot" />
              <strong>{meta.title}</strong>
              <span className="muted">· {meta.code}</span>
              {agenda?.active && <span className="muted">· {agenda.clock}</span>}
            </div>
            {inOffice && officeView.view && (
              <div className="v2-pill v2-pill-slant">
                <div className="office-switch" role="group" aria-label="How to show your office">
                  <button type="button" aria-pressed={office3d} onClick={() => officeView.show("room")}>
                    3D
                  </button>
                  <button type="button" aria-pressed={!office3d} onClick={() => officeView.show("text")} title="A photo with the same buttons. Easier on a slower PC.">
                    Photo
                  </button>
                </div>
                {office3d && (
                  <button type="button" className="link small" onClick={() => setDecorating(true)}>
                    Decorate
                  </button>
                )}
                {officeView.trouble === "lost" && <span className="muted">3D can&apos;t be shown right now</span>}
              </div>
            )}
            <div className="v2-pill v2-pill-slant">
              <span>{header.club}</span>
              {header.position && header.played > 0 && (
                <>
                  <span className="muted">·</span>
                  <strong style={{ color: "var(--accent)" }}>{ordinal(header.position)}</strong>
                </>
              )}
              <span className="muted">·</span>
              <span>Trust {conf}%</span>
            </div>
          </div>

          {/* Clickable Photorealistic Hotspots */}
          {!office3d && (
            <div className="v2-hotspots">
              {hotspots.map((h) => (
                <button
                  key={h.id}
                  type="button"
                  className={`v2-hotspot ${h.buzz ? "v2-hotspot-buzz" : ""}`}
                  style={{ left: `${h.x}%`, top: `${h.y}%` }}
                  onClick={h.onClick}
                >
                  <div className="v2-hotspot-card">
                    <span className="v2-hotspot-icon" aria-hidden="true">
                      {h.icon}
                    </span>
                    <div style={{ minWidth: 0 }}>
                      <div className="v2-hotspot-kicker">{h.kicker}</div>
                      <div className="v2-hotspot-title">{h.title}</div>
                      {h.sub && <div className="v2-hotspot-sub">{h.sub}</div>}
                    </div>
                    {h.badge !== undefined && <span className="v2-hotspot-badge">{h.badge}</span>}
                  </div>
                  <span className="v2-hotspot-pin" aria-hidden="true" />
                </button>
              ))}
            </div>
          )}

          {/* Bottom Floating Docks: Who's Here (Left) + Telemetry & Door (Right) */}
          <div className="v2-stage-bottom">
            <div className="v2-dock-panel v2-whos-here">
              <div className="v2-dock-head">
                <span>● Who&apos;s Here</span>
                <span className="muted">{herePeople.length} present</span>
              </div>
              {herePeople.length > 0 ? (
                <div className="v2-people-row">
                  {herePeople.slice(0, 6).map((p) => (
                    <button
                      key={`${p.who.kind}-${"id" in p.who ? p.who.id : "u"}`}
                      type="button"
                      className="v2-person-chip"
                      onClick={() => {
                        const tk = talkKindFor(p.who);
                        if (tk) setPersonChat(tk);
                        else onTab("contacts");
                      }}
                    >
                      <span className="v2-person-avatar">
                        {p.name
                          .split(/\s+/)
                          .map((w) => w[0])
                          .join("")
                          .slice(0, 2)
                          .toUpperCase()}
                      </span>
                      <span>{p.name}</span>
                      <span className="v2-person-role">{p.role}</span>
                    </button>
                  ))}
                  {herePeople.length > 6 && (
                    <button type="button" className="v2-person-chip" onClick={() => onTab("schedule")}>
                      +{herePeople.length - 6} more →
                    </button>
                  )}
                </div>
              ) : (
                <div className="small muted">
                  Quiet right now —{" "}
                  <button type="button" className="link small" onClick={() => onTab("contacts")}>
                    call someone in People &amp; Talk
                  </button>
                  .
                </div>
              )}
            </div>

            <div className="v2-dock-panel v2-telemetry-dock">
              <div className="v2-stat-pills">
                <span>
                  Balance <strong>{money(header.balance)}</strong>
                </span>
                <span>
                  Inbox <strong>{unreadCount}</strong>
                </span>
                {next && (
                  <span>
                    Next <strong>{next.home_id === header.club_id ? `vs ${next.away}` : `@ ${next.home}`}</strong>
                  </span>
                )}
              </div>
              <div className="row tight">
                <button type="button" className="secondary small" onClick={() => onTab("schedule")}>
                  Diary
                </button>
                <button type="button" className="small" onClick={() => setDoorOpen(true)}>
                  🚪 Go to Location
                </button>
              </div>
            </div>
          </div>
        </section>

        {/* Quick Location Travel Rail */}
        <nav className="v2-location-rail" aria-label="Club locations">
          <div className="v2-rail-buttons">
            {RAIL_SCENES.map((sid) => {
              const m = SCENE_META[sid];
              const info = m.realPlace ? placeInfoByPlace.get(m.realPlace) : undefined;
              return (
                <button
                  key={sid}
                  type="button"
                  className={`v2-loc-btn ${sid === activeScene ? "active" : ""}`}
                  onClick={() => void travelTo(sid)}
                >
                  <span>{m.icon}</span>
                  <span>{m.title}</span>
                  {info && info.people > 0 && <span className="v2-loc-count">{info.people}</span>}
                </button>
              );
            })}
          </div>
        </nav>
      </div>

      {/* EXECUTIVE BENTO SIDE COLUMN (active when V2 Layout === "bento") */}
      {isBento && (
        <aside className="v2-bento-side">
          <div className="v2-bento-card">
            <div className="v2-bento-head">
              <span>Next Match</span>
              <button type="button" className="link small" onClick={() => onTab("tactics")}>
                Tactics →
              </button>
            </div>
            {next ? (
              <>
                <div className="versus">
                  <div>
                    <Crest
                      club={next.home_id}
                      seed={next.home_kit.crest}
                      primary={next.home_kit.primary}
                      secondary={next.home_kit.secondary}
                      code={next.home_kit.code}
                      size={32}
                    />
                    <strong className="small">
                      <ClubLink id={next.home_id} name={next.home} />
                    </strong>
                  </div>
                  <MatchLink fixture={next.id} played={false} className="muted">
                    v
                  </MatchLink>
                  <div>
                    <Crest
                      club={next.away_id}
                      seed={next.away_kit.crest}
                      primary={next.away_kit.primary}
                      secondary={next.away_kit.secondary}
                      code={next.away_kit.code}
                      size={32}
                    />
                    <strong className="small">
                      <ClubLink id={next.away_id} name={next.away} />
                    </strong>
                  </div>
                </div>
                <div className="small muted center-text">
                  <CompetitionLink id={next.competition_id} name={next.competition} /> · {niceDate(next.date)} · {koText(next)}
                </div>
              </>
            ) : (
              <p className="small muted" style={{ margin: 0 }}>
                No upcoming match scheduled.
              </p>
            )}
          </div>

          <div className="v2-bento-card">
            <div className="v2-bento-head">
              <span>Priority Inbox</span>
              <button type="button" className="link small" onClick={() => onTab("inbox")}>
                Open ({unreadCount}) →
              </button>
            </div>
            {inbox.slice(0, 3).map((m) => (
              <button
                key={m.id}
                type="button"
                className="secondary small"
                style={{ textAlign: "left", display: "grid", gap: 2, padding: "7px 10px" }}
                onClick={() => onTab("inbox")}
              >
                <strong style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>{m.subject}</strong>
                <span className="muted" style={{ fontSize: 11 }}>
                  {niceDate(m.date)}
                </span>
              </button>
            ))}
            {inbox.length === 0 && (
              <p className="small muted" style={{ margin: 0 }}>
                Inbox is clear.
              </p>
            )}
          </div>

          {topSlice.length > 0 && (
            <div className="v2-bento-card">
              <div className="v2-bento-head">
                <span>{header.competition}</span>
                <button type="button" className="link small" onClick={() => onTab("tables")}>
                  Full Table →
                </button>
              </div>
              <div style={{ display: "grid", gap: 4, fontSize: 12, fontVariantNumeric: "tabular-nums" }}>
                {topSlice.map((r) => (
                  <div
                    key={r.club_id}
                    className="spread"
                    style={{
                      padding: "4px 8px",
                      borderRadius: 6,
                      background: r.club_id === header.club_id ? "color-mix(in srgb, var(--accent) 18%, transparent)" : "transparent",
                      fontWeight: r.club_id === header.club_id ? 700 : 400,
                    }}
                  >
                    <span>
                      {r.position}. {r.club}
                    </span>
                    <strong>{r.points} pts</strong>
                  </div>
                ))}
              </div>
            </div>
          )}
        </aside>
      )}
    </div>
  );
}
