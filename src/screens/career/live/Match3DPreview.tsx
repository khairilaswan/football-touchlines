import { useEffect, useMemo, useRef, useState } from "react";
import type { LiveStart, MatchEvent, MatchPlayer, TeamSheet } from "../../../types";
import { sampleMatch, stageMatch } from "./matchFrame";
import { createOfficialsState } from "./pitchDraw";
import { useMatchView } from "./MatchView";

function makePlayer(id: number, num: number, name: string, pos: MatchPlayer["natural_position"]): MatchPlayer {
  return {
    id,
    name,
    number: num,
    natural_position: pos,
    attributes: {},
    condition: 96,
    injury_proneness: 12,
    height_cm: pos === "GK" ? 191 : 178 + (num % 9),
  };
}

function makeSheet(clubId: number, name: string, shortName: string, primary: string, secondary: string, baseId: number): TeamSheet {
  const positions: MatchPlayer["natural_position"][] = [
    "GK", "RB", "CB", "CB", "LB", "DM", "CM", "CM", "RW", "ST", "LW",
  ];
  const starters = positions.map((pos, idx) => makePlayer(baseId + idx, idx + 1, `${shortName} Player ${idx + 1}`, pos));
  const bench = Array.from({ length: 7 }, (_, i) => makePlayer(baseId + 20 + i, 12 + i, `${shortName} Sub ${i + 1}`, "CM"));
  return {
    club_id: clubId,
    name,
    short_name: shortName,
    kit_primary: primary,
    kit_secondary: secondary,
    formation: "4-3-3",
    instructions: {} as TeamSheet["instructions"],
    slots: [],
    starters,
    bench,
    plans: [],
    takers: {} as TeamSheet["takers"],
    manager_name: clubId === 1 ? "Alex Carter" : "Marco Rossi",
  };
}

function buildSyntheticData(L: number, W: number, totalFrames: number, fl: number) {
  const data = new Int16Array(totalFrames * fl);
  const homeBase: [number, number][] = [
    [5, 34], [26, 56], [22, 42], [22, 26], [26, 12],
    [40, 34], [48, 46], [48, 22], [68, 56], [74, 34], [68, 12],
  ];
  const awayBase: [number, number][] = [
    [100, 34], [79, 12], [83, 26], [83, 42], [79, 56],
    [65, 34], [57, 22], [57, 46], [37, 12], [31, 34], [37, 56],
  ];
  for (let f = 0; f < totalFrames; f++) {
    const t = f / 10;
    const bx = L * 0.5 + Math.sin(t * 0.42) * 32;
    const by = W * 0.5 + Math.cos(t * 0.65) * 18;
    const bz = Math.max(0, Math.sin(t * 1.4) * 2.2);
    const off = f * fl;
    data[off] = Math.round(bx * 10);
    data[off + 1] = Math.round(by * 10);
    data[off + 2] = Math.round(bz * 10);
    for (let i = 0; i < 22; i++) {
      const base = i < 11 ? homeBase[i] : awayBase[i - 11];
      const shiftX = (bx - L * 0.5) * (i % 11 === 0 ? 0.08 : 0.34);
      const shiftY = (by - W * 0.5) * (i % 11 === 0 ? 0.14 : 0.28);
      const px = Math.max(2, Math.min(L - 2, base[0] + shiftX + Math.sin(t * 0.9 + i) * 2.2));
      const py = Math.max(2, Math.min(W - 2, base[1] + shiftY + Math.cos(t * 0.8 + i) * 1.8));
      data[off + 3 + i * 2] = Math.round(px * 10);
      data[off + 4 + i * 2] = Math.round(py * 10);
    }
  }
  return data;
}

