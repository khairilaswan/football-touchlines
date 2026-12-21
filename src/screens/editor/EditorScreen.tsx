import { useCallback, useEffect, useMemo, useState } from "react";
import { api, label } from "../../api";
import type { Cell, EditorInfo, Grid, Id, Issue, MergeMode, Table } from "../../types";
import Face, { BUILDS, HAIR_COLOURS, HAIR_STYLES, SKIN_TONES, lookFromSeed, type FaceLook } from "../../components/Face";
import Kit, { type KitPattern } from "../../components/Kit";
import Crest from "../../components/Crest";
import { studioApi } from "../../studio/api";
import { refreshArt, useStudioArt } from "../../studio/art";
import type { Target } from "../../studio/types";

const PAGE = 100;

const KIT_PATTERNS: KitPattern[] = ["plain", "stripes", "hoops", "halves", "sash", "chevron", "pinstripes", "contrast_sleeves"];

const SINGULAR: Record<Table, string> = {
  clubs: "Club",
  players: "Player",
  staff: "Staff",
  stadiums: "Stadium",
  competitions: "Competition",
  owners: "Owner",
  referees: "Referee",
  agents: "Agent",
  agencies: "Agency",
  media_outlets: "Media outlet",
  journalists: "Journalist",
  nations: "Nation",
  regions: "Region",
  cities: "City",
  associations: "Association",
};

const PERSON_TARGET: Partial<Record<Table, "player" | "staff" | "owner" | "referee" | "agent" | "journalist">> = {
  players: "player",
  staff: "staff",
  owners: "owner",
  referees: "referee",
  agents: "agent",
  journalists: "journalist",
};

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
  const [sortBy, setSortBy] = useState<string | null>(null);
  const [sortDesc, setSortDesc] = useState(false);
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
      .editorGrid(table, cols, filter || null, page * PAGE, PAGE, sortBy, sortDesc)
      .then(setGrid)
      .catch((e) => setError(String(e)));
  }, [table, cols, filter, page, sortBy, sortDesc]);
  useEffect(() => {
    loadGrid();
  }, [loadGrid]);

  const pickTable = (t: Table) => {
    setTable(t);
    setColumns(DEFAULTS[t]);
    setPage(0);
    setSortBy(null);
    setSortDesc(false);
    setFilter("");
    setRecord(null);
    setPicking(false);
    setGrid(null);
    api.editorColumns(t).then(setAllColumns);
  };
  useEffect(() => {
    api.editorColumns("clubs").then(setAllColumns);
  }, []);

  const toggleSort = (col: string) => {
    setPage(0);
    if (sortBy === col) {
      setSortDesc((d) => !d);
    } else {
      setSortBy(col);
      setSortDesc(false);
    }
  };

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
            <button
              className="primary"
              onClick={async () => {
                setError(null);
                try {
                  const newId = await api.editorAdd(table);
                  changed(`Added new ${SINGULAR[table].toLowerCase()} (#${newId}).`);
                  setRecord(newId);
                } catch (err) {
                  setError(String(err));
                }
              }}
            >
              + Add {SINGULAR[table]}
            </button>
            <button className="secondary" onClick={() => setPicking((p) => !p)}>
              Columns
            </button>
            <span className="muted small">
              {grid ? `${grid.total.toLocaleString()} records` : "Loading…"} · click headers to sort · double-click a cell to edit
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
                  {cols.map((c) => {
                    const active = sortBy === c;
                    return (
                      <th
                        key={c}
                        title={`${c} — click to sort`}
                        className={`sortable ${active ? "sorted" : ""}`}
                        onClick={() => toggleSort(c)}
                      >
                        {c === "id" ? "Id" : colLabel(c)}
                        {active ? (sortDesc ? " ▼" : " ▲") : ""}
                      </th>
                    );
                  })}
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
          onSelect={(newId) => setRecord(newId)}
          onSaved={(msg, warn) => changed(msg, warn)}
          onAction={(action, done) => run(() => api.editorGenerate(action, record), done)}
          onError={setError}
        />
      )}
    </div>
  );
}

function readAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error("Could not read image file."));
    reader.readAsDataURL(file);
  });
}

function hexOr(s: string, fallback: string): string {
  return /^#[0-9a-fA-F]{6}$/.test(s.trim()) ? s.trim() : fallback;
}

