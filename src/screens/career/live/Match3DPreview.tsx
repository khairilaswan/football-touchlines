import { useEffect, useMemo, useRef, useState } from "react";
import type {
  BenchPerson,
  ConfrontTarget,
  ConfrontView,
  Id,
  LiveStart,
  MatchEvent,
  MatchPlayer,
  Sanction,
  TeamSheet,
} from "../../../types";
import { sampleMatch, stageMatch } from "./matchFrame";
import { createOfficialsState } from "./pitchDraw";
import { useMatchView } from "./MatchView";
import { ManagerInteractPanel, type ManagerInteractionBridge } from "./ManagerInteractPanel";
import type { WorldInteractable } from "./three/managerInteract";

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
  const bench = Array.from({ length: 7 }, (_, i) => makePlayer(baseId + 20 + i, 12 + i, `${shortName} Sub ${i + 1}`, i === 0 ? "GK" : i % 2 ? "ST" : "CM"));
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

function makePreviewConfrontView(): ConfrontView {
  const offers = [
    { id: "calm_word", label: "Have a quiet word", blurb: "Make your point calmly.", risk: "calm" },
    { id: "protest", label: "Protest the call", blurb: "Voice frustration at the decision.", risk: "edgy" },
    { id: "fume", label: "Fume on the line", blurb: "Gestures and sharp words.", risk: "heated" },
    { id: "say", label: "Say in own words", blurb: "Speak freely on the touchline.", risk: "" },
  ];
  return {
    targets: [
      { target: "fourth_official", label: "Fourth Official", who: "Fourth Official", approaches: offers },
      { target: "referee", label: "Referee", who: "Match Referee", approaches: offers },
      { target: "linesman", label: "Linesman", who: "Assistant Referee", approaches: offers },
      { target: "their_manager", label: "Marco Rossi", who: "Marco Rossi (EPA)", approaches: offers },
      { target: "their_bench", label: "EPA Bench", who: "Eastport Athletic Bench", approaches: offers },
      { target: "our_fans", label: "Home Fans", who: "Northbridge Support", approaches: offers.slice(0, 2) },
      { target: "their_fans", label: "Away Fans", who: "Eastport Support", approaches: offers.slice(1) },
      { target: "ball_boys", label: "Ball Boys", who: "Touchline Ball Attendants", approaches: offers.slice(0, 2) },
    ],
    warnings: 0,
    warnings_to_yellow: 2,
    yellow: false,
    sent_off: null,
    banned: false,
    bans_left: 0,
    ready_in: 0,
    cooldown_mins: 0,
    last_minute: null,
    blocked: null,
    log: [],
  };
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
      visuals: {
        capacity: 42000,
        covered_pct: 100,
        kickoff: 15 * 60,
        bench_staff: [
          [
            { id: 901, name: "Sebastián Parrilla", role: "Assistant manager", station: "assistant" },
            { id: 902, name: "Austin MacPhee", role: "Coach", station: "coach" },
            { id: 903, name: "Daniel Nembhard", role: "Set-piece coach", station: "coach" },
            { id: 904, name: "Ben Roberts", role: "Goalkeeping coach", station: "coach" },
            { id: 905, name: "Marcos Camenforte", role: "Fitness coach", station: "coach" },
            { id: 906, name: "Dr. Samira Chadwick", role: "Head physio", station: "physio" },
            { id: 907, name: "Callum Mellor", role: "Head performance analyst", station: "analyst" },
          ],
          [
            { id: 951, name: "Matteo Conti", role: "Assistant manager", station: "assistant" },
            { id: 952, name: "Luca Ferrari", role: "Coach", station: "coach" },
            { id: 953, name: "Elena Rossi", role: "Head physio", station: "physio" },
            { id: 954, name: "Davide Greco", role: "Head performance analyst", station: "analyst" },
          ],
        ],
      } as LiveStart["visuals"],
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
  const [warmingIds, setWarmingIds] = useState<Id[]>([]);
  const [delegated, setDelegated] = useState(false);
  const [touchView, setTouchView] = useState<ConfrontView>(() => makePreviewConfrontView());
  const benchPeopleRef = useRef<BenchPerson[]>([
    { who: { kind: "staff", id: 901 }, name: "Sebastián Parrilla", role: "Assistant manager", position: null, number: null, condition: null, warming: null, ready: false, briefed: false, mood: null },
    { who: { kind: "staff", id: 902 }, name: "Austin MacPhee", role: "Coach", position: null, number: null, condition: null, warming: null, ready: false, briefed: false, mood: null },
    { who: { kind: "staff", id: 903 }, name: "Daniel Nembhard", role: "Set-piece coach", position: null, number: null, condition: null, warming: null, ready: false, briefed: false, mood: null },
    { who: { kind: "staff", id: 904 }, name: "Ben Roberts", role: "Goalkeeping coach", position: null, number: null, condition: null, warming: null, ready: false, briefed: false, mood: null },
    { who: { kind: "staff", id: 905 }, name: "Marcos Camenforte", role: "Fitness coach", position: null, number: null, condition: null, warming: null, ready: false, briefed: false, mood: null },
    { who: { kind: "staff", id: 906 }, name: "Dr. Samira Chadwick", role: "Head physio", position: null, number: null, condition: null, warming: null, ready: false, briefed: false, mood: null },
    { who: { kind: "staff", id: 907 }, name: "Callum Mellor", role: "Head performance analyst", position: null, number: null, condition: null, warming: null, ready: false, briefed: false, mood: null },
    ...match.home.bench.map((p) => ({
      who: { kind: "player" as const, id: p.id },
      name: p.name,
      role: p.natural_position,
      position: p.natural_position,
      number: p.number,
      condition: 0.94,
      warming: null,
      ready: false,
      briefed: false,
      mood: "focused",
    })),
  ]);

  const warmingRef = useRef<Id[]>(warmingIds);
  warmingRef.current = warmingIds;

  const managerInteraction = useMemo<ManagerInteractionBridge>(
    () => ({
      disabled: false,
      nowMinute: 24,
      touch: touchView,
      delegated,
      loadBench: async () => benchPeopleRef.current.map((p) => ({ ...p })),
      benchTalk: async (who, text, _shout, askAs) => {
        if (who.kind === "player") {
          benchPeopleRef.current = benchPeopleRef.current.map((bp) => {
            if (bp.who.kind !== "player" || bp.who.id !== who.id) return bp;
            if (askAs === "warm_up") return { ...bp, warming: 1 };
            if (askAs === "sit_down") return { ...bp, warming: null, ready: false };
            if (askAs === "brief") return { ...bp, briefed: true };
            return bp;
          });
          if (askAs === "warm_up") {
            setWarmingIds((prev) => (prev.includes(who.id) ? prev : [...prev, who.id]));
          } else if (askAs === "sit_down") {
            setWarmingIds((prev) => prev.filter((id) => id !== who.id));
          }
          const reply =
            askAs === "warm_up"
              ? "On it, boss — getting loose on the touchline now."
              : askAs === "sit_down"
                ? "Got it, heading back to the dugout."
                : askAs === "brief"
                  ? "Loud and clear, boss. I'll make an impact."
                  : "Legs feel good — ready whenever you need me.";
          const landed = askAs === "warm_up" ? "Warming up" : askAs === "sit_down" ? "Back on bench" : askAs === "brief" ? "Briefed" : "";
          return { reply, landed, bench: benchPeopleRef.current.map((p) => ({ ...p })) };
        }
        return {
          reply: text.toLowerCase().includes("shape")
            ? "Our midfield three is compact, boss, though their right winger has space."
            : "Good tempo so far—watch our full-backs on the counter.",
          landed: "Advice given",
          bench: benchPeopleRef.current.map((p) => ({ ...p })),
        };
      },
      confront: async (target: ConfrontTarget, approach: string, text: string) => {
        const nextSanction: Sanction =
          approach === "fume"
            ? touchView.warnings + 1 >= touchView.warnings_to_yellow
              ? "yellow"
              : "warning"
            : "none";
        const speaker = touchView.targets.find((t) => t.target === target)?.who ?? target;
        const replyLine =
          target === "fourth_official"
            ? nextSanction === "none"
              ? "I've noted it, manager—keep it inside your technical area."
              : "Watch your tone, boss. One more word and the referee comes over."
            : target === "our_fans"
              ? "The home stand erupts, singing louder behind the dugout!"
              : "Message received on the touchline.";
        const scene = [{ speaker, text: replyLine }];
        const nextView: ConfrontView = {
          ...touchView,
          warnings: touchView.warnings + (nextSanction === "warning" ? 1 : 0),
          yellow: touchView.yellow || nextSanction === "yellow",
          log: [
            ...touchView.log,
            {
              minute: 24,
              target,
              approach,
              label: approach,
              said: text || approach,
              scene,
              heat: approach === "fume" ? 3 : 1,
              sanction: nextSanction,
              charge: null,
            },
          ],
        };
        setTouchView(nextView);
        return { view: nextView, scene, landed: [nextSanction !== "none" ? `Official issued a ${nextSanction}` : "Point made"] };
      },
      playerTalk: async (_playerId, shout) => `Nods from the pitch (${shout.replace("_", " ")}).`,
      playerOrder: async (_playerId, order) => `Acknowledged: ${order.kind.replace(/_/g, " ")}.`,
      teamShout: async (shout) => `The team responds to your shout (${shout.replace(/_/g, " ")}).`,
      applyPreset: async (preset) => `Shape shifted to ${preset.replace(/_/g, " ")} across the pitch.`,
      revertTactics: async () => "Back to your kickoff tactical instructions.",
      telemetry: {
        homeName: match.home.short_name,
        awayName: match.away.short_name,
        side: 0,
        score: [1, 0],
        formation: ["4-3-3", "4-2-3-1"],
        stats: [
          { possession: 56, shots: 8, on_target: 4, xg: 1.24, passes: 284, passes_completed: 241, tackles: 11, fouls: 5, corners: 4, yellow: 1, red: 0 },
          { possession: 44, shots: 5, on_target: 2, xg: 0.62, passes: 219, passes_completed: 175, tackles: 9, fouls: 8, corners: 2, yellow: 2, red: 0 },
        ],
        subsUsed: [1, 0],
        maxSubs: 5,
        squadFitness: match.home.starters.map((p, idx) => ({
          id: p.id,
          name: p.name,
          number: p.number,
          position: p.natural_position,
          fitness: idx === 7 ? 0.56 : idx === 2 ? 0.64 : Math.max(0.68, 0.92 - idx * 0.025),
          energy: idx === 7 ? 0.41 : idx === 10 ? 0.54 : Math.max(0.62, 0.88 - idx * 0.03),
          injured: idx === 7,
          yellow: idx === 4 ? 1 : 0,
        })),
      },
      toggleDelegate: async (on) => {
        setDelegated(on);
        return on ? "Leave the touchline to me, boss." : "Back in your hands, boss.";
      },
    }),
    [touchView, delegated, match],
  );

  const frameRef = useRef(80);
  const wrapRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const officialsRef = useRef(createOfficialsState(L, W));
  const drawRef = useRef<() => void>(() => {});
  const { stadium, selector, layer } = useMatchView(match, match, drawRef, true, managerInteraction);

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
          warming: warmingRef.current,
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
  }, [stadium, match, data, periods, events, warmingIds]);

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

  const studioCardParam =
    typeof window !== "undefined" ? new URLSearchParams(window.location.search).get("mgr-card") : null;
  const [studioCard, setStudioCard] = useState<string | null>(studioCardParam);
  const studioTarget: WorldInteractable | null = useMemo(() => {
    if (studioCard === "physio_bag") {
      return {
        id: "prop:physio_bag",
        kind: "physio_bag",
        label: "Medical Cooler",
        role: "Squad Fitness & Physio",
        x: 0,
        y: 0,
        z: 0,
        maxDist: 6,
      };
    }
    if (studioCard === "tactics_board") {
      return {
        id: "prop:tactics_board",
        kind: "tactics_board",
        label: "Tactics Board",
        role: "Tactics & Shape",
        x: 0,
        y: 0,
        z: 0,
        maxDist: 6,
      };
    }
    if (studioCard === "sub") {
      return {
        id: "sub:120",
        kind: "sub",
        label: "Roméo Lavia",
        role: "Substitute",
        playerId: 120,
        warming: false,
        x: 0,
        y: 0,
        z: 0,
        maxDist: 6,
      };
    }
    if (studioCard === "staff") {
      return {
        id: "staff:901",
        kind: "staff",
        label: "Sebastián Parrilla",
        role: "Assistant manager",
        staffId: 901,
        staffStation: "assistant",
        x: 0,
        y: 0,
        z: 0,
        maxDist: 6,
      };
    }
    return null;
  }, [studioCard]);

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
        <div ref={wrapRef} className="canvas-wrap" style={{ position: "relative", width: "100%", height: "100%" }}>
          {layer}
          {studioTarget && (
            <ManagerInteractPanel
              target={studioTarget}
              bridge={managerInteraction}
              onClose={() => setStudioCard(null)}
            />
          )}
          <canvas ref={canvasRef} aria-label="3D Match camera preview" style={{ width: "100%", height: "100%", display: "block" }} />
        </div>
      </main>
    </div>
  );
}
