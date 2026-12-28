// The Analytics chart kit: every panel's chart is drawn by one of these.
// Plain SVG (and a canvas for clips), themed through CSS variables.
import { useEffect, useMemo, useRef, useState } from "react";
import { drawPitch, fitPitch, pxScale } from "../screens/career/live/pitchDraw";
import type { BarSeries, Chart, ClipView, Layer, Mark, Point, Row, Series } from "./types";

/** Series colours: us and them are a validated blue/orange pair. */
export function colour(key: string): string {
  switch (key) {
    case "us":
    case "goal_us":
      return "var(--an-us)";
    case "them":
    case "goal_them":
      return "var(--an-them)";
    case "accent":
      return "var(--accent)";
    case "good":
      return "var(--an-good)";
    case "bad":
    case "red":
      return "var(--negative)";
    case "talk":
    case "info":
      return "var(--an-third)";
    case "muted":
    case "sub":
      return "var(--muted)";
    default:
      return key.startsWith("#") || key.startsWith("var(") ? key : "var(--accent)";
  }
}

const fmt = (v: number) => (Number.isInteger(v) ? String(v) : Math.abs(v) >= 100 ? v.toFixed(0) : Math.abs(v) >= 10 ? v.toFixed(1) : v.toFixed(2).replace(/\.?0+$/, "") || "0");

/** A floating tooltip that follows the pointer. */
function useTip() {
  const [tip, setTip] = useState<{ x: number; y: number; html: React.ReactNode } | null>(null);
  const show = (e: React.MouseEvent, html: React.ReactNode) => setTip({ x: e.clientX, y: e.clientY, html });
  const hide = () => setTip(null);
  const node = tip ? (
    <div className="an-tip" style={{ left: tip.x + 14, top: tip.y + 12 }}>
      {tip.html}
    </div>
  ) : null;
  return { show, hide, node };
}

function niceTicks(lo: number, hi: number, n = 5): number[] {
  if (hi <= lo) hi = lo + 1;
  const raw = (hi - lo) / n;
  const p = Math.pow(10, Math.floor(Math.log10(raw)));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * p).find((s) => s >= raw) ?? raw;
  const out: number[] = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + 1e-9; v += step) out.push(Math.round(v * 1e6) / 1e6);
  return out;
}

/** The drawing width in pixels, so SVG text stays at its CSS size in any panel. */
function useWidth(): [React.RefObject<HTMLDivElement>, number] {
  const ref = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(640);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => {
      const nw = Math.round(e.contentRect.width);
      if (nw > 0) setW((old) => (Math.abs(old - nw) > 2 ? nw : old));
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, Math.max(280, w)];
}

function Legend({ items }: { items: [string, string, boolean?][] }) {
  if (items.length < 2) return null;
  return (
    <div className="an-legend">
      {items.map(([name, c, dashed]) => (
        <span key={name}>
          <i style={{ background: dashed ? "transparent" : colour(c), borderColor: colour(c) }} className={dashed ? "dashed" : ""} />
          {name}
        </span>
      ))}
    </div>
  );
}

// ------------------------------------------------------------ line

function valueAt(s: Series, x: number): number | null {
  let v: number | null = null;
  for (const [px, py] of s.points) {
    if (px <= x + 1e-6) v = py;
    else break;
  }
  return v;
}

function LineChart({ c }: { c: Extract<Chart, { type: "line" }> }) {
  const tip = useTip();
  const [hx, setHx] = useState<number | null>(null);
  const [box, W] = useWidth();
  const H = 250,
    L = 44,
    R = 14,
    T = c.marks.length ? 24 : 10,
    B = 34;
  const all = c.series.flatMap((s) => s.points);
  if (all.length === 0) return <p className="muted small">No data yet.</p>;
  const xs = all.map((p) => p[0]).concat(c.x_ticks.map((t) => t[0]), c.marks.map((m) => m.x));
  const ys = all.map((p) => p[1]);
  const x0 = Math.min(...xs),
    x1 = Math.max(...xs, x0 + 1);
  const y0 = c.y_min ?? Math.min(0, ...ys);
  const rawY1 = c.y_max ?? Math.max(...ys, y0 + 0.5) * 1.08;
  const y1 = rawY1 <= y0 ? y0 + 1 : rawY1;
  const X = (x: number) => L + ((x - x0) / (x1 - x0)) * (W - L - R);
  const Y = (y: number) => T + (1 - (y - y0) / (y1 - y0)) * (H - T - B);
  const yt = niceTicks(y0, y1, 4);
  const path = (s: Series) =>
    s.points
      .map((p, i) => {
        const cmd = i === 0 ? "M" : "L";
        if (s.step && i > 0) return `L${X(p[0])},${Y(s.points[i - 1][1])} L${X(p[0])},${Y(p[1])}`;
        return `${cmd}${X(p[0])},${Y(p[1])}`;
      })
      .join(" ");
  const zeroY = Y(Math.max(y0, Math.min(y1, 0)));
  const firstNonEmpty = c.series.find((s) => s.points.length > 0);
  const onMove = (e: React.MouseEvent<SVGSVGElement>) => {
    if (!firstNonEmpty) return tip.hide();
    const r = e.currentTarget.getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * W;
    const x = x0 + ((px - L) / (W - L - R)) * (x1 - x0);
    if (x < x0 || x > x1) return tip.hide();
    // Snap to the nearest point of the first non-empty series.
    const pts = firstNonEmpty.points;
    let best = pts[0][0];
    for (const p of pts) if (Math.abs(p[0] - x) < Math.abs(best - x)) best = p[0];
    const sx = firstNonEmpty.step ? x : best;
    setHx(sx);
    const tick = c.x_ticks.find((t) => Math.abs(t[0] - sx) < 0.5);
    tip.show(
      e,
      <>
        <strong>{tick ? tick[1] : `${c.x_label} ${fmt(sx)}`}</strong>
        {c.series.map((s) => {
          const v = valueAt(s, sx);
          return v === null ? null : (
            <div key={s.name}>
              <i className="an-sw" style={{ background: colour(s.colour) }} />
              {s.name}: {fmt(v)}
            </div>
          );
        })}
      </>,
    );
  };
  const markY = (m: Mark) => (m.y !== null && m.y !== undefined ? Y(m.y) : 12);
  // Thin the x labels so they never overlap: about 90px per label.
  const every = Math.max(1, Math.ceil((c.x_ticks.length * 90) / Math.max(1, W - L - R)));
  return (
    <div className="an-chart" ref={box}>
      <svg viewBox={`0 0 ${W} ${H}`} className="an-svg" onMouseMove={onMove} onMouseLeave={() => (tip.hide(), setHx(null))} role="img" aria-label={c.y_label}>
        {yt.map((v) => (
          <g key={v}>
            <line x1={L} x2={W - R} y1={Y(v)} y2={Y(v)} className="an-gl" />
            <text x={L - 6} y={Y(v) + 4} className="an-axis" textAnchor="end">
              {fmt(v)}
            </text>
          </g>
        ))}
        {c.zero && <line x1={L} x2={W - R} y1={zeroY} y2={zeroY} className="an-zero" />}
        {c.x_ticks.map(([x, l]) => (
          <g key={`${x}${l}`}>
            <line x1={X(x)} x2={X(x)} y1={T} y2={H - B} className="an-gl dashed" />
            {(c.x_ticks.findIndex((t) => t[0] === x) % every === 0) && (
              <text x={X(x)} y={H - B + 14} className="an-axis" textAnchor="middle">
                {l.length > 14 ? l.slice(0, 13) + "…" : l}
              </text>
            )}
          </g>
        ))}
        {c.series.map(
          (s) =>
            s.area &&
            s.points.length > 0 && (
              <path key={`a${s.name}`} d={`${path(s)} L${X(s.points[s.points.length - 1][0])},${zeroY} L${X(s.points[0][0])},${zeroY} Z`} fill={colour(s.colour)} opacity={0.14} />
            ),
        )}
        {c.series.map((s) =>
          s.points.length === 0 ? null : (
            <path key={s.name} d={path(s)} fill="none" stroke={colour(s.colour)} strokeWidth={2} strokeDasharray={s.dashed ? "5 4" : undefined} strokeLinejoin="round" />
          ),
        )}
        {c.series.length === 1 &&
          c.series[0].points.length > 0 &&
          c.series[0].points.length <= 20 &&
          c.series[0].points.map((p, i) => <circle key={i} cx={X(p[0])} cy={Y(p[1])} r={4} fill={colour(c.series[0].colour)} stroke="var(--surface)" strokeWidth={2} />)}
        {c.marks.map((m, i) => (
          <circle
            key={i}
            cx={X(m.x)}
            cy={markY(m)}
            r={m.kind.startsWith("goal") ? 6 : 5}
            fill={colour(m.kind)}
            opacity={m.hidden ? 0.35 : 1}
            stroke="var(--surface)"
            strokeWidth={2}
            className="an-mark"
            onMouseMove={(e) => (e.stopPropagation(), tip.show(e, m.label))}
          />
        ))}
        {hx !== null && <line x1={X(hx)} x2={X(hx)} y1={T} y2={H - B} className="an-cross" />}
        <text x={W - R} y={H - 4} className="an-axis" textAnchor="end">
          {c.x_label}
        </text>
      </svg>
      <Legend items={c.series.map((s) => [s.name, s.colour, s.dashed])} />
      {tip.node}
    </div>
  );
}

