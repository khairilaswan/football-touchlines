import { useEffect, useMemo, useRef, useState } from "react";
import { clockOf } from "../../agenda/types";
import { savedQuality } from "../../screens/career/live/three/quality";
import Modal from "../../ui/Modal";
import { motionReduced } from "../../ui/prefs";
import { facilitiesApi } from "../api";
import { academyTeams, type FacilitiesView, type GroundPlayer, type GroundTask, type GroundTeam, type Practice, type TrainingGroundView } from "../types";
import { estatePlan, type Identity } from "./plan";
import { onNow, showOf } from "./roster";
import Gym from "../gym/Gym";
import PlayerCard, { moodOf, share, tone } from "./PlayerCard";
import { useSquadArt, useStaged } from "./useSquad";
import { useGround } from "./useGround";
import type { Viewer } from "./viewer";
import "./estate.css";
import "./masterplan.css";
import "./studio.css";

const LIST_ONLY = "fsw.ground.list";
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
  /** Look into the gym first, also when nobody is in it. */
  gym?: boolean;
  refresh?: unknown;
  onClose: () => void;
}

/** Watch a team train, from the touchline, from the air, or in the gym. It changes nothing in the career. */
export default function TrainingGround({ team = "senior", at, gym, refresh, onClose }: Props) {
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
        <Sessions view={estate.view} info={estate.info} team={team} at={at} gym={gym} ground={ground} />
      ) : error ? (
        <p className="error">{error}</p>
      ) : (
        <p className="muted">Loading the training ground…</p>
      )}
    </Modal>
  );
}

interface Day extends Pick<Props, "at" | "gym"> {
  view: FacilitiesView;
  info: Identity | null;
  team: GroundTeam;
  ground: TrainingGroundView;
}

