import { useMemo, useState } from "react";
import type { Id, LiveSnapshot, MatchEvent, MicroEncounter } from "../../../types";
import FullTime from "./FullTime";
import { NO_TALKS, type Talks } from "./TeamTalk";
import type { WhistleLog } from "./Whistle";
import { createMatchdayPreviewData } from "./matchdayPreviewFixture";

/**
 * Standalone browser preview for the FullTime post-match stepper (`?fulltime-preview=1`).
 * Mirrors `?live-preview=1` and `?match3d=1` so the full post-match journey can be inspected
 * directly in the Vite dev server without a Tauri backend.
 */
export default function FullTimePreview() {
  const fixture = useMemo(() => createMatchdayPreviewData(), []);
  const { start } = fixture;

  const homeIds = start.home.starters.map((p) => p.id);
  const awayIds = start.away.starters.map((p) => p.id);

  const initialSnap = useMemo<LiveSnapshot>(() => {
    const base = fixture.snapshot;
    return {
      ...base,
      minute: 90,
      score: [2, 1],
      stats: [
        {
          ...base.stats[0],
          possession: 57,
          shots: 14,
          on_target: 6,
          xg: 2.14,
          corners: 7,
          fouls: 9,
          passes: 512,
          passes_completed: 446,
        },
        {
          ...base.stats[1],
          possession: 43,
          shots: 9,
          on_target: 3,
          xg: 1.08,
          corners: 4,
          fouls: 12,
          passes: 388,
          passes_completed: 321,
        },
      ],
      players: base.players.map((p, idx) => ({
        ...p,
        minutes: p.on_pitch ? 90 : idx === 11 ? 22 : 0,
        goals: p.id === homeIds[10] ? 1 : p.id === homeIds[9] ? 1 : p.id === awayIds[10] ? 1 : 0,
        assists: p.id === homeIds[8] ? 1 : p.id === homeIds[6] ? 1 : 0,
        rating:
          p.id === homeIds[10]
            ? 8.4
            : p.id === homeIds[8]
              ? 7.9
              : p.id === homeIds[3]
                ? 5.9
                : p.team === 0
                  ? 7.0
                  : 6.5,
      })),
    };
  }, [fixture.snapshot, homeIds, awayIds]);

  const [snapshot, setSnapshot] = useState<LiveSnapshot>(initialSnap);
  const [talks, setTalks] = useState<Talks>(NO_TALKS);
  const [whistle, setWhistle] = useState<WhistleLog>([]);
  const [finished, setFinished] = useState(false);

  const nameMap = useMemo(() => {
    const map = new Map<Id, string>();
    for (const p of [...start.home.starters, ...start.home.bench, ...start.away.starters, ...start.away.bench]) {
      map.set(p.id, p.name);
    }
    return map;
  }, [start]);

  const name = (id: Id) => nameMap.get(id) ?? `Player ${id}`;

  const events = useMemo<MatchEvent[]>(
    () => [
      { minute: 23, stoppage: 0, team: 0, frame: 230, kind: { type: "goal", scorer: homeIds[10], assist: homeIds[8], penalty: false, own_goal: false } },
      { minute: 41, stoppage: 0, team: 1, frame: 410, kind: { type: "goal", scorer: awayIds[10], assist: null, penalty: false, own_goal: false } },
      { minute: 68, stoppage: 0, team: 0, frame: 680, kind: { type: "shot", player: homeIds[9], on_target: true, xg: 0.42 } },
      { minute: 82, stoppage: 0, team: 0, frame: 820, kind: { type: "goal", scorer: homeIds[9], assist: homeIds[6], penalty: false, own_goal: false } },
    ],
    [homeIds, awayIds],
  );

  const tunnelEncounters = useMemo<MicroEncounter[]>(
    () => [
      {
        id: "tunnel-top",
        setting: "Tunnel",
        title: `Word with ${name(homeIds[10])}`,
        teaser: "Match-winner waiting near the touchline door, still buzzing from the late strike.",
        who: { kind: "player", id: homeIds[10] },
        who_name: name(homeIds[10]),
        who_role: "Striker",
        opener: "Boss, what a finish to that one.",
        subject: "performance",
      },
      {
        id: "tunnel-low",
        setting: "Corridor",
        title: `Quick check on ${name(homeIds[3])}`,
        teaser: "Head down walking past the mixed zone after a tough afternoon at the back.",
        who: { kind: "player", id: homeIds[3] },
        who_name: name(homeIds[3]),
        who_role: "Centre-Back",
        opener: "I know I switched off for their goal, gaffer.",
        subject: "performance",
      },
    ],
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [homeIds],
  );

  const statRows: [string, number, number][] = [
    ["Possession %", snapshot.stats[0].possession, snapshot.stats[1].possession],
    ["Shots", snapshot.stats[0].shots, snapshot.stats[1].shots],
    ["On target", snapshot.stats[0].on_target, snapshot.stats[1].on_target],
    ["Corners", snapshot.stats[0].corners, snapshot.stats[1].corners],
    ["Fouls", snapshot.stats[0].fouls, snapshot.stats[1].fouls],
  ];

  const statsEl = (
    <div className="stat-bars">
      {statRows.map(([label, a, b]) => (
        <div className="stat-bar" key={label}>
          <span className="lbl">{label}</span>
          <span>{a}</span>
          <span className="twin">
            <span style={{ width: `${(100 * a) / (a + b || 1)}%` }} />
            <span style={{ width: `${(100 * b) / (a + b || 1)}%` }} />
          </span>
          <span className="r">{b}</span>
        </div>
      ))}
    </div>
  );

  if (finished) {
    return (
      <main style={{ padding: 32, maxWidth: 640, margin: "40px auto" }}>
        <h2>Post-match completed</h2>
        <p className="muted">Returned to career inbox and press room.</p>
        <button type="button" onClick={() => setFinished(false)} style={{ marginTop: 12 }}>
          Reopen Full-Time Stepper
        </button>
      </main>
    );
  }

  return (
    <FullTime
      home={start.home.name}
      away={start.away.name}
      score={[2, 1]}
      snapshot={snapshot}
      events={events}
      side={0}
      controls
      name={name}
      person={(id) => <span>{name(id)}</span>}
      stats={statsEl}
      talks={talks}
      onTalk={setTalks}
      whistle={whistle}
      onWhistle={setWhistle}
      onSnapshot={setSnapshot}
      onContinue={() => setFinished(true)}
      finishing={false}
      onClose={() => undefined}
      initialTunnel={tunnelEncounters}
    />
  );
}