// ------------------------------------------------------------ bars

function Bars({ c }: { c: Extract<Chart, { type: "bars" }> }) {
  const tip = useTip();
  const [box, BW] = useWidth();
  const n = c.categories.length;
  if (n === 0) return <p className="muted small">No data yet.</p>;
  const vals = c.series.flatMap((s) => s.values);
  const lo = Math.min(0, ...vals),
    hi = Math.max(0.0001, ...vals);
  const show = (e: React.MouseEvent, cat: string, s: BarSeries, v: number) =>
    tip.show(
      e,
      <>
        <strong>{cat}</strong>
        <div>
          {s.name}: {fmt(v)} {c.unit}
        </div>
      </>,
    );
  if (c.horizontal) {
    const rowH = 10 + 12 * c.series.length;
    const W = BW,
      Lw = 170,
      R = 50,
      H = n * rowH + 22;
    const X = (v: number) => Lw + ((v - lo) / (hi - lo)) * (W - Lw - R);
    return (
      <div className="an-chart" ref={box}>
        <svg viewBox={`0 0 ${W} ${H}`} className="an-svg">
          {lo < 0 && <line x1={X(0)} x2={X(0)} y1={0} y2={H - 18} className="an-zero" />}
          {c.categories.map((cat, i) => (
            <g key={cat + i}>
              <text x={Lw - 8} y={i * rowH + rowH / 2 + 4} className="an-label" textAnchor="end">
                {cat.length > 26 ? cat.slice(0, 25) + "…" : cat}
              </text>
              {c.series.map((s, k) => {
                const v = s.values[i] ?? 0;
                const x = Math.min(X(0), X(v));
                const w = Math.max(1.5, Math.abs(X(v) - X(0)));
                const y = i * rowH + 5 + k * 12;
                return (
                  <g key={s.name} onMouseMove={(e) => show(e, cat, s, v)} onMouseLeave={tip.hide}>
                    <rect x={x} y={y} width={w} height={10} rx={3} fill={colour(s.colour)} />
                    <rect x={Lw} y={y - 1} width={W - Lw} height={12} fill="transparent" />
                    <text x={v >= 0 ? X(v) + 5 : X(v) - 5 < Lw + 36 ? X(0) + 5 : X(v) - 5} y={y + 9} className="an-value" textAnchor={v >= 0 || X(v) - 5 < Lw + 36 ? "start" : "end"}>
                      {fmt(v)}
                    </text>
                  </g>
                );
              })}
            </g>
          ))}
        </svg>
        <Legend items={c.series.map((s) => [s.name, s.colour])} />
        {tip.node}
      </div>
    );
  }
  const W = BW,
    H = 230,
    L = 40,
    R = 10,
    T = 10,
    B = 40;
  const top = c.stacked ? Math.max(...c.categories.map((_, i) => c.series.reduce((a, s) => a + Math.max(0, s.values[i] ?? 0), 0)), 0.0001) : hi;
  const Y = (v: number) => T + (1 - (v - lo) / (top - lo)) * (H - T - B);
  const band = (W - L - R) / n;
  const gap = 2;
  const bw = c.stacked ? band * 0.6 : Math.min(36, (band * 0.75) / c.series.length);
  const yt = niceTicks(lo, top, 4);
  return (
    <div className="an-chart" ref={box}>
      <svg viewBox={`0 0 ${W} ${H}`} className="an-svg">
        {yt.map((v) => (
          <g key={v}>
            <line x1={L} x2={W - R} y1={Y(v)} y2={Y(v)} className="an-gl" />
            <text x={L - 6} y={Y(v) + 4} className="an-axis" textAnchor="end">
              {fmt(v)}
            </text>
          </g>
        ))}
        {c.categories.map((cat, i) => {
          const cx = L + band * i + band / 2;
          let acc = 0;
          return (
            <g key={cat + i}>
              {c.series.map((s, k) => {
                const v = s.values[i] ?? 0;
                let x: number, y: number, h: number;
                if (c.stacked) {
                  x = cx - bw / 2;
                  y = Y(acc + v);
                  h = Y(acc) - Y(acc + v) - gap;
                  acc += v;
                } else {
                  x = cx - (bw * c.series.length + gap * (c.series.length - 1)) / 2 + k * (bw + gap);
                  y = Math.min(Y(v), Y(0));
                  h = Math.abs(Y(0) - Y(v));
                }
                return (
                  <rect key={s.name} x={x} y={y} width={bw} height={Math.max(h, v === 0 ? 0 : 1.5)} rx={3} fill={colour(s.colour)} onMouseMove={(e) => show(e, cat, s, v)} onMouseLeave={tip.hide} />
                );
              })}
              <text x={cx} y={H - B + 14} className="an-axis" textAnchor="middle">
                {cat.length > 12 && n > 6 ? cat.slice(0, 10) + "…" : cat}
              </text>
            </g>
          );
        })}
        <line x1={L} x2={W - R} y1={Y(0)} y2={Y(0)} className="an-zero" />
      </svg>
      <Legend items={c.series.map((s) => [s.name, s.colour])} />
      {tip.node}
    </div>
  );
}

