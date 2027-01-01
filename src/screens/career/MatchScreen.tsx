import { clock, commentarySamples, minuteParts, presentMatch } from "./live/presentation";
import { buildCommentary } from "./live/commentary";
import { useCrowd } from "../../voice/useCrowd";
import { matchdayAt, matchOccasion } from "../../matchday";
import { useMatchView } from "./live/MatchView";
import { drawLooseBall, drawOfficials, drawPlayer2D, drawPitch, fitPitch, createOfficialsState, pxScale } from "./live/pitchDraw";
import { useEffect, useMemo, useRef, useState } from "react";
import ConditionsStrip from "../../components/ConditionsStrip";
import type { Id, LastMatchState, MatchEvent, MatchPlayer, PlayedMatch, SavedMatchInfo, TeamStats } from "../../types";
import { drawOffsideLine } from "./live/offside";
import { pdsApi } from "../../pds/api";
import { PeakLines } from "../../pds/PdsPanel";
import type { MatchReport } from "../../pds/types";
import ClipPlayer from "../../scouting/ClipPlayer";
import ChatDialog from "./ChatDialog";
import "./tactics/tactics-plus.css";
import "../../scouting/scouting.css";
import type { Clips } from "../../scouting/types";
import type { FilmMomentRef, MatchClips, MatchFilmView, SlotPlayerInfo, TalkKind, TalkView, TapeHighlight } from "../../types";
import {
  buildMediationReason,
  buildTelestratorFilmRef,
  buildTelestratorStarter,
  categoryBadge,
  credibilityMeter,
  highlightToFilmRef,
  highlightToReplayWindow,
  isAttackingRight,
  shortSurname,
  stripLeadingMinute,
  type TelestratorSelection,
} from "../../talk/filmHelpers";
import TapeThumbnail from "../../talk/TapeThumbnail";
import { kitsClash, resolveAwayKit } from "./live/kitColors";
import { api } from "../../api";
import { agendaApi } from "../../agenda/api";
import { useMoveGuard } from "../../agenda/MoveGuard";
import { MEDIATION_TOTAL_MINUTES, evaluateActivityRisk, evaluatePostActionAlert } from "../../agenda/matchdayGuard";
import { useGameNav } from "../../ui/GameNav";

const SPEEDS = [0.5, 1, 4, 8, 16, 32];

export function eventMinute(e: MatchEvent) {
  return e.stoppage > 0 ? `${e.minute}+${e.stoppage}'` : `${e.minute}'`;
}

/** Readable text colour on a kit colour. */
export function ink(hex: string) {
  const v = parseInt(hex.replace("#", ""), 16);
  const r = (v >> 16) & 255,
    g = (v >> 8) & 255,
    b = v & 255;
  return 0.299 * r + 0.587 * g + 0.114 * b > 150 ? "#111" : "#fff";
}

export function clash(a: string, b: string) {
  return kitsClash(a, b);
}


