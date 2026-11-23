import { useEffect, useState } from "react";
import { studioApi } from "./api";
import type { PresetInfo, Studio } from "./types";

/** Save, load, share and import whole sets of numbers. */
export default function PresetsView({ studio, onChanged, today }: { studio: Studio; onChanged: () => Promise<void>; today?: string }) {
  const [list, setList] = useState<PresetInfo[]>([]);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [author, setAuthor] = useState("");
  const [tags, setTags] = useState("");
  const [paste, setPaste] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);

  const load = () => studioApi.presets().then(setList).catch((e) => setError(String(e)));
  useEffect(() => {
    load();
  }, [studio.preset]);

  const act = async (f: () => Promise<string | void>) => {
    setError(null);
    setNote(null);
    try {
      const msg = await f();
      if (msg) setNote(msg);
      await load();
    } catch (e) {
      setError(String(e));
    }
  };

  const save = () =>
    act(async () => {
      const p = await studioApi.savePreset({
        name,
        description,
        author,
        tags: tags.split(",").map((t) => t.trim()).filter(Boolean),
        saved: today ?? new Date().toISOString().slice(0, 10),
      });
      setName("");
      setDescription("");
      setTags("");
      await onChanged();
      return `Saved "${p.name}" with ${p.changes} change${p.changes === 1 ? "" : "s"}.`;
    });

  return (
    <div className="ds-presets">
      <section className="ds-card">
        <h3 className="ds-card-title">Save the numbers in use</h3>
        <p className="muted small">
          {studio.changed === 0 ? "Nothing is changed yet: a preset saved now is the same as the defaults." : `${studio.changed} number${studio.changed === 1 ? " differs" : "s differ"} from the defaults.`} A preset keeps only the changed numbers, so it stays small and works across game versions.
        </p>
        <div className="ds-form">
          <label>
            Name
            <input value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Fast-paced league" />
          </label>
          <label>
            Author
            <input value={author} onChange={(e) => setAuthor(e.target.value)} placeholder="Optional" />
          </label>
          <label className="wide">
            Description
            <input value={description} onChange={(e) => setDescription(e.target.value)} placeholder="What this preset changes and why" />
          </label>
          <label className="wide">
            Tags
            <input value={tags} onChange={(e) => setTags(e.target.value)} placeholder="Comma separated, e.g. match, realistic" />
          </label>
        </div>
        <div className="row">
          <button disabled={!name.trim()} onClick={save}>
            Save preset
          </button>
          <button className="secondary" onClick={() => act(async () => ((await studioApi.exportPreset()) ? "Exported the numbers in use." : undefined))}>
            Export numbers in use…
          </button>
        </div>
      </section>

      {note && <p className="ds-note">{note}</p>}
      {error && <p className="error">{error}</p>}

      <div className="ds-preset-grid">
        {list.map((p) => {
          const active = studio.preset === p.name;
          return (
            <article key={p.name} className={`ds-preset ${active ? "active" : ""}`}>
              <header>
                <strong>{p.name}</strong>
                {active && <span className="ds-tag changed">In use</span>}
                {p.builtin && <span className="ds-tag">Built in</span>}
              </header>
              <p className="small">{p.description || <span className="muted">No description.</span>}</p>
              <div className="ds-preset-meta small muted">
                <span>
                  {p.changes} change{p.changes === 1 ? "" : "s"}
                </span>
                {p.match_changes > 0 && <span className="ds-tag match">{p.match_changes} reach matches</span>}
                {p.unknown > 0 && <span className="ds-tag warn" data-tip="Keys this version of the game does not know; they are skipped">{p.unknown} unknown</span>}
                {p.author && <span>by {p.author}</span>}
                {p.saved && <span>{p.saved}</span>}
              </div>
              {p.tags.length > 0 && (
                <div className="ds-preset-tags">
                  {p.tags.map((t) => (
                    <span key={t} className="ds-chip">
                      {t}
                    </span>
                  ))}
                </div>
              )}
              <footer>
                <button
                  className="small"
                  onClick={() =>
                    act(async () => {
                      const unknown = await studioApi.loadPreset(p.name);
                      await onChanged();
                      return unknown.length ? `Loaded "${p.name}". Skipped ${unknown.length} unknown key${unknown.length === 1 ? "" : "s"}: ${unknown.join(", ")}.` : `Loaded "${p.name}".`;
                    })
                  }
                >
                  {active ? "Reload" : "Load"}
                </button>
                <button className="secondary small" onClick={() => act(async () => ((await studioApi.exportPreset(p.name)) ? `Exported "${p.name}".` : undefined))}>
                  Export…
                </button>
                <button
                  className="secondary small"
                  onClick={() =>
                    act(async () => {
                      await navigator.clipboard.writeText(await studioApi.presetJson(p.name));
                      return `Copied "${p.name}" to the clipboard.`;
                    })
                  }
                >
                  Copy
                </button>
                {!p.builtin &&
                  (confirmDelete === p.name ? (
                    <>
                      <button className="danger small" onClick={() => act(async () => { await studioApi.deletePreset(p.name); setConfirmDelete(null); await onChanged(); return `Deleted "${p.name}".`; })}>
                        Delete
                      </button>
                      <button className="link small" onClick={() => setConfirmDelete(null)}>
                        Keep
                      </button>
                    </>
                  ) : (
                    <button className="link small ds-delete" onClick={() => setConfirmDelete(p.name)}>
                      Delete…
                    </button>
                  ))}
              </footer>
            </article>
          );
        })}
      </div>

      <section className="ds-card">
        <h3 className="ds-card-title">Import a preset or mod</h3>
        <p className="muted small">
          Pick a preset file, or paste one below. Imported presets join the list; load one to use it. Preset files are plain JSON (<code>{"{ \"name\": …, \"values\": { \"engine.save_base\": 1.2 } }"}</code>), so they are easy to share and edit.
        </p>
        <div className="row">
          <button className="secondary" onClick={() => act(async () => { const p = await studioApi.importPreset(); return p ? `Imported "${p.name}" (${p.changes} changes${p.unknown ? `, ${p.unknown} unknown keys skipped` : ""}).` : undefined; })}>
            Import file…
          </button>
        </div>
        <textarea className="ds-paste" value={paste} onChange={(e) => setPaste(e.target.value)} placeholder="Or paste a preset here" rows={4} />
        <div className="row">
          <button className="secondary small" disabled={!paste.trim()} onClick={() => act(async () => { const p = await studioApi.importJson(paste); setPaste(""); return `Imported "${p.name}".`; })}>
            Import pasted preset
          </button>
        </div>
        <p className="muted small">Presets live in {studio.folder ? <code>{studio.folder}</code> : "the game's tuning folder"}.</p>
      </section>
    </div>
  );
}
