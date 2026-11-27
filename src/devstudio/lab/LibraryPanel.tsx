// Saved lab settings (all of the set-up, or just the parts you pick), shared
// as .fswlab files; and taking what the lab found into the game: the lab's
// numbers, a side's tactic as a saved tactic, or attribute edits on real
// players. Every one is previewed first, backed up, capped at 100 and undoable.
import { useCallback, useEffect, useState } from "react";
import { labApi } from "./labApi";
import type { About, Applied, ApplyPreview, LabView, LoadResult, Parts, SettingsInfo, UndoRecord } from "./labTypes";

const ALL: Parts = { numbers: true, home: true, away: true, conditions: true, run: true, dashboard: true, rules: true };
const PART_LABEL: Record<keyof Parts, string> = {
  numbers: "Engine numbers and switches",
  home: "Home side",
  away: "Away side",
  conditions: "Pitch, weather and referee",
  run: "Run settings",
  dashboard: "Dashboard",
  rules: "Moments and alerts",
};

function PartPicker({ parts, onChange, available }: { parts: Parts; onChange: (p: Parts) => void; available?: string[] }) {
  return (
    <div className="lab-row wrap">
      {(Object.keys(PART_LABEL) as (keyof Parts)[])
        .filter((k) => !available || available.includes(k) || (k === "numbers" && available.includes("switches")))
        .map((k) => (
          <label key={k} className="lab-check small">
            <input type="checkbox" checked={parts[k]} onChange={(e) => onChange({ ...parts, [k]: e.target.checked })} /> {PART_LABEL[k]}
          </label>
        ))}
    </div>
  );
}