export default function Match3DPreview() {
  const L = 105;
  const W = 68;
  const fl = 47;
  const fps = 10;
  const totalFrames = 600;

  const { match, data, periods, events } = useMemo(() => {
    const home = makeSheet(1, "Northbridge United", "NBU", "#1d4ed8", "#ffffff", 100);
    const away = makeSheet(2, "Eastport Athletic", "EPA", "#dc2626", "#f8fafc", 200);
    const slot_players = [...home.starters.map((p) => p.id), ...away.starters.map((p) => p.id)];
    const start: LiveStart = {
      fixture_id: 1,
      competition_id: 1,
      competition: "Premier Division",
      league: true,
      home,
      away,
      side: 0,
      controls: true,
      stadium: "Northbridge Park",
      attendance: 38500,
      away_attendance: 3600,
      weather: "clear",
      fps,
      frame_len: fl,
      pitch_length: L,
      pitch_width: W,
      slot_players,
      others: [],
      snapshot: {} as LiveStart["snapshot"],
      visuals: { capacity: 42000, covered_pct: 100, kickoff: 15 * 60 } as LiveStart["visuals"],
    };
    const evs: MatchEvent[] = [{ frame: 0, team: 0, minute: 0, stoppage: 0, kind: { type: "kickoff" } }];
    return {
      match: start,
      data: buildSyntheticData(L, W, totalFrames, fl),
      periods: [{ frame: 0, start_minute: 0, length_minutes: 45 }],
      events: evs,
    };
  }, []);

  const [playing, setPlaying] = useState(true);
  const frameRef = useRef(80);
  const wrapRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const officialsRef = useRef(createOfficialsState(L, W));
  const drawRef = useRef<() => void>(() => {});
  const { stadium, selector, layer } = useMatchView(match, match, drawRef, true);

  // Default to Dynamic TV on first load when previewing 3D cameras
  useEffect(() => {
    if (!localStorage.getItem("fsw.match.view")) {
      localStorage.setItem("fsw.match.view", "director");
    }
  }, []);

  useEffect(() => {
    const draw = () => {
      const c = canvasRef.current;
      const wEl = wrapRef.current;
      if (!c || !wEl) return;
      const ctx = c.getContext("2d");
      if (!ctx) return;
      const width = Math.max(320, wEl.clientWidth);
      const height = Math.max(240, wEl.clientHeight);
      const sample = sampleMatch(match, data, periods, events, frameRef.current);
      if (!sample) return;
      const actors = stageMatch(sample, events, [], officialsRef.current);
      if (stadium) {
        stadium.draw(ctx, sample, actors, events, {
          width,
          height,
          names: "auto",
          side: 0,
        });
      } else {
        c.width = width;
        c.height = height;
        ctx.fillStyle = "#14532d";
        ctx.fillRect(0, 0, width, height);
      }
    };
    drawRef.current = draw;
    draw();
  }, [stadium, match, data, periods, events]);

  useEffect(() => {
    if (!playing) return;
    let id = 0;
    let last = performance.now();
    const step = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      frameRef.current = (frameRef.current + dt * fps) % (totalFrames - 1);
      drawRef.current();
      id = window.setTimeout(() => {
        id = requestAnimationFrame(step);
      }, 90);
    };
    id = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(id);
      window.clearTimeout(id);
    };
  }, [playing]);

  return (
    <div style={{ display: "grid", gridTemplateRows: "auto 1fr", height: "100vh", background: "#09121e", color: "#f1f5f9" }}>
      <header
        className="controls"
        style={{
          display: "flex",
          alignItems: "center",
          gap: 10,
          padding: "8px 14px",
          borderBottom: "1px solid rgba(255,255,255,0.12)",
          background: "#0d1a2c",
        }}
      >
        <strong style={{ fontSize: 13 }}>3D Match Camera Studio</strong>
        {selector}
        <button
          type="button"
          className="match-cam-btn"
          onClick={() => setPlaying((p) => !p)}
        >
          {playing ? "Pause" : "Play"}
        </button>
      </header>
      <main style={{ position: "relative", minHeight: 0, overflow: "hidden" }}>
        <div ref={wrapRef} style={{ position: "relative", width: "100%", height: "100%" }}>
          {layer}
          <canvas ref={canvasRef} aria-label="3D Match camera preview" style={{ width: "100%", height: "100%", display: "block" }} />
        </div>
      </main>
    </div>
  );
}
