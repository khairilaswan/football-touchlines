import { useEffect, useState } from "react";
import {
  clearCareerOverride,
  enableCareerOverride,
  getActivePresetName,
  getEditingLayout,
  promoteCareerToGlobal,
  redoLayout,
  refreshLayoutState,
  resetLayoutToDefault,
  setEditScope,
  setLiveEdit,
  undoLayout,
  useLayoutStore,
} from "../../layout/store";
import StudioIcon from "../icons";
import LayoutPresetsView from "./LayoutPresetsView";
import MenuBuilder from "./MenuBuilder";
import PageBuilder from "./PageBuilder";
import ShellBuilder from "./ShellBuilder";

type SubTab = "menus" | "pages" | "shell" | "presets";

/**
 * Developer-only UI Layout Designer inside Developer Studio.
 * Changes apply instantaneously to the real game and persist to disk as
 * Global (default) or optional Per-Career overrides.
 */
export default function LayoutStudio({
  inCareer,
  today,
}: {
  inCareer: boolean;
  today?: string;
}) {
  const store = useLayoutStore();
  const [subTab, setSubTab] = useState<SubTab>("menus");
  const [confirmReset, setConfirmReset] = useState(false);

  useEffect(() => {
    if (!store.loaded) {
      void refreshLayoutState();
    }
  }, [store.loaded]);

  // Support Ctrl+Z / Ctrl+Y undo-redo inside Layout Studio when not typing in an input.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT")) return;
      if ((e.ctrlKey || e.metaKey) && !e.altKey) {
        if (e.key.toLowerCase() === "z" && !e.shiftKey) {
          e.preventDefault();
          undoLayout();
        } else if (e.key.toLowerCase() === "y" || (e.key.toLowerCase() === "z" && e.shiftKey)) {
          e.preventDefault();
          redoLayout();
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const layout = getEditingLayout(store);
  const activePreset = getActivePresetName(store);
  const hasCareerOverride = !!store.careerId && !!store.careerLayout;
  const editingCareer = store.editScope === "career" && !!store.careerId;

  const customPageCount = Object.keys(layout.pages).filter((k) => k !== "home").length;
  const visibleMenuCount = layout.menus.filter((m) => !m.hidden).length;

  return (
    <div className="ls-root">
      {/* TOP DEVELOPER CONTROL BAR */}
      <div className="ls-topbar">
        <div className="ls-topbar-left">
          <div className="ds-segment" role="tablist" aria-label="Layout studio section">
            <button type="button" className={subTab === "menus" ? "active" : ""} onClick={() => setSubTab("menus")}>
              Menus ({visibleMenuCount})
            </button>
            <button type="button" className={subTab === "pages" ? "active" : ""} onClick={() => setSubTab("pages")}>
              Pages & Modules ({customPageCount + 1})
            </button>
            <button type="button" className={subTab === "shell" ? "active" : ""} onClick={() => setSubTab("shell")}>
              Shell & Look
            </button>
            <button type="button" className={subTab === "presets" ? "active" : ""} onClick={() => setSubTab("presets")}>
              Save / Load Presets
            </button>
          </div>
        </div>

        <div className="ls-topbar-right">
          {/* Scope Selector: Global (Default) vs This Career */}
          {inCareer && store.careerId ? (
            <div className="ls-scope-box">
              <span className="muted small">Scope:</span>
              <div className="ds-segment">
                <button
                  type="button"
                  className={!editingCareer ? "active" : ""}
                  onClick={() => setEditScope("global")}
                  title="Global layout shared by all careers (default)"
                >
                  Global
                </button>
                <button
                  type="button"
                  className={editingCareer ? "active" : ""}
                  onClick={() => {
                    if (!store.careerLayout) void enableCareerOverride();
                    else setEditScope("career");
                  }}
                  title="Custom layout override only for this loaded career"
                >
                  This Career{hasCareerOverride ? " ●" : ""}
                </button>
              </div>
              {hasCareerOverride && (
                <>
                  <button
                    type="button"
                    className="link small"
                    title="Copy this career's layout into Global and remove the override"
                    onClick={() => void promoteCareerToGlobal()}
                  >
                    Promote to Global
                  </button>
                  <button
                    type="button"
                    className="link small"
                    title="Delete this career's override and inherit Global"
                    onClick={() => void clearCareerOverride()}
                  >
                    Clear override
                  </button>
                </>
              )}
            </div>
          ) : (
            <span className="ds-chip">Scope: Global (Default)</span>
          )}

          {/* Career Live Edit Toggle (OFF by default) */}
          {inCareer && (
            <label
              className={`ls-live-toggle ${store.liveEdit ? "is-on" : ""}`}
              title="Enable in-game drag, resize and quick-add controls directly on Career screens (OFF by default)"
            >
              <input
                type="checkbox"
                checked={store.liveEdit}
                onChange={(e) => setLiveEdit(e.target.checked)}
              />
              <span>Career Live Edit</span>
              <strong>{store.liveEdit ? "ON" : "OFF"}</strong>
            </label>
          )}

          <button type="button" className="secondary small" disabled={store.undoCount === 0} onClick={undoLayout} title="Undo (Ctrl+Z)">
            ↶ Undo
          </button>
          <button type="button" className="secondary small" disabled={store.redoCount === 0} onClick={redoLayout} title="Redo (Ctrl+Y)">
            ↷ Redo
          </button>

          {confirmReset ? (
            <span className="row tight">
              <button
                type="button"
                className="danger small"
                onClick={() => {
                  void resetLayoutToDefault(store.editScope);
                  setConfirmReset(false);
                }}
              >
                Confirm reset
              </button>
              <button type="button" className="link small" onClick={() => setConfirmReset(false)}>
                Cancel
              </button>
            </span>
          ) : (
            <button type="button" className="secondary small" onClick={() => setConfirmReset(true)}>
              <StudioIcon name="reset" size={13} /> Reset
            </button>
          )}
        </div>
      </div>

      {/* STATUS STRIP */}
      <div className="ls-meta-strip small muted">
        <span>
          Active blueprint:{" "}
          <strong>{activePreset ?? (layout.name || "Custom layout")}</strong>
        </span>
        <span>·</span>
        <span>{store.saving ? "Saving…" : "Auto-saved live"}</span>
        {hasCareerOverride && !editingCareer && (
          <span className="ds-tag warn">
            Note: This career has an active per-career override — switch scope to "This Career" or clear override to preview Global live.
          </span>
        )}
        {store.error && <span className="error">{store.error}</span>}
      </div>

      {/* ACTIVE SUB-VIEW */}
      {subTab === "menus" && <MenuBuilder layout={layout} />}
      {subTab === "pages" && <PageBuilder layout={layout} inCareer={inCareer} />}
      {subTab === "shell" && <ShellBuilder layout={layout} />}
      {subTab === "presets" && <LayoutPresetsView layout={layout} today={today} />}
    </div>
  );
}