export default function LibraryPanel({
  lab,
  onView,
  onLoaded,
  onError,
  today,
  run,
  dashboard,
  onGameChanged,
}: {
  lab: LabView;
  onView: (v: LabView) => void;
  /** Run and dashboard settings from a loaded file. */
  onLoaded: (r: LoadResult) => void;
  onError: (e: string | null) => void;
  today?: string;
  run: unknown;
  dashboard: unknown;
  /** The game's numbers changed (the studio reloads its list). */
  onGameChanged: () => void;
}) {
  const [list, setList] = useState<SettingsInfo[]>([]);
  const [about, setAbout] = useState<About>({ name: "", description: "", author: "", tags: [], saved: today ?? new Date().toISOString().slice(0, 10) });
  const [tags, setTags] = useState("");
  const [saveParts, setSaveParts] = useState<Parts>(ALL);
  const [loadFor, setLoadFor] = useState<SettingsInfo | null>(null);
  const [loadParts, setLoadParts] = useState<Parts>(ALL);
  const [notes, setNotes] = useState<string[]>([]);
  const [paste, setPaste] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  // Into the game
  const [kind, setKind] = useState<"numbers" | "tactic" | "players">("numbers");
  const [team, setTeam] = useState(0);
  const [tacticName, setTacticName] = useState("Lab tactic");
  const [preview, setPreview] = useState<ApplyPreview | null>(null);
  const [applied, setApplied] = useState<Applied | null>(null);
  const [undo, setUndo] = useState<UndoRecord[]>([]);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => {
    labApi.settingsList().then(setList).catch((e) => onError(String(e)));
    labApi.undoList().then(setUndo).catch(() => setUndo([]));
  }, [onError]);
  useEffect(() => {
    refresh();
  }, [refresh]);

  const loaded = (r: LoadResult | null) => {
    if (!r) return;
    onView(r.view);
    onLoaded(r);
    const n: string[] = [...r.warnings];
    if (r.rematched) n.push(`${r.rematched} player(s) were found by name and birth date in this world.`);
    if (r.unknown_numbers.length) n.push(`Numbers this version does not know were left out: ${r.unknown_numbers.slice(0, 8).join(", ")}${r.unknown_numbers.length > 8 ? "…" : ""}.`);
    setNotes(n.length ? n : ["Loaded."]);
    setLoadFor(null);
    refresh();
  };

  const save = async () => {
    try {
      const info = await labApi.settingsSave({ ...about, tags: tags.split(",").map((t) => t.trim()).filter(Boolean) }, saveParts, run, dashboard);
      setNotes([`Saved as ${info.file}.`]);
      refresh();
    } catch (e) {
      onError(String(e));
    }
  };

  const doPreview = async (k = kind, t = team, name = tacticName) => {
    setApplied(null);
    try {
      setPreview(await labApi.applyPreview(k, t, name));
    } catch (e) {
      setPreview(null);
      onError(String(e));
    }
  };
  useEffect(() => {
    doPreview();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [kind, team, lab.setup.knobs, lab.setup.home.edits, lab.setup.away.edits]);

  const apply = async () => {
    setBusy(true);
    try {
      const a = await labApi.apply(kind, team, tacticName);
      setApplied(a);
      if (a.view) onView(a.view);
      if (kind === "numbers") onGameChanged();
      refresh();
      doPreview();
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const doUndo = async (r: UndoRecord) => {
    try {
      const u = await labApi.undo(r.id);
      setNotes([u.message, ...u.warnings]);
      if (r.kind === "numbers") onGameChanged();
      refresh();
      doPreview();
      onView(await labApi.view());
    } catch (e) {
      onError(String(e));
    }
  };

  return (
    <div className="lab-library">
      <section className="ds-card">
        <h3>Save these settings</h3>
        <div className="lab-row wrap">
          <input placeholder="Name" value={about.name} onChange={(e) => setAbout({ ...about, name: e.target.value })} style={{ width: 220 }} />
          <input placeholder="What it is for" value={about.description} onChange={(e) => setAbout({ ...about, description: e.target.value })} style={{ width: 320 }} />
          <input placeholder="Author" value={about.author} onChange={(e) => setAbout({ ...about, author: e.target.value })} style={{ width: 140 }} />
          <input placeholder="Tags, comma separated" value={tags} onChange={(e) => setTags(e.target.value)} style={{ width: 180 }} />
        </div>
        <PartPicker parts={saveParts} onChange={setSaveParts} />
        <div className="lab-row">
          <button disabled={!about.name.trim()} onClick={save}>
            Save
          </button>
          <button className="secondary" onClick={() => labApi.settingsExport(null, { about: { ...about, name: about.name || "Lab settings" }, parts: saveParts, run, dashboard }).catch((e) => onError(String(e)))}>
            Export to a file…
          </button>
          <span className="muted small">Players are kept by id, name and birth date, so a file made on one world finds the same players in another where it can.</span>
        </div>
      </section>

      <section className="ds-card">
        <div className="lab-row">
          <h3>Saved settings</h3>
          <span className="ds-status-fill" />
          <button className="secondary small" onClick={() => labApi.settingsImport(undefined, loadParts).then(loaded).catch((e) => onError(String(e)))}>
            Import a file…
          </button>
          <button className="secondary small" onClick={() => setPaste(paste === null ? "" : null)}>
            Paste
          </button>
        </div>
        {paste !== null && (
          <div>
            <textarea rows={5} value={paste} onChange={(e) => setPaste(e.target.value)} placeholder='{"fsw_lab": 1, ...}' style={{ width: "100%" }} />
            <button className="secondary small" disabled={!paste.trim()} onClick={() => labApi.settingsImport(paste, loadParts).then((r) => (setPaste(null), loaded(r))).catch((e) => onError(String(e)))}>
              Load pasted settings
            </button>
          </div>
        )}
        {notes.length > 0 && (
          <ul className="lab-notes small">
            {notes.map((n, i) => (
              <li key={i}>{n}</li>
            ))}
          </ul>
        )}
        {list.length === 0 && <p className="muted small">Nothing saved yet.</p>}
        <table className="lab-table">
          <tbody>
            {list.map((s) => (
              <tr key={s.file}>
                <td>
                  <strong>{s.name}</strong>
                  <br />
                  <span className="muted small">
                    {s.description} {s.tags.length > 0 && `· ${s.tags.join(", ")}`}
                  </span>
                </td>
                <td className="small muted">{s.saved}</td>
                <td className="small">{s.parts.join(", ")}</td>
                <td className="lab-actions">
                  <button className="secondary small" onClick={() => labApi.settingsLoad(s.file).then(loaded).catch((e) => onError(String(e)))}>
                    Load all
                  </button>
                  <button className="link small" onClick={() => (setLoadFor(s), setLoadParts(ALL))}>
                    Load parts…
                  </button>
                  <button className="link small" onClick={() => labApi.settingsExport(s.file).catch((e) => onError(String(e)))}>
                    Export
                  </button>
                  {confirmDelete === s.file ? (
                    <>
                      <button className="danger small" onClick={() => labApi.settingsDelete(s.file).then(() => (setConfirmDelete(null), refresh())).catch((e) => onError(String(e)))}>
                        Delete
                      </button>
                      <button className="link small" onClick={() => setConfirmDelete(null)}>
                        Keep
                      </button>
                    </>
                  ) : (
                    <button className="link small" onClick={() => setConfirmDelete(s.file)}>
                      Delete…
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {loadFor && (
          <div className="lab-block">
            <p>
              Load from <strong>{loadFor.name}</strong> only:
            </p>
            <PartPicker parts={loadParts} onChange={setLoadParts} available={loadFor.parts} />
            <button onClick={() => labApi.settingsLoad(loadFor.file, loadParts).then(loaded).catch((e) => onError(String(e)))}>Load these</button>
            <button className="link" onClick={() => setLoadFor(null)}>
              Cancel
            </button>
          </div>
        )}
      </section>

      <section className="ds-card">
        <h3>Use in the main game</h3>
        <p className="muted small">
          Lab: {lab.source.label}. The lab can change attributes to 200%, but the game keeps every attribute at 100 or below, so anything higher is taken across as 100.
        </p>
        <div className="lab-row wrap">
          <div className="ds-segment">
            {(
              [
                ["numbers", "Engine numbers"],
                ["tactic", "A side's tactic"],
                ["players", "Player attributes"],
              ] as const
            ).map(([k, l]) => (
              <button key={k} className={kind === k ? "active" : ""} onClick={() => setKind(k)}>
                {l}
              </button>
            ))}
          </div>
          {kind === "tactic" && (
            <>
              <select value={team} onChange={(e) => setTeam(Number(e.target.value))}>
                <option value={0}>{lab.sides[0]?.name ?? "Home"}</option>
                <option value={1}>{lab.sides[1]?.name ?? "Away"}</option>
              </select>
              <input value={tacticName} onChange={(e) => setTacticName(e.target.value)} onBlur={() => doPreview()} style={{ width: 180 }} />
            </>
          )}
        </div>
        {preview && (
          <div className="lab-preview">
            {preview.kind === "numbers" && (
              <>
                <p>
                  {preview.numbers.length} number(s) would change in the game{preview.numbers.length ? ":" : "."}
                </p>
                {preview.numbers.length > 0 && (
                  <div className="lab-scroll">
                    <table className="lab-table">
                      <thead>
                        <tr>
                          <th>Number</th>
                          <th>Game now</th>
                          <th>From the lab</th>
                        </tr>
                      </thead>
                      <tbody>
                        {preview.numbers.slice(0, 200).map((d) => (
                          <tr key={d.key}>
                            <td>{d.key}</td>
                            <td>{d.a}</td>
                            <td>
                              <strong>{d.b}</strong>
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </>
            )}
            {preview.kind === "tactic" && preview.tactic && (
              <p>
                {preview.tactic.replaces ? "Replaces" : "Adds"} the saved tactic "<strong>{preview.tactic.name}</strong>" ({preview.tactic.formation}) for {preview.tactic.club}. Saved: {preview.tactic.saved.length} of {preview.tactic.limit}
                {preview.tactic.saved.length ? ` (${preview.tactic.saved.join(", ")})` : ""}.
              </p>
            )}
            {preview.kind === "players" && preview.players && (
              <>
                <p>{preview.players.changes.length} attribute change(s) on real players:</p>
                {preview.players.warnings.map((w, i) => (
                  <p key={i} className="small ds-changed-text">
                    {w}
                  </p>
                ))}
                <div className="lab-scroll">
                  <table className="lab-table">
                    <thead>
                      <tr>
                        <th>Player</th>
                        <th>Club</th>
                        <th>Attribute</th>
                        <th>Now</th>
                        <th>After</th>
                      </tr>
                    </thead>
                    <tbody>
                      {preview.players.changes.slice(0, 300).map((c, i) => (
                        <tr key={i}>
                          <td>{c.name}</td>
                          <td className="muted">{c.club}</td>
                          <td>{c.attr.replace(/_/g, " ")}</td>
                          <td>{c.from}</td>
                          <td>
                            <strong>{c.to}</strong>
                            {c.wanted !== null && c.wanted > c.to && <span className="muted small"> (lab {c.wanted}, capped)</span>}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                {preview.players.ability.length > 0 && (
                  <p className="small muted">
                    Ability after: {preview.players.ability.slice(0, 12).map(([, n, a, b]) => `${n} ${a} → ${b}`).join(", ")}
                    {preview.players.ability.length > 12 ? "…" : ""}
                  </p>
                )}
              </>
            )}
            {preview.problem && <p className="error small">{preview.problem}</p>}
            {preview.backup && <p className="muted small">{preview.backup}</p>}
            <button disabled={!preview.allowed || busy} onClick={apply}>
              {busy ? "Taking it across…" : "Use in the game"}
            </button>
          </div>
        )}
        {applied && (
          <div className="lab-applied">
            <p>{applied.message}</p>
            {applied.warnings.map((w, i) => (
              <p key={i} className="small ds-changed-text">
                {w}
              </p>
            ))}
          </div>
        )}
        <h4>Changes made from the lab</h4>
        {undo.length === 0 && <p className="muted small">None yet.</p>}
        <table className="lab-table">
          <tbody>
            {undo
              .slice()
              .reverse()
              .map((r) => (
                <tr key={r.id} className={r.undone ? "muted" : ""}>
                  <td>{new Date(r.at * 1000).toLocaleString()}</td>
                  <td>{r.label}</td>
                  <td>
                    {r.undone ? (
                      "undone"
                    ) : (
                      <button className="secondary small" onClick={() => doUndo(r)}>
                        Undo
                      </button>
                    )}
                  </td>
                </tr>
              ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
