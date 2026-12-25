// The weekly recruitment meeting, the intel feed, and the shortlist with comparison.
import { useEffect, useState } from "react";
import { api, money, niceDate } from "../api";
import Modal from "../ui/Modal";
import type { Id } from "../types";
import type { ReportRow } from "../recruitment/types";
import { scoutApi } from "./api";
import type { CompareRow, Decision, IntelView, MeetingView, Row } from "./types";
import { Empty, Intro, Panel, PlainTable, RecBadge, RowTable, Stars, TagChips } from "./ui";
import { EntityLink } from "../ui/EntityCard";

/* ----------------------------------------------------------------- Meeting */

export function MeetingTab({ canAct, onOpen, onChange }: { canAct: boolean; onOpen: (id: Id) => void; onChange: () => void }) {
  const [m, setM] = useState<MeetingView | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = () => scoutApi.meeting().then(setM);
  useEffect(() => {
    load();
  }, []);
  const decide = (id: Id, d: Decision) =>
    scoutApi
      .decide(id, d)
      .then((t) => (setNote(t), load(), onChange()))
      .catch((e) => setError(String(e)));
  if (!m) return <p className="muted">Loading…</p>;
  const choices: [Decision, string, string][] = [
    ["shortlist", "Shortlist", "Add him to the shortlist"],
    ["more_checks", "More checks", "Send a scout to watch him again"],
    ["trial", "Trial", "Invite him for a week's trial"],
    ["ignore", "Not for us", "Drop him: the scouts stop reporting on him"],
  ];
  return (
    <>
      <Intro>
        Every week {m.chair} brings the best new finds to the table. For each one, decide: shortlist him, ask for more checks, invite him on trial, or drop him.
        Next meeting: {niceDate(m.next, false)}.
      </Intro>
      {note && <p className="sc-note">{note}</p>}
      {error && <p className="error small">{error}</p>}
      {m.delegated && <p className="muted small">You have handed this to {m.chair}: he decides on his own top picks and the rest wait for you.</p>}
      <Panel title={m.date ? `Meeting of ${niceDate(m.date, false)}` : "No meeting yet"}>
        {m.summary && <p>{m.summary}</p>}
        {m.items.length === 0 ? (
          <Empty>Nothing on the agenda this week.</Empty>
        ) : (
          <div className="sc-agenda">
            {m.items.map((it) => (
              <div key={it.row.player.id} className={`sc-item ${it.decision ? "done" : ""}`}>
                <div className="sc-item-main" onClick={() => onOpen(it.row.player.id)}>
                  <RecBadge rec={it.row.rec} label={it.row.rec_label} />
                  <div>
                    <strong><EntityLink kind="player" id={it.row.player.id}>{it.row.player.name}</EntityLink></strong>{" "}
                    <span className="muted small">
                      {it.row.player.position}, {it.row.player.age}, {it.row.player.club || "free agent"} · {money(it.row.player.value)}
                    </span>
                    <p className="small">{it.pitch}</p>
                    <span className="small">
                      Now <Stars half={it.row.current_stars} tip={it.row.by ? `${it.row.by}'s view` : undefined} /> Later{" "}
                      <Stars half={it.row.potential_stars} tip={it.row.by ? `${it.row.by}'s view` : undefined} />
                    </span>{" "}
                    <TagChips tags={it.row.tags} />
                  </div>
                </div>
                <div className="sc-item-actions">
                  {it.decision ? (
                    <span className="sc-tag good">{it.decision_label}</span>
                  ) : (
                    canAct &&
                    choices.map(([d, t, tip]) => (
                      <button
                        key={d}
                        className={`small ${d === "shortlist" ? "" : "secondary"}`}
                        data-tip={d === "trial" && !it.trial_ok ? "Not possible for him now" : tip}
                        disabled={d === "trial" && !it.trial_ok}
                        onClick={() => decide(it.row.player.id, d)}
                      >
                        {t}
                      </button>
                    ))
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </Panel>
      <div className="sc-grid">
        <Panel title="Past meetings">
          {m.minutes.length ? (
            <ul className="sc-stories">
              {m.minutes.map(([d, t], i) => (
                <li key={i}>
                  <span className="muted small">{niceDate(d, false)}</span> {t}
                </li>
              ))}
            </ul>
          ) : (
            <Empty>No minutes yet.</Empty>
          )}
        </Panel>
        <Panel title="Dropped players">
          {m.ignored.length ? (
            m.ignored.map(([id, name]) => (
              <div key={id} className="sc-bar-row">
                <span>{name}</span>
                {canAct && (
                  <button className="small secondary" onClick={() => scoutApi.unignore(id).then(load)}>
                    Bring back
                  </button>
                )}
              </div>
            ))
          ) : (
            <Empty>Nobody dropped.</Empty>
          )}
        </Panel>
      </div>
    </>
  );
}

/* ------------------------------------------------------------------- Intel */

export function IntelTab({ canAct, onOpen, onChange }: { canAct: boolean; onOpen: (id: Id) => void; onChange: () => void }) {
  const [items, setItems] = useState<IntelView[] | null>(null);
  const [radar, setRadar] = useState<ReportRow[] | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<"open" | "all">("all");
  const load = () => scoutApi.intel().then(setItems);
  useEffect(() => {
    load();
    scoutApi.radar().then(setRadar);
  }, []);
  const answer = (id: number, yes: boolean) =>
    scoutApi
      .intelAnswer(id, yes)
      .then((t) => (setNote(t), load(), onChange()))
      .catch((e) => setError(String(e)));
  if (!items) return <p className="muted">Loading…</p>;
  const shown = filter === "open" ? items.filter((i) => i.open) : items;
  return (
    <>
      <Intro
        action={
          <div className="sc-seg small">
            <button className={filter === "all" ? "active" : ""} onClick={() => setFilter("all")}>
              All
            </button>
            <button className={filter === "open" ? "active" : ""} onClick={() => setFilter("open")}>
              Needs an answer ({items.filter((i) => i.open).length})
            </button>
          </div>
        }
      >
        What the scouts hear: agents offering players, tips for sale (some are scams), press leaks that push prices up, rival clubs watching your targets, clues
        on Kickfeed and stories from the road.
      </Intro>
      {note && <p className="sc-note">{note}</p>}
      {error && <p className="error small">{error}</p>}
      <div className="sc-grid wide-left">
        <Panel title="Intel">
          {shown.length === 0 ? (
            <Empty>Nothing yet. Intel comes in during the week.</Empty>
          ) : (
            <div className="sc-feed">
              {shown.map((i) => (
                <article key={i.id} className={`sc-intel k-${i.kind} ${i.open ? "open" : ""} ${i.seen ? "" : "unseen"}`}>
                  <header>
                    <span className="sc-tag">{i.kind_label}</span>
                    <strong>{i.title}</strong>
                    <span className="spacer" />
                    <span className="muted small">{niceDate(i.date, false)}</span>
                  </header>
                  <p>{i.text}</p>
                  <footer>
                    <span className="muted small">From {i.from_name}</span>
                    {i.player !== null && i.player_name && (
                      <button className="link small" onClick={() => onOpen(i.player!)}>
                        Report on {i.player_name}
                      </button>
                    )}
                    <span className="spacer" />
                    {i.open && canAct && i.yes && (
                      <>
                        <button className="small" onClick={() => answer(i.id, true)}>
                          {i.yes}
                          {i.price > 0 ? ` (${money(i.price)})` : ""}
                        </button>
                        <button className="small secondary" onClick={() => answer(i.id, false)}>
                          {i.no ?? "No"}
                        </button>
                      </>
                    )}
                    {!i.open && i.outcome && <span className="small muted">{i.outcome}</span>}
                  </footer>
                </article>
              ))}
            </div>
          )}
        </Panel>
        <Panel title="Contract radar">
          <p className="muted small">Players your scouts know whose contracts end soon, or who are free now. Cheap if you move first.</p>
          {radar ? <PlainTable compact rows={radar.slice(0, 25)} onOpen={onOpen} /> : <p className="muted">Loading…</p>}
        </Panel>
      </div>
    </>
  );
}

/* --------------------------------------------------------------- Shortlist */

export function ShortlistTab({ canAct, onOpen, onChange }: { canAct: boolean; onOpen: (id: Id) => void; onChange: () => void }) {
  const [rows, setRows] = useState<Row[] | null>(null);
  const [sel, setSel] = useState<Id[]>([]);
  const [compare, setCompare] = useState(false);
  const load = () => scoutApi.shortlist().then(setRows);
  useEffect(() => {
    load();
  }, []);
  if (!rows) return <p className="muted">Loading…</p>;
  const toggle = (id: Id) => setSel((s) => (s.includes(id) ? s.filter((x) => x !== id) : s.length >= 3 ? s : [...s, id]));
  return (
    <>
      <Intro
        action={
          <button disabled={sel.length === 0} onClick={() => setCompare(true)}>
            Compare {sel.length > 0 ? `${sel.length} ` : ""}with my squad
          </button>
        }
      >
        Tick up to three players to compare them side by side with your own players in the same position.
      </Intro>
      <RowTable
        rows={rows}
        onOpen={onOpen}
        select={{ ids: sel, toggle }}
        extra={(r) =>
          canAct ? (
            <button className="secondary small" onClick={() => api.toggleShortlist(r.player.id).then(() => (load(), onChange()))}>
              Remove
            </button>
          ) : null
        }
      />
      {compare && <CompareDialog ids={sel} onClose={() => setCompare(false)} onOpen={onOpen} />}
    </>
  );
}

export function CompareDialog({ ids, onClose, onOpen }: { ids: Id[]; onClose: () => void; onOpen: (id: Id) => void }) {
  const [rows, setRows] = useState<CompareRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    scoutApi
      .compare(ids)
      .then(setRows)
      .catch((e) => setError(String(e)));
  }, [ids]);
  return (
    <Modal title="Compare with your squad" onClose={onClose} size="huge">
      {!rows ? (
        <p className="muted">{error ?? "Loading…"}</p>
      ) : (
        <div className="sc-compare-wrap">
          <table className="sc-compare">
            <thead>
              <tr>
                <th></th>
                {rows.map((r) => (
                  <th key={r.row.player.id} className={r.own ? "own" : "target"}>
                    <button className="link" onClick={() => onOpen(r.row.player.id)}>
                      {r.row.player.name}
                    </button>
                    <div className="muted small">{r.own ? "Your player" : (r.rec ?? "Target")}</div>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              <tr>
                <td>Position, age</td>
                {rows.map((r) => (
                  <td key={r.row.player.id}>
                    {r.row.player.position}, {r.row.player.age}
                  </td>
                ))}
              </tr>
              <tr>
                <td>Now</td>
                {rows.map((r) => (
                  <td key={r.row.player.id}>
                    <Stars half={r.row.current_stars} />
                  </td>
                ))}
              </tr>
              <tr>
                <td>Potential</td>
                {rows.map((r) => (
                  <td key={r.row.player.id}>
                    <Stars half={r.row.potential_stars} />
                  </td>
                ))}
              </tr>
              <tr>
                <td>Value</td>
                {rows.map((r) => (
                  <td key={r.row.player.id}>{money(r.row.player.value)}</td>
                ))}
              </tr>
              <tr>
                <td>Wage</td>
                {rows.map((r) => (
                  <td key={r.row.player.id}>{money(r.wage)}/wk</td>
                ))}
              </tr>
              <tr>
                <td>This season</td>
                {rows.map((r) => (
                  <td key={r.row.player.id} className="small">
                    {r.apps} apps, {r.goals} goals, {r.assists} assists
                  </td>
                ))}
              </tr>
              {(() => {
                const attrMaps = rows.map((r) => new Map(r.attributes.map(([k, v, sure]) => [k, [v, sure] as const])));
                const keys: string[] = [];
                const seen = new Set<string>();
                for (const r of rows) {
                  for (const [k] of r.attributes) {
                    if (!seen.has(k)) {
                      seen.add(k);
                      keys.push(k);
                    }
                  }
                }
                return keys.map((name) => {
                  const vals = attrMaps.map((m) => m.get(name)?.[0] ?? -1);
                  const best = Math.max(...vals);
                  return (
                    <tr key={name}>
                      <td>{name.charAt(0).toUpperCase() + name.slice(1).replace(/_/g, " ")}</td>
                      {rows.map((r, ri) => {
                        const hit = attrMaps[ri].get(name);
                        if (!hit) {
                          return (
                            <td key={r.row.player.id} className="muted">
                              –
                            </td>
                          );
                        }
                        const [v, sure] = hit;
                        return (
                          <td key={r.row.player.id} className={v === best && best >= 0 ? "best" : ""}>
                            <span className="sc-cmp-bar">
                              <span style={{ width: `${v}%` }} />
                            </span>
                            <span className={sure ? "" : "muted"}>{sure ? v : `~${v}`}</span>
                          </td>
                        );
                      })}
                    </tr>
                  );
                });
              })()}
            </tbody>
          </table>
          <p className="muted small">A ~ means the scouts are not sure yet: it is the middle of their range. The best value in each row is highlighted.</p>
        </div>
      )}
    </Modal>
  );
}
