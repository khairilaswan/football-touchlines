import type { TeamSheet, MatchPlayer } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import type { ViewOptions } from "./overlays";
import type { Pulse } from "./atmosphere";
import type { Angle } from "./director";
import { WALKOUT_LINEUP_CUT } from "../walkoutBeats";

const pad = (n: number) => String(n).padStart(2, "0");
export function tvClock(f: Pick<MatchFrame, "periods" | "fps" | "viewFrame">) {
  let start = 0,
    base = 0,
    limit = Infinity;
  for (const mark of f.periods) {
    if (mark.frame > f.viewFrame) break;
    start = mark.frame;
    base = mark.start_minute;
    limit = mark.length_minutes;
  }
  const seconds = Math.floor((f.viewFrame - start) / f.fps);
  const minute = Math.floor(seconds / 60);
  return (minute >= limit ? `${base + limit}+${pad(minute - limit)}` : pad(base + minute)) + ":" + pad(seconds % 60);
}
export function teamCodes(a: string, b: string) {
  const words = [a, b].map((s) => s.toUpperCase().trim().split(/\s+/));
  const codes = words.map((w) => w.join("").slice(0, 3));
  if (codes[0] === codes[1]) {
    for (let i = 0; i < 2; i++) codes[i] = words[i][0].slice(0, 2) + (words[i][words[i].length - 1][0] ?? "");
    if (codes[0] === codes[1]) return ["HOM", "AWY"];
  }
  return codes;
}

// Paint graphics onto the unjittered tactics canvas. All values come
// from the visible prefix, never the final fixture result.
export function drawBroadcast(
  g: CanvasRenderingContext2D,
  f: MatchFrame,
  p: Pulse,
  opts: ViewOptions,
  teams: TeamSheet[],
  people: Map<number, MatchPlayer>,
  colours: string[],
  venue: string,
  angle: Angle,
) {
  const { width, height, clip, recorded } = opts;
  const scale = Math.min(1.65, Math.max(0.69, Math.min(width / 1040, height / 585)), width / 380, height / 215);
  const w = width / scale,
    h = height / scale;
  const ink = "#09172b",
    accent = "#bcff47",
    ice = "#f6faff",
    dim = "#b0bfd2";
  const codes = teamCodes(teams[0].short_name, teams[1].short_name);
  const name = (id: number) => people.get(id)?.name ?? "";
  g.save();
  g.scale(scale, scale);
  g.textBaseline = "middle";
  const rect = (x: number, y: number, w: number, h: number, c: string) => {
    g.fillStyle = c;
    g.fillRect(x, y, w, h);
  };
  const label = (s: string, x: number, y: number, size: number, c = ice, max = 180, align: CanvasTextAlign = "center") => {
    g.fillStyle = c;
    g.textAlign = align;
    g.font = `800 ${size}px "Segoe UI",Arial,sans-serif`;
    g.fillText(s, x, y, max);
  };
  const intro = angle === "stadium_pan" || angle === "procession" || angle === "photo" || angle === "huddle";
  if (opts.hideBroadcastCard) {
    g.restore();
    return;
  }
  if (!intro) {
    const x = 16,
      y = 16;
    rect(x, y, 229, 30, ink);
    rect(x, y, 5, 30, colours[0]);
    rect(x + 224, y, 5, 30, colours[1]);
    rect(x + 58, y, 58, 30, accent);
    label(codes[0], x + 31, y + 15, 16);
    label(p.score.join(" − "), x + 87, y + 15, 17, ink, 54);
    label(codes[1], x + 143, y + 15, 16);
    rect(x + 168, y, 56, 30, "#203451");
    label(tvClock(f), x + 196, y + 15, 13, ice, 49);
    const tag =
      opts.offside && angle === "aerial"
        ? "OFFSIDE REVIEW"
        : clip && opts.replaySpeed && opts.replaySpeed < 1
          ? `REPLAY   ${opts.replaySpeed}×`
          : clip || recorded
            ? "REPLAY"
            : "LIVE";
    const span = tag.length > 7 ? 126 : 76;
    rect(x, y + 30, span, 19, clip || recorded ? "#2a517a" : "#a32b4c");
    label(tag, x + span / 2, y + 40, 11, ice, span - 9);
  }
  if (w > 630) {
    rect(w - 111, 16, 94, 23, "#081329ad");
    rect(w - 111, 16, 4, 23, accent);
    label("TOUCHLINES", w - 62, 28, 11, ice, 82);
  }
  const { event, age } = p;
  const k = event?.kind;
  let title = "",
    sub = "",
    eyebrow = "",
    bar = accent;
  if (intro || (!clip && f.viewFrame / f.fps < 4)) {
    const side = angle === "photo" ? Number((opts.intro ?? 0) >= WALKOUT_LINEUP_CUT) : -1;
    eyebrow = venue.toUpperCase();
    title = side < 0 ? teams.map((t) => t.name).join("    v    ") : teams[side].name;
    sub = side < 0 ? "MATCHDAY" : `STARTING XI     /     ${teams[side].formation}`;
    if (side >= 0) bar = colours[side];
  } else if (k && event && age < 5.9) {
    const team = teams[event.team];
    bar = colours[event.team] ?? accent;
    eyebrow = team?.name.toUpperCase() ?? venue;
    switch (k.type) {
      case "goal":
        title = name(k.scorer);
        sub = k.own_goal ? "OWN GOAL" : k.penalty ? "PENALTY" : k.assist != null ? "GOAL     /     Assist   " + name(k.assist) : "GOAL";
        break;
      case "save":
        title = name(k.keeper);
        sub = "SAVE";
        break;
      case "red":
      case "yellow":
        title = name(k.player);
        sub = k.type === "red" ? "SENT OFF" : "YELLOW CARD";
        bar = k.type === "red" ? "#ff3751" : "#ffce29";
        break;
      case "substitution":
        title = name(k.on);
        sub = "ON     /     " + name(k.off) + "   OFF";
        break;
      case "shot":
        if (age < 2.8) {
          title = name(k.player);
          sub = (k.on_target ? "ON TARGET" : "ATTEMPT") + "    /    " + k.xg.toFixed(2) + " xG";
        }
        break;
    }
  }
  if (title) {
    const panel = Math.min(412, w - 36);
    const x = 18,
      y = h - 91;
    rect(x, y, panel, 72, "#08162bf2");
    rect(x, y, 5, 72, bar);
    label(eyebrow, x + 18, y + 14, 11, dim, panel - 33, "left");
    label(title, x + 18, y + 36, 21, ice, panel - 33, "left");
    label(sub, x + 18, y + 58, 12, accent, panel - 33, "left");
  } else if (!clip && (k?.type === "half_time" || k?.type === "full_time" || (f.viewFrame / f.fps) % 900 > 892)) {
    const x = 18,
      y = h - 112;
    rect(x, y, 322, 95, "#08162bed");
    label("MATCH STATS", x + 16, y + 17, 12, accent, 130, "left");
    for (let i = 0; i < 2; i++) label(codes[i], x + 202 + i * 74, y + 17, 13);
    [p.shots, p.onTarget, p.xg].forEach((row, j) => {
      const cy = y + 38 + j * 21;
      label(["Shots", "On target", "Expected goals"][j], x + 16, cy, 13, dim, 155, "left");
      row.forEach((v, i) => label(v.toFixed(j === 2 ? 2 : 0), x + 202 + i * 74, cy, 14));
    });
  }
  g.restore();
}
