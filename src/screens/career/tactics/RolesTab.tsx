import { useMemo, useState } from "react";
import type { Catalogue, FitCandidate, Id, Position, RoleEntry, SquadRow, TacticView } from "../../../types";
import { Familiarity, FitDots, fitWord } from "./controls";

type Sub = "fit" | "guide";

/** The groups the role guide lists roles under, in pitch order. */
const LINES: [string, Position[]][] = [
  ["Goalkeepers", ["GK"]],
  ["Centre-backs", ["CB"]],
  ["Full-backs and wing-backs", ["LB", "RB"]],
  ["Defensive midfield", ["DM"]],
  ["Central midfield", ["CM"]],
  ["Attacking midfield", ["AM"]],
  ["Wide players", ["LW", "RW"]],
  ["Forwards", ["ST"]],
];

const PHASE: Record<string, string> = { both: "With and without the ball", in_possession: "With the ball", out_of_possession: "Without the ball" };

const attr = (k: string) => k.replace(/_/g, " ").replace("gk ", "");

/**
 * Roles and fit: the squad fit check (who suits each spot, weak spots,
 * likes and dislikes) and a guide to every role with its movement and the
 * squad's best players for it.
 */
export default function RolesTab({
  view,
  catalogue,
  squad,
  onPlayer,
  onSelectSlot,
}: {
  view: TacticView;
  catalogue: Catalogue;
  squad: SquadRow[];
  onPlayer?: (id: Id) => void;
  /** Open a spot on the shape board. */
  onSelectSlot: (k: number) => void;
}) {
  const [sub, setSub] = useState<Sub>("fit");
  const [query, setQuery] = useState("");
  const [line, setLine] = useState<string>("all");
  const [open, setOpen] = useState<string | null>(null);
  const roleName = (r: string) => catalogue.roles.find((x) => x.role === r)?.name ?? r;
  const byId = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);
  const weak = view.fit.filter((f) => f.warning);
  const avg = view.fit.length ? Math.round(view.fit.reduce((s, f) => s + (f.current?.fit ?? 0), 0) / view.fit.length) : 0;
  const goodLinks = view.chemistry.filter((l) => l.good).length;
  const badLinks = view.chemistry.length - goodLinks;

  const chip = (c: FitCandidate, current: boolean) => (
    <button key={c.id} className={`fit-chip ${current ? "current" : ""} ${c.available ? "" : "unavailable"}`} onClick={() => onPlayer?.(c.id)} data-tip={`${c.name}: role fit ${c.fit} (${fitWord(c.fit)}), knows the role ${Math.round(c.familiarity * 100)}%${c.likes ? "\nLikes this role" : ""}${c.dislikes ? "\nDislikes this role" : ""}${c.available ? "" : "\nUnavailable"}`}>
      <span className="fit-num" data-band={c.fit >= 75 ? "a" : c.fit >= 65 ? "b" : c.fit >= 55 ? "c" : "d"}>{c.fit}</span>
      <span className="fit-name">{c.name.split(" ").slice(-1)[0]}</span>
      {c.likes && <span className="pref like" aria-label="Likes this role">♥</span>}
      {c.dislikes && <span className="pref dislike" aria-label="Dislikes this role">✕</span>}
    </button>
  );

  const roles = catalogue.roles.filter((r) => {
    const q = query.trim().toLowerCase();
    const inLine = line === "all" || LINES.find(([n]) => n === line)?.[1].some((p) => r.positions.includes(p));
    return inLine && (!q || r.name.toLowerCase().includes(q) || r.description.toLowerCase().includes(q) || r.movement.toLowerCase().includes(q));
  });
  const grouped = LINES.map(([n, ps]) => [n, roles.filter((r) => ps.some((p) => r.positions.includes(p)) && LINES.find(([, q]) => q.some((p) => r.positions.includes(p)))?.[0] === n)] as [string, RoleEntry[]]).filter(([, rs]) => rs.length);
  const best = (r: RoleEntry) =>
    squad
      .filter((p) => !p.loaned_to && (r.positions.includes("GK") ? p.position === "GK" : p.position !== "GK"))
      .map((p) => ({ p, fit: view.role_ratings[p.id]?.[r.role] ?? 0 }))
      .sort((a, b) => b.fit - a.fit)
      .slice(0, 3);

  return (
    <div className="roles-tab">
      <div className="row tight spread roles-tab-head">
        <span className="seg">
          <button className={sub === "fit" ? "on" : ""} onClick={() => setSub("fit")} data-tip="Who suits each spot in this tactic, and where it is weak">
            Squad fit
          </button>
          <button className={sub === "guide" ? "on" : ""} onClick={() => setSub("guide")} data-tip="Every role, what it does on the pitch and who in the squad suits it">
            Role guide
          </button>
        </span>
        {sub === "guide" && (
          <span className="row tight">
            <select aria-label="Position group" value={line} onChange={(e) => setLine(e.target.value)}>
              <option value="all">All positions</option>
              {LINES.map(([n]) => (
                <option key={n}>{n}</option>
              ))}
            </select>
            <input type="search" placeholder="Search roles" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Search roles" />
          </span>
        )}
      </div>

      {sub === "fit" && (
        <>
          <div className="fit-summary">
            <div className="fit-stat" data-tip="Average role fit of the eleven in this tactic">
              <small>Average fit</small>
              <strong>{avg}</strong>
              <span className="muted small">{fitWord(avg)}</span>
            </div>
            <div className={`fit-stat ${weak.length ? "warn" : "ok"}`}>
              <small>Spots to look at</small>
              <strong>{weak.length}</strong>
              <span className="muted small">{weak.length ? "see the notes below" : "all covered"}</span>
            </div>
            <div className="fit-stat" data-tip="Role pairs that work well together, and pairs that clash">
              <small>Role chemistry</small>
              <strong>
                <span className="good-text">{goodLinks}</span> / <span className="bad-text">{badLinks}</span>
              </strong>
              <span className="muted small">good pairs / clashes</span>
            </div>
            <div className="fit-stat" data-tip="Instructions some players will not follow, because of who they are">
              <small>Instructions ignored</small>
              <strong>{view.objections.filter((o) => !o.follows).length}</strong>
              <span className="muted small">{view.objections.some((o) => !o.follows) ? "on the board's notes" : "none"}</span>
            </div>
          </div>
          <section className="card">
            <table className="fit-table">
              <thead>
                <tr>
                  <th>Spot</th>
                  <th>Roles</th>
                  <th>In the team</th>
                  <th>Best fits in the squad</th>
                  <th>Note</th>
                </tr>
              </thead>
              <tbody>
                {view.fit.map((f) => {
                  const pos = view.slots[f.slot]?.position;
                  return (
                    <tr key={f.slot} className={f.warning ? "weak" : ""}>
                      <td>
                        <button className="link-button" onClick={() => onSelectSlot(f.slot)} data-tip="Open this spot on the shape board">
                          <span className={`pos pos-${pos}`}>{pos}</span>
                        </button>
                      </td>
                      <td>
                        <strong>{roleName(f.role)}</strong>
                        {f.oop_role !== f.role && <div className="muted small">{roleName(f.oop_role)} without the ball</div>}
                      </td>
                      <td>
                        {f.current ? (
                          <div className="fit-current">
                            {chip(f.current, true)}
                            <FitDots rating={f.current.fit} />
                            <Familiarity value={f.current.familiarity} label="Knows the roles" />
                          </div>
                        ) : (
                          <span className="muted">Nobody</span>
                        )}
                      </td>
                      <td>
                        <div className="fit-chips">{f.best.map((c) => chip(c, c.id === f.current?.id))}</div>
                      </td>
                      <td className="small">{f.warning ? <span className="fit-warning">{f.warning}</span> : <span className="good-text">Good</span>}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            <p className="muted small">
              Fit is how well a player's attributes suit the roles, from 1 to 100. ♥ marks a role the player likes and ✕ one he dislikes: playing him in a role he dislikes costs happiness. Players learn a new role by playing it, faster when they
              are bright.
            </p>
          </section>
        </>
      )}

      {sub === "guide" && (
        <div className="role-guide">
          {grouped.length === 0 && <p className="muted">No role matches the search.</p>}
          {grouped.map(([n, rs]) => (
            <section key={n} className="card">
              <h3>{n}</h3>
              <div className="role-cards">
                {rs.map((r) => {
                  const top = best(r);
                  const isOpen = open === r.role;
                  return (
                    <article key={r.role} className={`role-card ${isOpen ? "open" : ""}`}>
                      <button className="role-card-head" onClick={() => setOpen(isOpen ? null : r.role)} aria-expanded={isOpen}>
                        <span className="role-card-title">
                          <strong>{r.name}</strong>
                          <span className={`phase-tag ${r.phase}`}>{PHASE[r.phase]}</span>
                        </span>
                        <span className="role-card-desc">{r.description}</span>
                      </button>
                      {isOpen && (
                        <div className="role-card-body">
                          <p>
                            <strong>On the pitch:</strong> {r.movement}
                          </p>
                          <p className="muted small">
                            Plays at:{" "}
                            {r.positions.map((p) => (
                              <span key={p} className={`pos pos-${p}`}>
                                {p}
                              </span>
                            ))}
                          </p>
                          <div className="key-attrs">
                            {r.key.map((k, i) => (
                              <span key={k} className={`key-attr ${i < 2 ? "main" : ""}`}>
                                {attr(k)}
                              </span>
                            ))}
                          </div>
                          <div className="role-best">
                            <small className="muted">Best in your squad</small>
                            {top.map(({ p, fit }) => (
                              <button key={p.id} className="fit-chip" onClick={() => onPlayer?.(p.id)}>
                                <span className="fit-num" data-band={fit >= 75 ? "a" : fit >= 65 ? "b" : fit >= 55 ? "c" : "d"}>
                                  {fit}
                                </span>
                                <span className="fit-name">{byId.get(p.id)?.name ?? p.name}</span>
                                {view.likes[p.id]?.includes(r.role) && <span className="pref like">♥</span>}
                                {view.dislikes[p.id]?.includes(r.role) && <span className="pref dislike">✕</span>}
                              </button>
                            ))}
                          </div>
                        </div>
                      )}
                    </article>
                  );
                })}
              </div>
            </section>
          ))}
        </div>
      )}
    </div>
  );
}
