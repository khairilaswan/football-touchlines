// Plays short 2D clips of a scouted player from one match.
import { useEffect, useRef, useState } from "react";
import { drawPitch, fitPitch, pxScale } from "../screens/career/live/pitchDraw";
import type { Clips } from "./types";

export default function ClipPlayer({
  data,
  width = 620,
  caption,
  empty,
  compact = false,
}: {
  data: Clips;
  width?: number;
  caption?: string;
  empty?: string;
  compact?: boolean;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [clip, setClip] = useState(0);
  const [frame, setFrame] = useState(0);
  const [playing, setPlaying] = useState(true);
  const c = data.clips[clip];
  const fl = data.frame_len;
  const total = c ? Math.floor(c.frames.length / fl) : 0;
  const L = data.pitch_length,
    W = data.pitch_width;
  const { cssW, cssH } = fitPitch(width, width * (compact ? 0.56 : 0.66), L, W);

  useEffect(() => {
    setFrame(0);
    setPlaying(true);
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
    for (let k = 0; k < 22; k++) {
      const x = f[base + 3 + 2 * k],
        y = f[base + 4 + 2 * k];
      if (x < 0 && y < 0) continue;
      const px = ox + (x / 10) * sx,
        py = oy + (y / 10) * sy;
      const me = k === data.slot;
      ctx.beginPath();
      ctx.arc(px, py, me ? r * 1.35 : r, 0, Math.PI * 2);
      ctx.fillStyle = k < 11 ? data.home_colour : data.away_colour;
      ctx.globalAlpha = me ? 1 : 0.8;
      ctx.fill();
      ctx.globalAlpha = 1;
      ctx.lineWidth = me ? 3 : 1;
      ctx.strokeStyle = me ? "#ffd54a" : "rgba(0,0,0,0.55)";
      ctx.stroke();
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
  }, [frame, clip, cssW, cssH, c, fl, total, L, W, data]);

  if (data.clips.length === 0) return <p className="muted">{empty ?? "He did nothing worth a clip in this match."}</p>;
  const atKey = c && Math.abs(frame - c.key_frame) < data.fps;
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
        <canvas ref={canvas} style={compact ? { width: "100%", height: "auto", aspectRatio: `${cssW} / ${cssH}` } : { width: cssW, height: cssH }} />
        <div className="sc-clip-bar">
          <button type="button" className="secondary small" onClick={() => (frame + 1 >= total ? (setFrame(0), setPlaying(true)) : setPlaying(!playing))}>
            {playing ? "Pause" : frame + 1 >= total ? "Replay" : "Play"}
          </button>
          <input type="range" aria-label="Replay position" min={0} max={Math.max(0, total - 1)} value={frame} onChange={(e) => (setPlaying(false), setFrame(Number(e.target.value)))} />
          <span className={`small ${atKey ? "sc-key" : "muted"}`}>{atKey ? c.label : `${c.minute}'`}</span>
        </div>
        {!compact && (
          <p className="muted small">
            {caption ?? `${data.score}. ${data.name} is the player with the yellow ring.`}
          </p>
        )}
      </div>
    </div>
  );
}
