import { useEffect, useMemo, useState } from "react";
import { api, label, money } from "../api";
import type { Id, PlayerProfile } from "../types";
import Modal from "./Modal";
import Face from "../components/Face";
import { ClubLink } from "./GameNav";
import { NationLink } from "../intl/NationLink";
import { recruitApi } from "../recruitment/api";
import { formatAttr, usePrefs } from "./prefs";

const RADAR_AXES: [string, (a: Record<string, number>) => number][] = [
  ["Pace", (a) => Math.round(((a.pace ?? 50) + (a.acceleration ?? 50)) / 2)],
  ["Shooting", (a) => Math.round(((a.finishing ?? 50) + (a.long_shots ?? 50) + (a.composure ?? 50)) / 3)],
  ["Passing", (a) => Math.round(((a.passing ?? 50) + (a.vision ?? 50) + (a.crossing ?? 50)) / 3)],
  ["Dribbling", (a) => Math.round(((a.dribbling ?? 50) + (a.first_touch ?? 50) + (a.flair ?? 50)) / 3)],
  ["Defending", (a) => Math.round(((a.tackling ?? 50) + (a.marking ?? 50) + (a.positioning ?? 50)) / 3)],
  ["Physical", (a) => Math.round(((a.stamina ?? 50) + (a.strength ?? 50) + (a.jumping ?? 50)) / 3)],
];

const COMPARE_ATTRS = [
  "pace",
  "acceleration",
  "stamina",
  "strength",
  "passing",
  "dribbling",
  "crossing",
  "finishing",
  "heading",
  "tackling",
  "marking",
  "vision",
  "decisions",
  "composure",
  "work_rate",
  "leadership",
  "reflexes",
  "handling",
];

function radarPolygon(vals: number[], cx: number, cy: number, r: number): string {
  return vals
    .map((v, i) => {
      const ang = -Math.PI / 2 + (i * 2 * Math.PI) / vals.length;
      const rad = (Math.max(5, Math.min(100, v)) / 100) * r;
      return `${(cx + Math.cos(ang) * rad).toFixed(1)},${(cy + Math.sin(ang) * rad).toFixed(1)}`;
    })
    .join(" ");
}

