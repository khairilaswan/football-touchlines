// Plays short 2D clips of a scouted player or post-match key moments, with an
// optional interactive 2D Telestrator for drawing passing lanes and launching
// grounded film-room conversations.
import { useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import { drawPitch, fitPitch, pxScale } from "../screens/career/live/pitchDraw";
import { resolveAwayKit } from "../screens/career/live/kitColors";
import type { SlotPlayerInfo } from "../types";
import { hitTestSlot, shortSurname, type TelestratorDot, type TelestratorSelection } from "../talk/filmHelpers";
import type { Clips } from "./types";

function drawArrow(ctx: CanvasRenderingContext2D, x1: number, y1: number, x2: number, y2: number, color: string) {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const len = Math.hypot(dx, dy);
  if (len < 6) return;
  const ux = dx / len;
  const uy = dy / len;
  const startX = x1 + ux * 9;
  const startY = y1 + uy * 9;
  const endX = x2 - ux * 10;
  const endY = y2 - uy * 10;

  ctx.save();
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = 2.6;
  ctx.setLineDash([6, 4]);
  ctx.beginPath();
  ctx.moveTo(startX, startY);
  ctx.lineTo(endX, endY);
  ctx.stroke();

  ctx.setLineDash([]);
  const head = 9;
  const angle = Math.atan2(dy, dx);
  ctx.beginPath();
  ctx.moveTo(endX, endY);
  ctx.lineTo(endX - head * Math.cos(angle - Math.PI / 6), endY - head * Math.sin(angle - Math.PI / 6));
  ctx.lineTo(endX - head * Math.cos(angle + Math.PI / 6), endY - head * Math.sin(angle + Math.PI / 6));
  ctx.closePath();
  ctx.fill();
  ctx.restore();
}

export default function ClipPlayer({
  data,
  width = 620,
  caption,
  empty,
  compact = false,
  slotPlayers,
  fixtureId,
  onDiscussMoment,
}: {
  data: Clips;
  width?: number;
  caption?: string;
  empty?: string;
  compact?: boolean;
  slotPlayers?: SlotPlayerInfo[];
  fixtureId?: number;
  onDiscussMoment?: (selection: TelestratorSelection, mediate?: boolean) => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [clip, setClip] = useState(0);
  const [frame, setFrame] = useState(0);
  const [playing, setPlaying] = useState(true);
  const [telestrator, setTelestrator] = useState(false);
  const [actorSlot, setActorSlot] = useState<number | null>(null);
  const [targetSlot, setTargetSlot] = useState<number | null>(null);

  const canTelestrate = !!(slotPlayers && slotPlayers.length > 0 && onDiscussMoment);
  const slotMap = useMemo(() => {
    const map = new Map<number, SlotPlayerInfo>();
    if (slotPlayers) {
      for (const sp of slotPlayers) map.set(sp.slot, sp);
    }
    return map;
  }, [slotPlayers]);

  const c = data.clips[clip];
  const fl = data.frame_len;
  const total = c ? Math.floor(c.frames.length / fl) : 0;
  const L = data.pitch_length,
    W = data.pitch_width;
  const { cssW, cssH } = fitPitch(width, width * (compact ? 0.56 : 0.66), L, W);

  useEffect(() => {
    setFrame(0);
    setPlaying(true);
    setActorSlot(null);
    setTargetSlot(null);
  }, [clip]);

  useEffect(() => {
    if (!playing || total === 0) return;
    const t = window.setInterval(() => {
      setFrame((f) => {
        if (f + 1 >= total) {
          setPlaying(false);
          return f;
        }
        return f + 1;
      });
    }, 1000 / data.fps);
    return () => window.clearInterval(t);
  }, [playing, total, data.fps]);

  const currentDots = useMemo((): TelestratorDot[] => {
    if (!c || total === 0 || !canTelestrate) return [];
    const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
    const base = Math.min(frame, total - 1) * fl;
    const f = c.frames;
    const out: TelestratorDot[] = [];
    for (let k = 0; k < 22; k++) {
      const info = slotMap.get(k);
      if (!info) continue;
      const x = f[base + 3 + 2 * k];
      const y = f[base + 4 + 2 * k];
      if (x < 0 && y < 0) continue;
      out.push({ slot: k, x: ox + (x / 10) * sx, y: oy + (y / 10) * sy, info });
    }
    return out;
  }, [c, total, canTelestrate, cssW, cssH, L, W, frame, fl, slotMap]);

  useEffect(() => {
    const el = canvas.current;
    if (!el || !c) return;
    const dpr = window.devicePixelRatio || 1;
    el.width = cssW * dpr;
    el.height = cssH * dpr;
    const ctx = el.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawPitch(ctx, cssW, cssH, L, W);
    const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
    const base = Math.min(frame, total - 1) * fl;
    const f = c.frames;
    const r = Math.max(4, cssW / 110);

    let actorPos: { x: number; y: number } | null = null;
    let targetPos: { x: number; y: number } | null = null;

    const awayDotColour = resolveAwayKit(data.home_colour, data.away_colour, "#ffffff").primary;

    for (let k = 0; k < 22; k++) {
      const x = f[base + 3 + 2 * k],
        y = f[base + 4 + 2 * k];
      if (x < 0 && y < 0) continue;
      const px = ox + (x / 10) * sx,
        py = oy + (y / 10) * sy;
      const me = k === data.slot;
      const isActor = k === actorSlot;
      const isTarget = k === targetSlot;
      if (isActor) actorPos = { x: px, y: py };
      if (isTarget) targetPos = { x: px, y: py };

      ctx.beginPath();
      ctx.arc(px, py, me || isActor || isTarget ? r * 1.38 : r, 0, Math.PI * 2);
      ctx.fillStyle = k < 11 ? data.home_colour : awayDotColour;
      ctx.globalAlpha = me || isActor || isTarget ? 1 : 0.82;
      ctx.fill();
      ctx.globalAlpha = 1;
      ctx.lineWidth = isActor || isTarget ? 3 : me ? 3 : 1;
      ctx.strokeStyle = isActor ? "#38d9a9" : isTarget ? "#ffd54a" : me ? "#ffd54a" : "rgba(0,0,0,0.55)";
      ctx.stroke();

      if (isActor || isTarget) {
        const info = slotMap.get(k);
        if (info) {
          const tag = shortSurname(info.name);
          ctx.font = "600 10px system-ui, sans-serif";
          const tw = ctx.measureText(tag).width + 8;
          ctx.fillStyle = "rgba(10, 14, 22, 0.85)";
          ctx.fillRect(px - tw / 2, py - r * 1.4 - 16, tw, 14);
          ctx.fillStyle = isActor ? "#38d9a9" : "#ffd54a";
          ctx.textAlign = "center";
          ctx.textBaseline = "middle";
          ctx.fillText(tag, px, py - r * 1.4 - 9);
        }
      }
    }

    if (actorPos && targetPos) {
      drawArrow(ctx, actorPos.x, actorPos.y, targetPos.x, targetPos.y, "#ffd54a");
    }

    const bx = ox + (f[base] / 10) * sx,
      by = oy + (f[base + 1] / 10) * sy,
      bh = f[base + 2] / 10;
    ctx.beginPath();
    ctx.arc(bx, by, Math.max(2.5, r * 0.55) + Math.min(4, bh * 0.6), 0, Math.PI * 2);
    ctx.fillStyle = "#fff";
    ctx.fill();
    ctx.strokeStyle = "#111";
    ctx.lineWidth = 1;
    ctx.stroke();
  }, [frame, clip, cssW, cssH, c, fl, total, L, W, data, actorSlot, targetSlot, slotMap]);

  const handleCanvasClick = (ev: MouseEvent<HTMLCanvasElement>) => {
    if (!canTelestrate || !canvas.current || !c) return;
    if (!telestrator && playing) return;
    const rect = canvas.current.getBoundingClientRect();
    const scaleX = cssW / Math.max(1, rect.width);
    const scaleY = cssH / Math.max(1, rect.height);
    const px = (ev.clientX - rect.left) * scaleX;
    const py = (ev.clientY - rect.top) * scaleY;
    const hit = hitTestSlot(px, py, currentDots, 20);
    if (!hit) return;

    setPlaying(false);
    setTelestrator(true);
    if (actorSlot === null || !hit.info.us) {
      if (hit.info.us) {
        setActorSlot(hit.slot);
        setTargetSlot(null);
      }
      return;
    }
    if (hit.slot === actorSlot) {
      setActorSlot(null);
      setTargetSlot(null);
      return;
    }
    if (hit.info.us) {
      setTargetSlot(hit.slot);
    }
  };

  if (data.clips.length === 0) return <p className="muted">{empty ?? "He did nothing worth a clip in this match."}</p>;
  const atKey = c && Math.abs(frame - c.key_frame) < data.fps;
  const actorInfo = actorSlot !== null ? slotMap.get(actorSlot) ?? null : null;
  const targetInfo = targetSlot !== null ? slotMap.get(targetSlot) ?? null : null;

  const triggerDiscuss = (mediate = false) => {
    if (!onDiscussMoment || !actorInfo || !c) return;
    onDiscussMoment(
      {
        fixtureId,
        minute: c.minute,
        label: c.label,
        actorSlot: actorInfo.slot,
        actorId: actorInfo.id,
        actorName: actorInfo.name,
        targetSlot: targetInfo?.slot,
        targetId: targetInfo?.id,
        targetName: targetInfo?.name,
      },
      mediate,
    );
  };

  return (
    <div className={`sc-clips${compact ? " is-compact" : ""}`}>
      <div className="sc-clip-list">
        {data.clips.map((x, i) => (
          <button key={i} type="button" className={`secondary small ${i === clip ? "active" : ""}`} onClick={() => setClip(i)}>
            <span className="muted">{x.minute}'</span> {x.label}
          </button>
        ))}
      </div>
      <div className="sc-clip-stage">
        <canvas
          ref={canvas}
          onClick={handleCanvasClick}
          className={canTelestrate && (telestrator || !playing) ? "sc-telestrator-canvas" : undefined}
          style={compact ? { width: "100%", height: "auto", aspectRatio: `${cssW} / ${cssH}` } : { width: cssW, height: cssH }}
        />
        <div className="sc-clip-bar">
          <button
            type="button"
            className="secondary small"
            onClick={() => (frame + 1 >= total ? (setFrame(0), setPlaying(true)) : setPlaying(!playing))}
          >
            {playing ? "Pause" : frame + 1 >= total ? "Replay" : "Play"}
          </button>
          <input
            type="range"
            aria-label="Replay position"
            min={0}
            max={Math.max(0, total - 1)}
            value={frame}
            onChange={(e) => {
              setPlaying(false);
              setFrame(Number(e.target.value));
            }}
          />
          <span className={`small ${atKey ? "sc-key" : "muted"}`}>{atKey ? c.label : `${c.minute}'`}</span>
          {canTelestrate && (
            <button
              type="button"
              className={`secondary small ${telestrator ? "active" : ""}`}
              onClick={() => {
                setTelestrator((on) => {
                  const next = !on;
                  if (next) setPlaying(false);
                  else {
                    setActorSlot(null);
                    setTargetSlot(null);
                  }
                  return next;
                });
              }}
              title="Freeze the frame, click one of your players, then click an open teammate to draw a passing lane and discuss it in the film room"
            >
              {telestrator ? "Telestrator on" : "Telestrator"}
            </button>
          )}
        </div>
        {canTelestrate && (telestrator || actorInfo) && (
          <div className="sc-telestrator-bar">
            {!actorInfo ? (
              <span className="small muted">
                Click one of your player dots on the pitch, then click a teammate to draw a passing lane.
              </span>
            ) : (
              <>
                <span className="small">
                  <strong>{shortSurname(actorInfo.name)}</strong>
                  {targetInfo ? (
                    <>
                      {" "}
                      <span className="sc-key">→</span> <strong>{shortSurname(targetInfo.name)}</strong>
                    </>
                  ) : (
                    <span className="muted"> · click a teammate for pass arrow</span>
                  )}
                </span>
                <div className="sc-telestrator-actions">
                  <button type="button" className="small" onClick={() => triggerDiscuss(false)}>
                    Discuss with {shortSurname(actorInfo.name)}
                  </button>
                  {targetInfo && (
                    <button
                      type="button"
                      className="secondary small"
                      onClick={() => triggerDiscuss(true)}
                      title="Bring both players into the film room together"
                    >
                      3-Way Film Room
                    </button>
                  )}
                  <button
                    type="button"
                    className="link small"
                    onClick={() => {
                      setActorSlot(null);
                      setTargetSlot(null);
                    }}
                  >
                    Clear
                  </button>
                </div>
              </>
            )}
          </div>
        )}
        {!compact && (
          <p className="muted small">
            {caption ?? `${data.score}. ${data.name} is the player with the yellow ring.`}
          </p>
        )}
      </div>
    </div>
  );
}
