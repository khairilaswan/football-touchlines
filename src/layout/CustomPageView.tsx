import { useEffect, useState } from "react";
import type { Tab } from "../screens/career/CareerScreen";
import { HeaderSlotProvider } from "../ui/HeaderSlot";
import Modal from "../ui/Modal";
import Tabs from "../ui/Tabs";
import Icon from "../ui/icons";
import { createModuleInstance, makeId, MODULE_BY_KEY } from "./catalog";
import ModulePickerModal from "./ModulePickerModal";
import ModuleSettingsForm, { SPAN_OPTIONS } from "./ModuleSettingsForm";
import ScreenRenderer from "./ScreenRenderer";
import { getActiveLayout, updateLayout, useLayoutStore } from "./store";
import type { CustomPageConfig, PageModuleConfig } from "./types";
import { WidgetRenderer } from "./widgets";

/**
 * Renders a single module inside a custom page with its own scoped
 * `HeaderSlotProvider` so embedded full screens or Rust `page:*` screens
 * keep their internal sub-tabs cleanly inside their card frame.
 */
function ModuleFrame({
  mod,
  liveEdit,
  index,
  total,
  dragging,
  dragOver,
  onDragStart,
  onDragOver,
  onDrop,
  onDragEnd,
  onMove,
  onSpan,
  onSettings,
  onDuplicate,
  onRemove,
}: {
  mod: PageModuleConfig;
  liveEdit: boolean;
  index: number;
  total: number;
  dragging: boolean;
  dragOver: boolean;
  onDragStart: () => void;
  onDragOver: (e: React.DragEvent) => void;
  onDrop: () => void;
  onDragEnd: () => void;
  onMove: (delta: -1 | 1) => void;
  onSpan: (span: PageModuleConfig["colSpan"]) => void;
  onSettings: () => void;
  onDuplicate: () => void;
  onRemove: () => void;
}) {
  const [localSlot, setLocalSlot] = useState<HTMLDivElement | null>(null);
  const def = MODULE_BY_KEY[mod.moduleKey];
  const isWidget = mod.moduleKey.startsWith("widget:") || mod.moduleKey.startsWith("analytics:");
  const isCorePage = mod.moduleKey.startsWith("page:");
  const isScreen = mod.moduleKey.startsWith("screen:");

  const screenTab: Tab | null = isCorePage
    ? (mod.moduleKey as Tab)
    : isScreen
      ? (mod.moduleKey.slice("screen:".length) as Tab)
      : null;

  const showOuterHeader = !mod.hideHeader && (isCorePage || isScreen || !!mod.title);
  const displayTitle = mod.title || def?.label || mod.moduleKey;

  const body = (
    <HeaderSlotProvider value={localSlot}>
      <div
        className={`lp-mod-body ${mod.compact ? "is-compact" : ""} ${mod.maxHeight ? "is-scroll" : ""}`}
        style={mod.maxHeight ? { maxHeight: mod.maxHeight } : undefined}
      >
        {isWidget && <WidgetRenderer mod={mod} />}
        {screenTab && <ScreenRenderer screenKey={screenTab} />}
      </div>
    </HeaderSlotProvider>
  );

  return (
    <div
      className={`lp-mod span-${mod.colSpan} ${liveEdit ? "is-editing" : ""} ${dragging ? "is-dragging" : ""} ${dragOver ? "is-dragover" : ""} ${isScreen || isCorePage ? "is-embedded-screen" : "is-widget"}`}
      draggable={liveEdit}
      onDragStart={liveEdit ? onDragStart : undefined}
      onDragOver={liveEdit ? onDragOver : undefined}
      onDrop={liveEdit ? onDrop : undefined}
      onDragEnd={liveEdit ? onDragEnd : undefined}
    >
      {liveEdit && (
        <div className="lp-edit-bar">
          <span className="lp-drag-handle" title="Drag to reorder">
            ⋮⋮
          </span>
          <Icon name={def?.icon ?? "grid"} size={13} />
          <strong className="lp-edit-title">{displayTitle}</strong>
          <span className="lp-edit-spans">
            {SPAN_OPTIONS.map((sp) => (
              <button
                key={sp.value}
                type="button"
                className={mod.colSpan === sp.value ? "on" : ""}
                title={sp.title}
                onClick={() => onSpan(sp.value)}
              >
                {sp.label}
              </button>
            ))}
          </span>
          <button type="button" className="lp-edit-btn" disabled={index === 0} title="Move earlier" onClick={() => onMove(-1)}>
            ↑
          </button>
          <button type="button" className="lp-edit-btn" disabled={index === total - 1} title="Move later" onClick={() => onMove(1)}>
            ↓
          </button>
          <button type="button" className="lp-edit-btn" title="Module settings" onClick={onSettings}>
            ⚙
          </button>
          <button type="button" className="lp-edit-btn" title="Duplicate module" onClick={onDuplicate}>
            ⧉
          </button>
          <button type="button" className="lp-edit-btn danger" title="Remove module" onClick={onRemove}>
            ×
          </button>
        </div>
      )}

      {showOuterHeader ? (
        <section className={`card lp-screen-card ${mod.compact ? "is-compact" : ""}`}>
          <header className="lp-screen-card-head">
            <div className="lp-screen-card-title">
              <Icon name={def?.icon ?? "grid"} size={15} />
              <h3>{displayTitle}</h3>
            </div>
            <div className="lp-local-tabs" ref={setLocalSlot} />
          </header>
          {body}
        </section>
      ) : (
        <div className="lp-bare-wrap">
          <div className="lp-local-tabs lp-local-tabs-bare" ref={setLocalSlot} />
          {body}
        </div>
      )}
    </div>
  );
}