// ------------------------------------------------------------ pitch

const PL = 105,
  PW = 68;

function PitchLines() {
  return (
    <g className="an-pitch-lines">
      <rect x={0} y={0} width={PL} height={PW} />
      <line x1={PL / 2} x2={PL / 2} y1={0} y2={PW} />
      <circle cx={PL / 2} cy={PW / 2} r={9.15} />
      <rect x={0} y={PW / 2 - 20.15} width={16.5} height={40.3} />
      <rect x={PL - 16.5} y={PW / 2 - 20.15} width={16.5} height={40.3} />
      <rect x={0} y={PW / 2 - 9.15} width={5.5} height={18.3} />
      <rect x={PL - 5.5} y={PW / 2 - 9.15} width={5.5} height={18.3} />
      <rect x={-1.6} y={PW / 2 - 3.66} width={1.6} height={7.32} />
      <rect x={PL} y={PW / 2 - 3.66} width={1.6} height={7.32} />
    </g>
  );
}

function Pitch({ c, onClip }: { c: Extract<Chart, { type: "pitch" }>; onClip?: (i: number) => void }) {
  const tip = useTip();
  const half = c.layers.some((l) => l.layer === "zones");
  const vx = half ? PL / 2 - 2 : -3;
  const vw = half ? PL / 2 + 5 : PL + 6;
  const layer = (l: Layer, i: number) => {
    switch (l.layer) {
      case "heat": {
        const cw = PL / l.cols,
          ch = PW / l.rows;
        return (
          <g key={i}>
            {l.values.map((v, k) =>
              v > 0.02 ? (
                <rect key={k} x={(k % l.cols) * cw} y={Math.floor(k / l.cols) * ch} width={cw} height={ch} fill={colour(l.colour)} opacity={0.08 + 0.75 * v} onMouseMove={(e) => tip.show(e, `${Math.round(v * 100)}% of the busiest zone`)} onMouseLeave={tip.hide} />
              ) : null,
            )}
          </g>
        );
      }
      case "zones": {
        const x0 = PL / 2,
          cw = PL / 2 / l.cols,
          ch = PW / l.rows;
        return (
          <g key={i}>
            {l.values.map((v, k) => {
              const x = x0 + (k % l.cols) * cw,
                y = Math.floor(k / l.cols) * ch;
              return (
                <g key={k} onMouseMove={(e) => tip.show(e, l.labels[k] ? `${l.labels[k].replace(" / ", " shots, ")} xG` : "No shots")} onMouseLeave={tip.hide}>
                  <rect x={x + 0.3} y={y + 0.3} width={cw - 0.6} height={ch - 0.6} fill={colour(l.colour)} opacity={0.05 + 0.8 * v} />
                  {l.labels[k] && (
                    <text x={x + cw / 2} y={y + ch / 2 + 1.2} className="an-pitch-text" textAnchor="middle">
                      {l.labels[k]}
                    </text>
                  )}
                </g>
              );
            })}
          </g>
        );
      }
      case "shots":
        return (
          <g key={i}>
            {[...l.shots]
              .sort((a, b) => b.xg - a.xg)
              .map((s, k) => {
                const r = 0.9 + Math.sqrt(s.xg) * 4.2;
                const fill = s.outcome === "goal" ? colour(s.us ? "us" : "them") : s.outcome === "saved" ? "rgba(255,255,255,0.75)" : "transparent";
                return (
                  <circle
                    key={k}
                    cx={s.x * PL}
                    cy={s.y * PW}
                    r={r}
                    fill={fill}
                    stroke={s.outcome === "goal" ? "#fff" : colour(s.us ? "us" : "them")}
                    strokeWidth={s.outcome === "goal" ? 0.5 : 0.6}
                    className={s.clip !== null && s.clip !== undefined ? "an-click" : ""}
                    onMouseMove={(e) => tip.show(e, s.label + (s.clip !== null && s.clip !== undefined ? " — click to watch" : ""))}
                    onMouseLeave={tip.hide}
                    onClick={() => s.clip !== null && s.clip !== undefined && onClip?.(s.clip)}
                  />
                );
              })}
          </g>
        );
      case "network": {
        const pos = new Map(l.nodes.map((n) => [n.id, n]));
        return (
          <g key={i}>
            {l.edges.map(([a, b, w], k) => {
              const p = pos.get(a),
                q = pos.get(b);
              if (!p || !q) return null;
              return <line key={k} x1={p.x * PL} y1={p.y * PW} x2={q.x * PL} y2={q.y * PW} stroke="#fff" strokeOpacity={0.25 + 0.6 * w} strokeWidth={0.3 + 2.2 * w} />;
            })}
            {l.nodes.map((n) => (
              <g key={n.id} onMouseMove={(e) => tip.show(e, n.label)} onMouseLeave={tip.hide}>
                <circle cx={n.x * PL} cy={n.y * PW} r={1.6 + 2.6 * n.size} fill={colour(l.colour || "us")} stroke="#fff" strokeWidth={0.5} />
                <text x={n.x * PL} y={n.y * PW - 2.6 - 2.6 * n.size} className="an-pitch-text" textAnchor="middle">
                  {n.label}
                </text>
              </g>
            ))}
          </g>
        );
      }
      case "dots": {
        const kc: Record<string, string> = { tackle: "var(--an-us)", interception: "var(--an-good)", clearance: "#ffffff", recovery: "#8fa3b8", foul: "var(--negative)" };
        return (
          <g key={i}>
            {l.dots.map((d, k) => (
              <circle key={k} cx={d.x * PL} cy={d.y * PW} r={1.3} fill={kc[d.kind] ?? "var(--accent)"} stroke="rgba(0,0,0,0.5)" strokeWidth={0.25} onMouseMove={(e) => tip.show(e, `${d.kind}: ${d.label ?? ""}`)} onMouseLeave={tip.hide} />
            ))}
          </g>
        );
      }
    }
  };
  const legendColour: Record<string, string> = { goal: "var(--an-us)", saved: "#c9ccd1", missed: "transparent", tackle: "var(--an-us)", interception: "var(--an-good)", clearance: "#ffffff", recovery: "#8fa3b8", foul: "var(--negative)" };
  return (
    <div className="an-chart">
      <svg viewBox={`${vx} -3 ${vw} ${PW + 6}`} className="an-svg an-pitch">
        <rect x={vx} y={-3} width={vw} height={PW + 6} className="an-pitch-bg" />
        <PitchLines />
        {c.layers.map(layer)}
        <path d={`M${PL / 2 - 6},${PW + 1.8} L${PL / 2 + 6},${PW + 1.8} l-1.5,-1 m1.5,1 l-1.5,1`} className="an-pitch-arrow" />
      </svg>
      {c.legend.length > 0 && (
        <div className="an-legend">
          {c.legend.map(([k, l]) => (
            <span key={k}>
              <i className="round" style={{ background: legendColour[k] ?? "var(--accent)", borderColor: k === "missed" || k === "saved" ? "var(--an-us)" : "transparent" }} />
              {l}
            </span>
          ))}
        </div>
      )}
      {tip.node}
    </div>
  );
}

