import { useEffect, useMemo, useState } from "react";
import { layoutApi } from "../../layout/api";
import { getBuiltinLayoutPresets, normalizeLayout } from "../../layout/defaults";
import { applyLayoutPreset, getActivePresetName, setLayoutPresetTag, useLayoutStore } from "../../layout/store";
import type { LayoutConfig, LayoutPreset, LayoutPresetSummary } from "../../layout/types";

export default function LayoutPresetsView({
  layout,
  today,
}: {
  layout: LayoutConfig;
  today?: string;
}) {
  const store = useLayoutStore();
  const builtins = useMemo(() => getBuiltinLayoutPresets(), []);
  const activePreset = getActivePresetName(store);

  const [savedList, setSavedList] = useState<LayoutPresetSummary[]>([]);
  const [name, setName] = useState("");
  const [author, setAuthor] = useState("Developer");
  const [description, setDescription] = useState("");
  const [tags, setTags] = useState("");
  const [paste, setPaste] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);

  const loadList = () =>
    layoutApi
      .listPresets()
      .then(setSavedList)
      .catch((e) => setError(String(e)));

  useEffect(() => {
    void loadList();
  }, []);

  const act = async (fn: () => Promise<string | void>) => {
    setError(null);
    setNote(null);
    try {
      const msg = await fn();
      if (msg) setNote(msg);
      await loadList();
    } catch (e) {
      setError(String(e));
    }
  };

  const saveCurrent = () =>
    act(async () => {
      const trimmed = name.trim();
      if (!trimmed) throw new Error("Give the layout preset a name.");
      if (builtins.some((b) => b.name.toLowerCase() === trimmed.toLowerCase())) {
        throw new Error("That name belongs to a built-in starter preset. Choose a custom name.");
      }
      const preset: LayoutPreset = {
        format: 1,
        name: trimmed,
        description: description.trim(),
        author: author.trim(),
        tags: tags
          .split(",")
          .map((t) => t.trim())
          .filter(Boolean),
        saved: today ?? new Date().toISOString().slice(0, 10),
        layout,
      };
      await layoutApi.savePreset(preset);
      setLayoutPresetTag(store.editScope, trimmed);
      setName("");
      setDescription("");
      setTags("");
      return `Saved layout preset "${trimmed}".`;
    });

  const exportCurrent = () =>
    act(async () => {
      const preset: LayoutPreset = {
        format: 1,
        name: activePreset || layout.name || "Custom Layout",
        description: "Exported from Football Simworld Developer Studio.",
        author: "Developer",
        tags: ["custom"],
        saved: today ?? new Date().toISOString().slice(0, 10),
        layout,
      };
      const path = await layoutApi.exportPreset(preset.name, JSON.stringify(preset, null, 2));
      return path ? `Exported active layout to ${path}.` : undefined;
    });

  const copyCurrentBlueprint = () =>
    act(async () => {
      await navigator.clipboard.writeText(JSON.stringify(layout, null, 2));
      return "Copied active layout blueprint JSON to clipboard.";
    });

  const menuCount = layout.menus.filter((m) => !m.hidden).length;
  const customPageCount = Object.keys(layout.pages).filter((k) => k !== "home").length;

  return (
    <div className="ds-presets">
      {/* SAVE CURRENT LAYOUT */}
      <section className="ds-card">
        <div className="spread">
          <div>
            <h3 className="ds-card-title">Save current layout as preset</h3>
            <p className="muted small">
              Currently editing <strong>{store.editScope === "career" && store.careerId ? "This Career (Override)" : "Global (Default)"}</strong>:{" "}
              {menuCount} menus, {customPageCount} custom page{customPageCount === 1 ? "" : "s"}, {layout.customizeHome ? "custom Home grid" : "stock Home"}.
            </p>
          </div>
          <button type="button" className="secondary small" onClick={copyCurrentBlueprint}>
            Copy Blueprint JSON
          </button>
        </div>

        <div className="ds-form">
          <label>
            Preset name
            <input value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Clean Manager v2" />
          </label>
          <label>
            Author
            <input value={author} onChange={(e) => setAuthor(e.target.value)} placeholder="Optional" />
          </label>
          <label className="wide">
            Description
            <input
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="What menus, custom pages, or shell tweaks this layout uses"
            />
          </label>
          <label className="wide">
            Tags
            <input value={tags} onChange={(e) => setTags(e.target.value)} placeholder="Comma separated, e.g. matchday, compact, dev" />
          </label>
        </div>

        <div className="row">
          <button type="button" disabled={!name.trim()} onClick={saveCurrent}>
            Save preset
          </button>
          <button type="button" className="secondary" onClick={exportCurrent}>
            Export active layout…
          </button>
        </div>
      </section>

      {note && <p className="ds-note">{note}</p>}
      {error && <p className="error">{error}</p>}

      {/* SAVED USER PRESETS */}
      {savedList.length > 0 && (
        <>
          <h3 className="ds-card-title">Your saved layouts ({savedList.length})</h3>
          <div className="ds-preset-grid">
            {savedList.map((p) => {
              const active = activePreset === p.name;
              return (
                <article key={p.name} className={`ds-preset ${active ? "active" : ""}`}>
                  <header>
                    <strong>{p.name}</strong>
                    {active && <span className="ds-tag changed">Active</span>}
                  </header>
                  <p className="small">{p.description || <span className="muted">No description.</span>}</p>
                  <div className="ds-preset-meta small muted">
                    <span>{p.menu_count} menus</span>
                    <span>{Math.max(0, p.page_count - 1)} custom pages</span>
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
                      type="button"
                      className="small"
                      onClick={() =>
                        act(async () => {
                          const full = await layoutApi.getPreset(p.name);
                          applyLayoutPreset({ ...full, layout: normalizeLayout(full.layout) });
                          return `Loaded "${p.name}" into ${store.editScope === "career" ? "This Career" : "Global"}.`;
                        })
                      }
                    >
                      {active ? "Reload" : "Load"}
                    </button>
                    <button
                      type="button"
                      className="secondary small"
                      onClick={() =>
                        act(async () => {
                          const path = await layoutApi.exportPreset(p.name);
                          return path ? `Exported "${p.name}" to ${path}.` : undefined;
                        })
                      }
                    >
                      Export…
                    </button>
                    <button
                      type="button"
                      className="secondary small"
                      onClick={() =>
                        act(async () => {
                          const full = await layoutApi.getPreset(p.name);
                          await navigator.clipboard.writeText(JSON.stringify(full, null, 2));
                          return `Copied "${p.name}" JSON to clipboard.`;
                        })
                      }
                    >
                      Copy
                    </button>
                    {confirmDelete === p.name ? (
                      <>
                        <button
                          type="button"
                          className="danger small"
                          onClick={() =>
                            act(async () => {
                              await layoutApi.deletePreset(p.name);
                              setConfirmDelete(null);
                              return `Deleted "${p.name}".`;
                            })
                          }
                        >
                          Delete
                        </button>
                        <button type="button" className="link small" onClick={() => setConfirmDelete(null)}>
                          Keep
                        </button>
                      </>
                    ) : (
                      <button type="button" className="link small ds-delete" onClick={() => setConfirmDelete(p.name)}>
                        Delete…
                      </button>
                    )}
                  </footer>
                </article>
              );
            })}
          </div>
        </>
      )}

      {/* BUILT-IN STARTER PRESETS */}
      <h3 className="ds-card-title">Built-in starter presets</h3>
      <div className="ds-preset-grid">
        {builtins.map((b) => {
          const active = activePreset === b.name;
          const customCount = Object.keys(b.layout.pages).filter((k) => k !== "home").length;
          return (
            <article key={b.name} className={`ds-preset ${active ? "active" : ""}`}>
              <header>
                <strong>{b.name}</strong>
                {active && <span className="ds-tag changed">Active</span>}
                <span className="ds-tag">Built in</span>
              </header>
              <p className="small">{b.description}</p>
              <div className="ds-preset-meta small muted">
                <span>{b.layout.menus.length} menus</span>
                <span>{customCount} custom page{customCount === 1 ? "" : "s"}</span>
                {b.layout.customizeHome && <span className="ds-tag">Custom Home</span>}
              </div>
              <div className="ds-preset-tags">
                {b.tags.map((t) => (
                  <span key={t} className="ds-chip">
                    {t}
                  </span>
                ))}
              </div>
              <footer>
                <button
                  type="button"
                  className="small"
                  onClick={() =>
                    act(async () => {
                      applyLayoutPreset(b);
                      return `Loaded "${b.name}" into ${store.editScope === "career" ? "This Career" : "Global"}.`;
                    })
                  }
                >
                  {active ? "Reload" : "Load"}
                </button>
                <button
                  type="button"
                  className="secondary small"
                  onClick={() =>
                    act(async () => {
                      await navigator.clipboard.writeText(JSON.stringify(b, null, 2));
                      return `Copied "${b.name}" JSON to clipboard.`;
                    })
                  }
                >
                  Copy JSON
                </button>
              </footer>
            </article>
          );
        })}
      </div>

      {/* IMPORT / PASTE JSON */}
      <section className="ds-card">
        <h3 className="ds-card-title">Import a layout preset</h3>
        <p className="muted small">
          Pick a <code>.fsw-layout.json</code> file or paste preset/blueprint JSON below. Imported layouts join your saved list.
        </p>
        <div className="row">
          <button
            type="button"
            className="secondary"
            onClick={() =>
              act(async () => {
                const res = await layoutApi.importPreset();
                return res ? `Imported layout preset "${res.name}" (${res.menu_count} menus).` : undefined;
              })
            }
          >
            Import file…
          </button>
        </div>
        <textarea
          className="ds-paste"
          value={paste}
          onChange={(e) => setPaste(e.target.value)}
          placeholder="Or paste layout preset JSON here"
          rows={4}
        />
        <div className="row">
          <button
            type="button"
            className="secondary small"
            disabled={!paste.trim()}
            onClick={() =>
              act(async () => {
                const res = await layoutApi.importPresetJson(paste);
                setPaste("");
                return `Imported "${res.name}".`;
              })
            }
          >
            Import pasted JSON
          </button>
        </div>
        <p className="muted small">
          Layouts live in {store.folder ? <code>{store.folder}</code> : "the app's layouts folder"}.
        </p>
      </section>
    </div>
  );
}