function RecordForm({
  table,
  id,
  inCareer,
  onClose,
  onSelect,
  onSaved,
  onAction,
  onError,
}: {
  table: Table;
  id: Id;
  inCareer: boolean;
  onClose: () => void;
  onSelect: (id: Id) => void;
  onSaved: (msg: string, warnings: string[]) => void;
  onAction: (action: string, done?: string) => void;
  onError: (e: string) => void;
}) {
  const [fields, setFields] = useState<[string, Cell][]>([]);
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [title, setTitle] = useState("");
  const [uploadMsg, setUploadMsg] = useState<string | null>(null);
  const [uploading, setUploading] = useState(false);

  const load = useCallback(
    () =>
      api.editorRecord(table, id).then((r) => {
        setFields(flatten(r));
        setEdits({});
        setUploadMsg(null);
        const person = r.person as Record<string, string> | undefined;
        setTitle(typeof r.name === "string" ? r.name : person ? `${person.first_name} ${person.last_name}` : `${table} ${id}`);
      }),
    [table, id],
  );
  useEffect(() => {
    load().catch((e) => onError(String(e)));
  }, [load, onError]);

  const fieldMap = useMemo(() => new Map(fields), [fields]);
  const val = (path: string, fallback = "") => edits[path] ?? show(fieldMap.get(path) ?? fallback);
  const setField = (path: string, value: string) => setEdits((prev) => ({ ...prev, [path]: value }));

  const personKind = PERSON_TARGET[table];
  const studioTarget: Target | null = personKind
    ? { kind: personKind, id }
    : table === "clubs"
      ? { kind: "club", id }
      : null;
  const studioSlot = table === "clubs" ? "crest" : "face";
  const studioArt = useStudioArt(studioTarget, studioSlot);

  const uploadImage = async (file: File | undefined) => {
    if (!file || !studioTarget) return;
    setUploading(true);
    setUploadMsg(null);
    try {
      const dataUrl = await readAsDataUrl(file);
      const view = await studioApi.upload(studioTarget, studioSlot, dataUrl, true);
      const latest = [...view.pictures].sort((a, b) => b.created - a.created)[0];
      if (latest) {
        await studioApi.choose(studioTarget, studioSlot, latest.id);
      }
      refreshArt();
      setUploadMsg(table === "clubs" ? "Club crest uploaded and applied." : "Portrait uploaded and applied.");
    } catch (e) {
      onError(String(e));
    } finally {
      setUploading(false);
    }
  };

  const clearImage = async () => {
    if (!studioTarget) return;
    setUploading(true);
    try {
      await studioApi.choose(studioTarget, studioSlot, null);
      refreshArt();
      setUploadMsg("Reverted to generated artwork.");
    } catch (e) {
      onError(String(e));
    } finally {
      setUploading(false);
    }
  };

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

  const duplicate = async () => {
    try {
      const newId = await api.editorDuplicate(table, id);
      onSaved(`Duplicated ${title} as #${newId}.`, []);
      onSelect(newId);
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

  const hasAppearance = fieldMap.has("appearance.skin_tone");
  const liveLook: FaceLook = hasAppearance
    ? {
        skin_tone: Math.max(1, Math.min(6, Number(val("appearance.skin_tone", "3")) || 3)),
        hair_style: val("appearance.hair_style", "Short crop") || "Short crop",
        hair_colour: val("appearance.hair_colour", "Brown") || "Brown",
        build: val("appearance.build", "athletic") || "athletic",
        face_seed: Number(val("appearance.face_seed", String(id))) || id,
      }
    : lookFromSeed(`${table}-${id}`);

  const renderKitEditor = (prefix: "home_kit" | "away_kit", heading: string) => {
    const primary = hexOr(val(`${prefix}.primary`, "#2b5caa"), "#2b5caa");
    const secondary = hexOr(val(`${prefix}.secondary`, "#ffffff"), "#ffffff");
    const shorts = hexOr(val(`${prefix}.shorts`, secondary), secondary);
    const socks = hexOr(val(`${prefix}.socks`, primary), primary);
    const pattern = (KIT_PATTERNS.includes(val(`${prefix}.pattern`, "plain") as KitPattern)
      ? val(`${prefix}.pattern`, "plain")
      : "plain") as KitPattern;

    return (
      <div className="editor-kit-box">
        <div className="row tight">
          <Kit primary={primary} secondary={secondary} pattern={pattern} size={64} />
          <div>
            <strong>{heading}</strong>
            <div className="row tight" style={{ marginTop: 6, flexWrap: "wrap" }}>
              <label className="small">
                Primary{" "}
                <input type="color" value={primary} onChange={(e) => setField(`${prefix}.primary`, e.target.value)} />
              </label>
              <label className="small">
                Secondary{" "}
                <input type="color" value={secondary} onChange={(e) => setField(`${prefix}.secondary`, e.target.value)} />
              </label>
              <label className="small">
                Shorts{" "}
                <input type="color" value={shorts} onChange={(e) => setField(`${prefix}.shorts`, e.target.value)} />
              </label>
              <label className="small">
                Socks{" "}
                <input type="color" value={socks} onChange={(e) => setField(`${prefix}.socks`, e.target.value)} />
              </label>
            </div>
            <label className="field" style={{ marginTop: 6 }}>
              <span className="small muted">Pattern</span>
              <select value={pattern} onChange={(e) => setField(`${prefix}.pattern`, e.target.value)}>
                {KIT_PATTERNS.map((p) => (
                  <option key={p} value={p}>
                    {label(p)}
                  </option>
                ))}
              </select>
            </label>
          </div>
        </div>
      </div>
    );
  };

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
          <button className="secondary" onClick={duplicate}>
            Duplicate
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
              <button className="primary" onClick={() => onAction("quick_setup_club")}>
                Quick setup (stadium + squad)
              </button>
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

        {personKind && (
          <section className="card editor-visual-card">
            <h3>Face &amp; portrait editor</h3>
            <div className="row wrap" style={{ alignItems: "flex-start", gap: 16 }}>
              <div style={{ textAlign: "center" }}>
                {studioArt ? (
                  <img
                    src={studioArt.url}
                    alt={title}
                    width={88}
                    height={88}
                    style={{ borderRadius: 12, objectFit: "cover", border: "1px solid var(--border)" }}
                  />
                ) : (
                  <Face look={liveLook} size={88} />
                )}
                <div className="row tight" style={{ marginTop: 8, justifyContent: "center" }}>
                  <label className="button secondary small" style={{ cursor: "pointer" }}>
                    {uploading ? "Uploading…" : "Upload photo"}
                    <input
                      type="file"
                      accept="image/*"
                      style={{ display: "none" }}
                      disabled={uploading}
                      onChange={(e) => uploadImage(e.target.files?.[0])}
                    />
                  </label>
                  {studioArt && (
                    <button className="secondary small" disabled={uploading} onClick={clearImage}>
                      Reset
                    </button>
                  )}
                </div>
              </div>
              {hasAppearance && (
                <div style={{ flex: 1, minWidth: 220 }}>
                  <div className="form-grid">
                    <label className="field">
                      <span>Skin tone</span>
                      <div className="row tight">
                        {SKIN_TONES.map((hex, idx) => {
                          const tone = idx + 1;
                          return (
                            <button
                              key={tone}
                              type="button"
                              title={`Skin tone ${tone}`}
                              onClick={() => setField("appearance.skin_tone", String(tone))}
                              style={{
                                width: 22,
                                height: 22,
                                padding: 0,
                                borderRadius: "50%",
                                background: hex,
                                border: liveLook.skin_tone === tone ? "2px solid var(--accent)" : "1px solid var(--border)",
                              }}
                            />
                          );
                        })}
                      </div>
                    </label>
                    <label className="field">
                      <span>Hair style</span>
                      <select
                        value={liveLook.hair_style}
                        onChange={(e) => setField("appearance.hair_style", e.target.value)}
                      >
                        {!HAIR_STYLES.includes(liveLook.hair_style) && (
                          <option value={liveLook.hair_style}>{liveLook.hair_style}</option>
                        )}
                        {HAIR_STYLES.map((hs) => (
                          <option key={hs} value={hs}>
                            {hs}
                          </option>
                        ))}
                      </select>
                    </label>
                    <label className="field">
                      <span>Hair colour</span>
                      <select
                        value={liveLook.hair_colour}
                        onChange={(e) => setField("appearance.hair_colour", e.target.value)}
                      >
                        {!(liveLook.hair_colour in HAIR_COLOURS) && (
                          <option value={liveLook.hair_colour}>{liveLook.hair_colour}</option>
                        )}
                        {Object.keys(HAIR_COLOURS).map((hc) => (
                          <option key={hc} value={hc}>
                            {hc}
                          </option>
                        ))}
                      </select>
                    </label>
                    <label className="field">
                      <span>Build</span>
                      <select value={liveLook.build} onChange={(e) => setField("appearance.build", e.target.value)}>
                        {BUILDS.map((b) => (
                          <option key={b} value={b}>
                            {label(b)}
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>
                  <div className="row tight" style={{ marginTop: 8 }}>
                    <button
                      type="button"
                      className="secondary small"
                      onClick={() => setField("appearance.face_seed", String(Math.floor(Math.random() * 9_000_000) + 1))}
                    >
                      Randomise facial features
                    </button>
                    <span className="muted small">Remember to click Save changes to keep face edits.</span>
                  </div>
                </div>
              )}
            </div>
            {uploadMsg && <p className="small good" style={{ marginTop: 8 }}>{uploadMsg}</p>}
          </section>
        )}

        {table === "clubs" && (
          <section className="card editor-visual-card">
            <h3>Club crest &amp; kit editor</h3>
            <div className="row wrap" style={{ alignItems: "center", gap: 16, marginBottom: 12 }}>
              <Crest
                club={id}
                seed={Number(val("crest_seed", String(id))) || id}
                primary={hexOr(val("home_kit.primary", "#2b5caa"), "#2b5caa")}
                secondary={hexOr(val("home_kit.secondary", "#ffffff"), "#ffffff")}
                code={val("short_name", "")}
                size={68}
                title={title}
              />
              <div className="row tight wrap">
                <label className="button secondary small" style={{ cursor: "pointer" }}>
                  {uploading ? "Uploading…" : "Upload club crest"}
                  <input
                    type="file"
                    accept="image/*"
                    style={{ display: "none" }}
                    disabled={uploading}
                    onChange={(e) => uploadImage(e.target.files?.[0])}
                  />
                </label>
                {studioArt && (
                  <button className="secondary small" disabled={uploading} onClick={clearImage}>
                    Revert crest
                  </button>
                )}
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => setField("crest_seed", String(Math.floor(Math.random() * 9_000_000) + 1))}
                >
                  Randomise generated badge
                </button>
              </div>
            </div>
            <div className="editor-kits-grid">
              {renderKitEditor("home_kit", "Home kit")}
              {renderKitEditor("away_kit", "Away kit")}
            </div>
            {uploadMsg && <p className="small good" style={{ marginTop: 8 }}>{uploadMsg}</p>}
          </section>
        )}

        {(table === "stadiums" || table === "clubs") && !inCareer && (
          <section className="card">
            <h3>Club Estate</h3>
            {table === "clubs" ? (
              <label className="field">
                Starting layout
                <select
                  value={val("estate_layout", "automatic")}
                  onChange={(e) => setEdits({ ...edits, estate_layout: e.target.value })}
                >
                  <option value="automatic">Procedural grounds</option>
                  <option value="compact">Single site</option>
                  <option value="training">Separate training centre</option>
                  <option value="academy">Separate academy</option>
                  <option value="campus">All three sites</option>
                </select>
                <small>Choose the starting plots for a new career. Existing funded work stays with its club.</small>
              </label>
            ) : (
              <label className="field">
                Stadium architecture
                <select
                  value={val("ground_style", "automatic")}
                  onChange={(e) => setEdits({ ...edits, ground_style: e.target.value })}
                >
                  <option value="automatic">From age and capacity</option>
                  <option value="heritage">Heritage brick</option>
                  <option value="contemporary">Contemporary concrete</option>
                  <option value="arena">Steel arena</option>
                </select>
                <small>Stand names, roofs, seat colours and capacities follow the venue record.</small>
              </label>
            )}
          </section>
        )}
        {groups.map(([head, list]) => (
          <section key={head || "main"}>
            {head && <h3>{label(head)}</h3>}
            <div className="form-grid">
              {list.filter(([path]) => path !== "ground_style" && path !== "estate_layout").map(([path, value]) => (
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