// ------------------------------------------------------------ radar

function Radar({ c }: { c: Extract<Chart, { type: "radar" }> }) {
  const tip = useTip();
  const n = c.axes.length;
  if (n === 0) return <p className="muted small">No data yet.</p>;
  const S = 300,
    cx = S / 2,
    cy = S / 2,
    R = 105;
  const at = (i: number, v: number) => {
    const a = -Math.PI / 2 + (i * 2 * Math.PI) / n;
    return [cx + Math.cos(a) * R * (v / 100), cy + Math.sin(a) * R * (v / 100)];
  };
  return (
    <div className="an-chart an-radar">
      <svg viewBox={`-60 0 ${S + 120} ${S}`} className="an-svg">
        {[25, 50, 75, 100].map((r) => (
          <polygon key={r} points={c.axes.map((_, i) => at(i, r).join(",")).join(" ")} className={r === 50 ? "an-gl strong" : "an-gl"} fill="none" />
        ))}
        {c.axes.map((a, i) => {
          const [x, y] = at(i, 118);
          const [lx, ly] = at(i, 100);
          return (
            <g key={a}>
              <line x1={cx} y1={cy} x2={lx} y2={ly} className="an-gl" />
              <text x={x} y={y + 4} className="an-label" textAnchor={Math.abs(x - cx) < 10 ? "middle" : x > cx ? "start" : "end"}>
                {a}
              </text>
            </g>
          );
        })}
        {c.series.map((s) => (
          <polygon key={s.name} points={s.values.map((v, i) => at(i, Math.max(3, v)).join(",")).join(" ")} fill={colour(s.colour)} fillOpacity={s.colour === "muted" ? 0.06 : 0.18} stroke={colour(s.colour)} strokeWidth={2} strokeDasharray={s.colour === "muted" ? "4 3" : undefined} />
        ))}
        {c.series
          .filter((s) => s.colour !== "muted")
          .map((s) =>
            s.values.map((v, i) => {
              const [x, y] = at(i, Math.max(3, v));
              return <circle key={s.name + i} cx={x} cy={y} r={4} fill={colour(s.colour)} stroke="var(--surface)" strokeWidth={1.5} onMouseMove={(e) => tip.show(e, `${s.name} — ${c.axes[i]}: ${Math.round(v)}th percentile`)} onMouseLeave={tip.hide} />;
            }),
          )}
      </svg>
      <Legend items={c.series.map((s) => [s.name, s.colour, s.colour === "muted"])} />
      {tip.node}
    </div>
  );
}

// ------------------------------------------------------------ percentiles

function Percentiles({ c }: { c: Extract<Chart, { type: "percentiles" }> }) {
  let last = "";
  return (
    <div className="an-pct">
      {c.rows.map((r) => {
        const head = r.group && r.group !== last ? r.group : null;
        last = r.group ?? "";
        const p = r.pct;
        const tone = p === null ? "none" : p >= 80 ? "top" : p >= 60 ? "good" : p >= 40 ? "mid" : p >= 20 ? "low" : "bottom";
        return (
          <div key={r.label}>
            {head && <div className="an-pct-group">{head}</div>}
            <div className="an-pct-row" data-tip={p === null ? "Not enough minutes to compare" : `Better than ${p}% of players in his position`}>
              <span className="an-pct-label">{r.label}</span>
              <span className="an-pct-track">
                <span className="an-pct-mid" />
                {p !== null && <span className={`an-pct-bar ${tone}`} style={{ width: `${Math.max(2, p)}%` }} />}
              </span>
              <span className="an-pct-num">{p === null ? "—" : p}</span>
              <span className="an-pct-value muted">{r.value}</span>
            </div>
          </div>
        );
      })}
    </div>
  );
}

// ------------------------------------------------------------ scatter

function Scatter({ c, onPlayer }: { c: Extract<Chart, { type: "scatter" }>; onPlayer?: (id: number) => void }) {
  const tip = useTip();
  const [box, W] = useWidth();
  if (c.points.length === 0) return <p className="muted small">No data yet.</p>;
  const H = 300,
    L = 46,
    R = 16,
    T = 14,
    B = 36;
  const xs = c.points.map((p) => p.x),
    ys = c.points.map((p) => p.y);
  const pad = (lo: number, hi: number) => {
    const d = Math.max(hi - lo, 0.5) * 0.08;
    return [lo - d, hi + d];
  };
  const [x0, x1] = pad(Math.min(...xs, c.x_ref ?? Infinity), Math.max(...xs, c.x_ref ?? -Infinity));
  const [y0, y1] = pad(Math.min(...ys, c.y_ref ?? Infinity), Math.max(...ys, c.y_ref ?? -Infinity));
  const X = (x: number) => L + ((x - x0) / (x1 - x0)) * (W - L - R);
  const Y = (y: number) => T + (1 - (y - y0) / (y1 - y0)) * (H - T - B);
  const label = c.points.length <= 14;
  const order = [...c.points].sort((a, b) => (a.colour === "muted" ? -1 : 0) - (b.colour === "muted" ? -1 : 0));
  const q = c.quadrants;
  return (
    <div className="an-chart" ref={box}>
      <svg viewBox={`0 0 ${W} ${H}`} className="an-svg">
        {niceTicks(y0, y1, 4).map((v) => (
          <g key={`y${v}`}>
            <line x1={L} x2={W - R} y1={Y(v)} y2={Y(v)} className="an-gl" />
            <text x={L - 6} y={Y(v) + 4} className="an-axis" textAnchor="end">
              {fmt(v)}
            </text>
          </g>
        ))}
        {niceTicks(x0, x1, 6).map((v) => (
          <text key={`x${v}`} x={X(v)} y={H - B + 14} className="an-axis" textAnchor="middle">
            {fmt(v)}
          </text>
        ))}
        {c.x_ref !== null && <line x1={X(c.x_ref)} x2={X(c.x_ref)} y1={T} y2={H - B} className="an-ref" />}
        {c.y_ref !== null && <line x1={L} x2={W - R} y1={Y(c.y_ref)} y2={Y(c.y_ref)} className="an-ref" />}
        {q.length === 4 && (
          <>
            <text x={L + 6} y={T + 12} className="an-quad">{q[0]}</text>
            <text x={W - R - 6} y={T + 12} className="an-quad" textAnchor="end">{q[1]}</text>
            <text x={L + 6} y={H - B - 6} className="an-quad">{q[2]}</text>
            <text x={W - R - 6} y={H - B - 6} className="an-quad" textAnchor="end">{q[3]}</text>
          </>
        )}
        {order.map((p: Point, i) => (
          <g key={i} className={p.player ? "an-click" : ""} onClick={() => p.player && onPlayer?.(p.player)} onMouseMove={(e) => tip.show(e, <><strong>{p.label}</strong><div>{c.x_label}: {fmt(p.x)} · {c.y_label}: {fmt(p.y)}</div>{p.detail && <div className="muted">{p.detail}</div>}</>)} onMouseLeave={tip.hide}>
            <circle cx={X(p.x)} cy={Y(p.y)} r={5 + 9 * p.size} fill={colour(p.colour)} fillOpacity={p.colour === "muted" ? 0.35 : 0.75} stroke="var(--surface)" strokeWidth={2} />
            {(label || p.colour === "accent") && (
              <text x={X(p.x)} y={Y(p.y) - 8 - 9 * p.size} className="an-label small" textAnchor="middle">
                {p.label}
              </text>
            )}
          </g>
        ))}
        <text x={W - R} y={H - 4} className="an-axis" textAnchor="end">{c.x_label} →</text>
        <text x={8} y={T + 2} className="an-axis" transform={`rotate(-90 8 ${T + 2})`} textAnchor="end">{c.y_label} →</text>
      </svg>
      {tip.node}
    </div>
  );
}

