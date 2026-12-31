import { useEffect, useMemo, useRef, useState } from "react";
import { clockOf } from "../../agenda/types";
import { FreshnessTag } from "../../screens/career/SquadPanel";
import { savedQuality } from "../../screens/career/live/three/quality";
import { useGameNav } from "../../ui/GameNav";
import Modal from "../../ui/Modal";
import { motionReduced } from "../../ui/prefs";
import { facilitiesApi } from "../api";
import { academyTeams, type FacilitiesView, type GroundPlayer, type GroundTask, type GroundTeam, type Practice, type TrainingGroundView } from "../types";
import { estatePlan, type Identity } from "./plan";
import { onNow, showOf } from "./roster";
import type { Squad, SquadArt } from "./squad";
import { useGround } from "./useGround";
import type { Viewer } from "./viewer";
import "./estate.css";
import "./masterplan.css";
import "./studio.css";

const groups: [GroundTask, string][] = [
  ["train", "Training"],
  ["recover", "Light work"],
  ["physio", "With the physio"],
  ["away", "Not here"],
];

interface Props {
  team?: GroundTeam;
  /** The time to begin with, in minutes after midnight. Without it, now. */
  at?: number;
  refresh?: unknown;
  onClose: () => void;
}

/** Watch a team train, from the touchline or from the air. It changes nothing in the career. */
export default function TrainingGround({ team = "senior", at, refresh, onClose }: Props) {
  const [estate, setEstate] = useState<{ view: FacilitiesView; info: Identity | null }>(),
    [ground, setGround] = useState<TrainingGroundView>(),
    [error, setError] = useState<string>();
  useEffect(() => {
    let live = true;
    Promise.all([facilitiesApi.view(), facilitiesApi.info().catch(() => null)])
      .then(([view, info]) => live && setEstate({ view, info }))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, []);
  // A talk can change how somebody feels.
  useEffect(() => {
    let live = true;
    facilitiesApi
      .trainingGround(team)
      .then((g) => live && setGround(g))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [team, refresh]);
  return (
    <Modal title={team === "senior" ? ground?.name || "Training ground" : `${academyTeams[team]} training`} size="huge" className="mp-window studio" onClose={onClose}>
      {estate && ground ? (
        <Sessions view={estate.view} info={estate.info} team={team} at={at} ground={ground} />
      ) : error ? (
        <p className="error">{error}</p>
      ) : (
        <p className="muted">Loading the training ground…</p>
      )}
    </Modal>
  );
}

interface Day extends Pick<Props, "at"> {
  view: FacilitiesView;
  info: Identity | null;
  team: GroundTeam;
  ground: TrainingGroundView;
}

function Sessions({ view, info, team, at, ground }: Day) {
  const nav = useGameNav();
  const [start, setStart] = useState(() => onNow(ground, at)?.start),
    [wish, setWish] = useState<boolean>(),
    [games, setGames] = useState<Record<number, Practice | string>>({});
  const [chosen, setChosen] = useState<number>(),
    [mode, setMode] = useState<"Training" | "Orbit">("Training"),
    [playing, setPlaying] = useState(() => !motionReduced()),
    // They wait while a talk or a profile covers them.
    [covered, setCovered] = useState(false);
  const session = ground.sessions.find((s) => s.start === start),
    ball = session?.scene === "ball" || session?.scene === "match",
    match = ball && (wish ?? session.scene === "match"),
    game = match ? games[session.start] : undefined,
    practice = typeof game === "object" ? game : undefined;
  useEffect(() => {
    if (!match || start === undefined || games[start]) return;
    let live = true;
    facilitiesApi
      .practice(team, start)
      .catch(String)
      .then((g) => live && setGames((all) => ({ ...all, [start]: g })));
    return () => {
      live = false;
    };
  }, [match, team, start, games]);
  // Undefined while the practice match is on its way, and null when the pitch is empty.
  const show = useMemo(
    () => (!session ? null : match && !game ? undefined : showOf(ground, session, practice)),
    [ground, session, match, game, practice],
  );

  const [quality] = useState(() => savedQuality(localStorage.getItem("fsw.match.quality"), navigator.hardwareConcurrency));
  const model = useGround(view.stadium, quality);
  const site = view.estate?.state.layout.placements.training_ground.site ?? "home";
  const plan = useMemo(() => (model === undefined ? undefined : estatePlan(view, info, site, undefined, model ?? undefined)), [view, info, site, model]);
  const plot = plan?.lots.find((p) => p.row.kind === "training_ground" && p.row.level > 0);
  const missing = !!plan && !plot;

  const host = useRef<HTMLDivElement>(null),
    squad = useRef<Squad>();
  const [viewer, setViewer] = useState<Viewer>(),
    [art, setArt] = useState<{ mount: typeof import("./squad").mountSquad; art: SquadArt }>(),
    [flat, setFlat] = useState(false),
    [ready, setReady] = useState(false);
  const latest = useRef({ mode, ground });
  latest.current = { mode, ground };
  useEffect(() => {
    if (!plan || !plot) return;
    let live = true,
      frame = 0,
      mounted: Viewer | undefined;
    const lost = () => {
      if (!live) return;
      setViewer(undefined);
      setFlat(true);
    };
    import("./viewer")
      .then(({ mountEstate }) => {
        // The loading note is drawn before the estate takes the thread.
        frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(() => {
            if (!live || !host.current) return;
            try {
              const canvas = document.createElement("canvas");
              canvas.setAttribute("aria-label", "The squad on the training pitch. Drag or use the arrow keys to look around, W A S D to walk.");
              host.current.replaceChildren(canvas);
              mounted = mountEstate(canvas, document.createElement("div"), plan, quality, () => {}, lost);
              mounted.angle(latest.current.mode, plot);
              setViewer(mounted);
            } catch {
              lost();
            }
          });
        });
      })
      .catch(lost);
    return () => {
      live = false;
      cancelAnimationFrame(frame);
      mounted?.dispose();
    };
  }, [plan, plot, quality]);
  useEffect(() => {
    const away = new AbortController();
    let loaded: SquadArt | undefined;
    import("./squad")
      .then(async ({ loadSquadArt, mountSquad }) => {
        loaded = await loadSquadArt(latest.current.ground, away.signal);
        if (away.signal.aborted) loaded.dispose();
        else setArt({ mount: mountSquad, art: loaded });
      })
      .catch(() => {
        if (!away.signal.aborted) setFlat(true);
      });
    return () => {
      away.abort();
      loaded?.dispose();
    };
  }, []);
  // After a talk the same programme goes on from where it was.
  const programme = (show && session && session.start + show.programme) || undefined,
    before = useRef<string>();
  useEffect(() => {
    if (!viewer || !art || show === undefined || !plot) return;
    const clock = before.current === programme ? squad.current?.time() : 0;
    before.current = programme;
    squad.current = undefined;
    if (show) viewer.people((stage) => (squad.current = art.mount(stage, plot, ground, show, art.art, clock)), setChosen);
    else viewer.people();
    setReady(true);
  }, [viewer, art, show, plot, ground, programme]);
  const running = playing && !covered;
  useEffect(() => {
    squad.current?.play(running);
    viewer?.wake();
  }, [viewer, art, show, running]);
  useEffect(() => viewer?.look(), [viewer, art, show]);
  useEffect(() => {
    squad.current?.choose(chosen);
    if (chosen === undefined) viewer?.wake();
    else viewer?.look();
  }, [viewer, art, show, chosen]);

  const angle = (next: typeof mode) => {
    setMode(next);
    viewer?.angle(next, plot);
  };
  const cover = (open: () => void) => {
    setCovered(true);
    open();
  };
  // Without the free evening.
  const day = ground.sessions.slice(0, ground.sessions.map((s) => s.scene !== "break").lastIndexOf(true) + 1);
  const people = [...ground.players, ...(practice?.guests ?? [])];
  const one = people.find((p) => p.player.id === chosen);
  const taskOf = (p: GroundPlayer) => session?.tasks[ground.players.indexOf(p)];
  const empty = ground.closed ?? session?.empty;
  const loading = !flat && !missing && (!ready || show === undefined);
  return (
    <div className="ground" onPointerMove={() => covered && setCovered(false)}>
      <div className="mp-tools">
        {day.length > 0 && (
          <select
            aria-label="Session"
            value={start}
            onChange={(ev) => {
              setStart(+ev.target.value);
              setWish(undefined);
              setChosen(undefined);
            }}
          >
            {day.map((s) => (
              <option key={s.start} value={s.start}>
                {clockOf(s.start)} · {s.name}
                {ground.minute >= s.start && ground.minute < s.start + 60 ? " (now)" : ""}
              </option>
            ))}
          </select>
        )}
        {ball && (
          <div className="estate-switch" role="group" aria-label="Part of the session">
            <button type="button" aria-pressed={!match} onClick={() => setWish(false)}>
              Warm-up
            </button>
            <button type="button" aria-pressed={match} onClick={() => setWish(true)}>
              Practice match
            </button>
          </div>
        )}
        {!flat && !missing && (
          <>
            <div className="estate-switch" role="group" aria-label="Camera">
              <button type="button" aria-pressed={mode === "Training"} onClick={() => angle("Training")}>
                Touchline
              </button>
              <button type="button" aria-pressed={mode === "Orbit"} onClick={() => angle("Orbit")}>
                Free camera
              </button>
            </div>
            {show && (
              <button type="button" className="secondary" onClick={() => setPlaying(!playing)}>
                {playing ? "Pause" : "Play"}
              </button>
            )}
          </>
        )}
      </div>
      {typeof game === "string" && <p className="fac-note">{game}</p>}
      <div className="mp-grid">
        <div className="mp-drawing">
          <div className="mp-surface">
            {!flat && !missing && <div className="estate-orbit" ref={host} />}
            {loading && (
              <div className="estate-loading" role="status" aria-live="polite">
                <span className="estate-spinner" aria-hidden="true" />
                <strong>{ready ? "Picking the teams…" : "Walking out to the pitch…"}</strong>
              </div>
            )}
            {empty && !loading && <p className="ground-empty">{empty}</p>}
            {show && !loading && mode === "Training" && (
              <div className="studio-overlay">
                <button type="button" onClick={() => viewer?.look()}>
                  {one ? "Follow " + one.player.name : match ? "Follow the ball" : "Follow the squad"}
                </button>
              </div>
            )}
          </div>
          <div className="mp-hint">
            {flat
              ? "3D is unavailable here. The list shows what everybody does."
              : missing
                ? "The club has no training pitch of its own to show."
                : (mode === "Training" ? "Drag to look around · scroll to zoom · W A S D to walk" : "Drag to orbit · scroll to zoom · right-drag to pan") +
                  (show ? " · click a player" : "")}
          </div>
        </div>
        <div className="mp-sidebar">
          {one ? (
            <PlayerCard
              p={one}
              note={practice?.guests.includes(one) ? "Helps out in the practice match" : taskOf(one)?.[1]}
              close={() => setChosen(undefined)}
            >
              {nav?.openChat && (
                <button type="button" onClick={() => cover(() => nav.openChat!({ kind: "player", id: one.player.id }))}>
                  Talk
                </button>
              )}
              {nav && (
                <button type="button" className="secondary" onClick={() => cover(() => nav.openPlayer(one.player.id))}>
                  Profile
                </button>
              )}
            </PlayerCard>
          ) : (
            <h3>{session && !ground.closed ? `${clockOf(session.start)} · ${session.name}` : "No training today"}</h3>
          )}
          {!empty &&
            groups.map(([task, title]) => {
              const list = ground.players.filter((p) => taskOf(p)?.[0] === task);
              if (!list.length) return null;
              return (
                <section key={task} className="ground-group">
                  <h4>
                    {session?.scene === "recovery" && task === "recover" ? "Recovery" : title} · {list.length}
                    {task !== "away" && <small>Fitness</small>}
                  </h4>
                  {list.map((p) =>
                    task === "away" ? (
                      <p key={p.player.id}>
                        {p.player.name} <small>{taskOf(p)![1]}</small>
                      </p>
                    ) : (
                      <Row key={p.player.id} p={p} chosen={p === one} choose={setChosen} />
                    ),
                  )}
                </section>
              );
            })}
          {!!practice?.guests.length && (
            <section className="ground-group">
              <h4>
                Helping out · {practice.guests.length}
                <small>Fitness</small>
              </h4>
              {practice.guests.map((p) => (
                <Row key={p.player.id} p={p} chosen={p === one} choose={setChosen} />
              ))}
            </section>
          )}
        </div>
      </div>
    </div>
  );
}