function Sessions({ view, info, team, at, gym, ground }: Day) {
  /** The session in the gym that is on, or the next one, or the last one of the day. */
  const power = useMemo(() => {
    const all = ground.sessions.filter((s) => s.scene === "gym");
    return all.find((s) => ground.minute < s.start + 60) ?? all[all.length - 1];
  }, [ground]);
  const [start, setStart] = useState(() => ((gym && power) || onNow(ground, at, true))?.start),
    // In the gym while the session is somewhere else, so nobody is in it.
    [alone, setAlone] = useState(!!gym && !power),
    [wish, setWish] = useState<boolean>(),
    [games, setGames] = useState<Record<number, Practice | string>>({});
  const [chosen, setChosen] = useState<number>(),
    [mode, setMode] = useState<"Training" | "Orbit">("Training"),
    [playing, setPlaying] = useState(() => !motionReduced()),
    // They wait while a talk or a profile covers them.
    [covered, setCovered] = useState(false);
  const session = ground.sessions.find((s) => s.start === start),
    inGym = ground.gym > 0 && (alone || session?.scene === "gym"),
    ball = !alone && (session?.scene === "ball" || session?.scene === "match"),
    match = ball && (wish ?? session!.scene === "match"),
    game = match ? games[session!.start] : undefined,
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
  const missing = !inGym && !!plan && !plot;

  const host = useRef<HTMLDivElement>(null);
  const [viewer, setViewer] = useState<Viewer>(),
    // The list alone is for a slower PC, and for one that can't draw this.
    [drawn, setDrawn] = useState<"3d" | "list" | "lost">(() => (localStorage.getItem(LIST_ONLY) ? "list" : "3d"));
  const flat = drawn !== "3d";
  const latest = useRef(mode);
  latest.current = mode;
  useEffect(() => {
    if (!plan || !plot || inGym || flat) return;
    let live = true,
      frame = 0,
      mounted: Viewer | undefined;
    const lost = () => {
      if (!live) return;
      setViewer(undefined);
      setDrawn("lost");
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
              mounted.angle(latest.current, plot);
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
      setViewer(undefined);
    };
  }, [plan, plot, quality, inGym, flat]);
  const art = useSquadArt(inGym || flat ? undefined : ground, () => setDrawn("lost"));
  const ready = useStaged({ viewer, art, ground, session, show, plot, playing: playing && !covered, chosen, choose: setChosen });
  useEffect(() => viewer?.look(), [viewer, art, show]);

  const angle = (next: typeof mode) => {
    setMode(next);
    viewer?.angle(next, plot);
  };
  // Without the free evening.
  const day = ground.sessions.slice(0, ground.sessions.map((s) => s.scene !== "break").lastIndexOf(true) + 1);
  const people = [...ground.players, ...(practice?.guests ?? [])];
  const one = people.find((p) => p.player.id === chosen);
  const taskOf = (p: GroundPlayer) => session?.tasks[ground.players.indexOf(p)];
  const nobody = ground.closed ?? session?.empty,
    empty = alone ? (nobody && !session ? nobody : "Nobody is in the gym. There is no power session today") : nobody;
  const loading = !flat && !missing && !inGym && (!viewer || !ready || show === undefined);
  const draw = (next: "3d" | "list") => {
    setDrawn(next);
    if (next === "list") localStorage.setItem(LIST_ONLY, "1");
    else localStorage.removeItem(LIST_ONLY);
  };
  // On a day with nothing but the gym there is no pitch to go to.
  const pitch = onNow(ground, at);
  const visit = (into: boolean) => {
    setAlone(into && !power);
    setStart((into ? power : pitch)?.start ?? start);
    setWish(undefined);
    setChosen(undefined);
  };
  return (
    <div className="ground" onPointerMove={() => covered && setCovered(false)}>
      <div className="mp-tools">
        {day.length > 0 && (
          <select
            aria-label="Session"
            value={alone ? "" : start}
            onChange={(ev) => {
              setStart(+ev.target.value);
              setAlone(false);
              setWish(undefined);
              setChosen(undefined);
            }}
          >
            {alone && <option value="">The empty gym</option>}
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
        {ground.gym > 0 && (!inGym || pitch?.scene !== "gym") && (
          <button type="button" className="secondary" onClick={() => visit(!inGym)}>
            {inGym ? "To the pitch" : "Visit the gym"}
          </button>
        )}
        {!flat && !missing && !inGym && (
          <div className="estate-switch" role="group" aria-label="Camera">
            <button type="button" aria-pressed={mode === "Training"} onClick={() => angle("Training")}>
              Touchline
            </button>
            <button type="button" aria-pressed={mode === "Orbit"} onClick={() => angle("Orbit")}>
              Free camera
            </button>
          </div>
        )}
        {!flat && !missing && (inGym ? !alone : show) && (
          <button type="button" className="secondary" onClick={() => setPlaying(!playing)}>
            {playing ? "Pause" : "Play"}
          </button>
        )}
        {!missing && (
          <div className="estate-switch" role="group" aria-label="View">
            <button type="button" aria-pressed={!flat} onClick={() => draw("3d")}>
              3D
            </button>
            <button type="button" aria-pressed={flat} onClick={() => draw("list")}>
              List
            </button>
          </div>
        )}
      </div>
      {typeof game === "string" && <p className="fac-note">{game}</p>}
      <div className="mp-grid">
        <div className="mp-drawing">
          <div className="mp-surface">
            {!flat && inGym && (
              <Gym
                view={view}
                ground={ground}
                session={alone ? undefined : session}
                quality={quality}
                playing={playing && !covered}
                chosen={chosen}
                choose={setChosen}
                lost={() => setDrawn("lost")}
              />
            )}
            {!flat && !missing && !inGym && <div className="estate-orbit" ref={host} />}
            {loading && (
              <div className="estate-loading" role="status" aria-live="polite">
                <span className="estate-spinner" aria-hidden="true" />
                <strong>{ready ? "Picking the teams…" : "Walking out to the pitch…"}</strong>
              </div>
            )}
            {empty && !loading && <p className="ground-empty">{empty}</p>}
            {show && viewer && !loading && mode === "Training" && (
              <div className="studio-overlay">
                <button type="button" onClick={() => viewer?.look()}>
                  {one ? "Follow " + one.player.name : match ? "Follow the ball" : "Follow the squad"}
                </button>
              </div>
            )}
          </div>
          <div className="mp-hint">
            {drawn === "lost"
              ? "3D is unavailable here. The list shows what everybody does."
              : flat
                ? "The list shows what everybody does."
                : inGym
                  ? "Drag to look around · scroll to zoom" + (alone ? "" : " · click a player")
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
              cover={() => setCovered(true)}
            />
          ) : (
            <h3>{alone ? "Club gym" : session && !ground.closed ? `${clockOf(session.start)} · ${session.name}` : "No training today"}</h3>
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