// ------------------------------------------------------------ rank (league places over time)

/** Money in short form: £1.2m, £350k. */
function cash(v: number): string {
  const a = Math.abs(v);
  const s = a >= 1e6 ? `£${(a / 1e6).toFixed(1)}m` : a >= 1e3 ? `£${Math.round(a / 1e3)}k` : `£${Math.round(a)}`;
  return v < 0 ? `-${s}` : s;
}
const amount = (v: number, unit?: string) => (unit === "£" ? cash(v) : `${fmt(v)}${unit ? ` ${unit}` : ""}`);

function Rank({ c }: { c: Extract<Chart, { type: "rank" }> }) {
  const tip = useTip();
  const [hover, setHover] = useState<string | null>(null);
  const [box, W] = useWidth();
  const all = c.series.flatMap((s) => s.points);
  if (all.length === 0) return <p className="muted small">No data yet.</p>;
  const n = Math.max(2, c.teams);
  const H = Math.max(240, Math.min(420, n * 17 + 40)),
    L = 34,
    R = 120,
    T = 10,
    B = 30;
  const xs = all.map((p) => p[0]);
  const x0 = Math.min(...xs),
    x1 = Math.max(...xs, x0 + 1);
  const X = (x: number) => L + ((x - x0) / (x1 - x0)) * (W - L - R);
  const Y = (pos: number) => T + ((pos - 1) / (n - 1)) * (H - T - B);
  const band = (H - T - B) / (n - 1);
  const path = (s: Series) => s.points.map((p, i) => `${i === 0 ? "M" : "L"}${X(p[0])},${Y(p[1])}`).join(" ");
  // Muted lines first, so the highlighted ones sit on top.
  const order = [...c.series].sort((a, b) => (a.colour === "muted" ? 0 : 1) - (b.colour === "muted" ? 0 : 1) || (a.name === hover ? 1 : 0) - (b.name === hover ? 1 : 0));
  const zoneFill = (t: string) => (t === "good" ? "var(--an-good)" : t === "bad" ? "var(--negative)" : "var(--an-third)");
  const posTicks = Array.from({ length: n }, (_, i) => i + 1).filter((p) => p === 1 || p === n || (n <= 12 ? true : p % 4 === 0));
  const every = Math.max(1, Math.ceil((c.x_ticks.length * 50) / Math.max(1, W - L - R)));
  return (
    <div className="an-chart" ref={box}>
      <svg viewBox={`0 0 ${W} ${H}`} className="an-svg" onMouseLeave={() => (tip.hide(), setHover(null))} role="img" aria-label="League position over time">
        {c.zones.map((z) => (
          <g key={z.label}>
            <rect x={L} width={W - L - R} y={Y(z.from) - band / 2} height={(z.to - z.from + 1) * band} fill={zoneFill(z.tone)} opacity={0.1} />
            <text x={L + 6} y={z.from === 1 ? Y(z.from) - band / 2 + 11 : Y(z.to) + band / 2 - 4} className="an-axis an-zone-label" style={{ fill: zoneFill(z.tone) }}>
              {z.label}
            </text>
          </g>
        ))}
        {posTicks.map((p) => (
          <text key={p} x={L - 6} y={Y(p) + 4} className="an-axis" textAnchor="end">
            {p}
          </text>
        ))}
        {c.x_ticks.map(([x, l], i) => (
          <g key={`${x}${l}`}>
            <line x1={X(x)} x2={X(x)} y1={T} y2={H - B} className="an-gl dashed" />
            {i % every === 0 && (
              <text x={X(x)} y={H - B + 16} className="an-axis" textAnchor="middle">
                {l}
              </text>
            )}
          </g>
        ))}
        {order.map((s) => {
          if (s.points.length === 0) return null;
          const lit = hover === s.name || (hover === null && s.colour !== "muted");
          const last = s.points[s.points.length - 1];
          return (
            <g key={s.name} onMouseEnter={() => setHover(s.name)} onMouseMove={(e) => tip.show(e, <><strong>{s.name}</strong><div>Now {Math.round(last[1])}, best {Math.min(...s.points.map((p) => p[1]))}, worst {Math.max(...s.points.map((p) => p[1]))}</div></>)}>
              <path d={path(s)} fill="none" stroke="transparent" strokeWidth={10} />
              <path
                d={path(s)}
                fill="none"
                stroke={s.colour === "muted" && hover === s.name ? "var(--text)" : colour(s.colour)}
                strokeOpacity={lit ? 1 : 0.28}
                strokeWidth={lit ? 2.6 : 1.4}
                strokeLinejoin="round"
                className="an-rank-line"
              />
              {lit && (
                <>
                  <circle cx={X(last[0])} cy={Y(last[1])} r={4} fill={s.colour === "muted" ? "var(--text)" : colour(s.colour)} stroke="var(--surface)" strokeWidth={2} />
                  <text x={X(last[0]) + 8} y={Y(last[1]) + 4} className="an-label small">
                    {s.name.length > 16 ? s.name.slice(0, 15) + "…" : s.name}
                  </text>
                </>
              )}
            </g>
          );
        })}
        <text x={W - R} y={H - 4} className="an-axis" textAnchor="end">
          {c.x_label}
        </text>
      </svg>
      {tip.node}
    </div>
  );
}

// ------------------------------------------------------------ flow (money in and out)

