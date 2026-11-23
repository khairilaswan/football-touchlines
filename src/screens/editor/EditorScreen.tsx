import { useCallback, useEffect, useMemo, useState } from "react";
import { api, label } from "../../api";
import type { Cell, EditorInfo, Grid, Id, Issue, MergeMode, Table } from "../../types";

const PAGE = 100;

const DEFAULTS: Record<Table, string[]> = {
  clubs: ["name", "short_name", "town", "tier", "competition_id", "reputation", "fan_base", "finances.balance", "finances.wage_budget_weekly", "finances.transfer_budget"],
  players: ["person.first_name", "person.last_name", "person.nationality", "person.birth_date", "club_id", "position", "ability", "hidden.potential", "value", "contract.wage_weekly", "contract.expires"],
  staff: ["person.first_name", "person.last_name", "role", "club_id", "reputation", "preferred_formation", "preferred_style"],
  stadiums: ["name", "town", "capacity", "pitch_length_m", "pitch_width_m", "surface", "covered_pct", "opened"],
  competitions: ["name", "short_name", "kind", "tier", "size", "auto_promotion", "relegation", "playoff_places", "format"],
  owners: ["person.first_name", "person.last_name", "kind", "wealth", "ambition", "patience", "involvement"],
  referees: ["person.first_name", "person.last_name", "top_tier", "accuracy", "strictness", "consistency"],
  agents: ["person.first_name", "person.last_name", "agency_id", "negotiation", "greed", "network", "honesty"],
  agencies: ["name", "reputation"],
  media_outlets: ["name", "reach", "medium", "sensationalism", "region"],
  journalists: ["person.first_name", "person.last_name", "outlet_id", "credibility", "contacts", "writing", "beat"],
  nations: ["code", "name", "association", "continent", "reputation", "ranking", "youth_rating", "development", "economy", "dual_nationality", "naturalisation_years"],
  regions: ["name", "nation"],
  cities: ["name", "nation", "region_id", "population_k", "climate", "attraction", "cost_of_living", "latitude", "longitude"],
  associations: ["name", "short_name", "kind", "nation", "president", "reputation", "resources", "development_funding"],
};

const NAMES: Record<Table, string> = {
  clubs: "Clubs",
  players: "Players",
  staff: "Staff",
  stadiums: "Stadiums",
  competitions: "Competitions",
  owners: "Owners",
  referees: "Referees",
  agents: "Agents",
  agencies: "Agencies",
  media_outlets: "Media outlets",
  journalists: "Journalists",
  nations: "Nations",
  regions: "Regions",
  cities: "Cities",
  associations: "Associations",
};

function show(c: Cell): string {
  if (c === null || c === undefined) return "";
  if (typeof c === "object") return JSON.stringify(c);
  return String(c);
}

function colLabel(path: string) {
  const parts = path.split(".");
  const last = parts[parts.length - 1];
  const pre = parts.length > 1 && !["person", "finances"].includes(parts[0]) ? `${label(parts[0])}: ` : "";
  return pre + label(last);
}

function flatten(v: unknown, prefix = "", out: [string, Cell][] = []): [string, Cell][] {
  if (v !== null && typeof v === "object" && !Array.isArray(v)) {
    for (const [k, x] of Object.entries(v as Record<string, unknown>)) flatten(x, prefix ? `${prefix}.${k}` : k, out);
  } else out.push([prefix, v as Cell]);
  return out;
}

