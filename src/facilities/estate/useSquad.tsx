import { useEffect, useMemo, useRef, useState } from "react";
import { clockOf } from "../../agenda/types";
import { motionReduced } from "../../ui/prefs";
import { facilitiesApi } from "../api";
import type { GroundSession, Practice, TrainingGroundView } from "../types";
import type { Plan, Plot } from "./plan";
import PlayerCard from "./PlayerCard";
import { onNow, showOf } from "./roster";
import type { Show, Squad, SquadArt } from "./squad";
import type { Viewer } from "./viewer";

type Art = { mount: typeof import("./squad").mountSquad; art: SquadArt };

/** The bodies and clothes of the squad, once there is a `ground`. */
export function useSquadArt(ground: TrainingGroundView | undefined, failed?: () => void) {
  const [art, setArt] = useState<Art>();
  const latest = useRef({ ground, failed });
  latest.current = { ground, failed };
  const club = ground?.club_id;
  useEffect(() => {
    if (club === undefined) return;
    const away = new AbortController();
    let loaded: SquadArt | undefined;
    import("./squad")
      .then(async ({ loadSquadArt, mountSquad }) => {
        loaded = await loadSquadArt(latest.current.ground!, away.signal);
        if (away.signal.aborted) loaded.dispose();
        else setArt({ mount: mountSquad, art: loaded });
      })
      .catch(() => {
        if (!away.signal.aborted) latest.current.failed?.();
      });
    return () => {
      away.abort();
      loaded?.dispose();
      setArt(undefined);
    };
  }, [club]);
  return art;
}

interface Staged {
  viewer?: Viewer;
  art?: Art;
  ground?: TrainingGroundView;
  session?: GroundSession;
  /** Undefined while it is not known yet, and null when the pitch is empty. */
  show?: Show | null;
  plot?: Plot;
  playing: boolean;
  chosen?: number;
  choose: (id: number | undefined) => void;
}
/** Puts the squad on the training pitch of a view. True once somebody, or nobody, trains there. */
export function useStaged({ viewer, art, ground, session, show, plot, playing, chosen, choose }: Staged) {
  const squad = useRef<Squad>(),
    before = useRef<string>();
  const [ready, setReady] = useState(false);
  // After a talk the same programme goes on from where it was.
  const programme = (show && session && session.start + show.programme) || undefined;
  useEffect(() => {
    if (!viewer || !art || !ground || show === undefined || !plot) return;
    const clock = before.current === programme ? squad.current?.time() : 0;
    before.current = programme;
    squad.current = undefined;
    if (show) viewer.people((stage) => (squad.current = art.mount(stage, plot, ground, show, art.art, clock)), choose);
    else viewer.people();
    setReady(true);
  }, [viewer, art, show, plot, ground, programme, choose]);
  useEffect(() => {
    squad.current?.play(playing);
    viewer?.wake();
  }, [viewer, art, show, plot, playing]);
  useEffect(() => {
    squad.current?.choose(chosen);
    if (chosen === undefined) viewer?.wake();
    else viewer?.look();
  }, [viewer, art, show, plot, chosen]);
  return ready;
}

/** The first team on the training ground of an estate, in the session that "Watch training" opens with.
 * It loads when the eye first comes near. Without a `viewer`, or for an estate that is not the one of today, nobody comes. */
export function useSquad(viewer: Viewer | undefined, plan: Plan, today: boolean, refresh?: unknown) {
  const found = today ? plan.lots.find((p) => p.row.kind === "training_ground" && p.row.level > 0) : undefined;
  // Each change of the club brings a new plan, mostly with the pitch at the same place.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const plot = useMemo(() => found, [found && [found.x, found.z, found.turn].join()]);
  const [near, setNear] = useState(false),
    [ground, setGround] = useState<TrainingGroundView>(),
    [game, setGame] = useState<{ of: GroundSession; practice?: Practice }>(),
    [chosen, choose] = useState<number>(),
    // They wait while a talk or a profile covers them.
    [covered, setCovered] = useState(false);
  useEffect(() => {
    if (!viewer || !plot || near) return;
    viewer.approach(plot, () => setNear(true));
    return () => viewer.approach();
  }, [viewer, plot, near]);
  useEffect(() => {
    if (!near) return;
    let live = true;
    facilitiesApi
      .trainingGround("senior")
      .then((g) => live && setGround(g))
      // The still figures stay.
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [near, refresh]);
  const session = useMemo(() => ground && onNow(ground), [ground]);
  useEffect(() => {
    if (session?.scene !== "match") return;
    let live = true;
    facilitiesApi
      .practice("senior", session.start)
      // Without a game they do their warm-up.
      .catch(() => undefined)
      .then((practice) => live && setGame({ of: session, practice }));
    return () => {
      live = false;
    };
  }, [session]);
  const practice = game?.of === session ? game?.practice : undefined,
    waiting = !ground || (session?.scene === "match" && game?.of !== session);
  const show = useMemo(
    () => (waiting ? undefined : session ? showOf(ground, session, practice) : null),
    [waiting, ground, session, practice],
  );
  const art = useSquadArt(ground);
  useStaged({ viewer, art, ground, session, show, plot, playing: !covered && !motionReduced(), chosen, choose });
  useEffect(() => {
    if (plot || !viewer) return;
    choose(undefined);
    viewer.people(null);
  }, [viewer, plot]);

  const one = ground && [...ground.players, ...(practice?.guests ?? [])].find((p) => p.player.id === chosen);
  return {
    choose,
    /** The one who was clicked. */
    card: one && plot && (
      <PlayerCard
        p={one}
        note={practice?.guests.includes(one) ? "Helps out in the practice match" : session?.tasks[ground.players.indexOf(one)]?.[1]}
        close={() => choose(undefined)}
        cover={() => setCovered(true)}
      />
    ),
    /** What is on at the training ground. */
    note:
      plot && ground && art
        ? (ground.closed ??
          session?.empty ??
          (session?.scene === "gym"
            ? "The squad is in the gym"
            : session && show
              ? `${clockOf(session.start)} · ${session.name} · click a player`
              : "No training today"))
        : undefined,
    /** The pointer is back on the view. */
    back: () => covered && setCovered(false),
  };
}