function Flow({ c }: { c: Extract<Chart, { type: "flow" }> }) {
  const tip = useTip();
  const [box, W] = useWidth();
  const [hover, setHover] = useState<string | null>(null);
  const tin = c.inputs.reduce((a, x) => a + x.value, 0),
    tout = c.outputs.reduce((a, x) => a + x.value, 0);
  const total = Math.max(tin, tout, 1);
  const gap = 6,
    minSlot = 26;
  const k = 230 / total;
  const slot = (v: number) => Math.max(minSlot, v * k);
  const colH = (items: typeof c.inputs) => items.reduce((a, x) => a + slot(x.value), 0) + gap * Math.max(0, items.length - 1);
  const H = Math.max(200, colH(c.inputs), colH(c.outputs), total * k) + 24;
  const side = Math.min(170, W * 0.26);
  const nodeW = 12,
    cx = W / 2 - 7,
    lx = side,
    rx = W - side - nodeW;
  // Stack each column, centred, with gaps; each item gets at least a label's height.
  const stack = (items: typeof c.inputs) => {
    let y = (H - colH(items)) / 2;
    return items.map((it) => {
      const s = slot(it.value);
      const h = Math.max(1.5, it.value * k);
      const top = y + (s - h) / 2;
      y += s + gap;
      return { it, top, h, mid: top + h / 2 };
    });
  };
  const left = stack(c.inputs),
    right = stack(c.outputs);
  const cTop = (H - total * k) / 2;
  let inAcc = cTop + (total - tin) * k * 0.5,
    outAcc = cTop + (total - tout) * k * 0.5;
  const band = (x0: number, y0: number, h0: number, x1: number, y1: number) => {
    const m = (x0 + x1) / 2;
    return `M${x0},${y0} C${m},${y0} ${m},${y1} ${x1},${y1} L${x1},${y1 + h0} C${m},${y1 + h0} ${m},${y0 + h0} ${x0},${y0 + h0} Z`;
  };
  const show = (e: React.MouseEvent, label: string, v: number, of: number) =>
    tip.show(
      e,
      <>
        <strong>{label}</strong>
        <div>
          {amount(v, c.unit)} · {Math.round((v / Math.max(1, of)) * 100)}%
        </div>
      </>,
    );
  if (c.inputs.length === 0 && c.outputs.length === 0) return <p className="muted small">No data yet.</p>;
  return (
    <div className="an-chart" ref={box}>
      <svg viewBox={`0 0 ${W} ${H}`} className="an-svg an-flow" onMouseLeave={() => (tip.hide(), setHover(null))} role="img" aria-label="Money in and out">
        {left.map(({ it, top, h, mid }) => {
          const y1 = inAcc;
          inAcc += it.value * k;
          const lit = hover === null || hover === it.label;
          return (
            <g key={it.label} onMouseEnter={() => setHover(it.label)} onMouseMove={(e) => show(e, it.label, it.value, tin)}>
              <path d={band(lx + nodeW, top, h, cx, y1)} fill={colour(it.colour)} opacity={lit ? 0.42 : 0.12} className="an-flow-band" />
              <rect x={lx} y={top} width={nodeW} height={h} rx={2} fill={colour(it.colour)} />
              <text x={lx - 8} y={mid - 1} className="an-label" textAnchor="end">
                {it.label}
              </text>
              <text x={lx - 8} y={mid + 11} className="an-value" textAnchor="end">
                {amount(it.value, c.unit)}
              </text>
            </g>
          );
        })}
        {right.map(({ it, top, h, mid }) => {
          const y0 = outAcc;
          outAcc += it.value * k;
          const lit = hover === null || hover === it.label;
          return (
            <g key={it.label} onMouseEnter={() => setHover(it.label)} onMouseMove={(e) => show(e, it.label, it.value, tout)}>
              <path d={band(cx + 14, y0, it.value * k, rx, top)} fill={colour(it.colour)} opacity={lit ? 0.42 : 0.12} className="an-flow-band" />
              <rect x={rx} y={top} width={nodeW} height={h} rx={2} fill={colour(it.colour)} />
              <text x={rx + nodeW + 8} y={mid - 1} className="an-label">
                {it.label}
              </text>
              <text x={rx + nodeW + 8} y={mid + 11} className="an-value">
                {amount(it.value, c.unit)}
              </text>
            </g>
          );
        })}
        <rect x={cx} y={cTop} width={14} height={total * k} rx={3} fill="var(--text)" opacity={0.85} />
        <text x={cx + 7} y={cTop - 4} className="an-label small" textAnchor="middle">
          {c.centre}
        </text>
      </svg>
      {tip.node}
    </div>
  );
}

// ------------------------------------------------------------ budget bars

function Budget({ c }: { c: Extract<Chart, { type: "budget" }> }) {
  return (
    <div className="an-budget">
      {c.bars.map((b) => {
        const used = b.parts.reduce((a, p) => a + p[1], 0);
        const max = Math.max(used, b.limit ?? 0, 1) * 1.04;
        let acc = 0;
        return (
          <div key={b.label} className={`an-budget-row tone-${b.tone || "none"}`}>
            <div className="an-budget-head">
              <span>{b.label}</span>
              <strong>{amount(used, b.unit)}</strong>
            </div>
            <div className="an-budget-track">
              {b.parts.map(([name, v, col]) => {
                const left = (acc / max) * 100;
                acc += v;
                return <span key={name} className="an-budget-part" style={{ left: `${left}%`, width: `${(v / max) * 100}%`, background: colour(col) }} data-tip={`${name}: ${amount(v, b.unit)}`} />;
              })}
              {b.limit != null && (
                <span className={`an-budget-limit ${b.limit / max > 0.8 ? "end" : ""}`} style={{ left: `${(b.limit / max) * 100}%` }} data-tip={b.limit_label}>
                  <em>{b.limit_label}</em>
                </span>
              )}
            </div>
            <div className="an-budget-foot">
              {b.parts.length > 1 && (
                <span className="an-legend">
                  {b.parts.map(([name, v, col]) => (
                    <span key={name}>
                      <i style={{ background: colour(col) }} />
                      {name} {amount(v, b.unit)}
                    </span>
                  ))}
                </span>
              )}
              {b.text && <span className={`an-budget-text tone-${b.tone || "none"}`}>{b.text}</span>}
            </div>
          </div>
        );
      })}
    </div>
  );
}

// ------------------------------------------------------------ timeline (contracts)