const share = (part: number) => Math.round(part * 100) + "%";

const moodOf = (p: GroundPlayer) => p.mood_word[0].toUpperCase() + p.mood_word.slice(1);
const tone = ({ mood }: GroundPlayer) => (mood >= 15 ? "good" : mood <= -40 ? "bad" : mood <= -15 ? "warn" : "");

function Row({ p, chosen, choose }: { p: GroundPlayer; chosen: boolean; choose: (id: number | undefined) => void }) {
  return (
    <button type="button" className="ground-row" aria-pressed={chosen} onClick={() => choose(chosen ? undefined : p.player.id)}>
      <span className={`pos pos-${p.player.natural_position}`}>{p.player.natural_position}</span>
      <span>{p.player.name}</span>
      {tone(p) && <i className={"ground-mood " + tone(p)} data-tip={moodOf(p)} aria-label={moodOf(p)} />}
      <small>{share(p.player.condition)}</small>
    </button>
  );
}

function PlayerCard({ p, note, close, children }: { p: GroundPlayer; note?: string; close: () => void; children: React.ReactNode }) {
  return (
    <div className="ground-card">
      <header>
        <h3>{p.player.name}</h3>
        <button type="button" className="link" aria-label="Back to the squad" onClick={close}>
          ✕
        </button>
      </header>
      {note && <p>{note}</p>}
      <dl>
        <dt>Fitness</dt>
        <dd>{share(p.player.condition)}</dd>
        <dt>Match sharpness</dt>
        <dd>{share(p.sharpness)}</dd>
        <dt>Mood</dt>
        <dd>
          <span className={tone(p) && "tag " + tone(p)}>{moodOf(p)}</span>
        </dd>
        {p.freshness !== "fresh" && (
          <>
            <dt>Workload</dt>
            <dd>
              <FreshnessTag f={p.freshness} />
            </dd>
          </>
        )}
        {p.injury_days > 0 && (
          <>
            <dt>Injured</dt>
            <dd>{p.injury_days === 1 ? "1 more day" : p.injury_days + " more days"}</dd>
          </>
        )}
      </dl>
      <div className="mp-pair">{children}</div>
    </div>
  );
}
