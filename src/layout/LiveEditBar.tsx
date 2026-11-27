import { useState } from "react";
import type { Tab } from "../screens/career/CareerScreen";
import Modal from "../ui/Modal";
import { layoutApi } from "./api";
import { makeId, PAGE_TEMPLATES, slugify } from "./catalog";
import {
  clearCareerOverride,
  enableCareerOverride,
  getActiveLayout,
  redoLayout,
  setEditScope,
  setLayoutPresetTag,
  setLiveEdit,
  undoLayout,
  updateLayout,
  useLayoutStore,
} from "./store";

/**
 * Floating developer bar shown in Career mode ONLY when Live Edit is explicitly
 * toggled ON inside Developer Studio. Allows instant page creation, module
 * insertion, scope switching, undo/redo, and saving presets without leaving the game.
 */
export default function LiveEditBar({
  tab,
  today,
  onTab,
  onOpenStudioLayout,
}: {
  tab: Tab;
  today: string;
  onTab: (t: Tab) => void;
  onOpenStudioLayout: () => void;
}) {
  const store = useLayoutStore();
  const layout = getActiveLayout(store);

  const [newPageOpen, setNewPageOpen] = useState(false);
  const [pageTitle, setPageTitle] = useState("");
  const [templateId, setTemplateId] = useState(PAGE_TEMPLATES[1].id);
  const [targetGroupId, setTargetGroupId] = useState(layout.menus[0]?.id ?? "");

  const [saveOpen, setSaveOpen] = useState(false);
  const [presetName, setPresetName] = useState("");
  const [presetDesc, setPresetDesc] = useState("");
  const [toast, setToast] = useState<string | null>(null);

  const isCustomPage = tab.startsWith("custom:");
  const isCustomHome = tab === "home" && layout.customizeHome;
  const isStockHome = tab === "home" && !layout.customizeHome;

  const flash = (msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3200);
  };

  const createPage = () => {
    const title = pageTitle.trim();
    if (!title) return;
    let id = slugify(title);
    if (id === "home" || layout.pages[id]) {
      id = `${id}-${Math.random().toString(36).slice(2, 5)}`;
    }
    const tpl = PAGE_TEMPLATES.find((t) => t.id === templateId) ?? PAGE_TEMPLATES[0];
    const built = tpl.build(id, title);

    updateLayout((draft) => {
      draft.pages[id] = built;
      const g = draft.menus.find((m) => m.id === targetGroupId) ?? draft.menus[0];
      if (g) {
        g.items.push({
          kind: "item",
          id: makeId("itm"),
          target: `custom:${id}`,
          label: title,
          icon: built.icon,
          tip: built.tip,
        });
      }
    });
    setNewPageOpen(false);
    setPageTitle("");
    onTab(`custom:${id}` as Tab);
    flash(`Created "${title}" and added it to menu.`);
  };

  const convertHome = () => {
    updateLayout((draft) => {
      draft.customizeHome = true;
    });
    flash("Home converted to editable widget grid.");
  };

  const savePreset = async () => {
    const name = presetName.trim();
    if (!name) return;
    try {
      await layoutApi.savePreset({
        format: 1,
        name,
        description: presetDesc.trim() || "Saved from Live Layout Edit.",
        author: "Developer",
        tags: ["custom"],
        saved: today,
        layout,
      });
      setLayoutPresetTag(store.editScope, name);
      setSaveOpen(false);
      setPresetName("");
      setPresetDesc("");
      flash(`Saved layout preset "${name}".`);
    } catch (e) {
      flash(`Error: ${String(e)}`);
    }
  };

  const scopeIsCareer = store.editScope === "career" && !!store.careerId && !!store.careerLayout;

  return (
    <>
      <div className="lp-livebar" role="region" aria-label="Live layout editor">
        <span className="lp-live-pill">
          <span className="lp-live-dot" />
          LIVE EDIT
        </span>

        {store.careerId && (
          <div className="lp-live-scope">
            <button
              type="button"
              className={!scopeIsCareer ? "on" : ""}
              onClick={() => setEditScope("global")}
              title="Edits apply globally to all careers"
            >
              Global
            </button>
            <button
              type="button"
              className={scopeIsCareer ? "on" : ""}
              onClick={() => {
                if (!store.careerLayout) void enableCareerOverride();
                else setEditScope("career");
              }}
              title="Edits apply only to this career save"
            >
              This Career{store.careerLayout ? "" : " (+)"}
            </button>
            {store.careerLayout && (
              <button
                type="button"
                className="lp-live-clear"
                title="Remove per-career override and fall back to Global"
                onClick={() => void clearCareerOverride().then(() => flash("Reverted this career to Global layout."))}
              >
                ×
              </button>
            )}
          </div>
        )}

        <div className="lp-live-actions">
          <button type="button" className="secondary small" disabled={store.undoCount === 0} onClick={undoLayout} title="Undo last layout change">
            ↶ Undo
          </button>
          <button type="button" className="secondary small" disabled={store.redoCount === 0} onClick={redoLayout} title="Redo layout change">
            ↷ Redo
          </button>

          {(isCustomPage || isCustomHome) && (
            <button
              type="button"
              className="small"
              onClick={() => window.dispatchEvent(new CustomEvent("fsw-layout-add-module"))}
            >
              + Module
            </button>
          )}
          {isStockHome && (
            <button type="button" className="small" onClick={convertHome}>
              Customize Home
            </button>
          )}

          <button type="button" className="secondary small" onClick={() => setNewPageOpen(true)}>
            + Page
          </button>
          <button type="button" className="secondary small" onClick={() => setSaveOpen(true)}>
            Save Preset
          </button>
          <button type="button" className="secondary small" onClick={onOpenStudioLayout}>
            Layout Studio
          </button>
          <button type="button" className="lp-live-exit small" onClick={() => setLiveEdit(false)}>
            Done
          </button>
        </div>

        {toast && <span className="lp-live-toast">{toast}</span>}
      </div>

      {newPageOpen && (
        <Modal title="Create custom page" onClose={() => setNewPageOpen(false)}>
          <div className="lp-mod-form">
            <label className="lp-field">
              <span className="lp-field-label">Page title</span>
              <input
                value={pageTitle}
                onChange={(e) => setPageTitle(e.target.value)}
                placeholder="e.g. Matchday War Room"
                autoFocus
                onKeyDown={(e) => e.key === "Enter" && createPage()}
              />
            </label>
            <label className="lp-field">
              <span className="lp-field-label">Starting template</span>
              <select value={templateId} onChange={(e) => setTemplateId(e.target.value)}>
                {PAGE_TEMPLATES.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name} — {t.description}
                  </option>
                ))}
              </select>
            </label>
            <label className="lp-field">
              <span className="lp-field-label">Add to menu</span>
              <select value={targetGroupId} onChange={(e) => setTargetGroupId(e.target.value)}>
                {layout.menus.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.label}
                  </option>
                ))}
              </select>
            </label>
            <div className="row end" style={{ marginTop: 8 }}>
              <button type="button" className="secondary" onClick={() => setNewPageOpen(false)}>
                Cancel
              </button>
              <button type="button" disabled={!pageTitle.trim()} onClick={createPage}>
                Create page
              </button>
            </div>
          </div>
        </Modal>
      )}

      {saveOpen && (
        <Modal title="Save layout preset" onClose={() => setSaveOpen(false)}>
          <div className="lp-mod-form">
            <label className="lp-field">
              <span className="lp-field-label">Preset name</span>
              <input
                value={presetName}
                onChange={(e) => setPresetName(e.target.value)}
                placeholder="e.g. Clean Manager v2"
                autoFocus
                onKeyDown={(e) => e.key === "Enter" && void savePreset()}
              />
            </label>
            <label className="lp-field">
              <span className="lp-field-label">Description</span>
              <input
                value={presetDesc}
                onChange={(e) => setPresetDesc(e.target.value)}
                placeholder="What makes this layout special?"
              />
            </label>
            <div className="row end" style={{ marginTop: 8 }}>
              <button type="button" className="secondary" onClick={() => setSaveOpen(false)}>
                Cancel
              </button>
              <button type="button" disabled={!presetName.trim()} onClick={() => void savePreset()}>
                Save preset
              </button>
            </div>
          </div>
        </Modal>
      )}
    </>
  );
}