function Timeline({ c, onPlayer }: { c: Extract<Chart, { type: "timeline" }>; onPlayer?: (id: number) => void }) {
  const tip = useTip();
  const [box, W] = useWidth();
  if (c.rows.length === 0) return <p className="muted small">No data yet.</p>;
  const rowH = 20,
    Lw = Math.min(200, W * 0.32),
    R = 44,
    T = 22,
    H = T + c.rows.length * rowH + 6;
  const span = Math.max(0.5, c.to - c.from);
  const X = (t: number) => Lw + ((Math.min(c.to, Math.max(c.from, t)) - c.from) / span) * (W - Lw - R);
  return (
    <div className="an-chart an-timeline" ref={box}>
      <svg viewBox={`0 0 ${W} ${H}`} className="an-svg">
        {c.ticks.map(([t, l]) => (
          <g key={l}>
            <line x1={X(t)} x2={X(t)} y1={T - 4} y2={H} className="an-gl" />
            {(c.now == null || Math.abs(X(t) - X(c.now)) > 40) && (
              <text x={X(t)} y={T - 8} className="an-axis" textAnchor="middle">
                {l}
              </text>
            )}
          </g>
        ))}
        {c.now != null && (
          <g>
            <line x1={X(c.now)} x2={X(c.now)} y1={T - 4} y2={H} stroke="var(--accent)" strokeWidth={1.5} />
            <text x={X(c.now)} y={T - 8} className="an-axis" textAnchor="middle" style={{ fill: "var(--accent)" }}>
              Today
            </text>
          </g>
        )}
        {c.rows.map((r, i) => {
          const y = T + i * rowH;
          const click = r.player != null && onPlayer;
          return (
            <g key={`${r.label}${i}`} className={click ? "an-click an-tl-row" : "an-tl-row"} onClick={() => r.player != null && onPlayer?.(r.player)} onMouseMove={(e) => tip.show(e, <><strong>{r.label}</strong>{r.detail && <div>{r.detail}</div>}</>)} onMouseLeave={tip.hide}>
              <rect x={0} y={y} width={W} height={rowH} fill="transparent" />
              <text x={Lw - 8} y={y + rowH / 2 + 4} className="an-label" textAnchor="end">
                {r.label.length > 30 ? r.label.slice(0, 29) + "…" : r.label}
              </text>
              <rect x={X(r.from)} y={y + 4} width={Math.max(2, X(r.to) - X(r.from))} height={rowH - 8} rx={4} fill={colour(r.colour)} opacity={0.85} />
              {r.end && (
                <text x={X(r.to) + 5} y={y + rowH / 2 + 4} className="an-value">
                  {r.end}
                </text>
              )}
            </g>
          );
        })}
      </svg>
      {c.legend.length > 0 && <Legend items={c.legend.map(([col, name]) => [name, col])} />}
      {tip.node}
    </div>
  );
}

// ------------------------------------------------------------ table

const num = (s: string) => {
  const m = s.replace(/[£,%+]/g, "").match(/^-?\d+(\.\d+)?/);
  if (!m) return null;
  let v = parseFloat(m[0]);
  if (/m\b/.test(s)) v *= 1e6;
  else if (/k\b/.test(s)) v *= 1e3;
  return v;
};