/** Side-by-side comparison of any two players with SVG radar & attribute deltas. */
export default function PlayerCompareDialog({
  playerAId,
  initialPlayerBId,
  onChangeB,
  onClose,
}: {
  playerAId: Id;
  initialPlayerBId?: Id | null;
  onChangeB?: (id: Id | null) => void;
  onClose: () => void;
}) {
  const [prefs] = usePrefs();
  const [a, setA] = useState<PlayerProfile | null>(null);
  const [b, setB] = useState<PlayerProfile | null>(null);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<{ id: Id; name: string; pos: string; club: string; age: number }[]>([]);
  const [searching, setSearching] = useState(false);

  useEffect(() => {
    api.playerProfile(playerAId).then(setA).catch(() => setA(null));
  }, [playerAId]);

  useEffect(() => {
    if (initialPlayerBId) {
      api.playerProfile(initialPlayerBId).then(setB).catch(() => setB(null));
    } else {
      setB(null);
    }
  }, [initialPlayerBId]);

  // Suggest same-position squadmates initially so comparison is 1 click away.
  useEffect(() => {
    if (!a) return;
    api
      .squad()
      .then((sq) => {
        const same = sq
          .filter((p) => p.id !== a.detail.player.id)
          .sort((x, y) => Number(y.position === a.detail.player.position) - Number(x.position === a.detail.player.position) || y.ability - x.ability)
          .slice(0, 8)
          .map((p) => ({ id: p.id, name: p.name, pos: p.position, club: "Your squad", age: p.age }));
        setResults(same);
      })
      .catch(() => {});
  }, [a]);

  const runSearch = async () => {
    const q = query.trim();
    if (!q) return;
    setSearching(true);
    try {
      const page = await recruitApi.searchPage({
        name: q,
        free_agents: false,
        listed_only: false,
        shortlist: false,
        include_own: true,
        paging: { page: 0, per_page: 12, sort: "ability", asc: false },
      });
      setResults(
        page.rows
          .filter((r) => r.player.id !== playerAId)
          .map((r) => ({
            id: r.player.id,
            name: r.player.name,
            pos: r.player.position,
            club: r.player.club ?? "Free agent",
            age: r.player.age,
          })),
      );
    } finally {
      setSearching(false);
    }
  };

  const pickB = (id: Id) => {
    onChangeB?.(id);
    api.playerProfile(id).then(setB).catch(() => {});
  };

  const aAttrs = useMemo(() => (a?.detail.player.attributes ?? {}) as unknown as Record<string, number>, [a]);
  const bAttrs = useMemo(() => (b?.detail.player.attributes ?? {}) as unknown as Record<string, number>, [b]);

  const aRadar = useMemo(() => RADAR_AXES.map(([, fn]) => fn(aAttrs)), [aAttrs]);
  const bRadar = useMemo(() => (b ? RADAR_AXES.map(([, fn]) => fn(bAttrs)) : []), [b, bAttrs]);

  return (
    <Modal title="Compare players" size="huge" onClose={onClose}>
      <div className="compare-head">
        <div className="compare-side">
          {a ? (
            <div className="row tight">
              <Face look={a.detail.player.appearance} size={54} />
              <div>
                <strong style={{ color: "var(--accent)" }}>
                  {a.detail.player.person.first_name} {a.detail.player.person.last_name}
                </strong>
                <div className="small muted">
                  <span className={`pos pos-${a.detail.player.position}`}>{a.detail.player.position}</span> · Age {a.detail.age} ·{" "}
                  <NationLink code={a.detail.player.person.nationality} name={a.detail.player.person.nationality} />
                </div>
                <div className="small muted">
                  {a.detail.club ? <ClubLink id={a.detail.club[0]} name={a.detail.club[1]} /> : "Free agent"} ·{" "}
                  {money(a.detail.player.value)}
                </div>
              </div>
            </div>
          ) : (
            <p className="muted">Loading player…</p>
          )}
        </div>

        <div className="compare-side">
          {b ? (
            <div className="row tight spread">
              <div className="row tight">
                <Face look={b.detail.player.appearance} size={54} />
                <div>
                  <strong style={{ color: "#e67e22" }}>
                    {b.detail.player.person.first_name} {b.detail.player.person.last_name}
                  </strong>
                  <div className="small muted">
                    <span className={`pos pos-${b.detail.player.position}`}>{b.detail.player.position}</span> · Age {b.detail.age} ·{" "}
                    <NationLink code={b.detail.player.person.nationality} name={b.detail.player.person.nationality} />
                  </div>
                  <div className="small muted">
                    {b.detail.club ? <ClubLink id={b.detail.club[0]} name={b.detail.club[1]} /> : "Free agent"} ·{" "}
                    {money(b.detail.player.value)}
                  </div>
                </div>
              </div>
              <button
                className="secondary small"
                onClick={() => {
                  setB(null);
                  onChangeB?.(null);
                }}
              >
                Change
              </button>
            </div>
          ) : (
            <div>
              <div className="row tight">
                <input
                  placeholder="Search any player to compare…"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && runSearch()}
                  style={{ flex: 1 }}
                />
                <button className="secondary small" onClick={runSearch} disabled={searching}>
                  {searching ? "…" : "Find"}
                </button>
              </div>
              <div className="compare-picks">
                {results.map((r) => (
                  <button key={r.id} className="suggestion-chip" onClick={() => pickB(r.id)}>
                    <span className={`pos pos-${r.pos}`}>{r.pos}</span> <strong>{r.name}</strong>{" "}
                    <span className="muted">({r.age}, {r.club})</span>
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>

      {a && b && (
        <div className="compare-body">
          <div className="compare-radar-wrap">
            <svg viewBox="0 0 280 260" width="280" height="260" role="img" aria-label="Attribute comparison radar">
              {[25, 50, 75, 100].map((lvl) => (
                <polygon
                  key={lvl}
                  points={radarPolygon(RADAR_AXES.map(() => lvl), 140, 130, 92)}
                  fill="none"
                  stroke="var(--border)"
                  strokeWidth={lvl === 100 ? 1.5 : 0.8}
                />
              ))}
              {RADAR_AXES.map(([lbl], i) => {
                const ang = -Math.PI / 2 + (i * 2 * Math.PI) / RADAR_AXES.length;
                const x2 = 140 + Math.cos(ang) * 92;
                const y2 = 130 + Math.sin(ang) * 92;
                const lx = 140 + Math.cos(ang) * 112;
                const ly = 130 + Math.sin(ang) * 112;
                return (
                  <g key={lbl}>
                    <line x1="140" y1="130" x2={x2} y2={y2} stroke="var(--border)" strokeWidth="0.8" />
                    <text x={lx} y={ly} textAnchor="middle" dominantBaseline="central" fontSize="11" fill="var(--muted)">
                      {lbl}
                    </text>
                  </g>
                );
              })}
              <polygon points={radarPolygon(aRadar, 140, 130, 92)} fill="color-mix(in srgb, var(--accent) 28%, transparent)" stroke="var(--accent)" strokeWidth="2.2" />
              <polygon points={radarPolygon(bRadar, 140, 130, 92)} fill="rgba(230, 126, 34, 0.25)" stroke="#e67e22" strokeWidth="2.2" />
            </svg>
            <div className="small muted" style={{ textAlign: "center" }}>
              <span style={{ color: "var(--accent)", fontWeight: 700 }}>■</span> {a.detail.player.person.last_name} vs.{" "}
              <span style={{ color: "#e67e22", fontWeight: 700 }}>■</span> {b.detail.player.person.last_name}
            </div>
          </div>

          <div className="table-scroll" style={{ flex: 1 }}>
            <table className="league compact">
              <thead>
                <tr>
                  <th>Attribute</th>
                  <th className="num">{a.detail.player.person.last_name}</th>
                  <th className="num">Diff</th>
                  <th className="num">{b.detail.player.person.last_name}</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td><strong>Overall ability</strong></td>
                  <td className="num strong">{a.detail.player.ability}</td>
                  <td className={`num ${a.detail.player.ability >= b.detail.player.ability ? "positive" : "negative"}`}>
                    {a.detail.player.ability - b.detail.player.ability > 0 ? `+${a.detail.player.ability - b.detail.player.ability}` : a.detail.player.ability - b.detail.player.ability}
                  </td>
                  <td className="num strong">{b.detail.player.ability}</td>
                </tr>
                <tr>
                  <td>Height / Foot</td>
                  <td className="num">{a.detail.player.appearance.height_cm} cm · {a.detail.player.foot}</td>
                  <td className="num muted">—</td>
                  <td className="num">{b.detail.player.appearance.height_cm} cm · {b.detail.player.foot}</td>
                </tr>
                {COMPARE_ATTRS.map((k) => {
                  const va = formatAttr(aAttrs[k] ?? 0, prefs.attrScale);
                  const vb = formatAttr(bAttrs[k] ?? 0, prefs.attrScale);
                  const diff = va - vb;
                  return (
                    <tr key={k}>
                      <td>{label(k)}</td>
                      <td className={`num ${diff > 0 ? "strong" : ""}`}>{va}</td>
                      <td className={`num small ${diff > 0 ? "positive" : diff < 0 ? "negative" : "muted"}`}>
                        {diff > 0 ? `+${diff}` : diff === 0 ? "—" : diff}
                      </td>
                      <td className={`num ${diff < 0 ? "strong" : ""}`}>{vb}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </Modal>
  );
}