export default function EditorScreen({ inCareer = false, onChange }: { inCareer?: boolean; onChange?: () => void }) {
  const [info, setInfo] = useState<EditorInfo | null>(null);
  const [table, setTable] = useState<Table>("clubs");
  const [columns, setColumns] = useState<string[]>(DEFAULTS.clubs);
  const [allColumns, setAllColumns] = useState<string[]>([]);
  const [filter, setFilter] = useState("");
  const [page, setPage] = useState(0);
  const [grid, setGrid] = useState<Grid | null>(null);
  const [editing, setEditing] = useState<{ id: Id; col: string; value: string } | null>(null);
  const [record, setRecord] = useState<Id | null>(null);
  const [picking, setPicking] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [dirty, setDirty] = useState(false);
  const [report, setReport] = useState<Issue[] | null>(null);
  const [mergeMode, setMergeMode] = useState<MergeMode>("merge");

  const loadInfo = useCallback(() => api.editorInfo().then(setInfo).catch((e) => setError(String(e))), []);
  useEffect(() => {
    loadInfo();
  }, [loadInfo]);

  const cols = useMemo(() => ["id", ...columns.filter((c) => c !== "id")], [columns]);
  const loadGrid = useCallback(() => {
    api
      .editorGrid(table, cols, filter || null, page * PAGE, PAGE)
      .then(setGrid)
      .catch((e) => setError(String(e)));
  }, [table, cols, filter, page]);
  useEffect(() => {
    loadGrid();
  }, [loadGrid]);

  const pickTable = (t: Table) => {
    setTable(t);
    setColumns(DEFAULTS[t]);
    setPage(0);
    setFilter("");
    setRecord(null);
    setPicking(false);
    setGrid(null);
    api.editorColumns(t).then(setAllColumns);
  };
  useEffect(() => {
    api.editorColumns("clubs").then(setAllColumns);
  }, []);

  const changed = (msg: string, warn: string[] = []) => {
    setMessage(msg);
    setWarnings(warn);
    setError(null);
    setDirty(true);
    loadGrid();
    loadInfo();
    if (report) api.editorReport().then(setReport);
    onChange?.();
  };

  const commit = async () => {
    if (!editing) return;
    const e = editing;
    setEditing(null);
    try {
      const r = await api.editorUpdate(table, e.id, [[e.col, e.value]]);
      changed(`Saved ${colLabel(e.col).toLowerCase()} for record ${e.id}.`, r.warnings);
    } catch (err) {
      setError(String(err));
    }
  };

  const run = async (task: () => Promise<string | null | void>, done?: string) => {
    setError(null);
    try {
      const out = await task();
      changed(done ?? (typeof out === "string" ? out : "Done."));
    } catch (err) {
      setError(String(err));
    }
  };

  const save = () =>
    run(async () => {
      await api.editorSave();
      setDirty(false);
      return "Changes saved to the save file.";
    });

  const pages = grid ? Math.max(1, Math.ceil(grid.total / PAGE)) : 1;

  return (
    <div className="editor">
      <header className="page-head spread">
        <h1>Database editor</h1>
        <div className="row tight">
          {info?.edited && <span className="tag warn">{inCareer ? "Editor used in this career" : "Edited world"}</span>}
          <button onClick={save} disabled={!dirty}>
            {dirty ? "Save changes" : "Saved"}
          </button>
        </div>
      </header>
      {inCareer && (
        <p className="muted small">
          Changes made during a career mark the save as edited. League membership cannot change mid-career.
        </p>
      )}
      <div className="editor-body">
        <nav className="editor-tables">
          {(info?.tables ?? []).map(([t, n]) => (
            <button key={t} className={`nav ${t === table ? "active" : ""}`} onClick={() => pickTable(t)}>
              <span>{NAMES[t]}</span>
              <small className="muted">{n.toLocaleString()}</small>
            </button>
          ))}
          <div className="editor-io">
            <button className="secondary" onClick={() => run(() => api.exportPack(null).then((p) => (p ? `World pack saved to ${p}` : "Export cancelled.")))}>
              Export world (JSON)
            </button>
            <button
              className="secondary"
              onClick={() => run(() => api.exportPack(table).then((p) => (p ? `${NAMES[table]} saved to ${p}` : "Export cancelled.")))}
            >
              Export {NAMES[table].toLowerCase()} (CSV)
            </button>
            <button
              className="secondary"
              onClick={() =>
                run(() =>
                  api.importCsv(table).then((r) =>
                    r
                      ? `Imported: ${r.updated} changed, ${r.unchanged} unchanged${r.errors.length ? `, ${r.errors.length} rejected (${r.errors.slice(0, 3).join("; ")})` : ""}.`
                      : "Import cancelled.",
                  ),
                )
              }
            >
              Import {NAMES[table].toLowerCase()} (CSV)
            </button>
            {!inCareer && (
              <div className="row tight" title="Bring records from a world pack into this world. Records are matched by id.">
                <select value={mergeMode} onChange={(e) => setMergeMode(e.target.value as MergeMode)}>
                  <option value="merge">Merge: update and add</option>
                  <option value="add_only">Add new records only</option>
                  <option value="replace">Replace the whole world</option>
                </select>
                <button
                  className="secondary"
                  onClick={() =>
                    run(() =>
                      api.mergePack(mergeMode).then((r) => {
                        if (!r) return "Merge cancelled.";
                        const sum = (xs: [Table, number][]) => xs.reduce((a, [, n]) => a + n, 0);
                        return `Pack merged: ${sum(r.added)} added, ${sum(r.updated)} updated, ${sum(r.skipped)} kept as they were${r.problems.length ? `; ${r.problems.length} problems to check` : ""}.`;
                      }),
                    )
                  }
                >
                  Merge world pack
                </button>
              </div>
            )}
          </div>
          {info && (
            <details className="problems">
              <summary className={info.problems.length ? "negative" : ""}>
                {info.problems.length ? `${info.problems.length} problem${info.problems.length === 1 ? "" : "s"}` : "No problems found"}
              </summary>
              <ul className="small">
                {info.problems.slice(0, 40).map((p, i) => (
                  <li key={i}>{p}</li>
                ))}
              </ul>
            </details>
          )}
          <details
            className="problems"
            onToggle={(e) => {
              if ((e.target as HTMLDetailsElement).open && !report) api.editorReport().then(setReport).catch((err) => setError(String(err)));
            }}
          >
            <summary>Validation report</summary>
            {!report ? (
              <p className="muted small">Checking…</p>
            ) : report.length === 0 ? (
              <p className="muted small">Everything checks out.</p>
            ) : (
              <ul className="small">
                {report.slice(0, 200).map((r, i) => (
                  <li key={i}>
                    <span className={`tag ${r.severity === "error" ? "negative" : "warn"}`}>{r.severity === "error" ? "Error" : "Warning"}</span>{" "}
                    {r.table ? (
                      <button className="link" onClick={() => pickTable(r.table as Table)}>
                        {NAMES[r.table]}
                      </button>
                    ) : null}{" "}
                    {r.message}
                  </li>
                ))}
              </ul>
            )}
          </details>
        </nav>

        <section className="editor-main">
          <div className="row wrap tight">
            <input
              placeholder={`Filter ${NAMES[table].toLowerCase()}`}
              value={filter}
              onChange={(e) => {
                setFilter(e.target.value);
                setPage(0);
              }}
            />
            <button className="secondary" onClick={() => setPicking((p) => !p)}>
              Columns
            </button>
            <span className="muted small">
              {grid ? `${grid.total.toLocaleString()} records` : "Loading…"} · double-click a cell to edit
            </span>
            <span className="spacer" />
            <button className="secondary" disabled={page === 0} onClick={() => setPage(page - 1)}>
              ‹
            </button>
            <span className="small">
              {page + 1} / {pages}
            </span>
            <button className="secondary" disabled={page + 1 >= pages} onClick={() => setPage(page + 1)}>
              ›
            </button>
          </div>
          {picking && (
            <div className="column-picker">
              {allColumns
                .filter((c) => c !== "id")
                .map((c) => (
                  <label key={c} className="check small">
                    <input
                      type="checkbox"
                      checked={columns.includes(c)}
                      onChange={(e) => setColumns(e.target.checked ? [...columns, c] : columns.filter((x) => x !== c))}
                    />
                    {c}
                  </label>
                ))}
            </div>
          )}
          {message && <p className="small good">{message}</p>}
          {warnings.length > 0 && (
            <ul className="small warn-list">
              {warnings.slice(0, 5).map((w, i) => (
                <li key={i}>{w}</li>
              ))}
            </ul>
          )}
          {error && <p className="error small">{error}</p>}
          <div className="grid-wrap">
            <table className="grid">
              <thead>
                <tr>
                  {cols.map((c) => (
                    <th key={c} title={c}>
                      {c === "id" ? "Id" : colLabel(c)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {grid?.rows.map((row) => {
                  const id = row[0] as number;
                  return (
                    <tr key={id} className={record === id ? "highlight" : ""}>
                      {row.map((cell, i) => {
                        const col = cols[i];
                        if (i === 0)
                          return (
                            <td key={col}>
                              <button className="link" onClick={() => setRecord(id)}>
                                {id}
                              </button>
                            </td>
                          );
                        const isEditing = editing && editing.id === id && editing.col === col;
                        return (
                          <td
                            key={col}
                            className={typeof cell === "number" ? "num" : ""}
                            onDoubleClick={() => setEditing({ id, col, value: show(cell) })}
                          >
                            {isEditing ? (
                              <input
                                autoFocus
                                value={editing.value}
                                onChange={(e) => setEditing({ ...editing, value: e.target.value })}
                                onKeyDown={(e) => {
                                  if (e.key === "Enter") commit();
                                  if (e.key === "Escape") setEditing(null);
                                }}
                                onBlur={commit}
                              />
                            ) : (
                              <span className="cell">{show(cell)}</span>
                            )}
                          </td>
                        );
                      })}
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>
      </div>
      {record !== null && (
        <RecordForm
          table={table}
          id={record}
          inCareer={inCareer}
          onClose={() => setRecord(null)}
          onSaved={(msg, warn) => changed(msg, warn)}
          onAction={(action, done) => run(() => api.editorGenerate(action, record), done)}
          onError={setError}
        />
      )}
    </div>
  );
}

function RecordForm({
  table,
  id,
  inCareer,
  onClose,
  onSaved,
  onAction,
  onError,
}: {
  table: Table;
  id: Id;
  inCareer: boolean;
  onClose: () => void;
  onSaved: (msg: string, warnings: string[]) => void;
  onAction: (action: string, done?: string) => void;
  onError: (e: string) => void;
}) {
  const [fields, setFields] = useState<[string, Cell][]>([]);
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [title, setTitle] = useState("");
  const load = useCallback(
    () =>
      api.editorRecord(table, id).then((r) => {
        setFields(flatten(r));
        setEdits({});
        const person = r.person as Record<string, string> | undefined;
        setTitle(typeof r.name === "string" ? r.name : person ? `${person.first_name} ${person.last_name}` : `${table} ${id}`);
      }),
    [table, id],
  );
  useEffect(() => {
    load().catch((e) => onError(String(e)));
  }, [load, onError]);

  const save = async () => {
    try {
      const changes = Object.entries(edits) as [string, Cell][];
      const r = await api.editorUpdate(table, id, changes);
      onSaved(`Saved ${changes.length} change${changes.length === 1 ? "" : "s"} to ${title}.`, r.warnings);
      await load();
    } catch (e) {
      onError(String(e));
    }
  };

  const groups = useMemo(() => {
    const g = new Map<string, [string, Cell][]>();
    for (const f of fields) {
      const head = f[0].includes(".") ? f[0].split(".")[0] : "";
      if (!g.has(head)) g.set(head, []);
      g.get(head)!.push(f);
    }
    return [...g.entries()];
  }, [fields]);

  return (
    <div className="drawer-backdrop" onClick={onClose}>
      <aside className="drawer wide" onClick={(e) => e.stopPropagation()}>
        <button className="close" onClick={onClose} aria-label="Close">
          ×
        </button>
        <h2>{title}</h2>
        <div className="row wrap tight">
          <button onClick={save} disabled={Object.keys(edits).length === 0}>
            Save {Object.keys(edits).length || ""} changes
          </button>
          {table === "players" && (
            <>
              <button className="secondary" onClick={() => onAction("player_like")}>
                New player like this
              </button>
              <button
                className="secondary danger"
                onClick={() => {
                  onAction("delete_player", "Player deleted.");
                  onClose();
                }}
              >
                Delete player
              </button>
            </>
          )}
          {table === "clubs" && (
            <>
              <button className="secondary" onClick={() => onAction("regenerate_squad")}>
                Regenerate squad
              </button>
              {!inCareer && (
                <button
                  className="secondary danger"
                  onClick={() => {
                    onAction("delete_club");
                    onClose();
                  }}
                >
                  Delete club
                </button>
              )}
            </>
          )}
          {table === "competitions" && !inCareer && (
            <button className="secondary" onClick={() => onAction("fill_league")}>
              Fill this league
            </button>
          )}
        </div>
        {groups.map(([head, list]) => (
          <section key={head || "main"}>
            {head && <h3>{label(head)}</h3>}
            <div className="form-grid">
              {list.map(([path, value]) => (
                <label key={path} className="field">
                  <span>{label(path.split(".").pop()!)}</span>
                  <input
                    disabled={path === "id"}
                    value={edits[path] ?? show(value)}
                    className={path in edits ? "changed" : ""}
                    onChange={(e) => setEdits({ ...edits, [path]: e.target.value })}
                  />
                </label>
              ))}
            </div>
          </section>
        ))}
      </aside>
    </div>
  );
}