function Table({ c, onPlayer }: { c: Extract<Chart, { type: "table" }>; onPlayer?: (id: number) => void }) {
  const [sort, setSort] = useState<[number, boolean] | null>(null);
  const rows = useMemo(() => {
    if (!sort) return c.rows;
    const [k, asc] = sort;
    return [...c.rows].sort((a: Row, b: Row) => {
      const x = a.cells[k] ?? "",
        y = b.cells[k] ?? "";
      const nx = num(x),
        ny = num(y);
      const r = nx !== null && ny !== null ? nx - ny : x.localeCompare(y);
      return asc ? r : -r;
    });
  }, [c.rows, sort]);
  if (c.rows.length === 0) return <p className="muted small">Nothing to show yet.</p>;
  return (
    <div className="an-table-wrap">
      <table className="an-table">
        <thead>
          <tr>
            {c.columns.map((h, i) => (
              <th key={i} className={i > 0 ? "num" : ""} onClick={() => setSort([i, sort && sort[0] === i ? !sort[1] : false])}>
                {h}
                {sort && sort[0] === i ? (sort[1] ? " ▲" : " ▼") : ""}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r, i) => (
            <tr key={i} className={`tone-${r.tone || "none"}`}>
              {r.cells.map((cell, k) => (
                <td key={k} className={k > 0 ? "num" : ""}>
                  {k === 0 && r.player && onPlayer ? (
                    <button className="link" onClick={() => onPlayer(r.player!)}>
                      {cell}
                    </button>
                  ) : (
                    cell
                  )}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

// ------------------------------------------------------------ clips

function Clips({ c, start = 0 }: { c: Extract<Chart, { type: "clips" }>; start?: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const [clip, setClip] = useState(Math.min(start, Math.max(0, c.clips.length - 1)));
  const [frame, setFrame] = useState(0);
  const [playing, setPlaying] = useState(true);
  const [speed, setSpeed] = useState(1);
  const [width, setWidth] = useState(640);
  const cur: ClipView | undefined = c.clips[clip];
  const fl = c.frame_len;
  const total = cur && fl > 0 ? Math.floor(cur.frames.length / fl) : 0;
  const L = c.pitch_length,
    Wd = c.pitch_width;
  const { cssW, cssH } = fitPitch(width, width * 0.66, L, Wd);

  useEffect(() => setClip(Math.min(start, Math.max(0, c.clips.length - 1))), [start, c.clips.length]);
  useEffect(() => {
    setFrame(0);
    setPlaying(true);
  }, [clip]);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setWidth(Math.max(320, Math.min(900, el.clientWidth))));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  useEffect(() => {
    if (!playing || total === 0) return;
    const t = window.setInterval(() => setFrame((f) => (f + 1 >= total ? (setPlaying(false), f) : f + 1)), 1000 / (c.fps * speed));
    return () => window.clearInterval(t);
  }, [playing, total, c.fps, speed]);
  useEffect(() => {
    const el = canvas.current;
    if (!el || !cur || total <= 0 || fl <= 0) return;
    const dpr = window.devicePixelRatio || 1;
    el.width = cssW * dpr;
    el.height = cssH * dpr;
    const ctx = el.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawPitch(ctx, cssW, cssH, L, Wd);
    const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, Wd);
    const base = Math.min(frame, total - 1) * fl;
    const f = cur.frames;
    const r = Math.max(4, cssW / 110);
    for (let k = 0; k < 22; k++) {
      const x = f[base + 3 + 2 * k],
        y = f[base + 4 + 2 * k];
      if (x < 0 && y < 0) continue;
      ctx.beginPath();
      ctx.arc(ox + (x / 10) * sx, oy + (y / 10) * sy, r, 0, Math.PI * 2);
      ctx.fillStyle = k < 11 ? c.home_colour : c.away_colour;
      ctx.fill();
      ctx.lineWidth = 1.2;
      ctx.strokeStyle = "rgba(0,0,0,0.6)";
      ctx.stroke();
    }
    const bh = f[base + 2] / 10;
    ctx.beginPath();
    ctx.arc(ox + (f[base] / 10) * sx, oy + (f[base + 1] / 10) * sy, Math.max(2.5, r * 0.55) + Math.min(4, bh * 0.6), 0, Math.PI * 2);
    ctx.fillStyle = "#fff";
    ctx.fill();
    ctx.strokeStyle = "#111";
    ctx.lineWidth = 1;
    ctx.stroke();
  }, [frame, clip, cssW, cssH, cur, fl, total, L, Wd, c]);

  if (!cur) return <p className="muted">No clips.</p>;
  const atKey = Math.abs(frame - cur.key_frame) < c.fps;
  return (
    <div className="an-clips">
      <div className="an-clip-stage" ref={box}>
        <canvas ref={canvas} style={{ width: cssW, height: cssH }} />
        <div className="an-clip-bar">
          <button className="secondary small" onClick={() => (frame + 1 >= total ? (setFrame(0), setPlaying(true)) : setPlaying(!playing))}>
            {playing ? "Pause" : frame + 1 >= total ? "Replay" : "Play"}
          </button>
          <input type="range" min={0} max={Math.max(0, total - 1)} value={frame} onChange={(e) => (setPlaying(false), setFrame(Number(e.target.value)))} />
          <select className="sf-select" value={speed} onChange={(e) => setSpeed(Number(e.target.value))} aria-label="Speed">
            {[0.25, 0.5, 1, 2].map((s) => (
              <option key={s} value={s}>
                {s}×
              </option>
            ))}
          </select>
          <span className={`small ${atKey ? "an-key" : "muted"}`}>{atKey ? cur.label : `${cur.minute}'`}</span>
        </div>
      </div>
      <div className="an-clip-list">
        {c.clips.map((x, i) => (
          <button key={i} className={`an-clip-item ${i === clip ? "on" : ""}`} onClick={() => setClip(i)}>
            <span className={`an-clip-dot ${x.us ? "us" : "them"}`} />
            <span>
              <strong>
                {x.minute}' {x.label}
              </strong>
              {x.detail && <span className="muted small">{x.detail}</span>}
            </span>
          </button>
        ))}
      </div>
    </div>
  );
}

// ------------------------------------------------------------ dispatch

export function ChartView({ chart, onPlayer, onClip, clip }: { chart: Chart; onPlayer?: (id: number) => void; onClip?: (i: number) => void; clip?: number }) {
  switch (chart.type) {
    case "tiles":
      return (
        <div className="an-tiles">
          {chart.tiles.map((t) => (
            <div key={t.label} className={`an-tile tone-${t.tone || "none"}`}>
              <span className="an-tile-label">{t.label}</span>
              <span className="an-tile-value">{t.value}</span>
              {t.detail && <span className="muted small">{t.detail}</span>}
            </div>
          ))}
        </div>
      );
    case "line":
      return <LineChart c={chart} />;
    case "bars":
      return <Bars c={chart} />;
    case "pitch":
      return <Pitch c={chart} onClip={onClip} />;
    case "radar":
      return <Radar c={chart} />;
    case "percentiles":
      return <Percentiles c={chart} />;
    case "scatter":
      return <Scatter c={chart} onPlayer={onPlayer} />;
    case "table":
      return <Table c={chart} onPlayer={onPlayer} />;
    case "text":
      return (
        <ul className="an-lines">
          {chart.lines.map((l, i) => (
            <li key={i} className={`tone-${l.tone || "none"}`}>
              {l.text}
            </li>
          ))}
        </ul>
      );
    case "rank":
      return <Rank c={chart} />;
    case "flow":
      return <Flow c={chart} />;
    case "budget":
      return <Budget c={chart} />;
    case "timeline":
      return <Timeline c={chart} onPlayer={onPlayer} />;
    case "clips":
      return <Clips c={chart} start={clip} />;
  }
}

/** The panel's data as CSV, for export. */
export function toCsv(chart: Chart): string {
  const q = (s: string | number) => {
    const t = String(s);
    return /[",\n]/.test(t) ? `"${t.replace(/"/g, '""')}"` : t;
  };
  const rows: (string | number)[][] = [];
  switch (chart.type) {
    case "tiles":
      rows.push(["Label", "Value", "Detail"], ...chart.tiles.map((t) => [t.label, t.value, t.detail ?? ""]));
      break;
    case "line":
      rows.push(["Series", chart.x_label, chart.y_label]);
      chart.series.forEach((s) => s.points.forEach((p) => rows.push([s.name, p[0], p[1]])));
      break;
    case "bars":
      rows.push(["", ...chart.series.map((s) => s.name)], ...chart.categories.map((c, i) => [c, ...chart.series.map((s) => s.values[i] ?? "")]));
      break;
    case "pitch":
      for (const l of chart.layers) {
        if (l.layer === "shots") rows.push(["x", "y", "xG", "outcome", "label"], ...l.shots.map((s) => [s.x, s.y, s.xg, s.outcome, s.label]));
        if (l.layer === "network") rows.push(["from", "to", "weight"], ...l.edges.map((e) => [l.nodes.find((n) => n.id === e[0])?.label ?? e[0], l.nodes.find((n) => n.id === e[1])?.label ?? e[1], e[2]]));
        if (l.layer === "dots") rows.push(["x", "y", "kind", "label"], ...l.dots.map((d) => [d.x, d.y, d.kind, d.label ?? ""]));
        if (l.layer === "heat" || l.layer === "zones") rows.push(["cell", "value"], ...l.values.map((v, i) => [i, v]));
      }
      break;
    case "radar":
      rows.push(["Axis", ...chart.series.map((s) => s.name)], ...chart.axes.map((a, i) => [a, ...chart.series.map((s) => s.values[i])]));
      break;
    case "percentiles":
      rows.push(["Stat", "Value", "Percentile"], ...chart.rows.map((r) => [r.label, r.value, r.pct ?? ""]));
      break;
    case "scatter":
      rows.push(["Label", chart.x_label, chart.y_label, "Detail"], ...chart.points.map((p) => [p.label, p.x, p.y, p.detail ?? ""]));
      break;
    case "table":
      rows.push(chart.columns, ...chart.rows.map((r) => r.cells));
      break;
    case "text":
      rows.push(...chart.lines.map((l) => [l.text]));
      break;
    case "rank":
      rows.push(["Club", "Round", "Position"]);
      chart.series.forEach((s) => s.points.forEach((p) => rows.push([s.name, p[0], p[1]])));
      break;
    case "flow":
      rows.push(["Direction", "Item", "Amount"], ...chart.inputs.map((x) => ["In", x.label, x.value]), ...chart.outputs.map((x) => ["Out", x.label, x.value]));
      break;
    case "budget":
      rows.push(["Bar", "Part", "Amount", "Limit"]);
      chart.bars.forEach((b) => b.parts.forEach((p) => rows.push([b.label, p[0], p[1], b.limit ?? ""])));
      break;
    case "timeline":
      rows.push(["Row", "From", "To", "Detail"], ...chart.rows.map((r) => [r.label, r.from.toFixed(2), r.to.toFixed(2), r.detail ?? ""]));
      break;
    case "clips":
      rows.push(["Minute", "Moment", "Detail"], ...chart.clips.map((c) => [c.minute, c.label, c.detail ?? ""]));
      break;
  }
  return rows.map((r) => r.map(q).join(",")).join("\n");
}