export function StatsTable({ stats, home, away }: { stats: [TeamStats, TeamStats]; home: string; away: string }) {
  const [a, b] = stats;
  const rows: [string, string, string][] = [
    ["Possession", `${Math.round(a.possession)}%`, `${Math.round(b.possession)}%`],
    ["Shots", String(a.shots), String(b.shots)],
    ["On target", String(a.on_target), String(b.on_target)],
    ["Expected goals", a.xg.toFixed(2), b.xg.toFixed(2)],
    ["Passes completed", `${a.passes_completed}/${a.passes}`, `${b.passes_completed}/${b.passes}`],
    ["Tackles", String(a.tackles), String(b.tackles)],
    ["Fouls", String(a.fouls), String(b.fouls)],
    ["Corners", String(a.corners), String(b.corners)],
    ["Yellow cards", String(a.yellow), String(b.yellow)],
    ["Red cards", String(a.red), String(b.red)],
  ];
  return (
    <table className="stats-table">
      <thead>
        <tr>
          <th className="num">{home}</th>
          <th className="center-text"></th>
          <th>{away}</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(([l, x, y]) => (
          <tr key={l}>
            <td className="num">{x}</td>
            <td className="center-text muted">{l}</td>
            <td>{y}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export default function MatchScreen({
  played,
  watch,
  userClub,
  onDone,
  saved,
}: {
  played: PlayedMatch;
  watch: boolean;
  userClub: Id;
  onDone: () => void;
  /** Watching a match from Matches > Saved matches. */
  saved?: SavedMatchInfo;
}) {
  const { home, away, outcome } = played;
  const fullReplay = outcome.replay;
  const [replayMode, setReplayMode] = useState<"clips" | "full">(() => (watch && fullReplay ? "full" : "clips"));
  const [expandedReplay, setExpandedReplay] = useState<boolean>(() => watch && !!fullReplay);
  const [activeTapeFocus, setActiveTapeFocus] = useState<{
    highlight: TapeHighlight;
    startFrame: number;
    endFrame: number;
  } | null>(null);
  const activeTapeRef = useRef(activeTapeFocus);
  activeTapeRef.current = activeTapeFocus;

  const replay = (watch || replayMode === "full") ? fullReplay : null;
  const total = fullReplay ? Math.floor(fullReplay.frames.length / fullReplay.frame_len) : 0;
  const [frame, setFrame] = useState(0);
  const [playing, setPlaying] = useState(() => watch && !!fullReplay);
  const [speed, setSpeed] = useState(8);
  const canvas = useRef<HTMLCanvasElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const frameRef = useRef(0);
  const [peaks, setPeaks] = useState<MatchReport | null>(null);
  // Keeping the match just played, in full.
  const [keep, setKeep] = useState<LastMatchState | null>(null);
  const [keepMsg, setKeepMsg] = useState<string | null>(null);
  useEffect(() => {
    if (saved) return;
    api
      .savedMatchState()
      .then(setKeep)
      .catch(() => setKeep(null));
  }, [saved, played.fixture.id]);
  const canKeep = !saved && keep?.can_save && keep.fixture_id === played.fixture.id;
  const saveMatch = () =>
    api
      .savedMatchSave()
      .then((i) => {
        setKeep((k) => (k ? { ...k, saved: i.id } : k));
        setKeepMsg(`Saved as "${i.title}". Watch it again any time in Matches > Saved matches.`);
      })
      .catch((e) => setKeepMsg(String(e)));
  // An offside being shown again, with its line.
  const offsides = useMemo(
    () => (outcome.notes ?? []).filter((n) => n.kind.type === "offside" && !!n.kind.line && !!n.kind.pass_frame),
    [outcome.notes],
  );
  const [offMark, setOffMark] = useState<{ player: Id; line: number; pass: number; until: number } | null>(null);
  const offRef = useRef(offMark);
  offRef.current = offMark;
  useEffect(() => {
    if (saved) return;
    pdsApi
      .report(played.fixture.id)
      .then(setPeaks)
      .catch(() => setPeaks(null));
  }, [played.fixture.id]);
  const [clips, setClips] = useState<MatchClips | null>(null);
  const [filmView, setFilmView] = useState<MatchFilmView | null>(null);
  const [filmChat, setFilmChat] = useState<{
    kind: TalkKind;
    initialView?: TalkView | null;
    filmMoment?: FilmMomentRef | null;
    draft?: string | null;
  } | null>(null);
  const nav = useGameNav();
  const moveGuard = useMoveGuard();
  const [filmBusy, setFilmBusy] = useState(false);

  useEffect(() => {
    if (saved) return;
    api
      .tacticsPlus<MatchClips | null>("clips")
      .then(setClips)
      .catch(() => setClips(null));
    api
      .matchFilmView(played.fixture.id)
      .then(setFilmView)
      .catch(() => setFilmView(null));
  }, [saved, played.fixture.id]);

  const people = useMemo(() => {
    const m = new Map<Id, MatchPlayer & { team: number }>();
    [home, away].forEach((s, t) => [...s.starters, ...s.bench].forEach((p) => m.set(p.id, { ...p, team: t })));
    return m;
  }, [home, away]);

  const slotPlayers = useMemo((): SlotPlayerInfo[] => {
    if (filmView?.slot_players && filmView.slot_players.length > 0) {
      return filmView.slot_players;
    }
    const ourHome = home.club_id === userClub;
    const out: SlotPlayerInfo[] = [];
    home.starters.slice(0, 11).forEach((p, idx) => {
      out.push({ slot: idx, id: p.id, name: p.name, number: p.number, us: ourHome });
    });
    away.starters.slice(0, 11).forEach((p, idx) => {
      out.push({ slot: 11 + idx, id: p.id, name: p.name, number: p.number, us: !ourHome });
    });
    return out;
  }, [filmView?.slot_players, home.starters, away.starters, home.club_id, userClub]);

  const runFilmMediation = async (actorId: Id, targetId: Id, reason: string, filmMoment: FilmMomentRef, draft: string) => {
    setFilmBusy(true);
    try {
      const view = await api.talkStartMediation(actorId, targetId, reason);
      setFilmChat({ kind: view.kind, initialView: view, filmMoment, draft });
      agendaApi
        .view()
        .then((av) => {
          const alert = evaluatePostActionAlert(av);
          if (alert) nav?.notify?.(alert);
        })
        .catch(() => {});
    } catch {
      setFilmChat({ kind: { kind: "player", player: actorId }, filmMoment, draft });
    } finally {
      setFilmBusy(false);
    }
  };

  const guardFilmMediation = async (actorId: Id, targetId: Id, reason: string, filmMoment: FilmMomentRef, draft: string) => {
    try {
      const av = await agendaApi.view();
      const risk = evaluateActivityRisk(
        av,
        "Holding a mediation session (15–45 min)",
        MEDIATION_TOTAL_MINUTES,
        "Start mediation anyway",
      );
      if (risk) {
        moveGuard.guard({
          question: risk.title,
          move: false,
          inPerson: av.in_person,
          matchRisk: risk,
          onGoToMatch: nav?.proceedSchedule,
          run: () => runFilmMediation(actorId, targetId, reason, filmMoment, draft),
        });
        return;
      }
    } catch {
      /* proceed if agenda inactive */
    }
    await runFilmMediation(actorId, targetId, reason, filmMoment, draft);
  };

  const openFilmChatForHighlight = async (h: TapeHighlight, mediate = false) => {
    if (filmBusy) return;
    if (mediate && h.target_id && h.target_name) {
      const reason = buildMediationReason(h.actor_name, h.target_name, h.minute, h.detail);
      await guardFilmMediation(h.actor_id, h.target_id, reason, highlightToFilmRef(h), h.starter_question);
      return;
    }
    setFilmChat({
      kind: { kind: "player", player: h.actor_id },
      filmMoment: highlightToFilmRef(h),
      draft: h.starter_question,
    });
  };

  const handleTelestratorDiscuss = async (sel: TelestratorSelection, mediate = false) => {
    if (filmBusy) return;
    const filmMoment = buildTelestratorFilmRef(sel);
    const draft = buildTelestratorStarter(sel);
    if (mediate && sel.targetId && sel.targetName) {
      const reason = buildMediationReason(sel.actorName, sel.targetName, sel.minute, sel.label);
      await guardFilmMediation(sel.actorId, sel.targetId, reason, filmMoment, draft);
      return;
    }
    setFilmChat({ kind: { kind: "player", player: sel.actorId }, filmMoment, draft });
  };
  const name = (id: Id) => people.get(id)?.name ?? "?";
  const short = (id: Id) => name(id).split(" ").slice(-1)[0];

  const isWatchPlayback = watch && !!fullReplay;
  const finished = !isWatchPlayback || frame >= total - 1;
  const shownEvents = outcome.events.filter((e) => !isWatchPlayback || e.frame <= frame);
  const score = [0, 0];
  for (const e of shownEvents) if (e.kind.type === "goal" && e.team < 2) score[e.team]++;
  const pens = finished ? outcome.penalties : null;

  const lines = useMemo(() => {
    if (!replay) return [];
    const names = (id: Id) => people.get(id)?.name ?? "?";
    return buildCommentary(outcome.events, outcome.notes ?? [],
      commentarySamples(replay, replay, replay.periods, outcome.events), replay.fps, {
        name: names, short: id => names(id).split(" ").slice(-1)[0],
        team: t => (t ? away : home).short_name, sideOf: id => people.get(id)?.team,
      }, replay.pitch_length, replay.pitch_width, {
        stadium: played.stadium, weather: played.weather, competition: played.fixture.round_name,
        formations: [home.formation, away.formation], attendance: played.fixture.result?.attendance,
      });
  }, [replay, outcome, home, away, people, played]);
  const line = useMemo(() => {
    for (let i = lines.length - 1; i >= 0; i--) {
      if (lines[i].frame <= frame) return frame - lines[i].frame < (replay?.fps ?? 10) * 5 ? lines[i] : null;
    }
    return null;
  }, [lines, frame, replay]);
  const ticker = line && <div className="match-caption">{line.minute} {line.text}</div>;
  const [muted, setMuted] = useState(() => localStorage.getItem("fsw.crowd.muted") === "1");
  const [volume] = useState(() => {
    const saved = Number(localStorage.getItem("fsw.crowd.vol") ?? 0.6);
    return Number.isFinite(saved) && saved >= 0 && saved <= 1 ? saved : 0.6;
  });
  const sound = <button className="secondary small" aria-pressed={!muted} onClick={() => setMuted(v => !v)}>
    {muted ? "Unmute" : "Mute"}
  </button>;
  const drawRef = useRef<() => void>(() => {});
  const officials = useRef(createOfficialsState(fullReplay?.pitch_length ?? 105, fullReplay?.pitch_width ?? 68));
  const { layer, selector, stadium } = useMatchView(played, replay, drawRef, expandedReplay);
  const occasion = useMemo(() => matchOccasion(played), [played]);
  const matchday = useMemo(() => replay ? matchdayAt(occasion, outcome.events, frame, replay.fps, replay.periods, total - 1, replay) : undefined,
    [occasion, outcome.events, frame, replay, total]);
  useCrowd({
    referee: officials.current,
    listener: stadium?.listener,
    track: replay ?? undefined, fps: replay?.fps, events: outcome.events, notes: outcome.notes, frame,
    minute: replay ? minuteParts(replay.periods, replay.fps, frame)[0] : 0,
    playing: !!replay && playing, quiet: !replay, ended: false, speed,
    lastFrame: replay ? total - 1 : undefined,
    pitchLength: replay?.pitch_length, pitchWidth: replay?.pitch_width, stride: replay?.frame_len, periods: replay?.periods,
    matchday,
    stadium: {
      weather: played.conditions?.weather ?? played.weather,
      surface: played.visuals?.surface, pitchCondition: played.conditions?.pitch,
      nations: played.visuals?.supporter_nations, clubs: [home.club_id, away.club_id],
      capacity: played.visuals?.capacity, coveredPct: played.visuals?.covered_pct, bowl: played.visuals?.bowl,
      attendance: played.fixture.result?.attendance, awayAttendance: played.fixture.result?.away_attendance,
      neutral: played.fixture.neutral,
    },
    volume, muted: muted || !replay,
  });

  // Animation loop.
  useEffect(() => {
    if (!replay || !playing) return;
    let last = performance.now();
    let pushedAt = last;
    let id = 0;
    const step = (now: number) => {
      const dt = (now - last) / 1000;
      last = now;
      const focus = activeTapeRef.current;
      const stopAt = focus ? Math.min(total - 1, focus.endFrame) : total - 1;
      const next = Math.min(stopAt, frameRef.current + dt * replay.fps * speed);
      frameRef.current = next;
      // The pitch is drawn every screen frame; the clock and event list
      // around it catch up about ten times a second.
      drawRef.current();
      if (now - pushedAt >= 100 || next >= stopAt) {
        pushedAt = now;
        setFrame(next);
      }
      if (next >= stopAt) {
        setPlaying(false);
        return;
      }
      id = requestAnimationFrame(step);
    };
    id = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(id);
      setFrame(frameRef.current);
    };
  }, [replay, playing, speed, total]);

  // Draw the current frame.
  useEffect(() => {
    drawRef.current = draw;
    draw();
    function draw() {
    const frame = frameRef.current;
    if (!replay || !canvas.current || !wrap.current) return;
    const c = canvas.current;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    const L = replay.pitch_length,
      W = replay.pitch_width;
    // Fit the pitch to the width, but keep the controls on screen.
    const maxH = Math.max(240, window.innerHeight - 250);
    const picture = presentMatch(replay, replay, replay.periods, outcome.events, outcome.notes ?? [], frame, officials.current);
    if (!picture) return;
    const { sample, actors } = picture;
    const {fx, fy, f0, at, lerp, slots, nets, bm, bym, bz} = sample;
    const focusHighlight = activeTapeRef.current?.highlight ?? null;
    const om = offRef.current;
    if (stadium) {
      const width = wrap.current.clientWidth;
      stadium.draw(ctx, sample, actors, outcome.events, {
        width, height: Math.min(maxH, Math.round(width * 0.59)), names: "auto",
        side: away.club_id === userClub ? 1 : 0,
        recorded: true,
        clip: activeTapeRef.current ? { from: activeTapeRef.current.startFrame, to: activeTapeRef.current.endFrame } : undefined,
        offside: om && frame <= om.until ? om : undefined, focus: focusHighlight,
      });
      return;
    }
    const { cssW, cssH } = fitPitch(wrap.current.clientWidth, maxH, L, W);
    const dpr = window.devicePixelRatio || 1;
    if (c.width !== Math.round(cssW * dpr) || c.height !== Math.round(cssH * dpr)) {
      c.width = Math.round(cssW * dpr);
      c.height = Math.round(cssH * dpr);
      c.style.width = `${cssW}px`;
      c.style.height = `${cssH}px`;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawPitch(ctx, cssW, cssH, L, W, nets);
    const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
    const resolvedAway = resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary);
    const awayPrimary = resolvedAway.primary;
    const awaySecondary = resolvedAway.secondary;
    const r = Math.max(5, Math.min(1.25 * sx, cssW / 68));
    ctx.font = `600 ${Math.round(r * 1.05)}px system-ui, sans-serif`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    drawOfficials(ctx, actors.officials, { L, W, ox, oy, sx, sy, r, offsideSide: actors.offsideSide, whistlePulse: actors.whistlePulse });
    let focusActorPt: { x: number; y: number } | null = null;
    let focusTargetPt: { x: number; y: number } | null = null;

    for (let i = 0; i < 22; i++) {
      const pos = sample.coords[i];
      if (!pos) continue;
      const x = ox + pos.xm * sx, y = oy + pos.ym * sy;
      const { team, gk } = pos;
      let fill = team === 0 ? home.kit_primary : awayPrimary;
      let edge = team === 0 ? home.kit_secondary : awaySecondary;
      if (gk) {
        fill = team === 0 ? "#e8c14a" : "#9b59b6";
        edge = "#222";
      }
      const pid = slots[i];
      const isFocusActor = focusHighlight !== null && pid === focusHighlight.actor_id;
      const isFocusTarget = focusHighlight !== null && focusHighlight.target_id != null && pid === focusHighlight.target_id;
      if (isFocusActor) focusActorPt = { x, y };
      if (isFocusTarget) focusTargetPt = { x, y };

      if (isFocusActor || isFocusTarget) {
        ctx.beginPath();
        ctx.arc(x, y, r * 1.75, 0, Math.PI * 2);
        ctx.strokeStyle = isFocusActor ? "#38d9a9" : "#facc15";
        ctx.lineWidth = 2.4;
        ctx.stroke();
      }
      drawPlayer2D(ctx, {
        x, y, r, angle: actors.diveAngles.get(i) ?? pos.angle, fill, edge, inkColor: ink(fill),
        number: people.get(pid)?.number ?? i + 1,
        isCarrier: i === sample.carrierIdx, fitness: pos.condition?.fitness ?? 1, energy: pos.condition?.reserve ?? 1,
        overdrafting: pos.condition?.overdrafting,
        diving: actors.dives.has(i), pose: actors.poses.get(i), tick: frame,
        jump: actors.jumps.get(i), challenge: actors.challenges.get(i),
      });
    }

    // Draw Coach's Tape passing-lane highlight when inspecting a tape clip.
    if (focusHighlight && focusActorPt && focusTargetPt) {
      const dx = focusTargetPt.x - focusActorPt.x;
      const dy = focusTargetPt.y - focusActorPt.y;
      const len = Math.hypot(dx, dy);
      if (len > 8) {
        const ux = dx / len;
        const uy = dy / len;
        const x1 = focusActorPt.x + ux * (r + 4);
        const y1 = focusActorPt.y + uy * (r + 4);
        const x2 = focusTargetPt.x - ux * (r + 5);
        const y2 = focusTargetPt.y - uy * (r + 5);
        ctx.save();
        ctx.strokeStyle = "#facc15";
        ctx.fillStyle = "#facc15";
        ctx.lineWidth = 2.6;
        ctx.setLineDash([6, 4]);
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
        ctx.setLineDash([]);
        const head = 8;
        const angle = Math.atan2(dy, dx);
        ctx.beginPath();
        ctx.moveTo(x2, y2);
        ctx.lineTo(x2 - head * Math.cos(angle - Math.PI / 6), y2 - head * Math.sin(angle - Math.PI / 6));
        ctx.lineTo(x2 - head * Math.cos(angle + Math.PI / 6), y2 - head * Math.sin(angle + Math.PI / 6));
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      }
    }

    // Showing an offside again: the line when the ball was played.
    if (om && frame >= om.pass - replay.fps * 0.5 && frame <= om.until) {
      const i = slots.indexOf(om.player);
      const kx = 3 + i * 2;
      const pf = Math.min(total - 1, om.pass);
      const man = i >= 0 && at(f0, kx) >= 0 ? { x: ox + fx(lerp(kx)) * sx, y: oy + fy(lerp(kx + 1)) * sy } : null;
      const then = i >= 0 && at(pf, kx) >= 0 ? ox + fx(at(pf, kx) / 10) * sx : null;
      drawOffsideLine(ctx, ox + fx(om.line) * sx, cssH, r, man, then, frame < om.pass + replay.fps * 0.6);
    }
    const { loose, helping } = sample;
    if (loose && helping) drawLooseBall(ctx, ox + loose.x * sx, oy + loose.z * sy, r * 0.55, helping.age);
    // Ball, with a shadow that grows with height.
    const bx = ox + bm * sx, by = oy + bym * sy;
    const inNet = nets.find((n) => (n.side === 0 ? bm < 2 : bm > L - 2));
    const pushed = inNet ? (inNet.side === 0 ? -1 : 1) * 1.1 * inNet.amp * sx : 0;
    ctx.beginPath();
    ctx.ellipse(bx + pushed + bz * 0.6, by + bz * 0.6, r * 0.55, r * 0.4, 0, 0, Math.PI * 2);
    ctx.fillStyle = "rgba(0,0,0,0.3)";
    ctx.fill();
    ctx.beginPath();
    ctx.arc(bx + pushed, by - bz * sy * 0.4, r * 0.55 * (1 + bz / 12), 0, Math.PI * 2);
    ctx.fillStyle = "#fff";
    ctx.fill();
    ctx.strokeStyle = "#111";
    ctx.lineWidth = 1;
    ctx.stroke();
    }
  }, [stadium, frame, replay, total, home, away, outcome.notes, outcome.events, people, offMark, activeTapeFocus, expandedReplay, replayMode]);

  const seek = (f: number) => {
    frameRef.current = f;
    setFrame(f);
  };
  const watchFullMatch = (startFrame = 0, playSpeed = 8) => {
    if (!fullReplay) return;
    setActiveTapeFocus(null);
    setReplayMode("full");
    seek(Math.max(0, Math.min(total - 1, startFrame)));
    setSpeed(playSpeed);
    setPlaying(true);
  };
  const watchTapeHighlight = (h: TapeHighlight) => {
    if (!fullReplay) return;
    const win = highlightToReplayWindow(fullReplay.periods, fullReplay.fps, total, h, 4, 5);
    setActiveTapeFocus({ highlight: h, startFrame: win.startFrame, endFrame: win.endFrame });
    setReplayMode("full");
    seek(win.startFrame);
    setSpeed(1);
    setPlaying(true);
  };
  const showOffside = (n: (typeof offsides)[number]) => {
    if (!fullReplay || n.kind.type !== "offside" || !n.kind.line || !n.kind.pass_frame) return;
    setActiveTapeFocus(null);
    setReplayMode("full");
    setOffMark({ player: n.kind.player, line: n.kind.line, pass: n.kind.pass_frame, until: n.frame + fullReplay.fps * 1.5 });
    seek(Math.max(0, n.kind.pass_frame - fullReplay.fps * 4));
    setSpeed(1);
    setPlaying(true);
  };

  const [ratingTeam, setRatingTeam] = useState<number>(() => (home.club_id === userClub ? 0 : 1));
  const [eventsFilter, setEventsFilter] = useState<"all" | "key">("all");
  const [leftTab, setLeftTab] = useState<"stats" | "tape">("stats");
  const resolvedAwayKit = useMemo(
    () => resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary),
    [home.kit_primary, away.kit_primary, away.kit_secondary],
  );
  const awayPrimary = resolvedAwayKit.primary;
  const awaySecondary = resolvedAwayKit.secondary;

  const ratingColor = (r: number) => {
    if (r >= 8.0) return "#2e9e5b";
    if (r >= 7.2) return "#5fae4e";
    if (r >= 6.6) return "#b6a33a";
    if (r >= 6.0) return "#d07d32";
    return "#c94a3f";
  };

  const allFeed = [...shownEvents].reverse().filter((e) => e.kind.type !== "shot" && e.kind.type !== "save" && e.kind.type !== "kickoff");
  const feed =
    eventsFilter === "key"
      ? allFeed.filter((e) => e.kind.type !== "substitution")
      : allFeed;

  const goalsByTeam = (t: number) =>
    shownEvents
      .filter((e) => e.kind.type === "goal" && e.team === t)
      .map((e) => {
        if (e.kind.type !== "goal") return "";
        const tag = e.kind.penalty ? " (pen)" : e.kind.own_goal ? " (og)" : "";
        return `${short(e.kind.scorer)} ${eventMinute(e)}${tag}`;
      })
      .filter(Boolean);

  const describe = (e: MatchEvent) => {
    const k = e.kind;
    const side = e.team === 0 ? home.short_name : e.team === 1 ? away.short_name : "";
    switch (k.type) {
      case "goal":
        return (
          <span className="ms-ev-text">
            <span className="ms-ev-badge goal">GOAL</span>
            <strong>{name(k.scorer)}</strong>
            <span className="muted"> ({side})</span>
            {k.penalty ? <span className="ms-ev-tag">pen</span> : null}
            {k.own_goal ? <span className="ms-ev-tag">OG</span> : null}
            {k.assist !== null && <span className="muted"> · ast {short(k.assist)}</span>}
          </span>
        );
      case "yellow":
        return (
          <span className="ms-ev-text">
            <span className="card-y" /> <strong>{name(k.player)}</strong> <span className="muted">({side})</span>
          </span>
        );
      case "red":
        return (
          <span className="ms-ev-text">
            <span className="card-r" /> <strong>{name(k.player)}</strong> sent off <span className="muted">({side})</span>
          </span>
        );
      case "injury":
        return (
          <span className="ms-ev-text">
            <span className="ms-ev-badge inj">INJ</span> {name(k.player)} <span className="muted">({side})</span>
          </span>
        );
      case "substitution":
        return (
          <span className="ms-ev-text muted">
            <span className="ms-ev-badge sub">SUB</span> <span className="ms-ev-sub-on">{short(k.on)}</span> on for {short(k.off)} ({side})
          </span>
        );
      case "half_time":
        return <span className="ms-ev-divider">Half time</span>;
      case "full_time":
        return <span className="ms-ev-divider">Full time</span>;
      case "extra_time":
        return <span className="ms-ev-divider">Extra time</span>;
      case "penalties":
        return <span className="ms-ev-divider">Penalties: {k.home}–{k.away}</span>;
      default:
        return null;
    }
  };

  const userIsHome = home.club_id === userClub;
  const userSide = userIsHome ? 0 : 1;
  const userInvolved = home.club_id === userClub || away.club_id === userClub;
  const diff = score[userSide] - score[1 - userSide];
  const resultTag = !finished || !userInvolved ? null : diff > 0 ? "WIN" : diff < 0 ? "DEFEAT" : "DRAW";
  const resultTone = diff > 0 ? "win" : diff < 0 ? "loss" : "draw";

  const playedAll = outcome.players.filter((p) => p.minutes > 0);
  const motm = [...playedAll].sort((a, b) => b.rating - a.rating)[0] ?? null;
  const ratings = playedAll
    .filter((p) => p.team === ratingTeam)
    .sort((a, b) => b.rating - a.rating);

  const [sa, sb] = outcome.stats;
  const passPct = (done: number, att: number) => (att > 0 ? `${Math.round((done / att) * 100)}%` : "0%");
  const statBars: { label: string; aText: string; bText: string; aVal: number; bVal: number }[] = [
    { label: "Possession", aText: `${Math.round(sa.possession)}%`, bText: `${Math.round(sb.possession)}%`, aVal: sa.possession, bVal: sb.possession },
    { label: "Expected goals (xG)", aText: sa.xg.toFixed(2), bText: sb.xg.toFixed(2), aVal: sa.xg, bVal: sb.xg },
    { label: "Shots", aText: String(sa.shots), bText: String(sb.shots), aVal: sa.shots, bVal: sb.shots },
    { label: "Shots on target", aText: String(sa.on_target), bText: String(sb.on_target), aVal: sa.on_target, bVal: sb.on_target },
    {
      label: "Passes completed",
      aText: `${sa.passes_completed}/${sa.passes} (${passPct(sa.passes_completed, sa.passes)})`,
      bText: `${sb.passes_completed}/${sb.passes} (${passPct(sb.passes_completed, sb.passes)})`,
      aVal: sa.passes_completed,
      bVal: sb.passes_completed,
    },
    { label: "Tackles", aText: String(sa.tackles), bText: String(sb.tackles), aVal: sa.tackles, bVal: sb.tackles },
    { label: "Fouls", aText: String(sa.fouls), bText: String(sb.fouls), aVal: sa.fouls, bVal: sb.fouls },
    { label: "Corners", aText: String(sa.corners), bText: String(sb.corners), aVal: sa.corners, bVal: sb.corners },
    { label: "Yellow cards", aText: String(sa.yellow), bText: String(sb.yellow), aVal: sa.yellow, bVal: sb.yellow },
    { label: "Red cards", aText: String(sa.red), bText: String(sb.red), aVal: sa.red, bVal: sb.red },
  ];

  const homeScorers = goalsByTeam(0);
  const awayScorers = goalsByTeam(1);
  const showTopFullViewer = Boolean(replay && expandedReplay);
  const isSingleSummary = finished && !showTopFullViewer;
  const userTeamColor = userIsHome ? home.kit_primary : awayPrimary;
  const hasStandouts = Boolean(peaks && peaks.lines.length > 0);
  const [showStandouts, setShowStandouts] = useState(false);
  const highlightMoments = shownEvents.filter(
    (e) => e.kind.type === "goal" || e.kind.type === "red" || e.kind.type === "penalties",
  );

  return (
    <div className={`match-screen ms-screen${isSingleSummary ? " ms-summary-single" : ""}`}>
      <header className="ms-hero">
        <div
          className="ms-hero-stripe"
          style={{ background: `linear-gradient(90deg, ${home.kit_primary} 0%, ${home.kit_primary} 49.5%, ${awayPrimary} 50.5%, ${awayPrimary} 100%)` }}
          aria-hidden
        />
        <div className="ms-hero-meta">
          <span className="ms-venue">
            <strong>{played.fixture.round_name}</strong> · {played.stadium}
            {!played.conditions && <> · {played.weather}</>}
          </span>
          {isSingleSummary && played.conditions && (
            <div className="ms-conditions-inline">
              <ConditionsStrip c={played.conditions} advice={false} />
            </div>
          )}
          <div className="ms-hero-actions">
            {keepMsg && <span className="muted small">{keepMsg}</span>}
            {canKeep && !keep?.saved && (
              <button className="secondary small" onClick={saveMatch} data-tip="Keep the whole match: 2D recording, events, offsides, stats and ratings">
                Save full match
              </button>
            )}
            {canKeep && keep?.saved && !keepMsg && <span className="muted small">Saved</span>}
            <button onClick={onDone} data-tip={finished ? "Back to the club" : "Leave the match"}>
              {saved ? "Close" : finished ? "Continue" : "Leave match"}
            </button>
          </div>
        </div>

        <div className="ms-scoreboard">
          <div className="ms-team home">
            <div className="ms-team-head">
              <strong>{home.name}</strong>
              <span className="kit" style={{ background: home.kit_primary, borderColor: home.kit_secondary }} />
            </div>
            {homeScorers.length > 0 && <div className="ms-scorers">{homeScorers.join(" · ")}</div>}
          </div>

          <div className="ms-score-center">
            <div className="ms-status-row">
              <span className="ms-status-pill">
                {isWatchPlayback && replay && !finished ? clock(replay.periods, replay.fps, frame) : outcome.extra_time ? "AET" : "FULL TIME"}
              </span>
              {resultTag && <span className={`ms-result-pill ${resultTone}`}>{resultTag}</span>}
            </div>
            <div className="ms-score-big">
              <span>{score[0]}</span>
              <span className="ms-score-dash">–</span>
              <span>{score[1]}</span>
            </div>
            {pens && (
              <div className="ms-pens">
                {pens[0]}–{pens[1]} on penalties
              </div>
            )}
            <div className="ms-xg-line">
              xG <span>{sa.xg.toFixed(2)}</span> – <span>{sb.xg.toFixed(2)}</span>
            </div>
          </div>

          <div className="ms-team away">
            <div className="ms-team-head">
              <span className="kit" style={{ background: awayPrimary, borderColor: awaySecondary }} />
              <strong>{away.name}</strong>
            </div>
            {awayScorers.length > 0 && <div className="ms-scorers">{awayScorers.join(" · ")}</div>}
          </div>
        </div>

        {!isSingleSummary && played.conditions && (
          <div className="ms-conditions">
            <ConditionsStrip c={played.conditions} advice={false} />
          </div>
        )}
      </header>

      {showTopFullViewer && replay && (
        <div className="match-body">
          <div className="viewer">
            {activeTapeFocus && (
              <div className="ms-clip-focus-bar">
                <span className="small ms-clip-focus-title">
                  <strong>{activeTapeFocus.highlight.minute}'</strong> ·{" "}
                  {stripLeadingMinute(activeTapeFocus.highlight.title, activeTapeFocus.highlight.minute)}
                </span>
                <div className="row tight">
                  <button
                    type="button"
                    className="secondary small"
                    onClick={() => {
                      seek(activeTapeFocus.startFrame);
                      setSpeed(1);
                      setPlaying(true);
                    }}
                  >
                    Replay clip
                  </button>
                  <button
                    type="button"
                    className="secondary small"
                    onClick={() => {
                      setActiveTapeFocus(null);
                      setPlaying(true);
                    }}
                  >
                    Watch full
                  </button>
                </div>
              </div>
            )}
            <div ref={wrap} className="canvas-wrap">
              {layer}
              <canvas ref={canvas} aria-label="Match view" />
              {ticker}
            </div>
            <div className="controls">
              <button
                onClick={() => {
                  if (!playing && frame >= total - 1) seek(0);
                  setPlaying((p) => !p);
                }}
              >
                {playing ? "Pause" : "Play"}
              </button>
              {selector} {sound}
              <div className="speeds">
                {SPEEDS.map((s) => (
                  <button key={s} className={`secondary small ${speed === s ? "active" : ""}`} onClick={() => setSpeed(s)}>
                    {s}×
                  </button>
                ))}
              </div>
              <input
                type="range"
                aria-label="Match position"
                min={0}
                max={total - 1}
                value={Math.floor(frame)}
                onChange={(e) => {
                  setActiveTapeFocus(null);
                  seek(Number(e.target.value));
                }}
              />
              {!watch && (
                <button type="button" className="secondary small" onClick={() => setExpandedReplay(false)}>
                  Compact ⤡
                </button>
              )}
              {watch && (
                <button className="secondary" onClick={() => seek(total - 1)} disabled={finished}>
                  Skip to end
                </button>
              )}
            </div>
          </div>
          <aside className="feed card ms-card">
            <h3>Match events</h3>
            <ul className="ms-timeline">
              {feed.map((e, i) => (
                <li key={i} className={e.kind.type === "goal" ? "goal" : ""}>
                  <span className="muted minute">{e.kind.type === "penalties" ? "" : eventMinute(e)}</span>
                  <span>{describe(e)}</span>
                </li>
              ))}
            </ul>
            {offsides.length > 0 && (
              <>
                <h3 data-tip="Watch each offside again with the line drawn where it was when the ball was played">Offsides</h3>
                <ul>
                  {offsides
                    .filter((n) => n.frame <= frame || finished)
                    .map((n, i) => (
                      <li key={`o${i}`}>
                        <span className="muted minute">{n.minute}'</span>
                        <span>
                          {n.kind.type === "offside" && name(n.kind.player)}
                          {n.kind.type === "offside" && n.kind.chance && <span className="muted"> (through on goal)</span>}{" "}
                          <button className="link small" data-tip="Watch it again with the offside line" onClick={() => showOffside(n)}>
                            ▶
                          </button>
                        </span>
                      </li>
                    ))}
                </ul>
              </>
            )}
          </aside>
        </div>
      )}

      {finished && (
        <div className={isSingleSummary ? "ms-grid ms-bento-3" : "ms-grid"}>
          {/* COLUMN 1: MATCH STATISTICS / COACH'S TAPE (TABBED SO NEITHER CRUSHES THE OTHER) */}
          <div className="ms-col ms-bento-col">
            {(() => {
              const hasCoachTape = Boolean(userInvolved && !saved && filmView);
              const showTape = hasCoachTape && leftTab === "tape";
              const tapeCount = filmView?.highlights.length ?? 0;
              return (
                <section className="ms-card ms-stats-card ms-left-panel">
                  <div className="ms-card-head ms-left-head">
                    {hasCoachTape ? (
                      <div className="chip-group" role="tablist" aria-label="Match overview view">
                        <button
                          type="button"
                          role="tab"
                          aria-selected={!showTape}
                          className={`chip small ${!showTape ? "active" : ""}`}
                          onClick={() => setLeftTab("stats")}
                        >
                          Match stats
                        </button>
                        <button
                          type="button"
                          role="tab"
                          aria-selected={showTape}
                          className={`chip small ${showTape ? "active" : ""}`}
                          onClick={() => setLeftTab("tape")}
                          data-tip="Auto-flagged coaching moments grounded in match decisions and 0.5 Hz tracking data"
                        >
                          Coach's Tape{tapeCount > 0 ? ` (${tapeCount})` : ""}
                        </button>
                      </div>
                    ) : (
                      <h3>Match statistics</h3>
                    )}
                    {!showTape ? (
                      <div className="ms-stat-legend">
                        <span>
                          <i style={{ background: home.kit_primary }} /> {home.short_name}
                        </span>
                        <span>
                          <i style={{ background: awayPrimary }} /> {away.short_name}
                        </span>
                      </div>
                    ) : (
                      filmView &&
                      (() => {
                        const cred = credibilityMeter(filmView.manager_credibility, filmView.credibility_label);
                        return (
                          <span
                            className={`ms-cred-pill tone-${cred.tone}`}
                            title={`Your film-room credibility score is ${cred.score}. Accurate video calls build trust with players; inaccurate complaints cost credibility.`}
                          >
                            <span className="ms-cred-bars" aria-hidden="true">
                              {[0, 1, 2, 3, 4].map((step) => (
                                <i
                                  key={step}
                                  className={`ms-cred-bar${step <= cred.tier ? " is-on" : ""}${step === cred.tier ? " is-cur" : ""}`}
                                />
                              ))}
                            </span>
                            <span>{cred.label}</span>
                          </span>
                        );
                      })()
                    )}
                  </div>

                  {!showTape ? (
                    <div className="ms-left-body">
                      <div className="ms-stats">
                        {statBars.map((row) => {
                          const sum = row.aVal + row.bVal;
                          const aPct = sum > 0 ? (row.aVal / sum) * 100 : 50;
                          const bPct = sum > 0 ? (row.bVal / sum) * 100 : 50;
                          return (
                            <div key={row.label} className="ms-stat-row">
                              <div className="ms-stat-nums">
                                <span className={row.aVal > row.bVal ? "strong" : ""}>{row.aText}</span>
                                <span className="muted ms-stat-lbl">{row.label}</span>
                                <span className={`r ${row.bVal > row.aVal ? "strong" : ""}`}>{row.bText}</span>
                              </div>
                              <div className="ms-stat-track">
                                <span className="ms-bar-home" style={{ width: `${aPct}%`, background: home.kit_primary }} />
                                <span className="ms-bar-away" style={{ width: `${bPct}%`, background: awayPrimary }} />
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    </div>
                  ) : (
                    filmView && (
                      <div className="ms-left-body ms-film-body">
                        {filmView.highlights.length > 0 ? (
                          <ul className="ms-film-list">
                            {filmView.highlights.map((h, idx) => {
                              const badge = categoryBadge(h.category);
                              const isFocused = activeTapeFocus?.highlight === h;
                              return (
                                <li key={idx} className={`ms-film-item sev-${h.severity}${isFocused ? " is-focused" : ""}`}>
                                  <div className="ms-tape-row">
                                    <TapeThumbnail
                                      highlight={h}
                                      teamColor={userTeamColor}
                                      attacksRight={isAttackingRight(home.club_id === userClub, fullReplay?.periods, h)}
                                      active={isFocused}
                                      canWatch={Boolean(fullReplay)}
                                      onWatch={() => watchTapeHighlight(h)}
                                    />
                                    <div className="ms-tape-body">
                                      <div className="ms-film-top">
                                        <span className={`tag ${badge.tone}`}>
                                          {h.minute}' · {badge.label}
                                        </span>
                                      </div>
                                      <strong className="small ms-tape-title">
                                        {stripLeadingMinute(h.title, h.minute)}
                                      </strong>
                                      <p className="muted small ms-tape-detail">{h.detail}</p>
                                    </div>
                                  </div>
                                  <div className="ms-film-actions">
                                    {fullReplay && (
                                      <button
                                        type="button"
                                        className={`secondary small${isFocused ? " active" : ""}`}
                                        onClick={() => watchTapeHighlight(h)}
                                        title="Jump to this moment on the 2D pitch with passing lane highlighted"
                                      >
                                        ▶ Watch
                                      </button>
                                    )}
                                    <button
                                      type="button"
                                      className="secondary small ms-film-discuss-btn"
                                      disabled={filmBusy}
                                      onClick={() => openFilmChatForHighlight(h, false)}
                                      title={`Pull ${shortSurname(h.actor_name)} into the film room to review this moment`}
                                    >
                                      Film room · {shortSurname(h.actor_name)}
                                    </button>
                                    {h.can_mediate && h.target_id && h.target_name && (
                                      <button
                                        type="button"
                                        className="secondary small"
                                        disabled={filmBusy}
                                        onClick={() => openFilmChatForHighlight(h, true)}
                                        title={`Bring ${shortSurname(h.actor_name)} and ${shortSurname(h.target_name)} in together`}
                                      >
                                        3-Way
                                      </button>
                                    )}
                                  </div>
                                </li>
                              );
                            })}
                          </ul>
                        ) : (
                          <p className="muted small">
                            No glaring missed options flagged. Pause any clip with Telestrator or click Tape beside a player in Ratings to review any minute.
                          </p>
                        )}
                        {filmView.active_imprints.length > 0 && (
                          <div className="ms-film-imprints">
                            <span className="small muted">Active coaching imprints:</span>
                            <div className="row wrap tight">
                              {filmView.active_imprints.slice(0, 4).map((pi) =>
                                pi.imprints.map((imp, j) => (
                                  <span key={`${pi.player_id}-${j}`} className="tag">
                                    {shortSurname(pi.player_name)}: {imp.label} ({imp.matches_left}g)
                                  </span>
                                )),
                              )}
                            </div>
                          </div>
                        )}
                      </div>
                    )
                  )}
                </section>
              );
            })()}
          </div>

          {/* COLUMN 2: ALWAYS-VISIBLE KEY MOMENT REPLAYS / FULL MATCH + MATCH TIMELINE */}
          {!showTopFullViewer && (
            <div className="ms-col ms-bento-col">
              <section className="ms-card ms-clips-card">
                <div className="ms-card-head">
                  <h3 data-tip="Switch between analyst key clips and the complete 90-minute 2D match recording">
                    {replayMode === "full" && fullReplay ? "Full match replay" : "Key moment replays"}
                  </h3>
                  <div className="row tight">
                    {fullReplay ? (
                      <div className="chip-group" role="tablist" aria-label="Replay view mode">
                        <button
                          type="button"
                          role="tab"
                          aria-selected={replayMode === "clips"}
                          className={`chip small ${replayMode === "clips" ? "active" : ""}`}
                          onClick={() => {
                            setPlaying(false);
                            setActiveTapeFocus(null);
                            setReplayMode("clips");
                          }}
                        >
                          Key moments{clips && clips.clips.length > 0 ? ` (${clips.clips.length})` : ""}
                        </button>
                        <button
                          type="button"
                          role="tab"
                          aria-selected={replayMode === "full"}
                          className={`chip small ${replayMode === "full" ? "active" : ""}`}
                          onClick={() => {
                            if (replayMode !== "full") {
                              watchFullMatch(frame >= total - 1 ? 0 : frame, speed);
                            }
                          }}
                        >
                          Full match
                        </button>
                      </div>
                    ) : (
                      clips && clips.clips.length > 0 && (
                        <span className="muted small">{clips.clips.length} clips</span>
                      )
                    )}
                    {replayMode === "full" && fullReplay && (
                      <button
                        type="button"
                        className="secondary small"
                        onClick={() => setExpandedReplay(true)}
                        title="Expand full-match 2D viewer"
                      >
                        ⤢
                      </button>
                    )}
                  </div>
                </div>

                {replayMode === "full" && fullReplay ? (
                  <div className="ms-replay-inline">
                    {activeTapeFocus && (
                      <div className="ms-clip-focus-bar">
                        <span className="small ms-clip-focus-title">
                          <strong>{activeTapeFocus.highlight.minute}'</strong> ·{" "}
                          {stripLeadingMinute(activeTapeFocus.highlight.title, activeTapeFocus.highlight.minute)}
                        </span>
                        <div className="row tight">
                          <button
                            type="button"
                            className="secondary small"
                            onClick={() => {
                              seek(activeTapeFocus.startFrame);
                              setSpeed(1);
                              setPlaying(true);
                            }}
                          >
                            Replay clip
                          </button>
                          <button
                            type="button"
                            className="secondary small"
                            onClick={() => {
                              setActiveTapeFocus(null);
                              setPlaying(true);
                            }}
                          >
                            Watch full
                          </button>
                        </div>
                      </div>
                    )}
                    <div ref={wrap} className="canvas-wrap ms-inline-canvas-wrap">
                      {layer}
                      <canvas ref={canvas} aria-label="Full match replay" />
                      {ticker}
                    </div>
                    <div className="controls ms-inline-controls">
                      <button
                        type="button"
                        className="small"
                        onClick={() => {
                          if (!playing && frame >= total - 1) seek(0);
                          setPlaying((p) => !p);
                        }}
                      >
                        {playing ? "Pause" : "Play"}
                      </button>
                      <span className="ms-inline-clock small">{clock(fullReplay.periods, fullReplay.fps, frame)}</span>
                      {selector} {sound}
                      <div className="speeds">
                        {[1, 4, 8, 16].map((s) => (
                          <button
                            key={s}
                            type="button"
                            className={`secondary small ${speed === s ? "active" : ""}`}
                            onClick={() => setSpeed(s)}
                          >
                            {s}×
                          </button>
                        ))}
                      </div>
                      <input
                        type="range"
                        aria-label="Full match position"
                        min={0}
                        max={Math.max(0, total - 1)}
                        value={Math.floor(frame)}
                        onChange={(e) => {
                          setActiveTapeFocus(null);
                          seek(Number(e.target.value));
                        }}
                      />
                    </div>
                  </div>
                ) : clips && clips.clips.length > 0 ? (
                  <ClipPlayer
                    compact
                    width={440}
                    data={asClips(clips, home.name, away.name, `${score[0]}-${score[1]}`, awayPrimary)}
                    slotPlayers={userInvolved && !saved ? slotPlayers : undefined}
                    fixtureId={played.fixture.id}
                    onDiscussMoment={userInvolved && !saved ? handleTelestratorDiscuss : undefined}
                  />
                ) : (
                  <div className="ms-clips-fallback">
                    {highlightMoments.length > 0 ? (
                      <ul className="ms-timeline ms-highlights-mini">
                        {highlightMoments.map((e, i) => (
                          <li key={i} className={e.kind.type === "goal" ? "goal" : ""}>
                            <span className="ms-ev-min">{e.kind.type === "penalties" ? "" : eventMinute(e)}</span>
                            {describe(e)}
                          </li>
                        ))}
                      </ul>
                    ) : (
                      <p className="muted small">No 2D highlight clips recorded for this fixture.</p>
                    )}
                  </div>
                )}
              </section>

              <section className="ms-card ms-timeline-card">
                <div className="ms-card-head">
                  <h3>Match timeline</h3>
                  <div className="chip-group">
                    <button
                      type="button"
                      className={`chip small ${eventsFilter === "all" ? "active" : ""}`}
                      onClick={() => setEventsFilter("all")}
                    >
                      All ({allFeed.length})
                    </button>
                    <button
                      type="button"
                      className={`chip small ${eventsFilter === "key" ? "active" : ""}`}
                      onClick={() => setEventsFilter("key")}
                    >
                      Key events
                    </button>
                  </div>
                </div>
                <ul className="ms-timeline">
                  {feed.length === 0 && <li className="muted small">No events recorded.</li>}
                  {feed.map((e, i) => {
                    const canSeekEvent = Boolean(fullReplay && e.frame > 0 && e.kind.type !== "half_time" && e.kind.type !== "full_time");
                    return (
                      <li
                        key={i}
                        className={[
                          e.kind.type === "goal"
                            ? "goal"
                            : e.kind.type === "half_time" || e.kind.type === "full_time"
                              ? "marker"
                              : "",
                          canSeekEvent ? "ms-ev-clickable" : "",
                        ].filter(Boolean).join(" ")}
                      >
                        <span className="ms-ev-min">{e.kind.type === "penalties" ? "" : eventMinute(e)}</span>
                        {describe(e)}
                        {canSeekEvent && fullReplay && (
                          <button
                            type="button"
                            className="link small ms-ev-jump-btn"
                            title={`Jump to ${eventMinute(e)} in full match replay`}
                            onClick={() => watchFullMatch(Math.max(0, e.frame - fullReplay.fps * 3), 1)}
                          >
                            ▶
                          </button>
                        )}
                      </li>
                    );
                  })}
                </ul>
              </section>
            </div>
          )}

          {/* COLUMN 3: PLAYER OF THE MATCH + PLAYER RATINGS / STANDOUTS */}
          <div className="ms-col ms-bento-col">
            {motm && (
              <section className="ms-motm">
                <div className="ms-motm-info">
                  <span className="ms-motm-kicker">★ Player of the match</span>
                  <strong>{name(motm.id)}</strong>
                  <span className="muted small">
                    {motm.team === 0 ? home.name : away.name}
                    {motm.goals > 0 ? ` · ${motm.goals} goal${motm.goals > 1 ? "s" : ""}` : ""}
                    {motm.assists > 0 ? ` · ${motm.assists} assist${motm.assists > 1 ? "s" : ""}` : ""}
                  </span>
                </div>
                <span className="ms-rating-pill big" style={{ background: ratingColor(motm.rating) }}>
                  {motm.rating.toFixed(1)}
                </span>
              </section>
            )}

            <section className="ms-card ms-ratings-card">
              <div className="ms-card-head">
                <h3>{showStandouts && hasStandouts ? "Standouts & why" : "Player ratings"}</h3>
                <div className="chip-group">
                  <button
                    type="button"
                    className={`chip small ${!showStandouts && ratingTeam === 0 ? "active" : ""}`}
                    onClick={() => {
                      setShowStandouts(false);
                      setRatingTeam(0);
                    }}
                  >
                    {home.short_name}
                  </button>
                  <button
                    type="button"
                    className={`chip small ${!showStandouts && ratingTeam === 1 ? "active" : ""}`}
                    onClick={() => {
                      setShowStandouts(false);
                      setRatingTeam(1);
                    }}
                  >
                    {away.short_name}
                  </button>
                  {hasStandouts && (
                    <button
                      type="button"
                      className={`chip small ${showStandouts ? "active" : ""}`}
                      onClick={() => setShowStandouts(true)}
                      data-tip="Standout performances and the Performance Dynamics states behind them"
                    >
                      Standouts
                    </button>
                  )}
                </div>
              </div>
              <div className="ms-ratings-scroll">
                {showStandouts && peaks ? (
                  <div className="ms-standouts">
                    <PeakLines report={peaks} ours={home.club_id === userClub ? 0 : 1} />
                  </div>
                ) : (
                  <table className="ms-ratings-table">
                    <thead>
                      <tr>
                        <th>Player</th>
                        <th className="num">Mins</th>
                        <th>Events</th>
                        <th className="num">Rating</th>
                      </tr>
                    </thead>
                    <tbody>
                      {ratings.map((p) => {
                        const info = people.get(p.id);
                        const isMotm = motm?.id === p.id;
                        const isOurs = userInvolved && !saved && (p.team === 0 ? home.club_id === userClub : away.club_id === userClub);
                        return (
                          <tr key={p.id} className={isMotm ? "is-motm" : ""}>
                            <td>
                              <span className="ms-player-cell">
                                {info && <span className="ms-shirt-num">{info.number}</span>}
                                <span className="ms-player-name">{name(p.id)}</span>
                                {isMotm && <span className="ms-motm-star" title="Player of the match">★</span>}
                                {isOurs && (
                                  <button
                                    type="button"
                                    className="link small ms-rate-tape-btn"
                                    onClick={() =>
                                      setFilmChat({
                                        kind: { kind: "player", player: p.id },
                                        filmMoment: {
                                          fixture_id: played.fixture.id,
                                          minute: 45,
                                          actor_id: p.id,
                                          label: `${home.short_name} vs ${away.short_name} review`,
                                          summary: `Post-match film review (${p.rating.toFixed(1)} rating)`,
                                        },
                                        draft: `Let's look back at the ${home.club_id === userClub ? away.name : home.name} game — `,
                                      })
                                    }
                                    title={`Pull ${name(p.id)} into the film room`}
                                  >
                                    Tape
                                  </button>
                                )}
                              </span>
                            </td>
                            <td className="num muted">{p.minutes}'</td>
                            <td className="small ms-player-ev">
                              {p.goals > 0 && <span>{"⚽".repeat(p.goals)}</span>}
                              {p.assists > 0 && <span className="ms-ast-pill">{p.assists} ast</span>}
                              {p.yellow > 0 && <span className="card-y" />}
                              {p.red && <span className="card-r" />}
                              {p.injury_days !== null && <span className="negative">+{p.injury_days}d inj</span>}
                            </td>
                            <td className="num">
                              <span className="ms-rating-pill" style={{ background: ratingColor(p.rating) }}>
                                {p.rating.toFixed(1)}
                              </span>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                )}
              </div>
            </section>
          </div>
        </div>
      )}

      {finished && showTopFullViewer && clips && clips.clips.length > 0 && (
        <section className="ms-card match-clips">
          <div className="ms-card-head">
            <h3 data-tip="The analysts cut the key moments of the match: goals, big chances and the moves that made them">Key moments</h3>
          </div>
          <ClipPlayer
            data={asClips(clips, home.name, away.name, `${score[0]}-${score[1]}`, awayPrimary)}
            caption="Your analysts cut these from the match. Pause or toggle Telestrator to click two players and discuss a passing lane."
            slotPlayers={userInvolved && !saved ? slotPlayers : undefined}
            fixtureId={played.fixture.id}
            onDiscussMoment={userInvolved && !saved ? handleTelestratorDiscuss : undefined}
          />
        </section>
      )}

      {!isSingleSummary && (
        <div className="row end done-row">
          {keepMsg && <span className="muted small">{keepMsg}</span>}
          {canKeep && !keep?.saved && (
            <button className="secondary" onClick={saveMatch} data-tip="Keep the whole match: the 2D recording, events, offsides, stats and ratings, to watch again from Matches > Saved matches">
              Save full match
            </button>
          )}
          {canKeep && keep?.saved && !keepMsg && <span className="muted small">Saved in Matches &gt; Saved matches</span>}
          <button onClick={onDone}>{saved ? "Close" : finished ? "Continue" : "Leave match"}</button>
        </div>
      )}

      {moveGuard.dialog}
      {filmChat && (
        <ChatDialog
          kind={filmChat.kind}
          initialView={filmChat.initialView}
          initialFilmMoment={filmChat.filmMoment}
          initialDraft={filmChat.draft}
          onClose={() => {
            setFilmChat(null);
            if (!saved) {
              api.matchFilmView(played.fixture.id).then(setFilmView).catch(() => {});
            }
          }}
        />
      )}
    </div>
  );
}

/** The post-match clips in the shape the clip player draws. */
function asClips(c: MatchClips, home: string, away: string, score: string, awayColourOverride?: string): Clips {
  return {
    player: 0,
    name: "",
    slot: -1,
    fps: c.fps,
    frame_len: c.frame_len,
    pitch_length: c.pitch_length,
    pitch_width: c.pitch_width,
    home,
    away,
    home_colour: c.home_colour,
    away_colour: awayColourOverride ?? c.away_colour,
    score: `${home} ${score} ${away}`,
    clips: c.clips.map((x) => ({ label: x.label, minute: x.minute, frames: x.frames, key_frame: x.key_frame })),
    summary: "",
  };
}