/**
 * Renders any developer-defined custom page (`custom:<id>`) or the customized
 * Home desk (`home`). When Live Edit is active (developer toggle in Dev Studio),
 * modules can be dragged, resized, configured, added, or removed right in place.
 */
export default function CustomPageView({
  pageId,
  liveEdit,
  onGoDevStudio,
}: {
  pageId: string;
  liveEdit: boolean;
  onGoDevStudio?: () => void;
}) {
  const store = useLayoutStore();
  const activeLayout = getActiveLayout(store);
  const page: CustomPageConfig | undefined = activeLayout.pages[pageId];

  const [activeTabId, setActiveTabId] = useState<string>("");
  const [pickerOpen, setPickerOpen] = useState(false);
  const [settingsModId, setSettingsModId] = useState<string | null>(null);
  const [dragIdx, setDragIdx] = useState<number | null>(null);
  const [overIdx, setOverIdx] = useState<number | null>(null);

  useEffect(() => {
    if (!page) return;
    if (!page.tabs.some((t) => t.id === activeTabId)) {
      setActiveTabId(page.tabs[0]?.id ?? "");
    }
  }, [pageId, page, activeTabId]);

  // Listen for LiveEditBar "Add Module" shortcut event.
  useEffect(() => {
    if (!liveEdit) return;
    const onAdd = () => setPickerOpen(true);
    window.addEventListener("fsw-layout-add-module", onAdd);
    return () => window.removeEventListener("fsw-layout-add-module", onAdd);
  }, [liveEdit]);

  if (!page) {
    return (
      <div className="ds-empty">
        <p>
          <strong>Custom page "{pageId}" not found in the active layout.</strong>
        </p>
        <p className="muted small">It may have been deleted or belongs to another layout preset.</p>
        {onGoDevStudio && (
          <button className="secondary small" onClick={onGoDevStudio}>
            Open Layout Studio
          </button>
        )}
      </div>
    );
  }

  const currentTab = page.tabs.find((t) => t.id === activeTabId) ?? page.tabs[0];
  const modules = currentTab?.modules ?? [];
  const editingMod = settingsModId ? modules.find((m) => m.id === settingsModId) ?? null : null;
  const existingLargeCount = modules.filter((m) => MODULE_BY_KEY[m.moduleKey]?.large).length;

  const mutateCurrentTab = (fn: (mods: PageModuleConfig[]) => PageModuleConfig[]) => {
    if (!currentTab) return;
    updateLayout((draft) => {
      const targetPage = draft.pages[pageId];
      if (!targetPage) return;
      const tab = targetPage.tabs.find((t) => t.id === currentTab.id);
      if (!tab) return;
      tab.modules = fn(tab.modules);
    });
  };

  const handleDrop = (targetIdx: number) => {
    if (dragIdx === null || dragIdx === targetIdx) {
      setDragIdx(null);
      setOverIdx(null);
      return;
    }
    mutateCurrentTab((mods) => {
      const next = [...mods];
      const [moved] = next.splice(dragIdx, 1);
      next.splice(targetIdx, 0, moved);
      return next;
    });
    setDragIdx(null);
    setOverIdx(null);
  };

  const addTab = () => {
    const id = makeId("tab");
    updateLayout((draft) => {
      const p = draft.pages[pageId];
      if (!p) return;
      p.tabs.push({ id, label: `Tab ${p.tabs.length + 1}`, modules: [] });
    });
    setActiveTabId(id);
  };

  return (
    <div className={`lp-page gap-${page.gap ?? "md"} ${liveEdit ? "lp-page-editing" : ""}`}>
      {page.tabs.length > 1 && (
        <Tabs
          header
          tabs={page.tabs.map((t) => [t.id, t.label])}
          value={currentTab?.id ?? ""}
          onChange={setActiveTabId}
        />
      )}

      {page.subtitle && !liveEdit && (
        <p className="muted small lp-subtitle">{page.subtitle}</p>
      )}

      {liveEdit && (
        <div className="lp-page-live-head">
          <div className="row tight">
            <Icon name={page.icon} size={16} />
            <strong>{page.title}</strong>
            {currentTab && page.tabs.length > 1 && <span className="ds-chip">Tab: {currentTab.label}</span>}
          </div>
          <div className="row tight">
            <button type="button" className="secondary small" onClick={() => setPickerOpen(true)}>
              + Add module
            </button>
            <button type="button" className="secondary small" onClick={addTab}>
              + Add tab
            </button>
          </div>
        </div>
      )}

      {modules.length === 0 ? (
        <div className="ds-empty lp-empty">
          <p>
            <strong>This page has no modules yet.</strong>
          </p>
          <p className="muted small">
            {liveEdit
              ? "Click Add module below to drop in dashboard widgets, analytics charts, core pages, or full screens."
              : "Open Developer Studio → Layout → Pages & Modules to populate this page."}
          </p>
          {liveEdit && (
            <button type="button" onClick={() => setPickerOpen(true)}>
              + Add first module
            </button>
          )}
        </div>
      ) : (
        <div className="lp-grid">
          {modules.map((mod, idx) => (
            <ModuleFrame
              key={mod.id}
              mod={mod}
              liveEdit={liveEdit}
              index={idx}
              total={modules.length}
              dragging={dragIdx === idx}
              dragOver={overIdx === idx && dragIdx !== idx}
              onDragStart={() => setDragIdx(idx)}
              onDragOver={(e) => {
                e.preventDefault();
                if (overIdx !== idx) setOverIdx(idx);
              }}
              onDrop={() => handleDrop(idx)}
              onDragEnd={() => {
                setDragIdx(null);
                setOverIdx(null);
              }}
              onMove={(delta) =>
                mutateCurrentTab((mods) => {
                  const target = idx + delta;
                  if (target < 0 || target >= mods.length) return mods;
                  const next = [...mods];
                  [next[idx], next[target]] = [next[target], next[idx]];
                  return next;
                })
              }
              onSpan={(colSpan) =>
                mutateCurrentTab((mods) => mods.map((m) => (m.id === mod.id ? { ...m, colSpan } : m)))
              }
              onSettings={() => setSettingsModId(mod.id)}
              onDuplicate={() =>
                mutateCurrentTab((mods) => {
                  const copy: PageModuleConfig = {
                    ...JSON.parse(JSON.stringify(mod)),
                    id: makeId("mod"),
                  };
                  const next = [...mods];
                  next.splice(idx + 1, 0, copy);
                  return next;
                })
              }
              onRemove={() => mutateCurrentTab((mods) => mods.filter((m) => m.id !== mod.id))}
            />
          ))}
        </div>
      )}

      {liveEdit && modules.length > 0 && (
        <button type="button" className="lp-add-dropzone" onClick={() => setPickerOpen(true)}>
          + Add module to {currentTab?.label ?? page.title}
        </button>
      )}

      {pickerOpen && (
        <ModulePickerModal
          existingLargeCount={existingLargeCount}
          onClose={() => setPickerOpen(false)}
          onPick={(def) => {
            mutateCurrentTab((mods) => [...mods, createModuleInstance(def.key)]);
            setPickerOpen(false);
          }}
        />
      )}

      {editingMod && (
        <Modal title="Module settings" onClose={() => setSettingsModId(null)}>
          <ModuleSettingsForm
            mod={editingMod}
            pages={activeLayout.pages}
            onChange={(patch) =>
              mutateCurrentTab((mods) => mods.map((m) => (m.id === editingMod.id ? { ...m, ...patch } : m)))
            }
          />
          <div className="row end" style={{ marginTop: 14 }}>
            <button type="button" onClick={() => setSettingsModId(null)}>
              Done
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}
